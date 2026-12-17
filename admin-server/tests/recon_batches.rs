//! 对账「按批次」视图与批次账单集成测试：
//! 父行合计等于子行合计、作废单展示但不计合计、免租边界不变、账单逐单加总、文员可读。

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
}

impl Ctx {
    async fn new() -> Self {
        let pool: SqlitePool = db::connect_in_memory().await.expect("memory sqlite");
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

/// 入库 10 箱 / 10 方，返回批次 id。
async fn inbound_batch(
    ctx: &Ctx,
    customer_id: i64,
    product_id: i64,
    warehouse_id: i64,
    inbound_at: &str,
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
    batch["id"].as_i64().expect("batch id")
}

/// 按箱数/体积部分出库。
async fn partial_outbound(ctx: &Ctx, batch_id: i64, boxes: i64, cbm: f64, out_at: &str) -> i64 {
    let (status, out) = ctx
        .post(
            "/api/v1/outbound",
            json!({ "batchId": batch_id, "boxes": boxes, "volumeCbm": cbm, "outAt": out_at }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{out}");
    out["id"].as_i64().expect("outbound id")
}

async fn batches(ctx: &Ctx, month: &str) -> Value {
    let (status, body) = ctx
        .get(&format!("/api/v1/recon/batches?month={month}"))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

fn close(actual: Option<&Value>, expected: f64) -> bool {
    actual
        .and_then(Value::as_f64)
        .map(|value| (value - expected).abs() < 0.001)
        .unwrap_or(false)
}

fn num(value: &Value) -> f64 {
    value.as_f64().unwrap_or(f64::NAN)
}

/// 父行合计必须等于子行合计：逐单四舍五入后相加，不按批次总量重新计价。
#[tokio::test]
async fn batch_parent_totals_equal_child_sum() {
    let ctx = Ctx::new().await;
    let (customer_id, product_id, warehouse_id) = fixtures(&ctx, 2, 2.0).await;
    let batch_id = inbound_batch(&ctx, customer_id, product_id, warehouse_id, "2026-03-01").await;

    // 第 1 段：在库 2 天 → 计费 0；第 2 段：在库 6 天 → 计费 4 天 × 5 方 × 2 元 = 40 元。
    let first = partial_outbound(&ctx, batch_id, 5, 5.0, "2026-03-03").await;
    let second = partial_outbound(&ctx, batch_id, 5, 5.0, "2026-03-07").await;

    let (status, fee) = ctx
        .post(
            "/api/v1/fees",
            json!({
                "customerId": customer_id,
                "category": "out",
                "item": "装卸费",
                "amount": 30,
                "feeDate": "2026-03-03",
                "outboundId": first
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{fee}");

    let body = batches(&ctx, "2026-03").await;
    let batch = &body["batches"][0];
    let lines = batch["lines"].as_array().expect("lines");
    assert_eq!(lines.len(), 2, "两段出库都应在批次下: {batch}");
    assert_eq!(batch["batchId"], batch_id, "{batch}");
    assert_eq!(batch["outboundCount"], 2, "{batch}");
    assert_eq!(batch["voidCount"], 0, "{batch}");
    assert_eq!(lines[0]["outboundId"], first, "{batch}");
    assert_eq!(lines[1]["outboundId"], second, "{batch}");

    assert!(close(Some(&lines[0]["systemRent"]), 0.0), "免租期内不计费: {batch}");
    assert!(close(Some(&lines[1]["systemRent"]), 40.0), "{batch}");

    // 父行 = 子行合计（逐笔已经四舍五入）。
    let sum_settle: f64 = lines.iter().map(|line| num(&line["settleAmount"])).sum();
    let sum_rent: f64 = lines.iter().map(|line| num(&line["systemRent"])).sum();
    let sum_fee: f64 = lines.iter().map(|line| num(&line["feeTotal"])).sum();
    assert!(close(Some(&batch["settleAmount"]), sum_settle), "{batch}");
    assert!(close(Some(&batch["systemRent"]), sum_rent), "{batch}");
    assert!(close(Some(&batch["feeTotal"]), sum_fee), "{batch}");
    assert!(close(Some(&batch["settleAmount"]), 40.0), "{batch}");
    assert!(close(Some(&batch["feeTotal"]), 30.0), "{batch}");
    assert!(close(Some(&batch["volumeCbm"]), 10.0), "{batch}");
    // 未收租金只算结算金额，不含杂费（杂费未收单独统计）。
    assert!(close(Some(&batch["unreceived"]), 40.0), "{batch}");
    assert!(close(Some(&batch["feeUnpaid"]), 30.0), "{batch}");
    assert!(close(Some(&body["totals"]["settleAmount"]), 40.0), "{body}");
    assert!(close(Some(&body["totals"]["batchCount"].clone()), 1.0), "{body}");
    // 在库余量已全部出库，预估为 0 且不进入未收。
    assert!(close(Some(&batch["remainingCbm"]), 0.0), "{batch}");
    assert!(close(Some(&batch["pendingRent"]), 0.0), "{batch}");
}

/// 批次账单：金额全部来自子单账单，合计行满足「子单结算 + 杂费 = 本批应收」。
#[tokio::test]
async fn batch_bill_sums_child_bills_without_repricing() {
    let ctx = Ctx::new().await;
    let (customer_id, product_id, warehouse_id) = fixtures(&ctx, 0, 2.0).await;
    let batch_id = inbound_batch(&ctx, customer_id, product_id, warehouse_id, "2026-04-01").await;

    // 两段各 5 方：5 天 × 5 × 2 = 50；3 天 × 5 × 2 = 30。
    let first = partial_outbound(&ctx, batch_id, 5, 5.0, "2026-04-06").await;
    let second = partial_outbound(&ctx, batch_id, 5, 5.0, "2026-04-04").await;

    let (status, _) = ctx
        .post(
            "/api/v1/fees",
            json!({
                "customerId": customer_id,
                "category": "out",
                "item": "装卸费",
                "amount": 20,
                "feeDate": "2026-04-06",
                "outboundId": first
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);

    // 第二段改一口价 25（少收 5 元），批次账单必须用覆盖后的金额加总。
    let (status, adjusted) = ctx
        .patch(
            &format!("/api/v1/recon/lines/{second}/settle"),
            json!({ "amount": 25, "reason": "老客户让利" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{adjusted}");

    let (status, bill) = ctx
        .get(&format!(
            "/api/v1/reports/settlement/batch?batchId={batch_id}&month=2026-04"
        ))
        .await;
    assert_eq!(status, StatusCode::OK, "{bill}");
    let lines = bill["lines"].as_array().expect("lines");
    assert_eq!(lines.len(), 2, "{bill}");

    let child_total: f64 = lines.iter().map(|line| num(&line["total"])).sum();
    assert!(close(Some(&bill["systemRent"]), 80.0), "{bill}");
    assert!(close(Some(&bill["settleAmount"]), 75.0), "50 + 覆盖 25: {bill}");
    assert!(close(Some(&bill["diff"]), 5.0), "{bill}");
    assert!(close(Some(&bill["feeTotal"]), 20.0), "{bill}");
    assert!(close(Some(&bill["total"]), 95.0), "{bill}");
    assert!(close(Some(&bill["total"]), child_total), "批次应收 = 子单应收合计: {bill}");
    assert!(close(Some(&bill["unreceived"]), 95.0), "{bill}");
    // 口径校验：子单结算合计 + 杂费 = 本批应收。
    assert!(
        close(
            Some(&json!(num(&bill["settleAmount"]) + num(&bill["feeTotal"]))),
            num(&bill["total"])
        ),
        "{bill}"
    );
    assert_eq!(bill["month"], "2026-04", "{bill}");
    assert!(bill["pendingRent"].as_f64().is_some(), "{bill}");
}

/// 作废单保留在批次里展示，但父行、合计与账单都不计金额。
#[tokio::test]
async fn void_outbound_keeps_row_but_skips_batch_totals() {
    let ctx = Ctx::new().await;
    let (customer_id, product_id, warehouse_id) = fixtures(&ctx, 0, 2.0).await;
    let batch_id = inbound_batch(&ctx, customer_id, product_id, warehouse_id, "2026-05-01").await;

    let kept = partial_outbound(&ctx, batch_id, 5, 5.0, "2026-05-03").await;
    let voided = partial_outbound(&ctx, batch_id, 5, 5.0, "2026-05-04").await;

    let (status, _) = ctx
        .post(
            &format!("/api/v1/outbound/{voided}/void"),
            json!({ "password": ADMIN_PASSWORD }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let body = batches(&ctx, "2026-05").await;
    let batch = &body["batches"][0];
    let lines = batch["lines"].as_array().expect("lines");
    assert_eq!(lines.len(), 2, "作废单仍应展示: {batch}");
    assert_eq!(batch["outboundCount"], 2, "{batch}");
    assert_eq!(batch["voidCount"], 1, "{batch}");
    // 只有第一段（2 天 × 5 方 × 2 元 = 20 元）计入。
    assert!(close(Some(&batch["settleAmount"]), 20.0), "{batch}");
    assert!(close(Some(&batch["unreceived"]), 20.0), "{batch}");
    assert!(close(Some(&body["totals"]["settleAmount"]), 20.0), "{body}");
    assert!(close(Some(&body["totals"]["voidCount"].clone()), 1.0), "{body}");
    let void_line = lines
        .iter()
        .find(|line| line["outboundId"] == json!(voided))
        .expect("作废行");
    assert_eq!(void_line["status"], "void", "{void_line}");
    assert_eq!(
        lines
            .iter()
            .find(|line| line["outboundId"] == json!(kept))
            .expect("有效行")["status"],
        "confirmed"
    );

    let (status, bill) = ctx
        .get(&format!(
            "/api/v1/reports/settlement/batch?batchId={batch_id}&month=2026-05"
        ))
        .await;
    assert_eq!(status, StatusCode::OK, "{bill}");
    assert_eq!(bill["lines"].as_array().expect("bill lines").len(), 2, "{bill}");
    assert_eq!(bill["voidCount"], 1, "{bill}");
    assert_eq!(
        bill["voidNos"].as_array().expect("void nos").len(),
        1,
        "作废单号单列: {bill}"
    );
    assert!(close(Some(&bill["settleAmount"]), 20.0), "{bill}");
    assert!(close(Some(&bill["total"]), 20.0), "{bill}");
}

/// 免租边界不变：恰好等于免租天数不计费，多一天按一天计。
#[tokio::test]
async fn free_days_boundary_stays_unchanged() {
    let ctx = Ctx::new().await;
    let (customer_id, product_id, warehouse_id) = fixtures(&ctx, 3, 10.0).await;

    let zero_batch = inbound_batch(&ctx, customer_id, product_id, warehouse_id, "2026-06-01").await;
    // 在库正好 3 天（= 免租）→ 计费 0。
    partial_outbound(&ctx, zero_batch, 10, 10.0, "2026-06-04").await;

    let paid_batch = inbound_batch(&ctx, customer_id, product_id, warehouse_id, "2026-06-10").await;
    // 在库 4 天 → 计费 1 天 × 10 方 × 10 元 = 100 元。
    partial_outbound(&ctx, paid_batch, 10, 10.0, "2026-06-14").await;

    let body = batches(&ctx, "2026-06").await;
    let rows = body["batches"].as_array().expect("batches");
    assert_eq!(rows.len(), 2, "{body}");
    let zero = rows
        .iter()
        .find(|row| row["batchId"] == json!(zero_batch))
        .expect("免租批次");
    let paid = rows
        .iter()
        .find(|row| row["batchId"] == json!(paid_batch))
        .expect("计费批次");
    assert!(close(Some(&zero["settleAmount"]), 0.0), "免租边界不变: {zero}");
    assert!(close(Some(&paid["settleAmount"]), 100.0), "{paid}");
    assert!(close(Some(&body["totals"]["settleAmount"]), 100.0), "{body}");
}

/// 文员可读批次视图与批次账单。
#[tokio::test]
async fn clerk_can_read_batch_view() {
    let ctx = Ctx::new().await;
    let (customer_id, product_id, warehouse_id) = fixtures(&ctx, 0, 2.0).await;
    let batch_id = inbound_batch(&ctx, customer_id, product_id, warehouse_id, "2026-07-01").await;
    partial_outbound(&ctx, batch_id, 10, 10.0, "2026-07-02").await;

    let clerk = login(&ctx.app, "clerk", CLERK_PASSWORD).await;
    let (status, body) = ctx
        .call(
            &clerk,
            Method::GET,
            "/api/v1/recon/batches?month=2026-07",
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["batches"].as_array().expect("batches").len(), 1, "{body}");

    let (status, bill) = ctx
        .call(
            &clerk,
            Method::GET,
            &format!("/api/v1/reports/settlement/batch?batchId={batch_id}&month=2026-07"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{bill}");
    assert!(close(Some(&bill["settleAmount"]), 20.0), "{bill}");
}
