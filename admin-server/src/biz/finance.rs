//! 对账、杂费、结算单与明细报表。

use axum::extract::{Extension, Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use super::{month_end, next_doc_no, now, optional_text, parse_date, today, Page};
use crate::app::AppState;
use crate::auth::AuthUser;
use crate::domain;
use crate::error::AppError;
use crate::idempotency;

// ---------- 杂费 ----------

#[derive(Debug, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Fee {
    pub id: i64,
    pub fee_no: String,
    pub customer_id: i64,
    pub customer_name: String,
    pub category: String,
    pub item: String,
    pub amount: f64,
    pub paid: i64,
    pub paid_amount: f64,
    pub direction: String,
    pub supplier: String,
    pub fee_date: String,
    pub ref_no: String,
    pub note: String,
    pub created_at: String,
    pub settle_ref: Option<String>,
    pub settle_date: Option<String>,
    /// 挂到具体出库单时计入该单「本单杂费」；为空表示客户级杂费。
    pub outbound_id: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeeQuery {
    pub page: Option<i64>,
    pub page_size: Option<i64>,
    pub customer_id: Option<i64>,
    pub month: Option<String>,
    pub paid: Option<i64>,
    pub direction: Option<String>,
    pub keyword: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateFeeRequest {
    pub customer_id: i64,
    pub category: String,
    pub item: String,
    pub amount: f64,
    pub direction: Option<String>,
    pub supplier: Option<String>,
    pub fee_date: String,
    pub note: Option<String>,
    /// 可选：挂到具体出库单，计入该单「本单杂费」。
    pub outbound_id: Option<i64>,
    pub client_request_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateFeeRequest {
    pub item: Option<String>,
    pub amount: Option<f64>,
    pub paid: Option<bool>,
    pub direction: Option<String>,
    pub supplier: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettleFeeRequest {
    pub amount: f64,
    pub note: Option<String>,
    pub client_request_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AdjustFeeRequest {
    pub amount: f64,
    pub reason: String,
}

const FEE_SELECT: &str = "SELECT f.id, f.fee_no, f.customer_id, c.name AS customer_name, \
     f.category, f.item, f.amount, f.paid, f.paid_amount, f.direction, f.supplier, f.fee_date, \
     f.ref_no, f.note, f.created_at, f.settle_ref, f.settle_date, f.outbound_id \
     FROM biz_fee f JOIN biz_customer c ON c.id = f.customer_id";

pub async fn list_fees(
    State(state): State<AppState>,
    Query(query): Query<FeeQuery>,
) -> Result<Json<Page<Fee>>, AppError> {
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let month = query.month.unwrap_or_default();
    let pattern = query
        .keyword
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| format!("%{value}%"))
        .unwrap_or_else(|| "%".to_string());
    let filter = "WHERE f.customer_id = COALESCE(?, f.customer_id) \
                  AND (? = '' OR substr(f.fee_date, 1, 7) = ?) \
                  AND f.paid = COALESCE(?, f.paid) \
                  AND (? = '' OR f.direction = ?) \
                  AND (f.fee_no LIKE ? OR f.item LIKE ? OR f.note LIKE ? OR f.supplier LIKE ?)";
    let direction = query.direction.unwrap_or_default();
    let total: i64 = sqlx::query_scalar(&format!("SELECT COUNT(*) FROM biz_fee f {filter}"))
        .bind(query.customer_id)
        .bind(&month)
        .bind(&month)
        .bind(query.paid)
        .bind(&direction)
        .bind(&direction)
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .fetch_one(&state.pool)
        .await?;
    let items = sqlx::query_as::<_, Fee>(&format!(
        "{FEE_SELECT} {filter} ORDER BY f.id DESC LIMIT ? OFFSET ?"
    ))
    .bind(query.customer_id)
    .bind(&month)
    .bind(&month)
    .bind(query.paid)
    .bind(&direction)
    .bind(&direction)
    .bind(&pattern)
    .bind(&pattern)
    .bind(&pattern)
    .bind(&pattern)
    .bind(page_size)
    .bind((page - 1) * page_size)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(Page::new(items, total, page, page_size)))
}

pub async fn create_fee(
    State(state): State<AppState>,
    Json(payload): Json<CreateFeeRequest>,
) -> Result<(StatusCode, Json<Fee>), AppError> {
    if let Some(existing) =
        idempotency::replay::<Fee>(&state, payload.client_request_id.as_deref(), "fee").await?
    {
        return Ok((StatusCode::CREATED, Json(existing)));
    }
    if !matches!(payload.category.as_str(), "in" | "out" | "other") {
        return Err(AppError::BadRequest(
            "杂费类别只能是 in、out 或 other".to_string(),
        ));
    }
    if payload.amount < 0.0 || !payload.amount.is_finite() {
        return Err(AppError::BadRequest("金额必须是非负数".to_string()));
    }
    let direction = payload.direction.unwrap_or_else(|| "receivable".to_string());
    if !matches!(direction.as_str(), "receivable" | "payable") {
        return Err(AppError::BadRequest(
            "杂费方向只能是 receivable 或 payable".to_string(),
        ));
    }
    let supplier = optional_text(payload.supplier, 64)?;
    if direction == "payable" && supplier.is_empty() {
        return Err(AppError::BadRequest("应付杂费必须填写供应商".to_string()));
    }
    let fee_date = parse_date(&payload.fee_date, "费用日期")?;
    let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM biz_customer WHERE id = ?")
        .bind(payload.customer_id)
        .fetch_optional(&state.pool)
        .await?;
    if exists.is_none() {
        return Err(AppError::NotFound("客户不存在".to_string()));
    }
    // 挂单杂费：出库单必须存在且属于同一客户，避免「本单杂费」串客户。
    if let Some(outbound_id) = payload.outbound_id {
        let owner: Option<i64> =
            sqlx::query_scalar("SELECT customer_id FROM biz_outbound WHERE id = ?")
                .bind(outbound_id)
                .fetch_optional(&state.pool)
                .await?;
        match owner {
            None => return Err(AppError::NotFound("出库单不存在".to_string())),
            Some(owner) if owner != payload.customer_id => {
                return Err(AppError::BadRequest("出库单不属于该客户".to_string()))
            }
            Some(_) => {}
        }
    }
    let date_text = fee_date.format("%Y-%m-%d").to_string();
    let fee_no = next_doc_no(&state.pool, "biz_fee", "fee_no", "FY", &date_text).await?;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO biz_fee (fee_no, customer_id, category, item, amount, paid, paid_amount, \
         direction, supplier, fee_date, ref_no, note, created_at, outbound_id) \
         VALUES (?, ?, ?, ?, ?, 0, 0, ?, ?, ?, '', ?, ?, ?) RETURNING id",
    )
    .bind(&fee_no)
    .bind(payload.customer_id)
    .bind(&payload.category)
    .bind(super::require_text(&payload.item, "费用项目", 64)?)
    .bind(domain::round2(payload.amount))
    .bind(&direction)
    .bind(&supplier)
    .bind(&date_text)
    .bind(optional_text(payload.note, 128)?)
    .bind(now())
    .bind(payload.outbound_id)
    .fetch_one(&state.pool)
    .await?;
    let fee = fetch_fee(&state, id).await?;
    idempotency::save(&state, payload.client_request_id.as_deref(), "fee", &fee).await?;
    Ok((StatusCode::CREATED, Json(fee)))
}

pub async fn update_fee(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<UpdateFeeRequest>,
) -> Result<Json<Fee>, AppError> {
    let current = fetch_fee(&state, id).await?;
    if let Some(amount) = payload.amount {
        if amount < 0.0 || !amount.is_finite() {
            return Err(AppError::BadRequest("金额必须是非负数".to_string()));
        }
    }
    let item = match payload.item {
        Some(value) => super::require_text(&value, "费用项目", 64)?,
        None => current.item.clone(),
    };
    let amount = domain::round2(payload.amount.unwrap_or(current.amount));
    let note = match payload.note {
        Some(value) => optional_text(Some(value), 128)?,
        None => current.note.clone(),
    };
    let direction = match payload.direction {
        Some(value) if matches!(value.as_str(), "receivable" | "payable") => value,
        Some(_) => {
            return Err(AppError::BadRequest(
                "杂费方向只能是 receivable 或 payable".to_string(),
            ))
        }
        None => current.direction.clone(),
    };
    let supplier = match payload.supplier {
        Some(value) => optional_text(Some(value), 64)?,
        None => current.supplier.clone(),
    };
    if direction == "payable" && supplier.is_empty() {
        return Err(AppError::BadRequest("应付杂费必须填写供应商".to_string()));
    }
    let paid = match payload.paid {
        Some(true) => 1,
        Some(false) => 0,
        None => current.paid,
    };
    let paid_amount = if paid == 1 {
        amount
    } else if current.paid == 1 {
        0.0
    } else {
        domain::round2(current.paid_amount.min(amount))
    };
    let settle_date = if paid == 1 && current.paid == 0 {
        Some(today())
    } else if paid == 0 {
        None
    } else {
        current.settle_date.clone()
    };
    let settle_ref = if paid == 1 && current.paid == 0 {
        Some("MANUAL".to_string())
    } else if paid == 0 {
        None
    } else {
        current.settle_ref.clone()
    };

    sqlx::query(
        "UPDATE biz_fee SET item = ?, amount = ?, note = ?, paid = ?, paid_amount = ?, \
         direction = ?, supplier = ?, settle_date = ?, settle_ref = ? WHERE id = ?",
    )
    .bind(item)
    .bind(amount)
    .bind(note)
    .bind(paid)
    .bind(paid_amount)
    .bind(direction)
    .bind(supplier)
    .bind(settle_date)
    .bind(settle_ref)
    .bind(id)
    .execute(&state.pool)
    .await?;
    Ok(Json(fetch_fee(&state, id).await?))
}

/// 按金额部分核销：累计 paid_amount，达到金额后整笔置为已结清。
pub async fn settle_fee(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<SettleFeeRequest>,
) -> Result<Json<Fee>, AppError> {
    if let Some(existing) = idempotency::replay::<Fee>(
        &state,
        payload.client_request_id.as_deref(),
        "fee_settle",
    )
    .await?
    {
        return Ok(Json(existing));
    }
    if payload.amount <= 0.0 || !payload.amount.is_finite() {
        return Err(AppError::BadRequest("核销金额必须大于 0".to_string()));
    }
    let current = fetch_fee(&state, id).await?;
    if current.paid == 1 {
        return Err(AppError::Conflict("该杂费已结清".to_string()));
    }
    let outstanding = domain::round2(current.amount - current.paid_amount);
    if payload.amount - outstanding > 0.0005 {
        return Err(AppError::BadRequest(format!(
            "核销金额超过未结金额 {outstanding:.2} 元"
        )));
    }
    let paid_amount = domain::round2(current.paid_amount + payload.amount);
    let paid = i64::from(paid_amount + 0.0005 >= current.amount);
    let note = match payload.note {
        Some(value) if !value.trim().is_empty() => {
            let text = optional_text(Some(value), 128)?;
            format!("{} | 核销 {} 元：{}", current.note, domain::round2(payload.amount), text)
        }
        _ => current.note.clone(),
    };
    let settle_date = if paid == 1 { Some(today()) } else { current.settle_date.clone() };
    let settle_ref = if paid == 1 {
        Some("PARTIAL".to_string())
    } else {
        current.settle_ref.clone()
    };
    sqlx::query(
        "UPDATE biz_fee SET paid_amount = ?, paid = ?, note = ?, settle_date = ?, settle_ref = ? \
         WHERE id = ?",
    )
    .bind(paid_amount)
    .bind(paid)
    .bind(note)
    .bind(settle_date)
    .bind(settle_ref)
    .bind(id)
    .execute(&state.pool)
    .await?;
    let fee = fetch_fee(&state, id).await?;
    idempotency::save(
        &state,
        payload.client_request_id.as_deref(),
        "fee_settle",
        &fee,
    )
    .await?;
    Ok(Json(fee))
}

pub async fn adjust_fee(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<AdjustFeeRequest>,
) -> Result<Json<Fee>, AppError> {
    if payload.amount < 0.0 || !payload.amount.is_finite() {
        return Err(AppError::BadRequest("金额必须是非负数".to_string()));
    }
    let reason = super::require_text(&payload.reason, "调整原因", 128)?;
    fetch_fee(&state, id).await?;
    let amount = domain::round2(payload.amount);
    sqlx::query(
        "UPDATE biz_fee SET amount = ?, \
         paid_amount = CASE WHEN paid_amount > ? THEN ? ELSE paid_amount END, \
         paid = CASE WHEN (CASE WHEN paid_amount > ? THEN ? ELSE paid_amount END) >= ? \
                     THEN 1 ELSE 0 END, \
         note = CASE WHEN note = '' THEN ? ELSE note || ' | ' || ? END \
         WHERE id = ?",
    )
    .bind(amount)
    .bind(amount)
    .bind(amount)
    .bind(amount)
    .bind(amount)
    .bind(amount)
    .bind(format!("一口价调整：{reason}"))
    .bind(format!("一口价调整：{reason}"))
    .bind(id)
    .execute(&state.pool)
    .await?;
    Ok(Json(fetch_fee(&state, id).await?))
}

async fn fetch_fee(state: &AppState, id: i64) -> Result<Fee, AppError> {
    sqlx::query_as::<_, Fee>(&format!("{FEE_SELECT} WHERE f.id = ?"))
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound("杂费不存在".to_string()))
}

// ---------- 对账汇总 ----------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconCustomer {
    pub customer_id: i64,
    pub customer_name: String,
    pub outbound_rent: f64,
    pub fee_total: f64,
    pub fee_unpaid: f64,
    pub fee_payable: f64,
    pub fee_payable_unpaid: f64,
    pub pending_rent: f64,
    pub total: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconSummary {
    pub month: String,
    pub customers: Vec<ReconCustomer>,
}

#[derive(Debug, Deserialize)]
pub struct MonthQuery {
    pub month: Option<String>,
}

pub async fn recon_summary(
    State(state): State<AppState>,
    Query(query): Query<MonthQuery>,
) -> Result<Json<ReconSummary>, AppError> {
    let month = query
        .month
        .unwrap_or_else(|| today().chars().take(7).collect::<String>());
    let end = month_end(&month)?;
    let start = format!("{month}-01");

    let customers: Vec<(i64, String)> =
        sqlx::query_as("SELECT id, name FROM biz_customer ORDER BY id")
            .fetch_all(&state.pool)
            .await?;

    let outbound_rows: Vec<(i64, f64)> = sqlx::query_as(
        "SELECT customer_id, CAST(COALESCE(SUM(rent), 0.0) AS REAL) FROM biz_outbound \
         WHERE status = 'confirmed' AND out_at >= ? AND out_at <= ? GROUP BY customer_id",
    )
    .bind(&start)
    .bind(&end)
    .fetch_all(&state.pool)
    .await?;

    let fee_rows: Vec<(i64, f64, f64, f64, f64)> = sqlx::query_as(
        "SELECT customer_id, \
         CAST(COALESCE(SUM(CASE WHEN direction = 'receivable' THEN amount ELSE 0.0 END), 0.0) AS REAL), \
         CAST(COALESCE(SUM(CASE WHEN direction = 'receivable' \
              THEN CASE WHEN amount > paid_amount THEN amount - paid_amount ELSE 0.0 END \
              ELSE 0.0 END), 0.0) AS REAL), \
         CAST(COALESCE(SUM(CASE WHEN direction = 'payable' THEN amount ELSE 0.0 END), 0.0) AS REAL), \
         CAST(COALESCE(SUM(CASE WHEN direction = 'payable' \
              THEN CASE WHEN amount > paid_amount THEN amount - paid_amount ELSE 0.0 END \
              ELSE 0.0 END), 0.0) AS REAL) \
         FROM biz_fee WHERE fee_date >= ? AND fee_date <= ? GROUP BY customer_id",
    )
    .bind(&start)
    .bind(&end)
    .fetch_all(&state.pool)
    .await?;

    let stock_rows: Vec<StockRentRow> = sqlx::query_as(
        "SELECT customer_id, inbound_at, free_days, remaining_cbm, remaining_weight_ton, \
         billing_unit, unit_price FROM biz_batch \
         WHERE status = 'confirmed' AND remaining_boxes > 0 AND inbound_at <= ?",
    )
    .bind(&end)
    .fetch_all(&state.pool)
    .await?;

    let mut result = Vec::with_capacity(customers.len());
    for (customer_id, customer_name) in customers {
        let outbound_rent = outbound_rows
            .iter()
            .find(|row| row.0 == customer_id)
            .map(|row| row.1)
            .unwrap_or(0.0);
        let (fee_total, fee_unpaid, fee_payable, fee_payable_unpaid) = fee_rows
            .iter()
            .find(|row| row.0 == customer_id)
            .map(|row| (row.1, row.2, row.3, row.4))
            .unwrap_or((0.0, 0.0, 0.0, 0.0));

        let mut pending_rent = 0.0;
        for row in stock_rows.iter().filter(|row| row.customer_id == customer_id) {
            let Ok(in_date) = NaiveDate::parse_from_str(&row.inbound_at, "%Y-%m-%d") else {
                continue;
            };
            let Ok(end_date) = NaiveDate::parse_from_str(&end, "%Y-%m-%d") else {
                continue;
            };
            let days = domain::days_between(end_date, in_date);
            let charge = domain::charge_days(days, row.free_days);
            let basis = if row.billing_unit == "ton_day" {
                row.remaining_weight_ton
            } else {
                row.remaining_cbm
            };
            pending_rent += domain::rent(charge, basis, row.unit_price);
        }
        pending_rent = domain::round2(pending_rent);
        let total = domain::round2(outbound_rent + fee_total + pending_rent);
        result.push(ReconCustomer {
            customer_id,
            customer_name,
            outbound_rent: domain::round2(outbound_rent),
            fee_total: domain::round2(fee_total),
            fee_unpaid: domain::round2(fee_unpaid),
            fee_payable: domain::round2(fee_payable),
            fee_payable_unpaid: domain::round2(fee_payable_unpaid),
            pending_rent,
            total,
        });
    }

    Ok(Json(ReconSummary {
        month,
        customers: result,
    }))
}

#[derive(Debug, FromRow)]
struct StockRentRow {
    customer_id: i64,
    inbound_at: String,
    free_days: i64,
    remaining_cbm: f64,
    remaining_weight_ton: f64,
    billing_unit: String,
    unit_price: f64,
}

// ---------- 对账出库明细 ----------

/// 出库明细一行。系统仓租按批次快照的费率与免租规则重算；
/// 结算金额有覆盖（一口价）时取覆盖值，差额 = 系统仓租 − 结算金额。
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconLine {
    pub outbound_id: i64,
    pub out_no: String,
    pub customer_id: i64,
    pub customer_name: String,
    pub warehouse_code: String,
    pub rate_name: String,
    pub out_at: String,
    pub volume_cbm: f64,
    pub system_rent: f64,
    pub settle_amount: f64,
    pub diff: f64,
    /// 本单杂费合计（应收方向），不含客户级杂费。
    pub fee_total: f64,
    pub fee_unpaid: f64,
    pub received_amount: f64,
    pub received_at: Option<String>,
    /// 已收清（收款累计达到结算金额，或结算金额为 0）。
    pub settled: bool,
    /// 一口价覆盖值；为空表示未做过一口价，结算金额等于系统仓租。
    pub override_amount: Option<f64>,
    pub override_reason: String,
    pub override_by: String,
    pub override_at: Option<String>,
    pub status: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconLineTotals {
    pub count: i64,
    pub volume_cbm: f64,
    pub system_rent: f64,
    pub settle_amount: f64,
    pub diff: f64,
    pub fee_total: f64,
    pub fee_unpaid: f64,
    pub received_amount: f64,
    /// 结算金额中尚未收到的部分；作废单不计入。
    pub unreceived: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconLineList {
    pub month: String,
    pub lines: Vec<ReconLine>,
    pub totals: ReconLineTotals,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconLineQuery {
    pub month: Option<String>,
    pub customer_id: Option<i64>,
}

#[derive(Debug, FromRow)]
struct ReconLineRow {
    outbound_id: i64,
    out_no: String,
    customer_id: i64,
    customer_name: String,
    warehouse_code: String,
    rate_name: String,
    out_at: String,
    volume_cbm: f64,
    weight_ton: f64,
    days: i64,
    free_days: i64,
    unit_price: f64,
    billing_unit: String,
    settle_override: Option<f64>,
    override_by: String,
    override_reason: String,
    override_at: Option<String>,
    status: String,
    fee_total: f64,
    fee_unpaid: f64,
    received_amount: f64,
    received_at: Option<String>,
}

const RECON_LINE_SELECT: &str = "SELECT o.id AS outbound_id, o.out_no, o.customer_id, \
     c.name AS customer_name, w.code AS warehouse_code, COALESCE(r.name, '') AS rate_name, \
     o.out_at, CAST(o.volume_cbm AS REAL) AS volume_cbm, \
     CAST(o.weight_ton AS REAL) AS weight_ton, o.days, b.free_days, \
     CAST(b.unit_price AS REAL) AS unit_price, b.billing_unit, \
     CAST(o.settle_override AS REAL) AS settle_override, o.override_by, o.override_reason, \
     o.override_at, o.status, \
     CAST(COALESCE((SELECT SUM(f.amount) FROM biz_fee f WHERE f.outbound_id = o.id \
          AND f.direction = 'receivable'), 0.0) AS REAL) AS fee_total, \
     CAST(COALESCE((SELECT SUM(CASE WHEN f.amount > f.paid_amount \
          THEN f.amount - f.paid_amount ELSE 0.0 END) FROM biz_fee f \
          WHERE f.outbound_id = o.id AND f.direction = 'receivable'), 0.0) AS REAL) AS fee_unpaid, \
     CAST(COALESCE((SELECT SUM(rc.amount) FROM biz_receipt rc WHERE rc.outbound_id = o.id \
          AND rc.reversed_at IS NULL), 0.0) AS REAL) AS received_amount, \
     (SELECT MAX(rc.paid_at) FROM biz_receipt rc WHERE rc.outbound_id = o.id \
          AND rc.reversed_at IS NULL) AS received_at \
     FROM biz_outbound o \
     JOIN biz_batch b ON b.id = o.batch_id \
     JOIN biz_customer c ON c.id = o.customer_id \
     JOIN biz_warehouse w ON w.id = o.warehouse_id \
     LEFT JOIN biz_customer_rate r ON r.id = b.rate_id";

fn build_recon_line(row: ReconLineRow) -> ReconLine {
    let charge = domain::charge_days(row.days, row.free_days);
    let basis = if row.billing_unit == "ton_day" {
        row.weight_ton
    } else {
        row.volume_cbm
    };
    let system_rent = domain::rent(charge, basis, row.unit_price);
    let override_amount = row.settle_override.filter(|value| value.is_finite());
    let settle_amount = domain::round2(override_amount.unwrap_or(system_rent));
    let received_amount = domain::round2(row.received_amount);
    ReconLine {
        outbound_id: row.outbound_id,
        out_no: row.out_no,
        customer_id: row.customer_id,
        customer_name: row.customer_name,
        warehouse_code: row.warehouse_code,
        rate_name: row.rate_name,
        out_at: row.out_at,
        volume_cbm: domain::round3(row.volume_cbm),
        system_rent,
        settle_amount,
        diff: domain::round2(system_rent - settle_amount),
        fee_total: domain::round2(row.fee_total),
        fee_unpaid: domain::round2(row.fee_unpaid),
        received_amount,
        received_at: row.received_at,
        settled: received_amount + 0.0005 >= settle_amount,
        override_amount,
        override_reason: row.override_reason,
        override_by: row.override_by,
        override_at: row.override_at,
        status: row.status,
    }
}

async fn fetch_recon_line(state: &AppState, outbound_id: i64) -> Result<ReconLine, AppError> {
    let row = sqlx::query_as::<_, ReconLineRow>(&format!(
        "{RECON_LINE_SELECT} WHERE o.id = ?"
    ))
    .bind(outbound_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("出库单不存在".to_string()))?;
    Ok(build_recon_line(row))
}

pub async fn recon_lines(
    State(state): State<AppState>,
    Query(query): Query<ReconLineQuery>,
) -> Result<Json<ReconLineList>, AppError> {
    let month = query
        .month
        .unwrap_or_else(|| today().chars().take(7).collect::<String>());
    let end = month_end(&month)?;
    let start = format!("{month}-01");

    let rows = sqlx::query_as::<_, ReconLineRow>(&format!(
        "{RECON_LINE_SELECT} WHERE o.out_at >= ? AND o.out_at <= ? \
         AND o.customer_id = COALESCE(?, o.customer_id) ORDER BY o.out_at, o.id"
    ))
    .bind(&start)
    .bind(&end)
    .bind(query.customer_id)
    .fetch_all(&state.pool)
    .await?;

    let lines: Vec<ReconLine> = rows.into_iter().map(build_recon_line).collect();
    // 作废单保留在明细里用于追溯，但不计入任何汇总。
    let mut totals = ReconLineTotals {
        count: 0,
        volume_cbm: 0.0,
        system_rent: 0.0,
        settle_amount: 0.0,
        diff: 0.0,
        fee_total: 0.0,
        fee_unpaid: 0.0,
        received_amount: 0.0,
        unreceived: 0.0,
    };
    for line in lines.iter().filter(|line| line.status == "confirmed") {
        totals.count += 1;
        totals.volume_cbm += line.volume_cbm;
        totals.system_rent += line.system_rent;
        totals.settle_amount += line.settle_amount;
        totals.diff += line.diff;
        totals.fee_total += line.fee_total;
        totals.fee_unpaid += line.fee_unpaid;
        totals.received_amount += line.received_amount;
        totals.unreceived += (line.settle_amount - line.received_amount).max(0.0);
    }
    totals.volume_cbm = domain::round3(totals.volume_cbm);
    totals.system_rent = domain::round2(totals.system_rent);
    totals.settle_amount = domain::round2(totals.settle_amount);
    totals.diff = domain::round2(totals.diff);
    totals.fee_total = domain::round2(totals.fee_total);
    totals.fee_unpaid = domain::round2(totals.fee_unpaid);
    totals.received_amount = domain::round2(totals.received_amount);
    totals.unreceived = domain::round2(totals.unreceived);

    Ok(Json(ReconLineList {
        month,
        lines,
        totals,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettleOverrideRequest {
    /// 传金额表示设置一口价；传 null 表示恢复系统仓租。
    pub amount: Option<f64>,
    pub reason: Option<String>,
    pub client_request_id: Option<String>,
}

pub async fn set_settle_override(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(outbound_id): Path<i64>,
    Json(payload): Json<SettleOverrideRequest>,
) -> Result<Json<ReconLine>, AppError> {
    if let Some(existing) = idempotency::replay::<ReconLine>(
        &state,
        payload.client_request_id.as_deref(),
        "recon_settle",
    )
    .await?
    {
        return Ok(Json(existing));
    }
    let current = fetch_recon_line(&state, outbound_id).await?;
    if current.status == "void" {
        return Err(AppError::Conflict(
            "已作废的出库单不参与对账".to_string(),
        ));
    }
    let ts = now();
    match payload.amount {
        Some(amount) => {
            if !amount.is_finite() || amount < 0.0 {
                return Err(AppError::BadRequest("结算金额必须是非负数".to_string()));
            }
            let reason = super::require_text(
                payload.reason.as_deref().unwrap_or_default(),
                "调整原因",
                128,
            )?;
            sqlx::query(
                "UPDATE biz_outbound SET settle_override = ?, override_by = ?, \
                 override_reason = ?, override_at = ?, updated_at = ? WHERE id = ?",
            )
            .bind(domain::round2(amount))
            .bind(&user.username)
            .bind(&reason)
            .bind(&ts)
            .bind(&ts)
            .bind(outbound_id)
            .execute(&state.pool)
            .await?;
        }
        None => {
            // 恢复系统金额：清空覆盖与审计字段。
            sqlx::query(
                "UPDATE biz_outbound SET settle_override = NULL, override_by = '', \
                 override_reason = '', override_at = NULL, updated_at = ? WHERE id = ?",
            )
            .bind(&ts)
            .bind(outbound_id)
            .execute(&state.pool)
            .await?;
        }
    }
    let line = fetch_recon_line(&state, outbound_id).await?;
    idempotency::save(
        &state,
        payload.client_request_id.as_deref(),
        "recon_settle",
        &line,
    )
    .await?;
    Ok(Json(line))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptRequest {
    /// 不传时默认收清未收金额；可传较小金额做部分收款。
    pub amount: Option<f64>,
    pub client_request_id: Option<String>,
}

pub async fn add_receipt(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(outbound_id): Path<i64>,
    Json(payload): Json<ReceiptRequest>,
) -> Result<Json<ReconLine>, AppError> {
    if let Some(existing) = idempotency::replay::<ReconLine>(
        &state,
        payload.client_request_id.as_deref(),
        "recon_receipt",
    )
    .await?
    {
        return Ok(Json(existing));
    }
    let current = fetch_recon_line(&state, outbound_id).await?;
    if current.status == "void" {
        return Err(AppError::Conflict(
            "已作废的出库单不参与对账".to_string(),
        ));
    }
    let outstanding = domain::round2(current.settle_amount - current.received_amount);
    if outstanding <= 0.0 {
        return Err(AppError::Conflict("该出库单已收清".to_string()));
    }
    let amount = domain::round2(payload.amount.unwrap_or(outstanding));
    if !amount.is_finite() || amount <= 0.0 {
        return Err(AppError::BadRequest("收款金额必须大于 0".to_string()));
    }
    if amount - outstanding > 0.0005 {
        return Err(AppError::BadRequest(format!(
            "收款金额超过未收金额 {outstanding:.2} 元"
        )));
    }
    let ts = now();
    sqlx::query(
        "INSERT INTO biz_receipt (outbound_id, amount, paid_at, paid_by, created_at) \
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(outbound_id)
    .bind(amount)
    .bind(&ts)
    .bind(&user.username)
    .bind(&ts)
    .execute(&state.pool)
    .await?;
    let line = fetch_recon_line(&state, outbound_id).await?;
    idempotency::save(
        &state,
        payload.client_request_id.as_deref(),
        "recon_receipt",
        &line,
    )
    .await?;
    Ok(Json(line))
}

pub async fn reverse_receipt(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(outbound_id): Path<i64>,
) -> Result<Json<ReconLine>, AppError> {
    let current = fetch_recon_line(&state, outbound_id).await?;
    if current.status == "void" {
        return Err(AppError::Conflict(
            "已作废的出库单不参与对账".to_string(),
        ));
    }
    let ts = now();
    // 软撤销：保留收款记录，只记撤销时间与操作人。
    let affected = sqlx::query(
        "UPDATE biz_receipt SET reversed_at = ?, reversed_by = ? \
         WHERE outbound_id = ? AND reversed_at IS NULL",
    )
    .bind(&ts)
    .bind(&user.username)
    .bind(outbound_id)
    .execute(&state.pool)
    .await?
    .rows_affected();
    if affected == 0 {
        return Err(AppError::Conflict("该出库单没有可撤销的收款".to_string()));
    }
    Ok(Json(fetch_recon_line(&state, outbound_id).await?))
}

// ---------- 明细报表 ----------


#[derive(Debug, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ReportRow {
    #[sqlx(rename = "type")]
    #[serde(rename = "type")]
    pub kind: String,
    pub no: String,
    pub date: String,
    pub customer_id: i64,
    pub customer_name: String,
    pub product_id: i64,
    pub product_name: String,
    pub container_no: String,
    pub boxes: i64,
    pub volume_cbm: f64,
    pub weight_ton: f64,
    pub amount: f64,
    pub status: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportQuery {
    pub page: Option<i64>,
    pub page_size: Option<i64>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub customer_id: Option<i64>,
    pub product_id: Option<i64>,
    pub keyword: Option<String>,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub sort: Option<String>,
    pub order: Option<String>,
}

const REPORT_UNION: &str = "SELECT 'in' AS type, b.batch_no AS no, b.inbound_at AS date, \
     b.customer_id, c.name AS customer_name, b.product_id, p.name AS product_name, \
     b.container_no, b.boxes AS boxes, b.volume_cbm AS volume_cbm, b.weight_ton AS weight_ton, \
     0.0 AS amount, b.status AS status \
     FROM biz_batch b JOIN biz_customer c ON c.id = b.customer_id \
     JOIN biz_product p ON p.id = b.product_id \
     UNION ALL \
     SELECT 'out' AS type, o.out_no AS no, o.out_at AS date, o.customer_id, c.name AS customer_name, \
     o.product_id, p.name AS product_name, b.container_no, o.boxes, o.volume_cbm, o.weight_ton, \
     o.rent AS amount, o.status AS status \
     FROM biz_outbound o JOIN biz_batch b ON b.id = o.batch_id \
     JOIN biz_customer c ON c.id = o.customer_id \
     JOIN biz_product p ON p.id = o.product_id";

pub async fn report_detail(
    State(state): State<AppState>,
    Query(query): Query<ReportQuery>,
) -> Result<Json<Page<ReportRow>>, AppError> {
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let from = query.from.unwrap_or_else(|| "0000-01-01".to_string());
    let to = query.to.unwrap_or_else(|| "9999-12-31".to_string());
    let kind = query.kind.unwrap_or_default();
    if !matches!(kind.as_str(), "" | "in" | "out" | "all") {
        return Err(AppError::BadRequest("type 只能是 in、out 或 all".to_string()));
    }
    let kind = if kind == "all" { String::new() } else { kind };
    let sort = match query.sort.as_deref() {
        Some("no") => "no",
        Some("customerName") => "customer_name",
        Some("productName") => "product_name",
        Some("boxes") => "boxes",
        Some("volumeCbm") => "volume_cbm",
        Some("amount") => "amount",
        _ => "date",
    };
    let order = if query.order.as_deref() == Some("asc") {
        "ASC"
    } else {
        "DESC"
    };

    let filter = "WHERE (? = '' OR t.type = ?) \
                  AND t.customer_id = COALESCE(?, t.customer_id) \
                  AND t.product_id = COALESCE(?, t.product_id) \
                  AND t.date >= ? AND t.date <= ? \
                  AND (t.no LIKE ? OR t.container_no LIKE ? OR t.customer_name LIKE ? \
                       OR t.product_name LIKE ?)";
    let keyword = query
        .keyword
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| format!("%{value}%"))
        .unwrap_or_else(|| "%".to_string());

    let total: i64 = sqlx::query_scalar(&format!(
        "SELECT COUNT(*) FROM ({REPORT_UNION}) t {filter}"
    ))
    .bind(&kind)
    .bind(&kind)
    .bind(query.customer_id)
    .bind(query.product_id)
    .bind(&from)
    .bind(&to)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .fetch_one(&state.pool)
    .await?;

    let items = sqlx::query_as::<_, ReportRow>(&format!(
        "SELECT * FROM ({REPORT_UNION}) t {filter} ORDER BY t.{sort} {order}, t.no LIMIT ? OFFSET ?"
    ))
    .bind(&kind)
    .bind(&kind)
    .bind(query.customer_id)
    .bind(query.product_id)
    .bind(&from)
    .bind(&to)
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

// ---------- 结算单 ----------

#[derive(Debug, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct SettlementLine {
    pub out_no: String,
    pub out_at: String,
    pub batch_no: String,
    pub product_name: String,
    pub boxes: i64,
    pub volume_cbm: f64,
    pub weight_ton: f64,
    pub days: i64,
    pub charge_days: i64,
    pub rent: f64,
}

#[derive(Debug, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct SettlementFee {
    pub fee_no: String,
    pub fee_date: String,
    pub item: String,
    pub category: String,
    pub direction: String,
    pub supplier: String,
    pub amount: f64,
    pub paid: i64,
    pub paid_amount: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settlement {
    pub customer_id: i64,
    pub customer_name: String,
    pub month: String,
    pub rent_total: f64,
    pub fee_total: f64,
    pub payable_total: f64,
    pub total: f64,
    pub outbounds: Vec<SettlementLine>,
    pub fees: Vec<SettlementFee>,
}

pub async fn settlement(
    State(state): State<AppState>,
    Query(query): Query<SettlementQuery>,
) -> Result<Json<SettlementResponse>, AppError> {
    if let Some(outbound_id) = query.outbound_id {
        return Ok(Json(SettlementResponse::Bill(
            settlement_bill(&state, outbound_id).await?,
        )));
    }
    let customer_id = query
        .customer_id
        .ok_or_else(|| AppError::BadRequest("需传 customerId 或 outboundId".to_string()))?;
    let month = query
        .month
        .unwrap_or_else(|| today().chars().take(7).collect::<String>());
    let end = month_end(&month)?;
    let start = format!("{month}-01");

    let customer: Option<(i64, String)> =
        sqlx::query_as("SELECT id, name FROM biz_customer WHERE id = ?")
            .bind(customer_id)
            .fetch_optional(&state.pool)
            .await?;
    let (customer_id, customer_name) =
        customer.ok_or_else(|| AppError::NotFound("客户不存在".to_string()))?;

    let outbounds = sqlx::query_as::<_, SettlementLine>(
        "SELECT o.out_no, o.out_at, b.batch_no, p.name AS product_name, o.boxes, o.volume_cbm, \
         o.weight_ton, o.days, o.charge_days, o.rent \
         FROM biz_outbound o JOIN biz_batch b ON b.id = o.batch_id \
         JOIN biz_product p ON p.id = o.product_id \
         WHERE o.customer_id = ? AND o.status = 'confirmed' AND o.out_at >= ? AND o.out_at <= ? \
         ORDER BY o.out_at, o.id",
    )
    .bind(customer_id)
    .bind(&start)
    .bind(&end)
    .fetch_all(&state.pool)
    .await?;

    let fees = sqlx::query_as::<_, SettlementFee>(
        "SELECT fee_no, fee_date, item, category, direction, supplier, amount, paid, paid_amount \
         FROM biz_fee WHERE customer_id = ? AND fee_date >= ? AND fee_date <= ? \
         ORDER BY fee_date, id",
    )
    .bind(customer_id)
    .bind(&start)
    .bind(&end)
    .fetch_all(&state.pool)
    .await?;

    let rent_total = domain::round2(outbounds.iter().map(|line| line.rent).sum());
    let fee_total = domain::round2(
        fees.iter()
            .filter(|fee| fee.direction == "receivable")
            .map(|fee| fee.amount)
            .sum(),
    );
    let payable_total = domain::round2(
        fees.iter()
            .filter(|fee| fee.direction == "payable")
            .map(|fee| fee.amount)
            .sum(),
    );

    Ok(Json(SettlementResponse::Month(Settlement {
        customer_id,
        customer_name,
        month,
        rent_total,
        fee_total,
        payable_total,
        total: domain::round2(rent_total + fee_total),
        outbounds,
        fees,
    })))
}

/// 按客户 + 月份，或单张出库单，返回不同结构，前端按字段区分。
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum SettlementResponse {
    Month(Settlement),
    Bill(SettlementBill),
}

/// 单张出库单的账单预览：仓租明细 + 本单杂费 + 合计。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettlementBill {
    pub outbound_id: i64,
    pub out_no: String,
    pub out_at: String,
    pub status: String,
    pub customer_id: i64,
    pub customer_name: String,
    pub customer_alias: String,
    pub warehouse_code: String,
    pub warehouse_name: String,
    pub product_name: String,
    pub container_no: String,
    pub mark_no: String,
    pub boxes: i64,
    pub volume_cbm: f64,
    pub weight_ton: f64,
    pub days: i64,
    pub charge_days: i64,
    pub billing_unit: String,
    pub rate_name: String,
    pub unit_price: f64,
    pub free_days: i64,
    pub system_rent: f64,
    pub settle_amount: f64,
    pub diff: f64,
    pub override_reason: String,
    pub override_by: String,
    pub override_at: Option<String>,
    pub fees: Vec<SettlementFee>,
    pub fee_total: f64,
    pub fee_unpaid: f64,
    pub payable_total: f64,
    /// 应收合计 = 结算金额 + 应收杂费。
    pub total: f64,
    pub received_amount: f64,
    pub unreceived: f64,
}

#[derive(Debug, FromRow)]
struct BillRow {
    outbound_id: i64,
    out_no: String,
    out_at: String,
    status: String,
    customer_id: i64,
    customer_name: String,
    customer_alias: String,
    warehouse_code: String,
    warehouse_name: String,
    product_name: String,
    container_no: String,
    mark_no: String,
    boxes: i64,
    volume_cbm: f64,
    weight_ton: f64,
    days: i64,
    free_days: i64,
    unit_price: f64,
    billing_unit: String,
    rate_name: String,
    settle_override: Option<f64>,
    override_reason: String,
    override_by: String,
    override_at: Option<String>,
}

async fn settlement_bill(state: &AppState, outbound_id: i64) -> Result<SettlementBill, AppError> {
    let row = sqlx::query_as::<_, BillRow>(
        "SELECT o.id AS outbound_id, o.out_no, o.out_at, o.status, o.customer_id, \
         c.name AS customer_name, c.alias AS customer_alias, w.code AS warehouse_code, \
         w.name AS warehouse_name, p.name AS product_name, b.container_no, b.mark_no, \
         o.boxes, CAST(o.volume_cbm AS REAL) AS volume_cbm, \
         CAST(o.weight_ton AS REAL) AS weight_ton, o.days, b.free_days, \
         CAST(b.unit_price AS REAL) AS unit_price, b.billing_unit, \
         COALESCE(r.name, '') AS rate_name, CAST(o.settle_override AS REAL) AS settle_override, \
         o.override_reason, o.override_by, o.override_at \
         FROM biz_outbound o JOIN biz_batch b ON b.id = o.batch_id \
         JOIN biz_customer c ON c.id = o.customer_id \
         JOIN biz_warehouse w ON w.id = o.warehouse_id \
         JOIN biz_product p ON p.id = o.product_id \
         LEFT JOIN biz_customer_rate r ON r.id = b.rate_id \
         WHERE o.id = ?",
    )
    .bind(outbound_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("出库单不存在".to_string()))?;

    let fees = sqlx::query_as::<_, SettlementFee>(
        "SELECT fee_no, fee_date, item, category, direction, supplier, amount, paid, paid_amount \
         FROM biz_fee WHERE outbound_id = ? ORDER BY fee_date, id",
    )
    .bind(outbound_id)
    .fetch_all(&state.pool)
    .await?;

    let received_amount: f64 = sqlx::query_scalar(
        "SELECT CAST(COALESCE(SUM(amount), 0.0) AS REAL) FROM biz_receipt \
         WHERE outbound_id = ? AND reversed_at IS NULL",
    )
    .bind(outbound_id)
    .fetch_one(&state.pool)
    .await?;

    let charge_days = domain::charge_days(row.days, row.free_days);
    let basis = if row.billing_unit == "ton_day" {
        row.weight_ton
    } else {
        row.volume_cbm
    };
    let system_rent = domain::rent(charge_days, basis, row.unit_price);
    let settle_amount = domain::round2(row.settle_override.unwrap_or(system_rent));
    let fee_total = domain::round2(
        fees.iter()
            .filter(|fee| fee.direction == "receivable")
            .map(|fee| fee.amount)
            .sum(),
    );
    let fee_unpaid = domain::round2(
        fees.iter()
            .filter(|fee| fee.direction == "receivable" && fee.amount > fee.paid_amount)
            .map(|fee| fee.amount - fee.paid_amount)
            .sum(),
    );
    let payable_total = domain::round2(
        fees.iter()
            .filter(|fee| fee.direction == "payable")
            .map(|fee| fee.amount)
            .sum(),
    );
    let total = domain::round2(settle_amount + fee_total);
    let received_amount = domain::round2(received_amount);

    Ok(SettlementBill {
        outbound_id: row.outbound_id,
        out_no: row.out_no,
        out_at: row.out_at,
        status: row.status,
        customer_id: row.customer_id,
        customer_name: row.customer_name,
        customer_alias: row.customer_alias,
        warehouse_code: row.warehouse_code,
        warehouse_name: row.warehouse_name,
        product_name: row.product_name,
        container_no: row.container_no,
        mark_no: row.mark_no,
        boxes: row.boxes,
        volume_cbm: domain::round3(row.volume_cbm),
        weight_ton: domain::round3(row.weight_ton),
        days: row.days,
        charge_days,
        billing_unit: row.billing_unit,
        rate_name: row.rate_name,
        unit_price: row.unit_price,
        free_days: row.free_days,
        system_rent,
        settle_amount,
        diff: domain::round2(system_rent - settle_amount),
        override_reason: row.override_reason,
        override_by: row.override_by,
        override_at: row.override_at,
        fees,
        fee_total,
        fee_unpaid,
        payable_total,
        total,
        received_amount,
        unreceived: domain::round2((total - received_amount).max(0.0)),
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettlementQuery {
    /// 按客户 + 月份出结算单。
    pub customer_id: Option<i64>,
    #[serde(default)]
    pub month: Option<String>,
    /// 按单张出库单出账单预览。
    pub outbound_id: Option<i64>,
}
