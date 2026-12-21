//! v0.10.1 随单杂费原子提交测试：
//! 批次/库位/杂费同一事务；任一条失败整单回滚；重试不重复入账；多库位+多杂费组合。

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

async fn login(ctx: &Ctx) -> Session {
    let response = ctx
        .app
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

    async fn fee_count(&self) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM biz_fee")
            .fetch_one(&self.pool)
            .await
            .expect("fee count")
    }

    async fn batch_count(&self, client_request_id: &str) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM biz_idempotency WHERE client_request_id = ?")
            .bind(client_request_id)
            .fetch_one(&self.pool)
            .await
            .expect("idempotency count")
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
    let (_, customer) = ctx
        .post(session, "/api/v1/customers", json!({ "code": "C001", "name": "测试客户" }))
        .await;
    let customer_id = customer["id"].as_i64().expect("customer");
    let (status, _) = ctx
        .post(
            session,
            &format!("/api/v1/customers/{customer_id}/rates"),
            json!({ "name": "标准仓租", "unitPrice": 2.0, "freeDays": 0, "billingUnit": "cbm_day", "isDefault": true }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);

    let (_, product) = ctx
        .post(
            session,
            "/api/v1/products",
            json!({ "code": "P001", "name": "测试品名", "density": 0.5, "billingUnit": "cbm_day" }),
        )
        .await;
    let product_id = product["id"].as_i64().expect("product");

    let (_, warehouse) = ctx
        .post(session, "/api/v1/warehouses", json!({ "code": "WH-A", "name": "一号仓" }))
        .await;
    let warehouse_id = warehouse["id"].as_i64().expect("warehouse");
    let (_, slot_a) = ctx
        .post(
            session,
            &format!("/api/v1/warehouses/{warehouse_id}/slots"),
            json!({ "code": "A-01", "capacityCbm": 50, "maxWeightTon": 50 }),
        )
        .await;
    let (_, slot_b) = ctx
        .post(
            session,
            &format!("/api/v1/warehouses/{warehouse_id}/slots"),
            json!({ "code": "A-02", "capacityCbm": 50, "maxWeightTon": 50 }),
        )
        .await;

    Fixture {
        customer_id,
        product_id,
        warehouse_id,
        slot_a: slot_a["id"].as_i64().expect("slot a"),
        slot_b: slot_b["id"].as_i64().expect("slot b"),
    }
}

async fn slot_used_total(ctx: &Ctx, session: &Session, fixed: &Fixture) -> f64 {
    let (status, slots) = ctx
        .get(session, &format!("/api/v1/warehouses/{}/slots", fixed.warehouse_id))
        .await;
    assert_eq!(status, StatusCode::OK, "{slots}");
    slots
        .as_array()
        .expect("slots")
        .iter()
        .map(|slot| slot["usedCbm"].as_f64().unwrap_or(0.0))
        .sum()
}

#[tokio::test]
async fn inbound_with_fees_writes_batch_slots_and_fees_in_one_commit() {
    let ctx = setup().await;
    let session = login(&ctx).await;
    let fixed = fixtures(&ctx, &session).await;

    let (status, batch) = ctx
        .post(
            &session,
            "/api/v1/inbound",
            json!({
                "customerId": fixed.customer_id,
                "productId": fixed.product_id,
                "warehouseId": fixed.warehouse_id,
                "boxes": 10,
                "volumeCbm": 20.0,
                "clientRequestId": "req-atomic-1",
                "slots": [
                    { "slotId": fixed.slot_a, "boxes": 4, "volumeCbm": 8.0 },
                    { "slotId": fixed.slot_b, "boxes": 6, "volumeCbm": 12.0 },
                ],
                "fees": [
                    { "item": "装卸费", "amount": 200, "category": "in" },
                    { "item": "叉车使用费", "amount": 150, "category": "in", "paid": true },
                ],
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{batch}");
    let batch_no = batch["batchNo"].as_str().expect("batchNo").to_string();
    assert_eq!(ctx.fee_count().await, 2);

    let (status, fees) = ctx
        .get(&session, &format!("/api/v1/fees?customerId={}&page=1&pageSize=10", fixed.customer_id))
        .await;
    assert_eq!(status, StatusCode::OK, "{fees}");
    let items = fees["items"].as_array().expect("fee items");
    assert_eq!(items.len(), 2, "{fees}");
    for fee in items {
        assert_eq!(fee["refNo"].as_str(), Some(batch_no.as_str()));
        assert_eq!(fee["category"].as_str(), Some("in"));
    }
    let paid: Vec<f64> = items
        .iter()
        .filter(|fee| fee["paid"].as_i64() == Some(1))
        .map(|fee| fee["amount"].as_f64().unwrap_or(0.0))
        .collect();
    assert_eq!(paid, vec![150.0]);
    let used = slot_used_total(&ctx, &session, &fixed).await;
    assert!((used - 20.0).abs() < 0.01, "两库位共占用 20 方，实际 {used}");
}

#[tokio::test]
async fn bad_second_fee_rolls_back_batch_slots_and_first_fee() {
    let ctx = setup().await;
    let session = login(&ctx).await;
    let fixed = fixtures(&ctx, &session).await;

    let (status, body) = ctx
        .post(
            &session,
            "/api/v1/inbound",
            json!({
                "customerId": fixed.customer_id,
                "productId": fixed.product_id,
                "warehouseId": fixed.warehouse_id,
                "boxes": 10,
                "volumeCbm": 20.0,
                "clientRequestId": "req-atomic-bad-fee",
                "slots": [{ "slotId": fixed.slot_a, "boxes": 10, "volumeCbm": 20.0 }],
                "fees": [
                    { "item": "装卸费", "amount": 200, "category": "in" },
                    { "item": "叉车使用费", "amount": -1, "category": "in" },
                ],
            }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    let message = body["message"].as_str().unwrap_or("");
    assert!(message.contains("叉车使用费"), "错误信息要点名具体项目：{message}");
    assert_eq!(ctx.batch_count("req-atomic-bad-fee").await, 0);
    assert_eq!(ctx.fee_count().await, 0);
    assert!(slot_used_total(&ctx, &session, &fixed).await < 0.001);
}

#[tokio::test]
async fn inbound_failure_after_validation_writes_no_fee() {
    let ctx = setup().await;
    let session = login(&ctx).await;
    let fixed = fixtures(&ctx, &session).await;

    let (status, body) = ctx
        .post(
            &session,
            "/api/v1/inbound",
            json!({
                "customerId": 999999,
                "productId": fixed.product_id,
                "warehouseId": fixed.warehouse_id,
                "boxes": 10,
                "volumeCbm": 20.0,
                "clientRequestId": "req-atomic-no-customer",
                "slots": [{ "slotId": fixed.slot_a, "boxes": 10, "volumeCbm": 20.0 }],
                "fees": [{ "item": "装卸费", "amount": 200, "category": "in" }],
            }),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(ctx.batch_count("req-atomic-no-customer").await, 0);
    assert_eq!(ctx.fee_count().await, 0);
    assert!(slot_used_total(&ctx, &session, &fixed).await < 0.001);
}

#[tokio::test]
async fn retry_with_same_client_request_id_does_not_duplicate_fees() {
    let ctx = setup().await;
    let session = login(&ctx).await;
    let fixed = fixtures(&ctx, &session).await;

    let payload = json!({
        "customerId": fixed.customer_id,
        "productId": fixed.product_id,
        "warehouseId": fixed.warehouse_id,
        "boxes": 6,
        "volumeCbm": 9.0,
        "clientRequestId": "req-atomic-retry",
        "slots": [{ "slotId": fixed.slot_a, "boxes": 6, "volumeCbm": 9.0 }],
        "fees": [
            { "item": "装卸费", "amount": 200, "category": "in" },
            { "item": "打托费", "amount": 80, "category": "in" },
        ],
    });

    let (status, first) = ctx.post(&session, "/api/v1/inbound", payload.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{first}");
    let (status, second) = ctx.post(&session, "/api/v1/inbound", payload).await;
    assert_eq!(status, StatusCode::CREATED, "{second}");
    assert_eq!(first["id"], second["id"], "重试应返回同一批次");
    assert_eq!(ctx.fee_count().await, 2, "重试不应重复入账杂费");
    assert_eq!(slot_used_total(&ctx, &session, &fixed).await.round(), 9.0);
}

#[tokio::test]
async fn inbound_without_fees_keeps_legacy_behaviour() {
    let ctx = setup().await;
    let session = login(&ctx).await;
    let fixed = fixtures(&ctx, &session).await;

    let (status, batch) = ctx
        .post(
            &session,
            "/api/v1/inbound",
            json!({
                "customerId": fixed.customer_id,
                "productId": fixed.product_id,
                "warehouseId": fixed.warehouse_id,
                "boxes": 5,
                "volumeCbm": 5.0,
                "clientRequestId": "req-no-fees",
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{batch}");
    assert_eq!(ctx.fee_count().await, 0);
    assert_eq!(batch["boxes"].as_i64(), Some(5));
}

/* ---------------- 出库随单杂费（0.10.2） ---------------- */

async fn batch_remaining(ctx: &Ctx, session: &Session, fixed: &Fixture, batch_id: i64) -> (i64, f64) {
    let (status, page) = ctx
        .get(
            session,
            &format!(
                "/api/v1/inbound?warehouseId={}&page=1&pageSize=20",
                fixed.warehouse_id
            ),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{page}");
    let item = page["items"]
        .as_array()
        .expect("items")
        .iter()
        .find(|row| row["id"].as_i64() == Some(batch_id))
        .expect("batch row");
    (
        item["remainingBoxes"].as_i64().unwrap_or(0),
        item["remainingCbm"].as_f64().unwrap_or(0.0),
    )
}

async fn inbound_two_slots(ctx: &Ctx, session: &Session, fixed: &Fixture) -> i64 {
    let (status, batch) = ctx
        .post(
            session,
            "/api/v1/inbound",
            json!({
                "customerId": fixed.customer_id,
                "productId": fixed.product_id,
                "warehouseId": fixed.warehouse_id,
                "boxes": 10,
                "volumeCbm": 20.0,
                "clientRequestId": "req-outbound-base",
                "slots": [
                    { "slotId": fixed.slot_a, "boxes": 4, "volumeCbm": 8.0 },
                    { "slotId": fixed.slot_b, "boxes": 6, "volumeCbm": 12.0 },
                ],
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{batch}");
    batch["id"].as_i64().expect("batch id")
}

#[tokio::test]
async fn outbound_with_multi_slot_and_multi_fees_commits_together() {
    let ctx = setup().await;
    let session = login(&ctx).await;
    let fixed = fixtures(&ctx, &session).await;
    let batch_id = inbound_two_slots(&ctx, &session, &fixed).await;
    let used_before = slot_used_total(&ctx, &session, &fixed).await;

    let (status, outbound) = ctx
        .post(
            &session,
            "/api/v1/outbound",
            json!({
                "batchId": batch_id,
                "boxes": 5,
                "volumeCbm": 10.0,
                "clientRequestId": "req-out-fees-1",
                "fees": [
                    { "item": "装卸费", "amount": 120, "category": "out" },
                    { "item": "过磅费", "amount": 30, "category": "out", "paid": true },
                ],
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{outbound}");
    let out_no = outbound["outNo"].as_str().expect("outNo").to_string();
    assert_eq!(outbound["isPartial"].as_i64(), Some(1));

    let (status, fees) = ctx
        .get(
            &session,
            &format!(
                "/api/v1/fees?customerId={}&page=1&pageSize=10",
                fixed.customer_id
            ),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{fees}");
    let items = fees["items"].as_array().expect("items");
    assert_eq!(items.len(), 2, "{fees}");
    for fee in items {
        assert_eq!(fee["refNo"].as_str(), Some(out_no.as_str()));
        assert_eq!(fee["category"].as_str(), Some("out"));
        assert_eq!(fee["paid"].as_i64(), Some(1), "出库结算点应结清随单杂费");
    }

    let (boxes, cbm) = batch_remaining(&ctx, &session, &fixed, batch_id).await;
    assert_eq!(boxes, 5);
    assert!((cbm - 10.0).abs() < 0.01);
    let used_after = slot_used_total(&ctx, &session, &fixed).await;
    assert!((used_before - used_after - 10.0).abs() < 0.01, "两库位合计扣减 10 方");
}

#[tokio::test]
async fn bad_second_outbound_fee_rolls_back_outbound_slots_and_fees() {
    let ctx = setup().await;
    let session = login(&ctx).await;
    let fixed = fixtures(&ctx, &session).await;
    let batch_id = inbound_two_slots(&ctx, &session, &fixed).await;
    let used_before = slot_used_total(&ctx, &session, &fixed).await;

    let (status, body) = ctx
        .post(
            &session,
            "/api/v1/outbound",
            json!({
                "batchId": batch_id,
                "boxes": 5,
                "volumeCbm": 10.0,
                "clientRequestId": "req-out-bad-fee",
                "fees": [
                    { "item": "装卸费", "amount": 120, "category": "out" },
                    { "item": "过磅费", "amount": -5, "category": "out" },
                ],
            }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(
        body["message"].as_str().unwrap_or("").contains("过磅费"),
        "错误信息要点名具体项目：{body}"
    );
    assert_eq!(ctx.batch_count("req-out-bad-fee").await, 0);
    assert_eq!(ctx.fee_count().await, 0);
    let (boxes, _) = batch_remaining(&ctx, &session, &fixed, batch_id).await;
    assert_eq!(boxes, 10, "批次剩余不应变化");
    assert!((slot_used_total(&ctx, &session, &fixed).await - used_before).abs() < 0.001);
}

#[tokio::test]
async fn outbound_failure_writes_no_fee() {
    let ctx = setup().await;
    let session = login(&ctx).await;
    let fixed = fixtures(&ctx, &session).await;

    let (status, body) = ctx
        .post(
            &session,
            "/api/v1/outbound",
            json!({
                "batchId": 999999,
                "boxes": 1,
                "volumeCbm": 1.0,
                "clientRequestId": "req-out-no-batch",
                "fees": [{ "item": "装卸费", "amount": 120, "category": "out" }],
            }),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(ctx.batch_count("req-out-no-batch").await, 0);
    assert_eq!(ctx.fee_count().await, 0);
    let _ = &fixed;
}

#[tokio::test]
async fn outbound_retry_with_same_request_id_does_not_duplicate_fees() {
    let ctx = setup().await;
    let session = login(&ctx).await;
    let fixed = fixtures(&ctx, &session).await;
    let batch_id = inbound_two_slots(&ctx, &session, &fixed).await;

    let payload = json!({
        "batchId": batch_id,
        "boxes": 5,
        "volumeCbm": 10.0,
        "clientRequestId": "req-out-retry",
        "fees": [
            { "item": "装卸费", "amount": 120, "category": "out" },
            { "item": "打托费", "amount": 80, "category": "out" },
        ],
    });
    let (status, first) = ctx.post(&session, "/api/v1/outbound", payload.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{first}");
    let (status, second) = ctx.post(&session, "/api/v1/outbound", payload).await;
    assert_eq!(status, StatusCode::CREATED, "{second}");
    assert_eq!(first["id"], second["id"], "重试应返回同一出库单");
    assert_eq!(ctx.fee_count().await, 2, "重试不应重复计费");
    let (boxes, _) = batch_remaining(&ctx, &session, &fixed, batch_id).await;
    assert_eq!(boxes, 5, "剩余只扣一次");
}

#[tokio::test]
async fn outbound_without_fees_keeps_legacy_behaviour() {
    let ctx = setup().await;
    let session = login(&ctx).await;
    let fixed = fixtures(&ctx, &session).await;
    let batch_id = inbound_two_slots(&ctx, &session, &fixed).await;

    let (status, outbound) = ctx
        .post(
            &session,
            "/api/v1/outbound",
            json!({
                "batchId": batch_id,
                "boxes": 2,
                "volumeCbm": 4.0,
                "clientRequestId": "req-out-no-fees",
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{outbound}");
    assert_eq!(ctx.fee_count().await, 0);
    assert_eq!(outbound["boxes"].as_i64(), Some(2));
}
