//! 批次多库位分摊。
//!
//! 一个批次的库存可以放在多个库位，也可以有一段「待定」库存（`slot_id` 为空）。
//! `biz_batch` 上的数量字段始终是批次合计，`biz_batch_slot` 是分摊明细，
//! 两者由本模块保持同步：入库/转仓写明细，出库/转仓扣明细，作废回补明细。

use sqlx::{Sqlite, Transaction};

use super::now;
use crate::error::AppError;

/// 一条库位分摊。`slot_id` 为空表示库位待定。
#[derive(Debug, Clone, PartialEq)]
pub struct Allocation {
    pub slot_id: Option<i64>,
    pub boxes: i64,
    pub volume_cbm: f64,
    pub weight_ton: f64,
}

impl Allocation {
    pub fn single(slot_id: Option<i64>, boxes: i64, volume_cbm: f64, weight_ton: f64) -> Self {
        Self {
            slot_id,
            boxes,
            volume_cbm,
            weight_ton,
        }
    }
}

/// 整批重写分摊明细（入库、整批转仓用），并按「第一条有库位的分摊」回写主库位。
pub async fn replace_slots(
    tx: &mut Transaction<'_, Sqlite>,
    batch_id: i64,
    allocations: &[Allocation],
) -> Result<(), AppError> {
    sqlx::query("DELETE FROM biz_batch_slot WHERE batch_id = ?")
        .bind(batch_id)
        .execute(&mut **tx)
        .await?;
    let ts = now();
    for alloc in allocations {
        sqlx::query(
            "INSERT INTO biz_batch_slot (batch_id, slot_id, boxes, volume_cbm, weight_ton, \
             remaining_boxes, remaining_cbm, remaining_weight_ton, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(batch_id)
        .bind(alloc.slot_id)
        .bind(alloc.boxes)
        .bind(alloc.volume_cbm)
        .bind(alloc.weight_ton)
        .bind(alloc.boxes)
        .bind(alloc.volume_cbm)
        .bind(alloc.weight_ton)
        .bind(&ts)
        .bind(&ts)
        .execute(&mut **tx)
        .await?;
    }
    sync_primary_slot(tx, batch_id).await
}

/// 按当前剩余量比例从各库位扣减，返回实际扣减明细（供出库单留痕、作废回补）。
///
/// 只改分摊明细与库位占用，批次合计由调用方负责。
pub async fn deduct(
    tx: &mut Transaction<'_, Sqlite>,
    batch_id: i64,
    boxes: i64,
    volume_cbm: f64,
    weight_ton: f64,
) -> Result<Vec<Allocation>, AppError> {
    let rows: Vec<(i64, Option<i64>, i64, f64, f64)> = sqlx::query_as(
        "SELECT id, slot_id, remaining_boxes, remaining_cbm, remaining_weight_ton \
         FROM biz_batch_slot WHERE batch_id = ? AND (remaining_boxes > 0 OR remaining_cbm > 0) \
         ORDER BY id",
    )
    .bind(batch_id)
    .fetch_all(&mut **tx)
    .await?;

    if rows.is_empty() {
        // 兜底：明细缺失（理论上迁移已回填）时按批次主库位落一条空明细。
        let slot_id: Option<i64> =
            sqlx::query_scalar("SELECT slot_id FROM biz_batch WHERE id = ?")
                .bind(batch_id)
                .fetch_optional(&mut **tx)
                .await?
                .flatten();
        let ts = now();
        sqlx::query(
            "INSERT INTO biz_batch_slot (batch_id, slot_id, boxes, volume_cbm, weight_ton, \
             remaining_boxes, remaining_cbm, remaining_weight_ton, created_at, updated_at) \
             VALUES (?, ?, 0, 0, 0, 0, 0, 0, ?, ?)",
        )
        .bind(batch_id)
        .bind(slot_id)
        .bind(&ts)
        .bind(&ts)
        .execute(&mut **tx)
        .await?;
        return Ok(Vec::new());
    }

    let total_boxes: i64 = rows.iter().map(|row| row.2).sum();
    let total_cbm: f64 = rows.iter().map(|row| row.3).sum();

    let mut plan: Vec<(i64, Option<i64>, i64, f64, f64, f64, f64)> = Vec::new();
    let mut used_boxes = 0_i64;
    let mut used_cbm = 0.0_f64;
    let mut used_weight = 0.0_f64;
    let last = rows.len() - 1;
    for (index, (row_id, slot_id, row_boxes, row_cbm, row_weight)) in rows.iter().enumerate() {
        let share = if total_boxes > 0 {
            *row_boxes as f64 / total_boxes as f64
        } else if total_cbm > 0.0 {
            *row_cbm / total_cbm
        } else {
            1.0 / rows.len() as f64
        };
        let (take_boxes, take_cbm, take_weight) = if index == last {
            (
                (boxes - used_boxes).clamp(0, *row_boxes),
                domain_round3(volume_cbm - used_cbm).clamp(0.0, row_cbm.max(0.0)),
                domain_round3(weight_ton - used_weight).clamp(0.0, row_weight.max(0.0)),
            )
        } else {
            (
                ((boxes as f64 * share).round() as i64).clamp(0, *row_boxes),
                domain_round3(volume_cbm * share).clamp(0.0, *row_cbm),
                domain_round3(weight_ton * share).clamp(0.0, *row_weight),
            )
        };
        used_boxes += take_boxes;
        used_cbm += take_cbm;
        used_weight += take_weight;
        plan.push((*row_id, *slot_id, take_boxes, take_cbm, take_weight, row_cbm.max(0.0), row_weight.max(0.0)));
    }

    let ts = now();
    let mut taken = Vec::new();
    for (row_id, slot_id, take_boxes, take_cbm, take_weight, book_cbm, book_weight) in plan {
        if take_boxes == 0 && take_cbm <= 0.0 {
            continue;
        }
        sqlx::query(
            "UPDATE biz_batch_slot SET remaining_boxes = MAX(0, remaining_boxes - ?), \
             remaining_cbm = MAX(0, ROUND(remaining_cbm - ?, 3)), \
             remaining_weight_ton = MAX(0, ROUND(remaining_weight_ton - ?, 3)), updated_at = ? \
             WHERE id = ?",
        )
        .bind(take_boxes)
        .bind(take_cbm)
        .bind(take_weight)
        .bind(&ts)
        .bind(row_id)
        .execute(&mut **tx)
        .await?;
        // 库位占用按比例释放，不超过该库位的原占用。
        if let Some(slot_id) = slot_id {
            let share = if book_cbm > 0.0 { take_cbm / book_cbm } else { 0.0 };
            let release_weight = domain_round3(book_weight * share);
            sqlx::query(
                "UPDATE biz_slot SET used_cbm = MAX(0, ROUND(used_cbm - ?, 3)), \
                 used_weight_ton = MAX(0, ROUND(used_weight_ton - ?, 3)) WHERE id = ?",
            )
            .bind(take_cbm)
            .bind(release_weight)
            .bind(slot_id)
            .execute(&mut **tx)
            .await?;
            taken.push(Allocation::single(Some(slot_id), take_boxes, take_cbm, release_weight));
        } else {
            taken.push(Allocation::single(None, take_boxes, take_cbm, take_weight));
        }
    }
    Ok(taken)
}

/// 回补分摊明细（出库作废、转仓撤销、批次作废回补源批用）。
pub async fn add_back(
    tx: &mut Transaction<'_, Sqlite>,
    batch_id: i64,
    allocations: &[Allocation],
) -> Result<(), AppError> {
    let ts = now();
    for alloc in allocations {
        if alloc.boxes == 0 && alloc.volume_cbm <= 0.0 {
            continue;
        }
        let existing: Option<i64> = sqlx::query_scalar(
            "SELECT id FROM biz_batch_slot WHERE batch_id = ? AND slot_id IS ? ORDER BY id LIMIT 1",
        )
        .bind(batch_id)
        .bind(alloc.slot_id)
        .fetch_optional(&mut **tx)
        .await?;
        match existing {
            Some(row_id) => {
                sqlx::query(
                    "UPDATE biz_batch_slot SET remaining_boxes = remaining_boxes + ?, \
                     remaining_cbm = ROUND(remaining_cbm + ?, 3), \
                     remaining_weight_ton = ROUND(remaining_weight_ton + ?, 3), \
                     boxes = MAX(boxes, remaining_boxes + ?), \
                     volume_cbm = ROUND(MAX(volume_cbm, remaining_cbm + ?), 3), \
                     weight_ton = ROUND(MAX(weight_ton, remaining_weight_ton + ?), 3), \
                     updated_at = ? WHERE id = ?",
                )
                .bind(alloc.boxes)
                .bind(alloc.volume_cbm)
                .bind(alloc.weight_ton)
                .bind(alloc.boxes)
                .bind(alloc.volume_cbm)
                .bind(alloc.weight_ton)
                .bind(&ts)
                .bind(row_id)
                .execute(&mut **tx)
                .await?;
            }
            None => {
                sqlx::query(
                    "INSERT INTO biz_batch_slot (batch_id, slot_id, boxes, volume_cbm, weight_ton, \
                     remaining_boxes, remaining_cbm, remaining_weight_ton, created_at, updated_at) \
                     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(batch_id)
                .bind(alloc.slot_id)
                .bind(alloc.boxes)
                .bind(alloc.volume_cbm)
                .bind(alloc.weight_ton)
                .bind(alloc.boxes)
                .bind(alloc.volume_cbm)
                .bind(alloc.weight_ton)
                .bind(&ts)
                .bind(&ts)
                .execute(&mut **tx)
                .await?;
            }
        }
        if let Some(slot_id) = alloc.slot_id {
            sqlx::query(
                "UPDATE biz_slot SET used_cbm = ROUND(used_cbm + ?, 3), \
                 used_weight_ton = ROUND(used_weight_ton + ?, 3) WHERE id = ?",
            )
            .bind(alloc.volume_cbm)
            .bind(alloc.weight_ton)
            .bind(slot_id)
            .execute(&mut **tx)
            .await?;
        }
    }
    sync_primary_slot(tx, batch_id).await
}

/// 释放整批剩余占用（批次作废、整批转出用），明细保留但剩余量清零。
pub async fn lenient_release_all(
    tx: &mut Transaction<'_, Sqlite>,
    batch_id: i64,
) -> Result<(), AppError> {
    let rows: Vec<(Option<i64>, f64, f64)> = sqlx::query_as(
        "SELECT slot_id, remaining_cbm, remaining_weight_ton FROM biz_batch_slot \
         WHERE batch_id = ? AND (remaining_boxes > 0 OR remaining_cbm > 0)",
    )
    .bind(batch_id)
    .fetch_all(&mut **tx)
    .await?;
    for (slot_id, cbm, weight) in rows {
        if let Some(slot_id) = slot_id {
            sqlx::query(
                "UPDATE biz_slot SET used_cbm = MAX(0, ROUND(used_cbm - ?, 3)), \
                 used_weight_ton = MAX(0, ROUND(used_weight_ton - ?, 3)) WHERE id = ?",
            )
            .bind(cbm)
            .bind(weight)
            .bind(slot_id)
            .execute(&mut **tx)
            .await?;
        }
    }
    sqlx::query(
        "UPDATE biz_batch_slot SET remaining_boxes = 0, remaining_cbm = 0, \
         remaining_weight_ton = 0, updated_at = ? WHERE batch_id = ?",
    )
    .bind(now())
    .bind(batch_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// 读取批次分摊明细（含待定行）。
pub async fn list(tx: &mut Transaction<'_, Sqlite>, batch_id: i64) -> Result<Vec<(Option<i64>, i64, f64, f64)>, AppError> {
    let rows = sqlx::query_as(
        "SELECT slot_id, remaining_boxes, remaining_cbm, remaining_weight_ton \
         FROM biz_batch_slot WHERE batch_id = ? ORDER BY id",
    )
    .bind(batch_id)
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows)
}

/// 主库位 = 第一条有库位的分摊；全部待定时为空。
async fn sync_primary_slot(
    tx: &mut Transaction<'_, Sqlite>,
    batch_id: i64,
) -> Result<(), AppError> {
    let slot_id: Option<i64> = sqlx::query_scalar(
        "SELECT slot_id FROM biz_batch_slot WHERE batch_id = ? AND slot_id IS NOT NULL \
         ORDER BY id LIMIT 1",
    )
    .bind(batch_id)
    .fetch_optional(&mut **tx)
    .await?
    .flatten();
    sqlx::query("UPDATE biz_batch SET slot_id = ? WHERE id = ?")
        .bind(slot_id)
        .bind(batch_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

fn domain_round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}
