//! 转仓单：待确认 → 已完成。整批改仓，部分转仓拆出 `-T` 批次。

use axum::extract::{Extension, Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use super::alloc::{self, Allocation};
use super::{next_doc_no, now, optional_text, parse_date, today, Page};
use crate::app::AppState;
use crate::auth::AuthUser;
use crate::domain;
use crate::error::AppError;
use crate::idempotency;

#[derive(Debug, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Transfer {
    pub id: i64,
    pub transfer_no: String,
    pub transfer_date: String,
    pub customer_id: i64,
    pub customer_name: String,
    pub source_batch_id: i64,
    pub source_batch_no: String,
    pub source_warehouse_id: i64,
    pub source_warehouse_code: String,
    /// 源主库位；为空表示源批次库位待定。
    pub source_slot_id: Option<i64>,
    pub source_slot_code: String,
    /// 源批次全部分摊库位（含待定）。
    pub source_slot_codes: String,
    pub target_warehouse_id: i64,
    pub target_warehouse_code: String,
    pub target_slot_id: Option<i64>,
    pub target_slot_code: Option<String>,
    pub target_batch_id: Option<i64>,
    pub target_batch_no: Option<String>,
    pub container_no: String,
    pub mark_no: String,
    pub boxes: i64,
    pub volume_cbm: f64,
    pub weight_ton: f64,
    pub is_partial: i64,
    pub status: String,
    pub slot_over: i64,
    pub note: String,
    pub created_at: String,
    pub confirmed_at: Option<String>,
    pub reverted_at: Option<String>,
    pub reverted_by: Option<String>,
    pub revert_reason: String,
    pub reverse_of_id: Option<i64>,
}

const TRANSFER_SELECT: &str = "SELECT t.id, t.transfer_no, t.transfer_date, t.customer_id, \
     c.name AS customer_name, t.source_batch_id, t.source_batch_no, t.source_warehouse_id, \
     sw.code AS source_warehouse_code, t.source_slot_id, COALESCE(ss.code, '') AS source_slot_code, \
     COALESCE((SELECT GROUP_CONCAT(COALESCE(bss.code, '待定'), '+') FROM biz_batch_slot bs \
        LEFT JOIN biz_slot bss ON bss.id = bs.slot_id WHERE bs.batch_id = t.source_batch_id), \
        COALESCE(ss.code, '')) AS source_slot_codes, \
     t.target_warehouse_id, tw.code AS target_warehouse_code, t.target_slot_id, \
     ts.code AS target_slot_code, t.target_batch_id, t.target_batch_no, t.container_no, \
     t.mark_no, t.boxes, t.volume_cbm, t.weight_ton, t.is_partial, t.status, t.slot_over, \
     t.note, t.created_at, t.confirmed_at, t.reverted_at, t.reverted_by, \
     t.revert_reason, t.reverse_of_id \
     FROM biz_transfer t \
     JOIN biz_customer c ON c.id = t.customer_id \
     JOIN biz_warehouse sw ON sw.id = t.source_warehouse_id \
     JOIN biz_warehouse tw ON tw.id = t.target_warehouse_id \
     LEFT JOIN biz_slot ss ON ss.id = t.source_slot_id \
     LEFT JOIN biz_slot ts ON ts.id = t.target_slot_id";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferQuery {
    pub page: Option<i64>,
    pub page_size: Option<i64>,
    pub customer_id: Option<i64>,
    pub status: Option<String>,
    pub keyword: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTransferRequest {
    pub source_batch_id: i64,
    pub target_warehouse_id: i64,
    pub target_slot_id: Option<i64>,
    pub boxes: Option<i64>,
    pub volume_cbm: Option<f64>,
    pub transfer_date: Option<String>,
    pub note: Option<String>,
    pub client_request_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RevertTransferRequest {
    pub reason: Option<String>,
    pub client_request_id: Option<String>,
}

/// 作废 `-T` 批次时用于回补源批的关联信息。
pub struct PartialTransferLink {
    pub transfer_id: i64,
    pub source_batch_id: i64,
    pub target_slot_id: Option<i64>,
}

pub async fn find_confirmed_partial_target(
    state: &AppState,
    target_batch_id: i64,
) -> Result<Option<PartialTransferLink>, AppError> {
    let row: Option<(i64, i64, Option<i64>)> = sqlx::query_as(
        "SELECT id, source_batch_id, target_slot_id FROM biz_transfer \
         WHERE target_batch_id = ? AND is_partial = 1 AND status = 'confirmed' \
         ORDER BY id DESC LIMIT 1",
    )
    .bind(target_batch_id)
    .fetch_optional(&state.pool)
    .await?;
    Ok(row.map(|(transfer_id, source_batch_id, target_slot_id)| PartialTransferLink {
        transfer_id,
        source_batch_id,
        target_slot_id,
    }))
}

#[derive(Debug, FromRow)]
struct SourceBatch {
    id: i64,
    batch_no: String,
    customer_id: i64,
    product_id: i64,
    warehouse_id: i64,
    slot_id: Option<i64>,
    container_no: String,
    mark_no: String,
    mark_id: Option<i64>,
    salesperson_id: Option<i64>,
    rate_id: Option<i64>,
    billing_unit: String,
    unit_price: f64,
    free_days: i64,
    remaining_boxes: i64,
    remaining_cbm: f64,
    remaining_weight_ton: f64,
    inbound_at: String,
    status: String,
}

const SOURCE_SELECT: &str = "SELECT id, batch_no, customer_id, product_id, warehouse_id, slot_id, \
     container_no, mark_no, mark_id, salesperson_id, rate_id, billing_unit, unit_price, free_days, \
     remaining_boxes, remaining_cbm, remaining_weight_ton, inbound_at, status \
     FROM biz_batch WHERE id = ?";

pub async fn list_transfers(
    State(state): State<AppState>,
    Query(query): Query<TransferQuery>,
) -> Result<Json<Page<Transfer>>, AppError> {
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let keyword = query
        .keyword
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| format!("%{value}%"))
        .unwrap_or_else(|| "%".to_string());
    let status = query.status.unwrap_or_default();
    let filter = "WHERE t.customer_id = COALESCE(?, t.customer_id) \
                  AND (? = '' OR t.status = ?) \
                  AND (t.transfer_no LIKE ? OR t.source_batch_no LIKE ? \
                       OR COALESCE(t.target_batch_no, '') LIKE ? OR t.container_no LIKE ? \
                       OR t.mark_no LIKE ?)";
    let total: i64 = sqlx::query_scalar(&format!(
        "SELECT COUNT(*) FROM biz_transfer t {filter}"
    ))
    .bind(query.customer_id)
    .bind(&status)
    .bind(&status)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .fetch_one(&state.pool)
    .await?;
    let items = sqlx::query_as::<_, Transfer>(&format!(
        "{TRANSFER_SELECT} {filter} ORDER BY t.id DESC LIMIT ? OFFSET ?"
    ))
    .bind(query.customer_id)
    .bind(&status)
    .bind(&status)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .bind(page_size)
    .bind((page - 1) * page_size)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(Page::new(items, total, page, page_size)))
}

pub async fn create_transfer(
    State(state): State<AppState>,
    Json(payload): Json<CreateTransferRequest>,
) -> Result<(StatusCode, Json<Transfer>), AppError> {
    if let Some(existing) =
        idempotency::replay::<Transfer>(&state, payload.client_request_id.as_deref(), "transfer")
            .await?
    {
        return Ok((StatusCode::CREATED, Json(existing)));
    }
    let source = fetch_source(&state, payload.source_batch_id).await?;
    if source.status != "confirmed" {
        return Err(AppError::Conflict("源批次未确认或已作废，不能转仓".to_string()));
    }
    if source.remaining_boxes <= 0 {
        return Err(AppError::Conflict("源批次已无库存，不能转仓".to_string()));
    }
    ensure_not_locked(&state, source.warehouse_id).await?;
    if payload.target_warehouse_id == source.warehouse_id {
        return Err(AppError::BadRequest("转入仓不能与当前仓相同".to_string()));
    }
    ensure_active_warehouse(&state, payload.target_warehouse_id).await?;
    if let Some(slot_id) = payload.target_slot_id {
        ensure_target_slot(&state, payload.target_warehouse_id, slot_id).await?;
    }

    let boxes = payload
        .boxes
        .unwrap_or(source.remaining_boxes)
        .clamp(1, source.remaining_boxes);
    let volume = payload
        .volume_cbm
        .unwrap_or(source.remaining_cbm)
        .clamp(0.0, source.remaining_cbm);
    if !volume.is_finite() {
        return Err(AppError::BadRequest("转出体积非法".to_string()));
    }
    let whole = boxes == source.remaining_boxes && (volume - source.remaining_cbm).abs() < 0.0005;
    let weight = if whole {
        source.remaining_weight_ton
    } else if source.remaining_cbm > 0.0 {
        domain::round3(source.remaining_weight_ton * volume / source.remaining_cbm)
    } else {
        0.0
    };
    let is_partial = i64::from(!whole);

    let transfer_date = match payload.transfer_date {
        Some(value) => parse_date(&value, "转仓日期")?,
        None => NaiveDate::parse_from_str(&today(), "%Y-%m-%d")
            .map_err(|_| AppError::BadRequest("系统日期异常".to_string()))?,
    };
    let date_text = transfer_date.format("%Y-%m-%d").to_string();
    let transfer_no =
        next_doc_no(&state.pool, "biz_transfer", "transfer_no", "TR", &date_text).await?;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO biz_transfer (transfer_no, transfer_date, customer_id, source_batch_id, \
         source_batch_no, source_warehouse_id, source_slot_id, target_warehouse_id, target_slot_id, \
         container_no, mark_no, boxes, volume_cbm, weight_ton, is_partial, status, note, created_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'pending', ?, ?) RETURNING id",
    )
    .bind(&transfer_no)
    .bind(&date_text)
    .bind(source.customer_id)
    .bind(source.id)
    .bind(&source.batch_no)
    .bind(source.warehouse_id)
    .bind(source.slot_id)
    .bind(payload.target_warehouse_id)
    .bind(payload.target_slot_id)
    .bind(&source.container_no)
    .bind(&source.mark_no)
    .bind(boxes)
    .bind(domain::round3(volume))
    .bind(weight)
    .bind(is_partial)
    .bind(optional_text(payload.note, 128)?)
    .bind(now())
    .fetch_one(&state.pool)
    .await?;
    let transfer = fetch_transfer(&state, id).await?;
    idempotency::save(
        &state,
        payload.client_request_id.as_deref(),
        "transfer",
        &transfer,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(transfer)))
}

pub async fn confirm_transfer(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Transfer>, AppError> {
    let transfer = fetch_transfer(&state, id).await?;
    if transfer.status == "confirmed" {
        return Ok(Json(transfer));
    }
    if transfer.status == "reverted" {
        return Err(AppError::Conflict("转仓单已撤销".to_string()));
    }
    if transfer.status != "pending" {
        return Err(AppError::Conflict("转仓单已取消，不能确认".to_string()));
    }
    let source = fetch_source(&state, transfer.source_batch_id).await?;
    if source.status != "confirmed" {
        return Err(AppError::Conflict("源批次未确认或已作废，不能转仓".to_string()));
    }
    if source.remaining_boxes < transfer.boxes
        || source.remaining_cbm + 0.0005 < transfer.volume_cbm
    {
        return Err(AppError::Conflict("源批次剩余量不足，转仓失败".to_string()));
    }
    ensure_not_locked(&state, source.warehouse_id).await?;
    ensure_active_warehouse(&state, transfer.target_warehouse_id).await?;

    let target_slot_id = match transfer.target_slot_id {
        Some(slot_id) => {
            ensure_target_slot(&state, transfer.target_warehouse_id, slot_id).await?;
            slot_id
        }
        None => pick_target_slot(&state, transfer.target_warehouse_id).await?,
    };
    let slot: (f64, f64, f64, f64) = sqlx::query_as(
        "SELECT capacity_cbm, max_weight_ton, used_cbm, used_weight_ton FROM biz_slot WHERE id = ?",
    )
    .bind(target_slot_id)
    .fetch_one(&state.pool)
    .await?;
    let slot_over = i64::from(
        !domain::fits_capacity(slot.2, transfer.volume_cbm, slot.0)
            || !domain::fits_weight(slot.3, transfer.weight_ton, slot.1),
    );

    let ts = now();
    let mut tx = state.pool.begin().await?;
    let (target_batch_id, target_batch_no) = if transfer.is_partial == 0 {
        // 整批转仓：批次下全部剩余库存一起搬到目标库位，源库位占用整体释放。
        alloc::lenient_release_all(&mut tx, source.id).await?;
        sqlx::query(
            "UPDATE biz_slot SET used_cbm = ROUND(used_cbm + ?, 3), \
             used_weight_ton = ROUND(used_weight_ton + ?, 3) WHERE id = ?",
        )
        .bind(source.remaining_cbm)
        .bind(source.remaining_weight_ton)
        .bind(target_slot_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE biz_batch SET warehouse_id = ?, slot_id = ?, slot_over = ?, updated_at = ? \
             WHERE id = ?",
        )
        .bind(transfer.target_warehouse_id)
        .bind(target_slot_id)
        .bind(slot_over)
        .bind(&ts)
        .bind(source.id)
        .execute(&mut *tx)
        .await?;
        alloc::replace_slots(
            &mut tx,
            source.id,
            &[Allocation::single(
                Some(target_slot_id),
                source.remaining_boxes,
                source.remaining_cbm,
                source.remaining_weight_ton,
            )],
        )
        .await?;
        (source.id, source.batch_no.clone())
    } else {
        // 部分转仓：先按库位比例从源批次扣减，再新建转入批次。
        alloc::deduct(
            &mut tx,
            source.id,
            transfer.boxes,
            transfer.volume_cbm,
            transfer.weight_ton,
        )
        .await?;
        sqlx::query(
            "UPDATE biz_slot SET used_cbm = ROUND(used_cbm + ?, 3), \
             used_weight_ton = ROUND(used_weight_ton + ?, 3) WHERE id = ?",
        )
        .bind(transfer.volume_cbm)
        .bind(transfer.weight_ton)
        .bind(target_slot_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE biz_batch SET remaining_boxes = remaining_boxes - ?, \
             remaining_cbm = ROUND(remaining_cbm - ?, 3), \
             remaining_weight_ton = ROUND(remaining_weight_ton - ?, 3), updated_at = ? WHERE id = ?",
        )
        .bind(transfer.boxes)
        .bind(transfer.volume_cbm)
        .bind(transfer.weight_ton)
        .bind(&ts)
        .bind(source.id)
        .execute(&mut *tx)
        .await?;
        let new_batch_no = next_transfer_batch_no(&mut tx, &source.batch_no).await?;
        let new_id: i64 = sqlx::query_scalar(
            "INSERT INTO biz_batch (batch_no, customer_id, product_id, warehouse_id, slot_id, \
             container_no, mark_no, mark_id, salesperson_id, rate_id, billing_unit, unit_price, \
             free_days, boxes, volume_cbm, weight_ton, remaining_boxes, remaining_cbm, \
             remaining_weight_ton, status, slot_over, backfill, source, device_code, inbound_at, \
             created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'confirmed', ?, 0, \
             'transfer', '', ?, ?, ?) RETURNING id",
        )
        .bind(&new_batch_no)
        .bind(source.customer_id)
        .bind(source.product_id)
        .bind(transfer.target_warehouse_id)
        .bind(target_slot_id)
        .bind(&source.container_no)
        .bind(&source.mark_no)
        .bind(source.mark_id)
        .bind(source.salesperson_id)
        .bind(source.rate_id)
        .bind(&source.billing_unit)
        .bind(source.unit_price)
        .bind(source.free_days)
        .bind(transfer.boxes)
        .bind(transfer.volume_cbm)
        .bind(transfer.weight_ton)
        .bind(transfer.boxes)
        .bind(transfer.volume_cbm)
        .bind(transfer.weight_ton)
        .bind(slot_over)
        .bind(&source.inbound_at)
        .bind(&ts)
        .bind(&ts)
        .fetch_one(&mut *tx)
        .await?;
        alloc::replace_slots(
            &mut tx,
            new_id,
            &[Allocation::single(
                Some(target_slot_id),
                transfer.boxes,
                transfer.volume_cbm,
                transfer.weight_ton,
            )],
        )
        .await?;
        (new_id, new_batch_no)
    };

    sqlx::query(
        "UPDATE biz_transfer SET status = 'confirmed', target_slot_id = ?, target_batch_id = ?, \
         target_batch_no = ?, slot_over = ?, confirmed_at = ? WHERE id = ?",
    )
    .bind(target_slot_id)
    .bind(target_batch_id)
    .bind(&target_batch_no)
    .bind(slot_over)
    .bind(&ts)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(Json(fetch_transfer(&state, id).await?))
}

pub async fn revert_transfer(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(id): Path<i64>,
    Json(payload): Json<RevertTransferRequest>,
) -> Result<Json<Transfer>, AppError> {
    if let Some(existing) = idempotency::replay::<Transfer>(
        &state,
        payload.client_request_id.as_deref(),
        "transfer-revert",
    )
    .await?
    {
        return Ok(Json(existing));
    }
    let transfer = fetch_transfer(&state, id).await?;
    if transfer.status == "reverted" {
        return Ok(Json(transfer));
    }
    if transfer.status != "confirmed" {
        return Err(AppError::Conflict(
            "只有已完成的转仓单可以撤销".to_string(),
        ));
    }
    let target_slot_id = transfer
        .target_slot_id
        .ok_or_else(|| AppError::Conflict("转仓单缺少目标库位，无法撤销".to_string()))?;
    let source = fetch_source(&state, transfer.source_batch_id).await?;
    if source.status != "confirmed" {
        return Err(AppError::Conflict("源批次已作废，无法撤销".to_string()));
    }
    ensure_not_locked(&state, transfer.source_warehouse_id).await?;
    ensure_not_locked(&state, transfer.target_warehouse_id).await?;

    let reason = optional_text(payload.reason, 128)?;
    let ts = now();
    let date_text = today();
    let reverse_no =
        next_doc_no(&state.pool, "biz_transfer", "transfer_no", "TRR", &date_text).await?;

    let mut tx = state.pool.begin().await?;
    // 回补数量以目标批次当前剩余量为准：已出库部分不随撤销复活。
    let (return_boxes, return_cbm, return_weight) = if transfer.is_partial == 1 {
        let target_batch_id = transfer.target_batch_id.ok_or_else(|| {
            AppError::Conflict("部分转仓缺少转入批次，无法撤销".to_string())
        })?;
        let target: (String, i64, f64, f64) = sqlx::query_as(
            "SELECT status, remaining_boxes, remaining_cbm, remaining_weight_ton \
             FROM biz_batch WHERE id = ?",
        )
        .bind(target_batch_id)
        .fetch_one(&mut *tx)
        .await?;
        if target.0 == "void" {
            (0, 0.0, 0.0)
        } else if target.0 != "confirmed" {
            return Err(AppError::Conflict("转入批次状态异常，无法撤销".to_string()));
        } else {
            sqlx::query(
                "UPDATE biz_batch SET remaining_boxes = remaining_boxes + ?, \
                 remaining_cbm = ROUND(remaining_cbm + ?, 3), \
                 remaining_weight_ton = ROUND(remaining_weight_ton + ?, 3), updated_at = ? \
                 WHERE id = ?",
            )
            .bind(target.1)
            .bind(target.2)
            .bind(target.3)
            .bind(&ts)
            .bind(source.id)
            .execute(&mut *tx)
            .await?;
            alloc::add_back(
                &mut tx,
                source.id,
                &[Allocation::single(
                    transfer.source_slot_id,
                    target.1,
                    target.2,
                    target.3,
                )],
            )
            .await?;
            alloc::lenient_release_all(&mut tx, target_batch_id).await?;
            sqlx::query(
                "UPDATE biz_batch SET status = 'void', remaining_boxes = 0, remaining_cbm = 0, \
                 remaining_weight_ton = 0, updated_at = ? WHERE id = ?",
            )
            .bind(&ts)
            .bind(target_batch_id)
            .execute(&mut *tx)
            .await?;
            (target.1, target.2, target.3)
        }
    } else {
        let (rb, rc, rw): (i64, f64, f64) = sqlx::query_as(
            "SELECT remaining_boxes, remaining_cbm, remaining_weight_ton \
             FROM biz_batch WHERE id = ?",
        )
        .bind(source.id)
        .fetch_one(&mut *tx)
        .await?;
        // 整批撤销：目标库位占用整体释放，剩余库存回到源批原库位。
        alloc::lenient_release_all(&mut tx, source.id).await?;
        alloc::replace_slots(
            &mut tx,
            source.id,
            &[Allocation::single(transfer.source_slot_id, rb, rc, rw)],
        )
        .await?;
        if let Some(slot_id) = transfer.source_slot_id {
            sqlx::query(
                "UPDATE biz_slot SET used_cbm = ROUND(used_cbm + ?, 3), \
                 used_weight_ton = ROUND(used_weight_ton + ?, 3) WHERE id = ?",
            )
            .bind(rc)
            .bind(rw)
            .bind(slot_id)
            .execute(&mut *tx)
            .await?;
        }
        // 超限标记在事务内查询，避免同一连接上再取连接造成等待。
        let slot_over = match transfer.source_slot_id {
            Some(slot_id) => {
                let slot: Option<(f64, f64, f64, f64)> = sqlx::query_as(
                    "SELECT capacity_cbm, max_weight_ton, used_cbm, used_weight_ton \
                     FROM biz_slot WHERE id = ?",
                )
                .bind(slot_id)
                .fetch_optional(&mut *tx)
                .await?;
                match slot {
                    Some((capacity, max_weight, used_cbm, used_weight)) => i64::from(
                        !domain::fits_capacity(used_cbm, rc, capacity)
                            || !domain::fits_weight(used_weight, rw, max_weight),
                    ),
                    None => 0,
                }
            }
            None => 0,
        };
        sqlx::query(
            "UPDATE biz_batch SET warehouse_id = ?, slot_over = ?, updated_at = ? WHERE id = ?",
        )
        .bind(transfer.source_warehouse_id)
        .bind(slot_over)
        .bind(&ts)
        .bind(source.id)
        .execute(&mut *tx)
        .await?;
        (rb, rc, rw)
    };

    let (rev_source_batch_id, rev_source_batch_no) = if transfer.is_partial == 1 {
        (
            transfer.target_batch_id.unwrap_or(0),
            transfer.target_batch_no.clone().unwrap_or_default(),
        )
    } else {
        (source.id, source.batch_no.clone())
    };
    let note = format!("反向流水：撤销 {}", transfer.transfer_no);
    sqlx::query(
        "INSERT INTO biz_transfer (transfer_no, transfer_date, customer_id, source_batch_id, \
         source_batch_no, source_warehouse_id, source_slot_id, target_warehouse_id, target_slot_id, \
         target_batch_id, target_batch_no, container_no, mark_no, boxes, volume_cbm, weight_ton, \
         is_partial, status, slot_over, note, created_at, confirmed_at, reverted_at, reverted_by, \
         revert_reason, reverse_of_id) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'reverted', 0, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&reverse_no)
    .bind(&date_text)
    .bind(transfer.customer_id)
    .bind(rev_source_batch_id)
    .bind(&rev_source_batch_no)
    .bind(transfer.target_warehouse_id)
    .bind(target_slot_id)
    .bind(transfer.source_warehouse_id)
    .bind(transfer.source_slot_id)
    .bind(source.id)
    .bind(&source.batch_no)
    .bind(&transfer.container_no)
    .bind(&transfer.mark_no)
    .bind(return_boxes)
    .bind(domain::round3(return_cbm))
    .bind(return_weight)
    .bind(transfer.is_partial)
    .bind(&note)
    .bind(&ts)
    .bind(&ts)
    .bind(&ts)
    .bind(&user.username)
    .bind(&reason)
    .bind(id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "UPDATE biz_transfer SET status = 'reverted', reverted_at = ?, reverted_by = ?, \
         revert_reason = ? WHERE id = ?",
    )
    .bind(&ts)
    .bind(&user.username)
    .bind(&reason)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    let reverted = fetch_transfer(&state, id).await?;
    idempotency::save(
        &state,
        payload.client_request_id.as_deref(),
        "transfer-revert",
        &reverted,
    )
    .await?;
    Ok(Json(reverted))
}

pub async fn cancel_transfer(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Transfer>, AppError> {
    let transfer = fetch_transfer(&state, id).await?;
    if transfer.status == "confirmed" || transfer.status == "reverted" {
        return Err(AppError::Conflict("已完成或已撤销的转仓单不能取消".to_string()));
    }
    if transfer.status == "cancelled" {
        return Ok(Json(transfer));
    }
    sqlx::query("UPDATE biz_transfer SET status = 'cancelled' WHERE id = ?")
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(Json(fetch_transfer(&state, id).await?))
}

async fn fetch_transfer(state: &AppState, id: i64) -> Result<Transfer, AppError> {
    sqlx::query_as::<_, Transfer>(&format!("{TRANSFER_SELECT} WHERE t.id = ?"))
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound("转仓单不存在".to_string()))
}

async fn fetch_source(state: &AppState, id: i64) -> Result<SourceBatch, AppError> {
    sqlx::query_as::<_, SourceBatch>(SOURCE_SELECT)
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound("源批次不存在".to_string()))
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
            "该仓库正在盘点锁定中，禁止转仓".to_string(),
        ));
    }
    Ok(())
}

async fn ensure_active_warehouse(state: &AppState, id: i64) -> Result<(), AppError> {
    let status: Option<String> = sqlx::query_scalar("SELECT status FROM biz_warehouse WHERE id = ?")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?;
    match status.as_deref() {
        Some("active") => Ok(()),
        Some(_) => Err(AppError::BadRequest("转入仓已停用".to_string())),
        None => Err(AppError::NotFound("转入仓不存在".to_string())),
    }
}

async fn ensure_target_slot(
    state: &AppState,
    warehouse_id: i64,
    slot_id: i64,
) -> Result<(), AppError> {
    let slot: Option<(i64, String)> =
        sqlx::query_as("SELECT warehouse_id, status FROM biz_slot WHERE id = ?")
            .bind(slot_id)
            .fetch_optional(&state.pool)
            .await?;
    let (owner, status) = slot.ok_or_else(|| AppError::NotFound("目标库位不存在".to_string()))?;
    if owner != warehouse_id {
        return Err(AppError::BadRequest("目标库位不属于转入仓".to_string()));
    }
    if status != "active" {
        return Err(AppError::BadRequest("目标库位已停用".to_string()));
    }
    Ok(())
}

async fn pick_target_slot(state: &AppState, warehouse_id: i64) -> Result<i64, AppError> {    let slot: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM biz_slot WHERE warehouse_id = ? AND status = 'active' \
         ORDER BY (capacity_cbm - used_cbm) DESC, id ASC LIMIT 1",
    )
    .bind(warehouse_id)
    .fetch_optional(&state.pool)
    .await?;
    slot.ok_or_else(|| AppError::BadRequest("转入仓没有可用库位，请先维护库位".to_string()))
}

async fn next_transfer_batch_no(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    source_batch_no: &str,
) -> Result<String, AppError> {
    let head = format!("{source_batch_no}-T");
    let pattern = format!("{head}%");
    let existing: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(CAST(substr(batch_no, ?) AS INTEGER)), 0) \
         FROM biz_batch WHERE batch_no LIKE ?",
    )
    .bind(head.chars().count() as i64 + 1)
    .bind(&pattern)
    .fetch_one(&mut **tx)
    .await?;
    Ok(format!("{head}{}", existing + 1))
}
