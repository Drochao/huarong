//! 库存查询与盘点。

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use super::{next_doc_no, now, optional_text, today, Page};
use crate::app::AppState;
use crate::domain;
use crate::error::AppError;
use crate::idempotency;

#[derive(Debug, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct StockRow {
    pub id: i64,
    pub batch_no: String,
    pub customer_id: i64,
    pub customer_name: String,
    pub product_id: i64,
    pub product_name: String,
    pub warehouse_id: i64,
    pub warehouse_code: String,
    /// 主库位；为空表示库位待定。
    pub slot_id: Option<i64>,
    pub slot_code: String,
    /// 全部库位（含「待定」），多库位用「+」拼接。
    pub slot_codes: String,
    pub slot_pending: i64,
    pub container_no: String,
    pub mark_no: String,
    pub mark_id: Option<i64>,
    pub salesperson_id: Option<i64>,
    pub salesperson_name: Option<String>,
    pub remaining_boxes: i64,
    pub remaining_cbm: f64,
    pub remaining_weight_ton: f64,
    pub unit_price: f64,
    pub free_days: i64,
    pub billing_unit: String,
    pub inbound_at: String,
}

#[derive(Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StockSummary {
    pub total_boxes: i64,
    pub total_cbm: f64,
    pub total_weight_ton: f64,
    pub batches: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockResponse {
    pub items: Vec<StockRow>,
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
    pub summary: StockSummary,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StockQuery {
    pub page: Option<i64>,
    pub page_size: Option<i64>,
    pub customer_id: Option<i64>,
    pub product_id: Option<i64>,
    pub slot_id: Option<i64>,
    pub warehouse_id: Option<i64>,
    pub mark_id: Option<i64>,
    pub salesperson_id: Option<i64>,
    pub keyword: Option<String>,
}

const STOCK_FILTER: &str = "WHERE b.status = 'confirmed' AND b.remaining_boxes > 0 \
     AND b.customer_id = COALESCE(?, b.customer_id) \
     AND b.product_id = COALESCE(?, b.product_id) \
     AND (? IS NULL OR EXISTS (SELECT 1 FROM biz_batch_slot bs WHERE bs.batch_id = b.id \
          AND bs.slot_id = ? AND bs.remaining_boxes > 0)) \
     AND b.warehouse_id = COALESCE(?, b.warehouse_id) \
     AND (b.mark_id = ? OR ? IS NULL) \
     AND (b.salesperson_id = ? OR ? IS NULL) \
     AND (b.container_no LIKE ? OR b.batch_no LIKE ? OR b.mark_no LIKE ? OR c.name LIKE ? OR p.name LIKE ?)";

pub async fn list_stock(
    State(state): State<AppState>,
    Query(query): Query<StockQuery>,
) -> Result<Json<StockResponse>, AppError> {
    let page = query.page.unwrap_or(1).max(1);
    // 不传分页参数时返回全部（App 首页/出库列表依赖全量），传了才按页截断。
    let unpaged = query.page.is_none() && query.page_size.is_none();
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let keyword = query
        .keyword
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| format!("%{value}%"))
        .unwrap_or_else(|| "%".to_string());

    let total: i64 = sqlx::query_scalar(&format!(
        "SELECT COUNT(*) FROM biz_batch b \
         JOIN biz_customer c ON c.id = b.customer_id \
         JOIN biz_product p ON p.id = b.product_id {STOCK_FILTER}"
    ))
    .bind(query.customer_id)
    .bind(query.product_id)
    .bind(query.slot_id)
    .bind(query.slot_id)
    .bind(query.warehouse_id)
    .bind(query.mark_id)
    .bind(query.mark_id)
    .bind(query.salesperson_id)
    .bind(query.salesperson_id)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .fetch_one(&state.pool)
    .await?;

    let limit = if unpaged { -1 } else { page_size };
    let offset = if unpaged { 0 } else { (page - 1) * page_size };
    let items = sqlx::query_as::<_, StockRow>(&format!(
        "SELECT b.id, b.batch_no, b.customer_id, c.name AS customer_name, b.product_id, \
         p.name AS product_name, b.warehouse_id, w.code AS warehouse_code, b.slot_id, \
         COALESCE(s.code, '') AS slot_code, \
         COALESCE((SELECT GROUP_CONCAT(COALESCE(ss.code, '待定'), '+') FROM biz_batch_slot bs \
            LEFT JOIN biz_slot ss ON ss.id = bs.slot_id WHERE bs.batch_id = b.id), '') AS slot_codes, \
         CAST(EXISTS(SELECT 1 FROM biz_batch_slot bs WHERE bs.batch_id = b.id AND bs.slot_id IS NULL \
            AND bs.remaining_boxes > 0) AS INTEGER) AS slot_pending, \
         b.container_no, b.mark_no, b.mark_id, b.salesperson_id, \
         sp.name AS salesperson_name, b.remaining_boxes, b.remaining_cbm, \
         b.remaining_weight_ton, b.unit_price, b.free_days, b.billing_unit, b.inbound_at \
         FROM biz_batch b \
         JOIN biz_customer c ON c.id = b.customer_id \
         JOIN biz_product p ON p.id = b.product_id \
         JOIN biz_warehouse w ON w.id = b.warehouse_id \
         LEFT JOIN biz_slot s ON s.id = b.slot_id \
         LEFT JOIN biz_salesperson sp ON sp.id = b.salesperson_id \
         {STOCK_FILTER} ORDER BY b.id DESC LIMIT ? OFFSET ?"
    ))
    .bind(query.customer_id)
    .bind(query.product_id)
    .bind(query.slot_id)
    .bind(query.slot_id)
    .bind(query.warehouse_id)
    .bind(query.mark_id)
    .bind(query.mark_id)
    .bind(query.salesperson_id)
    .bind(query.salesperson_id)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .bind(limit)
    .bind(offset)
    .fetch_all(&state.pool)
    .await?;

    let summary_row: (i64, f64, f64, i64) = sqlx::query_as(
        &format!(
            "SELECT COALESCE(SUM(b.remaining_boxes), 0), \
             CAST(COALESCE(SUM(b.remaining_cbm), 0.0) AS REAL), \
             CAST(COALESCE(SUM(b.remaining_weight_ton), 0.0) AS REAL), COUNT(*) FROM biz_batch b \
             JOIN biz_customer c ON c.id = b.customer_id \
             JOIN biz_product p ON p.id = b.product_id {STOCK_FILTER}"
        ),
    )
    .bind(query.customer_id)
    .bind(query.product_id)
    .bind(query.slot_id)
    .bind(query.slot_id)
    .bind(query.warehouse_id)
    .bind(query.mark_id)
    .bind(query.mark_id)
    .bind(query.salesperson_id)
    .bind(query.salesperson_id)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .bind(&keyword)
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(StockResponse {
        items,
        total,
        page,
        page_size: if unpaged && total > 0 { total } else { page_size },
        summary: StockSummary {
            total_boxes: summary_row.0,
            total_cbm: domain::round3(summary_row.1),
            total_weight_ton: domain::round3(summary_row.2),
            batches: summary_row.3,
        },
    }))
}

// ---------- 盘点 ----------

#[derive(Debug, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Stocktake {
    pub id: i64,
    pub stocktake_no: String,
    pub warehouse_id: i64,
    pub warehouse_name: String,
    pub status: String,
    pub note: String,
    pub locked_at: String,
    pub finished_at: Option<String>,
    pub created_at: String,
    pub item_count: i64,
}

#[derive(Debug, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct StocktakeItem {
    pub id: i64,
    pub batch_id: i64,
    pub batch_no: String,
    pub product_name: String,
    pub container_no: String,
    /// 系统库位，空 = 待定。
    pub slot_id: Option<i64>,
    pub slot_code: String,
    /// 实盘库位（现场核对后填写），空 = 未填。
    pub actual_slot_id: Option<i64>,
    pub actual_slot_code: String,
    /// normal = 相符，diff = 不符。
    pub result: String,
    pub note: String,
    pub book_boxes: i64,
    pub actual_boxes: i64,
    pub diff_boxes: i64,
    pub book_cbm: f64,
    pub actual_cbm: f64,
    pub diff_cbm: f64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StocktakeDetail {
    #[serde(flatten)]
    pub stocktake: Stocktake,
    pub items: Vec<StocktakeItem>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateStocktakeRequest {
    pub warehouse_id: i64,
    pub note: Option<String>,
    pub client_request_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FinishStocktakeRequest {
    pub items: Vec<StocktakeCount>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StocktakeCount {
    pub batch_id: i64,
    pub actual_boxes: i64,
    pub actual_cbm: Option<f64>,
    /// 实际库位；不传沿用系统库位。
    pub actual_slot_id: Option<i64>,
    /// normal / diff；不传则按实盘与账面是否一致自动判定。
    pub result: Option<String>,
    pub note: Option<String>,
}

const STOCKTAKE_SELECT: &str = "SELECT t.id, t.stocktake_no, t.warehouse_id, w.name AS warehouse_name, \
     t.status, t.note, t.locked_at, t.finished_at, t.created_at, \
     (SELECT COUNT(*) FROM biz_stocktake_item i WHERE i.stocktake_id = t.id) AS item_count \
     FROM biz_stocktake t JOIN biz_warehouse w ON w.id = t.warehouse_id";

pub async fn list_stocktakes(
    State(state): State<AppState>,
    Query(query): Query<super::PageQuery>,
) -> Result<Json<Page<Stocktake>>, AppError> {
    let pattern = query.keyword().unwrap_or_else(|| "%".to_string());
    let filter = "WHERE t.stocktake_no LIKE ? OR w.name LIKE ?";
    let total: i64 = sqlx::query_scalar(&format!(
        "SELECT COUNT(*) FROM biz_stocktake t JOIN biz_warehouse w ON w.id = t.warehouse_id {filter}"
    ))
    .bind(&pattern)
    .bind(&pattern)
    .fetch_one(&state.pool)
    .await?;
    let items = sqlx::query_as::<_, Stocktake>(&format!(
        "{STOCKTAKE_SELECT} {filter} ORDER BY t.id DESC LIMIT ? OFFSET ?"
    ))
    .bind(&pattern)
    .bind(&pattern)
    .bind(query.page_size())
    .bind(query.offset())
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(Page::new(items, total, query.page(), query.page_size())))
}

pub async fn create_stocktake(
    State(state): State<AppState>,
    Json(payload): Json<CreateStocktakeRequest>,
) -> Result<(StatusCode, Json<StocktakeDetail>), AppError> {
    if let Some(existing) = idempotency::replay::<StocktakeDetail>(
        &state,
        payload.client_request_id.as_deref(),
        "stocktake",
    )
    .await?
    {
        return Ok((StatusCode::CREATED, Json(existing)));
    }
    let warehouse: Option<String> =
        sqlx::query_scalar("SELECT name FROM biz_warehouse WHERE id = ?")
            .bind(payload.warehouse_id)
            .fetch_optional(&state.pool)
            .await?;
    if warehouse.is_none() {
        return Err(AppError::NotFound("仓库不存在".to_string()));
    }
    let locked: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM biz_stocktake WHERE warehouse_id = ? AND status = 'locked'",
    )
    .bind(payload.warehouse_id)
    .fetch_one(&state.pool)
    .await?;
    if locked > 0 {
        return Err(AppError::Conflict("该仓库已有进行中的盘点单".to_string()));
    }

    let day = today();
    let stocktake_no =
        next_doc_no(&state.pool, "biz_stocktake", "stocktake_no", "PD", &day).await?;
    let ts = now();
    let mut tx = state.pool.begin().await?;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO biz_stocktake (stocktake_no, warehouse_id, status, note, locked_at, created_at) \
         VALUES (?, ?, 'locked', ?, ?, ?) RETURNING id",
    )
    .bind(&stocktake_no)
    .bind(payload.warehouse_id)
    .bind(optional_text(payload.note, 128)?)
    .bind(&ts)
    .bind(&ts)
    .fetch_one(&mut *tx)
    .await?;

    let batches: Vec<(i64, i64, f64, Option<i64>)> = sqlx::query_as(
        "SELECT id, remaining_boxes, remaining_cbm, slot_id FROM biz_batch \
         WHERE warehouse_id = ? AND status = 'confirmed' AND remaining_boxes > 0",
    )
    .bind(payload.warehouse_id)
    .fetch_all(&mut *tx)
    .await?;
    for (batch_id, boxes, cbm, slot_id) in batches {
        sqlx::query(
            "INSERT INTO biz_stocktake_item (stocktake_id, batch_id, book_boxes, actual_boxes, \
             diff_boxes, book_cbm, actual_cbm, diff_cbm, slot_id, actual_slot_id, result, note) \
             VALUES (?, ?, ?, ?, 0, ?, ?, 0, ?, ?, 'normal', '')",
        )
        .bind(id)
        .bind(batch_id)
        .bind(boxes)
        .bind(boxes)
        .bind(cbm)
        .bind(cbm)
        .bind(slot_id)
        .bind(slot_id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;

    let detail = fetch_stocktake(&state, id).await?;
    idempotency::save(
        &state,
        payload.client_request_id.as_deref(),
        "stocktake",
        &detail,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(detail)))
}

pub async fn get_stocktake(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<StocktakeDetail>, AppError> {
    Ok(Json(fetch_stocktake(&state, id).await?))
}

pub async fn finish_stocktake(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<FinishStocktakeRequest>,
) -> Result<Json<StocktakeDetail>, AppError> {
    let detail = fetch_stocktake(&state, id).await?;
    if detail.stocktake.status != "locked" {
        return Err(AppError::Conflict("盘点单不在锁定状态".to_string()));
    }

    let mut tx = state.pool.begin().await?;
    for count in payload.items {
        if count.actual_boxes < 0 {
            return Err(AppError::BadRequest("实盘箱数不能为负".to_string()));
        }
        let item: Option<(i64, f64, f64)> = sqlx::query_as(
            "SELECT book_boxes, book_cbm, actual_cbm FROM biz_stocktake_item \
             WHERE stocktake_id = ? AND batch_id = ?",
        )
        .bind(id)
        .bind(count.batch_id)
        .fetch_optional(&mut *tx)
        .await?;
        let (book_boxes, book_cbm, current_actual_cbm) =
            item.ok_or_else(|| AppError::BadRequest("盘点明细不含该批次".to_string()))?;
        let actual_cbm = count.actual_cbm.unwrap_or(current_actual_cbm);
        let diff_boxes = count.actual_boxes - book_boxes;
        let diff_cbm = domain::round3(actual_cbm - book_cbm);
        let result = match count.result.as_deref() {
            Some("normal") => "normal".to_string(),
            Some("diff") => "diff".to_string(),
            Some(_) => {
                return Err(AppError::BadRequest(
                    "result 只能是 normal 或 diff".to_string(),
                ))
            }
            None => {
                if diff_boxes == 0 && diff_cbm.abs() < 0.001 {
                    "normal".to_string()
                } else {
                    "diff".to_string()
                }
            }
        };
        if let Some(slot_id) = count.actual_slot_id {
            let slot: Option<(i64,)> = sqlx::query_as(
                "SELECT warehouse_id FROM biz_slot WHERE id = ? AND warehouse_id = ?",
            )
            .bind(slot_id)
            .bind(detail.stocktake.warehouse_id)
            .fetch_optional(&mut *tx)
            .await?;
            if slot.is_none() {
                return Err(AppError::BadRequest("实盘库位不属于该仓库".to_string()));
            }
        }

        // PRD §4.7：盘点只落差异记录，不回写批次剩余量与库位占用，差异由办公室线下核实。
        sqlx::query(
            "UPDATE biz_stocktake_item SET actual_boxes = ?, diff_boxes = ?, actual_cbm = ?, \
             diff_cbm = ?, actual_slot_id = COALESCE(?, actual_slot_id), result = ?, note = ? \
             WHERE stocktake_id = ? AND batch_id = ?",
        )
        .bind(count.actual_boxes)
        .bind(diff_boxes)
        .bind(actual_cbm)
        .bind(diff_cbm)
        .bind(count.actual_slot_id)
        .bind(&result)
        .bind(optional_text(count.note, 128)?)
        .bind(id)
        .bind(count.batch_id)
        .execute(&mut *tx)
        .await?;
    }

    sqlx::query("UPDATE biz_stocktake SET status = 'finished', finished_at = ? WHERE id = ?")
        .bind(now())
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    Ok(Json(fetch_stocktake(&state, id).await?))
}

pub async fn void_stocktake(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<StocktakeDetail>, AppError> {
    let detail = fetch_stocktake(&state, id).await?;
    if detail.stocktake.status == "void" {
        return Err(AppError::Conflict("盘点单已作废".to_string()));
    }
    sqlx::query("UPDATE biz_stocktake SET status = 'void', finished_at = ? WHERE id = ?")
        .bind(now())
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(Json(fetch_stocktake(&state, id).await?))
}

async fn fetch_stocktake(state: &AppState, id: i64) -> Result<StocktakeDetail, AppError> {
    let stocktake = sqlx::query_as::<_, Stocktake>(&format!("{STOCKTAKE_SELECT} WHERE t.id = ?"))
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound("盘点单不存在".to_string()))?;

    let items = sqlx::query_as::<_, StocktakeItem>(
        "SELECT i.id, i.batch_id, b.batch_no, p.name AS product_name, b.container_no, \
         i.slot_id, COALESCE(s.code, '') AS slot_code, i.actual_slot_id, \
         COALESCE(act.code, '') AS actual_slot_code, i.result, i.note, \
         i.book_boxes, i.actual_boxes, i.diff_boxes, i.book_cbm, i.actual_cbm, i.diff_cbm \
         FROM biz_stocktake_item i \
         JOIN biz_batch b ON b.id = i.batch_id \
         JOIN biz_product p ON p.id = b.product_id \
         LEFT JOIN biz_slot s ON s.id = i.slot_id \
         LEFT JOIN biz_slot act ON act.id = i.actual_slot_id \
         WHERE i.stocktake_id = ? ORDER BY i.id",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await?;
    Ok(StocktakeDetail { stocktake, items })
}

/// 供测试与报表复用：计算从入库日到指定日期的仓租。
pub fn rent_until(inbound_at: &str, until: &str, cbm: f64, free_days: i64, price: f64) -> f64 {
    let Ok(in_date) = NaiveDate::parse_from_str(inbound_at, "%Y-%m-%d") else {
        return 0.0;
    };
    let Ok(out_date) = NaiveDate::parse_from_str(until, "%Y-%m-%d") else {
        return 0.0;
    };
    let days = domain::days_between(out_date, in_date);
    let charge = domain::charge_days(days, free_days);
    domain::rent(charge, cbm, price)
}
