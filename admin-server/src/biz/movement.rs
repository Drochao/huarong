//! 入库、出库、改单与作废。

use axum::extract::{Extension, Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use super::alloc::{self, Allocation};
use super::transfer;
use super::{next_doc_no, now, optional_text, parse_date, today, Page};
use crate::app::AppState;
use crate::auth::{verify_password, AuthUser};
use crate::domain::{self, OutboundError};
use crate::error::AppError;
use crate::idempotency;

#[derive(Debug, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Batch {
    pub id: i64,
    pub batch_no: String,
    /// 所属入库单；历史无杂费批次为空。
    pub inbound_id: Option<i64>,
    pub customer_id: i64,
    pub customer_name: String,
    pub product_id: i64,
    pub product_name: String,
    pub warehouse_id: i64,
    pub warehouse_code: String,
    /// 主库位；为空表示库位待定。
    pub slot_id: Option<i64>,
    pub slot_code: String,
    /// 全部分摊库位，逗号后面的「+」表示多库位；含「待定」。
    pub slot_codes: String,
    /// 1 = 该批次仍有未指定库位的库存。
    pub slot_pending: i64,
    pub container_no: String,
    pub mark_no: String,
    pub mark_id: Option<i64>,
    pub salesperson_id: Option<i64>,
    pub salesperson_name: Option<String>,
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
    pub slot_over: i64,
    /// 1 = 补录单（进仓日期回溯）。
    pub backfill: i64,
    /// 单据来源：app / office / import；历史数据为 legacy。
    pub source: String,
    /// 录入设备码，可空。
    pub device_code: String,
    pub inbound_at: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, FromRow)]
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
    /// 主库位；为空表示该次出库来自待定库位。
    pub slot_id: Option<i64>,
    pub slot_code: String,
    /// 本次出库涉及的库位，逗号分隔。
    pub slot_codes: String,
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
    /// 出库录入设备码，可空。
    pub device_code: String,
}

const BATCH_SELECT: &str = "SELECT b.id, b.batch_no, b.inbound_id, \
     b.customer_id, c.name AS customer_name, \
     b.product_id, p.name AS product_name, b.warehouse_id, w.code AS warehouse_code, \
     b.slot_id, COALESCE(s.code, '') AS slot_code, \
     COALESCE((SELECT GROUP_CONCAT(COALESCE(ss.code, '待定'), '+') FROM biz_batch_slot bs \
        LEFT JOIN biz_slot ss ON ss.id = bs.slot_id WHERE bs.batch_id = b.id), '') AS slot_codes, \
     CAST(EXISTS(SELECT 1 FROM biz_batch_slot bs WHERE bs.batch_id = b.id AND bs.slot_id IS NULL \
        AND bs.remaining_boxes > 0) AS INTEGER) AS slot_pending, \
     b.container_no, b.mark_no, b.mark_id, b.salesperson_id, \
     sp.name AS salesperson_name, b.rate_id, b.billing_unit, \
     b.unit_price, b.free_days, b.boxes, b.volume_cbm, b.weight_ton, b.remaining_boxes, \
     b.remaining_cbm, b.remaining_weight_ton, b.status, b.slot_over, b.backfill, b.source, \
     b.device_code, b.inbound_at, b.created_at, b.updated_at \
     FROM biz_batch b \
     JOIN biz_customer c ON c.id = b.customer_id \
     JOIN biz_product p ON p.id = b.product_id \
     JOIN biz_warehouse w ON w.id = b.warehouse_id \
     LEFT JOIN biz_slot s ON s.id = b.slot_id \
     LEFT JOIN biz_salesperson sp ON sp.id = b.salesperson_id";

const OUTBOUND_SELECT: &str = "SELECT o.id, o.out_no, o.batch_id, b.batch_no, o.customer_id, \
     c.name AS customer_name, o.product_id, p.name AS product_name, o.warehouse_id, \
     w.code AS warehouse_code, o.slot_id, COALESCE(s.code, '') AS slot_code, \
     COALESCE((SELECT GROUP_CONCAT(COALESCE(ss.code, '待定'), '+') FROM biz_outbound_slot os \
        LEFT JOIN biz_slot ss ON ss.id = os.slot_id WHERE os.outbound_id = o.id), \
        COALESCE(s.code, '')) AS slot_codes, \
     o.boxes, o.volume_cbm, \
     o.weight_ton, o.rent, o.is_partial, o.charge_days, o.days, o.status, o.out_at, \
     o.created_at, o.voided_at, o.device_code \
     FROM biz_outbound o \
     JOIN biz_batch b ON b.id = o.batch_id \
     JOIN biz_customer c ON c.id = o.customer_id \
     JOIN biz_product p ON p.id = o.product_id \
     JOIN biz_warehouse w ON w.id = o.warehouse_id \
     LEFT JOIN biz_slot s ON s.id = o.slot_id";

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
    pub mark_id: Option<i64>,
    pub salesperson_id: Option<i64>,
    pub rate_id: Option<i64>,
    pub boxes: i64,
    pub volume_cbm: Option<f64>,
    pub weight_ton: Option<f64>,
    pub inbound_at: Option<String>,
    pub status: Option<String>,
    pub client_request_id: Option<String>,
    /// 多库位分摊；与 slotId 二选一。未给数量时按「其余平均」自动分摊。
    pub slots: Option<Vec<SlotAllocationRequest>>,
    /// true = 本批库位待定，后续再补录库位。
    pub slot_pending: Option<bool>,
    /// true = 补录单（进仓日期回溯）。
    pub backfill: Option<bool>,
    /// 单据来源：app / office / import，缺省 office。
    pub source: Option<String>,
    /// 录入设备码，可空（不做设备绑定校验）。
    pub device_code: Option<String>,
    /// 随单提交的现场杂费：与批次、库位在同一事务内写入，任一失败整体回滚。
    #[serde(default)]
    pub fees: Option<Vec<InboundFeeRequest>>,
    /// 挂到已有入库单；不传则本批新建一张入库单。
    #[serde(default)]
    pub inbound_id: Option<i64>,
}

/// 入库随单杂费（App 现场录入）。不传 fees 时行为与老接口一致。
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InboundFeeRequest {
    pub item: String,
    pub amount: f64,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub paid: Option<bool>,
    #[serde(default)]
    pub fee_date: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

struct PendingFee {
    item: String,
    amount: f64,
    category: String,
    paid: bool,
    fee_date: String,
    note: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotAllocationRequest {
    pub slot_id: Option<i64>,
    pub boxes: Option<i64>,
    pub volume_cbm: Option<f64>,
    pub weight_ton: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InboundQuery {
    pub page: Option<i64>,
    pub page_size: Option<i64>,
    pub customer_id: Option<i64>,
    pub warehouse_id: Option<i64>,
    pub mark_id: Option<i64>,
    pub salesperson_id: Option<i64>,
    pub keyword: Option<String>,
    pub status: Option<String>,
}

pub async fn create_inbound(
    State(state): State<AppState>,
    Json(mut payload): Json<InboundRequest>,
) -> Result<(StatusCode, Json<Batch>), AppError> {
    if let Some(existing) =
        idempotency::replay::<Batch>(&state, payload.client_request_id.as_deref(), "inbound").await?
    {
        return Ok((StatusCode::CREATED, Json(existing)));
    }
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

    // 选择唛头档案时覆盖短码与柜号默认值，并带出业务员；批次仍保存快照。
    let mut container_no = optional_text(payload.container_no, 64)?;
    let mut mark_no = optional_text(payload.mark_no, 64)?;
    let mark_id = payload.mark_id;
    let mut salesperson_id = payload.salesperson_id;
    if let Some(id) = mark_id {
        let mark: Option<(i64, String, String, Option<i64>, String)> = sqlx::query_as(
            "SELECT customer_id, short_code, container_no, salesperson_id, status \
             FROM biz_mark WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&state.pool)
        .await?;
        let (owner, short_code, mark_container, mark_salesperson, status) =
            mark.ok_or_else(|| AppError::NotFound("唛头不存在".to_string()))?;
        if owner != payload.customer_id {
            return Err(AppError::BadRequest("唛头不属于该客户".to_string()));
        }
        if status != "active" {
            return Err(AppError::BadRequest("唛头已停用".to_string()));
        }
        mark_no = short_code;
        if container_no.is_empty() {
            container_no = mark_container;
        }
        if salesperson_id.is_none() {
            salesperson_id = mark_salesperson;
        }
    }

    let (rate_id, unit_price, free_days, billing_unit) =
        resolve_rate(&state, payload.customer_id, payload.rate_id).await?;

    let weight = payload
        .weight_ton
        .unwrap_or_else(|| domain::round3(volume * density));
    if weight <= 0.0 {
        return Err(AppError::BadRequest("重量必须大于 0".to_string()));
    }

    // 库位：支持多库位分摊与「待定」；未指定时沿用自动推荐，保持老接口行为。
    let (allocations, slot_over) = resolve_allocations(
        &state,
        payload.warehouse_id,
        payload.slots.as_deref(),
        payload.slot_id,
        payload.slot_pending.unwrap_or(false),
        payload.boxes,
        volume,
        weight,
    )
    .await?;
    let primary_slot_id = allocations.iter().find_map(|alloc| alloc.slot_id);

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
    let backfill = i64::from(payload.backfill.unwrap_or(false));
    let source = match payload.source.as_deref() {
        None | Some("") => {
            if backfill == 1 {
                "app"
            } else {
                "office"
            }
        }
        Some(value) if matches!(value, "app" | "office" | "import") => value,
        Some(_) => {
            return Err(AppError::BadRequest(
                "来源只能是 app、office 或 import".to_string(),
            ))
        }
    };
    let device_code = optional_text(payload.device_code, 64)?;
    // 先校验全部随单杂费：任何一条不合法都在开事务前返回，提示里带具体项目名。
    let pending_fees = prepare_order_fees(payload.fees.take(), "in", &inbound_at_text)?;

    let batch_no = next_doc_no(&state.pool, "biz_batch", "batch_no", "IN", &inbound_at_text).await?;
    // 入库单：传 inboundId 挂到已有单（一单多批次），不传则本批新建一张。
    let new_inbound_no = match payload.inbound_id {
        Some(id) => {
            let row: Option<(i64, i64, String)> = sqlx::query_as(
                "SELECT customer_id, warehouse_id, status FROM biz_inbound_order WHERE id = ?",
            )
            .bind(id)
            .fetch_optional(&state.pool)
            .await?;
            let (owner, warehouse, status) =
                row.ok_or_else(|| AppError::NotFound("入库单不存在".to_string()))?;
            if owner != payload.customer_id {
                return Err(AppError::BadRequest("入库单不属于该客户".to_string()));
            }
            if warehouse != payload.warehouse_id {
                return Err(AppError::BadRequest("入库单不属于该仓库".to_string()));
            }
            if status == "void" {
                return Err(AppError::BadRequest("入库单已作废".to_string()));
            }
            None
        }
        None => Some(
            next_doc_no(
                &state.pool,
                "biz_inbound_order",
                "inbound_no",
                "RK",
                &inbound_at_text,
            )
            .await?,
        ),
    };
    let mut tx = state.pool.begin().await?;
    let ts = now();
    let inbound_id = match payload.inbound_id {
        Some(id) => id,
        None => {
            let inbound_no = new_inbound_no
                .as_deref()
                .ok_or_else(|| AppError::BadRequest("入库单号生成失败".to_string()))?;
            sqlx::query_scalar(
                "INSERT INTO biz_inbound_order (inbound_no, customer_id, warehouse_id, inbound_at, \
                 status, source, device_code, note, created_at, updated_at) \
                 VALUES (?, ?, ?, ?, 'confirmed', ?, ?, '', ?, ?) RETURNING id",
            )
            .bind(inbound_no)
            .bind(payload.customer_id)
            .bind(payload.warehouse_id)
            .bind(&inbound_at_text)
            .bind(source)
            .bind(&device_code)
            .bind(&ts)
            .bind(&ts)
            .fetch_one(&mut *tx)
            .await?
        }
    };
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO biz_batch (batch_no, inbound_id, customer_id, product_id, warehouse_id, slot_id, \
         container_no, mark_no, mark_id, salesperson_id, rate_id, billing_unit, unit_price, free_days, boxes, volume_cbm, \
         weight_ton, remaining_boxes, remaining_cbm, remaining_weight_ton, status, slot_over, \
         backfill, source, device_code, inbound_at, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(&batch_no)
    .bind(inbound_id)
    .bind(payload.customer_id)
    .bind(payload.product_id)
    .bind(payload.warehouse_id)
    .bind(primary_slot_id)
    .bind(&container_no)
    .bind(&mark_no)
    .bind(mark_id)
    .bind(salesperson_id)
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
    .bind(slot_over)
    .bind(backfill)
    .bind(source)
    .bind(&device_code)
    .bind(&inbound_at_text)
    .bind(&ts)
    .bind(&ts)
    .fetch_one(&mut *tx)
    .await?;

    alloc::replace_slots(&mut tx, id, &allocations).await?;
    // 随单杂费与批次/库位同事务：任一插入失败 commit 不会执行，整单回滚。
    insert_order_fees(
        &mut tx,
        payload.customer_id,
        &batch_no,
        Some(inbound_id),
        &pending_fees,
    )
    .await?;
    if doc_status == "confirmed" {
        for alloc in &allocations {
            if let Some(slot_id) = alloc.slot_id {
                occupy_slot(&mut tx, slot_id, alloc.volume_cbm, alloc.weight_ton).await?;
            }
        }
    }
    tx.commit().await?;

    let batch = fetch_batch(&state, id).await?;
    idempotency::save(
        &state,
        payload.client_request_id.as_deref(),
        "inbound",
        &batch,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(batch)))
}

/// 校验随单杂费（入库/出库共用），错误信息点名具体项目，便于 App 直接展示。
fn prepare_order_fees(
    fees: Option<Vec<InboundFeeRequest>>,
    default_category: &str,
    default_date: &str,
) -> Result<Vec<PendingFee>, AppError> {
    let mut out = Vec::new();
    for fee in fees.unwrap_or_default() {
        let item = fee.item.trim().to_string();
        if item.is_empty() {
            return Err(AppError::BadRequest("杂费项目不能为空".to_string()));
        }
        if item.chars().count() > 64 {
            return Err(AppError::BadRequest(format!(
                "杂费「{}」名称过长",
                item.chars().take(12).collect::<String>()
            )));
        }
        if !fee.amount.is_finite() || fee.amount < 0.0 {
            return Err(AppError::BadRequest(format!(
                "杂费「{item}」金额必须是非负数"
            )));
        }
        let category = fee
            .category
            .unwrap_or_else(|| default_category.to_string());
        if !matches!(category.as_str(), "in" | "out" | "other") {
            return Err(AppError::BadRequest(format!(
                "杂费「{item}」类别只能是 in、out 或 other"
            )));
        }
        let fee_date = match fee.fee_date.as_deref() {
            Some(value) => parse_date(value, "费用日期")?
                .format("%Y-%m-%d")
                .to_string(),
            None => default_date.to_string(),
        };
        out.push(PendingFee {
            item,
            amount: domain::round2(fee.amount),
            category,
            paid: fee.paid.unwrap_or(false),
            fee_date,
            note: optional_text(fee.note, 128)?,
        });
    }
    Ok(out)
}

async fn insert_order_fees(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    customer_id: i64,
    ref_no: &str,
    inbound_id: Option<i64>,
    fees: &[PendingFee],
) -> Result<(), AppError> {
    let ts = now();
    for fee in fees {
        let fee_no = next_fee_no(tx, &fee.fee_date).await?;
        sqlx::query(
            "INSERT INTO biz_fee (fee_no, customer_id, category, item, amount, paid, paid_amount, \
             direction, supplier, fee_date, ref_no, note, created_at, outbound_id, inbound_id) \
             VALUES (?, ?, ?, ?, ?, ?, ?, 'receivable', '', ?, ?, ?, ?, NULL, ?)",
        )
        .bind(&fee_no)
        .bind(customer_id)
        .bind(&fee.category)
        .bind(&fee.item)
        .bind(fee.amount)
        .bind(i64::from(fee.paid))
        .bind(if fee.paid { fee.amount } else { 0.0 })
        .bind(&fee.fee_date)
        .bind(ref_no)
        .bind(&fee.note)
        .bind(&ts)
        .bind(inbound_id)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

/// 事务内生成杂费单号，避免第二张表另开连接造成写锁竞争。
async fn next_fee_no(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    date_text: &str,
) -> Result<String, AppError> {
    let head = format!("FY-{}-", date_text.replace('-', ""));
    let suffix_start = head.chars().count() as i64 + 1;
    let sql = format!(
        "SELECT COALESCE(MAX(CAST(substr(fee_no, {suffix_start}) AS INTEGER)), 0) + 1 \
         FROM biz_fee WHERE fee_no LIKE ?"
    );
    let seq: i64 = sqlx::query_scalar(&sql)
        .bind(format!("{head}%"))
        .fetch_one(&mut **tx)
        .await?;
    Ok(format!("{head}{seq:04}"))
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
    slot.ok_or_else(|| {
        AppError::BadRequest(
            "无满足容量与承重的库位；可手工指定库位，允许超限并标记".to_string(),
        )
    })
}

/// 解析入库库位：优先 slots 多库位分摊，其次 slotPending 待定，最后沿用 slotId/自动推荐。
async fn resolve_allocations(
    state: &AppState,
    warehouse_id: i64,
    entries: Option<&[SlotAllocationRequest]>,
    legacy_slot_id: Option<i64>,
    pending: bool,
    total_boxes: i64,
    total_volume: f64,
    total_weight: f64,
) -> Result<(Vec<Allocation>, i64), AppError> {
    let mut allocations = match entries {
        Some(list) if !list.is_empty() => {
            for entry in list {
                if let Some(slot_id) = entry.slot_id {
                    ensure_slot_in_warehouse(state, warehouse_id, slot_id).await?;
                }
            }
            distribute(list, total_boxes, total_volume, total_weight)
        }
        _ if pending => vec![Allocation::single(
            None,
            total_boxes,
            total_volume,
            total_weight,
        )],
        _ => match legacy_slot_id {
            Some(slot_id) => {
                ensure_slot_in_warehouse(state, warehouse_id, slot_id).await?;
                vec![Allocation::single(
                    Some(slot_id),
                    total_boxes,
                    total_volume,
                    total_weight,
                )]
            }
            None => vec![Allocation::single(
                Some(recommend_slot(state, warehouse_id, total_volume, total_weight).await?),
                total_boxes,
                total_volume,
                total_weight,
            )],
        },
    };
    allocations.retain(|alloc| alloc.boxes > 0 || alloc.volume_cbm > 0.0);
    if allocations.is_empty() {
        return Err(AppError::BadRequest("按箱数分摊后没有有效单据行，请检查数量".to_string()));
    }
    let slot_over = slot_over_for(state, &allocations).await?;
    Ok((allocations, slot_over))
}

/// 多库位分摊：已填数量的先占位，其余按剩余量平均；合计始终等于单据合计。
fn distribute(
    entries: &[SlotAllocationRequest],
    total_boxes: i64,
    total_volume: f64,
    total_weight: f64,
) -> Vec<Allocation> {
    let weights: Vec<f64> = entries
        .iter()
        .map(|entry| match entry.boxes {
            Some(boxes) => boxes.max(0) as f64,
            None => match entry.volume_cbm {
                Some(volume) if total_volume > 0.0 => {
                    volume.max(0.0) / total_volume * total_boxes as f64
                }
                _ => 0.0,
            },
        })
        .collect();
    let sum_weight: f64 = weights.iter().sum();
    let weights: Vec<f64> = if sum_weight > 0.0 {
        weights
    } else {
        vec![1.0; entries.len()]
    };
    let sum_weight: f64 = weights.iter().sum();

    let mut allocations = Vec::with_capacity(entries.len());
    let mut used_boxes = 0_i64;
    let mut used_volume = 0.0_f64;
    let mut used_weight = 0.0_f64;
    let last_index = entries.len() - 1;
    for (index, entry) in entries.iter().enumerate() {
        let is_last = index == last_index;
        let boxes = if is_last {
            (total_boxes - used_boxes).max(0)
        } else {
            (total_boxes as f64 * weights[index] / sum_weight).floor() as i64
        };
        let volume = if is_last {
            domain::round3((total_volume - used_volume).max(0.0))
        } else {
            domain::round3(total_volume * boxes as f64 / total_boxes.max(1) as f64)
        };
        let weight = if is_last {
            domain::round3((total_weight - used_weight).max(0.0))
        } else {
            domain::round3(total_weight * boxes as f64 / total_boxes.max(1) as f64)
        };
        used_boxes += boxes;
        used_volume += volume;
        used_weight += weight;
        allocations.push(Allocation::single(entry.slot_id, boxes, volume, weight));
    }
    allocations
}

async fn ensure_slot_in_warehouse(
    state: &AppState,
    warehouse_id: i64,
    slot_id: i64,
) -> Result<(), AppError> {
    let slot: Option<(i64, String)> =
        sqlx::query_as("SELECT warehouse_id, status FROM biz_slot WHERE id = ?")
            .bind(slot_id)
            .fetch_optional(&state.pool)
            .await?;
    let (owner, status) = slot.ok_or_else(|| AppError::NotFound("库位不存在".to_string()))?;
    if owner != warehouse_id {
        return Err(AppError::BadRequest("库位不属于该仓库".to_string()));
    }
    if status != "active" {
        return Err(AppError::BadRequest("库位已停用".to_string()));
    }
    Ok(())
}

/// 手工选择超限库位不拒绝，只把批次标记为超限（PRD v2.0 口径）。
async fn slot_over_for(
    state: &AppState,
    allocations: &[Allocation],
) -> Result<i64, AppError> {
    let mut per_slot: std::collections::HashMap<i64, (f64, f64)> = std::collections::HashMap::new();
    for alloc in allocations {
        if let Some(slot_id) = alloc.slot_id {
            let entry = per_slot.entry(slot_id).or_insert((0.0, 0.0));
            entry.0 += alloc.volume_cbm;
            entry.1 += alloc.weight_ton;
        }
    }
    for (slot_id, (volume, weight)) in per_slot {
        let slot: Option<(f64, f64, f64, f64)> = sqlx::query_as(
            "SELECT capacity_cbm, max_weight_ton, used_cbm, used_weight_ton FROM biz_slot WHERE id = ?",
        )
        .bind(slot_id)
        .fetch_optional(&state.pool)
        .await?;
        let Some((capacity, max_weight, used_cbm, used_weight)) = slot else {
            continue;
        };
        if !domain::fits_capacity(used_cbm, volume, capacity)
            || !domain::fits_weight(used_weight, weight, max_weight)
        {
            return Ok(1);
        }
    }
    Ok(0)
}

async fn occupy_slot(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    slot_id: i64,
    volume: f64,
    weight: f64,
) -> Result<(), AppError> {
    // PRD v2.0：不再硬拒绝超容/超重，占用照常累加，超限由批次 slot_over 标记。
    let affected = sqlx::query(
        "UPDATE biz_slot SET used_cbm = ROUND(used_cbm + ?, 3), \
         used_weight_ton = ROUND(used_weight_ton + ?, 3) WHERE id = ?",
    )
    .bind(volume)
    .bind(weight)
    .bind(slot_id)
    .execute(&mut **tx)
    .await?
    .rows_affected();
    if affected == 0 {
        return Err(AppError::NotFound("库位不存在".to_string()));
    }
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
                  AND (b.mark_id = ? OR ? IS NULL) \
                  AND (b.salesperson_id = ? OR ? IS NULL) \
                  AND (b.batch_no LIKE ? OR b.container_no LIKE ? OR b.mark_no LIKE ?) \
                  AND (? = '' OR b.status = ?)";
    let total: i64 = sqlx::query_scalar(&format!(
        "SELECT COUNT(*) FROM biz_batch b {filter}"
    ))
    .bind(query.customer_id)
    .bind(query.warehouse_id)
    .bind(query.mark_id)
    .bind(query.mark_id)
    .bind(query.salesperson_id)
    .bind(query.salesperson_id)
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
    .bind(query.mark_id)
    .bind(query.mark_id)
    .bind(query.salesperson_id)
    .bind(query.salesperson_id)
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

// ---------- 入库单 ----------

#[derive(Debug, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct InboundOrder {
    pub id: i64,
    pub inbound_no: String,
    pub customer_id: i64,
    pub customer_name: String,
    pub warehouse_id: i64,
    pub warehouse_code: String,
    pub inbound_at: String,
    pub status: String,
    pub source: String,
    pub device_code: String,
    pub note: String,
    pub created_at: String,
    pub updated_at: String,
    /// 归属本单的批次数。
    pub batch_count: i64,
    /// 本单全部批次的入库箱数合计。
    pub boxes: i64,
    pub volume_cbm: f64,
    pub fee_count: i64,
    pub fee_total: f64,
    /// 引用了本单批次、但未挂到本单的入库杂费条数（历史回填未匹配或后补杂费）。
    pub unlinked_fee_count: i64,
}

#[derive(Debug, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct InboundOrderFee {
    pub id: i64,
    pub fee_no: String,
    pub category: String,
    pub item: String,
    pub amount: f64,
    pub paid: i64,
    pub paid_amount: f64,
    pub fee_date: String,
    pub ref_no: String,
    pub note: String,
    pub inbound_id: Option<i64>,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InboundOrderDetail {
    #[serde(flatten)]
    pub order: InboundOrder,
    pub batches: Vec<Batch>,
    pub fees: Vec<InboundOrderFee>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InboundOrderQuery {
    pub page: Option<i64>,
    pub page_size: Option<i64>,
    pub customer_id: Option<i64>,
    pub warehouse_id: Option<i64>,
    pub keyword: Option<String>,
    pub status: Option<String>,
}

const INBOUND_ORDER_SELECT: &str = "SELECT o.id, o.inbound_no, o.customer_id, \
     c.name AS customer_name, o.warehouse_id, w.code AS warehouse_code, o.inbound_at, \
     o.status, o.source, o.device_code, o.note, o.created_at, o.updated_at, \
     (SELECT COUNT(*) FROM biz_batch b WHERE b.inbound_id = o.id) AS batch_count, \
     (SELECT COALESCE(SUM(b.boxes), 0) FROM biz_batch b WHERE b.inbound_id = o.id) AS boxes, \
     CAST((SELECT COALESCE(SUM(b.volume_cbm), 0.0) FROM biz_batch b WHERE b.inbound_id = o.id) \
        AS REAL) AS volume_cbm, \
     (SELECT COUNT(*) FROM biz_fee f WHERE f.inbound_id = o.id) AS fee_count, \
     CAST((SELECT COALESCE(SUM(f.amount), 0.0) FROM biz_fee f WHERE f.inbound_id = o.id) \
        AS REAL) AS fee_total, \
     (SELECT COUNT(*) FROM biz_fee f WHERE f.inbound_id IS NULL AND f.category = 'in' \
        AND f.ref_no IN (SELECT b2.batch_no FROM biz_batch b2 WHERE b2.inbound_id = o.id)) \
        AS unlinked_fee_count \
     FROM biz_inbound_order o \
     JOIN biz_customer c ON c.id = o.customer_id \
     JOIN biz_warehouse w ON w.id = o.warehouse_id";

pub async fn list_inbound_orders(
    State(state): State<AppState>,
    Query(query): Query<InboundOrderQuery>,
) -> Result<Json<Page<InboundOrder>>, AppError> {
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
    let filter = "WHERE o.customer_id = COALESCE(?, o.customer_id) \
                  AND o.warehouse_id = COALESCE(?, o.warehouse_id) \
                  AND (o.inbound_no LIKE ? OR c.name LIKE ? OR o.note LIKE ?) \
                  AND (? = '' OR o.status = ?)";
    let total: i64 = sqlx::query_scalar(&format!(
        "SELECT COUNT(*) FROM biz_inbound_order o \
         JOIN biz_customer c ON c.id = o.customer_id {filter}"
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
    let items = sqlx::query_as::<_, InboundOrder>(&format!(
        "{INBOUND_ORDER_SELECT} {filter} ORDER BY o.id DESC LIMIT ? OFFSET ?"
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

pub async fn get_inbound_order(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<InboundOrderDetail>, AppError> {
    let order = sqlx::query_as::<_, InboundOrder>(&format!("{INBOUND_ORDER_SELECT} WHERE o.id = ?"))
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound("入库单不存在".to_string()))?;
    let batches = sqlx::query_as::<_, Batch>(&format!(
        "{BATCH_SELECT} WHERE b.inbound_id = ? ORDER BY b.id"
    ))
    .bind(id)
    .fetch_all(&state.pool)
    .await?;
    let fees = sqlx::query_as::<_, InboundOrderFee>(
        "SELECT id, fee_no, category, item, amount, paid, paid_amount, fee_date, ref_no, note, \
         inbound_id, created_at FROM biz_fee WHERE inbound_id = ? ORDER BY id",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(InboundOrderDetail {
        order,
        batches,
        fees,
    }))
}

// ---------- 出库 ----------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutboundRequest {
    pub batch_id: i64,
    pub boxes: Option<i64>,
    pub volume_cbm: Option<f64>,
    pub out_at: Option<String>,
    pub client_request_id: Option<String>,
    /// 出库设备码，可空。
    pub device_code: Option<String>,
    /// 随单现场杂费：与出库单、出库库位同一事务写入，任一失败整体回滚。
    #[serde(default)]
    pub fees: Option<Vec<InboundFeeRequest>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutboundQuery {
    pub page: Option<i64>,
    pub page_size: Option<i64>,
    pub customer_id: Option<i64>,
    pub batch_id: Option<i64>,
    pub warehouse_id: Option<i64>,
    pub keyword: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
}

pub async fn create_outbound(
    State(state): State<AppState>,
    Json(mut payload): Json<OutboundRequest>,
) -> Result<(StatusCode, Json<Outbound>), AppError> {
    if let Some(existing) =
        idempotency::replay::<Outbound>(&state, payload.client_request_id.as_deref(), "outbound")
            .await?
    {
        return Ok((StatusCode::CREATED, Json(existing)));
    }
    let row: Option<BatchRow> = sqlx::query_as(
        "SELECT customer_id, product_id, warehouse_id, remaining_boxes, remaining_cbm, \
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
    // 随单杂费与出库单同事务；错误在开事务前返回并点名项目。
    let pending_fees = prepare_order_fees(payload.fees.take(), "out", &out_at_text)?;

    let days = domain::days_between(out_at, in_at);
    let charge = domain::charge_days(days, batch.free_days);
    let rent = if batch.billing_unit == "ton_day" {
        domain::rent(charge, split.weight_ton, batch.unit_price)
    } else {
        domain::rent(charge, split.volume_cbm, batch.unit_price)
    };
    let is_partial = i64::from(split.is_partial);

    let device_code = optional_text(payload.device_code, 64)?;
    let out_no = next_doc_no(&state.pool, "biz_outbound", "out_no", "OUT", &out_at_text).await?;
    let mut tx = state.pool.begin().await?;
    let ts = now();
    // 先按库位分摊明细扣减，再落出库单：单据上的库位取第一条实际扣减的库位。
    let taken = alloc::deduct(
        &mut tx,
        payload.batch_id,
        split.boxes,
        split.volume_cbm,
        split.weight_ton,
    )
    .await?;
    let primary_slot_id = taken.iter().find_map(|alloc| alloc.slot_id);
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO biz_outbound (out_no, batch_id, customer_id, product_id, warehouse_id, \
         slot_id, boxes, volume_cbm, weight_ton, rent, is_partial, charge_days, days, status, \
         out_at, created_at, updated_at, device_code) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'confirmed', ?, ?, ?, ?) RETURNING id",
    )
    .bind(&out_no)
    .bind(payload.batch_id)
    .bind(batch.customer_id)
    .bind(batch.product_id)
    .bind(batch.warehouse_id)
    .bind(primary_slot_id)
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
    .bind(&device_code)
    .fetch_one(&mut *tx)
    .await?;

    for alloc in &taken {
        sqlx::query(
            "INSERT INTO biz_outbound_slot (outbound_id, batch_id, slot_id, boxes, volume_cbm, \
             weight_ton) VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(payload.batch_id)
        .bind(alloc.slot_id)
        .bind(alloc.boxes)
        .bind(alloc.volume_cbm)
        .bind(alloc.weight_ton)
        .execute(&mut *tx)
        .await?;
    }

    // 随单杂费先落库，随后与全客户未收应收一起在出库结算点结清。
    insert_order_fees(&mut tx, batch.customer_id, &out_no, None, &pending_fees).await?;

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

    // 出库即结算点：该客户所有未收应收杂费一并标记已收；应付不影响。
    sqlx::query(
        "UPDATE biz_fee SET paid = 1, paid_amount = amount, settle_ref = ?, settle_date = ? \
         WHERE customer_id = ? AND paid = 0 AND direction = 'receivable'",
    )
    .bind(&out_no)
    .bind(&out_at_text)
    .bind(batch.customer_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    let outbound = fetch_outbound(&state, id).await?;
    idempotency::save(
        &state,
        payload.client_request_id.as_deref(),
        "outbound",
        &outbound,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(outbound)))
}

#[derive(Debug, FromRow)]
struct BatchRow {
    customer_id: i64,
    product_id: i64,
    warehouse_id: i64,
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
    let keyword = query
        .keyword
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| format!("%{value}%"))
        .unwrap_or_else(|| "%".to_string());
    let filter = "WHERE o.customer_id = COALESCE(?, o.customer_id) \
                  AND o.batch_id = COALESCE(?, o.batch_id) \
                  AND o.warehouse_id = COALESCE(?, o.warehouse_id) \
                  AND o.out_at >= ? AND o.out_at <= ? \
                  AND (o.out_no LIKE ? OR b.batch_no LIKE ? OR b.container_no LIKE ? \
                       OR b.mark_no LIKE ? OR c.name LIKE ?)";
    let total: i64 = sqlx::query_scalar(&format!(
        "SELECT COUNT(*) FROM biz_outbound o JOIN biz_batch b ON b.id = o.batch_id \
         JOIN biz_customer c ON c.id = o.customer_id {filter}"
    ))
    .bind(query.customer_id)
    .bind(query.batch_id)
    .bind(query.warehouse_id)
    .bind(&from)
    .bind(&to)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .fetch_one(&state.pool)
    .await?;
    let items = sqlx::query_as::<_, Outbound>(&format!(
        "{OUTBOUND_SELECT} {filter} ORDER BY o.id DESC LIMIT ? OFFSET ?"
    ))
    .bind(query.customer_id)
    .bind(query.batch_id)
    .bind(query.warehouse_id)
    .bind(&from)
    .bind(&to)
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
    /// 改单页从唛头档案点选：传了就按档案短码覆盖 markNo，避免自由文本。
    pub mark_id: Option<i64>,
    pub status: Option<String>,
    /// 改箱数（仅当日、在库、无有效出库的批次可改）。
    pub boxes: Option<i64>,
    pub volume_cbm: Option<f64>,
    pub weight_ton: Option<f64>,
    /// 改实际落位：整批剩余库存的库位分摊，合计需与改后数量一致。
    pub slots: Option<Vec<SlotAllocationRequest>>,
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
    let mut mark_no = match payload.mark_no {
        Some(value) => optional_text(Some(value), 64)?,
        None => current.mark_no.clone(),
    };
    let mark_id = match payload.mark_id {
        Some(archive_id) => {
            let row: Option<(i64, String)> =
                sqlx::query_as("SELECT customer_id, short_code FROM biz_mark WHERE id = ?")
                    .bind(archive_id)
                    .fetch_optional(&state.pool)
                    .await?;
            let (owner, short_code) =
                row.ok_or_else(|| AppError::NotFound("唛头档案不存在".to_string()))?;
            if owner != current.customer_id {
                return Err(AppError::BadRequest("唛头档案不属于该客户".to_string()));
            }
            mark_no = short_code;
            Some(archive_id)
        }
        None => current.mark_id,
    };

    let want_quantity_change = payload.boxes.is_some()
        || payload.volume_cbm.is_some()
        || payload.weight_ton.is_some()
        || payload.slots.is_some();
    if want_quantity_change {
        let confirmed_out: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM biz_outbound WHERE batch_id = ? AND status = 'confirmed'",
        )
        .bind(id)
        .fetch_one(&state.pool)
        .await?;
        if confirmed_out > 0 {
            return Err(AppError::Conflict(
                "已出库或已有出库记录不能改数量，需先作废出库".to_string(),
            ));
        }
    }

    if let Some(status) = payload.status {
        match status.as_str() {
            "confirmed" if current.status == "draft" => {
                let mut tx = state.pool.begin().await?;
                let allocations =
                    alloc::list(&mut tx, id).await?;
                for (slot_id, _boxes, volume, weight) in allocations {
                    if let Some(slot_id) = slot_id {
                        occupy_slot(&mut tx, slot_id, volume, weight).await?;
                    }
                }
                tx.commit().await?;
                let slot_over = slot_over_for(
                    &state,
                    &[Allocation::single(
                        current.slot_id,
                        current.remaining_boxes,
                        current.remaining_cbm,
                        current.remaining_weight_ton,
                    )],
                )
                .await?;
                sqlx::query(
                    "UPDATE biz_batch SET container_no = ?, mark_no = ?, mark_id = ?, status = 'confirmed', \
                     slot_over = ?, updated_at = ? WHERE id = ?",
                )
                .bind(&container_no)
                .bind(&mark_no)
                .bind(mark_id)
                .bind(slot_over)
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

    if !want_quantity_change {
        sqlx::query(
            "UPDATE biz_batch SET container_no = ?, mark_no = ?, mark_id = ?, updated_at = ? WHERE id = ?",
        )
        .bind(container_no)
        .bind(mark_no)
        .bind(mark_id)
        .bind(now())
        .bind(id)
        .execute(&state.pool)
        .await?;
        return Ok(Json(fetch_batch(&state, id).await?));
    }

    let boxes = payload.boxes.unwrap_or(current.boxes);
    let volume = payload
        .volume_cbm
        .unwrap_or(current.volume_cbm);
    let weight = payload
        .weight_ton
        .unwrap_or(current.weight_ton);
    if boxes <= 0 || volume <= 0.0 || weight <= 0.0 {
        return Err(AppError::BadRequest(
            "箱数、体积、重量都必须大于 0".to_string(),
        ));
    }
    if boxes < current.remaining_boxes || volume + 0.001 < current.remaining_cbm {
        return Err(AppError::BadRequest(
            "改后的箱数/体积不能小于已在库数量".to_string(),
        ));
    }

    // 改后库位分摊：没传时沿用原「主库位 / 待定」。
    let allocations = match payload.slots.as_deref() {
        Some(entries) if !entries.is_empty() => {
            for entry in entries {
                if let Some(slot_id) = entry.slot_id {
                    ensure_slot_in_warehouse(&state, current.warehouse_id, slot_id).await?;
                }
            }
            distribute(entries, boxes, volume, weight)
        }
        _ => vec![Allocation::single(
            current.slot_id,
            boxes,
            volume,
            weight,
        )],
    };
    let slot_over = slot_over_for(&state, &allocations).await?;
    let primary_slot_id = allocations.iter().find_map(|alloc| alloc.slot_id);

    let mut tx = state.pool.begin().await?;
    alloc::lenient_release_all(&mut tx, id).await?;
    alloc::replace_slots(&mut tx, id, &allocations).await?;
    for alloc in &allocations {
        if let Some(slot_id) = alloc.slot_id {
            occupy_slot(&mut tx, slot_id, alloc.volume_cbm, alloc.weight_ton).await?;
        }
    }
    sqlx::query(
        "UPDATE biz_batch SET container_no = ?, mark_no = ?, mark_id = ?, slot_id = ?, slot_over = ?, \
         boxes = ?, volume_cbm = ?, weight_ton = ?, remaining_boxes = ?, \
         remaining_cbm = ?, remaining_weight_ton = ?, updated_at = ? WHERE id = ?",
    )
    .bind(container_no)
    .bind(mark_no)
    .bind(mark_id)
    .bind(primary_slot_id)
    .bind(slot_over)
    .bind(boxes)
    .bind(domain::round3(volume))
    .bind(domain::round3(weight))
    .bind(boxes)
    .bind(domain::round3(volume))
    .bind(domain::round3(weight))
    .bind(now())
    .bind(id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(fetch_batch(&state, id).await?))
}

/// 删除入库单（现场「最近录入 → 删除」）：需当前账号密码，删除后释放库位占用。
///
/// 已有出库/转仓/盘点引用的单据不允许物理删除，避免留下孤儿单据，改用作废。
pub async fn delete_batch(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(id): Path<i64>,
    Json(payload): Json<PasswordRequest>,
) -> Result<StatusCode, AppError> {
    verify_password(&state.pool, user.user_id, &payload.password).await?;
    let current = fetch_batch(&state, id).await?;
    if current.status == "void" {
        return Err(AppError::Conflict("已作废的单据不能删除".to_string()));
    }
    let references: i64 = sqlx::query_scalar(
        "SELECT (SELECT COUNT(*) FROM biz_outbound WHERE batch_id = ?) \
              + (SELECT COUNT(*) FROM biz_transfer WHERE source_batch_id = ? OR target_batch_id = ?) \
              + (SELECT COUNT(*) FROM biz_stocktake_item WHERE batch_id = ?)",
    )
    .bind(id)
    .bind(id)
    .bind(id)
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    if references > 0 {
        return Err(AppError::Conflict(
            "该单据已有出库/转仓/盘点记录，不能删除，请改用作废".to_string(),
        ));
    }

    let mut tx = state.pool.begin().await?;
    if current.status == "confirmed" {
        alloc::lenient_release_all(&mut tx, id).await?;
    }
    sqlx::query("DELETE FROM biz_batch_slot WHERE batch_id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM biz_batch WHERE id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn void_batch(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(id): Path<i64>,
    Json(payload): Json<PasswordRequest>,
) -> Result<Json<Batch>, AppError> {    verify_password(&state.pool, user.user_id, &payload.password).await?;
    let current = fetch_batch(&state, id).await?;
    if current.status == "void" {
        return Ok(Json(current));
    }
    // 部分转仓产生的 -T 批次：作废时应回补源批并释放目标库位，不能按普通入库直接抹掉。
    let link = transfer::find_confirmed_partial_target(&state, id).await?;
    let ts = now();
    let mut tx = state.pool.begin().await?;
    if let Some(link) = link {
        let source_status: Option<String> =
            sqlx::query_scalar("SELECT status FROM biz_batch WHERE id = ?")
                .bind(link.source_batch_id)
                .fetch_optional(&mut *tx)
                .await?;
        if source_status.as_deref() != Some("confirmed") {
            return Err(AppError::Conflict(
                "源批次已作废，无法回补转仓库存".to_string(),
            ));
        }
        sqlx::query(
            "UPDATE biz_batch SET remaining_boxes = remaining_boxes + ?, \
             remaining_cbm = ROUND(remaining_cbm + ?, 3), \
             remaining_weight_ton = ROUND(remaining_weight_ton + ?, 3), updated_at = ? WHERE id = ?",
        )
        .bind(current.remaining_boxes)
        .bind(current.remaining_cbm)
        .bind(current.remaining_weight_ton)
        .bind(&ts)
        .bind(link.source_batch_id)
        .execute(&mut *tx)
        .await?;
        let source_slot_id: Option<i64> =
            sqlx::query_scalar("SELECT slot_id FROM biz_batch WHERE id = ?")
                .bind(link.source_batch_id)
                .fetch_one(&mut *tx)
                .await?;
        // 转入批次的库存按库位分摊回补到源批主库位（跨仓无法一一对应）。
        alloc::add_back(
            &mut tx,
            link.source_batch_id,
            &[Allocation::single(
                source_slot_id,
                current.remaining_boxes,
                current.remaining_cbm,
                current.remaining_weight_ton,
            )],
        )
        .await?;
        alloc::lenient_release_all(&mut tx, id).await?;
        sqlx::query(
            "UPDATE biz_batch SET status = 'void', remaining_boxes = 0, remaining_cbm = 0, \
             remaining_weight_ton = 0, updated_at = ? WHERE id = ?",
        )
        .bind(&ts)
        .bind(id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE biz_transfer SET status = 'reverted', reverted_at = ?, reverted_by = ?, \
             revert_reason = ? WHERE id = ?",
        )
        .bind(&ts)
        .bind(&user.username)
        .bind("作废转入批次，自动回补源批")
        .bind(link.transfer_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        return Ok(Json(fetch_batch(&state, id).await?));
    }

    if current.status == "confirmed" {
        alloc::lenient_release_all(&mut tx, id).await?;
    }
    sqlx::query(
        "UPDATE biz_batch SET status = 'void', remaining_boxes = 0, remaining_cbm = 0, \
         remaining_weight_ton = 0, updated_at = ? WHERE id = ?",
    )
    .bind(&ts)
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
    sqlx::query("UPDATE biz_outbound SET status = 'void', voided_at = ?, updated_at = ? WHERE id = ?")
        .bind(&ts)
        .bind(&ts)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    // 按该批次其它有效出库重算剩余量，不能直接恢复成全在库。
    sqlx::query(
        "UPDATE biz_batch SET \
         remaining_boxes = MAX(0, boxes - COALESCE((SELECT SUM(o.boxes) FROM biz_outbound o \
             WHERE o.batch_id = biz_batch.id AND o.status = 'confirmed'), 0)), \
         remaining_cbm = ROUND(MAX(0, volume_cbm - COALESCE((SELECT SUM(o.volume_cbm) FROM biz_outbound o \
             WHERE o.batch_id = biz_batch.id AND o.status = 'confirmed'), 0)), 3), \
         remaining_weight_ton = ROUND(MAX(0, weight_ton - COALESCE((SELECT SUM(o.weight_ton) FROM biz_outbound o \
             WHERE o.batch_id = biz_batch.id AND o.status = 'confirmed'), 0)), 3), \
         status = 'confirmed', updated_at = ? WHERE id = ?",
    )
    .bind(&ts)
    .bind(current.batch_id)
    .execute(&mut *tx)
    .await?;
    // 回补库位分摊：优先按出库时留痕的各库位明细，老单据回退到单据库位。
    let taken: Vec<(Option<i64>, i64, f64, f64)> = sqlx::query_as(
        "SELECT slot_id, boxes, volume_cbm, weight_ton FROM biz_outbound_slot WHERE outbound_id = ?",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    let restore: Vec<Allocation> = if taken.is_empty() {
        vec![Allocation::single(
            current.slot_id,
            current.boxes,
            current.volume_cbm,
            current.weight_ton,
        )]
    } else {
        taken
            .into_iter()
            .map(|(slot_id, boxes, volume, weight)| {
                Allocation::single(slot_id, boxes, volume, weight)
            })
            .collect()
    };
    alloc::add_back(&mut tx, current.batch_id, &restore).await?;
    tx.commit().await?;
    Ok(Json(fetch_outbound(&state, id).await?))
}

/// 数据看板汇总。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardCustomer {
    pub customer_id: i64,
    pub customer_name: String,
    pub batches: i64,
    pub boxes: i64,
    pub volume_cbm: f64,
    /// 占全部在库体积的百分比，保留一位小数。
    pub share: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSummary {
    pub in_stock_batches: i64,
    pub in_stock_boxes: i64,
    pub in_stock_cbm: f64,
    pub today_inbound: i64,
    pub today_outbound: i64,
    pub locked_stocktakes: i64,
    pub unpaid_fees: i64,
    pub total_customers: i64,
    pub customers: Vec<DashboardCustomer>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardQuery {
    /// 传仓库则按仓统计（仓库端一体机首页口径）；不传为全仓。
    pub warehouse_id: Option<i64>,
}

pub async fn dashboard_summary(
    State(state): State<AppState>,
    Query(query): Query<DashboardQuery>,
) -> Result<Json<DashboardSummary>, AppError> {
    let day = today();
    let in_stock_batches: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM biz_batch WHERE status = 'confirmed' AND remaining_boxes > 0 \
         AND warehouse_id = COALESCE(?, warehouse_id)",
    )
    .bind(query.warehouse_id)
    .fetch_one(&state.pool)
    .await?;
    let in_stock_boxes: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(remaining_boxes), 0) FROM biz_batch \
         WHERE status = 'confirmed' AND remaining_boxes > 0 \
         AND warehouse_id = COALESCE(?, warehouse_id)",
    )
    .bind(query.warehouse_id)
    .fetch_one(&state.pool)
    .await?;
    let in_stock_cbm: f64 = sqlx::query_scalar(
        "SELECT CAST(COALESCE(SUM(remaining_cbm), 0.0) AS REAL) FROM biz_batch \
         WHERE status = 'confirmed' AND remaining_boxes > 0 \
         AND warehouse_id = COALESCE(?, warehouse_id)",
    )
    .bind(query.warehouse_id)
    .fetch_one(&state.pool)
    .await?;
    let customer_rows: Vec<(i64, String, i64, i64, f64)> = sqlx::query_as(
        "SELECT b.customer_id, c.name, COUNT(*), COALESCE(SUM(b.remaining_boxes), 0), \
         CAST(COALESCE(SUM(b.remaining_cbm), 0.0) AS REAL) \
         FROM biz_batch b JOIN biz_customer c ON c.id = b.customer_id \
         WHERE b.status = 'confirmed' AND b.remaining_boxes > 0 \
         AND b.warehouse_id = COALESCE(?, b.warehouse_id) \
         GROUP BY b.customer_id, c.name ORDER BY 5 DESC, b.customer_id",
    )
    .bind(query.warehouse_id)
    .fetch_all(&state.pool)
    .await?;
    let total_cbm = in_stock_cbm.max(0.0);
    let customers = customer_rows
        .into_iter()
        .map(|(customer_id, customer_name, batches, boxes, volume_cbm)| {
            let share = if total_cbm > 0.0 {
                domain::round2(volume_cbm / total_cbm * 100.0)
            } else {
                0.0
            };
            DashboardCustomer {
                customer_id,
                customer_name,
                batches,
                boxes,
                volume_cbm: domain::round3(volume_cbm),
                share,
            }
        })
        .collect();
    let today_inbound: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM biz_batch WHERE status = 'confirmed' AND inbound_at = ? \
         AND warehouse_id = COALESCE(?, warehouse_id)",
    )
    .bind(&day)
    .bind(query.warehouse_id)
    .fetch_one(&state.pool)
    .await?;
    let today_outbound: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM biz_outbound WHERE status = 'confirmed' AND out_at = ? \
         AND warehouse_id = COALESCE(?, warehouse_id)",
    )
    .bind(&day)
    .bind(query.warehouse_id)
    .fetch_one(&state.pool)
    .await?;
    let locked_stocktakes: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM biz_stocktake WHERE status = 'locked' \
         AND warehouse_id = COALESCE(?, warehouse_id)",
    )
    .bind(query.warehouse_id)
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
        in_stock_cbm: domain::round3(in_stock_cbm),
        today_inbound,
        today_outbound,
        locked_stocktakes,
        unpaid_fees,
        total_customers,
        customers,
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
