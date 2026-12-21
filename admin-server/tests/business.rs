//! 业务闭环集成测试：仓租边界、整单/部分出库、超发拒绝、超限允许并标记、
//! 出库作废重算、设备自动解绑、盘点锁定、作废密码与写接口幂等。

use std::collections::HashSet;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, HeaderMap, Method, Request, StatusCode};
use axum::response::Response;
use axum::Router;
use huarong_admin_server::app::{router, AppState};
use huarong_admin_server::biz::next_doc_no;
use huarong_admin_server::config::Config;
use huarong_admin_server::{auth, db};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::SqlitePool;
use tower::ServiceExt;

const ADMIN_PASSWORD: &str = "admin12345";

struct Ctx {
    app: Router,
    pool: SqlitePool,
    session: String,
    csrf: String,
}

async fn setup() -> Ctx {
    let pool = db::connect_in_memory().await.expect("memory sqlite");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("migrations");
    auth::ensure_admin(&pool, ADMIN_PASSWORD).await.expect("admin");

    let state = AppState {
        pool: pool.clone(),
        config: Arc::new(Config {
            bind_addr: "127.0.0.1:0".to_string(),
            database_url: "sqlite::memory:".to_string(),
            cookie_secure: false,
            admin_password: ADMIN_PASSWORD.to_string(),
            session_hours: 8,
        }),
    };
    let app = router(state);

    let login = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "username": "admin", "password": ADMIN_PASSWORD }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .expect("login");
    assert_eq!(login.status(), StatusCode::OK);
    let headers = login.headers().clone();
    let session = cookie(&headers, "huarong_session").expect("session cookie");
    let csrf = cookie(&headers, "huarong_csrf").expect("csrf cookie");

    Ctx {
        app,
        pool,
        session,
        csrf,
    }
}

fn cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find_map(|raw| {
            let first = raw.split(';').next()?;
            let (key, value) = first.split_once('=')?;
            (key == name && !value.is_empty()).then(|| value.to_string())
        })
}

impl Ctx {
    async fn call(&self, method: Method, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        let needs_csrf = method != Method::GET;
        let mut builder = Request::builder().method(method).uri(path);
        builder = builder.header(header::COOKIE, format!("huarong_session={}", self.session));
        if body.is_some() {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
        }
        if needs_csrf {
            builder = builder.header("X-CSRF-Token", self.csrf.clone());
        }
        let request = builder
            .body(
                body.map(|value| Body::from(value.to_string()))
                    .unwrap_or_else(Body::empty),
            )
            .expect("request");
        let response: Response = self
            .app
            .clone()
            .oneshot(request)
            .await
            .expect("router call");
        let status = response.status();
        (status, json_body(response).await)
    }

    async fn get(&self, path: &str) -> (StatusCode, Value) {
        self.call(Method::GET, path, None).await
    }

    async fn post(&self, path: &str, body: Value) -> (StatusCode, Value) {
        self.call(Method::POST, path, Some(body)).await
    }

    async fn patch(&self, path: &str, body: Value) -> (StatusCode, Value) {
        self.call(Method::PATCH, path, Some(body)).await
    }
}

async fn json_body(response: Response) -> Value {
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("collect body")
        .to_bytes();
    if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    }
}

/// 建好客户（含费率）、品名、仓库与一个库位，返回各自 id。
async fn fixtures(ctx: &Ctx, free_days: i64, unit_price: f64) -> (i64, i64, i64, i64) {
    let (status, customer) = ctx
        .post(
            "/api/v1/customers",
            json!({ "code": "C001", "name": "测试客户", "alias": "测试", "contact": "张三", "phone": "13800000000" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{customer}");
    let customer_id = customer["id"].as_i64().expect("customer id");

    let (status, _rate) = ctx
        .post(
            &format!("/api/v1/customers/{customer_id}/rates"),
            json!({ "name": "标准仓租", "unitPrice": unit_price, "freeDays": free_days, "billingUnit": "cbm_day", "isDefault": true }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, product) = ctx
        .post(
            "/api/v1/products",
            json!({ "code": "P001", "name": "测试品名", "spec": "规格", "density": 0.5, "billingUnit": "cbm_day" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{product}");
    let product_id = product["id"].as_i64().expect("product id");

    let (status, warehouse) = ctx
        .post(
            "/api/v1/warehouses",
            json!({ "code": "WH-A", "name": "一号仓", "address": "上海" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{warehouse}");
    let warehouse_id = warehouse["id"].as_i64().expect("warehouse id");

    let (status, slot) = ctx
        .post(
            &format!("/api/v1/warehouses/{warehouse_id}/slots"),
            json!({ "code": "A-01", "capacityCbm": 100, "maxWeightTon": 100 }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{slot}");
    let slot_id = slot["id"].as_i64().expect("slot id");

    (customer_id, product_id, warehouse_id, slot_id)
}

async fn inbound(
    ctx: &Ctx,
    customer_id: i64,
    product_id: i64,
    warehouse_id: i64,
    boxes: i64,
    cbm: f64,
    inbound_at: &str,
) -> Value {
    let (status, body) = ctx
        .post(
            "/api/v1/inbound",
            json!({
                "customerId": customer_id,
                "productId": product_id,
                "warehouseId": warehouse_id,
                "boxes": boxes,
                "volumeCbm": cbm,
                "containerNo": "CONT-001",
                "inboundAt": inbound_at
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "inbound failed: {body}");
    body
}

async fn add_warehouse(
    ctx: &Ctx,
    code: &str,
    name: &str,
    slot_code: &str,
    capacity: f64,
) -> (i64, i64) {
    let (status, warehouse) = ctx
        .post(
            "/api/v1/warehouses",
            json!({ "code": code, "name": name, "address": "上海" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{warehouse}");
    let warehouse_id = warehouse["id"].as_i64().expect("warehouse id");
    let (status, slot) = ctx
        .post(
            &format!("/api/v1/warehouses/{warehouse_id}/slots"),
            json!({ "code": slot_code, "capacityCbm": capacity, "maxWeightTon": capacity }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{slot}");
    (warehouse_id, slot["id"].as_i64().expect("slot id"))
}

async fn outbound(ctx: &Ctx, batch_id: i64, boxes: Option<i64>, cbm: Option<f64>, out_at: &str) -> (StatusCode, Value) {
    ctx.post(
        "/api/v1/outbound",
        json!({ "batchId": batch_id, "boxes": boxes, "volumeCbm": cbm, "outAt": out_at }),
    )
    .await
}

#[tokio::test]
async fn rent_respects_free_days_across_boundary() {
    let ctx = setup().await;
    let (customer_id, product_id, warehouse_id, _slot) = fixtures(&ctx, 5, 2.0).await;

    // 正好用满免租 5 天：不计费
    let batch = inbound(&ctx, customer_id, product_id, warehouse_id, 10, 10.0, "2026-01-01").await;
    let batch_id = batch["id"].as_i64().expect("batch id");
    let (status, out) = outbound(&ctx, batch_id, None, None, "2026-01-06").await;
    assert_eq!(status, StatusCode::CREATED, "{out}");
    assert_eq!(out["days"], 5);
    assert_eq!(out["chargeDays"], 0);
    assert_eq!(out["rent"], 0.0);

    // 超出免租 3 天：3 × 10 × 2.0 = 60
    let batch = inbound(&ctx, customer_id, product_id, warehouse_id, 10, 10.0, "2026-02-01").await;
    let batch_id = batch["id"].as_i64().expect("batch id");
    let (status, out) = outbound(&ctx, batch_id, None, None, "2026-02-09").await;
    assert_eq!(status, StatusCode::CREATED, "{out}");
    assert_eq!(out["days"], 8);
    assert_eq!(out["chargeDays"], 3);
    assert!((out["rent"].as_f64().unwrap() - 60.0).abs() < 0.001);
}

#[tokio::test]
async fn whole_outbound_clears_stock() {
    let ctx = setup().await;
    let (customer_id, product_id, warehouse_id, _slot) = fixtures(&ctx, 0, 1.0).await;
    let batch = inbound(&ctx, customer_id, product_id, warehouse_id, 10, 10.0, "2026-03-01").await;
    let batch_id = batch["id"].as_i64().expect("batch id");

    let (status, out) = outbound(&ctx, batch_id, None, None, "2026-03-03").await;
    assert_eq!(status, StatusCode::CREATED, "{out}");
    assert_eq!(out["boxes"], 10);
    assert_eq!(out["isPartial"], 0);
    assert!((out["rent"].as_f64().unwrap() - 20.0).abs() < 0.001);

    let (_, stock) = ctx.get("/api/v1/stock").await;
    assert_eq!(stock["total"], 0, "整单出库后库存应为空: {stock}");
    assert_eq!(stock["summary"]["totalBoxes"], 0);
}

#[tokio::test]
async fn two_partial_outbounds_deduct_proportionally() {
    let ctx = setup().await;
    let (customer_id, product_id, warehouse_id, _slot) = fixtures(&ctx, 0, 1.0).await;
    let batch = inbound(&ctx, customer_id, product_id, warehouse_id, 10, 12.0, "2026-04-01").await;
    let batch_id = batch["id"].as_i64().expect("batch id");

    let (status, first) = outbound(&ctx, batch_id, Some(4), None, "2026-04-03").await;
    assert_eq!(status, StatusCode::CREATED, "{first}");
    assert_eq!(first["isPartial"], 1);
    assert!((first["volumeCbm"].as_f64().unwrap() - 4.8).abs() < 0.001);

    let (status, second) = outbound(&ctx, batch_id, Some(3), None, "2026-04-04").await;
    assert_eq!(status, StatusCode::CREATED, "{second}");
    assert!((second["volumeCbm"].as_f64().unwrap() - 3.6).abs() < 0.001);

    let (_, stock) = ctx.get("/api/v1/stock").await;
    assert_eq!(stock["total"], 1);
    assert_eq!(stock["items"][0]["remainingBoxes"], 3);
    assert!((stock["items"][0]["remainingCbm"].as_f64().unwrap() - 3.6).abs() < 0.001);
    assert!((stock["summary"]["totalCbm"].as_f64().unwrap() - 3.6).abs() < 0.001);
}

#[tokio::test]
async fn over_issue_is_rejected() {
    let ctx = setup().await;
    let (customer_id, product_id, warehouse_id, _slot) = fixtures(&ctx, 0, 1.0).await;
    let batch = inbound(&ctx, customer_id, product_id, warehouse_id, 10, 12.0, "2026-05-01").await;
    let batch_id = batch["id"].as_i64().expect("batch id");

    let (status, body) = outbound(&ctx, batch_id, Some(11), None, "2026-05-02").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["code"], "BAD_REQUEST");

    let (status, body) = outbound(&ctx, batch_id, Some(5), Some(13.0), "2026-05-02").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");

    // 拒绝后库存保持不变
    let (_, stock) = ctx.get(&format!("/api/v1/stock?customerId={customer_id}")).await;
    assert_eq!(stock["items"][0]["remainingBoxes"], 10);
}

#[tokio::test]
async fn over_capacity_inbound_is_allowed_and_marked() {
    let ctx = setup().await;
    let (customer_id, product_id, warehouse_id, slot_id) = fixtures(&ctx, 0, 1.0).await;

    // 先放 60 cbm，再手工放 50 cbm：超出 100 cbm 容量，但允许提交并标记超限。
    let _ = inbound(&ctx, customer_id, product_id, warehouse_id, 10, 60.0, "2026-06-01").await;
    let (status, body) = ctx
        .post(
            "/api/v1/inbound",
            json!({
                "customerId": customer_id,
                "productId": product_id,
                "warehouseId": warehouse_id,
                "slotId": slot_id,
                "boxes": 10,
                "volumeCbm": 50.0,
                "inboundAt": "2026-06-02"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["slotOver"], 1, "超限批次必须标记: {body}");

    // 占用照常累加，不做截断。
    let (_, slots) = ctx
        .get(&format!("/api/v1/warehouses/{warehouse_id}/slots"))
        .await;
    assert!((slots[0]["usedCbm"].as_f64().unwrap() - 110.0).abs() < 0.001);
}

#[tokio::test]
async fn void_outbound_recalculates_remaining_from_other_outbounds() {
    let ctx = setup().await;
    let (customer_id, product_id, warehouse_id, _slot) = fixtures(&ctx, 0, 1.0).await;
    let batch = inbound(&ctx, customer_id, product_id, warehouse_id, 10, 10.0, "2026-10-01").await;
    let batch_id = batch["id"].as_i64().expect("batch id");

    let (status, first) = outbound(&ctx, batch_id, Some(4), None, "2026-10-02").await;
    assert_eq!(status, StatusCode::CREATED, "{first}");
    let first_id = first["id"].as_i64().expect("outbound id");
    let (status, second) = outbound(&ctx, batch_id, Some(2), None, "2026-10-03").await;
    assert_eq!(status, StatusCode::CREATED, "{second}");

    // 作废第一张出库单：剩余量应为 10 - 2 = 8，而不是恢复成 10。
    let (status, _) = ctx
        .post(
            &format!("/api/v1/outbound/{first_id}/void"),
            json!({ "password": ADMIN_PASSWORD }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (_, stock) = ctx.get(&format!("/api/v1/stock?customerId={customer_id}")).await;
    assert_eq!(stock["items"][0]["remainingBoxes"], 8, "{stock}");
    assert!((stock["items"][0]["remainingCbm"].as_f64().unwrap() - 8.0).abs() < 0.001);

    let (_, slots) = ctx.get(&format!("/api/v1/warehouses/{warehouse_id}/slots")).await;
    assert!((slots[0]["usedCbm"].as_f64().unwrap() - 8.0).abs() < 0.001);
}

#[tokio::test]
async fn disabling_warehouse_unbinds_devices() {
    let ctx = setup().await;
    let (_customer, _product, warehouse_id, _slot) = fixtures(&ctx, 0, 1.0).await;

    let (status, device) = ctx
        .post(
            "/api/v1/devices",
            json!({ "deviceNo": "DEV-001", "warehouseId": warehouse_id }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{device}");
    assert_eq!(device["status"], "bound");

    let (status, _) = ctx
        .patch(
            &format!("/api/v1/warehouses/{warehouse_id}"),
            json!({ "status": "disabled" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, list) = ctx.get("/api/v1/devices").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list["items"][0]["status"], "unbound", "{list}");
    assert!(list["items"][0]["warehouseId"].is_null());
}

#[tokio::test]
async fn idempotent_inbound_returns_first_result_once() {
    let ctx = setup().await;
    let (customer_id, product_id, warehouse_id, _slot) = fixtures(&ctx, 0, 1.0).await;
    let payload = json!({
        "customerId": customer_id,
        "productId": product_id,
        "warehouseId": warehouse_id,
        "boxes": 5,
        "volumeCbm": 5.0,
        "inboundAt": "2026-11-01",
        "clientRequestId": "req-inbound-001"
    });

    let (status, first) = ctx.post("/api/v1/inbound", payload.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{first}");
    let (status, second) = ctx.post("/api/v1/inbound", payload).await;
    assert_eq!(status, StatusCode::CREATED, "{second}");
    assert_eq!(first["id"], second["id"]);
    assert_eq!(first["batchNo"], second["batchNo"]);

    let (_, stock) = ctx.get("/api/v1/stock").await;
    assert_eq!(stock["total"], 1, "重复提交不能产生两笔批次: {stock}");
}

#[tokio::test]
async fn idempotent_outbound_deducts_stock_only_once() {
    let ctx = setup().await;
    let (customer_id, product_id, warehouse_id, _slot) = fixtures(&ctx, 0, 1.0).await;
    let batch = inbound(&ctx, customer_id, product_id, warehouse_id, 10, 10.0, "2026-12-01").await;
    let batch_id = batch["id"].as_i64().expect("batch id");
    let payload = json!({
        "batchId": batch_id,
        "boxes": 3,
        "clientRequestId": "req-outbound-001"
    });

    let (status, first) = ctx.post("/api/v1/outbound", payload.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{first}");
    let (status, second) = ctx.post("/api/v1/outbound", payload).await;
    assert_eq!(status, StatusCode::CREATED, "{second}");
    assert_eq!(first["id"], second["id"]);

    let (_, stock) = ctx.get("/api/v1/stock").await;
    assert_eq!(stock["items"][0]["remainingBoxes"], 7, "{stock}");
}

#[tokio::test]
async fn stocktake_lock_blocks_movement() {
    let ctx = setup().await;
    let (customer_id, product_id, warehouse_id, _slot) = fixtures(&ctx, 0, 1.0).await;
    let batch = inbound(&ctx, customer_id, product_id, warehouse_id, 10, 5.0, "2026-07-01").await;
    let batch_id = batch["id"].as_i64().expect("batch id");

    let (status, take) = ctx
        .post(
            "/api/v1/stocktakes",
            json!({ "warehouseId": warehouse_id, "note": "月度盘点" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{take}");
    assert_eq!(take["status"], "locked");
    assert_eq!(take["items"].as_array().unwrap().len(), 1);

    let (status, body) = ctx
        .post(
            "/api/v1/inbound",
            json!({
                "customerId": customer_id, "productId": product_id, "warehouseId": warehouse_id,
                "boxes": 1, "volumeCbm": 1.0, "inboundAt": "2026-07-02"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");

    let (status, body) = outbound(&ctx, batch_id, Some(1), None, "2026-07-02").await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");

    // 提交盘点后解锁，进入待审核；库存仍不改。
    let take_id = take["id"].as_i64().expect("stocktake id");
    let (status, submitted) = ctx
        .post(
            &format!("/api/v1/stocktakes/{take_id}/submit"),
            json!({ "items": [{ "batchId": batch_id, "actualBoxes": 9 }] }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{submitted}");
    assert_eq!(submitted["status"], "submitted");
    assert_eq!(submitted["items"][0]["diffBoxes"], -1);
    assert_eq!(submitted["items"][0]["result"], "diff");
    assert_eq!(submitted["countedCount"], 1);
    assert_eq!(submitted["uncountedCount"], 0);

    // 审核前不调账：盘点只落差异记录。
    let (_, stock) = ctx.get("/api/v1/stock").await;
    assert_eq!(stock["items"][0]["remainingBoxes"], 10);

    // 解锁后可以正常出入库。
    let (status, body) = ctx
        .post(
            "/api/v1/inbound",
            json!({
                "customerId": customer_id, "productId": product_id, "warehouseId": warehouse_id,
                "boxes": 1, "volumeCbm": 1.0, "inboundAt": "2026-07-02"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
}

#[tokio::test]
async fn void_requires_password_and_restores_stock() {
    let ctx = setup().await;
    let (customer_id, product_id, warehouse_id, _slot) = fixtures(&ctx, 0, 1.0).await;
    let batch = inbound(&ctx, customer_id, product_id, warehouse_id, 10, 8.0, "2026-08-01").await;
    let batch_id = batch["id"].as_i64().expect("batch id");

    let (status, body) = ctx
        .post(
            &format!("/api/v1/batches/{batch_id}/void"),
            json!({ "password": "wrong-password" }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");

    let (status, voided) = ctx
        .post(
            &format!("/api/v1/batches/{batch_id}/void"),
            json!({ "password": ADMIN_PASSWORD }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{voided}");
    assert_eq!(voided["status"], "void");

    let (_, stock) = ctx.get("/api/v1/stock").await;
    assert_eq!(stock["total"], 0, "作废后库存应为空: {stock}");

    let (_, slots) = ctx.get(&format!("/api/v1/warehouses/{warehouse_id}/slots")).await;
    assert!((slots[0]["usedCbm"].as_f64().unwrap()).abs() < 0.001);
}

#[tokio::test]
async fn recon_and_settlement_report_are_consistent() {
    let ctx = setup().await;
    let (customer_id, product_id, warehouse_id, _slot) = fixtures(&ctx, 0, 2.0).await;
    let batch = inbound(&ctx, customer_id, product_id, warehouse_id, 10, 5.0, "2026-09-01").await;
    let batch_id = batch["id"].as_i64().expect("batch id");
    let (status, _) = ctx
        .post(
            "/api/v1/fees",
            json!({ "customerId": customer_id, "category": "other", "item": "装卸费", "amount": 100, "feeDate": "2026-09-02" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, out) = outbound(&ctx, batch_id, None, None, "2026-09-03").await;
    assert_eq!(status, StatusCode::CREATED);
    assert!((out["rent"].as_f64().unwrap() - 20.0).abs() < 0.001);

    let (_, summary) = ctx.get("/api/v1/recon/summary?month=2026-09").await;
    let row = &summary["customers"][0];
    assert_eq!(row["customerId"], customer_id);
    assert!((row["outboundRent"].as_f64().unwrap() - 20.0).abs() < 0.001);
    assert!((row["feeTotal"].as_f64().unwrap() - 100.0).abs() < 0.001);
    // 出库即结算：未收杂费在出库时被标记已收
    assert!((row["feeUnpaid"].as_f64().unwrap()).abs() < 0.001);

    let (status, detail) = ctx
        .get("/api/v1/reports/detail?from=2026-09-01&to=2026-09-30&sort=date&order=asc")
        .await;
    assert_eq!(status, StatusCode::OK, "{detail}");
    assert_eq!(detail["total"], 2, "{detail}");

    let (status, settlement) = ctx
        .get(&format!("/api/v1/reports/settlement?customerId={customer_id}&month=2026-09"))
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(settlement["outbounds"].as_array().unwrap().len(), 1);
    assert!((settlement["total"].as_f64().unwrap() - 120.0).abs() < 0.001);
}

#[tokio::test]
async fn dashboard_aggregates_customer_stock_and_share() {
    let ctx = setup().await;
    let (customer_id, product_id, warehouse_id, _slot) = fixtures(&ctx, 0, 1.0).await;
    inbound(&ctx, customer_id, product_id, warehouse_id, 4, 4.0, "2026-03-01").await;
    inbound(&ctx, customer_id, product_id, warehouse_id, 6, 6.0, "2026-03-02").await;

    let (status, summary) = ctx.get("/api/v1/dashboard/summary").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(summary["inStockBatches"], 2);
    assert_eq!(summary["inStockBoxes"], 10);
    assert!((summary["inStockCbm"].as_f64().unwrap() - 10.0).abs() < 0.001);
    let row = &summary["customers"][0];
    assert_eq!(row["customerId"], customer_id);
    assert_eq!(row["batches"], 2);
    assert_eq!(row["boxes"], 10);
    assert!((row["volumeCbm"].as_f64().unwrap() - 10.0).abs() < 0.001);
    assert!((row["share"].as_f64().unwrap() - 100.0).abs() < 0.001);
}

#[tokio::test]
async fn warehouse_card_reports_remaining_slots_and_available_volume() {
    let ctx = setup().await;
    let (customer_id, product_id, warehouse_id, _slot) = fixtures(&ctx, 0, 1.0).await;
    inbound(&ctx, customer_id, product_id, warehouse_id, 10, 10.0, "2026-03-01").await;

    let (status, list) = ctx.get("/api/v1/warehouses?page=1&pageSize=10").await;
    assert_eq!(status, StatusCode::OK);
    let card = &list["items"][0];
    assert_eq!(card["slotCount"], 1);
    assert_eq!(card["remainingSlots"], 1);
    assert!((card["availableCbm"].as_f64().unwrap() - 90.0).abs() < 0.001);
}

#[tokio::test]
async fn partial_fee_settlement_accumulates_and_finishes() {
    let ctx = setup().await;
    let (customer_id, _product, _warehouse, _slot) = fixtures(&ctx, 0, 1.0).await;
    let (status, fee) = ctx
        .post(
            "/api/v1/fees",
            json!({
                "customerId": customer_id, "category": "other", "item": "装卸费",
                "amount": 100, "feeDate": "2026-03-02", "direction": "receivable"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{fee}");
    let fee_id = fee["id"].as_i64().expect("fee id");

    let payload = json!({ "amount": 40, "clientRequestId": "settle-001" });
    let (status, first) = ctx
        .post(&format!("/api/v1/fees/{fee_id}/settle"), payload.clone())
        .await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["paid"], 0);
    assert!((first["paidAmount"].as_f64().unwrap() - 40.0).abs() < 0.001);

    // 同一 clientRequestId 重放，不重复累计。
    let (status, replay) = ctx
        .post(&format!("/api/v1/fees/{fee_id}/settle"), payload)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert!((replay["paidAmount"].as_f64().unwrap() - 40.0).abs() < 0.001);

    let (status, second) = ctx
        .post(
            &format!("/api/v1/fees/{fee_id}/settle"),
            json!({ "amount": 60, "clientRequestId": "settle-002" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{second}");
    assert_eq!(second["paid"], 1);
    assert!((second["paidAmount"].as_f64().unwrap() - 100.0).abs() < 0.001);

    let (status, body) = ctx
        .post(
            &format!("/api/v1/fees/{fee_id}/settle"),
            json!({ "amount": 1, "clientRequestId": "settle-003" }),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
}

#[tokio::test]
async fn transfer_whole_batch_moves_warehouse() {
    let ctx = setup().await;
    let (customer_id, product_id, source_wh, source_slot) = fixtures(&ctx, 0, 1.0).await;
    let (target_wh, target_slot) = add_warehouse(&ctx, "WH-B", "二号仓", "B-01", 100.0).await;
    let batch = inbound(&ctx, customer_id, product_id, source_wh, 10, 10.0, "2026-04-01").await;
    let batch_id = batch["id"].as_i64().expect("batch id");

    let (status, created) = ctx
        .post(
            "/api/v1/transfers",
            json!({ "sourceBatchId": batch_id, "targetWarehouseId": target_wh }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created["status"], "pending");
    assert_eq!(created["isPartial"], 0);
    let transfer_id = created["id"].as_i64().expect("transfer id");

    let (status, done) = ctx
        .post(&format!("/api/v1/transfers/{transfer_id}/confirm"), json!({}))
        .await;
    assert_eq!(status, StatusCode::OK, "{done}");
    assert_eq!(done["status"], "confirmed");
    assert_eq!(done["targetBatchId"], batch_id);
    assert_eq!(done["targetSlotId"], target_slot);

    let (_, stock) = ctx
        .get(&format!("/api/v1/stock?warehouseId={target_wh}"))
        .await;
    assert_eq!(stock["total"], 1, "{stock}");
    assert_eq!(stock["items"][0]["batchNo"], batch["batchNo"]);

    let (_, slots) = ctx
        .get(&format!("/api/v1/warehouses/{source_wh}/slots"))
        .await;
    assert!((slots[0]["usedCbm"].as_f64().unwrap()).abs() < 0.001);
    let _ = source_slot;
}

#[tokio::test]
async fn transfer_partial_splits_t_batch_and_keeps_inbound_date() {
    let ctx = setup().await;
    let (customer_id, product_id, source_wh, _source_slot) = fixtures(&ctx, 0, 1.0).await;
    let (target_wh, _target_slot) = add_warehouse(&ctx, "WH-B", "二号仓", "B-01", 100.0).await;
    let batch = inbound(&ctx, customer_id, product_id, source_wh, 10, 10.0, "2026-05-01").await;
    let batch_id = batch["id"].as_i64().expect("batch id");

    let (status, created) = ctx
        .post(
            "/api/v1/transfers",
            json!({
                "sourceBatchId": batch_id, "targetWarehouseId": target_wh,
                "boxes": 4, "volumeCbm": 4.0
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created["isPartial"], 1);
    let transfer_id = created["id"].as_i64().expect("transfer id");

    let (status, done) = ctx
        .post(&format!("/api/v1/transfers/{transfer_id}/confirm"), json!({}))
        .await;
    assert_eq!(status, StatusCode::OK, "{done}");
    assert_eq!(
        done["targetBatchNo"],
        format!("{}-T1", batch["batchNo"].as_str().unwrap())
    );

    let (_, stock) = ctx.get(&format!("/api/v1/stock?customerId={customer_id}")).await;
    assert_eq!(stock["total"], 2, "{stock}");
    let source = stock["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == batch_id)
        .expect("source batch");
    assert_eq!(source["remainingBoxes"], 6);
    let moved = stock["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["batchNo"] != batch["batchNo"])
        .expect("moved batch");
    assert_eq!(moved["remainingBoxes"], 4);
    assert_eq!(moved["inboundAt"], batch["inboundAt"]);
}

#[tokio::test]
async fn transfer_over_capacity_is_allowed_and_marked() {
    let ctx = setup().await;
    let (customer_id, product_id, source_wh, _source_slot) = fixtures(&ctx, 0, 1.0).await;
    let (target_wh, _target_slot) = add_warehouse(&ctx, "WH-B", "二号仓", "B-01", 5.0).await;
    let batch = inbound(&ctx, customer_id, product_id, source_wh, 10, 10.0, "2026-06-01").await;
    let batch_id = batch["id"].as_i64().expect("batch id");
    let (status, created) = ctx
        .post(
            "/api/v1/transfers",
            json!({ "sourceBatchId": batch_id, "targetWarehouseId": target_wh }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let transfer_id = created["id"].as_i64().expect("transfer id");

    let (status, done) = ctx
        .post(&format!("/api/v1/transfers/{transfer_id}/confirm"), json!({}))
        .await;
    assert_eq!(status, StatusCode::OK, "{done}");
    assert_eq!(done["slotOver"], 1, "超限必须标记但不阻断: {done}");
}

#[tokio::test]
async fn transfer_idempotent_create_returns_same_pending_order() {
    let ctx = setup().await;
    let (customer_id, product_id, source_wh, _source_slot) = fixtures(&ctx, 0, 1.0).await;
    let (target_wh, _target_slot) = add_warehouse(&ctx, "WH-B", "二号仓", "B-01", 100.0).await;
    let batch = inbound(&ctx, customer_id, product_id, source_wh, 5, 5.0, "2026-07-01").await;
    let batch_id = batch["id"].as_i64().expect("batch id");
    let payload = json!({
        "sourceBatchId": batch_id,
        "targetWarehouseId": target_wh,
        "clientRequestId": "transfer-001"
    });

    let (status, first) = ctx.post("/api/v1/transfers", payload.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{first}");
    let (status, second) = ctx.post("/api/v1/transfers", payload).await;
    assert_eq!(status, StatusCode::CREATED, "{second}");
    assert_eq!(first["id"], second["id"]);
    assert_eq!(first["transferNo"], second["transferNo"]);

    let (_, list) = ctx.get("/api/v1/transfers").await;
    assert_eq!(list["total"], 1, "重复提交不能生成两张转仓单: {list}");
}

#[tokio::test]
async fn doc_numbers_skip_deleted_holes_and_increase() {
    let ctx = setup().await;
    let (customer_id, product_id, warehouse_id, _slot) = fixtures(&ctx, 0, 1.0).await;

    let first = inbound(&ctx, customer_id, product_id, warehouse_id, 10, 10.0, "2026-09-01").await;
    let second = inbound(&ctx, customer_id, product_id, warehouse_id, 10, 10.0, "2026-09-01").await;
    assert!(first["batchNo"].as_str().unwrap().ends_with("-0001"));
    assert!(second["batchNo"].as_str().unwrap().ends_with("-0002"));

    // 造出中间号段空洞：直接删除第一张入库单后，新单必须取最大序号 +1。
    sqlx::query("DELETE FROM biz_batch WHERE id = ?")
        .bind(first["id"].as_i64().unwrap())
        .execute(&ctx.pool)
        .await
        .expect("delete hole");
    let third = inbound(&ctx, customer_id, product_id, warehouse_id, 10, 10.0, "2026-09-01").await;
    assert!(third["batchNo"].as_str().unwrap().ends_with("-0003"), "{third}");

    // 出库：作废后再新建，单号继续递增；删除作废行后也不撞唯一键。
    let batch_id = second["id"].as_i64().unwrap();
    let (status, out1) = outbound(&ctx, batch_id, Some(1), Some(1.0), "2026-09-01").await;
    assert_eq!(status, StatusCode::CREATED, "{out1}");
    assert!(out1["outNo"].as_str().unwrap().ends_with("-0001"));
    let (status, _) = ctx
        .post(
            &format!("/api/v1/outbound/{}/void", out1["id"].as_i64().unwrap()),
            json!({ "password": ADMIN_PASSWORD }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, out2) = outbound(&ctx, batch_id, Some(1), Some(1.0), "2026-09-01").await;
    assert_eq!(status, StatusCode::CREATED, "{out2}");
    assert!(out2["outNo"].as_str().unwrap().ends_with("-0002"), "{out2}");

    sqlx::query("DELETE FROM biz_outbound WHERE id = ?")
        .bind(out1["id"].as_i64().unwrap())
        .execute(&ctx.pool)
        .await
        .expect("delete voided outbound");
    let (status, out3) = outbound(&ctx, batch_id, Some(1), Some(1.0), "2026-09-01").await;
    assert_eq!(status, StatusCode::CREATED, "{out3}");
    assert!(out3["outNo"].as_str().unwrap().ends_with("-0003"), "{out3}");
}

#[tokio::test]
async fn doc_numbers_are_unified_across_all_types() {
    let ctx = setup().await;
    for (prefix, table, column) in [
        ("IN", "biz_batch", "batch_no"),
        ("OUT", "biz_outbound", "out_no"),
        ("TR", "biz_transfer", "transfer_no"),
        ("TRR", "biz_transfer", "transfer_no"),
        ("PD", "biz_stocktake", "stocktake_no"),
        ("FY", "biz_fee", "fee_no"),
    ] {
        let first = next_doc_no(&ctx.pool, table, column, prefix, "2026-10-01")
            .await
            .unwrap();
        let second = next_doc_no(&ctx.pool, table, column, prefix, "2026-10-01")
            .await
            .unwrap();
        assert!(first.ends_with("-0001"), "{prefix}: {first}");
        assert!(second.ends_with("-0002"), "{prefix}: {second}");
    }
}

#[tokio::test]
async fn doc_number_generation_is_concurrency_safe() {
    let ctx = setup().await;
    let mut tasks = Vec::new();
    for _ in 0..10 {
        let pool = ctx.pool.clone();
        tasks.push(tokio::spawn(async move {
            next_doc_no(&pool, "biz_outbound", "out_no", "OUT", "2026-11-11")
                .await
                .unwrap()
        }));
    }
    let mut numbers = HashSet::new();
    for task in tasks {
        let number = task.await.expect("join");
        assert!(numbers.insert(number.clone()), "重复单号: {number}");
    }
    assert_eq!(numbers.len(), 10);
    let mut suffixes: Vec<i64> = numbers
        .iter()
        .map(|number| number.rsplit('-').next().unwrap().parse().unwrap())
        .collect();
    suffixes.sort_unstable();
    assert_eq!(suffixes, (1..=10).collect::<Vec<_>>());
}

#[tokio::test]
async fn transfer_partial_batch_numbers_skip_holes() {
    let ctx = setup().await;
    let (customer_id, product_id, source_wh, _source_slot) = fixtures(&ctx, 0, 1.0).await;
    let (target_wh, _target_slot) = add_warehouse(&ctx, "WH-B", "二号仓", "B-01", 100.0).await;
    let batch = inbound(&ctx, customer_id, product_id, source_wh, 10, 10.0, "2026-12-01").await;
    let batch_id = batch["id"].as_i64().unwrap();
    let batch_no = batch["batchNo"].as_str().unwrap().to_string();

    let (status, created) = ctx
        .post(
            "/api/v1/transfers",
            json!({ "sourceBatchId": batch_id, "targetWarehouseId": target_wh, "boxes": 2, "volumeCbm": 2.0 }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let (status, done) = ctx
        .post(
            &format!("/api/v1/transfers/{}/confirm", created["id"].as_i64().unwrap()),
            json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{done}");
    assert_eq!(done["targetBatchNo"], format!("{batch_no}-T1"));
    let target_batch_id = done["targetBatchId"].as_i64().unwrap();

    // 人为把 T1 改成 T2 制造空洞，下一次部分转仓必须取 T3 而不是撞车的 T2。
    sqlx::query("UPDATE biz_batch SET batch_no = ? WHERE id = ?")
        .bind(format!("{batch_no}-T2"))
        .bind(target_batch_id)
        .execute(&ctx.pool)
        .await
        .expect("rename hole");

    let (status, created) = ctx
        .post(
            "/api/v1/transfers",
            json!({ "sourceBatchId": batch_id, "targetWarehouseId": target_wh, "boxes": 2, "volumeCbm": 2.0 }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let (status, done) = ctx
        .post(
            &format!("/api/v1/transfers/{}/confirm", created["id"].as_i64().unwrap()),
            json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{done}");
    assert_eq!(done["targetBatchNo"], format!("{batch_no}-T3"), "{done}");
}

#[tokio::test]
async fn mark_and_salesperson_link_to_batch_and_filter_stock() {
    let ctx = setup().await;
    let (customer_id, product_id, warehouse_id, _slot) = fixtures(&ctx, 0, 1.0).await;

    let (status, salesperson) = ctx
        .post("/api/v1/salespersons", json!({ "name": "王业务", "phone": "13900000000" }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{salesperson}");
    let salesperson_id = salesperson["id"].as_i64().expect("salesperson id");

    let (status, mark) = ctx
        .post(
            "/api/v1/marks",
            json!({
                "shortCode": "C0-01", "customerId": customer_id, "salespersonId": salesperson_id,
                "markText": "C001 / 上海", "containerNo": "CONT-MARK"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{mark}");
    let mark_id = mark["id"].as_i64().expect("mark id");

    let (status, batch) = ctx
        .post(
            "/api/v1/inbound",
            json!({
                "customerId": customer_id, "productId": product_id, "warehouseId": warehouse_id,
                "boxes": 10, "volumeCbm": 10.0, "inboundAt": "2026-08-01", "markId": mark_id
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{batch}");
    assert_eq!(batch["markNo"], "C0-01");
    assert_eq!(batch["containerNo"], "CONT-MARK");
    assert_eq!(batch["salespersonId"], salesperson_id);

    let (_, stock) = ctx
        .get(&format!("/api/v1/stock?salespersonId={salesperson_id}"))
        .await;
    assert_eq!(stock["total"], 1, "{stock}");
    assert_eq!(stock["items"][0]["salespersonName"], "王业务");

    let (_, marks) = ctx.get("/api/v1/marks?keyword=C0-01").await;
    assert_eq!(marks["total"], 1);
    assert_eq!(marks["items"][0]["stockBoxes"], 10);
    assert!((marks["items"][0]["stockCbm"].as_f64().unwrap() - 10.0).abs() < 0.001);
}

#[tokio::test]
async fn void_transferred_t_batch_restores_source_and_releases_target_slot() {
    let ctx = setup().await;
    let (customer_id, product_id, source_wh, source_slot) = fixtures(&ctx, 0, 1.0).await;
    let (target_wh, target_slot) = add_warehouse(&ctx, "WH-B", "二号仓", "B-01", 100.0).await;
    let batch = inbound(&ctx, customer_id, product_id, source_wh, 10, 10.0, "2026-11-01").await;
    let batch_id = batch["id"].as_i64().expect("batch id");

    let (_, created) = ctx
        .post(
            "/api/v1/transfers",
            json!({
                "sourceBatchId": batch_id, "targetWarehouseId": target_wh,
                "boxes": 4, "volumeCbm": 4.0
            }),
        )
        .await;
    let transfer_id = created["id"].as_i64().expect("transfer id");
    let (_, done) = ctx
        .post(&format!("/api/v1/transfers/{transfer_id}/confirm"), json!({}))
        .await;
    let target_batch_id = done["targetBatchId"].as_i64().expect("target batch id");

    let (status, _) = ctx
        .post(
            &format!("/api/v1/batches/{target_batch_id}/void"),
            json!({ "password": ADMIN_PASSWORD }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (_, stock) = ctx.get(&format!("/api/v1/stock?customerId={customer_id}")).await;
    assert_eq!(stock["total"], 1, "{stock}");
    assert_eq!(stock["items"][0]["id"], batch_id);
    assert_eq!(stock["items"][0]["remainingBoxes"], 10);

    let (_, slots) = ctx.get(&format!("/api/v1/warehouses/{source_wh}/slots")).await;
    assert!((slots[0]["usedCbm"].as_f64().unwrap() - 10.0).abs() < 0.001);
    let (_, target_slots) = ctx.get(&format!("/api/v1/warehouses/{target_wh}/slots")).await;
    assert!((target_slots[0]["usedCbm"].as_f64().unwrap()).abs() < 0.001);
    let _ = (source_slot, target_slot);

    let (_, list) = ctx.get("/api/v1/transfers").await;
    let original = list["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == transfer_id)
        .expect("transfer");
    assert_eq!(original["status"], "reverted");
    assert_eq!(original["revertedBy"], "admin");

    // 重复作废幂等：不能再次回补。
    let (status, _) = ctx
        .post(
            &format!("/api/v1/batches/{target_batch_id}/void"),
            json!({ "password": ADMIN_PASSWORD }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (_, stock) = ctx.get(&format!("/api/v1/stock?customerId={customer_id}")).await;
    assert_eq!(stock["items"][0]["remainingBoxes"], 10);
}

#[tokio::test]
async fn revert_confirmed_partial_transfer_restores_stock_slot_and_creates_reverse_flow() {
    let ctx = setup().await;
    let (customer_id, product_id, source_wh, _source_slot) = fixtures(&ctx, 0, 1.0).await;
    let (target_wh, _target_slot) = add_warehouse(&ctx, "WH-B", "二号仓", "B-01", 100.0).await;
    let batch = inbound(&ctx, customer_id, product_id, source_wh, 10, 10.0, "2026-11-02").await;
    let batch_id = batch["id"].as_i64().expect("batch id");

    let (_, created) = ctx
        .post(
            "/api/v1/transfers",
            json!({
                "sourceBatchId": batch_id, "targetWarehouseId": target_wh,
                "boxes": 4, "volumeCbm": 4.0
            }),
        )
        .await;
    let transfer_id = created["id"].as_i64().expect("transfer id");
    let (_, done) = ctx
        .post(&format!("/api/v1/transfers/{transfer_id}/confirm"), json!({}))
        .await;
    assert_eq!(done["status"], "confirmed");

    let (status, reverted) = ctx
        .post(
            &format!("/api/v1/transfers/{transfer_id}/revert"),
            json!({ "reason": "客户改单", "clientRequestId": "revert-001" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{reverted}");
    assert_eq!(reverted["status"], "reverted");
    assert_eq!(reverted["revertedBy"], "admin");
    assert!(reverted["revertedAt"].as_str().is_some());

    let (_, stock) = ctx.get(&format!("/api/v1/stock?customerId={customer_id}")).await;
    assert_eq!(stock["total"], 1, "{stock}");
    assert_eq!(stock["items"][0]["remainingBoxes"], 10);
    assert!((stock["items"][0]["remainingCbm"].as_f64().unwrap() - 10.0).abs() < 0.001);

    let (_, slots) = ctx.get(&format!("/api/v1/warehouses/{source_wh}/slots")).await;
    assert!((slots[0]["usedCbm"].as_f64().unwrap() - 10.0).abs() < 0.001);
    let (_, target_slots) = ctx.get(&format!("/api/v1/warehouses/{target_wh}/slots")).await;
    assert!((target_slots[0]["usedCbm"].as_f64().unwrap()).abs() < 0.001);

    let (_, list) = ctx.get("/api/v1/transfers").await;
    assert_eq!(list["total"], 2, "应生成反向流水: {list}");
    let reverse = list["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["reverseOfId"] == transfer_id)
        .expect("reverse flow");
    assert_eq!(reverse["status"], "reverted");
    assert_eq!(reverse["boxes"], 4);
}

#[tokio::test]
async fn revert_confirmed_transfer_is_idempotent() {
    let ctx = setup().await;
    let (customer_id, product_id, source_wh, _source_slot) = fixtures(&ctx, 0, 1.0).await;
    let (target_wh, _target_slot) = add_warehouse(&ctx, "WH-B", "二号仓", "B-01", 100.0).await;
    let batch = inbound(&ctx, customer_id, product_id, source_wh, 6, 6.0, "2026-11-03").await;
    let batch_id = batch["id"].as_i64().expect("batch id");
    let (_, created) = ctx
        .post(
            "/api/v1/transfers",
            json!({
                "sourceBatchId": batch_id, "targetWarehouseId": target_wh,
                "boxes": 2, "volumeCbm": 2.0
            }),
        )
        .await;
    let transfer_id = created["id"].as_i64().expect("transfer id");
    ctx.post(&format!("/api/v1/transfers/{transfer_id}/confirm"), json!({}))
        .await;

    let payload = json!({ "reason": "重复撤销", "clientRequestId": "revert-idem" });
    let (status, first) = ctx
        .post(&format!("/api/v1/transfers/{transfer_id}/revert"), payload.clone())
        .await;
    assert_eq!(status, StatusCode::OK, "{first}");
    let (status, second) = ctx
        .post(&format!("/api/v1/transfers/{transfer_id}/revert"), payload)
        .await;
    assert_eq!(status, StatusCode::OK, "{second}");
    let (status, third) = ctx
        .post(&format!("/api/v1/transfers/{transfer_id}/revert"), json!({}))
        .await;
    assert_eq!(status, StatusCode::OK, "{third}");

    let (_, stock) = ctx.get(&format!("/api/v1/stock?customerId={customer_id}")).await;
    assert_eq!(stock["total"], 1);
    assert_eq!(stock["items"][0]["remainingBoxes"], 6);
    let (_, list) = ctx.get("/api/v1/transfers").await;
    assert_eq!(list["total"], 2, "重复撤销不能重复生成反向流水: {list}");
}

#[tokio::test]
async fn revert_whole_cross_warehouse_transfer_restores_batch_location() {
    let ctx = setup().await;
    let (customer_id, product_id, source_wh, source_slot) = fixtures(&ctx, 0, 1.0).await;
    let (target_wh, _target_slot) = add_warehouse(&ctx, "WH-B", "二号仓", "B-01", 100.0).await;
    let batch = inbound(&ctx, customer_id, product_id, source_wh, 8, 8.0, "2026-11-04").await;
    let batch_id = batch["id"].as_i64().expect("batch id");
    let (_, created) = ctx
        .post(
            "/api/v1/transfers",
            json!({ "sourceBatchId": batch_id, "targetWarehouseId": target_wh }),
        )
        .await;
    let transfer_id = created["id"].as_i64().expect("transfer id");
    ctx.post(&format!("/api/v1/transfers/{transfer_id}/confirm"), json!({}))
        .await;

    let (_, target_stock) = ctx.get(&format!("/api/v1/stock?warehouseId={target_wh}")).await;
    assert_eq!(target_stock["total"], 1);

    let (status, reverted) = ctx
        .post(
            &format!("/api/v1/transfers/{transfer_id}/revert"),
            json!({ "reason": "整批退回" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{reverted}");
    assert_eq!(reverted["status"], "reverted");

    let (_, stock) = ctx.get(&format!("/api/v1/stock?warehouseId={source_wh}")).await;
    assert_eq!(stock["total"], 1, "{stock}");
    assert_eq!(stock["items"][0]["id"], batch_id);
    assert_eq!(stock["items"][0]["slotId"], source_slot);
    let (_, target_stock) = ctx.get(&format!("/api/v1/stock?warehouseId={target_wh}")).await;
    assert_eq!(target_stock["total"], 0, "{target_stock}");

    let (_, source_slots) = ctx.get(&format!("/api/v1/warehouses/{source_wh}/slots")).await;
    assert!((source_slots[0]["usedCbm"].as_f64().unwrap() - 8.0).abs() < 0.001);
    let (_, target_slots) = ctx.get(&format!("/api/v1/warehouses/{target_wh}/slots")).await;
    assert!((target_slots[0]["usedCbm"].as_f64().unwrap()).abs() < 0.001);

    // 无 clientRequestId 的重复撤销同样幂等。
    let (status, _) = ctx
        .post(&format!("/api/v1/transfers/{transfer_id}/revert"), json!({}))
        .await;
    assert_eq!(status, StatusCode::OK);
    let (_, source_slots) = ctx.get(&format!("/api/v1/warehouses/{source_wh}/slots")).await;
    assert!((source_slots[0]["usedCbm"].as_f64().unwrap() - 8.0).abs() < 0.001);
}
