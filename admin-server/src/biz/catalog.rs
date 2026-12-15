//! 基础资料：客户与费率、品名、仓库与库位、设备绑定。

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use super::{now, optional_text, require_text, Page, PageQuery};
use crate::app::AppState;
use crate::error::AppError;

// ---------- 客户 ----------

#[derive(Debug, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Customer {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub alias: String,
    pub contact: String,
    pub phone: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCustomerRequest {
    pub code: String,
    pub name: String,
    pub alias: Option<String>,
    pub contact: Option<String>,
    pub phone: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCustomerRequest {
    pub name: Option<String>,
    pub alias: Option<String>,
    pub contact: Option<String>,
    pub phone: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct CustomerRate {
    pub id: i64,
    pub customer_id: i64,
    pub name: String,
    pub unit_price: f64,
    pub free_days: i64,
    pub billing_unit: String,
    pub is_default: i64,
    pub status: String,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RateRequest {
    pub name: String,
    pub unit_price: f64,
    pub free_days: i64,
    pub billing_unit: String,
    pub is_default: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRateRequest {
    pub name: Option<String>,
    pub unit_price: Option<f64>,
    pub free_days: Option<i64>,
    pub billing_unit: Option<String>,
    pub is_default: Option<bool>,
    pub status: Option<String>,
}

pub async fn list_customers(
    State(state): State<AppState>,
    Query(query): Query<PageQuery>,
) -> Result<Json<Page<Customer>>, AppError> {
    let pattern = query.keyword().unwrap_or_else(|| "%".to_string());
    let filter = "WHERE code LIKE ? OR name LIKE ? OR alias LIKE ? OR contact LIKE ? OR phone LIKE ?";
    let total: i64 = sqlx::query_scalar(&format!("SELECT COUNT(*) FROM biz_customer {filter}"))
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .fetch_one(&state.pool)
        .await?;
    let items = sqlx::query_as::<_, Customer>(&format!(
        "SELECT * FROM biz_customer {filter} ORDER BY id DESC LIMIT ? OFFSET ?"
    ))
    .bind(&pattern)
    .bind(&pattern)
    .bind(&pattern)
    .bind(&pattern)
    .bind(&pattern)
    .bind(query.page_size())
    .bind(query.offset())
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(Page::new(items, total, query.page(), query.page_size())))
}

pub async fn create_customer(
    State(state): State<AppState>,
    Json(payload): Json<CreateCustomerRequest>,
) -> Result<(StatusCode, Json<Customer>), AppError> {
    let code = require_text(&payload.code, "客户编码", 32)?;
    let name = require_text(&payload.name, "客户名称", 64)?;
    let alias = optional_text(payload.alias, 64)?;
    let contact = optional_text(payload.contact, 32)?;
    let phone = optional_text(payload.phone, 32)?;

    let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM biz_customer WHERE code = ?")
        .bind(&code)
        .fetch_optional(&state.pool)
        .await?;
    if exists.is_some() {
        return Err(AppError::Conflict("客户编码已存在".to_string()));
    }

    let ts = now();
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO biz_customer (code, name, alias, contact, phone, status, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, 'active', ?, ?) RETURNING id",
    )
    .bind(&code)
    .bind(&name)
    .bind(&alias)
    .bind(&contact)
    .bind(&phone)
    .bind(&ts)
    .bind(&ts)
    .fetch_one(&state.pool)
    .await?;
    Ok((StatusCode::CREATED, Json(fetch_customer(&state, id).await?)))
}

pub async fn update_customer(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<UpdateCustomerRequest>,
) -> Result<Json<Customer>, AppError> {
    let current = fetch_customer(&state, id).await?;
    let name = match payload.name {
        Some(value) => require_text(&value, "客户名称", 64)?,
        None => current.name,
    };
    let alias = match payload.alias {
        Some(value) => optional_text(Some(value), 64)?,
        None => current.alias,
    };
    let contact = match payload.contact {
        Some(value) => optional_text(Some(value), 32)?,
        None => current.contact,
    };
    let phone = match payload.phone {
        Some(value) => optional_text(Some(value), 32)?,
        None => current.phone,
    };
    let status = match payload.status {
        Some(value) if matches!(value.as_str(), "active" | "disabled") => value,
        Some(_) => return Err(AppError::BadRequest("状态只能是 active 或 disabled".to_string())),
        None => current.status,
    };

    sqlx::query(
        "UPDATE biz_customer SET name = ?, alias = ?, contact = ?, phone = ?, status = ?, updated_at = ? \
         WHERE id = ?",
    )
    .bind(name)
    .bind(alias)
    .bind(contact)
    .bind(phone)
    .bind(status)
    .bind(now())
    .bind(id)
    .execute(&state.pool)
    .await?;
    Ok(Json(fetch_customer(&state, id).await?))
}

async fn fetch_customer(state: &AppState, id: i64) -> Result<Customer, AppError> {
    sqlx::query_as::<_, Customer>("SELECT * FROM biz_customer WHERE id = ?")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound("客户不存在".to_string()))
}

pub async fn list_rates(
    State(state): State<AppState>,
    Path(customer_id): Path<i64>,
) -> Result<Json<Vec<CustomerRate>>, AppError> {
    fetch_customer(&state, customer_id).await?;
    let items = sqlx::query_as::<_, CustomerRate>(
        "SELECT * FROM biz_customer_rate WHERE customer_id = ? ORDER BY is_default DESC, id",
    )
    .bind(customer_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(items))
}

pub async fn create_rate(
    State(state): State<AppState>,
    Path(customer_id): Path<i64>,
    Json(payload): Json<RateRequest>,
) -> Result<(StatusCode, Json<CustomerRate>), AppError> {
    fetch_customer(&state, customer_id).await?;
    let name = require_text(&payload.name, "费率名称", 64)?;
    validate_rate(payload.unit_price, payload.free_days, &payload.billing_unit)?;
    let is_default = payload.is_default.unwrap_or(false);

    let mut tx = state.pool.begin().await?;
    if is_default {
        sqlx::query("UPDATE biz_customer_rate SET is_default = 0 WHERE customer_id = ?")
            .bind(customer_id)
            .execute(&mut *tx)
            .await?;
    }
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO biz_customer_rate \
         (customer_id, name, unit_price, free_days, billing_unit, is_default, status, created_at) \
         VALUES (?, ?, ?, ?, ?, ?, 'active', ?) RETURNING id",
    )
    .bind(customer_id)
    .bind(&name)
    .bind(payload.unit_price)
    .bind(payload.free_days)
    .bind(&payload.billing_unit)
    .bind(if is_default { 1 } else { 0 })
    .bind(now())
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(fetch_rate(&state, customer_id, id).await?)))
}

pub async fn update_rate(
    State(state): State<AppState>,
    Path((customer_id, rate_id)): Path<(i64, i64)>,
    Json(payload): Json<UpdateRateRequest>,
) -> Result<Json<CustomerRate>, AppError> {
    let current = fetch_rate(&state, customer_id, rate_id).await?;
    let name = match payload.name {
        Some(value) => require_text(&value, "费率名称", 64)?,
        None => current.name,
    };
    let unit_price = payload.unit_price.unwrap_or(current.unit_price);
    let free_days = payload.free_days.unwrap_or(current.free_days);
    let billing_unit = payload.billing_unit.unwrap_or(current.billing_unit);
    validate_rate(unit_price, free_days, &billing_unit)?;

    let is_default = match payload.is_default {
        Some(value) => i64::from(value),
        None => current.is_default,
    };
    let status = match payload.status {
        Some(value) if matches!(value.as_str(), "active" | "disabled") => value,
        Some(_) => return Err(AppError::BadRequest("状态只能是 active 或 disabled".to_string())),
        None => current.status,
    };

    let mut tx = state.pool.begin().await?;
    if is_default == 1 {
        sqlx::query(
            "UPDATE biz_customer_rate SET is_default = 0 WHERE customer_id = ? AND id <> ?",
        )
        .bind(customer_id)
        .bind(rate_id)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        "UPDATE biz_customer_rate SET name = ?, unit_price = ?, free_days = ?, billing_unit = ?, \
         is_default = ?, status = ? WHERE id = ? AND customer_id = ?",
    )
    .bind(name)
    .bind(unit_price)
    .bind(free_days)
    .bind(billing_unit)
    .bind(is_default)
    .bind(status)
    .bind(rate_id)
    .bind(customer_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(fetch_rate(&state, customer_id, rate_id).await?))
}

async fn fetch_rate(state: &AppState, customer_id: i64, id: i64) -> Result<CustomerRate, AppError> {
    sqlx::query_as::<_, CustomerRate>(
        "SELECT * FROM biz_customer_rate WHERE id = ? AND customer_id = ?",
    )
    .bind(id)
    .bind(customer_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("费率不存在".to_string()))
}

fn validate_rate(unit_price: f64, free_days: i64, billing_unit: &str) -> Result<(), AppError> {
    if unit_price < 0.0 || !unit_price.is_finite() {
        return Err(AppError::BadRequest("单价必须是非负数".to_string()));
    }
    if free_days < 0 || free_days > 3650 {
        return Err(AppError::BadRequest("免租天数需在 0-3650 之间".to_string()));
    }
    if !matches!(billing_unit, "cbm_day" | "ton_day") {
        return Err(AppError::BadRequest(
            "计费单位只能是 cbm_day 或 ton_day".to_string(),
        ));
    }
    Ok(())
}

// ---------- 品名 ----------

#[derive(Debug, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Product {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub spec: String,
    pub density: f64,
    pub billing_unit: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductRequest {
    pub code: String,
    pub name: String,
    pub spec: Option<String>,
    pub density: Option<f64>,
    pub billing_unit: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProductRequest {
    pub name: Option<String>,
    pub spec: Option<String>,
    pub density: Option<f64>,
    pub billing_unit: Option<String>,
    pub status: Option<String>,
}

pub async fn list_products(
    State(state): State<AppState>,
    Query(query): Query<PageQuery>,
) -> Result<Json<Page<Product>>, AppError> {
    let pattern = query.keyword().unwrap_or_else(|| "%".to_string());
    let filter = "WHERE code LIKE ? OR name LIKE ? OR spec LIKE ?";
    let total: i64 = sqlx::query_scalar(&format!("SELECT COUNT(*) FROM biz_product {filter}"))
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .fetch_one(&state.pool)
        .await?;
    let items = sqlx::query_as::<_, Product>(&format!(
        "SELECT * FROM biz_product {filter} ORDER BY id DESC LIMIT ? OFFSET ?"
    ))
    .bind(&pattern)
    .bind(&pattern)
    .bind(&pattern)
    .bind(query.page_size())
    .bind(query.offset())
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(Page::new(items, total, query.page(), query.page_size())))
}

pub async fn create_product(
    State(state): State<AppState>,
    Json(payload): Json<ProductRequest>,
) -> Result<(StatusCode, Json<Product>), AppError> {
    let code = require_text(&payload.code, "品名编码", 32)?;
    let name = require_text(&payload.name, "品名", 64)?;
    let spec = optional_text(payload.spec, 64)?;
    let density = payload.density.unwrap_or(0.3);
    let billing_unit = payload
        .billing_unit
        .unwrap_or_else(|| "cbm_day".to_string());
    validate_product(density, &billing_unit)?;

    let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM biz_product WHERE code = ?")
        .bind(&code)
        .fetch_optional(&state.pool)
        .await?;
    if exists.is_some() {
        return Err(AppError::Conflict("品名编码已存在".to_string()));
    }

    let ts = now();
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO biz_product (code, name, spec, density, billing_unit, status, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, 'active', ?, ?) RETURNING id",
    )
    .bind(&code)
    .bind(&name)
    .bind(&spec)
    .bind(density)
    .bind(&billing_unit)
    .bind(&ts)
    .bind(&ts)
    .fetch_one(&state.pool)
    .await?;
    Ok((StatusCode::CREATED, Json(fetch_product(&state, id).await?)))
}

pub async fn update_product(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<UpdateProductRequest>,
) -> Result<Json<Product>, AppError> {
    let current = fetch_product(&state, id).await?;
    let name = match payload.name {
        Some(value) => require_text(&value, "品名", 64)?,
        None => current.name,
    };
    let spec = match payload.spec {
        Some(value) => optional_text(Some(value), 64)?,
        None => current.spec,
    };
    let density = payload.density.unwrap_or(current.density);
    let billing_unit = payload.billing_unit.unwrap_or(current.billing_unit);
    validate_product(density, &billing_unit)?;
    let status = match payload.status {
        Some(value) if matches!(value.as_str(), "active" | "disabled") => value,
        Some(_) => return Err(AppError::BadRequest("状态只能是 active 或 disabled".to_string())),
        None => current.status,
    };

    sqlx::query(
        "UPDATE biz_product SET name = ?, spec = ?, density = ?, billing_unit = ?, status = ?, \
         updated_at = ? WHERE id = ?",
    )
    .bind(name)
    .bind(spec)
    .bind(density)
    .bind(billing_unit)
    .bind(status)
    .bind(now())
    .bind(id)
    .execute(&state.pool)
    .await?;
    Ok(Json(fetch_product(&state, id).await?))
}

async fn fetch_product(state: &AppState, id: i64) -> Result<Product, AppError> {
    sqlx::query_as::<_, Product>("SELECT * FROM biz_product WHERE id = ?")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound("品名不存在".to_string()))
}

fn validate_product(density: f64, billing_unit: &str) -> Result<(), AppError> {
    if density <= 0.0 || density > 100.0 || !density.is_finite() {
        return Err(AppError::BadRequest("密度需在 0-100 之间".to_string()));
    }
    if !matches!(billing_unit, "cbm_day" | "ton_day") {
        return Err(AppError::BadRequest(
            "计费单位只能是 cbm_day 或 ton_day".to_string(),
        ));
    }
    Ok(())
}

// ---------- 仓库与库位 ----------

#[derive(Debug, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Warehouse {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub address: String,
    pub status: String,
    pub created_at: String,
    pub slot_count: i64,
    pub remaining_slots: i64,
    pub available_cbm: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WarehouseRequest {
    pub code: String,
    pub name: String,
    pub address: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateWarehouseRequest {
    pub name: Option<String>,
    pub address: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Slot {
    pub id: i64,
    pub warehouse_id: i64,
    pub warehouse_code: String,
    pub warehouse_name: String,
    pub code: String,
    pub capacity_cbm: f64,
    pub max_weight_ton: f64,
    pub used_cbm: f64,
    pub used_weight_ton: f64,
    pub status: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotRequest {
    pub code: String,
    pub capacity_cbm: f64,
    pub max_weight_ton: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSlotRequest {
    pub capacity_cbm: Option<f64>,
    pub max_weight_ton: Option<f64>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotQuery {
    pub warehouse_id: Option<i64>,
    pub keyword: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

pub async fn list_warehouses(
    State(state): State<AppState>,
    Query(query): Query<PageQuery>,
) -> Result<Json<Page<Warehouse>>, AppError> {
    let pattern = query.keyword().unwrap_or_else(|| "%".to_string());
    let filter = "WHERE w.code LIKE ? OR w.name LIKE ? OR w.address LIKE ?";
    let total: i64 = sqlx::query_scalar(&format!(
        "SELECT COUNT(*) FROM biz_warehouse w {filter}"
    ))
    .bind(&pattern)
    .bind(&pattern)
    .bind(&pattern)
    .fetch_one(&state.pool)
    .await?;
    let items = sqlx::query_as::<_, Warehouse>(&format!(
        "SELECT w.*, (SELECT COUNT(*) FROM biz_slot s WHERE s.warehouse_id = w.id) AS slot_count, \
         (SELECT COUNT(*) FROM biz_slot s WHERE s.warehouse_id = w.id AND s.status = 'active' \
            AND s.used_cbm < s.capacity_cbm) AS remaining_slots, \
         CAST((SELECT COALESCE(SUM(CASE WHEN s.capacity_cbm > s.used_cbm \
            THEN s.capacity_cbm - s.used_cbm ELSE 0 END), 0.0) FROM biz_slot s \
            WHERE s.warehouse_id = w.id AND s.status = 'active') AS REAL) AS available_cbm \
         FROM biz_warehouse w {filter} ORDER BY w.id LIMIT ? OFFSET ?"
    ))
    .bind(&pattern)
    .bind(&pattern)
    .bind(&pattern)
    .bind(query.page_size())
    .bind(query.offset())
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(Page::new(items, total, query.page(), query.page_size())))
}

pub async fn create_warehouse(
    State(state): State<AppState>,
    Json(payload): Json<WarehouseRequest>,
) -> Result<(StatusCode, Json<Warehouse>), AppError> {
    let code = require_text(&payload.code, "仓库编码", 32)?;
    let name = require_text(&payload.name, "仓库名称", 64)?;
    let address = optional_text(payload.address, 128)?;

    let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM biz_warehouse WHERE code = ?")
        .bind(&code)
        .fetch_optional(&state.pool)
        .await?;
    if exists.is_some() {
        return Err(AppError::Conflict("仓库编码已存在".to_string()));
    }
    let ts = now();
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO biz_warehouse (code, name, address, status, created_at) \
         VALUES (?, ?, ?, 'active', ?) RETURNING id",
    )
    .bind(&code)
    .bind(&name)
    .bind(&address)
    .bind(&ts)
    .fetch_one(&state.pool)
    .await?;
    Ok((StatusCode::CREATED, Json(fetch_warehouse(&state, id).await?)))
}

pub async fn update_warehouse(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<UpdateWarehouseRequest>,
) -> Result<Json<Warehouse>, AppError> {
    let current = fetch_warehouse(&state, id).await?;
    let name = match payload.name {
        Some(value) => require_text(&value, "仓库名称", 64)?,
        None => current.name,
    };
    let address = match payload.address {
        Some(value) => optional_text(Some(value), 128)?,
        None => current.address,
    };
    let status = match payload.status {
        Some(value) if matches!(value.as_str(), "active" | "disabled") => value,
        Some(_) => return Err(AppError::BadRequest("状态只能是 active 或 disabled".to_string())),
        None => current.status,
    };
    let mut tx = state.pool.begin().await?;
    sqlx::query("UPDATE biz_warehouse SET name = ?, address = ?, status = ? WHERE id = ?")
        .bind(&name)
        .bind(&address)
        .bind(&status)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    // PRD v2.0：停用仓库时自动解绑该仓设备，避免设备继续指向不可用仓库。
    if status == "disabled" {
        sqlx::query(
            "UPDATE biz_device SET warehouse_id = NULL, status = 'unbound', bound_at = NULL \
             WHERE warehouse_id = ?",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(Json(fetch_warehouse(&state, id).await?))
}

async fn fetch_warehouse(state: &AppState, id: i64) -> Result<Warehouse, AppError> {
    sqlx::query_as::<_, Warehouse>(
        "SELECT w.*, (SELECT COUNT(*) FROM biz_slot s WHERE s.warehouse_id = w.id) AS slot_count, \
         (SELECT COUNT(*) FROM biz_slot s WHERE s.warehouse_id = w.id AND s.status = 'active' \
            AND s.used_cbm < s.capacity_cbm) AS remaining_slots, \
         CAST((SELECT COALESCE(SUM(CASE WHEN s.capacity_cbm > s.used_cbm \
            THEN s.capacity_cbm - s.used_cbm ELSE 0 END), 0.0) FROM biz_slot s \
            WHERE s.warehouse_id = w.id AND s.status = 'active') AS REAL) AS available_cbm \
         FROM biz_warehouse w WHERE w.id = ?",
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("仓库不存在".to_string()))
}

const SLOT_SELECT: &str = "SELECT s.id, s.warehouse_id, w.code AS warehouse_code, w.name AS warehouse_name, \
     s.code, s.capacity_cbm, s.max_weight_ton, s.used_cbm, s.used_weight_ton, s.status \
     FROM biz_slot s JOIN biz_warehouse w ON w.id = s.warehouse_id";

pub async fn list_warehouse_slots(
    State(state): State<AppState>,
    Path(warehouse_id): Path<i64>,
) -> Result<Json<Vec<Slot>>, AppError> {
    fetch_warehouse(&state, warehouse_id).await?;
    let items = sqlx::query_as::<_, Slot>(&format!(
        "{SLOT_SELECT} WHERE s.warehouse_id = ? ORDER BY s.code"
    ))
    .bind(warehouse_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(items))
}

pub async fn list_slots(
    State(state): State<AppState>,
    Query(query): Query<SlotQuery>,
) -> Result<Json<Page<Slot>>, AppError> {
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let keyword = query
        .keyword
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| format!("%{value}%"))
        .unwrap_or_else(|| "%".to_string());
    let filter = "WHERE s.warehouse_id = COALESCE(?, s.warehouse_id) \
                  AND (s.code LIKE ? OR w.name LIKE ?)";
    let total: i64 = sqlx::query_scalar(&format!(
        "SELECT COUNT(*) FROM biz_slot s JOIN biz_warehouse w ON w.id = s.warehouse_id {filter}"
    ))
    .bind(query.warehouse_id)
    .bind(&keyword)
    .bind(&keyword)
    .fetch_one(&state.pool)
    .await?;
    let items = sqlx::query_as::<_, Slot>(&format!(
        "{SLOT_SELECT} {filter} ORDER BY s.warehouse_id, s.code LIMIT ? OFFSET ?"
    ))
    .bind(query.warehouse_id)
    .bind(&keyword)
    .bind(&keyword)
    .bind(page_size)
    .bind((page - 1) * page_size)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(Page::new(items, total, page, page_size)))
}

pub async fn create_slot(
    State(state): State<AppState>,
    Path(warehouse_id): Path<i64>,
    Json(payload): Json<SlotRequest>,
) -> Result<(StatusCode, Json<Slot>), AppError> {
    fetch_warehouse(&state, warehouse_id).await?;
    let code = require_text(&payload.code, "库位编码", 32)?;
    validate_slot_numbers(payload.capacity_cbm, payload.max_weight_ton)?;

    let exists: Option<i64> =
        sqlx::query_scalar("SELECT id FROM biz_slot WHERE warehouse_id = ? AND code = ?")
            .bind(warehouse_id)
            .bind(&code)
            .fetch_optional(&state.pool)
            .await?;
    if exists.is_some() {
        return Err(AppError::Conflict("该仓库下库位编码已存在".to_string()));
    }
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO biz_slot (warehouse_id, code, capacity_cbm, max_weight_ton, \
         used_cbm, used_weight_ton, status) VALUES (?, ?, ?, ?, 0, 0, 'active') RETURNING id",
    )
    .bind(warehouse_id)
    .bind(&code)
    .bind(payload.capacity_cbm)
    .bind(payload.max_weight_ton)
    .fetch_one(&state.pool)
    .await?;
    Ok((StatusCode::CREATED, Json(fetch_slot(&state, id).await?)))
}

pub async fn update_slot(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<UpdateSlotRequest>,
) -> Result<Json<Slot>, AppError> {
    let current = fetch_slot(&state, id).await?;
    let capacity = payload.capacity_cbm.unwrap_or(current.capacity_cbm);
    let max_weight = payload.max_weight_ton.unwrap_or(current.max_weight_ton);
    validate_slot_numbers(capacity, max_weight)?;
    if capacity < current.used_cbm || max_weight < current.used_weight_ton {
        return Err(AppError::BadRequest(
            "容量或承重不能小于当前占用".to_string(),
        ));
    }
    let status = match payload.status {
        Some(value) if matches!(value.as_str(), "active" | "disabled") => value,
        Some(_) => return Err(AppError::BadRequest("状态只能是 active 或 disabled".to_string())),
        None => current.status,
    };
    sqlx::query(
        "UPDATE biz_slot SET capacity_cbm = ?, max_weight_ton = ?, status = ? WHERE id = ?",
    )
    .bind(capacity)
    .bind(max_weight)
    .bind(status)
    .bind(id)
    .execute(&state.pool)
    .await?;
    Ok(Json(fetch_slot(&state, id).await?))
}

async fn fetch_slot(state: &AppState, id: i64) -> Result<Slot, AppError> {
    sqlx::query_as::<_, Slot>(&format!("{SLOT_SELECT} WHERE s.id = ?"))
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound("库位不存在".to_string()))
}

fn validate_slot_numbers(capacity_cbm: f64, max_weight_ton: f64) -> Result<(), AppError> {
    if capacity_cbm <= 0.0 || !capacity_cbm.is_finite() {
        return Err(AppError::BadRequest("容量必须大于 0".to_string()));
    }
    if max_weight_ton <= 0.0 || !max_weight_ton.is_finite() {
        return Err(AppError::BadRequest("承重上限必须大于 0".to_string()));
    }
    Ok(())
}

// ---------- 设备绑定 ----------

#[derive(Debug, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: i64,
    pub device_no: String,
    pub warehouse_id: Option<i64>,
    pub warehouse_name: Option<String>,
    pub status: String,
    pub bound_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateDeviceRequest {
    pub device_no: String,
    pub warehouse_id: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDeviceRequest {
    pub warehouse_id: Option<i64>,
    pub status: Option<String>,
}

const DEVICE_SELECT: &str = "SELECT d.id, d.device_no, d.warehouse_id, w.name AS warehouse_name, \
     d.status, d.bound_at, d.created_at FROM biz_device d \
     LEFT JOIN biz_warehouse w ON w.id = d.warehouse_id";

pub async fn list_devices(
    State(state): State<AppState>,
    Query(query): Query<PageQuery>,
) -> Result<Json<Page<Device>>, AppError> {
    let pattern = query.keyword().unwrap_or_else(|| "%".to_string());
    let filter = "WHERE d.device_no LIKE ? OR w.name LIKE ?";
    let total: i64 = sqlx::query_scalar(&format!(
        "SELECT COUNT(*) FROM biz_device d LEFT JOIN biz_warehouse w ON w.id = d.warehouse_id {filter}"
    ))
    .bind(&pattern)
    .bind(&pattern)
    .fetch_one(&state.pool)
    .await?;
    let items = sqlx::query_as::<_, Device>(&format!(
        "{DEVICE_SELECT} {filter} ORDER BY d.id DESC LIMIT ? OFFSET ?"
    ))
    .bind(&pattern)
    .bind(&pattern)
    .bind(query.page_size())
    .bind(query.offset())
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(Page::new(items, total, query.page(), query.page_size())))
}

pub async fn create_device(
    State(state): State<AppState>,
    Json(payload): Json<CreateDeviceRequest>,
) -> Result<(StatusCode, Json<Device>), AppError> {
    let device_no = require_text(&payload.device_no, "设备编号", 64)?;
    let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM biz_device WHERE device_no = ?")
        .bind(&device_no)
        .fetch_optional(&state.pool)
        .await?;
    if exists.is_some() {
        return Err(AppError::Conflict("设备编号已存在".to_string()));
    }
    if let Some(warehouse_id) = payload.warehouse_id {
        fetch_warehouse(&state, warehouse_id).await?;
    }
    let ts = now();
    let status = if payload.warehouse_id.is_some() { "bound" } else { "unbound" };
    let bound_at = payload.warehouse_id.map(|_| ts.clone());
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO biz_device (device_no, warehouse_id, status, bound_at, created_at) \
         VALUES (?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(&device_no)
    .bind(payload.warehouse_id)
    .bind(status)
    .bind(bound_at)
    .bind(&ts)
    .fetch_one(&state.pool)
    .await?;
    Ok((StatusCode::CREATED, Json(fetch_device(&state, id).await?)))
}

pub async fn update_device(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<UpdateDeviceRequest>,
) -> Result<Json<Device>, AppError> {
    let current = fetch_device(&state, id).await?;
    let warehouse_id = payload.warehouse_id.or(current.warehouse_id);
    let status = match payload.status {
        Some(value) if matches!(value.as_str(), "bound" | "unbound") => value,
        Some(_) => return Err(AppError::BadRequest("状态只能是 bound 或 unbound".to_string())),
        None => {
            if warehouse_id.is_some() {
                "bound".to_string()
            } else {
                "unbound".to_string()
            }
        }
    };
    // 解绑时清空仓库；绑定时校验仓库存在。
    let warehouse_id = if status == "unbound" {
        None
    } else {
        match warehouse_id {
            Some(value) => {
                fetch_warehouse(&state, value).await?;
                Some(value)
            }
            None => return Err(AppError::BadRequest("绑定状态必须指定仓库".to_string())),
        }
    };
    let bound_at = if status == "bound" {
        current.bound_at.or_else(|| Some(now()))
    } else {
        None
    };
    sqlx::query("UPDATE biz_device SET warehouse_id = ?, status = ?, bound_at = ? WHERE id = ?")
        .bind(warehouse_id)
        .bind(&status)
        .bind(bound_at)
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(Json(fetch_device(&state, id).await?))
}

async fn fetch_device(state: &AppState, id: i64) -> Result<Device, AppError> {
    sqlx::query_as::<_, Device>(&format!("{DEVICE_SELECT} WHERE d.id = ?"))
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound("设备不存在".to_string()))
}
