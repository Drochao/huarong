//! v0.11.0：入库单、库位持有、盘点差异审核的集成与迁移演练。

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

struct Ctx {
    app: Router,
    pool: SqlitePool,
}

#[derive(Clone)]
struct Session {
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
    let hash = auth::hash_password(CLERK_PASSWORD).expect("hash");
    let now = "2026-01-01T00:00:00Z";
    sqlx::query(
        "INSERT INTO sys_user (username, password_hash, display_name, role, status, created_at, updated_at) \
         VALUES ('clerk', ?, '李倩', 'clerk', 'active', ?, ?)",
    )
    .bind(hash)
    .bind(now)
    .bind(now)
    .execute(&pool)
    .await
    .expect("clerk");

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
    Ctx {
        app: router(state),
        pool,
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

async fn login(ctx: &Ctx, username: &str, password: &str) -> Session {
    let response = ctx
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "username": username, "password": password }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .expect("login");
    assert_eq!(response.status(), StatusCode::OK);
    let headers = response.headers().clone();
    Session {
        session: cookie(&headers, "huarong_session").expect("session cookie"),
        csrf: cookie(&headers, "huarong_csrf").expect("csrf cookie"),
    }
}

impl Ctx {
    async fn call(
        &self,
        session: &Session,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut builder = Request::builder()
            .method(method.clone())
            .uri(path)
            .header(header::COOKIE, format!("huarong_session={}", session.session));
        if body.is_some() {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
        }
        if method != Method::GET {
            builder = builder.header("X-CSRF-Token", session.csrf.clone());
        }
        let request = builder
            .body(
                body.map(|value| Body::from(value.to_string()))
                    .unwrap_or_else(Body::empty),
            )
            .expect("request");
        let response: Response = self.app.clone().oneshot(request).await.expect("router");
        let status = response.status();
        (status, json_body(response).await)
    }

    async fn get(&self, session: &Session, path: &str) -> (StatusCode, Value) {
        self.call(session, Method::GET, path, None).await
    }

    async fn post(&self, session: &Session, path: &str, body: Value) -> (StatusCode, Value) {
        self.call(session, Method::POST, path, Some(body)).await
    }
}

async fn json_body(response: Response) -> Value {
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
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
    slot_a: i64,
    slot_b: i64,
}

async fn fixtures(ctx: &Ctx, session: &Session) -> Fixture {
    let (status, customer) = ctx
        .post(
            session,
            "/api/v1/customers",
            json!({ "code": "C001", "name": "测试客户", "alias": "测试" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{customer}");
    let customer_id = customer["id"].as_i64().expect("customer");

    let (status, rate) = ctx
        .post(
            session,
            &format!("/api/v1/customers/{customer_id}/rates"),
            json!({ "name": "标准仓租", "unitPrice": 2.0, "freeDays": 0, "billingUnit": "cbm_day", "isDefault": true }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{rate}");

    let (status, product) = ctx
        .post(
            session,
            "/api/v1/products",
            json!({ "code": "P001", "name": "测试品名", "density": 0.5, "billingUnit": "cbm_day" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{product}");
    let product_id = product["id"].as_i64().expect("product");

    let (status, warehouse) = ctx
        .post(
            session,
            "/api/v1/warehouses",
            json!({ "code": "WH-A", "name": "一号仓" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{warehouse}");
    let warehouse_id = warehouse["id"].as_i64().expect("warehouse");

    let mut slots = Vec::new();
    for code in ["A-01", "A-02"] {
        let (status, slot) = ctx
            .post(
                session,
                &format!("/api/v1/warehouses/{warehouse_id}/slots"),
                json!({ "code": code, "capacityCbm": 50, "maxWeightTon": 50 }),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{slot}");
        slots.push(slot["id"].as_i64().expect("slot"));
    }

    Fixture {
        customer_id,
        product_id,
        warehouse_id,
        slot_a: slots[0],
        slot_b: slots[1],
    }
}

async fn inbound_fixture(
    ctx: &Ctx,
    session: &Session,
    fixed: &Fixture,
    boxes: i64,
    volume: f64,
    slot_id: i64,
) -> Value {
    let (status, batch) = ctx
        .post(
            session,
            "/api/v1/inbound",
            json!({
                "customerId": fixed.customer_id,
                "productId": fixed.product_id,
                "warehouseId": fixed.warehouse_id,
                "boxes": boxes,
                "volumeCbm": volume,
                "slotId": slot_id
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{batch}");
    batch
}

#[tokio::test]
async fn inbound_order_groups_batches_and_fees() {
    let ctx = setup().await;
    let admin = login(&ctx, "admin", ADMIN_PASSWORD).await;
    let fixed = fixtures(&ctx, &admin).await;

    let (status, batch) = ctx
        .post(
            &admin,
            "/api/v1/inbound",
            json!({
                "customerId": fixed.customer_id,
                "productId": fixed.product_id,
                "warehouseId": fixed.warehouse_id,
                "boxes": 10,
                "volumeCbm": 10.0,
                "slotId": fixed.slot_a,
                "fees": [
                    { "item": "叉车费", "amount": 120.0, "category": "in", "paid": true },
                    { "item": "装卸费", "amount": 80.0, "category": "in" }
                ]
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{batch}");
    let inbound_id = batch["inboundId"].as_i64().expect("inbound id");

    let (status, orders) = ctx.get(&admin, "/api/v1/inbound-orders").await;
    assert_eq!(status, StatusCode::OK, "{orders}");
    assert_eq!(orders["total"], 1, "{orders}");
    let order = &orders["items"][0];
    assert_eq!(order["id"], inbound_id);
    assert_eq!(order["batchCount"], 1);
    assert_eq!(order["feeCount"], 2);
    assert_eq!(order["feeTotal"], 200.0);
    assert_eq!(order["boxes"], 10);
    // 随单杂费都已挂单，未挂单数应为 0。
    assert_eq!(order["unlinkedFeeCount"], 0);
    assert!(order["inboundNo"].as_str().unwrap_or_default().starts_with("RK-"));

    // 同一入库单再收一个批次。
    let (status, second) = ctx
        .post(
            &admin,
            "/api/v1/inbound",
            json!({
                "customerId": fixed.customer_id,
                "productId": fixed.product_id,
                "warehouseId": fixed.warehouse_id,
                "boxes": 5,
                "volumeCbm": 5.0,
                "slotId": fixed.slot_b,
                "inboundId": inbound_id
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{second}");
    assert_eq!(second["inboundId"], inbound_id);

    let (status, detail) = ctx
        .get(&admin, &format!("/api/v1/inbound-orders/{inbound_id}"))
        .await;
    assert_eq!(status, StatusCode::OK, "{detail}");
    assert_eq!(detail["batchCount"], 2);
    assert_eq!(detail["boxes"], 15);
    assert_eq!(detail["volumeCbm"], 15.0);
    assert_eq!(detail["feeCount"], 2);
    assert_eq!(detail["feeTotal"], 200.0);
    assert_eq!(detail["batches"].as_array().map(Vec::len), Some(2), "{detail}");
    assert_eq!(detail["fees"].as_array().map(Vec::len), Some(2), "{detail}");
    for fee in detail["fees"].as_array().expect("fees") {
        assert_eq!(fee["inboundId"], inbound_id, "杂费应挂到入库单: {fee}");
    }

    // 客户/仓库不一致必须拒绝。
    let (status, body) = ctx
        .post(
            &admin,
            "/api/v1/inbound",
            json!({
                "customerId": fixed.customer_id,
                "productId": fixed.product_id,
                "warehouseId": fixed.warehouse_id,
                "boxes": 1,
                "volumeCbm": 1.0,
                "slotId": fixed.slot_a,
                "inboundId": 9999
            }),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
}

#[tokio::test]
async fn slot_holdings_follow_confirmed_outbound_and_pending() {
    let ctx = setup().await;
    let admin = login(&ctx, "admin", ADMIN_PASSWORD).await;
    let fixed = fixtures(&ctx, &admin).await;

    let batch = inbound_fixture(&ctx, &admin, &fixed, 10, 10.0, fixed.slot_a).await;
    let batch_id = batch["id"].as_i64().expect("batch id");
    let batch_no = batch["batchNo"].as_str().expect("batch no").to_string();
    inbound_fixture(&ctx, &admin, &fixed, 4, 4.0, fixed.slot_b).await;

    let (status, holdings) = ctx
        .get(
            &admin,
            &format!("/api/v1/slots/holdings?warehouseId={}", fixed.warehouse_id),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{holdings}");
    assert_eq!(holdings["items"].as_array().map(Vec::len), Some(2), "{holdings}");
    assert_eq!(holdings["totals"]["boxes"], 14);
    assert_eq!(holdings["totals"]["batches"], 2);
    let first = &holdings["items"][0];
    assert_eq!(first["slotCode"], "A-01");
    assert_eq!(first["batchNo"], batch_no);
    assert_eq!(first["customerName"], "测试客户");
    assert_eq!(first["boxes"], 10);
    assert_eq!(first["volumeCbm"], 10.0);
    assert_eq!(first["weightTon"], 5.0);
    assert_eq!(first["inboundAt"], batch["inboundAt"]);

    // 出库 4 箱 4 方后，A-01 只剩 6 箱 6 方。
    let (status, outbound) = ctx
        .post(
            &admin,
            "/api/v1/outbound",
            json!({ "batchId": batch_id, "boxes": 4, "volumeCbm": 4.0 }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{outbound}");
    let outbound_id = outbound["id"].as_i64().expect("outbound id");

    let (status, after_out) = ctx
        .get(
            &admin,
            &format!(
                "/api/v1/slots/holdings?warehouseId={}&slotId={}",
                fixed.warehouse_id, fixed.slot_a
            ),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{after_out}");
    assert_eq!(after_out["items"].as_array().map(Vec::len), Some(1), "{after_out}");
    assert_eq!(after_out["items"][0]["boxes"], 6);
    assert_eq!(after_out["items"][0]["volumeCbm"], 6.0);

    // 出库作废后回补到原库位。
    let (status, _) = ctx
        .post(
            &admin,
            &format!("/api/v1/outbound/{outbound_id}/void"),
            json!({ "password": ADMIN_PASSWORD }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (_, restored) = ctx
        .get(
            &admin,
            &format!(
                "/api/v1/slots/holdings?warehouseId={}&slotId={}",
                fixed.warehouse_id, fixed.slot_a
            ),
        )
        .await;
    assert_eq!(restored["items"][0]["boxes"], 10, "{restored}");

    // 库位待定的库存单独列出。
    let (status, pending_batch) = ctx
        .post(
            &admin,
            "/api/v1/inbound",
            json!({
                "customerId": fixed.customer_id,
                "productId": fixed.product_id,
                "warehouseId": fixed.warehouse_id,
                "boxes": 3,
                "volumeCbm": 3.0,
                "slotPending": true
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{pending_batch}");
    let (_, pending) = ctx
        .get(
            &admin,
            &format!(
                "/api/v1/slots/holdings?warehouseId={}&pending=true",
                fixed.warehouse_id
            ),
        )
        .await;
    let pending_items = pending["items"].as_array().expect("pending items");
    assert_eq!(pending_items.len(), 1, "{pending}");
    assert_eq!(pending_items[0]["slotCode"], "待定");
    assert_eq!(pending_items[0]["boxes"], 3);
}

#[tokio::test]
async fn stocktake_partial_submit_requires_confirmation_and_review_adjusts_stock() {
    let ctx = setup().await;
    let admin = login(&ctx, "admin", ADMIN_PASSWORD).await;
    let clerk = login(&ctx, "clerk", CLERK_PASSWORD).await;
    let fixed = fixtures(&ctx, &admin).await;

    let batch = inbound_fixture(&ctx, &admin, &fixed, 10, 10.0, fixed.slot_a).await;
    let batch_id = batch["id"].as_i64().expect("batch id");
    let other = inbound_fixture(&ctx, &admin, &fixed, 4, 4.0, fixed.slot_b).await;
    let other_id = other["id"].as_i64().expect("other batch id");
    let other_no = other["batchNo"].as_str().expect("other batch no").to_string();

    let (status, stocktake) = ctx
        .post(
            &clerk,
            "/api/v1/stocktakes",
            json!({ "warehouseId": fixed.warehouse_id, "note": "月度盘点" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{stocktake}");
    let stocktake_id = stocktake["id"].as_i64().expect("stocktake id");
    assert_eq!(stocktake["itemCount"], 2);
    assert_eq!(stocktake["uncountedCount"], 2);

    // 只盘了一个批次、又没显式确认时，必须拒绝并列出未盘批次。
    let (status, body) = ctx
        .post(
            &clerk,
            &format!("/api/v1/stocktakes/{stocktake_id}/submit"),
            json!({ "items": [{ "batchId": batch_id, "actualBoxes": 8, "actualCbm": 8.0 }] }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    let message = body["message"].as_str().unwrap_or_default();
    assert!(message.contains("未盘"), "{message}");
    assert!(message.contains(&other_no), "未盘项要列出批次号: {message}");

    // 显式确认后才允许提交，未盘行仍保持 counted=0。
    let (status, submitted) = ctx
        .post(
            &clerk,
            &format!("/api/v1/stocktakes/{stocktake_id}/submit"),
            json!({
                "items": [{ "batchId": batch_id, "actualBoxes": 8, "actualCbm": 8.0 }],
                "confirmUncounted": true
            }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{submitted}");
    assert_eq!(submitted["status"], "submitted");
    assert_eq!(submitted["countedCount"], 1);
    assert_eq!(submitted["uncountedCount"], 1);
    let counted: Vec<(i64, i64)> = sqlx::query_as(
        "SELECT batch_id, counted FROM biz_stocktake_item WHERE stocktake_id = ? ORDER BY batch_id",
    )
    .bind(stocktake_id)
    .fetch_all(&ctx.pool)
    .await
    .expect("items");
    assert_eq!(counted, vec![(batch_id, 1), (other_id, 0)]);

    // 提交只落差异，不改库存。
    let remaining: i64 = sqlx::query_scalar("SELECT remaining_boxes FROM biz_batch WHERE id = ?")
        .bind(batch_id)
        .fetch_one(&ctx.pool)
        .await
        .expect("batch");
    assert_eq!(remaining, 10);

    // 后台「待审核」筛选计数。
    let (status, pending) = ctx
        .get(&admin, "/api/v1/stocktakes?status=submitted")
        .await;
    assert_eq!(status, StatusCode::OK, "{pending}");
    assert_eq!(pending["total"], 1, "{pending}");
    // 列表直接带已盘差异汇总（实盘 - 账面），审核前就能看到差多少。
    assert_eq!(pending["items"][0]["diffBoxes"], -2, "{pending}");
    assert_eq!(pending["items"][0]["diffCbm"], -2.0, "{pending}");
    let (_, approved_list) = ctx
        .get(&admin, "/api/v1/stocktakes?status=approved")
        .await;
    assert_eq!(approved_list["total"], 0, "{approved_list}");

    // 文员不能审核。
    let (status, body) = ctx
        .post(
            &clerk,
            &format!("/api/v1/stocktakes/{stocktake_id}/approve"),
            json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");

    let (status, approved) = ctx
        .post(
            &admin,
            &format!("/api/v1/stocktakes/{stocktake_id}/approve"),
            json!({ "note": "月度复核" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{approved}");
    assert_eq!(approved["status"], "approved");
    assert_eq!(approved["reviewedBy"], "admin");
    assert_eq!(approved["reviewNote"], "月度复核");
    assert!(approved["reviewedAt"].is_string());

    // 只调已盘且差异非零的行：-2 箱 / -2 方 / -1 吨（按体积比例折算）。
    let (boxes, cbm, weight): (i64, f64, f64) = sqlx::query_as(
        "SELECT remaining_boxes, remaining_cbm, remaining_weight_ton FROM biz_batch WHERE id = ?",
    )
    .bind(batch_id)
    .fetch_one(&ctx.pool)
    .await
    .expect("batch after");
    assert_eq!(boxes, 8);
    assert!((cbm - 8.0).abs() < 0.001, "{cbm}");
    assert!((weight - 4.0).abs() < 0.001, "{weight}");

    let (used_cbm, used_weight): (f64, f64) =
        sqlx::query_as("SELECT used_cbm, used_weight_ton FROM biz_slot WHERE id = ?")
            .bind(fixed.slot_a)
            .fetch_one(&ctx.pool)
            .await
            .expect("slot");
    assert!((used_cbm - 8.0).abs() < 0.001, "{used_cbm}");
    assert!((used_weight - 4.0).abs() < 0.001, "{used_weight}");

    // 未盘批次完全不动。
    let other_remaining: i64 =
        sqlx::query_scalar("SELECT remaining_boxes FROM biz_batch WHERE id = ?")
            .bind(other_id)
            .fetch_one(&ctx.pool)
            .await
            .expect("other batch");
    assert_eq!(other_remaining, 4);

    let adjustments = approved["adjustments"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(adjustments.len(), 1, "{approved}");
    let row = &adjustments[0];
    assert_eq!(row["batchId"], batch_id);
    assert_eq!(row["beforeBoxes"], 10);
    assert_eq!(row["afterBoxes"], 8);
    assert_eq!(row["beforeWeightTon"], 5.0);
    assert_eq!(row["afterWeightTon"], 4.0);
    assert_eq!(row["reason"], "月度复核");
    assert_eq!(row["operator"], "admin");
    assert_eq!(row["stocktakeId"], stocktake_id);

    // 已审核的盘点单不能再作废。
    let (status, body) = ctx
        .post(
            &admin,
            &format!("/api/v1/stocktakes/{stocktake_id}/void"),
            json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
}

#[tokio::test]
async fn stocktake_approve_books_surplus_within_original_volume() {
    let ctx = setup().await;
    let admin = login(&ctx, "admin", ADMIN_PASSWORD).await;
    let fixed = fixtures(&ctx, &admin).await;

    let batch = inbound_fixture(&ctx, &admin, &fixed, 10, 10.0, fixed.slot_a).await;
    let batch_id = batch["id"].as_i64().expect("batch id");
    // 先出 4 箱，账面剩 6；实盘 8 箱即盘盈 2 箱，但不得超过原始入库 10 箱。
    let (status, _) = ctx
        .post(
            &admin,
            "/api/v1/outbound",
            json!({ "batchId": batch_id, "boxes": 4, "volumeCbm": 4.0 }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, stocktake) = ctx
        .post(
            &admin,
            "/api/v1/stocktakes",
            json!({ "warehouseId": fixed.warehouse_id }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{stocktake}");
    let stocktake_id = stocktake["id"].as_i64().expect("stocktake id");
    assert_eq!(stocktake["items"][0]["bookBoxes"], 6);

    let (status, submitted) = ctx
        .post(
            &admin,
            &format!("/api/v1/stocktakes/{stocktake_id}/submit"),
            json!({ "items": [{ "batchId": batch_id, "actualBoxes": 8, "actualCbm": 8.0 }] }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{submitted}");

    let (status, approved) = ctx
        .post(
            &admin,
            &format!("/api/v1/stocktakes/{stocktake_id}/approve"),
            json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{approved}");
    let (boxes, cbm): (i64, f64) =
        sqlx::query_as("SELECT remaining_boxes, remaining_cbm FROM biz_batch WHERE id = ?")
            .bind(batch_id)
            .fetch_one(&ctx.pool)
            .await
            .expect("batch");
    assert_eq!(boxes, 8);
    assert!((cbm - 8.0).abs() < 0.001, "{cbm}");
    let used: f64 = sqlx::query_scalar("SELECT used_cbm FROM biz_slot WHERE id = ?")
        .bind(fixed.slot_a)
        .fetch_one(&ctx.pool)
        .await
        .expect("slot");
    assert!((used - 8.0).abs() < 0.001, "{used}");

    // 原因缺省按盘盈自动生成。
    let reason = approved["adjustments"][0]["reason"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(reason.contains("盘盈"), "{reason}");
}

#[tokio::test]
async fn stocktake_approve_derives_cbm_from_box_ratio_when_actual_cbm_missing() {
    let ctx = setup().await;
    let admin = login(&ctx, "admin", ADMIN_PASSWORD).await;
    let fixed = fixtures(&ctx, &admin).await;

    // 30 箱 / 7 方，密度 0.5 → 3.5 吨。
    let batch = inbound_fixture(&ctx, &admin, &fixed, 30, 7.0, fixed.slot_a).await;
    let batch_id = batch["id"].as_i64().expect("batch id");

    let (status, stocktake) = ctx
        .post(
            &admin,
            "/api/v1/stocktakes",
            json!({ "warehouseId": fixed.warehouse_id }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{stocktake}");
    let stocktake_id = stocktake["id"].as_i64().expect("stocktake id");

    // 只填实盘箱数，不传实际体积。
    let (status, submitted) = ctx
        .post(
            &admin,
            &format!("/api/v1/stocktakes/{stocktake_id}/submit"),
            json!({ "items": [{ "batchId": batch_id, "actualBoxes": 27 }] }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{submitted}");
    assert_eq!(submitted["items"][0]["diffCbm"], 0.0, "未填体积时差异体积为 0");

    let (status, approved) = ctx
        .post(
            &admin,
            &format!("/api/v1/stocktakes/{stocktake_id}/approve"),
            json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{approved}");

    // 体积按 27/30 折算：7 × 27 / 30 = 6.3；重量按体积差折算：3.5 × (6.3-7)/7 = 3.15。
    let (boxes, cbm, weight): (i64, f64, f64) = sqlx::query_as(
        "SELECT remaining_boxes, remaining_cbm, remaining_weight_ton FROM biz_batch WHERE id = ?",
    )
    .bind(batch_id)
    .fetch_one(&ctx.pool)
    .await
    .expect("batch");
    assert_eq!(boxes, 27);
    assert!((cbm - 6.3).abs() < 0.001, "{cbm}");
    assert!((weight - 3.15).abs() < 0.001, "{weight}");

    let (used_cbm, used_weight): (f64, f64) =
        sqlx::query_as("SELECT used_cbm, used_weight_ton FROM biz_slot WHERE id = ?")
            .bind(fixed.slot_a)
            .fetch_one(&ctx.pool)
            .await
            .expect("slot");
    assert!((used_cbm - 6.3).abs() < 0.001, "{used_cbm}");
    assert!((used_weight - 3.15).abs() < 0.001, "{used_weight}");

    // 调账流水记录折算后的前后体积。
    let row = &approved["adjustments"][0];
    assert_eq!(row["beforeBoxes"], 30);
    assert_eq!(row["afterBoxes"], 27);
    assert_eq!(row["beforeCbm"], 7.0);
    assert_eq!(row["afterCbm"], 6.3, "{approved}");
}

#[tokio::test]
async fn stocktake_approve_uses_submitted_actual_cbm() {
    let ctx = setup().await;
    let admin = login(&ctx, "admin", ADMIN_PASSWORD).await;
    let fixed = fixtures(&ctx, &admin).await;

    let batch = inbound_fixture(&ctx, &admin, &fixed, 30, 7.0, fixed.slot_a).await;
    let batch_id = batch["id"].as_i64().expect("batch id");

    let (status, stocktake) = ctx
        .post(
            &admin,
            "/api/v1/stocktakes",
            json!({ "warehouseId": fixed.warehouse_id }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{stocktake}");
    let stocktake_id = stocktake["id"].as_i64().expect("stocktake id");

    // 箱数与体积都实测：按实际体积 6.0 调账，不再按箱数比例折算成 6.3。
    let (status, submitted) = ctx
        .post(
            &admin,
            &format!("/api/v1/stocktakes/{stocktake_id}/submit"),
            json!({ "items": [{ "batchId": batch_id, "actualBoxes": 27, "actualCbm": 6.0 }] }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{submitted}");
    assert_eq!(submitted["items"][0]["diffCbm"], -1.0);

    let (status, approved) = ctx
        .post(
            &admin,
            &format!("/api/v1/stocktakes/{stocktake_id}/approve"),
            json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{approved}");

    let (boxes, cbm): (i64, f64) =
        sqlx::query_as("SELECT remaining_boxes, remaining_cbm FROM biz_batch WHERE id = ?")
            .bind(batch_id)
            .fetch_one(&ctx.pool)
            .await
            .expect("batch");
    assert_eq!(boxes, 27);
    assert!((cbm - 6.0).abs() < 0.001, "{cbm}");

    let row = &approved["adjustments"][0];
    assert_eq!(row["beforeCbm"], 7.0);
    assert_eq!(row["afterCbm"], 6.0, "{approved}");
}

#[tokio::test]
async fn stocktake_approve_with_zero_book_boxes_keeps_cbm() {
    let ctx = setup().await;
    let admin = login(&ctx, "admin", ADMIN_PASSWORD).await;
    let fixed = fixtures(&ctx, &admin).await;

    let batch = inbound_fixture(&ctx, &admin, &fixed, 10, 10.0, fixed.slot_a).await;
    let batch_id = batch["id"].as_i64().expect("batch id");
    // 全部出库后剩余 0，账面箱数/体积都是 0。
    let (status, _) = ctx
        .post(
            &admin,
            "/api/v1/outbound",
            json!({ "batchId": batch_id, "boxes": 10, "volumeCbm": 10.0 }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, stocktake) = ctx
        .post(
            &admin,
            "/api/v1/stocktakes",
            json!({ "warehouseId": fixed.warehouse_id }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{stocktake}");
    let stocktake_id = stocktake["id"].as_i64().expect("stocktake id");
    assert_eq!(stocktake["itemCount"], 0);

    // 账面 0 箱的明细无法按比例折算，用 SQL 造一行验证分支。
    sqlx::query(
        "INSERT INTO biz_stocktake_item (stocktake_id, batch_id, book_boxes, actual_boxes, \
         diff_boxes, book_cbm, actual_cbm, diff_cbm, slot_id, actual_slot_id, result, note, counted) \
         VALUES (?, ?, 0, 0, 0, 0, 0, 0, ?, ?, 'normal', '', 0)",
    )
    .bind(stocktake_id)
    .bind(batch_id)
    .bind(fixed.slot_a)
    .bind(fixed.slot_a)
    .execute(&ctx.pool)
    .await
    .expect("stocktake item");

    let (status, submitted) = ctx
        .post(
            &admin,
            &format!("/api/v1/stocktakes/{stocktake_id}/submit"),
            json!({ "items": [{ "batchId": batch_id, "actualBoxes": 3 }] }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{submitted}");

    let (status, approved) = ctx
        .post(
            &admin,
            &format!("/api/v1/stocktakes/{stocktake_id}/approve"),
            json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{approved}");

    // 只调箱数，体积保持 0（不出现 NaN / 越界）。
    let (boxes, cbm): (i64, f64) =
        sqlx::query_as("SELECT remaining_boxes, remaining_cbm FROM biz_batch WHERE id = ?")
            .bind(batch_id)
            .fetch_one(&ctx.pool)
            .await
            .expect("batch");
    assert_eq!(boxes, 3);
    assert!(cbm.abs() < 0.001, "{cbm}");

    let row = &approved["adjustments"][0];
    assert_eq!(row["beforeBoxes"], 0);
    assert_eq!(row["afterBoxes"], 3);
    assert_eq!(row["beforeCbm"], 0.0);
    assert_eq!(row["afterCbm"], 0.0, "{approved}");
    let reason = row["reason"].as_str().unwrap_or_default();
    assert!(reason.contains("盘盈"), "{reason}");
}

#[tokio::test]
async fn stocktake_reject_only_changes_status() {
    let ctx = setup().await;
    let admin = login(&ctx, "admin", ADMIN_PASSWORD).await;
    let fixed = fixtures(&ctx, &admin).await;

    let batch = inbound_fixture(&ctx, &admin, &fixed, 10, 10.0, fixed.slot_a).await;
    let batch_id = batch["id"].as_i64().expect("batch id");

    let (status, stocktake) = ctx
        .post(
            &admin,
            "/api/v1/stocktakes",
            json!({ "warehouseId": fixed.warehouse_id }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{stocktake}");
    let stocktake_id = stocktake["id"].as_i64().expect("stocktake id");
    let (status, _) = ctx
        .post(
            &admin,
            &format!("/api/v1/stocktakes/{stocktake_id}/submit"),
            json!({ "items": [{ "batchId": batch_id, "actualBoxes": 7, "actualCbm": 7.0 }] }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    // 驳回必须填原因。
    let (status, body) = ctx
        .post(
            &admin,
            &format!("/api/v1/stocktakes/{stocktake_id}/reject"),
            json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");

    let (status, rejected) = ctx
        .post(
            &admin,
            &format!("/api/v1/stocktakes/{stocktake_id}/reject"),
            json!({ "note": "实盘数字有误，重盘" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{rejected}");
    assert_eq!(rejected["status"], "rejected");
    assert_eq!(rejected["reviewNote"], "实盘数字有误，重盘");
    assert_eq!(rejected["reviewedBy"], "admin");
    assert_eq!(rejected["adjustments"].as_array().map(Vec::len), Some(0));

    // 数据一律不动。
    let (boxes, cbm): (i64, f64) =
        sqlx::query_as("SELECT remaining_boxes, remaining_cbm FROM biz_batch WHERE id = ?")
            .bind(batch_id)
            .fetch_one(&ctx.pool)
            .await
            .expect("batch");
    assert_eq!(boxes, 10);
    assert!((cbm - 10.0).abs() < 0.001, "{cbm}");
    let adjustments: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM biz_stock_adjustment")
        .fetch_one(&ctx.pool)
        .await
        .expect("adjustments");
    assert_eq!(adjustments, 0);
}

/// 迁移演练：0001–0009 的老库灌入历史批次/杂费/已完盘点，再跑 0010 与 0011。
#[tokio::test]
async fn migration_0010_0011_backfill_and_map_legacy_data() {
    let dir = std::env::temp_dir().join(format!("huarong-v011-mig-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let path = dir.join("legacy.db");
    let _ = std::fs::remove_file(&path);
    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true);
    let pool = sqlx::SqlitePool::connect_with(options).await.expect("connect");
    sqlx::query("PRAGMA foreign_keys = ON")
        .execute(&pool)
        .await
        .expect("fk");

    for name in [
        "0001_init.sql",
        "0002_user_roles.sql",
        "0003_business.sql",
        "0004_prd_v2.sql",
        "0005_v05.sql",
        "0006_v051_transfer_revert.sql",
        "0007_doc_sequence.sql",
        "0008_recon_lines.sql",
        "0009_multi_slot.sql",
    ] {
        let sql = std::fs::read_to_string(format!("migrations/{name}")).expect("read migration");
        sqlx::raw_sql(&sql).execute(&pool).await.expect(name);
    }

    for sql in [
        "INSERT INTO biz_customer (code, name, alias, contact, phone, status, created_at, updated_at) \
         VALUES ('C9','老客户','老客户','张三','13800000000','active','2026-01-02','2026-01-02')",
        "INSERT INTO biz_product (code, name, spec, density, billing_unit, status, created_at, updated_at) \
         VALUES ('P9','老品名','',0.5,'cbm_day','active','2026-01-02','2026-01-02')",
        "INSERT INTO biz_warehouse (code, name, address, status, created_at) \
         VALUES ('W9','老仓','','active','2026-01-02')",
        "INSERT INTO biz_slot (warehouse_id, code, capacity_cbm, max_weight_ton, used_cbm, used_weight_ton, status) \
         VALUES (1,'W9-01',100,50,12,3,'active')",
        "INSERT INTO biz_batch (batch_no, customer_id, product_id, warehouse_id, slot_id, container_no, \
         mark_no, rate_id, billing_unit, unit_price, free_days, boxes, volume_cbm, weight_ton, \
         remaining_boxes, remaining_cbm, remaining_weight_ton, status, inbound_at, created_at, updated_at) \
         VALUES ('IN-OLD-0001',1,1,1,1,'CONT-OLD','MK-OLD',NULL,'cbm_day',2.0,5,10,12,3,10,12,3,'confirmed','2026-01-02','2026-01-02','2026-01-02')",
        // 命中批次号的入库杂费
        "INSERT INTO biz_fee (fee_no, customer_id, category, item, amount, paid, fee_date, ref_no, note, created_at) \
         VALUES ('FY-OLD-0001',1,'in','叉车费',120,1,'2026-01-02','IN-OLD-0001','','2026-01-02')",
        // 匹配不到批次的入库杂费
        "INSERT INTO biz_fee (fee_no, customer_id, category, item, amount, paid, fee_date, ref_no, note, created_at) \
         VALUES ('FY-OLD-0002',1,'in','旧杂费',60,0,'2026-01-02','IN-OLD-9999','','2026-01-02')",
        // 出库杂费不该被回填
        "INSERT INTO biz_fee (fee_no, customer_id, category, item, amount, paid, fee_date, ref_no, note, created_at) \
         VALUES ('FY-OLD-0003',1,'out','装车费',30,0,'2026-01-02','IN-OLD-0001','','2026-01-02')",
        "INSERT INTO biz_stocktake (stocktake_no, warehouse_id, status, note, locked_at, finished_at, created_at) \
         VALUES ('PD-OLD-0001',1,'finished','','2026-01-02','2026-01-03','2026-01-02')",
        "INSERT INTO biz_stocktake_item (stocktake_id, batch_id, book_boxes, actual_boxes, \
         diff_boxes, book_cbm, actual_cbm, diff_cbm) VALUES (1,1,10,9,-1,12,11,-1)",
    ] {
        sqlx::query(sql).execute(&pool).await.expect(sql);
    }

    for name in ["0010_inbound_orders.sql", "0011_stocktake_review.sql"] {
        let sql = std::fs::read_to_string(format!("migrations/{name}")).expect("read migration");
        let mut tx = pool.begin().await.expect("begin");
        sqlx::raw_sql(&sql).execute(&mut *tx).await.expect(name);
        tx.commit().await.expect("commit");
    }

    // 命中批次建了一张历史入库单并回填批次。
    let orders: Vec<(i64, String, String, String)> = sqlx::query_as(
        "SELECT id, inbound_no, status, source FROM biz_inbound_order ORDER BY id",
    )
    .fetch_all(&pool)
    .await
    .expect("orders");
    assert_eq!(orders.len(), 1, "{orders:?}");
    assert_eq!(orders[0].1, "RK-IN-OLD-0001");
    assert_eq!(orders[0].2, "confirmed");
    assert_eq!(orders[0].3, "legacy");
    let inbound_id = orders[0].0;

    let batch_inbound: Option<i64> =
        sqlx::query_scalar("SELECT inbound_id FROM biz_batch WHERE batch_no = 'IN-OLD-0001'")
            .fetch_one(&pool)
            .await
            .expect("batch inbound");
    assert_eq!(batch_inbound, Some(inbound_id));

    // 杂费：命中的挂单，未命中的留空，出库杂费不参与回填。
    let matched: Option<i64> =
        sqlx::query_scalar("SELECT inbound_id FROM biz_fee WHERE fee_no = 'FY-OLD-0001'")
            .fetch_one(&pool)
            .await
            .expect("matched fee");
    assert_eq!(matched, Some(inbound_id));
    let unmatched: Option<i64> =
        sqlx::query_scalar("SELECT inbound_id FROM biz_fee WHERE fee_no = 'FY-OLD-0002'")
            .fetch_one(&pool)
            .await
            .expect("unmatched fee");
    assert_eq!(unmatched, None);
    let outbound_fee: Option<i64> =
        sqlx::query_scalar("SELECT inbound_id FROM biz_fee WHERE fee_no = 'FY-OLD-0003'")
            .fetch_one(&pool)
            .await
            .expect("outbound fee");
    assert_eq!(outbound_fee, None);

    // 回填清单可查：1 条命中、1 条未命中。
    let log: Vec<(String, String)> = sqlx::query_as(
        "SELECT ref_no, result FROM biz_fee_backfill_log WHERE migration = '0010' ORDER BY fee_id",
    )
    .fetch_all(&pool)
    .await
    .expect("log");
    assert_eq!(
        log,
        vec![
            ("IN-OLD-0001".to_string(), "matched".to_string()),
            ("IN-OLD-9999".to_string(), "unmatched".to_string()),
        ]
    );
    let unmatched_list: Vec<String> = sqlx::query_scalar(
        "SELECT ref_no FROM biz_fee_backfill_log WHERE migration = '0010' AND result = 'unmatched'",
    )
    .fetch_all(&pool)
    .await
    .expect("unmatched list");
    assert_eq!(unmatched_list, vec!["IN-OLD-9999".to_string()]);

    // 旧 finished 一律映射为待审核，明细视为已盘。
    let (status, submitted_at): (String, Option<String>) =
        sqlx::query_as("SELECT status, submitted_at FROM biz_stocktake WHERE id = 1")
            .fetch_one(&pool)
            .await
            .expect("stocktake");
    assert_eq!(status, "submitted");
    assert_eq!(submitted_at.as_deref(), Some("2026-01-03"));
    let counted: i64 = sqlx::query_scalar("SELECT counted FROM biz_stocktake_item WHERE id = 1")
        .fetch_one(&pool)
        .await
        .expect("item counted");
    assert_eq!(counted, 1);

    // 新状态可以被写入（CHECK 已就地替换）。
    sqlx::query("UPDATE biz_stocktake SET status = 'approved' WHERE id = 1")
        .execute(&pool)
        .await
        .expect("approved status accepted");

    // 历史数据没有丢。
    let (boxes, remaining): (i64, i64) =
        sqlx::query_as("SELECT boxes, remaining_boxes FROM biz_batch WHERE id = 1")
            .fetch_one(&pool)
            .await
            .expect("batch kept");
    assert_eq!((boxes, remaining), (10, 10));
    let fees: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM biz_fee")
        .fetch_one(&pool)
        .await
        .expect("fees");
    assert_eq!(fees, 3);

    let _ = std::fs::remove_file(&path);
}
