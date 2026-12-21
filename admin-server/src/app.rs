use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::middleware;
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use serde_json::json;
use sqlx::SqlitePool;
use tower_http::compression::CompressionLayer;
use tower_http::trace::TraceLayer;

use crate::config::Config;
use crate::biz::{catalog, finance, movement, sales, stock, transfer};
use crate::{auth, rbac, users};

#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub config: Arc<Config>,
}

pub fn router(state: AppState) -> Router {
    let protected = Router::new()
        .route("/api/v1/auth/me", get(auth::me))
        .route("/api/v1/auth/logout", post(auth::logout))
        .route(
            "/api/v1/auth/verify-password",
            post(auth::verify_password_only),
        )
        .route("/api/v1/users", get(users::list).post(users::create))
        .route("/api/v1/users/{id}", patch(users::update))
        .route("/api/v1/users/{id}/password", post(users::reset_password))
        .route("/api/v1/dashboard/summary", get(movement::dashboard_summary))
        // 业务员与唛头
        .route(
            "/api/v1/salespersons",
            get(sales::list_salespersons).post(sales::create_salesperson),
        )
        .route(
            "/api/v1/salespersons/{id}",
            patch(sales::update_salesperson),
        )
        .route(
            "/api/v1/marks",
            get(sales::list_marks).post(sales::create_mark),
        )
        .route("/api/v1/marks/{id}", patch(sales::update_mark))
        // 转仓
        .route(
            "/api/v1/transfers",
            get(transfer::list_transfers).post(transfer::create_transfer),
        )
        .route(
            "/api/v1/transfers/{id}/confirm",
            post(transfer::confirm_transfer),
        )
        .route(
            "/api/v1/transfers/{id}/cancel",
            post(transfer::cancel_transfer),
        )
        .route(
            "/api/v1/transfers/{id}/revert",
            post(transfer::revert_transfer),
        )
        // 客户与费率
        .route(
            "/api/v1/customers",
            get(catalog::list_customers).post(catalog::create_customer),
        )
        .route("/api/v1/customers/{id}", patch(catalog::update_customer))
        .route(
            "/api/v1/customers/{id}/rates",
            get(catalog::list_rates).post(catalog::create_rate),
        )
        .route(
            "/api/v1/customers/{id}/rates/{rate_id}",
            patch(catalog::update_rate),
        )
        // 品名
        .route(
            "/api/v1/products",
            get(catalog::list_products).post(catalog::create_product),
        )
        .route("/api/v1/products/{id}", patch(catalog::update_product))
        // 仓库与库位
        .route(
            "/api/v1/warehouses",
            get(catalog::list_warehouses).post(catalog::create_warehouse),
        )
        .route("/api/v1/warehouses/{id}", patch(catalog::update_warehouse))
        .route(
            "/api/v1/warehouses/{id}/slots",
            get(catalog::list_warehouse_slots).post(catalog::create_slot),
        )
        .route("/api/v1/slots", get(catalog::list_slots))
        .route("/api/v1/slots/holdings", get(stock::list_slot_holdings))
        .route("/api/v1/slots/{id}", patch(catalog::update_slot))
        // 入库与出库
        .route(
            "/api/v1/inbound",
            get(movement::list_inbound).post(movement::create_inbound),
        )
        .route(
            "/api/v1/inbound-orders",
            get(movement::list_inbound_orders),
        )
        .route(
            "/api/v1/inbound-orders/{id}",
            get(movement::get_inbound_order),
        )
        .route(
            "/api/v1/outbound",
            get(movement::list_outbound).post(movement::create_outbound),
        )
        .route("/api/v1/outbound/{id}/void", post(movement::void_outbound))
        .route(
            "/api/v1/batches/{id}",
            patch(movement::update_batch).delete(movement::delete_batch),
        )
        .route("/api/v1/batches/{id}/void", post(movement::void_batch))
        // 库存与盘点
        .route("/api/v1/stock", get(stock::list_stock))
        .route(
            "/api/v1/stocktakes",
            get(stock::list_stocktakes).post(stock::create_stocktake),
        )
        .route("/api/v1/stocktakes/{id}", get(stock::get_stocktake))
        .route(
            "/api/v1/stocktakes/{id}/submit",
            post(stock::submit_stocktake),
        )
        .route(
            "/api/v1/stocktakes/{id}/approve",
            post(stock::approve_stocktake),
        )
        .route(
            "/api/v1/stocktakes/{id}/reject",
            post(stock::reject_stocktake),
        )
        .route("/api/v1/stocktakes/{id}/void", post(stock::void_stocktake))
        // 对账与杂费
        .route("/api/v1/recon/summary", get(finance::recon_summary))
        .route("/api/v1/recon/lines", get(finance::recon_lines))
        .route("/api/v1/recon/batches", get(finance::recon_batches))
        .route(
            "/api/v1/recon/lines/{outbound_id}/settle",
            patch(finance::set_settle_override),
        )
        .route(
            "/api/v1/recon/lines/{outbound_id}/receipt",
            post(finance::add_receipt).delete(finance::reverse_receipt),
        )
        .route(
            "/api/v1/fees",
            get(finance::list_fees).post(finance::create_fee),
        )
        .route("/api/v1/fees/{id}", patch(finance::update_fee))
        .route("/api/v1/fees/{id}/adjust", post(finance::adjust_fee))
        .route("/api/v1/fees/{id}/settle", post(finance::settle_fee))
        // 报表与结算单
        .route("/api/v1/reports/detail", get(finance::report_detail))
        .route(
            "/api/v1/reports/inventory",
            get(finance::inventory_report),
        )
        .route("/api/v1/reports/settlement", get(finance::settlement))
        .route(
            "/api/v1/reports/settlement/batch",
            get(finance::settlement_batch),
        )
        // 设备绑定
        .route(
            "/api/v1/devices",
            get(catalog::list_devices).post(catalog::create_device),
        )
        .route("/api/v1/devices/{id}", patch(catalog::update_device))
        // 内层：按角色校验接口权限；外层：校验会话。顺序不能调换。
        .route_layer(middleware::from_fn_with_state(state.clone(), rbac::guard))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth::require_auth,
        ));

    Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready))
        .route("/api/v1/auth/login", post(auth::login))
        .merge(protected)
        .layer(TraceLayer::new_for_http())
        .layer(CompressionLayer::new())
        .with_state(state)
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok" }))
}

async fn ready(State(state): State<AppState>) -> Result<Json<serde_json::Value>, StatusCode> {
    sqlx::query_scalar::<_, i64>("SELECT 1")
        .fetch_one(&state.pool)
        .await
        .map_err(|err| {
            tracing::error!(error = ?err, "readiness check failed");
            StatusCode::SERVICE_UNAVAILABLE
        })?;

    Ok(Json(json!({ "status": "ready" })))
}
