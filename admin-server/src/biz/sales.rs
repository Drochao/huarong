//! 业务员档案与唛头档案。唛头通过短码快照关联批次，修改不回写历史单据。

use std::collections::HashMap;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use super::{now, optional_text, require_text, today, Page};
use crate::app::AppState;
use crate::domain;
use crate::error::AppError;
use crate::idempotency;

// ---------- 业务员 ----------

#[derive(Debug, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Salesperson {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub phone: String,
    pub status: String,
    pub note: String,
    pub created_at: String,
    pub updated_at: String,
    pub mark_count: i64,
    pub stock_batches: i64,
    pub stock_cbm: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SalespersonQuery {
    pub page: Option<i64>,
    pub page_size: Option<i64>,
    pub keyword: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSalespersonRequest {
    pub name: String,
    pub phone: Option<String>,
    pub note: Option<String>,
    pub status: Option<String>,
    pub client_request_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSalespersonRequest {
    pub name: Option<String>,
    pub phone: Option<String>,
    pub note: Option<String>,
    pub status: Option<String>,
}

const SALESPERSON_SELECT: &str = "SELECT sp.id, sp.code, sp.name, sp.phone, sp.status, sp.note, \
     sp.created_at, sp.updated_at, \
     (SELECT COUNT(*) FROM biz_mark m WHERE m.salesperson_id = sp.id) AS mark_count, \
     (SELECT COUNT(*) FROM biz_batch b WHERE b.salesperson_id = sp.id \
        AND b.status = 'confirmed' AND b.remaining_boxes > 0) AS stock_batches, \
     CAST((SELECT COALESCE(SUM(b.remaining_cbm), 0.0) FROM biz_batch b \
        WHERE b.salesperson_id = sp.id AND b.status = 'confirmed' AND b.remaining_boxes > 0) AS REAL) AS stock_cbm \
     FROM biz_salesperson sp";

pub async fn list_salespersons(
    State(state): State<AppState>,
    Query(query): Query<SalespersonQuery>,
) -> Result<Json<Page<Salesperson>>, AppError> {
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
    let filter = "WHERE (sp.code LIKE ? OR sp.name LIKE ? OR sp.phone LIKE ?) \
                  AND (? = '' OR sp.status = ?)";
    let total: i64 = sqlx::query_scalar(&format!(
        "SELECT COUNT(*) FROM biz_salesperson sp {filter}"
    ))
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&status)
    .bind(&status)
    .fetch_one(&state.pool)
    .await?;
    let items = sqlx::query_as::<_, Salesperson>(&format!(
        "{SALESPERSON_SELECT} {filter} ORDER BY sp.id DESC LIMIT ? OFFSET ?"
    ))
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&status)
    .bind(&status)
    .bind(page_size)
    .bind((page - 1) * page_size)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(Page::new(items, total, page, page_size)))
}

pub async fn create_salesperson(
    State(state): State<AppState>,
    Json(payload): Json<CreateSalespersonRequest>,
) -> Result<(StatusCode, Json<Salesperson>), AppError> {
    if let Some(existing) = idempotency::replay::<Salesperson>(
        &state,
        payload.client_request_id.as_deref(),
        "salesperson",
    )
    .await?
    {
        return Ok((StatusCode::CREATED, Json(existing)));
    }
    let name = require_text(&payload.name, "业务员姓名", 32)?;
    let phone = optional_text(payload.phone, 32)?;
    let note = optional_text(payload.note, 128)?;
    let status = match payload.status.as_deref() {
        None | Some("active") => "active",
        Some("disabled") => "disabled",
        Some(_) => return Err(AppError::BadRequest("状态只能是 active 或 disabled".to_string())),
    };
    let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM biz_salesperson WHERE name = ?")
        .bind(&name)
        .fetch_optional(&state.pool)
        .await?;
    if exists.is_some() {
        return Err(AppError::Conflict("业务员姓名已存在".to_string()));
    }
    let ts = now();
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO biz_salesperson (code, name, phone, status, note, created_at, updated_at) \
         VALUES (lower(hex(randomblob(8))), ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(&name)
    .bind(&phone)
    .bind(status)
    .bind(&note)
    .bind(&ts)
    .bind(&ts)
    .fetch_one(&state.pool)
    .await?;
    sqlx::query("UPDATE biz_salesperson SET code = printf('SP%04d', id) WHERE id = ?")
        .bind(id)
        .execute(&state.pool)
        .await?;
    let created = fetch_salesperson(&state, id).await?;
    idempotency::save(
        &state,
        payload.client_request_id.as_deref(),
        "salesperson",
        &created,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update_salesperson(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<UpdateSalespersonRequest>,
) -> Result<Json<Salesperson>, AppError> {
    let current = fetch_salesperson(&state, id).await?;
    let name = match payload.name {
        Some(value) => require_text(&value, "业务员姓名", 32)?,
        None => current.name.clone(),
    };
    let phone = match payload.phone {
        Some(value) => optional_text(Some(value), 32)?,
        None => current.phone.clone(),
    };
    let note = match payload.note {
        Some(value) => optional_text(Some(value), 128)?,
        None => current.note.clone(),
    };
    let status = match payload.status {
        Some(value) if matches!(value.as_str(), "active" | "disabled") => value,
        Some(_) => return Err(AppError::BadRequest("状态只能是 active 或 disabled".to_string())),
        None => current.status.clone(),
    };
    if name != current.name {
        let exists: Option<i64> =
            sqlx::query_scalar("SELECT id FROM biz_salesperson WHERE name = ? AND id <> ?")
                .bind(&name)
                .bind(id)
                .fetch_optional(&state.pool)
                .await?;
        if exists.is_some() {
            return Err(AppError::Conflict("业务员姓名已存在".to_string()));
        }
    }
    sqlx::query(
        "UPDATE biz_salesperson SET name = ?, phone = ?, status = ?, note = ?, updated_at = ? \
         WHERE id = ?",
    )
    .bind(&name)
    .bind(&phone)
    .bind(&status)
    .bind(&note)
    .bind(now())
    .bind(id)
    .execute(&state.pool)
    .await?;
    Ok(Json(fetch_salesperson(&state, id).await?))
}

async fn fetch_salesperson(state: &AppState, id: i64) -> Result<Salesperson, AppError> {
    sqlx::query_as::<_, Salesperson>(&format!("{SALESPERSON_SELECT} WHERE sp.id = ?"))
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound("业务员不存在".to_string()))
}

// ---------- 唛头 ----------

#[derive(Debug, FromRow)]
struct MarkBase {
    id: i64,
    short_code: String,
    customer_id: i64,
    customer_name: String,
    salesperson_id: Option<i64>,
    salesperson_name: Option<String>,
    mark_text: String,
    usage_note: String,
    container_no: String,
    status: String,
    created_at: String,
    updated_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mark {
    pub id: i64,
    pub short_code: String,
    pub customer_id: i64,
    pub customer_name: String,
    pub salesperson_id: Option<i64>,
    pub salesperson_name: Option<String>,
    pub mark_text: String,
    pub usage_note: String,
    pub container_no: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
    pub batch_count: i64,
    pub stock_boxes: i64,
    pub stock_cbm: f64,
    pub estimated_rent: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkQuery {
    pub page: Option<i64>,
    pub page_size: Option<i64>,
    pub customer_id: Option<i64>,
    pub salesperson_id: Option<i64>,
    pub status: Option<String>,
    pub keyword: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateMarkRequest {
    pub short_code: String,
    pub customer_id: i64,
    pub salesperson_id: Option<i64>,
    pub mark_text: String,
    pub usage_note: Option<String>,
    pub container_no: Option<String>,
    pub status: Option<String>,
    pub client_request_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMarkRequest {
    pub short_code: Option<String>,
    pub customer_id: Option<i64>,
    pub salesperson_id: Option<i64>,
    pub mark_text: Option<String>,
    pub usage_note: Option<String>,
    pub container_no: Option<String>,
    pub status: Option<String>,
}

const MARK_SELECT: &str = "SELECT m.id, m.short_code, m.customer_id, c.name AS customer_name, \
     m.salesperson_id, sp.name AS salesperson_name, m.mark_text, m.usage_note, m.container_no, \
     m.status, m.created_at, m.updated_at \
     FROM biz_mark m JOIN biz_customer c ON c.id = m.customer_id \
     LEFT JOIN biz_salesperson sp ON sp.id = m.salesperson_id";

#[derive(Debug, FromRow)]
struct MarkBatchRow {
    mark_id: i64,
    inbound_at: String,
    free_days: i64,
    billing_unit: String,
    unit_price: f64,
    remaining_boxes: i64,
    remaining_cbm: f64,
    remaining_weight_ton: f64,
}

#[derive(Default, Clone, Copy)]
struct MarkStat {
    batches: i64,
    boxes: i64,
    cbm: f64,
    rent: f64,
}

pub async fn list_marks(
    State(state): State<AppState>,
    Query(query): Query<MarkQuery>,
) -> Result<Json<Page<Mark>>, AppError> {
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
    let filter = "WHERE (m.customer_id = ? OR ? IS NULL) \
                  AND (m.salesperson_id = ? OR ? IS NULL) \
                  AND (? = '' OR m.status = ?) \
                  AND (m.short_code LIKE ? OR m.mark_text LIKE ? OR m.container_no LIKE ? \
                       OR m.usage_note LIKE ? OR c.name LIKE ?)";
    let total: i64 = sqlx::query_scalar(&format!(
        "SELECT COUNT(*) FROM biz_mark m JOIN biz_customer c ON c.id = m.customer_id {filter}"
    ))
    .bind(query.customer_id)
    .bind(query.customer_id)
    .bind(query.salesperson_id)
    .bind(query.salesperson_id)
    .bind(&status)
    .bind(&status)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .fetch_one(&state.pool)
    .await?;
    let bases = sqlx::query_as::<_, MarkBase>(&format!(
        "{MARK_SELECT} {filter} ORDER BY m.id DESC LIMIT ? OFFSET ?"
    ))
    .bind(query.customer_id)
    .bind(query.customer_id)
    .bind(query.salesperson_id)
    .bind(query.salesperson_id)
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

    let stats = mark_stats(&state, bases.iter().map(|item| item.id).collect()).await?;
    let items = bases
        .into_iter()
        .map(|base| {
            let stat = stats.get(&base.id).copied().unwrap_or_default();
            to_mark(base, stat)
        })
        .collect();
    Ok(Json(Page::new(items, total, page, page_size)))
}

pub async fn create_mark(
    State(state): State<AppState>,
    Json(payload): Json<CreateMarkRequest>,
) -> Result<(StatusCode, Json<Mark>), AppError> {
    if let Some(existing) =
        idempotency::replay::<Mark>(&state, payload.client_request_id.as_deref(), "mark").await?
    {
        return Ok((StatusCode::CREATED, Json(existing)));
    }
    let short_code = validate_short_code(&payload.short_code)?;
    let mark_text = require_text(&payload.mark_text, "唛头原文", 500)?;
    let usage_note = optional_text(payload.usage_note, 64)?;
    let container_no = optional_text(payload.container_no, 64)?;
    let status = match payload.status.as_deref() {
        None | Some("active") => "active",
        Some("disabled") => "disabled",
        Some(_) => return Err(AppError::BadRequest("状态只能是 active 或 disabled".to_string())),
    };
    ensure_customer(&state, payload.customer_id).await?;
    if let Some(salesperson_id) = payload.salesperson_id {
        ensure_active_salesperson(&state, salesperson_id).await?;
    }
    let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM biz_mark WHERE short_code = ?")
        .bind(&short_code)
        .fetch_optional(&state.pool)
        .await?;
    if exists.is_some() {
        return Err(AppError::Conflict("唛头短码已存在".to_string()));
    }
    let ts = now();
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO biz_mark (short_code, customer_id, salesperson_id, mark_text, usage_note, \
         container_no, status, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(&short_code)
    .bind(payload.customer_id)
    .bind(payload.salesperson_id)
    .bind(&mark_text)
    .bind(&usage_note)
    .bind(&container_no)
    .bind(status)
    .bind(&ts)
    .bind(&ts)
    .fetch_one(&state.pool)
    .await?;
    let created = fetch_mark(&state, id).await?;
    idempotency::save(&state, payload.client_request_id.as_deref(), "mark", &created).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update_mark(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<UpdateMarkRequest>,
) -> Result<Json<Mark>, AppError> {
    let current = fetch_mark(&state, id).await?;
    let short_code = match payload.short_code {
        Some(value) => validate_short_code(&value)?,
        None => current.short_code.clone(),
    };
    let customer_id = payload.customer_id.unwrap_or(current.customer_id);
    if customer_id != current.customer_id {
        ensure_customer(&state, customer_id).await?;
    }
    // 0 表示清空业务员，None 表示保持不变。
    let salesperson_id = match payload.salesperson_id {
        Some(0) => None,
        Some(value) => {
            ensure_active_salesperson(&state, value).await?;
            Some(value)
        }
        None => current.salesperson_id,
    };
    let mark_text = match payload.mark_text {
        Some(value) => require_text(&value, "唛头原文", 500)?,
        None => current.mark_text.clone(),
    };
    let usage_note = match payload.usage_note {
        Some(value) => optional_text(Some(value), 64)?,
        None => current.usage_note.clone(),
    };
    let container_no = match payload.container_no {
        Some(value) => optional_text(Some(value), 64)?,
        None => current.container_no.clone(),
    };
    let status = match payload.status {
        Some(value) if matches!(value.as_str(), "active" | "disabled") => value,
        Some(_) => return Err(AppError::BadRequest("状态只能是 active 或 disabled".to_string())),
        None => current.status.clone(),
    };
    if short_code != current.short_code {
        let exists: Option<i64> =
            sqlx::query_scalar("SELECT id FROM biz_mark WHERE short_code = ? AND id <> ?")
                .bind(&short_code)
                .bind(id)
                .fetch_optional(&state.pool)
                .await?;
        if exists.is_some() {
            return Err(AppError::Conflict("唛头短码已存在".to_string()));
        }
    }
    sqlx::query(
        "UPDATE biz_mark SET short_code = ?, customer_id = ?, salesperson_id = ?, mark_text = ?, \
         usage_note = ?, container_no = ?, status = ?, updated_at = ? WHERE id = ?",
    )
    .bind(&short_code)
    .bind(customer_id)
    .bind(salesperson_id)
    .bind(&mark_text)
    .bind(&usage_note)
    .bind(&container_no)
    .bind(&status)
    .bind(now())
    .bind(id)
    .execute(&state.pool)
    .await?;
    Ok(Json(fetch_mark(&state, id).await?))
}

async fn fetch_mark(state: &AppState, id: i64) -> Result<Mark, AppError> {
    let base = sqlx::query_as::<_, MarkBase>(&format!("{MARK_SELECT} WHERE m.id = ?"))
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound("唛头不存在".to_string()))?;
    let stats = mark_stats(state, vec![id]).await?;
    Ok(to_mark(base, stats.get(&id).copied().unwrap_or_default()))
}

async fn mark_stats(
    state: &AppState,
    ids: Vec<i64>,
) -> Result<HashMap<i64, MarkStat>, AppError> {
    let mut stats: HashMap<i64, MarkStat> = HashMap::new();
    if ids.is_empty() {
        return Ok(stats);
    }
    let placeholders = ids.iter().map(|_| "?").collect::<Vec<_>>().join(",");
    let sql = format!(
        "SELECT mark_id, inbound_at, free_days, billing_unit, unit_price, remaining_boxes, \
         remaining_cbm, remaining_weight_ton FROM biz_batch \
         WHERE mark_id IN ({placeholders}) AND status = 'confirmed' AND remaining_boxes > 0"
    );
    let mut query = sqlx::query_as::<_, MarkBatchRow>(&sql);
    for id in &ids {
        query = query.bind(id);
    }
    let rows = query.fetch_all(&state.pool).await?;
    let today = NaiveDate::parse_from_str(&today(), "%Y-%m-%d")
        .map_err(|_| AppError::BadRequest("系统日期异常".to_string()))?;
    for row in rows {
        let entry = stats.entry(row.mark_id).or_default();
        entry.batches += 1;
        entry.boxes += row.remaining_boxes;
        entry.cbm += row.remaining_cbm;
        if let Ok(in_date) = NaiveDate::parse_from_str(&row.inbound_at, "%Y-%m-%d") {
            let days = domain::days_between(today, in_date);
            let charge = domain::charge_days(days, row.free_days);
            let basis = if row.billing_unit == "ton_day" {
                row.remaining_weight_ton
            } else {
                row.remaining_cbm
            };
            entry.rent += domain::rent(charge, basis, row.unit_price);
        }
    }
    for stat in stats.values_mut() {
        stat.cbm = domain::round3(stat.cbm);
        stat.rent = domain::round2(stat.rent);
    }
    Ok(stats)
}

fn to_mark(base: MarkBase, stat: MarkStat) -> Mark {
    Mark {
        id: base.id,
        short_code: base.short_code,
        customer_id: base.customer_id,
        customer_name: base.customer_name,
        salesperson_id: base.salesperson_id,
        salesperson_name: base.salesperson_name,
        mark_text: base.mark_text,
        usage_note: base.usage_note,
        container_no: base.container_no,
        status: base.status,
        created_at: base.created_at,
        updated_at: base.updated_at,
        batch_count: stat.batches,
        stock_boxes: stat.boxes,
        stock_cbm: stat.cbm,
        estimated_rent: stat.rent,
    }
}

fn validate_short_code(value: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > 32 {
        return Err(AppError::BadRequest("唛头短码长度需在 1-32 位之间".to_string()));
    }
    let (prefix, seq) = value
        .rsplit_once('-')
        .ok_or_else(|| AppError::BadRequest("唛头短码格式为「客户缩写-两位序号」".to_string()))?;
    if prefix.is_empty() || !prefix.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(AppError::BadRequest(
            "唛头短码前缀只能包含字母或数字".to_string(),
        ));
    }
    if seq.len() != 2 || !seq.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::BadRequest(
            "唛头短码序号必须为两位数字，如 AG-04".to_string(),
        ));
    }
    Ok(value.to_string())
}

async fn ensure_customer(state: &AppState, customer_id: i64) -> Result<(), AppError> {
    let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM biz_customer WHERE id = ?")
        .bind(customer_id)
        .fetch_optional(&state.pool)
        .await?;
    if exists.is_none() {
        return Err(AppError::NotFound("客户不存在".to_string()));
    }
    Ok(())
}

async fn ensure_active_salesperson(state: &AppState, id: i64) -> Result<(), AppError> {
    let status: Option<String> =
        sqlx::query_scalar("SELECT status FROM biz_salesperson WHERE id = ?")
            .bind(id)
            .fetch_optional(&state.pool)
            .await?;
    match status.as_deref() {
        Some("active") => Ok(()),
        Some(_) => Err(AppError::BadRequest("业务员已停用".to_string())),
        None => Err(AppError::NotFound("业务员不存在".to_string())),
    }
}
