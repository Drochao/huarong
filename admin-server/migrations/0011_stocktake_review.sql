-- v0.11.0：盘点差异审核与调账。
--
-- 1) 盘点单状态由 locked / finished / void 收敛为
--    locked（盘点中）/ submitted（待审核）/ approved（已审核）/ rejected（已驳回）/ void（已作废）。
--    历史 finished 一律映射为 submitted（旧「完成」只落差异、从未回写库存，正好进入待审核）。
-- 2) 补提交/审核时间、审核人、审核意见四个字段。
-- 3) 明细补 counted：只有本次提交显式带实盘数的行才置 1；未盘行保持 0，审核时跳过。
-- 4) 新增 biz_stock_adjustment 调整流水：一行一个明细的实际调账前后值与操作人。
--
-- SQLite 不能改 CHECK，且 biz_stocktake_item 外键引用 biz_stocktake，事务内无法删表重建，
-- 因此沿用 0009 的 writable_schema 方式就地替换建表语句里的状态枚举。

PRAGMA writable_schema = ON;

UPDATE sqlite_master
SET sql = replace(
    sql,
    'CHECK (status IN (''locked'', ''finished'', ''void''))',
    'CHECK (status IN (''locked'', ''submitted'', ''approved'', ''rejected'', ''void''))'
)
WHERE type = 'table' AND name = 'biz_stocktake';

PRAGMA writable_schema = RESET;

ALTER TABLE biz_stocktake ADD COLUMN submitted_at TEXT;
ALTER TABLE biz_stocktake ADD COLUMN reviewed_at TEXT;
ALTER TABLE biz_stocktake ADD COLUMN reviewed_by TEXT NOT NULL DEFAULT '';
ALTER TABLE biz_stocktake ADD COLUMN review_note TEXT NOT NULL DEFAULT '';

-- 旧「完成」→ 待审核：finished_at 即提交时间。
UPDATE biz_stocktake
SET status = 'submitted',
    submitted_at = COALESCE(finished_at, created_at)
WHERE status = 'finished';

-- 明细：历史已提交/已审核的单据，全部明细视为已盘。
ALTER TABLE biz_stocktake_item ADD COLUMN counted INTEGER NOT NULL DEFAULT 0;

UPDATE biz_stocktake_item
SET counted = 1
WHERE stocktake_id IN (SELECT id FROM biz_stocktake WHERE status IN ('submitted', 'approved'));

CREATE INDEX IF NOT EXISTS idx_biz_stocktake_item_counted
    ON biz_stocktake_item(stocktake_id, counted);

-- ---------- 调整流水 ----------
CREATE TABLE IF NOT EXISTS biz_stock_adjustment (
    id                 INTEGER PRIMARY KEY AUTOINCREMENT,
    stocktake_id       INTEGER NOT NULL REFERENCES biz_stocktake(id),
    stocktake_no       TEXT NOT NULL,
    item_id            INTEGER NOT NULL REFERENCES biz_stocktake_item(id),
    batch_id           INTEGER NOT NULL REFERENCES biz_batch(id),
    batch_no           TEXT NOT NULL,
    slot_id            INTEGER REFERENCES biz_slot(id),
    slot_code          TEXT NOT NULL DEFAULT '',
    before_boxes       INTEGER NOT NULL,
    after_boxes        INTEGER NOT NULL,
    before_cbm         REAL NOT NULL,
    after_cbm          REAL NOT NULL,
    before_weight_ton  REAL NOT NULL,
    after_weight_ton   REAL NOT NULL,
    reason             TEXT NOT NULL,
    operator           TEXT NOT NULL,
    created_at         TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_biz_stock_adjustment_stocktake
    ON biz_stock_adjustment(stocktake_id);
CREATE INDEX IF NOT EXISTS idx_biz_stock_adjustment_batch
    ON biz_stock_adjustment(batch_id);
