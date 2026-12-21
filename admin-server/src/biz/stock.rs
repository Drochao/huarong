//! 库存查询与盘点。

use axum::extract::{Extension, Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use super::alloc::{self, Allocation};
use super::{next_doc_no, now, optional_text, today, Page};
use crate::app::AppState;
use crate::auth::AuthUser;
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

// ---------- 库位持有 ----------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotHoldingQuery {
    pub warehouse_id: Option<i64>,
    pub slot_id: Option<i64>,
    /// true = 只看库位待定（未分配库位）的库存。
    pub pending: Option<bool>,
}

#[derive(Debug, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct SlotHolding {
    /// 空 = 库位待定。
    pub slot_id: Option<i64>,
    pub slot_code: String,
    pub batch_id: i64,
    pub batch_no: String,
    pub customer_id: i64,
    pub customer_name: String,
    pub product_name: String,
    pub container_no: String,
    pub mark_no: String,
    /// 该库位上的在库箱数（已扣 confirmed 出库）。
    pub boxes: i64,
    pub volume_cbm: f64,
    pub weight_ton: f64,
    pub inbound_at: String,
}

#[derive(Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SlotHoldingTotals {
    pub boxes: i64,
    pub volume_cbm: f64,
    pub weight_ton: f64,
    pub batches: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotHoldingResponse {
    pub warehouse_id: Option<i64>,
    pub items: Vec<SlotHolding>,
    pub totals: SlotHoldingTotals,
}

/// 按库位查询当前持有。数据源是 biz_batch_slot 的剩余量：
/// 出库按 confirmed 扣减、作废回补都在那里完成，因此不再从 /stock 反推。
pub async fn list_slot_holdings(
    State(state): State<AppState>,
    Query(query): Query<SlotHoldingQuery>,
) -> Result<Json<SlotHoldingResponse>, AppError> {
    let pending = i64::from(query.pending.unwrap_or(false));
    let items = sqlx::query_as::<_, SlotHolding>(
        "SELECT bs.slot_id, COALESCE(s.code, '待定') AS slot_code, b.id AS batch_id, b.batch_no, \
         b.customer_id, c.name AS customer_name, p.name AS product_name, b.container_no, \
         b.mark_no, bs.remaining_boxes AS boxes, \
         CAST(bs.remaining_cbm AS REAL) AS volume_cbm, \
         CAST(bs.remaining_weight_ton AS REAL) AS weight_ton, b.inbound_at \
         FROM biz_batch_slot bs \
         JOIN biz_batch b ON b.id = bs.batch_id \
         JOIN biz_customer c ON c.id = b.customer_id \
         JOIN biz_product p ON p.id = b.product_id \
         LEFT JOIN biz_slot s ON s.id = bs.slot_id \
         WHERE b.status = 'confirmed' \
           AND (bs.remaining_boxes > 0 OR bs.remaining_cbm > 0) \
           AND b.warehouse_id = COALESCE(?, b.warehouse_id) \
           AND (bs.slot_id = ? OR ? IS NULL) \
           AND (? = 0 OR bs.slot_id IS NULL) \
         ORDER BY CASE WHEN bs.slot_id IS NULL THEN 1 ELSE 0 END, s.code, b.id",
    )
    .bind(query.warehouse_id)
    .bind(query.slot_id)
    .bind(query.slot_id)
    .bind(pending)
    .fetch_all(&state.pool)
    .await?;

    let totals = SlotHoldingTotals {
        boxes: items.iter().map(|item| item.boxes).sum(),
        volume_cbm: domain::round3(items.iter().map(|item| item.volume_cbm).sum()),
        weight_ton: domain::round3(items.iter().map(|item| item.weight_ton).sum()),
        batches: items
            .iter()
            .map(|item| item.batch_id)
            .collect::<std::collections::HashSet<_>>()
            .len() as i64,
    };
    Ok(Json(SlotHoldingResponse {
        warehouse_id: query.warehouse_id,
        items,
        totals,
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
    /// locked 盘点中 / submitted 待审核 / approved 已审核 / rejected 已驳回 / void 已作废。
    pub status: String,
    pub note: String,
    pub locked_at: String,
    /// 旧字段，与 submitted_at 同步写入，保留兼容。
    pub finished_at: Option<String>,
    pub submitted_at: Option<String>,
    pub reviewed_at: Option<String>,
    pub reviewed_by: String,
    pub review_note: String,
    pub created_at: String,
    pub item_count: i64,
    pub counted_count: i64,
    pub uncounted_count: i64,
    /// 已盘明细的差异合计（实盘 - 账面），未盘行不计。
    pub diff_boxes: i64,
    pub diff_cbm: f64,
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
    /// 1 = 本次提交显式录入了实盘数；0 = 未盘，审核时跳过。
    pub counted: i64,
}

/// 审核通过时写入的调账流水，一行一个盘点明细。
#[derive(Debug, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct StockAdjustment {
    pub id: i64,
    pub stocktake_id: i64,
    pub stocktake_no: String,
    pub item_id: i64,
    pub batch_id: i64,
    pub batch_no: String,
    pub slot_id: Option<i64>,
    pub slot_code: String,
    pub before_boxes: i64,
    pub after_boxes: i64,
    pub before_cbm: f64,
    pub after_cbm: f64,
    pub before_weight_ton: f64,
    pub after_weight_ton: f64,
    pub reason: String,
    pub operator: String,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StocktakeDetail {
    #[serde(flatten)]
    pub stocktake: Stocktake,
    pub items: Vec<StocktakeItem>,
    pub adjustments: Vec<StockAdjustment>,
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
pub struct SubmitStocktakeRequest {
    /// 只带本次实际盘到的行，未带的即未盘项。
    #[serde(default)]
    pub items: Vec<StocktakeCount>,
    /// 存在未盘项时必须显式置 true，否则拒绝提交。
    #[serde(default)]
    pub confirm_uncounted: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewStocktakeRequest {
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StocktakeQuery {
    pub page: Option<i64>,
    pub page_size: Option<i64>,
    pub keyword: Option<String>,
    pub status: Option<String>,
}

impl StocktakeQuery {
    fn page(&self) -> i64 {
        self.page.unwrap_or(1).max(1)
    }

    fn page_size(&self) -> i64 {
        self.page_size
            .unwrap_or(super::DEFAULT_PAGE_SIZE)
            .clamp(1, super::MAX_PAGE_SIZE)
    }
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

const STOCKTAKE_SELECT: &str = "SELECT t.id, t.stocktake_no, t.warehouse_id, \
     w.name AS warehouse_name, t.status, t.note, t.locked_at, t.finished_at, t.submitted_at, \
     t.reviewed_at, t.reviewed_by, t.review_note, t.created_at, \
     (SELECT COUNT(*) FROM biz_stocktake_item i WHERE i.stocktake_id = t.id) AS item_count, \
     (SELECT COUNT(*) FROM biz_stocktake_item i WHERE i.stocktake_id = t.id AND i.counted = 1) \
        AS counted_count, \
     (SELECT COUNT(*) FROM biz_stocktake_item i WHERE i.stocktake_id = t.id AND i.counted = 0) \
        AS uncounted_count, \
     (SELECT COALESCE(SUM(i.diff_boxes), 0) FROM biz_stocktake_item i \
        WHERE i.stocktake_id = t.id AND i.counted = 1) AS diff_boxes, \
     CAST((SELECT COALESCE(SUM(i.diff_cbm), 0.0) FROM biz_stocktake_item i \
        WHERE i.stocktake_id = t.id AND i.counted = 1) AS REAL) AS diff_cbm \
     FROM biz_stocktake t JOIN biz_warehouse w ON w.id = t.warehouse_id";

pub async fn list_stocktakes(
    State(state): State<AppState>,
    Query(query): Query<StocktakeQuery>,
) -> Result<Json<Page<Stocktake>>, AppError> {
    let pattern = query
        .keyword
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| format!("%{value}%"))
        .unwrap_or_else(|| "%".to_string());
    let status = query.status.clone().unwrap_or_default();
    let filter = "WHERE (t.stocktake_no LIKE ? OR w.name LIKE ?) AND (? = '' OR t.status = ?)";
    let total: i64 = sqlx::query_scalar(&format!(
        "SELECT COUNT(*) FROM biz_stocktake t JOIN biz_warehouse w ON w.id = t.warehouse_id {filter}"
    ))
    .bind(&pattern)
    .bind(&pattern)
    .bind(&status)
    .bind(&status)
    .fetch_one(&state.pool)
    .await?;
    let items = sqlx::query_as::<_, Stocktake>(&format!(
        "{STOCKTAKE_SELECT} {filter} ORDER BY t.id DESC LIMIT ? OFFSET ?"
    ))
    .bind(&pattern)
    .bind(&pattern)
    .bind(&status)
    .bind(&status)
    .bind(query.page_size())
    .bind((query.page() - 1) * query.page_size())
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(Page::new(
        items,
        total,
        query.page(),
        query.page_size(),
    )))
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
             diff_boxes, book_cbm, actual_cbm, diff_cbm, slot_id, actual_slot_id, result, note, counted) \
             VALUES (?, ?, ?, ?, 0, ?, ?, 0, ?, ?, 'normal', '', 0)",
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

/// 提交实盘：只落差异记录，不改库存；提交后进入待审核并解除仓库锁定。
pub async fn submit_stocktake(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<SubmitStocktakeRequest>,
) -> Result<Json<StocktakeDetail>, AppError> {
    let detail = fetch_stocktake(&state, id).await?;
    if detail.stocktake.status != "locked" {
        return Err(AppError::Conflict("盘点单不在盘点中状态".to_string()));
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

        // 只落差异记录，库存与库位占用由管理员审核通过时才调整。
        sqlx::query(
            "UPDATE biz_stocktake_item SET actual_boxes = ?, diff_boxes = ?, actual_cbm = ?, \
             diff_cbm = ?, actual_slot_id = COALESCE(?, actual_slot_id), result = ?, note = ?, \
             counted = 1 WHERE stocktake_id = ? AND batch_id = ?",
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

    // 未盘项必须显式确认，绝不静默按账面通过。
    let uncounted_total: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM biz_stocktake_item WHERE stocktake_id = ? AND counted = 0",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if uncounted_total > 0 && !payload.confirm_uncounted {
        let sample: Vec<String> = sqlx::query_scalar(
            "SELECT b.batch_no FROM biz_stocktake_item i JOIN biz_batch b ON b.id = i.batch_id \
             WHERE i.stocktake_id = ? AND i.counted = 0 ORDER BY i.id LIMIT 10",
        )
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;
        return Err(AppError::BadRequest(format!(
            "还有 {uncounted_total} 项未盘（{}），未盘项不会调账；如确认按账面保留请显式确认后重新提交",
            sample.join("、")
        )));
    }

    let ts = now();
    sqlx::query(
        "UPDATE biz_stocktake SET status = 'submitted', submitted_at = ?, finished_at = ? \
         WHERE id = ?",
    )
    .bind(&ts)
    .bind(&ts)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(Json(fetch_stocktake(&state, id).await?))
}

/// 审核通过：按差异调整批次余量与库位占用，并逐行写调账流水。仅管理员可调用。
pub async fn approve_stocktake(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(id): Path<i64>,
    Json(payload): Json<ReviewStocktakeRequest>,
) -> Result<Json<StocktakeDetail>, AppError> {
    let detail = fetch_stocktake(&state, id).await?;
    if detail.stocktake.status != "submitted" {
        return Err(AppError::Conflict("只有待审核的盘点单可以审核".to_string()));
    }
    let review_note = optional_text(payload.note, 128)?;
    let ts = now();
    let mut tx = state.pool.begin().await?;

    for item in detail.items.iter().filter(|item| item.counted == 1) {
        if item.diff_boxes == 0 && item.diff_cbm.abs() < 0.001 {
            continue;
        }
        let row: Option<(String, String, i64, f64, f64, i64, f64, f64)> = sqlx::query_as(
            "SELECT batch_no, status, boxes, volume_cbm, weight_ton, remaining_boxes, \
             remaining_cbm, remaining_weight_ton FROM biz_batch WHERE id = ?",
        )
        .bind(item.batch_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((
            batch_no,
            status,
            original_boxes,
            original_cbm,
            original_weight,
            before_boxes,
            before_cbm,
            before_weight,
        )) = row
        else {
            continue;
        };
        // 提交后被作废的批次不再调账，避免把已作废库存「盘活」。
        if status != "confirmed" {
            continue;
        }

        // 体积口径：提交了实盘体积（与账面不同）就用实际值；只填箱数时按
        // 「实盘箱数 / 账面箱数」比例折算账面体积，避免出现「30 箱 / 7 方」这类不一致。
        // 账面 0 箱无法按比例折算，体积保持不变，只调箱数。
        let book_boxes = item.book_boxes.max(0);
        let effective_diff_cbm = if item.diff_cbm.abs() >= 0.001 {
            item.diff_cbm
        } else if book_boxes > 0 && item.diff_boxes != 0 {
            let scaled = domain::round3(item.book_cbm * item.actual_boxes as f64 / book_boxes as f64);
            domain::round3(scaled - item.book_cbm)
        } else {
            0.0
        };

        // 重量没有实盘字段：按体积差异占原体积比例折算，体积为 0 时退化为箱数比例。
        let delta_weight = if original_cbm > 0.0 {
            domain::round3(original_weight * (effective_diff_cbm / original_cbm))
        } else if original_boxes > 0 {
            domain::round3(original_weight * (item.diff_boxes as f64 / original_boxes as f64))
        } else {
            0.0
        };
        // 调整后夹在 [0, 原始入库量]，盘盈不突破原始入库量。
        let after_boxes = (before_boxes + item.diff_boxes).clamp(0, original_boxes.max(0));
        let after_cbm =
            domain::round3((before_cbm + effective_diff_cbm).clamp(0.0, original_cbm.max(0.0)));
        let after_weight =
            domain::round3((before_weight + delta_weight).clamp(0.0, original_weight.max(0.0)));
        if after_boxes == before_boxes
            && (after_cbm - before_cbm).abs() < 0.001
            && (after_weight - before_weight).abs() < 0.001
        {
            continue;
        }

        // 盘盈落账面库位，无账面库位时落实盘库位；两者皆空只调批次总量。
        let (slot_id, slot_code) = match (item.slot_id, item.actual_slot_id) {
            (Some(slot_id), _) => (Some(slot_id), item.slot_code.clone()),
            (None, Some(slot_id)) => (Some(slot_id), item.actual_slot_code.clone()),
            (None, None) => (None, "待定".to_string()),
        };
        let step_boxes = after_boxes - before_boxes;
        let step_cbm = domain::round3(after_cbm - before_cbm);
        let step_weight = domain::round3(after_weight - before_weight);

        // 盘亏按该批次现有多库位剩余量比例扣减。
        if step_boxes < 0 || step_cbm < 0.0 || step_weight < 0.0 {
            alloc::deduct(
                &mut tx,
                item.batch_id,
                (-step_boxes).max(0),
                (-step_cbm).max(0.0),
                (-step_weight).max(0.0),
            )
            .await?;
        }
        // 盘盈计入库位占用。
        if step_boxes > 0 || step_cbm > 0.0 || step_weight > 0.0 {
            alloc::add_back(
                &mut tx,
                item.batch_id,
                &[Allocation::single(
                    slot_id,
                    step_boxes.max(0),
                    step_cbm.max(0.0),
                    step_weight.max(0.0),
                )],
            )
            .await?;
        }

        sqlx::query(
            "UPDATE biz_batch SET remaining_boxes = ?, remaining_cbm = ?, \
             remaining_weight_ton = ?, updated_at = ? WHERE id = ?",
        )
        .bind(after_boxes)
        .bind(after_cbm)
        .bind(after_weight)
        .bind(&ts)
        .bind(item.batch_id)
        .execute(&mut *tx)
        .await?;

        let reason = if review_note.is_empty() {
            default_adjust_reason(item)
        } else {
            review_note.clone()
        };
        sqlx::query(
            "INSERT INTO biz_stock_adjustment (stocktake_id, stocktake_no, item_id, batch_id, \
             batch_no, slot_id, slot_code, before_boxes, after_boxes, before_cbm, after_cbm, \
             before_weight_ton, after_weight_ton, reason, operator, created_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(&detail.stocktake.stocktake_no)
        .bind(item.id)
        .bind(item.batch_id)
        .bind(&batch_no)
        .bind(slot_id)
        .bind(&slot_code)
        .bind(before_boxes)
        .bind(after_boxes)
        .bind(before_cbm)
        .bind(after_cbm)
        .bind(before_weight)
        .bind(after_weight)
        .bind(&reason)
        .bind(&user.username)
        .bind(&ts)
        .execute(&mut *tx)
        .await?;
    }

    sqlx::query(
        "UPDATE biz_stocktake SET status = 'approved', reviewed_at = ?, reviewed_by = ?, \
         review_note = ? WHERE id = ?",
    )
    .bind(&ts)
    .bind(&user.username)
    .bind(&review_note)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(Json(fetch_stocktake(&state, id).await?))
}

/// 驳回：只改状态与审核信息，批次、库位、流水都不动。
pub async fn reject_stocktake(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(id): Path<i64>,
    Json(payload): Json<ReviewStocktakeRequest>,
) -> Result<Json<StocktakeDetail>, AppError> {
    let detail = fetch_stocktake(&state, id).await?;
    if detail.stocktake.status != "submitted" {
        return Err(AppError::Conflict("只有待审核的盘点单可以驳回".to_string()));
    }
    let note = optional_text(payload.note, 128)?;
    if note.is_empty() {
        return Err(AppError::BadRequest("驳回必须填写原因".to_string()));
    }
    sqlx::query(
        "UPDATE biz_stocktake SET status = 'rejected', reviewed_at = ?, reviewed_by = ?, \
         review_note = ? WHERE id = ?",
    )
    .bind(now())
    .bind(&user.username)
    .bind(&note)
    .bind(id)
    .execute(&state.pool)
    .await?;
    Ok(Json(fetch_stocktake(&state, id).await?))
}

pub async fn void_stocktake(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<StocktakeDetail>, AppError> {
    let detail = fetch_stocktake(&state, id).await?;
    match detail.stocktake.status.as_str() {
        "locked" | "submitted" => {}
        "void" => return Err(AppError::Conflict("盘点单已作废".to_string())),
        _ => return Err(AppError::Conflict("已审核或已驳回的盘点单不可作废".to_string())),
    }
    sqlx::query("UPDATE biz_stocktake SET status = 'void', finished_at = ? WHERE id = ?")
        .bind(now())
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(Json(fetch_stocktake(&state, id).await?))
}

/// 审核备注为空时按盘盈/盘亏自动生成调账原因。
fn default_adjust_reason(item: &StocktakeItem) -> String {
    let mut parts = Vec::new();
    if item.diff_boxes != 0 {
        parts.push(format!(
            "{} {} 箱",
            if item.diff_boxes > 0 { "盘盈" } else { "盘亏" },
            item.diff_boxes.abs()
        ));
    }
    if item.diff_cbm.abs() >= 0.001 {
        parts.push(format!(
            "{} {} m³",
            if item.diff_cbm > 0.0 { "盘盈" } else { "盘亏" },
            domain::round3(item.diff_cbm.abs())
        ));
    }
    format!("盘点差异调账：{}", parts.join("，"))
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
         i.book_boxes, i.actual_boxes, i.diff_boxes, i.book_cbm, i.actual_cbm, i.diff_cbm, \
         i.counted \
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

    let adjustments = sqlx::query_as::<_, StockAdjustment>(
        "SELECT id, stocktake_id, stocktake_no, item_id, batch_id, batch_no, slot_id, slot_code, \
         before_boxes, after_boxes, before_cbm, after_cbm, before_weight_ton, after_weight_ton, \
         reason, operator, created_at FROM biz_stock_adjustment \
         WHERE stocktake_id = ? ORDER BY id",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await?;

    Ok(StocktakeDetail {
        stocktake,
        items,
        adjustments,
    })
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
