//! 对账「出库明细」集成测试：一口价差额、部分收款、撤销收款、
//! 杂费挂单、作废单不计入汇总、文员可操作。

use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, HeaderMap, Method, Request, StatusCode};
use axum::response::Response;
use axum::Router;
use huarong_admin_server::app::{router, AppState};
use huarong_admin_server::config::Config;
use huarong_admin_server::{auth, db};
use http_body_util::BodyExt;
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
    clerk: Session,
}

impl Ctx {
    async fn new() -> Self {
        let pool = db::connect_in_memory().await.expect("memory sqlite");
        // 依次应用 0001~0008 迁移，顺带验证 0007 单号序列表与 0008 对账字段可顺序执行。
        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .expect("migrations");
        auth::ensure_admin(&pool, ADMIN_PASSWORD).await.expect("admin");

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
        let clerk = login(&app, "clerk", CLERK_PASSWORD).await;

        Self {
            app,
            admin,
            clerk,
        }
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
        let response = self.app.clone().oneshot(request).await.expect("router call");
        let status = response.status();
        (status, json_body(response).await)
    }

    async fn get(&self, path: &str) -> (StatusCode, Value) {
        self.call(&self.admin, Method::GET, path, None).await
    }

    async fn post(&self, path: &str, body: Value) -> (StatusCode, Value) {
        self.call(&self.admin, Method::POST, path, Some(body)).await
    }

    async fn patch(&self, path: &str, body: Value) -> (StatusCode, Value) {
        self.call(&self.admin, Method::PATCH, path, Some(body)).await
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

/// 客户（含费率）、品名、仓库与库位。
async fn fixtures(ctx: &Ctx, free_days: i64, unit_price: f64) -> (i64, i64, i64) {
    let (status, customer) = ctx
        .post(
            "/api/v1/customers",
            json!({ "code": "C001", "name": "对账客户", "alias": "对账", "contact": "张三" }),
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
            json!({ "code": "P001", "name": "测试品名", "density": 0.5 }),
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

    (customer_id, product_id, warehouse_id)
}

/// 入库 10 箱 / 10 方，并按指定日期整单出库；返回出库单 id。
async fn outbound_once(
    ctx: &Ctx,
    customer_id: i64,
    product_id: i64,
    warehouse_id: i64,
    inbound_at: &str,
    out_at: &str,
) -> i64 {
    let (status, batch) = ctx
        .post(
            "/api/v1/inbound",
            json!({
                "customerId": customer_id,
                "productId": product_id,
                "warehouseId": warehouse_id,
                "boxes": 10,
                "volumeCbm": 10.0,
                "inboundAt": inbound_at
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{batch}");
    let batch_id = batch["id"].as_i64().expect("batch id");

    let (status, out) = ctx
        .post(
            "/api/v1/outbound",
            json!({ "batchId": batch_id, "outAt": out_at }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{out}");
    out["id"].as_i64().expect("outbound id")
}

async fn lines(ctx: &Ctx, month: &str) -> Value {
    let (status, body) = ctx.get(&format!("/api/v1/recon/lines?month={month}")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

fn close(actual: Option<&Value>, expected: f64) -> bool {
    actual
        .and_then(Value::as_f64)
        .map(|value| (value - expected).abs() < 0.001)
        .unwrap_or(false)
}

#[tokio::test]
async fn settle_override_recalculates_diff() {
    let ctx = Ctx::new().await;
    let (customer_id, product_id, warehouse_id) = fixtures(&ctx, 2, 2.0).await;
    // 免租 2 天，存放 5 天 → 计费 3 天 × 10 方 × 2 元 = 60 元。
    let outbound_id = outbound_once(
        &ctx,
        customer_id,
        product_id,
        warehouse_id,
        "2026-03-01",
        "2026-03-06",
    )
    .await;

    let body = lines(&ctx, "2026-03").await;
    assert_eq!(body["lines"].as_array().expect("lines").len(), 1, "{body}");
    let line = &body["lines"][0];
    assert_eq!(line["outboundId"], outbound_id);
    assert_eq!(line["rateName"], "标准仓租");
    assert_eq!(line["warehouseCode"], "WH-A");
    assert!(close(Some(&line["systemRent"]), 60.0), "{line}");

    // 原因必填。
    let (status, denied) = ctx
        .patch(
            &format!("/api/v1/recon/lines/{outbound_id}/settle"),
            json!({ "amount": 50 }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{denied}");

    let (status, adjusted) = ctx
        .patch(
            &format!("/api/v1/recon/lines/{outbound_id}/settle"),
            json!({ "amount": 50, "reason": "老客户让利" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{adjusted}");
    assert!(close(Some(&adjusted["systemRent"]), 60.0), "系统仓租不可改: {adjusted}");
    assert!(close(Some(&adjusted["settleAmount"]), 50.0), "{adjusted}");
    assert!(close(Some(&adjusted["diff"]), 10.0), "差额应为系统仓租-结算金额: {adjusted}");
    assert_eq!(adjusted["overrideBy"], "admin");
    assert_eq!(adjusted["overrideReason"], "老客户让利");

    let body = lines(&ctx, "2026-03").await;
    let totals = &body["totals"];
    assert_eq!(totals["count"], 1);
    assert!(close(Some(&totals["systemRent"]), 60.0), "{totals}");
    assert!(close(Some(&totals["settleAmount"]), 50.0), "{totals}");
    assert!(close(Some(&totals["diff"]), 10.0), "{totals}");

    // 恢复系统金额：清空覆盖，差额归零。
    let (status, restored) = ctx
        .patch(
            &format!("/api/v1/recon/lines/{outbound_id}/settle"),
            json!({ "amount": null }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{restored}");
    assert!(restored["overrideAmount"].is_null(), "{restored}");
    assert!(close(Some(&restored["settleAmount"]), 60.0), "{restored}");
    assert!(close(Some(&restored["diff"]), 0.0), "{restored}");
}

#[tokio::test]
async fn partial_receipt_and_reversal_track_unreceived() {
    let ctx = Ctx::new().await;
    let (customer_id, product_id, warehouse_id) = fixtures(&ctx, 0, 2.0).await;
    // 存放 2 天 × 10 方 × 2 元 = 40 元。
    let outbound_id = outbound_once(
        &ctx,
        customer_id,
        product_id,
        warehouse_id,
        "2026-04-01",
        "2026-04-03",
    )
    .await;

    let (status, partial) = ctx
        .post(
            &format!("/api/v1/recon/lines/{outbound_id}/receipt"),
            json!({ "amount": 15, "clientRequestId": "receipt-001" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{partial}");
    assert!(close(Some(&partial["receivedAmount"]), 15.0), "{partial}");
    assert_eq!(partial["settled"], false, "{partial}");
    assert!(partial["receivedAt"].as_str().is_some(), "{partial}");

    let body = lines(&ctx, "2026-04").await;
    assert!(close(Some(&body["totals"]["unreceived"]), 25.0), "{body}");
    assert!(close(Some(&body["totals"]["receivedAmount"]), 15.0), "{body}");

    // 同一幂等键重放不重复入账。
    let (status, replay) = ctx
        .post(
            &format!("/api/v1/recon/lines/{outbound_id}/receipt"),
            json!({ "amount": 15, "clientRequestId": "receipt-001" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{replay}");
    assert!(close(Some(&replay["receivedAmount"]), 15.0), "{replay}");

    // 超出未收金额被拒。
    let (status, over) = ctx
        .post(
            &format!("/api/v1/recon/lines/{outbound_id}/receipt"),
            json!({ "amount": 30 }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{over}");

    // 收清剩余部分。
    let (status, done) = ctx
        .post(
            &format!("/api/v1/recon/lines/{outbound_id}/receipt"),
            json!({ "amount": 25 }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{done}");
    assert_eq!(done["settled"], true, "{done}");
    assert!(close(Some(&done["receivedAmount"]), 40.0), "{done}");

    // 撤销收款：未收金额恢复，软撤销后不可重复撤销。
    let (status, reversed) = ctx
        .call(
            &ctx.admin,
            Method::DELETE,
            &format!("/api/v1/recon/lines/{outbound_id}/receipt"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{reversed}");
    assert!(close(Some(&reversed["receivedAmount"]), 0.0), "{reversed}");
    assert_eq!(reversed["settled"], false, "{reversed}");
    assert!(reversed["receivedAt"].is_null(), "{reversed}");

    let body = lines(&ctx, "2026-04").await;
    assert!(close(Some(&body["totals"]["unreceived"]), 40.0), "{body}");

    let (status, again) = ctx
        .call(
            &ctx.admin,
            Method::DELETE,
            &format!("/api/v1/recon/lines/{outbound_id}/receipt"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{again}");
}

#[tokio::test]
async fn outbound_fee_counts_into_line_and_bill() {
    let ctx = Ctx::new().await;
    let (customer_id, product_id, warehouse_id) = fixtures(&ctx, 0, 2.0).await;
    let outbound_id = outbound_once(
        &ctx,
        customer_id,
        product_id,
        warehouse_id,
        "2026-05-01",
        "2026-05-03",
    )
    .await;

    let (status, fee) = ctx
        .post(
            "/api/v1/fees",
            json!({
                "customerId": customer_id,
                "category": "out",
                "item": "装卸费",
                "amount": 100,
                "feeDate": "2026-05-03",
                "outboundId": outbound_id
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{fee}");
    assert_eq!(fee["outboundId"], outbound_id, "{fee}");

    let body = lines(&ctx, "2026-05").await;
    let line = &body["lines"][0];
    assert!(close(Some(&line["feeTotal"]), 100.0), "{line}");
    assert!(close(Some(&line["feeUnpaid"]), 100.0), "{line}");
    assert!(close(Some(&body["totals"]["feeTotal"]), 100.0), "{body}");

    // 挂到别的客户的出库单被拒。
    let (status, other) = ctx
        .post(
            "/api/v1/customers",
            json!({ "code": "C002", "name": "另一个客户" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{other}");
    let other_id = other["id"].as_i64().expect("customer id");
    let (status, denied) = ctx
        .post(
            "/api/v1/fees",
            json!({
                "customerId": other_id,
                "category": "out",
                "item": "装卸费",
                "amount": 10,
                "feeDate": "2026-05-03",
                "outboundId": outbound_id
            }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{denied}");

    // 账单预览：仓租明细 + 杂费明细 + 合计。
    let (status, bill) = ctx
        .get(&format!("/api/v1/reports/settlement?outboundId={outbound_id}"))
        .await;
    assert_eq!(status, StatusCode::OK, "{bill}");
    assert_eq!(bill["outNo"], line["outNo"]);
    assert!(close(Some(&bill["systemRent"]), 40.0), "{bill}");
    assert!(close(Some(&bill["settleAmount"]), 40.0), "{bill}");
    assert_eq!(bill["fees"].as_array().expect("fees").len(), 1, "{bill}");
    assert!(close(Some(&bill["feeTotal"]), 100.0), "{bill}");
    assert!(close(Some(&bill["total"]), 140.0), "应收合计=结算+应收杂费: {bill}");
    assert!(close(Some(&bill["unreceived"]), 140.0), "{bill}");
}

#[tokio::test]
async fn void_outbound_keeps_status_but_skips_totals() {
    let ctx = Ctx::new().await;
    let (customer_id, product_id, warehouse_id) = fixtures(&ctx, 0, 2.0).await;
    let kept = outbound_once(
        &ctx,
        customer_id,
        product_id,
        warehouse_id,
        "2026-06-01",
        "2026-06-02",
    )
    .await;

    // 第二张出库单用于作废。
    let (status, batch) = ctx
        .post(
            "/api/v1/inbound",
            json!({
                "customerId": customer_id,
                "productId": product_id,
                "warehouseId": warehouse_id,
                "boxes": 5,
                "volumeCbm": 5.0,
                "inboundAt": "2026-06-01"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{batch}");
    let batch_id = batch["id"].as_i64().expect("batch id");
    let (status, second) = ctx
        .post(
            "/api/v1/outbound",
            json!({ "batchId": batch_id, "outAt": "2026-06-03" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{second}");
    let void_id = second["id"].as_i64().expect("outbound id");

    let (status, _) = ctx
        .post(
            &format!("/api/v1/outbound/{void_id}/void"),
            json!({ "password": ADMIN_PASSWORD }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let body = lines(&ctx, "2026-06").await;
    let all = body["lines"].as_array().expect("lines");
    assert_eq!(all.len(), 2, "作废单仍应出现在明细里: {body}");
    let voided = all
        .iter()
        .find(|line| line["outboundId"] == void_id)
        .expect("voided line");
    assert_eq!(voided["status"], "void", "{voided}");
    let active = all
        .iter()
        .find(|line| line["outboundId"] == kept)
        .expect("active line");
    assert_eq!(active["status"], "confirmed", "{active}");

    // 汇总只算生效单：1 笔、仓租 20 元。
    let totals = &body["totals"];
    assert_eq!(totals["count"], 1, "{totals}");
    assert!(close(Some(&totals["systemRent"]), 20.0), "{totals}");

    // 作废单不可改一口价、不可收款。
    let (status, denied) = ctx
        .patch(
            &format!("/api/v1/recon/lines/{void_id}/settle"),
            json!({ "amount": 1, "reason": "作废单" }),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{denied}");
    let (status, denied) = ctx
        .post(
            &format!("/api/v1/recon/lines/{void_id}/receipt"),
            json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{denied}");
}

#[tokio::test]
async fn clerk_can_operate_recon_lines() {
    let ctx = Ctx::new().await;
    let (customer_id, product_id, warehouse_id) = fixtures(&ctx, 0, 2.0).await;
    let outbound_id = outbound_once(
        &ctx,
        customer_id,
        product_id,
        warehouse_id,
        "2026-07-01",
        "2026-07-03",
    )
    .await;

    let (status, body) = ctx
        .call(&ctx.clerk, Method::GET, "/api/v1/recon/lines?month=2026-07", None)
        .await;
    assert_eq!(status, StatusCode::OK, "文员可读明细: {body}");

    let (status, adjusted) = ctx
        .call(
            &ctx.clerk,
            Method::PATCH,
            &format!("/api/v1/recon/lines/{outbound_id}/settle"),
            Some(json!({ "amount": 30, "reason": "文员操作一口价" })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "文员可改一口价: {adjusted}");
    assert_eq!(adjusted["overrideBy"], "clerk");
    assert!(close(Some(&adjusted["diff"]), 10.0), "{adjusted}");

    let (status, receipt) = ctx
        .call(
            &ctx.clerk,
            Method::POST,
            &format!("/api/v1/recon/lines/{outbound_id}/receipt"),
            Some(json!({ "amount": 10 })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "文员可标记已收: {receipt}");
    assert!(close(Some(&receipt["receivedAmount"]), 10.0), "{receipt}");

    let (status, reversed) = ctx
        .call(
            &ctx.clerk,
            Method::DELETE,
            &format!("/api/v1/recon/lines/{outbound_id}/receipt"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "文员可撤销收款: {reversed}");
    assert!(close(Some(&reversed["receivedAmount"]), 0.0), "{reversed}");

    // 写接口仍校验 CSRF：缺失时 403。
    let request = Request::builder()
        .method(Method::PATCH)
        .uri(format!("/api/v1/recon/lines/{outbound_id}/settle"))
        .header(header::CONTENT_TYPE, "application/json")
        .header(
            header::COOKIE,
            format!("huarong_session={}", ctx.clerk.session),
        )
        .body(Body::from(
            json!({ "amount": 1, "reason": "缺少 CSRF" }).to_string(),
        ))
        .expect("request");
    let response = ctx.app.clone().oneshot(request).await.expect("call");
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}
