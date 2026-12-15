//! 入库、出库、改单与作废。

use axum::extract::{Extension, Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use super::{next_doc_no, now, optional_text, parse_date, today, Page};
use crate::app::AppState;
use crate::auth::{verify_password, AuthUser};
use crate::domain::{self, OutboundError};
use crate::error::AppError;

#[derive(Debug, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Batch {
    pub id: i64,
    pub batch_no: String,
    pub customer_id: i64,
    pub customer_name: String,
    pub product_id: i64,
    pub product_name: String,
    pub warehouse_id: i64,
    pub warehouse_code: String,
    pub slot_id: i64,
    pub slot_code: String,
    pub container_no: String,
    pub mark_no: String,
    pub rate_id: Option<i64>,
    pub billing_unit: String,
    pub unit_price: f64,
    pub free_days: i64,
    pub boxes: i64,
    pub volume_cbm: f64,
    pub weight_ton: f64,
    pub remaining_boxes: i64,
    pub remaining_cbm: f64,
    pub remaining_weight_ton: f64,
    pub status: String,
    pub inbound_at: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Outbound {
    pub id: i64,
    pub out_no: String,
    pub batch_id: i64,
    pub batch_no: String,
    pub customer_id: i64,
    pub customer_name: String,
    pub product_id: i64,
    pub product_name: String,
    pub warehouse_id: i64,
    pub warehouse_code: String,
    pub slot_id: i64,
    pub slot_code: String,
    pub boxes: i64,
    pub volume_cbm: f64,
    pub weight_ton: f64,
    pub rent: f64,
    pub is_partial: i64,
    pub charge_days: i64,
    pub days: i64,
    pub status: String,
    pub out_at: String,
    pub created_at: String,
    pub voided_at: Option<String>,
}

const BATCH_SELECT: &str = "SELECT b.id, b.batch_no, b.customer_id, c.name AS customer_name, \
     b.product_id, p.name AS product_name, b.warehouse_id, w.code AS warehouse_code, \
     b.slot_id, s.code AS slot_code, b.container_no, b.mark_no, b.rate_id, b.billing_unit, \
     b.unit_price, b.free_days, b.boxes, b.volume_cbm, b.weight_ton, b.remaining_boxes, \
     b.remaining_cbm, b.remaining_weight_ton, b.status, b.inbound_at, b.created_at, b.updated_at \
     FROM biz_batch b \
     JOIN biz_customer c ON c.id = b.customer_id \
     JOIN biz_product p ON p.id = b.product_id \
     JOIN biz_warehouse w ON w.id = b.warehouse_id \
     JOIN biz_slot s ON s.id = b.slot_id";

const OUTBOUND_SELECT: &str = "SELECT o.id, o.out_no, o.batch_id, b.batch_no, o.customer_id, \
     c.name AS customer_name, o.product_id, p.name AS product_name, o.warehouse_id, \
     w.code AS warehouse_code, o.slot_id, s.code AS slot_code, o.boxes, o.volume_cbm, \
     o.weight_ton, o.rent, o.is_partial, o.charge_days, o.days, o.status, o.out_at, \
     o.created_at, o.voided_at \
     FROM biz_outbound o \
     JOIN biz_batch b ON b.id = o.batch_id \
     JOIN biz_customer c ON c.id = o.customer_id \
     JOIN biz_product p ON p.id = o.product_id \
     JOIN biz_warehouse w ON w.id = o.warehouse_id \
     JOIN biz_slot s ON s.id = o.slot_id";

// ---------- 入库 ----------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InboundRequest {
    pub customer_id: i64,
    pub product_id: i64,
    pub warehouse_id: i64,
    pub slot_id: Option<i64>,
    pub container_no: Option<String>,
    pub mark_no: Option<String>,
    pub rate_id: Option<i64>,
    pub boxes: i64,
    pub volume_cbm: Option<f64>,
    pub weight_ton: Option<f64>,
    pub inbound_at: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InboundQuery {
    pub page: Option<i64>,
    pub page_size: Option<i64>,
    pub customer_id: Option<i64>,
    pub warehouse_id: Option<i64>,
    pub keyword: Option<String>,
    pub status: Option<String>,
}

pub async fn create_inbound(
    State(state): State<AppState>,
    Json(payload): Json<InboundRequest>,
) -> Result<(StatusCode, Json<Batch>), AppError> {
    if payload.boxes <= 0 {
        return Err(AppError::BadRequest("箱数必须大于 0".to_string()));
    }
    let volume = payload
        .volume_cbm
        .filter(|value| *value > 0.0 && value.is_finite())
        .ok_or_else(|| AppError::BadRequest("入库体积必须大于 0".to_string()))?;

    let customer_status: Option<String> =
        sqlx::query_scalar("SELECT status FROM biz_customer WHERE id = ?")
            .bind(payload.customer_id)
            .fetch_optional(&state.pool)
            .await?;
    match customer_status.as_deref() {
        Some("active") => {}
        Some(_) => return Err(AppError::BadRequest("客户已停用".to_string())),
        None => return Err(AppError::NotFound("客户不存在".to_string())),
    }

    let product: Option<(f64, String)> =
        sqlx::query_as("SELECT density, status FROM biz_product WHERE id = ?")
            .bind(payload.product_id)
            .fetch_optional(&state.pool)
            .await?;
    let (density, product_status) =
        product.ok_or_else(|| AppError::NotFound("品名不存在".to_string()))?;
    if product_status != "active" {
        return Err(AppError::BadRequest("品名已停用".to_string()));
    }

    let warehouse_status: Option<String> =
        sqlx::query_scalar("SELECT status FROM biz_warehouse WHERE id = ?")
            .bind(payload.warehouse_id)
            .fetch_optional(&state.pool)
            .await?;
    match warehouse_status.as_deref() {
        Some("active") => {}
        Some(_) => return Err(AppError::BadRequest("仓库已停用".to_string())),
        None => return Err(AppError::NotFound("仓库不存在".to_string())),
    }

    ensure_not_locked(&state, payload.warehouse_id).await?;

    let (rate_id, unit_price, free_days, billing_unit) =
        resolve_rate(&state, payload.customer_id, payload.rate_id).await?;

    let weight = payload
        .weight_ton
        .unwrap_or_else(|| domain::round3(volume * density));
    if weight <= 0.0 {
        return Err(AppError::BadRequest("重量必须大于 0".to_string()));
    }

    let slot_id = match payload.slot_id {
        Some(id) => {
            let slot: Option<(i64, f64, f64, f64, f64)> = sqlx::query_as(
                "SELECT warehouse_id, capacity_cbm, max_weight_ton, used_cbm, used_weight_ton \
                 FROM biz_slot WHERE id = ?",
            )
            .bind(id)
            .fetch_optional(&state.pool)
            .await?;
            let (slot_warehouse, _, _, _, _) =
                slot.ok_or_else(|| AppError::NotFound("库位不存在".to_string()))?;
            if slot_warehouse != payload.warehouse_id {
                return Err(AppError::BadRequest("库位不属于该仓库".to_string()));
            }
            id
        }
        None => recommend_slot(&state, payload.warehouse_id, volume, weight).await?,
    };

    let doc_status = match payload.status.as_deref() {
        None | Some("confirmed") => "confirmed",
        Some("draft") => "draft",
        Some(_) => {
            return Err(AppError::BadRequest(
                "入库状态只能是 draft 或 confirmed".to_string(),
            ))
        }
    };
    let inbound_at = match payload.inbound_at {
        Some(value) => parse_date(&value, "入库日期")?,
        None => NaiveDate::parse_from_str(&today(), "%Y-%m-%d")
            .map_err(|_| AppError::BadRequest("系统日期异常".to_string()))?,
    };
    let inbound_at_text = inbound_at.format("%Y-%m-%d").to_string();

    let batch_no = next_doc_no(&state.pool, "biz_batch", "batch_no", "IN", &inbound_at_text).await?;
    let mut tx = state.pool.begin().await?;
    if doc_status == "confirmed" {
        occupy_slot(&mut tx, slot_id, volume, weight).await?;
    }
    let ts = now();
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO biz_batch (batch_no, customer_id, product_id, warehouse_id, slot_id, \
         container_no, mark_no, rate_id, billing_unit, unit_price, free_days, boxes, volume_cbm, \
         weight_ton, remaining_boxes, remaining_cbm, remaining_weight_ton, status, inbound_at, \
         created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(&batch_no)
    .bind(payload.customer_id)
    .bind(payload.product_id)
    .bind(payload.warehouse_id)
    .bind(slot_id)
    .bind(optional_text(payload.container_no, 64)?)
    .bind(optional_text(payload.mark_no, 64)?)
    .bind(rate_id)
    .bind(billing_unit)
    .bind(unit_price)
    .bind(free_days)
    .bind(payload.boxes)
    .bind(volume)
    .bind(weight)
    .bind(payload.boxes)
    .bind(volume)
    .bind(weight)
    .bind(doc_status)
    .bind(&inbound_at_text)
    .bind(&ts)
    .bind(&ts)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(fetch_batch(&state, id).await?)))
}

async fn resolve_rate(
    state: &AppState,
    customer_id: i64,
    rate_id: Option<i64>,
) -> Result<(Option<i64>, f64, i64, String), AppError> {
    let row: Option<(i64, f64, i64, String, i64)> = match rate_id {
        Some(id) => {
            sqlx::query_as(
                "SELECT id, unit_price, free_days, billing_unit, customer_id \
                 FROM biz_customer_rate WHERE id = ? AND status = 'active'",
            )
            .bind(id)
            .fetch_optional(&state.pool)
            .await?
        }
        None => {
            sqlx::query_as(
                "SELECT id, unit_price, free_days, billing_unit, customer_id \
                 FROM biz_customer_rate WHERE customer_id = ? AND status = 'active' \
                 ORDER BY is_default DESC, id LIMIT 1",
            )
            .bind(customer_id)
            .fetch_optional(&state.pool)
            .await?
        }
    };
    let (id, unit_price, free_days, billing_unit, owner) =
        row.ok_or_else(|| AppError::BadRequest("客户未配置有效费率".to_string()))?;
    if owner != customer_id {
        return Err(AppError::BadRequest("费率不属于该客户".to_string()));
    }
    Ok((Some(id), unit_price, free_days, billing_unit))
}

async fn ensure_not_locked(state: &AppState, warehouse_id: i64) -> Result<(), AppError> {
    let locked: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM biz_stocktake WHERE warehouse_id = ? AND status = 'locked'",
    )
    .bind(warehouse_id)
    .fetch_one(&state.pool)
    .await?;
    if locked > 0 {
        return Err(AppError::Conflict(
            "该仓库正在盘点锁定中，禁止出入库".to_string(),
        ));
    }
    Ok(())
}

async fn recommend_slot(
    state: &AppState,
    warehouse_id: i64,
    volume: f64,
    weight: f64,
) -> Result<i64, AppError> {
    let slot: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM biz_slot WHERE warehouse_id = ? AND status = 'active' \
         AND capacity_cbm - used_cbm >= ? AND max_weight_ton - used_weight_ton >= ? \
         ORDER BY (capacity_cbm - used_cbm) ASC, id ASC LIMIT 1",
    )
    .bind(warehouse_id)
    .bind(volume)
    .bind(weight)
    .fetch_optional(&state.pool)
    .await?;
    slot.ok_or_else(|| AppError::BadRequest("无可用库位：容量或承重不足".to_string()))
}

async fn occupy_slot(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    slot_id: i64,
    volume: f64,
    weight: f64,
) -> Result<(), AppError> {
    let row: Option<(f64, f64, f64, f64)> = sqlx::query_as(
        "SELECT capacity_cbm, max_weight_ton, used_cbm, used_weight_ton FROM biz_slot WHERE id = ?",
    )
    .bind(slot_id)
    .fetch_optional(&mut **tx)
    .await?;
    let (capacity, max_weight, used_cbm, used_weight) =
        row.ok_or_else(|| AppError::NotFound("库位不存在".to_string()))?;
    if !domain::fits_capacity(used_cbm, volume, capacity) {
        return Err(AppError::BadRequest("库位容量不足，已超容".to_string()));
    }
    if !domain::fits_weight(used_weight, weight, max_weight) {
        return Err(AppError::BadRequest("库位承重不足，已超重".to_string()));
    }
    sqlx::query("UPDATE biz_slot SET used_cbm = ROUND(used_cbm + ?, 3), \
                 used_weight_ton = ROUND(used_weight_ton + ?, 3) WHERE id = ?")
        .bind(volume)
        .bind(weight)
        .bind(slot_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

pub async fn list_inbound(
    State(state): State<AppState>,
    Query(query): Query<InboundQuery>,
) -> Result<Json<Page<Batch>>, AppError> {
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let pattern = query
        .keyword
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| format!("%{value}%"))
        .unwrap_or_else(|| "%".to_string());
    let status = query.status.unwrap_or_default();
    let filter = "WHERE b.customer_id = COALESCE(?, b.customer_id) \
                  AND b.warehouse_id = COALESCE(?, b.warehouse_id) \
                  AND (b.batch_no LIKE ? OR b.container_no LIKE ? OR b.mark_no LIKE ?) \
                  AND (? = '' OR b.status = ?)";
    let total: i64 = sqlx::query_scalar(&format!(
        "SELECT COUNT(*) FROM biz_batch b {filter}"
    ))
    .bind(query.customer_id)
    .bind(query.warehouse_id)
    .bind(&pattern)
    .bind(&pattern)
    .bind(&pattern)
    .bind(&status)
    .bind(&status)
    .fetch_one(&state.pool)
    .await?;
    let items = sqlx::query_as::<_, Batch>(&format!(
        "{BATCH_SELECT} {filter} ORDER BY b.id DESC LIMIT ? OFFSET ?"
    ))
    .bind(query.customer_id)
    .bind(query.warehouse_id)
    .bind(&pattern)
    .bind(&pattern)
    .bind(&pattern)
    .bind(&status)
    .bind(&status)
    .bind(page_size)
    .bind((page - 1) * page_size)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(Page::new(items, total, page, page_size)))
}

async fn fetch_batch(state: &AppState, id: i64) -> Result<Batch, AppError> {
    sqlx::query_as::<_, Batch>(&format!("{BATCH_SELECT} WHERE b.id = ?"))
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound("批次不存在".to_string()))
}

// ---------- 出库 ----------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutboundRequest {
    pub batch_id: i64,
    pub boxes: Option<i64>,
    pub volume_cbm: Option<f64>,
    pub out_at: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutboundQuery {
    pub page: Option<i64>,
    pub page_size: Option<i64>,
    pub customer_id: Option<i64>,
    pub batch_id: Option<i64>,
    pub from: Option<String>,
    pub to: Option<String>,
}

pub async fn create_outbound(
    State(state): State<AppState>,
    Json(payload): Json<OutboundRequest>,
) -> Result<(StatusCode, Json<Outbound>), AppError> {
    let row: Option<BatchRow> = sqlx::query_as(
        "SELECT customer_id, product_id, warehouse_id, slot_id, remaining_boxes, remaining_cbm, \
         remaining_weight_ton, unit_price, free_days, billing_unit, status, inbound_at \
         FROM biz_batch WHERE id = ?",
    )
    .bind(payload.batch_id)
    .fetch_optional(&state.pool)
    .await?;
    let batch = row.ok_or_else(|| AppError::NotFound("批次不存在".to_string()))?;
    if batch.status != "confirmed" {
        return Err(AppError::Conflict("批次未确认或已作废，不能出库".to_string()));
    }
    if batch.remaining_boxes <= 0 {
        return Err(AppError::Conflict("批次已全部出库".to_string()));
    }
    ensure_not_locked(&state, batch.warehouse_id).await?;

    let split = domain::split_outbound(
        batch.remaining_boxes,
        batch.remaining_cbm,
        batch.remaining_weight_ton,
        payload.boxes,
        payload.volume_cbm,
    )
    .map_err(outbound_error)?;

    let out_at = match payload.out_at {
        Some(value) => parse_date(&value, "出库日期")?,
        None => NaiveDate::parse_from_str(&today(), "%Y-%m-%d")
            .map_err(|_| AppError::BadRequest("系统日期异常".to_string()))?,
    };
    let in_at = NaiveDate::parse_from_str(&batch.inbound_at, "%Y-%m-%d")
        .map_err(|_| AppError::BadRequest("批次入库日期异常".to_string()))?;
    if out_at < in_at {
        return Err(AppError::BadRequest("出库日期不能早于入库日期".to_string()));
    }
    let out_at_text = out_at.format("%Y-%m-%d").to_string();

    let days = domain::days_between(out_at, in_at);
    let charge = domain::charge_days(days, batch.free_days);
    let rent = if batch.billing_unit == "ton_day" {
        domain::rent(charge, split.weight_ton, batch.unit_price)
    } else {
        domain::rent(charge, split.volume_cbm, batch.unit_price)
    };
    let is_partial = i64::from(split.is_partial);

    let out_no = next_doc_no(&state.pool, "biz_outbound", "out_no", "OUT", &out_at_text).await?;
    let mut tx = state.pool.begin().await?;
    let ts = now();
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO biz_outbound (out_no, batch_id, customer_id, product_id, warehouse_id, \
         slot_id, boxes, volume_cbm, weight_ton, rent, is_partial, charge_days, days, status, \
         out_at, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'confirmed', ?, ?, ?) RETURNING id",
    )
    .bind(&out_no)
    .bind(payload.batch_id)
    .bind(batch.customer_id)
    .bind(batch.product_id)
    .bind(batch.warehouse_id)
    .bind(batch.slot_id)
    .bind(split.boxes)
    .bind(split.volume_cbm)
    .bind(split.weight_ton)
    .bind(rent)
    .bind(is_partial)
    .bind(charge)
    .bind(days)
    .bind(&out_at_text)
    .bind(&ts)
    .bind(&ts)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query(
        "UPDATE biz_batch SET remaining_boxes = remaining_boxes - ?, \
         remaining_cbm = ROUND(remaining_cbm - ?, 3), \
         remaining_weight_ton = ROUND(remaining_weight_ton - ?, 3), updated_at = ? WHERE id = ?",
    )
    .bind(split.boxes)
    .bind(split.volume_cbm)
    .bind(split.weight_ton)
    .bind(&ts)
    .bind(payload.batch_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "UPDATE biz_slot SET used_cbm = MAX(0, ROUND(used_cbm - ?, 3)), \
         used_weight_ton = MAX(0, ROUND(used_weight_ton - ?, 3)) WHERE id = ?",
    )
    .bind(split.volume_cbm)
    .bind(split.weight_ton)
    .bind(batch.slot_id)
    .execute(&mut *tx)
    .await?;

    // 出库即结算点：该客户所有未收杂费一并标记已收。
    sqlx::query(
        "UPDATE biz_fee SET paid = 1, settle_ref = ?, settle_date = ? \
         WHERE customer_id = ? AND paid = 0",
    )
    .bind(&out_no)
    .bind(&out_at_text)
    .bind(batch.customer_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(fetch_outbound(&state, id).await?)))
}

#[derive(Debug, FromRow)]
struct BatchRow {
    customer_id: i64,
    product_id: i64,
    warehouse_id: i64,
    slot_id: i64,
    remaining_boxes: i64,
    remaining_cbm: f64,
    remaining_weight_ton: f64,
    unit_price: f64,
    free_days: i64,
    billing_unit: String,
    status: String,
    inbound_at: String,
}

fn outbound_error(err: OutboundError) -> AppError {
    match err {
        OutboundError::Empty => AppError::Conflict("批次已全部出库".to_string()),
        OutboundError::NonPositive => AppError::BadRequest("出库箱数与体积必须大于 0".to_string()),
        OutboundError::OverBoxes => AppError::BadRequest("出库箱数超过剩余箱数，不允许超发".to_string()),
        OutboundError::OverVolume => AppError::BadRequest("出库体积超过剩余体积，不允许超发".to_string()),
    }
}

pub async fn list_outbound(
    State(state): State<AppState>,
    Query(query): Query<OutboundQuery>,
) -> Result<Json<Page<Outbound>>, AppError> {
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let from = query.from.unwrap_or_else(|| "0000-01-01".to_string());
    let to = query.to.unwrap_or_else(|| "9999-12-31".to_string());
    let filter = "WHERE o.customer_id = COALESCE(?, o.customer_id) \
                  AND o.batch_id = COALESCE(?, o.batch_id) \
                  AND o.out_at >= ? AND o.out_at <= ?";
    let total: i64 = sqlx::query_scalar(&format!(
        "SELECT COUNT(*) FROM biz_outbound o {filter}"
    ))
    .bind(query.customer_id)
    .bind(query.batch_id)
    .bind(&from)
    .bind(&to)
    .fetch_one(&state.pool)
    .await?;
    let items = sqlx::query_as::<_, Outbound>(&format!(
        "{OUTBOUND_SELECT} {filter} ORDER BY o.id DESC LIMIT ? OFFSET ?"
    ))
    .bind(query.customer_id)
    .bind(query.batch_id)
    .bind(&from)
    .bind(&to)
    .bind(page_size)
    .bind((page - 1) * page_size)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(Page::new(items, total, page, page_size)))
}

async fn fetch_outbound(state: &AppState, id: i64) -> Result<Outbound, AppError> {
    sqlx::query_as::<_, Outbound>(&format!("{OUTBOUND_SELECT} WHERE o.id = ?"))
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound("出库单不存在".to_string()))
}

// ---------- 改单与作废 ----------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateBatchRequest {
    pub container_no: Option<String>,
    pub mark_no: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PasswordRequest {
    pub password: String,
}

pub async fn update_batch(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<UpdateBatchRequest>,
) -> Result<Json<Batch>, AppError> {
    let current = fetch_batch(&state, id).await?;
    if current.status == "void" {
        return Err(AppError::Conflict("已作废的单据不能修改".to_string()));
    }
    let container_no = match payload.container_no {
        Some(value) => optional_text(Some(value), 64)?,
        None => current.container_no.clone(),
    };
    let mark_no = match payload.mark_no {
        Some(value) => optional_text(Some(value), 64)?,
        None => current.mark_no.clone(),
    };

    if let Some(status) = payload.status {
        match status.as_str() {
            "confirmed" if current.status == "draft" => {
                let weight = current.remaining_weight_ton;
                let volume = current.remaining_cbm;
                let mut tx = state.pool.begin().await?;
                occupy_slot(&mut tx, current.slot_id, volume, weight).await?;
                tx.commit().await?;
                sqlx::query(
                    "UPDATE biz_batch SET container_no = ?, mark_no = ?, status = 'confirmed', \
                     updated_at = ? WHERE id = ?",
                )
                .bind(&container_no)
                .bind(&mark_no)
                .bind(now())
                .bind(id)
                .execute(&state.pool)
                .await?;
                return Ok(Json(fetch_batch(&state, id).await?));
            }
            "draft" if current.status != "draft" => {
                return Err(AppError::BadRequest("已确认的单据不能回退为草稿".to_string()));
            }
            "void" => {
                return Err(AppError::BadRequest(
                    "作废请使用带密码确认的作废接口".to_string(),
                ));
            }
            "draft" | "confirmed" => {}
            _ => return Err(AppError::BadRequest("状态只能是 draft 或 confirmed".to_string())),
        }
    }

    sqlx::query("UPDATE biz_batch SET container_no = ?, mark_no = ?, updated_at = ? WHERE id = ?")
        .bind(container_no)
        .bind(mark_no)
        .bind(now())
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(Json(fetch_batch(&state, id).await?))
}

pub async fn void_batch(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(id): Path<i64>,
    Json(payload): Json<PasswordRequest>,
) -> Result<Json<Batch>, AppError> {
    verify_password(&state.pool, user.user_id, &payload.password).await?;
    let current = fetch_batch(&state, id).await?;
    if current.status == "void" {
        return Err(AppError::Conflict("单据已作废".to_string()));
    }

    let mut tx = state.pool.begin().await?;
    if current.status == "confirmed" {
        sqlx::query(
            "UPDATE biz_slot SET used_cbm = MAX(0, ROUND(used_cbm - ?, 3)), \
             used_weight_ton = MAX(0, ROUND(used_weight_ton - ?, 3)) WHERE id = ?",
        )
        .bind(current.remaining_cbm)
        .bind(current.remaining_weight_ton)
        .bind(current.slot_id)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        "UPDATE biz_batch SET status = 'void', remaining_boxes = 0, remaining_cbm = 0, \
         remaining_weight_ton = 0, updated_at = ? WHERE id = ?",
    )
    .bind(now())
    .bind(id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(fetch_batch(&state, id).await?))
}

pub async fn void_outbound(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(id): Path<i64>,
    Json(payload): Json<PasswordRequest>,
) -> Result<Json<Outbound>, AppError> {
    verify_password(&state.pool, user.user_id, &payload.password).await?;
    let current = fetch_outbound(&state, id).await?;
    if current.status == "void" {
        return Err(AppError::Conflict("出库单已作废".to_string()));
    }
    let batch_status: String = sqlx::query_scalar("SELECT status FROM biz_batch WHERE id = ?")
        .bind(current.batch_id)
        .fetch_one(&state.pool)
        .await?;
    if batch_status == "void" {
        return Err(AppError::Conflict("所属批次已作废，不能回滚出库单".to_string()));
    }

    let ts = now();
    let mut tx = state.pool.begin().await?;
    sqlx::query(
        "UPDATE biz_batch SET remaining_boxes = remaining_boxes + ?, \
         remaining_cbm = ROUND(remaining_cbm + ?, 3), \
         remaining_weight_ton = ROUND(remaining_weight_ton + ?, 3), \
         status = 'confirmed', updated_at = ? WHERE id = ?",
    )
    .bind(current.boxes)
    .bind(current.volume_cbm)
    .bind(current.weight_ton)
    .bind(&ts)
    .bind(current.batch_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE biz_slot SET used_cbm = ROUND(used_cbm + ?, 3), \
         used_weight_ton = ROUND(used_weight_ton + ?, 3) WHERE id = ?",
    )
    .bind(current.volume_cbm)
    .bind(current.weight_ton)
    .bind(current.slot_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE biz_outbound SET status = 'void', voided_at = ?, updated_at = ? WHERE id = ?")
        .bind(&ts)
        .bind(&ts)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(fetch_outbound(&state, id).await?))
}

/// 数据看板汇总。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSummary {
    pub in_stock_batches: i64,
    pub in_stock_boxes: i64,
    pub today_outbound: i64,
    pub locked_stocktakes: i64,
    pub unpaid_fees: i64,
    pub total_customers: i64,
}

pub async fn dashboard_summary(
    State(state): State<AppState>,
) -> Result<Json<DashboardSummary>, AppError> {
    let day = today();
    let in_stock_batches: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM biz_batch WHERE status = 'confirmed' AND remaining_boxes > 0",
    )
    .fetch_one(&state.pool)
    .await?;
    let in_stock_boxes: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(remaining_boxes), 0) FROM biz_batch \
         WHERE status = 'confirmed' AND remaining_boxes > 0",
    )
    .fetch_one(&state.pool)
    .await?;
    let today_outbound: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM biz_outbound WHERE status = 'confirmed' AND out_at = ?")
            .bind(&day)
            .fetch_one(&state.pool)
            .await?;
    let locked_stocktakes: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM biz_stocktake WHERE status = 'locked'")
            .fetch_one(&state.pool)
            .await?;
    let unpaid_fees: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM biz_fee WHERE paid = 0")
            .fetch_one(&state.pool)
            .await?;
    let total_customers: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM biz_customer")
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(DashboardSummary {
        in_stock_batches,
        in_stock_boxes,
        today_outbound,
        locked_stocktakes,
        unpaid_fees,
        total_customers,
    }))
}

/// 单号工具在种子脚本中复用。
pub async fn doc_no(
    state: &AppState,
    table: &str,
    column: &str,
    prefix: &str,
    date: &str,
) -> Result<String, AppError> {
    next_doc_no(&state.pool, table, column, prefix, date).await
}
