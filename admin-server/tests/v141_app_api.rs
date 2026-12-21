//! v1.4.1 现场端补充接口的集成测试：
//! 密码门校验、最近录入删除（释放库位）、改单按档案选唛头、现场杂费已付标记。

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

    async fn patch(&self, session: &Session, path: &str, body: Value) -> (StatusCode, Value) {
        self.call(session, Method::PATCH, path, Some(body)).await
    }

    async fn delete(&self, session: &Session, path: &str, body: Value) -> (StatusCode, Value) {
        self.call(session, Method::DELETE, path, Some(body)).await
    }

    async fn session_rows(&self) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM sys_session")
            .fetch_one(&self.pool)
            .await
            .expect("session count")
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
    slot_id: i64,
}

async fn fixtures(ctx: &Ctx, session: &Session) -> Fixture {
    let (status, customer) = ctx
        .post(
            session,
            "/api/v1/customers",
            json!({ "code": "C001", "name": "测试客户" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{customer}");
    let customer_id = customer["id"].as_i64().expect("customer");

    let (status, _) = ctx
        .post(
            session,
            &format!("/api/v1/customers/{customer_id}/rates"),
            json!({ "name": "标准仓租", "unitPrice": 2.0, "freeDays": 0, "billingUnit": "cbm_day", "isDefault": true }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);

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

    let (status, slot) = ctx
        .post(
            session,
            &format!("/api/v1/warehouses/{warehouse_id}/slots"),
            json!({ "code": "A-01", "capacityCbm": 50, "maxWeightTon": 50 }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{slot}");
    let slot_id = slot["id"].as_i64().expect("slot");

    Fixture {
        customer_id,
        product_id,
        warehouse_id,
        slot_id,
    }
}

async fn inbound(ctx: &Ctx, session: &Session, fixed: &Fixture, boxes: i64, cbm: f64) -> i64 {
    let (status, batch) = ctx
        .post(
            session,
            "/api/v1/inbound",
            json!({
                "customerId": fixed.customer_id,
                "productId": fixed.product_id,
                "warehouseId": fixed.warehouse_id,
                "boxes": boxes,
                "volumeCbm": cbm,
                "slots": [{ "slotId": fixed.slot_id, "boxes": boxes, "volumeCbm": cbm }],
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{batch}");
    batch["id"].as_i64().expect("batch id")
}

async fn slot_used(ctx: &Ctx, session: &Session, fixed: &Fixture) -> f64 {
    let (status, slots) = ctx
        .get(
            session,
            &format!("/api/v1/warehouses/{}/slots", fixed.warehouse_id),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{slots}");
    slots
        .as_array()
        .expect("slots")
        .iter()
        .find(|slot| slot["id"].as_i64() == Some(fixed.slot_id))
        .and_then(|slot| slot["usedCbm"].as_f64())
        .expect("usedCbm")
}

#[tokio::test]
async fn verify_password_gate_rejects_wrong_password_without_new_session() {
    let ctx = setup().await;
    let admin = login(&ctx, "admin", ADMIN_PASSWORD).await;
    let before = ctx.session_rows().await;

    let (status, body) = ctx
        .post(
            &admin,
            "/api/v1/auth/verify-password",
            json!({ "password": "wrong-password" }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["code"], "BAD_REQUEST");
    assert!(body["message"].as_str().unwrap_or("").contains("密码错误"));

    let (status, body) = ctx
        .post(
            &admin,
            "/api/v1/auth/verify-password",
            json!({ "password": "" }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");

    let (status, body) = ctx
        .post(
            &admin,
            "/api/v1/auth/verify-password",
            json!({ "password": ADMIN_PASSWORD }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["ok"], true);

    // 只校验密码，不新建会话；已有会话数保持不变。
    assert_eq!(ctx.session_rows().await, before);
}

#[tokio::test]
async fn verify_password_requires_login() {
    let ctx = setup().await;
    let response = ctx
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/verify-password")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "password": ADMIN_PASSWORD }).to_string()))
                .unwrap(),
        )
        .await
        .expect("router");
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn delete_batch_requires_password_and_releases_slot() {
    let ctx = setup().await;
    let admin = login(&ctx, "admin", ADMIN_PASSWORD).await;
    let fixed = fixtures(&ctx, &admin).await;
    let batch_id = inbound(&ctx, &admin, &fixed, 5, 10.0).await;
    assert_eq!(slot_used(&ctx, &admin, &fixed).await, 10.0);

    let (status, body) = ctx
        .delete(
            &admin,
            &format!("/api/v1/batches/{batch_id}"),
            json!({ "password": "wrong-password" }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    let (status, body) = ctx
        .get(&admin, "/api/v1/inbound?page=1&pageSize=10")
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["total"], 1, "密码错误不应删除单据");

    let (status, body) = ctx
        .delete(
            &admin,
            &format!("/api/v1/batches/{batch_id}"),
            json!({ "password": ADMIN_PASSWORD }),
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    assert_eq!(slot_used(&ctx, &admin, &fixed).await, 0.0);
    let (_, body) = ctx
        .get(&admin, "/api/v1/inbound?page=1&pageSize=10")
        .await;
    assert_eq!(body["total"], 0);

    let (status, _) = ctx
        .delete(
            &admin,
            &format!("/api/v1/batches/{batch_id}"),
            json!({ "password": ADMIN_PASSWORD }),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn delete_batch_rejects_batch_with_outbound_records() {
    let ctx = setup().await;
    let admin = login(&ctx, "admin", ADMIN_PASSWORD).await;
    let fixed = fixtures(&ctx, &admin).await;
    let batch_id = inbound(&ctx, &admin, &fixed, 5, 10.0).await;
    let (status, body) = ctx
        .post(
            &admin,
            "/api/v1/outbound",
            json!({ "batchId": batch_id, "boxes": 1 }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");

    let (status, body) = ctx
        .delete(
            &admin,
            &format!("/api/v1/batches/{batch_id}"),
            json!({ "password": ADMIN_PASSWORD }),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert!(body["message"].as_str().unwrap_or("").contains("不能删除"));
}

#[tokio::test]
async fn update_batch_uses_archive_short_code_when_mark_id_given() {
    let ctx = setup().await;
    let admin = login(&ctx, "admin", ADMIN_PASSWORD).await;
    let fixed = fixtures(&ctx, &admin).await;
    let batch_id = inbound(&ctx, &admin, &fixed, 5, 10.0).await;

    let (status, mark) = ctx
        .post(
            &admin,
            "/api/v1/marks",
            json!({
                "shortCode": "MK-01",
                "customerId": fixed.customer_id,
                "markText": "客户唛头原文\n第二行"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{mark}");
    let mark_id = mark["id"].as_i64().expect("mark id");

    let (status, body) = ctx
        .patch(
            &admin,
            &format!("/api/v1/batches/{batch_id}"),
            json!({ "markId": mark_id, "markNo": "手填的错唛头" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["markId"].as_i64(), Some(mark_id));
    assert_eq!(body["markNo"], "MK-01", "改单唛头必须取档案短码");

    // 别的客户的档案不能挂到本批次上。
    let (status, other) = ctx
        .post(
            &admin,
            "/api/v1/customers",
            json!({ "code": "C002", "name": "其他客户" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{other}");
    let other_id = other["id"].as_i64().expect("customer");
    let (status, other_mark) = ctx
        .post(
            &admin,
            "/api/v1/marks",
            json!({ "shortCode": "MK-02", "customerId": other_id, "markText": "别人的唛头" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{other_mark}");
    let (status, body) = ctx
        .patch(
            &admin,
            &format!("/api/v1/batches/{batch_id}"),
            json!({ "markId": other_mark["id"] }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
}

#[tokio::test]
async fn clerk_can_create_scene_fee_and_paid_flag_is_kept() {
    let ctx = setup().await;
    let admin = login(&ctx, "admin", ADMIN_PASSWORD).await;
    let fixed = fixtures(&ctx, &admin).await;
    let clerk = login(&ctx, "clerk", CLERK_PASSWORD).await;

    let (status, paid) = ctx
        .post(
            &clerk,
            "/api/v1/fees",
            json!({
                "customerId": fixed.customer_id,
                "item": "装卸费",
                "amount": 200,
                "category": "out",
                "feeDate": "2026-01-01",
                "paid": true,
                "refNo": "OUT-TEST"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{paid}");
    assert_eq!(paid["paid"].as_i64(), Some(1));
    assert_eq!(paid["paidAmount"].as_f64(), Some(200.0));

    let (status, unpaid) = ctx
        .post(
            &clerk,
            "/api/v1/fees",
            json!({
                "customerId": fixed.customer_id,
                "item": "叉车使用费",
                "amount": 150,
                "category": "out",
                "feeDate": "2026-01-01",
                "paid": false
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{unpaid}");
    assert_eq!(unpaid["paid"].as_i64(), Some(0));
    assert_eq!(unpaid["paidAmount"].as_f64(), Some(0.0));

    let (status, body) = ctx
        .get(
            &admin,
            &format!("/api/v1/fees?customerId={}&paid=0&pageSize=50", fixed.customer_id),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["total"], 1, "已付杂费不应出现在未付列表：{body}");
    assert_eq!(body["items"][0]["item"], "叉车使用费");
}
