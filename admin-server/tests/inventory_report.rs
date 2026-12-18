//! 批次级在库报表集成测试：
//! 在库 = 进仓 − 已出（作废不计）、部分转仓不重复计数、超时 30 天边界、合计 = 明细之和。

use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, HeaderMap, Method, Request, StatusCode};
use axum::response::Response;
use axum::Router;
use http_body_util::BodyExt;
use huarong_admin_server::app::{router, AppState};
use huarong_admin_server::config::Config;
use huarong_admin_server::{auth, db};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use tower::ServiceExt;

const ADMIN_PASSWORD: &str = "admin12345";
const CLERK_PASSWORD: &str = "clerk12345";

#[derive(Clone)]
struct Session {
    session: String,
    csrf: String,
}

struct Ctx {
    app: Router,
    admin: Session,
}

impl Ctx {
    async fn new() -> Self {
        let pool: SqlitePool = db::connect_in_memory().await.expect("memory sqlite");
        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .expect("migrations");
        auth::ensure_admin(&pool, ADMIN_PASSWORD)
            .await
            .expect("admin");

        let hash = auth::hash_password(CLERK_PASSWORD).expect("hash clerk password");
        sqlx::query(
            "INSERT INTO sys_user \
             (username, password_hash, display_name, role, status, created_at, updated_at) \
             VALUES ('clerk', ?, '李倩', 'clerk', 'active', '2026-01-01T00:00:00Z', \
             '2026-01-01T00:00:00Z')",
        )
        .bind(hash)
        .execute(&pool)
        .await
        .expect("seed clerk");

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
        let admin = login(&app, "admin", ADMIN_PASSWORD).await;
        Self { app, admin }
    }

    async fn call(
        &self,
        who: &Session,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut builder = Request::builder()
            .method(method.clone())
            .uri(path)
            .header(header::COOKIE, format!("huarong_session={}", who.session));
        if body.is_some() {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
        }
        if method != Method::GET {
            builder = builder.header("X-CSRF-Token", who.csrf.clone());
        }
        let request = builder
            .body(
                body.map(|value| Body::from(value.to_string()))
                    .unwrap_or_else(Body::empty),
            )
            .expect("request");
        let response = self
            .app
            .clone()
            .oneshot(request)
            .await
            .expect("router call");
        let status = response.status();
        (status, json_body(response).await)
    }

    async fn get(&self, path: &str) -> (StatusCode, Value) {
        self.call(&self.admin, Method::GET, path, None).await
    }

    async fn post(&self, path: &str, body: Value) -> (StatusCode, Value) {
        self.call(&self.admin, Method::POST, path, Some(body)).await
    }
}

async fn login(app: &Router, username: &str, password: &str) -> Session {
    let request = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({ "username": username, "password": password }).to_string(),
        ))
        .expect("login request");
    let response = app.clone().oneshot(request).await.expect("login call");
    assert_eq!(response.status(), StatusCode::OK, "{username} 登录应成功");
    let headers = response.headers().clone();
    Session {
        session: cookie(&headers, "huarong_session").expect("session cookie"),
        csrf: cookie(&headers, "huarong_csrf").expect("csrf cookie"),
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

struct Fixture {
    customer_id: i64,
    product_id: i64,
    warehouse_id: i64,
    slot_id: i64,
}

/// 客户（含默认费率）与品名。
async fn customer_product(
    ctx: &Ctx,
    code: &str,
    name: &str,
    free_days: i64,
    unit_price: f64,
) -> (i64, i64) {
    let (status, customer) = ctx
        .post(
            "/api/v1/customers",
            json!({ "code": code, "name": name, "alias": "别名", "contact": "张三" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{customer}");
    let customer_id = customer["id"].as_i64().expect("customer id");

    let (status, _) = ctx
        .post(
            &format!("/api/v1/customers/{customer_id}/rates"),
            json!({
                "name": "标准仓租",
                "unitPrice": unit_price,
                "freeDays": free_days,
                "billingUnit": "cbm_day",
                "isDefault": true
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, product) = ctx
        .post(
            "/api/v1/products",
            json!({ "code": format!("P-{code}"), "name": "测试品名", "density": 0.5 }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{product}");
    let product_id = product["id"].as_i64().expect("product id");
    (customer_id, product_id)
}

/// 客户 + 品名 + 一号仓库位。
async fn fixtures(ctx: &Ctx, code: &str, name: &str, free_days: i64, unit_price: f64) -> Fixture {
    let (customer_id, product_id) = customer_product(ctx, code, name, free_days, unit_price).await;
    let (warehouse_id, slot_id) = add_warehouse(ctx, "WH-A", "一号仓").await;
    Fixture {
        customer_id,
        product_id,
        warehouse_id,
        slot_id,
    }
}

async fn add_warehouse(ctx: &Ctx, code: &str, name: &str) -> (i64, i64) {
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
            json!({ "code": format!("{code}-01"), "capacityCbm": 100, "maxWeightTon": 100 }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{slot}");
    let slot_id = slot["id"].as_i64().expect("slot id");
    (warehouse_id, slot_id)
}

async fn inbound(ctx: &Ctx, fixture: &Fixture, boxes: i64, cbm: f64, inbound_at: &str) -> i64 {
    let (status, batch) = ctx
        .post(
            "/api/v1/inbound",
            json!({
                "customerId": fixture.customer_id,
                "productId": fixture.product_id,
                "warehouseId": fixture.warehouse_id,
                "boxes": boxes,
                "volumeCbm": cbm,
                "inboundAt": inbound_at
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{batch}");
    batch["id"].as_i64().expect("batch id")
}

async fn outbound(ctx: &Ctx, batch_id: i64, boxes: i64, cbm: f64, out_at: &str) -> i64 {
    let (status, out) = ctx
        .post(
            "/api/v1/outbound",
            json!({ "batchId": batch_id, "boxes": boxes, "volumeCbm": cbm, "outAt": out_at }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{out}");
    out["id"].as_i64().expect("outbound id")
}

async fn report(ctx: &Ctx, query: &str) -> Value {
    let (status, body) = ctx.get(&format!("/api/v1/reports/inventory?{query}")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

fn num(value: &Value) -> f64 {
    value.as_f64().unwrap_or(f64::NAN)
}

fn close(value: f64, expected: f64) -> bool {
    (value - expected).abs() < 0.001
}

fn item<'a>(body: &'a Value, batch_id: i64) -> &'a Value {
    body["items"]
        .as_array()
        .expect("items")
        .iter()
        .find(|row| row["batchId"] == json!(batch_id))
        .unwrap_or_else(|| panic!("批次 {batch_id} 不在报表里: {body}"))
}

/// 在库 = 进仓 − 已出，且合计等于明细之和。
#[tokio::test]
async fn stock_equals_inbound_minus_outbound_and_totals_match_details() {
    let ctx = Ctx::new().await;
    let fixture = fixtures(&ctx, "C001", "甲客户", 0, 2.0).await;
    let batch_id = inbound(&ctx, &fixture, 10, 10.0, "2026-03-01").await;
    outbound(&ctx, batch_id, 4, 4.0, "2026-03-10").await;

    let body = report(&ctx, "month=2026-03").await;
    let row = item(&body, batch_id);
    assert_eq!(row["inBoxes"], 10, "{row}");
    assert!(close(num(&row["inCbm"]), 10.0), "{row}");
    assert_eq!(row["outboundCount"], 1, "{row}");
    assert_eq!(row["outBoxes"], 4, "{row}");
    assert!(close(num(&row["outCbm"]), 4.0), "{row}");
    assert_eq!(row["stockBoxes"], 6, "在库 = 10 − 4: {row}");
    assert!(close(num(&row["stockCbm"]), 6.0), "{row}");
    assert_eq!(row["lastOutAt"], "2026-03-10", "{row}");
    assert_eq!(row["status"], "in", "{row}");
    // 账期末 2026-03-31 − 入库 03-01 = 30 天；30 × 6 方 × 2 元 = 360。
    assert_eq!(row["days"], 30, "{row}");
    assert_eq!(row["chargeDays"], 30, "{row}");
    assert!(close(num(&row["rent"]), 360.0), "{row}");
    assert_eq!(row["overdue"], false, "{row}");

    let totals = &body["totals"];
    assert_eq!(totals["count"], 1, "{totals}");
    assert_eq!(totals["liveCount"], 1, "{totals}");
    assert_eq!(totals["outCount"], 0, "{totals}");
    assert_eq!(totals["inBoxes"], 10, "{totals}");
    assert_eq!(totals["outBoxes"], 4, "{totals}");
    assert_eq!(totals["stockBoxes"], 6, "{totals}");
    assert!(close(num(&totals["stockCbm"]), 6.0), "{totals}");
    assert!(close(num(&totals["rent"]), 360.0), "{totals}");
    assert!(close(num(&totals["liveRent"]), 360.0), "{totals}");

    // 合计 = 明细之和。
    let rows = body["items"].as_array().expect("items");
    let sum_in: i64 = rows
        .iter()
        .map(|r| r["inBoxes"].as_i64().unwrap_or(0))
        .sum();
    let sum_out: i64 = rows
        .iter()
        .map(|r| r["outBoxes"].as_i64().unwrap_or(0))
        .sum();
    let sum_stock: i64 = rows
        .iter()
        .map(|r| r["stockBoxes"].as_i64().unwrap_or(0))
        .sum();
    let sum_rent: f64 = rows.iter().map(|r| num(&r["rent"])).sum();
    assert_eq!(sum_in, totals["inBoxes"].as_i64().unwrap(), "{totals}");
    assert_eq!(sum_out, totals["outBoxes"].as_i64().unwrap(), "{totals}");
    assert_eq!(
        sum_stock,
        totals["stockBoxes"].as_i64().unwrap(),
        "{totals}"
    );
    assert!(close(sum_rent, num(&totals["rent"])), "{totals}");

    let warehouse = &body["warehouses"][0];
    assert_eq!(warehouse["warehouseCode"], "WH-A", "{warehouse}");
    assert_eq!(warehouse["liveBoxes"], 6, "{warehouse}");
    assert!(close(num(&warehouse["liveCbm"]), 6.0), "{warehouse}");
    assert!(close(num(&warehouse["liveRent"]), 360.0), "{warehouse}");
    assert!(close(num(&warehouse["capacityCbm"]), 100.0), "{warehouse}");

    let customer = &body["customers"][0];
    assert_eq!(customer["customerName"], "甲客户", "{customer}");
    assert_eq!(customer["liveCount"], 1, "{customer}");
    assert!(close(num(&customer["liveCbm"]), 6.0), "{customer}");
    assert!(close(num(&customer["liveRent"]), 360.0), "{customer}");

    // 状态分段：仅在库 1 条，已出仓 0 条。
    let in_only = report(&ctx, "month=2026-03&status=in").await;
    assert_eq!(in_only["items"].as_array().unwrap().len(), 1, "{in_only}");
    let out_only = report(&ctx, "month=2026-03&status=out").await;
    assert_eq!(out_only["items"].as_array().unwrap().len(), 0, "{out_only}");
    assert_eq!(out_only["totals"]["count"], 0, "{out_only}");
}

/// 超时按原型口径「计费天数（已扣免租）> 30」判定，而非自然在库天数。
#[tokio::test]
async fn overdue_uses_charge_days_after_free_days() {
    let ctx = Ctx::new().await;
    let fixture = fixtures(&ctx, "C008", "辛客户", 5, 1.0).await;
    // 在库 33 天 − 免租 5 天 = 计费 28 天 → 不算超时。
    let within = inbound(&ctx, &fixture, 10, 10.0, "2025-12-29").await;
    // 在库 36 天 − 免租 5 天 = 计费 31 天 → 超时。
    let late = inbound(&ctx, &fixture, 10, 10.0, "2025-12-26").await;

    let body = report(&ctx, "month=2026-01").await;
    assert_eq!(body["asOf"], "2026-01-31", "{body}");

    let within_row = item(&body, within);
    assert_eq!(within_row["days"], 33, "{within_row}");
    assert_eq!(within_row["chargeDays"], 28, "{within_row}");
    assert_eq!(
        within_row["overdue"], false,
        "在库天 > 30 但计费天 ≤ 30 不算超时: {within_row}"
    );
    assert!(close(num(&within_row["rent"]), 280.0), "{within_row}");

    let late_row = item(&body, late);
    assert_eq!(late_row["days"], 36, "{late_row}");
    assert_eq!(late_row["chargeDays"], 31, "{late_row}");
    assert_eq!(late_row["overdue"], true, "{late_row}");

    assert_eq!(body["totals"]["overdueCount"], 1, "{body}");
    let late_only = report(&ctx, "month=2026-01&status=late").await;
    let late_rows = late_only["items"].as_array().expect("items");
    assert_eq!(late_rows.len(), 1, "{late_only}");
    assert_eq!(late_rows[0]["batchId"], json!(late), "{late_only}");
}

/// 出仓笔数随行返回流水明细：仅有效出库、且出库日不晚于账期截止日。
#[tokio::test]
async fn outbound_flow_lines_match_report_scope() {
    let ctx = Ctx::new().await;
    let fixture = fixtures(&ctx, "C009", "壬客户", 0, 1.0).await;
    let batch_id = inbound(&ctx, &fixture, 12, 12.0, "2026-02-01").await;
    outbound(&ctx, batch_id, 3, 3.0, "2026-02-05").await;
    outbound(&ctx, batch_id, 2, 2.0, "2026-02-10").await;
    let voided = outbound(&ctx, batch_id, 1, 1.0, "2026-02-12").await;
    let (status, _) = ctx
        .post(
            &format!("/api/v1/outbound/{voided}/void"),
            json!({ "password": ADMIN_PASSWORD }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    // 账期后的出库不进 2 月流水。
    outbound(&ctx, batch_id, 1, 1.0, "2026-03-02").await;

    let body = report(&ctx, "month=2026-02").await;
    let row = item(&body, batch_id);
    let lines = row["outbounds"].as_array().expect("outbounds");
    assert_eq!(lines.len(), 2, "作废与账期后出库都不计: {row}");
    assert_eq!(row["outboundCount"], 2, "{row}");
    assert_eq!(lines[0]["outAt"], "2026-02-05", "{row}");
    assert_eq!(lines[0]["boxes"], 3, "{row}");
    assert_eq!(lines[1]["outAt"], "2026-02-10", "{row}");
    assert_eq!(lines[1]["boxes"], 2, "{row}");

    let sum_boxes: i64 = lines
        .iter()
        .map(|line| line["boxes"].as_i64().unwrap_or(0))
        .sum();
    assert_eq!(sum_boxes, row["outBoxes"].as_i64().unwrap(), "{row}");

    // 无出库的批次返回空数组而不是 null，前端弹窗可直接渲染。
    let other = inbound(&ctx, &fixture, 1, 1.0, "2026-02-20").await;
    let fresh = report(&ctx, "month=2026-02").await;
    let fresh_row = item(&fresh, other);
    assert_eq!(fresh_row["outbounds"].as_array().map(|list| list.len()), Some(0), "{fresh_row}");
}

/// 作废出库不计入已出与仓租；作废批次整行不出现。
#[tokio::test]
async fn void_outbound_and_void_batch_are_excluded() {
    let ctx = Ctx::new().await;
    let fixture = fixtures(&ctx, "C002", "乙客户", 0, 2.0).await;

    let kept_batch = inbound(&ctx, &fixture, 10, 10.0, "2026-03-01").await;
    outbound(&ctx, kept_batch, 4, 4.0, "2026-03-05").await;
    let voided_out = outbound(&ctx, kept_batch, 3, 3.0, "2026-03-06").await;
    let (status, _) = ctx
        .post(
            &format!("/api/v1/outbound/{voided_out}/void"),
            json!({ "password": ADMIN_PASSWORD }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let voided_batch = inbound(&ctx, &fixture, 5, 5.0, "2026-03-02").await;
    let (status, _) = ctx
        .post(
            &format!("/api/v1/batches/{voided_batch}/void"),
            json!({ "password": ADMIN_PASSWORD }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let body = report(&ctx, "month=2026-03").await;
    let rows = body["items"].as_array().expect("items");
    assert_eq!(rows.len(), 1, "作废批次不出现: {body}");
    assert!(
        rows.iter().all(|row| row["batchId"] != json!(voided_batch)),
        "{body}"
    );

    let row = item(&body, kept_batch);
    assert_eq!(row["outboundCount"], 1, "作废出库不计笔数: {row}");
    assert_eq!(row["outBoxes"], 4, "{row}");
    assert!(close(num(&row["outCbm"]), 4.0), "{row}");
    assert_eq!(row["stockBoxes"], 6, "作废的 3 箱不计已出: {row}");
    assert!(close(num(&row["stockCbm"]), 6.0), "{row}");
    assert!(close(num(&row["rent"]), 360.0), "{row}");
    assert_eq!(body["totals"]["count"], 1, "{body}");
    assert_eq!(body["totals"]["inBoxes"], 10, "{body}");
    assert_eq!(body["totals"]["stockBoxes"], 6, "{body}");
}

/// 超时 30 天边界：在库 30 天不算超时，31 天算。
#[tokio::test]
async fn overdue_boundary_is_thirty_days() {
    let ctx = Ctx::new().await;
    let fixture = fixtures(&ctx, "C003", "丙客户", 0, 1.0).await;
    let late_batch = inbound(&ctx, &fixture, 10, 10.0, "2025-12-31").await;
    let edge_batch = inbound(&ctx, &fixture, 10, 10.0, "2026-01-01").await;

    let body = report(&ctx, "month=2026-01").await;
    let late = item(&body, late_batch);
    let edge = item(&body, edge_batch);
    assert_eq!(body["asOf"], "2026-01-31", "{body}");
    assert_eq!(late["days"], 31, "{late}");
    assert_eq!(late["overdue"], true, "{late}");
    assert!(close(num(&late["rent"]), 310.0), "{late}");
    assert_eq!(edge["days"], 30, "{edge}");
    assert_eq!(edge["overdue"], false, "30 天整不算超时: {edge}");
    assert!(close(num(&edge["rent"]), 300.0), "{edge}");
    assert_eq!(body["totals"]["liveCount"], 2, "{body}");
    assert_eq!(body["totals"]["overdueCount"], 1, "{body}");

    let late_only = report(&ctx, "month=2026-01&status=late").await;
    let late_rows = late_only["items"].as_array().expect("items");
    assert_eq!(late_rows.len(), 1, "{late_only}");
    assert_eq!(late_rows[0]["batchId"], json!(late_batch), "{late_only}");
    assert_eq!(late_only["totals"]["overdueCount"], 1, "{late_only}");

    // 合计 = 明细之和（两行仓租 310 + 300）。
    assert!(close(num(&body["totals"]["rent"]), 610.0), "{body}");
    assert_eq!(body["totals"]["stockBoxes"], 20, "{body}");
}

/// 部分出库 + 部分转仓：源批扣减、转入批单列，合计不重复计数。
#[tokio::test]
async fn partial_outbound_and_partial_transfer_do_not_double_count() {
    let ctx = Ctx::new().await;
    let fixture = fixtures(&ctx, "C004", "丁客户", 0, 2.0).await;
    let (target_warehouse_id, target_slot_id) = add_warehouse(&ctx, "WH-B", "二号仓").await;
    let batch_id = inbound(&ctx, &fixture, 10, 10.0, "2026-04-01").await;
    outbound(&ctx, batch_id, 2, 2.0, "2026-04-03").await;

    let (status, transfer) = ctx
        .post(
            "/api/v1/transfers",
            json!({
                "sourceBatchId": batch_id,
                "targetWarehouseId": target_warehouse_id,
                "targetSlotId": target_slot_id,
                "boxes": 4,
                "volumeCbm": 4.0,
                "transferDate": "2026-04-05"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{transfer}");
    let transfer_id = transfer["id"].as_i64().expect("transfer id");
    let (status, confirmed) = ctx
        .post(
            &format!("/api/v1/transfers/{transfer_id}/confirm"),
            json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{confirmed}");
    let target_batch_id = confirmed["targetBatchId"].as_i64().expect("target batch");
    assert_ne!(target_batch_id, batch_id, "{confirmed}");

    let body = report(&ctx, "month=2026-04").await;
    let rows = body["items"].as_array().expect("items");
    assert_eq!(rows.len(), 2, "源批与转入批各一行: {body}");

    let source = item(&body, batch_id);
    assert_eq!(source["warehouseCode"], "WH-A", "{source}");
    assert_eq!(source["inBoxes"], 10, "{source}");
    assert_eq!(source["outBoxes"], 2, "{source}");
    assert_eq!(source["stockBoxes"], 4, "10 − 2 出 − 4 转 = 4: {source}");
    assert!(close(num(&source["stockCbm"]), 4.0), "{source}");
    assert_eq!(source["outboundCount"], 1, "{source}");

    let target = item(&body, target_batch_id);
    assert_eq!(target["warehouseCode"], "WH-B", "{target}");
    assert_eq!(target["inBoxes"], 4, "{target}");
    assert_eq!(target["stockBoxes"], 4, "{target}");
    assert_eq!(target["outboundCount"], 0, "{target}");

    assert_eq!(body["totals"]["liveCount"], 2, "{body}");
    assert_eq!(body["totals"]["inBoxes"], 14, "10 + 转入 4: {body}");
    assert_eq!(body["totals"]["outBoxes"], 2, "{body}");
    assert_eq!(body["totals"]["stockBoxes"], 8, "源 4 + 转入 4: {body}");
    assert!(close(num(&body["totals"]["stockCbm"]), 8.0), "{body}");

    let warehouses = body["warehouses"].as_array().expect("warehouses");
    let wh_a = warehouses
        .iter()
        .find(|row| row["warehouseCode"] == "WH-A")
        .expect("WH-A");
    let wh_b = warehouses
        .iter()
        .find(|row| row["warehouseCode"] == "WH-B")
        .expect("WH-B");
    assert_eq!(wh_a["liveBoxes"], 4, "{wh_a}");
    assert_eq!(wh_b["liveBoxes"], 4, "{wh_b}");

    // 合计 = 明细之和。
    let sum_stock: i64 = rows
        .iter()
        .map(|r| r["stockBoxes"].as_i64().unwrap_or(0))
        .sum();
    let sum_rent: f64 = rows.iter().map(|r| num(&r["rent"])).sum();
    assert_eq!(
        sum_stock,
        body["totals"]["stockBoxes"].as_i64().unwrap(),
        "{body}"
    );
    assert!(close(sum_rent, num(&body["totals"]["rent"])), "{body}");
}

/// 转仓撤销：转入批作废、源批库存回补，报表只保留源批全量在库。
#[tokio::test]
async fn reverted_transfer_restores_source_stock() {
    let ctx = Ctx::new().await;
    let fixture = fixtures(&ctx, "C007", "庚客户", 0, 2.0).await;
    let (target_warehouse_id, target_slot_id) = add_warehouse(&ctx, "WH-B", "二号仓").await;
    let batch_id = inbound(&ctx, &fixture, 10, 10.0, "2026-06-01").await;

    let (status, transfer) = ctx
        .post(
            "/api/v1/transfers",
            json!({
                "sourceBatchId": batch_id,
                "targetWarehouseId": target_warehouse_id,
                "targetSlotId": target_slot_id,
                "boxes": 4,
                "volumeCbm": 4.0,
                "transferDate": "2026-06-05"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{transfer}");
    let transfer_id = transfer["id"].as_i64().expect("transfer id");
    let (status, confirmed) = ctx
        .post(
            &format!("/api/v1/transfers/{transfer_id}/confirm"),
            json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{confirmed}");
    let target_batch_id = confirmed["targetBatchId"].as_i64().expect("target batch");

    let (status, reverted) = ctx
        .post(
            &format!("/api/v1/transfers/{transfer_id}/revert"),
            json!({ "reason": "客户退回原仓" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{reverted}");
    assert_eq!(reverted["status"], "reverted", "{reverted}");

    let body = report(&ctx, "month=2026-06").await;
    let rows = body["items"].as_array().expect("items");
    assert_eq!(rows.len(), 1, "转入批应作废、只剩源批: {body}");
    assert!(
        rows.iter()
            .all(|row| row["batchId"] != json!(target_batch_id)),
        "{body}"
    );
    let source = item(&body, batch_id);
    assert_eq!(source["stockBoxes"], 10, "撤销后源批库存回补: {source}");
    assert!(close(num(&source["stockCbm"]), 10.0), "{source}");
    assert_eq!(body["totals"]["stockBoxes"], 10, "{body}");
}

/// 客户筛选与文员只读。
#[tokio::test]
async fn customer_filter_and_clerk_can_read_inventory_report() {
    let ctx = Ctx::new().await;
    let first = fixtures(&ctx, "C005", "戊客户", 0, 2.0).await;
    let batch_first = inbound(&ctx, &first, 10, 10.0, "2026-05-01").await;

    // 第二个客户共用同一仓库，避免仓库编码唯一约束冲突。
    let (second_customer_id, second_product_id) =
        customer_product(&ctx, "C006", "己客户", 0, 2.0).await;
    let second = Fixture {
        customer_id: second_customer_id,
        product_id: second_product_id,
        warehouse_id: first.warehouse_id,
        slot_id: first.slot_id,
    };
    let batch_second = inbound(&ctx, &second, 5, 5.0, "2026-05-02").await;

    let filtered = report(
        &ctx,
        &format!("month=2026-05&customerId={}", first.customer_id),
    )
    .await;
    let rows = filtered["items"].as_array().expect("items");
    assert_eq!(rows.len(), 1, "{filtered}");
    assert_eq!(rows[0]["batchId"], json!(batch_first), "{filtered}");
    assert_eq!(filtered["totals"]["stockBoxes"], 10, "{filtered}");
    assert_ne!(rows[0]["batchId"], json!(batch_second), "{filtered}");

    let clerk = login(&ctx.app, "clerk", CLERK_PASSWORD).await;
    let (status, body) = ctx
        .call(
            &clerk,
            Method::GET,
            "/api/v1/reports/inventory?month=2026-05",
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["items"].as_array().unwrap().len(), 2, "{body}");
    assert_eq!(body["totals"]["stockBoxes"], 15, "{body}");
}
