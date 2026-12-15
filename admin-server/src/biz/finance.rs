//! 对账、杂费、结算单与明细报表。

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use super::{month_end, next_doc_no, now, optional_text, parse_date, today, Page};
use crate::app::AppState;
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
    pub fee_date: String,
    pub ref_no: String,
    pub note: String,
    pub created_at: String,
    pub settle_ref: Option<String>,
    pub settle_date: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeeQuery {
    pub page: Option<i64>,
    pub page_size: Option<i64>,
    pub customer_id: Option<i64>,
    pub month: Option<String>,
    pub paid: Option<i64>,
    pub keyword: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateFeeRequest {
    pub customer_id: i64,
    pub category: String,
    pub item: String,
    pub amount: f64,
    pub fee_date: String,
    pub note: Option<String>,
    pub client_request_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateFeeRequest {
    pub item: Option<String>,
    pub amount: Option<f64>,
    pub paid: Option<bool>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AdjustFeeRequest {
    pub amount: f64,
    pub reason: String,
}

const FEE_SELECT: &str = "SELECT f.id, f.fee_no, f.customer_id, c.name AS customer_name, \
     f.category, f.item, f.amount, f.paid, f.fee_date, f.ref_no, f.note, f.created_at, \
     f.settle_ref, f.settle_date FROM biz_fee f JOIN biz_customer c ON c.id = f.customer_id";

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
                  AND (f.fee_no LIKE ? OR f.item LIKE ? OR f.note LIKE ?)";
    let total: i64 = sqlx::query_scalar(&format!("SELECT COUNT(*) FROM biz_fee f {filter}"))
        .bind(query.customer_id)
        .bind(&month)
        .bind(&month)
        .bind(query.paid)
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
    let fee_date = parse_date(&payload.fee_date, "费用日期")?;
    let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM biz_customer WHERE id = ?")
        .bind(payload.customer_id)
        .fetch_optional(&state.pool)
        .await?;
    if exists.is_none() {
        return Err(AppError::NotFound("客户不存在".to_string()));
    }
    let date_text = fee_date.format("%Y-%m-%d").to_string();
    let fee_no = next_doc_no(&state.pool, "biz_fee", "fee_no", "FY", &date_text).await?;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO biz_fee (fee_no, customer_id, category, item, amount, paid, fee_date, \
         ref_no, note, created_at) VALUES (?, ?, ?, ?, ?, 0, ?, '', ?, ?) RETURNING id",
    )
    .bind(&fee_no)
    .bind(payload.customer_id)
    .bind(&payload.category)
    .bind(super::require_text(&payload.item, "费用项目", 64)?)
    .bind(domain::round2(payload.amount))
    .bind(&date_text)
    .bind(optional_text(payload.note, 128)?)
    .bind(now())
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
    let paid = match payload.paid {
        Some(true) => 1,
        Some(false) => 0,
        None => current.paid,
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
        "UPDATE biz_fee SET item = ?, amount = ?, note = ?, paid = ?, settle_date = ?, \
         settle_ref = ? WHERE id = ?",
    )
    .bind(item)
    .bind(amount)
    .bind(note)
    .bind(paid)
    .bind(settle_date)
    .bind(settle_ref)
    .bind(id)
    .execute(&state.pool)
    .await?;
    Ok(Json(fetch_fee(&state, id).await?))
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
    sqlx::query(
        "UPDATE biz_fee SET amount = ?, note = CASE WHEN note = '' THEN ? ELSE note || ' | ' || ? END \
         WHERE id = ?",
    )
    .bind(domain::round2(payload.amount))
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

    let fee_rows: Vec<(i64, f64, f64)> = sqlx::query_as(
        "SELECT customer_id, CAST(COALESCE(SUM(amount), 0.0) AS REAL), \
         CAST(COALESCE(SUM(CASE WHEN paid = 0 THEN amount ELSE 0.0 END), 0.0) AS REAL) \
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
        let (fee_total, fee_unpaid) = fee_rows
            .iter()
            .find(|row| row.0 == customer_id)
            .map(|row| (row.1, row.2))
            .unwrap_or((0.0, 0.0));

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
                  AND t.date >= ? AND t.date <= ?";

    let total: i64 = sqlx::query_scalar(&format!(
        "SELECT COUNT(*) FROM ({REPORT_UNION}) t {filter}"
    ))
    .bind(&kind)
    .bind(&kind)
    .bind(query.customer_id)
    .bind(query.product_id)
    .bind(&from)
    .bind(&to)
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
    pub amount: f64,
    pub paid: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settlement {
    pub customer_id: i64,
    pub customer_name: String,
    pub month: String,
    pub rent_total: f64,
    pub fee_total: f64,
    pub total: f64,
    pub outbounds: Vec<SettlementLine>,
    pub fees: Vec<SettlementFee>,
}

pub async fn settlement(
    State(state): State<AppState>,
    Query(query): Query<SettlementQuery>,
) -> Result<Json<Settlement>, AppError> {
    let month = query
        .month
        .unwrap_or_else(|| today().chars().take(7).collect::<String>());
    let end = month_end(&month)?;
    let start = format!("{month}-01");

    let customer: Option<(i64, String)> =
        sqlx::query_as("SELECT id, name FROM biz_customer WHERE id = ?")
            .bind(query.customer_id)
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
        "SELECT fee_no, fee_date, item, category, amount, paid FROM biz_fee \
         WHERE customer_id = ? AND fee_date >= ? AND fee_date <= ? ORDER BY fee_date, id",
    )
    .bind(customer_id)
    .bind(&start)
    .bind(&end)
    .fetch_all(&state.pool)
    .await?;

    let rent_total = domain::round2(outbounds.iter().map(|line| line.rent).sum());
    let fee_total = domain::round2(fees.iter().map(|fee| fee.amount).sum());

    Ok(Json(Settlement {
        customer_id,
        customer_name,
        month,
        rent_total,
        fee_total,
        total: domain::round2(rent_total + fee_total),
        outbounds,
        fees,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettlementQuery {
    pub customer_id: i64,
    #[serde(default)]
    pub month: Option<String>,
}
