//! 多库位、库位待定、补录、设备留痕、库存分页与盘点口径的集成测试。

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

async fn stock_rows(ctx: &Ctx, session: &Session, path: &str) -> Vec<Value> {
    let (status, body) = ctx.get(session, path).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["items"].as_array().cloned().unwrap_or_default()
}

#[tokio::test]
async fn multi_slot_inbound_splits_stock_and_outbound_deducts_proportionally() {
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
                "volumeCbm": 20.0,
                "slots": [
                    { "slotId": fixed.slot_a, "boxes": 4, "volumeCbm": 8.0 },
                    { "slotId": fixed.slot_b, "boxes": 6, "volumeCbm": 12.0 }
                ]
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "multi slot inbound: {batch}");
    assert_eq!(batch["boxes"], 10);
    assert_eq!(batch["slotCodes"], "A-01+A-02");
    assert_eq!(batch["slotPending"], 0);
    let batch_id = batch["id"].as_i64().expect("batch id");

    let rows = stock_rows(&ctx, &admin, &format!("/api/v1/stock?warehouseId={}", fixed.warehouse_id)).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["slotCodes"], "A-01+A-02");

    // 两个库位各占一半，按分摊写入占用。
    let used: Vec<(f64, f64)> = sqlx::query_as(
        "SELECT used_cbm, used_weight_ton FROM biz_slot WHERE id IN (?, ?) ORDER BY id",
    )
    .bind(fixed.slot_a)
    .bind(fixed.slot_b)
    .fetch_all(&ctx.pool)
    .await
    .expect("slot usage");
    assert!((used[0].0 - 8.0).abs() < 0.001, "{used:?}");
    assert!((used[1].0 - 12.0).abs() < 0.001, "{used:?}");

    // 部分出库 5 箱 10 方：两个库位按剩余比例各扣一半。
    let (status, outbound) = ctx
        .post(
            &admin,
            "/api/v1/outbound",
            json!({ "batchId": batch_id, "boxes": 5, "volumeCbm": 10.0 }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{outbound}");
    assert_eq!(outbound["slotCodes"], "A-01+A-02");

    let allocations: Vec<(i64, i64, f64, f64)> = sqlx::query_as(
        "SELECT slot_id, remaining_boxes, remaining_cbm, weight_ton FROM biz_batch_slot \
         WHERE batch_id = ? ORDER BY id",
    )
    .bind(batch_id)
    .fetch_all(&ctx.pool)
    .await
    .expect("allocations");
    assert_eq!(allocations.len(), 2);
    assert_eq!(allocations[0].1, 2, "第一库位应剩 2 箱: {allocations:?}");
    assert_eq!(allocations[1].1, 3, "第二库位应剩 3 箱: {allocations:?}");

    // 出库作废按出库留痕逐库位回补。
    let outbound_id = outbound["id"].as_i64().expect("outbound id");
    let (status, voided) = ctx
        .post(
            &admin,
            &format!("/api/v1/outbound/{outbound_id}/void"),
            json!({ "password": ADMIN_PASSWORD }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{voided}");
    let restored: Vec<(i64, f64)> = sqlx::query_as(
        "SELECT remaining_boxes, remaining_cbm FROM biz_batch_slot WHERE batch_id = ? ORDER BY id",
    )
    .bind(batch_id)
    .fetch_all(&ctx.pool)
    .await
    .expect("restored");
    assert_eq!(restored[0].0, 4, "{restored:?}");
    assert_eq!(restored[1].0, 6, "{restored:?}");
    assert!((restored[0].1 - 8.0).abs() < 0.001, "{restored:?}");
    assert!((restored[1].1 - 12.0).abs() < 0.001, "{restored:?}");
}

#[tokio::test]
async fn pending_slot_batch_keeps_stock_and_can_be_filled_later() {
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
                "boxes": 5,
                "volumeCbm": 5.0,
                "slotPending": true
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "pending slot inbound: {batch}");
    assert!(batch["slotId"].is_null(), "{batch}");
    assert_eq!(batch["slotCode"], "");
    assert_eq!(batch["slotCodes"], "待定");
    assert_eq!(batch["slotPending"], 1);
    let batch_id = batch["id"].as_i64().expect("batch id");

    // 待定批次的库存仍然计入库存与看板。
    let rows = stock_rows(&ctx, &admin, &format!("/api/v1/stock?warehouseId={}", fixed.warehouse_id)).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["remainingBoxes"], 5);
    let (_, dashboard) = ctx
        .get(
            &admin,
            &format!("/api/v1/dashboard/summary?warehouseId={}", fixed.warehouse_id),
        )
        .await;
    assert_eq!(dashboard["inStockBoxes"], 5);
    assert_eq!(dashboard["todayInbound"], 1);

    // 后续补录库位：改单指定实际库位，占用随之写入。
    let (status, updated) = ctx
        .patch(
            &admin,
            &format!("/api/v1/batches/{batch_id}"),
            json!({ "slots": [{ "slotId": fixed.slot_b, "boxes": 5, "volumeCbm": 5.0 }] }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "fill slot: {updated}");
    assert_eq!(updated["slotId"], fixed.slot_b);
    assert_eq!(updated["slotCode"], "A-02");
    assert_eq!(updated["slotPending"], 0);
    let used: f64 = sqlx::query_scalar("SELECT used_cbm FROM biz_slot WHERE id = ?")
        .bind(fixed.slot_b)
        .fetch_one(&ctx.pool)
        .await
        .expect("used");
    assert!((used - 5.0).abs() < 0.001, "{used}");
}

#[tokio::test]
async fn backfill_source_and_device_are_recorded_and_reportable() {
    let ctx = setup().await;
    let admin = login(&ctx, "admin", ADMIN_PASSWORD).await;
    let fixed = fixtures(&ctx, &admin).await;

    let (status, normal) = ctx
        .post(
            &admin,
            "/api/v1/inbound",
            json!({
                "customerId": fixed.customer_id,
                "productId": fixed.product_id,
                "warehouseId": fixed.warehouse_id,
                "boxes": 2,
                "volumeCbm": 2.0,
                "slotId": fixed.slot_a,
                "source": "app",
                "deviceCode": "DEV-0001"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{normal}");
    assert_eq!(normal["backfill"], 0);
    assert_eq!(normal["source"], "app");
    assert_eq!(normal["deviceCode"], "DEV-0001");

    let (status, backfill) = ctx
        .post(
            &admin,
            "/api/v1/inbound",
            json!({
                "customerId": fixed.customer_id,
                "productId": fixed.product_id,
                "warehouseId": fixed.warehouse_id,
                "boxes": 3,
                "volumeCbm": 3.0,
                "slotId": fixed.slot_b,
                "backfill": true,
                "inboundAt": "2026-01-05",
                "source": "app",
                "deviceCode": "DEV-0001"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{backfill}");
    assert_eq!(backfill["backfill"], 1);
    let backfill_id = backfill["id"].as_i64().expect("id");

    let (status, only_backfill) = ctx
        .get(&admin, "/api/v1/reports/detail?type=in&backfill=yes")
        .await;
    assert_eq!(status, StatusCode::OK);
    let rows = only_backfill["items"].as_array().cloned().unwrap_or_default();
    assert_eq!(rows.len(), 1, "{only_backfill}");
    assert_eq!(rows[0]["no"], backfill["batchNo"]);
    assert_eq!(rows[0]["backfill"], 1);

    let (_, only_normal) = ctx
        .get(&admin, "/api/v1/reports/detail?type=in&backfill=no")
        .await;
    let rows = only_normal["items"].as_array().cloned().unwrap_or_default();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["no"], normal["batchNo"]);

    // 出库同样记录设备码。
    let (status, outbound) = ctx
        .post(
            &admin,
            "/api/v1/outbound",
            json!({ "batchId": backfill_id, "boxes": 1, "deviceCode": "DEV-0002" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{outbound}");
    assert_eq!(outbound["deviceCode"], "DEV-0002");

    // 来源只接受白名单值。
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
                "source": "hack"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
}

#[tokio::test]
async fn stock_returns_everything_without_paging_and_pages_when_asked() {
    let ctx = setup().await;
    let admin = login(&ctx, "admin", ADMIN_PASSWORD).await;
    let fixed = fixtures(&ctx, &admin).await;

    for index in 0..3 {
        let (status, body) = ctx
            .post(
                &admin,
                "/api/v1/inbound",
                json!({
                    "customerId": fixed.customer_id,
                    "productId": fixed.product_id,
                    "warehouseId": fixed.warehouse_id,
                    "boxes": index + 1,
                    "volumeCbm": 1.0,
                    "slotId": fixed.slot_a
                }),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
    }

    let (status, all) = ctx
        .get(&admin, &format!("/api/v1/stock?warehouseId={}", fixed.warehouse_id))
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(all["total"], 3);
    assert_eq!(all["items"].as_array().map(Vec::len), Some(3), "{all}");

    let (status, page) = ctx
        .get(
            &admin,
            &format!(
                "/api/v1/stock?warehouseId={}&page=1&pageSize=2",
                fixed.warehouse_id
            ),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["total"], 3);
    assert_eq!(page["page"], 1);
    assert_eq!(page["pageSize"], 2);
    assert_eq!(page["items"].as_array().map(Vec::len), Some(2), "{page}");
    assert_eq!(page["summary"]["batches"], 3);
}

#[tokio::test]
async fn stocktake_submit_does_not_write_back_stock_and_clerk_cannot_approve() {
    let ctx = setup().await;
    let admin = login(&ctx, "admin", ADMIN_PASSWORD).await;
    let clerk = login(&ctx, "clerk", CLERK_PASSWORD).await;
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
                "slotId": fixed.slot_a
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{batch}");
    let batch_id = batch["id"].as_i64().expect("batch id");

    // 文员可以发起并查看盘点（原型现场入口）。
    let (status, stocktake) = ctx
        .post(
            &clerk,
            "/api/v1/stocktakes",
            json!({ "warehouseId": fixed.warehouse_id, "note": "月度盘点" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "clerk stocktake: {stocktake}");
    let stocktake_id = stocktake["id"].as_i64().expect("stocktake id");
    assert_eq!(stocktake["items"][0]["batchId"], batch_id);
    assert_eq!(stocktake["items"][0]["slotCode"], "A-01");
    assert_eq!(stocktake["items"][0]["result"], "normal");
    assert_eq!(stocktake["items"][0]["counted"], 0, "默认未盘");

    let (status, _) = ctx.get(&clerk, "/api/v1/stocktakes").await;
    assert_eq!(status, StatusCode::OK);

    // 盘点中禁止出入库。
    let (status, body) = ctx
        .post(
            &admin,
            "/api/v1/outbound",
            json!({ "batchId": batch_id, "boxes": 1 }),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");

    let (status, submitted) = ctx
        .post(
            &clerk,
            &format!("/api/v1/stocktakes/{stocktake_id}/submit"),
            json!({ "items": [{
                "batchId": batch_id,
                "actualBoxes": 8,
                "actualCbm": 8.0,
                "actualSlotId": fixed.slot_b,
                "result": "diff",
                "note": "少了 2 箱"
            }] }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "submit: {submitted}");
    assert_eq!(submitted["status"], "submitted");
    assert_eq!(submitted["items"][0]["result"], "diff");
    assert_eq!(submitted["items"][0]["diffBoxes"], -2);
    assert_eq!(submitted["items"][0]["actualSlotId"], fixed.slot_b);
    assert_eq!(submitted["items"][0]["note"], "少了 2 箱");
    assert_eq!(submitted["items"][0]["counted"], 1);

    // 提交只落差异记录，库存与库位占用不动。
    let (boxes, cbm): (i64, f64) =
        sqlx::query_as("SELECT remaining_boxes, remaining_cbm FROM biz_batch WHERE id = ?")
            .bind(batch_id)
            .fetch_one(&ctx.pool)
            .await
            .expect("batch");
    assert_eq!(boxes, 10);
    assert!((cbm - 10.0).abs() < 0.001);
    let used: f64 = sqlx::query_scalar("SELECT used_cbm FROM biz_slot WHERE id = ?")
        .bind(fixed.slot_a)
        .fetch_one(&ctx.pool)
        .await
        .expect("slot");
    assert!((used - 10.0).abs() < 0.001, "{used}");

    // 文员没有审核权限，不能自助调账。
    let (status, body) = ctx
        .post(
            &clerk,
            &format!("/api/v1/stocktakes/{stocktake_id}/approve"),
            json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");

    // 解锁后可以正常出库。
    let (status, outbound) = ctx
        .post(
            &admin,
            "/api/v1/outbound",
            json!({ "batchId": batch_id, "boxes": 2 }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{outbound}");
}

/// 老库升级演练：只有 0001–0008 的库（含数据）再跑 0009，数据必须原样保留并回填分摊。
#[tokio::test]
async fn migration_0009_keeps_legacy_single_slot_data() {
    let dir = std::env::temp_dir().join(format!("huarong-mig-{}", std::process::id()));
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
    ] {
        let sql = std::fs::read_to_string(format!("migrations/{name}")).expect("read migration");
        sqlx::raw_sql(&sql).execute(&pool).await.expect(name);
    }

    let ts = "2026-01-02T00:00:00Z";
    sqlx::query(
        "INSERT INTO biz_customer (code, name, alias, contact, phone, status, created_at, updated_at) \
         VALUES ('C9','老客户','老客户','张三','13800000000','active',?,?)",
    )
    .bind(ts)
    .bind(ts)
    .execute(&pool)
    .await
    .expect("customer");
    sqlx::query(
        "INSERT INTO biz_product (code, name, spec, density, billing_unit, status, created_at, updated_at) \
         VALUES ('P9','老品名','',0.5,'cbm_day','active',?,?)",
    )
    .bind(ts)
    .bind(ts)
    .execute(&pool)
    .await
    .expect("product");
    sqlx::query(
        "INSERT INTO biz_warehouse (code, name, address, status, created_at) \
         VALUES ('W9','老仓','','active',?)",
    )
    .bind(ts)
    .execute(&pool)
    .await
    .expect("warehouse");
    sqlx::query(
        "INSERT INTO biz_slot (warehouse_id, code, capacity_cbm, max_weight_ton, used_cbm, used_weight_ton, status) \
         VALUES (1,'W9-01',100,50,12,3,'active')",
    )
    .execute(&pool)
    .await
    .expect("slot");
    sqlx::query(
        "INSERT INTO biz_batch (batch_no, customer_id, product_id, warehouse_id, slot_id, container_no, \
         mark_no, rate_id, billing_unit, unit_price, free_days, boxes, volume_cbm, weight_ton, \
         remaining_boxes, remaining_cbm, remaining_weight_ton, status, inbound_at, created_at, updated_at) \
         VALUES ('IN-OLD-0001',1,1,1,1,'CONT-OLD','MK-OLD',NULL,'cbm_day',2.0,5,10,12,3,10,12,3,'confirmed','2026-01-02',?,?)",
    )
    .bind(ts)
    .bind(ts)
    .execute(&pool)
    .await
    .expect("batch");
    sqlx::query(
        "INSERT INTO biz_outbound (out_no, batch_id, customer_id, product_id, warehouse_id, slot_id, \
         boxes, volume_cbm, weight_ton, rent, is_partial, charge_days, days, status, out_at, \
         created_at, updated_at) \
         VALUES ('OUT-OLD-0001',1,1,1,1,1,2,2.4,0.6,5.0,1,1,1,'confirmed','2026-01-03',?,?)",
    )
    .bind(ts)
    .bind(ts)
    .execute(&pool)
    .await
    .expect("outbound");
    sqlx::query(
        "INSERT INTO biz_transfer (transfer_no, transfer_date, customer_id, source_batch_id, \
         source_batch_no, source_warehouse_id, source_slot_id, target_warehouse_id, target_slot_id, \
         boxes, volume_cbm, weight_ton, is_partial, status, created_at) \
         VALUES ('TR-OLD-0001','2026-01-03',1,1,'IN-OLD-0001',1,1,1,1,1,1.2,0.3,1,'cancelled',?)",
    )
    .bind(ts)
    .execute(&pool)
    .await
    .expect("transfer");
    sqlx::query(
        "INSERT INTO biz_stocktake (stocktake_no, warehouse_id, status, note, locked_at, created_at) \
         VALUES ('PD-OLD-0001',1,'finished','',?,?)",
    )
    .bind(ts)
    .bind(ts)
    .execute(&pool)
    .await
    .expect("stocktake");
    sqlx::query(
        "INSERT INTO biz_stocktake_item (stocktake_id, batch_id, book_boxes, actual_boxes, \
         diff_boxes, book_cbm, actual_cbm, diff_cbm) VALUES (1,1,10,9,-1,12,11,-1)",
    )
    .execute(&pool)
    .await
    .expect("stocktake item");

    // 与 sqlx 迁移一致：整个迁移脚本在一个事务里执行，defer_foreign_keys 才生效。
    let migration = std::fs::read_to_string("migrations/0009_multi_slot.sql").expect("0009");
    let mut tx = pool.begin().await.expect("begin");
    sqlx::raw_sql(&migration).execute(&mut *tx).await.expect("apply 0009");
    tx.commit().await.expect("commit 0009");

    // 批次与出库单原样保留，库位不变。
    let (batch_no, slot_id, boxes, remaining): (String, Option<i64>, i64, i64) =
        sqlx::query_as("SELECT batch_no, slot_id, boxes, remaining_boxes FROM biz_batch WHERE id = 1")
            .fetch_one(&pool)
            .await
            .expect("batch after");
    assert_eq!(batch_no, "IN-OLD-0001");
    assert_eq!(slot_id, Some(1));
    assert_eq!((boxes, remaining), (10, 10));

    // 老批次回填一条单库位分摊，数量与批次一致。
    let (alloc_slot, alloc_boxes, alloc_remaining): (Option<i64>, i64, i64) = sqlx::query_as(
        "SELECT slot_id, boxes, remaining_boxes FROM biz_batch_slot WHERE batch_id = 1",
    )
    .fetch_one(&pool)
    .await
    .expect("allocation");
    assert_eq!((alloc_slot, alloc_boxes, alloc_remaining), (Some(1), 10, 10));

    // 老出库单回填库位留痕。
    let outbound_slot: Option<i64> =
        sqlx::query_scalar("SELECT slot_id FROM biz_outbound_slot WHERE outbound_id = 1")
            .fetch_one(&pool)
            .await
            .expect("outbound slot");
    assert_eq!(outbound_slot, Some(1));

    // 转仓单保留，未指定来源时按历史数据处理。
    let (transfer_no, source_slot): (String, Option<i64>) =
        sqlx::query_as("SELECT transfer_no, source_slot_id FROM biz_transfer WHERE id = 1")
            .fetch_one(&pool)
            .await
            .expect("transfer");
    assert_eq!(transfer_no, "TR-OLD-0001");
    assert_eq!(source_slot, Some(1));

    // 新列默认值：历史批次不算补录。
    let (backfill, source): (i64, String) =
        sqlx::query_as("SELECT backfill, source FROM biz_batch WHERE id = 1")
            .fetch_one(&pool)
            .await
            .expect("flags");
    assert_eq!(backfill, 0);
    assert_eq!(source, "legacy");

    // 盘点明细带上系统库位。
    let item_slot: Option<i64> =
        sqlx::query_scalar("SELECT slot_id FROM biz_stocktake_item WHERE stocktake_id = 1")
            .fetch_one(&pool)
            .await
            .expect("item slot");
    assert_eq!(item_slot, Some(1));

    pool.close().await;
    let _ = std::fs::remove_dir_all(&dir);
}
