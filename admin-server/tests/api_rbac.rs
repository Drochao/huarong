//! 鉴权与 RBAC 集成测试：直接驱动 axum Router + 内存 SQLite。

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

struct TestCtx {
    app: Router,
    pool: SqlitePool,
}

#[derive(Clone)]
struct Session {
    session: String,
    csrf: String,
}

impl TestCtx {
    async fn new() -> Self {
        let pool = db::connect_in_memory().await.expect("connect memory sqlite");
        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .expect("run migrations");
        auth::ensure_admin(&pool, ADMIN_PASSWORD)
            .await
            .expect("seed admin");

        let hash = auth::hash_password(CLERK_PASSWORD).expect("hash clerk password");
        let now = "2026-01-01T00:00:00Z";
        sqlx::query(
            "INSERT INTO sys_user \
             (username, password_hash, display_name, role, status, created_at, updated_at) \
             VALUES ('clerk', ?, '李倩', 'clerk', 'active', ?, ?)",
        )
        .bind(hash)
        .bind(now)
        .bind(now)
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

        Self {
            app: router(state),
            pool,
        }
    }

    async fn call(&self, request: Request<Body>) -> Response {
        self.app
            .clone()
            .oneshot(request)
            .await
            .expect("router call")
    }

    async fn user_id(&self, username: &str) -> i64 {
        sqlx::query_scalar("SELECT id FROM sys_user WHERE username = ?")
            .bind(username)
            .fetch_one(&self.pool)
            .await
            .expect("user id")
    }
}

fn build_request(
    method: Method,
    path: &str,
    session: Option<&Session>,
    with_csrf: bool,
    body: Option<Value>,
) -> Request<Body> {
    let mut builder = Request::builder().method(method).uri(path);
    if body.is_some() {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
    }
    if let Some(session) = session {
        builder = builder.header(header::COOKIE, format!("huarong_session={}", session.session));
        if with_csrf {
            builder = builder.header("X-CSRF-Token", session.csrf.clone());
        }
    }
    let body = body
        .map(|value| Body::from(value.to_string()))
        .unwrap_or_else(Body::empty);
    builder.body(body).expect("build request")
}

fn set_cookie_token(headers: &HeaderMap, name: &str) -> Option<String> {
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

async fn login(ctx: &TestCtx, username: &str, password: &str) -> Response {
    ctx.call(build_request(
        Method::POST,
        "/api/v1/auth/login",
        None,
        false,
        Some(json!({ "username": username, "password": password })),
    ))
    .await
}

async fn login_ok(ctx: &TestCtx, username: &str, password: &str) -> Session {
    let response = login(ctx, username, password).await;
    assert_eq!(response.status(), StatusCode::OK, "login should succeed");
    let headers = response.headers().clone();
    Session {
        session: set_cookie_token(&headers, "huarong_session").expect("session cookie"),
        csrf: set_cookie_token(&headers, "huarong_csrf").expect("csrf cookie"),
    }
}

#[tokio::test]
async fn login_returns_role_and_permissions() {
    let ctx = TestCtx::new().await;
    let response = login(&ctx, "admin", ADMIN_PASSWORD).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert!(set_cookie_token(response.headers(), "huarong_session").is_some());
    assert!(set_cookie_token(response.headers(), "huarong_csrf").is_some());

    let body = json_body(response).await;
    assert_eq!(body["user"]["role"], "admin");
    let permissions = body["user"]["permissions"]
        .as_array()
        .expect("permissions array");
    assert!(permissions.iter().any(|p| p == "user:write"));
    assert!(permissions.iter().any(|p| p == "stocktake:view"));
}

#[tokio::test]
async fn login_fails_with_wrong_password() {
    let ctx = TestCtx::new().await;
    let response = login(&ctx, "admin", "wrong-password").await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let body = json_body(response).await;
    assert_eq!(body["code"], "UNAUTHORIZED");
    assert!(body["message"].is_string());
}

#[tokio::test]
async fn login_fails_for_unknown_user() {
    let ctx = TestCtx::new().await;
    let response = login(&ctx, "nobody", ADMIN_PASSWORD).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn unauthenticated_requests_are_401() {
    let ctx = TestCtx::new().await;

    let me = ctx
        .call(build_request(Method::GET, "/api/v1/auth/me", None, false, None))
        .await;
    assert_eq!(me.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(json_body(me).await["code"], "UNAUTHORIZED");

    let users = ctx
        .call(build_request(Method::GET, "/api/v1/users", None, false, None))
        .await;
    assert_eq!(users.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn write_without_csrf_token_is_403() {
    let ctx = TestCtx::new().await;
    let admin = login_ok(&ctx, "admin", ADMIN_PASSWORD).await;

    let logout = ctx
        .call(build_request(
            Method::POST,
            "/api/v1/auth/logout",
            Some(&admin),
            false,
            None,
        ))
        .await;
    assert_eq!(logout.status(), StatusCode::FORBIDDEN);
    assert_eq!(json_body(logout).await["code"], "FORBIDDEN");

    let clerk_id = ctx.user_id("clerk").await;
    let patch = ctx
        .call(build_request(
            Method::PATCH,
            &format!("/api/v1/users/{clerk_id}"),
            Some(&admin),
            false,
            Some(json!({ "status": "disabled" })),
        ))
        .await;
    assert_eq!(patch.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn logout_with_csrf_revokes_session() {
    let ctx = TestCtx::new().await;
    let admin = login_ok(&ctx, "admin", ADMIN_PASSWORD).await;

    let logout = ctx
        .call(build_request(
            Method::POST,
            "/api/v1/auth/logout",
            Some(&admin),
            true,
            None,
        ))
        .await;
    assert_eq!(logout.status(), StatusCode::OK);

    let me = ctx
        .call(build_request(
            Method::GET,
            "/api/v1/auth/me",
            Some(&admin),
            false,
            None,
        ))
        .await;
    assert_eq!(me.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn clerk_cannot_access_admin_endpoints() {
    let ctx = TestCtx::new().await;
    let clerk = login_ok(&ctx, "clerk", CLERK_PASSWORD).await;

    let me = ctx
        .call(build_request(
            Method::GET,
            "/api/v1/auth/me",
            Some(&clerk),
            false,
            None,
        ))
        .await;
    assert_eq!(me.status(), StatusCode::OK);
    let body = json_body(me).await;
    assert_eq!(body["user"]["role"], "clerk");
    let permissions: Vec<String> = body["user"]["permissions"]
        .as_array()
        .expect("permissions array")
        .iter()
        .map(|p| p.as_str().unwrap_or_default().to_string())
        .collect();
    assert!(permissions.contains(&"customer:view".to_string()));
    assert!(permissions.contains(&"slot:write".to_string()));
    assert!(permissions.contains(&"mark:write".to_string()));
    assert!(permissions.contains(&"transfer:write".to_string()));
    assert!(permissions.contains(&"salesperson:view".to_string()));
    assert!(!permissions.contains(&"customer:write".to_string()));
    assert!(!permissions.contains(&"salesperson:write".to_string()));
    // 现场盘点记录对文员开放（原型「盘点」入口），但账号管理仍不可见。
    assert!(permissions.contains(&"stocktake:view".to_string()));
    assert!(!permissions.contains(&"user:view".to_string()));

    let users = ctx
        .call(build_request(
            Method::GET,
            "/api/v1/users",
            Some(&clerk),
            false,
            None,
        ))
        .await;
    assert_eq!(users.status(), StatusCode::FORBIDDEN);
    assert_eq!(json_body(users).await["code"], "FORBIDDEN");
}

#[tokio::test]
async fn clerk_can_manage_slots_but_not_warehouses() {
    let ctx = TestCtx::new().await;
    let admin = login_ok(&ctx, "admin", ADMIN_PASSWORD).await;
    let clerk = login_ok(&ctx, "clerk", CLERK_PASSWORD).await;

    // 仓库由管理员建档。
    let create = ctx
        .call(build_request(
            Method::POST,
            "/api/v1/warehouses",
            Some(&admin),
            true,
            Some(json!({ "code": "WH-C", "name": "三号仓", "address": "苏州" })),
        ))
        .await;
    assert_eq!(create.status(), StatusCode::CREATED);
    let warehouse_id = json_body(create).await["id"].as_i64().expect("warehouse id");

    // PRD v2.0 权限矩阵：文员可新增/编辑库位。
    let slot = ctx
        .call(build_request(
            Method::POST,
            &format!("/api/v1/warehouses/{warehouse_id}/slots"),
            Some(&clerk),
            true,
            Some(json!({ "code": "C-01", "capacityCbm": 50, "maxWeightTon": 50 })),
        ))
        .await;
    assert_eq!(slot.status(), StatusCode::CREATED, "clerk should manage slots");
    let slot_id = json_body(slot).await["id"].as_i64().expect("slot id");

    let patch_slot = ctx
        .call(build_request(
            Method::PATCH,
            &format!("/api/v1/slots/{slot_id}"),
            Some(&clerk),
            true,
            Some(json!({ "capacityCbm": 80 })),
        ))
        .await;
    assert_eq!(patch_slot.status(), StatusCode::OK);

    // 仓库本身仍仅管理员可写。
    let patch_warehouse = ctx
        .call(build_request(
            Method::PATCH,
            &format!("/api/v1/warehouses/{warehouse_id}"),
            Some(&clerk),
            true,
            Some(json!({ "name": "改名" })),
        ))
        .await;
    assert_eq!(patch_warehouse.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn admin_can_list_users() {
    let ctx = TestCtx::new().await;
    let admin = login_ok(&ctx, "admin", ADMIN_PASSWORD).await;

    let response = ctx
        .call(build_request(
            Method::GET,
            "/api/v1/users",
            Some(&admin),
            false,
            None,
        ))
        .await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = json_body(response).await;
    let users = body.as_array().expect("user list");
    assert_eq!(users.len(), 2);
    assert!(users.iter().any(|user| user["username"] == "admin"));
    assert!(users.iter().any(|user| user["role"] == "clerk"));
}

#[tokio::test]
async fn admin_can_create_user_and_duplicate_is_409() {
    let ctx = TestCtx::new().await;
    let admin = login_ok(&ctx, "admin", ADMIN_PASSWORD).await;

    let create = ctx
        .call(build_request(
            Method::POST,
            "/api/v1/users",
            Some(&admin),
            true,
            Some(json!({
                "username": "wangqiang",
                "displayName": "王强",
                "password": "hr2026pass",
                "role": "clerk"
            })),
        ))
        .await;
    assert_eq!(create.status(), StatusCode::CREATED);
    assert_eq!(json_body(create).await["role"], "clerk");

    let duplicate = ctx
        .call(build_request(
            Method::POST,
            "/api/v1/users",
            Some(&admin),
            true,
            Some(json!({
                "username": "wangqiang",
                "displayName": "王强",
                "password": "hr2026pass",
                "role": "clerk"
            })),
        ))
        .await;
    assert_eq!(duplicate.status(), StatusCode::CONFLICT);
}

#[tokio::test]
async fn disabling_user_kills_existing_sessions() {
    let ctx = TestCtx::new().await;
    let admin = login_ok(&ctx, "admin", ADMIN_PASSWORD).await;
    let clerk = login_ok(&ctx, "clerk", CLERK_PASSWORD).await;
    let clerk_id = ctx.user_id("clerk").await;

    let disable = ctx
        .call(build_request(
            Method::PATCH,
            &format!("/api/v1/users/{clerk_id}"),
            Some(&admin),
            true,
            Some(json!({ "status": "disabled" })),
        ))
        .await;
    assert_eq!(disable.status(), StatusCode::OK);
    assert_eq!(json_body(disable).await["status"], "disabled");

    let me = ctx
        .call(build_request(
            Method::GET,
            "/api/v1/auth/me",
            Some(&clerk),
            false,
            None,
        ))
        .await;
    assert_eq!(me.status(), StatusCode::UNAUTHORIZED);

    let relogin = login(&ctx, "clerk", CLERK_PASSWORD).await;
    assert_eq!(relogin.status(), StatusCode::FORBIDDEN);
    assert_eq!(json_body(relogin).await["code"], "ACCOUNT_DISABLED");
}

#[tokio::test]
async fn password_reset_revokes_sessions_and_switches_password() {
    let ctx = TestCtx::new().await;
    let admin = login_ok(&ctx, "admin", ADMIN_PASSWORD).await;
    let clerk = login_ok(&ctx, "clerk", CLERK_PASSWORD).await;
    let clerk_id = ctx.user_id("clerk").await;

    let reset = ctx
        .call(build_request(
            Method::POST,
            &format!("/api/v1/users/{clerk_id}/password"),
            Some(&admin),
            true,
            Some(json!({ "password": "newclerk12345" })),
        ))
        .await;
    assert_eq!(reset.status(), StatusCode::OK);

    let me = ctx
        .call(build_request(
            Method::GET,
            "/api/v1/auth/me",
            Some(&clerk),
            false,
            None,
        ))
        .await;
    assert_eq!(me.status(), StatusCode::UNAUTHORIZED, "old session must be revoked");

    assert_eq!(
        login(&ctx, "clerk", CLERK_PASSWORD).await.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        login(&ctx, "clerk", "newclerk12345").await.status(),
        StatusCode::OK
    );
}

#[tokio::test]
async fn admin_cannot_disable_self() {
    let ctx = TestCtx::new().await;
    let admin = login_ok(&ctx, "admin", ADMIN_PASSWORD).await;
    let admin_id = ctx.user_id("admin").await;

    let response = ctx
        .call(build_request(
            Method::PATCH,
            &format!("/api/v1/users/{admin_id}"),
            Some(&admin),
            true,
            Some(json!({ "status": "disabled" })),
        ))
        .await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn login_locks_for_fifteen_minutes_after_five_failures() {
    let ctx = TestCtx::new().await;

    for index in 1..=4 {
        let response = login(&ctx, "admin", "wrong-password").await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "第 {index} 次失败");
        let body = json_body(response).await;
        let message = body["message"].as_str().unwrap_or_default();
        assert!(message.contains("还可尝试"), "{message}");
    }

    let fifth = login(&ctx, "admin", "wrong-password").await;
    assert_eq!(fifth.status(), StatusCode::LOCKED);
    assert_eq!(json_body(fifth).await["code"], "ACCOUNT_LOCKED");

    // 锁定期间即使密码正确也明确报错。
    let locked = login(&ctx, "admin", ADMIN_PASSWORD).await;
    assert_eq!(locked.status(), StatusCode::LOCKED);
    let body = json_body(locked).await;
    assert_eq!(body["code"], "ACCOUNT_LOCKED");
    assert!(body["message"].as_str().unwrap_or_default().contains("锁定"));

    // 解锁后可正常登录。
    sqlx::query("UPDATE sys_user SET locked_until = '2000-01-01T00:00:00Z' WHERE username = 'admin'")
        .execute(&ctx.pool)
        .await
        .expect("expire lock");
    let ok = login(&ctx, "admin", ADMIN_PASSWORD).await;
    assert_eq!(ok.status(), StatusCode::OK);
}

#[tokio::test]
async fn clerk_reads_salespersons_but_cannot_write() {
    let ctx = TestCtx::new().await;
    let admin = login_ok(&ctx, "admin", ADMIN_PASSWORD).await;
    let clerk = login_ok(&ctx, "clerk", CLERK_PASSWORD).await;

    let create = ctx
        .call(build_request(
            Method::POST,
            "/api/v1/salespersons",
            Some(&admin),
            true,
            Some(json!({ "name": "王业务" })),
        ))
        .await;
    assert_eq!(create.status(), StatusCode::CREATED);
    let body = json_body(create).await;
    assert_eq!(body["name"], "王业务");
    assert!(body["code"].as_str().unwrap_or_default().starts_with("SP"));

    let list = ctx
        .call(build_request(
            Method::GET,
            "/api/v1/salespersons",
            Some(&clerk),
            false,
            None,
        ))
        .await;
    assert_eq!(list.status(), StatusCode::OK);

    let denied = ctx
        .call(build_request(
            Method::POST,
            "/api/v1/salespersons",
            Some(&clerk),
            true,
            Some(json!({ "name": "李业务" })),
        ))
        .await;
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn clerk_can_write_marks_and_transfers_but_not_salespersons() {
    let ctx = TestCtx::new().await;
    let admin = login_ok(&ctx, "admin", ADMIN_PASSWORD).await;
    let clerk = login_ok(&ctx, "clerk", CLERK_PASSWORD).await;

    let customer = ctx
        .call(build_request(
            Method::POST,
            "/api/v1/customers",
            Some(&admin),
            true,
            Some(json!({ "code": "C900", "name": "权限客户" })),
        ))
        .await;
    assert_eq!(customer.status(), StatusCode::CREATED);
    let customer_id = json_body(customer).await["id"].as_i64().expect("customer id");

    let mark = ctx
        .call(build_request(
            Method::POST,
            "/api/v1/marks",
            Some(&clerk),
            true,
            Some(json!({
                "shortCode": "C9-01",
                "customerId": customer_id,
                "markText": "C900 / 上海"
            })),
        ))
        .await;
    assert_eq!(mark.status(), StatusCode::CREATED, "文员可新建唛头");

    // 文员可发起转仓；源批次不存在时应进入业务校验返回 404，而不是 403。
    let transfer = ctx
        .call(build_request(
            Method::POST,
            "/api/v1/transfers",
            Some(&clerk),
            true,
            Some(json!({ "sourceBatchId": 9999, "targetWarehouseId": 9999 })),
        ))
        .await;
    assert_ne!(transfer.status(), StatusCode::FORBIDDEN);
}
