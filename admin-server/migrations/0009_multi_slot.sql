-- v1.0：批次多库位、库位待定、补录标识与来源、单据设备留痕、盘点明细字段。
--
-- 1) biz_batch / biz_outbound / biz_transfer 的库位列由 NOT NULL 改为可空（空 = 库位待定）。
--    sqlx 的 SQLite 迁移固定包一层事务，事务内既不能关外键、也不能删被引用的父表重建，
--    因此这里用 SQLite 官方支持的 writable_schema 方式就地修改建表语句（仅去掉一列的 NOT NULL），
--    再用 writable_schema=RESET 重新加载 schema；数据与索引不受影响。
-- 2) 新增 biz_batch_slot / biz_outbound_slot 两张分摊明细表，老数据按「单库位、全量在上」回填，
--    行为与迁移前完全一致。
-- 3) 补录标识 backfill + 来源 source + 设备码 device_code 均为带默认值的列，老接口无感。

PRAGMA writable_schema = ON;

UPDATE sqlite_master
SET sql = replace(sql, 'NOT NULL REFERENCES biz_slot(id)', 'REFERENCES biz_slot(id)')
WHERE type = 'table' AND name IN ('biz_batch', 'biz_outbound', 'biz_transfer');

PRAGMA writable_schema = RESET;

-- ---------- 补录标识、来源、设备留痕 ----------
ALTER TABLE biz_batch ADD COLUMN backfill INTEGER NOT NULL DEFAULT 0;
ALTER TABLE biz_batch ADD COLUMN source TEXT NOT NULL DEFAULT 'legacy';
ALTER TABLE biz_batch ADD COLUMN device_code TEXT NOT NULL DEFAULT '';
ALTER TABLE biz_outbound ADD COLUMN device_code TEXT NOT NULL DEFAULT '';

-- ---------- 批次库位分摊 ----------
-- 一行 = 该批次在某个库位的数量/体积/重量；slot_id 为空表示「待定」。
CREATE TABLE IF NOT EXISTS biz_batch_slot (
    id                   INTEGER PRIMARY KEY AUTOINCREMENT,
    batch_id             INTEGER NOT NULL REFERENCES biz_batch(id) ON DELETE CASCADE,
    slot_id              INTEGER REFERENCES biz_slot(id),
    boxes                INTEGER NOT NULL DEFAULT 0,
    volume_cbm           REAL NOT NULL DEFAULT 0,
    weight_ton           REAL NOT NULL DEFAULT 0,
    remaining_boxes      INTEGER NOT NULL DEFAULT 0,
    remaining_cbm        REAL NOT NULL DEFAULT 0,
    remaining_weight_ton REAL NOT NULL DEFAULT 0,
    created_at           TEXT NOT NULL DEFAULT '',
    updated_at           TEXT NOT NULL DEFAULT ''
);

CREATE INDEX IF NOT EXISTS idx_biz_batch_slot_batch ON biz_batch_slot(batch_id);
CREATE INDEX IF NOT EXISTS idx_biz_batch_slot_slot ON biz_batch_slot(slot_id);
CREATE INDEX IF NOT EXISTS idx_biz_batch_backfill ON biz_batch(backfill);

-- 老数据兼容：一个批次一行分摊，库位与数量与迁移前一致。
INSERT INTO biz_batch_slot (
    batch_id, slot_id, boxes, volume_cbm, weight_ton,
    remaining_boxes, remaining_cbm, remaining_weight_ton, created_at, updated_at
)
SELECT id, slot_id, boxes, volume_cbm, weight_ton,
       remaining_boxes, remaining_cbm, remaining_weight_ton, created_at, updated_at
FROM biz_batch;

-- ---------- 出库库位分摊：作废按此精确回补 ----------
CREATE TABLE IF NOT EXISTS biz_outbound_slot (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    outbound_id INTEGER NOT NULL REFERENCES biz_outbound(id) ON DELETE CASCADE,
    batch_id    INTEGER NOT NULL REFERENCES biz_batch(id),
    slot_id     INTEGER REFERENCES biz_slot(id),
    boxes       INTEGER NOT NULL DEFAULT 0,
    volume_cbm  REAL NOT NULL DEFAULT 0,
    weight_ton  REAL NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_biz_outbound_slot_out ON biz_outbound_slot(outbound_id);
CREATE INDEX IF NOT EXISTS idx_biz_outbound_slot_batch ON biz_outbound_slot(batch_id);

INSERT INTO biz_outbound_slot (outbound_id, batch_id, slot_id, boxes, volume_cbm, weight_ton)
SELECT o.id, o.batch_id, b.slot_id, o.boxes, o.volume_cbm, o.weight_ton
FROM biz_outbound o JOIN biz_batch b ON b.id = o.batch_id;

-- ---------- 盘点明细：库位粒度 + 正常/不符 + 说明 ----------
ALTER TABLE biz_stocktake_item ADD COLUMN slot_id INTEGER;
ALTER TABLE biz_stocktake_item ADD COLUMN actual_slot_id INTEGER;
ALTER TABLE biz_stocktake_item ADD COLUMN result TEXT NOT NULL DEFAULT 'normal';
ALTER TABLE biz_stocktake_item ADD COLUMN note TEXT NOT NULL DEFAULT '';

UPDATE biz_stocktake_item
SET slot_id = (SELECT b.slot_id FROM biz_batch b WHERE b.id = biz_stocktake_item.batch_id)
WHERE slot_id IS NULL;
