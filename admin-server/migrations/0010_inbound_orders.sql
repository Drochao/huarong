-- v0.11.0：入库单实体，一张入库单归集多个批次；入库杂费挂到入库单。
--
-- 1) 新增 biz_inbound_order（入库单头），biz_batch / biz_fee 各加可空 inbound_id。
--    两列都可空，因此旧代码可直接忽略本迁移写入的数据。
-- 2) 历史 category='in' 杂费按 ref_no = biz_batch.batch_no 回填：命中的批次各补一张
--    「RK-<批次号>」历史入库单，未命中的杂费 inbound_id 保持 NULL。
-- 3) biz_fee_backfill_log 逐条记录命中/未命中，未命中清单可直接 SQL 导出。

CREATE TABLE IF NOT EXISTS biz_inbound_order (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    inbound_no   TEXT NOT NULL UNIQUE,
    customer_id  INTEGER NOT NULL REFERENCES biz_customer(id),
    warehouse_id INTEGER NOT NULL REFERENCES biz_warehouse(id),
    inbound_at   TEXT NOT NULL,
    status       TEXT NOT NULL DEFAULT 'confirmed' CHECK (status IN ('draft', 'confirmed', 'void')),
    source       TEXT NOT NULL DEFAULT 'office',
    device_code  TEXT NOT NULL DEFAULT '',
    note         TEXT NOT NULL DEFAULT '',
    created_at   TEXT NOT NULL,
    updated_at   TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_biz_inbound_order_customer ON biz_inbound_order(customer_id);
CREATE INDEX IF NOT EXISTS idx_biz_inbound_order_inbound_at ON biz_inbound_order(inbound_at);

ALTER TABLE biz_batch ADD COLUMN inbound_id INTEGER REFERENCES biz_inbound_order(id);
ALTER TABLE biz_fee   ADD COLUMN inbound_id INTEGER REFERENCES biz_inbound_order(id);

CREATE INDEX IF NOT EXISTS idx_biz_batch_inbound ON biz_batch(inbound_id);
CREATE INDEX IF NOT EXISTS idx_biz_fee_inbound   ON biz_fee(inbound_id);

CREATE TABLE IF NOT EXISTS biz_fee_backfill_log (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    migration  TEXT NOT NULL,
    fee_id     INTEGER NOT NULL,
    ref_no     TEXT NOT NULL DEFAULT '',
    category   TEXT NOT NULL DEFAULT '',
    batch_id   INTEGER,
    inbound_id INTEGER,
    result     TEXT NOT NULL CHECK (result IN ('matched', 'unmatched')),
    note       TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT ''
);

CREATE INDEX IF NOT EXISTS idx_biz_fee_backfill_log_result
    ON biz_fee_backfill_log(migration, result);

-- ---------- 回填：被入库杂费命中的批次各建一张历史入库单 ----------
INSERT INTO biz_inbound_order (
    inbound_no, customer_id, warehouse_id, inbound_at, status,
    source, device_code, note, created_at, updated_at
)
SELECT 'RK-' || b.batch_no, b.customer_id, b.warehouse_id, b.inbound_at,
       CASE WHEN b.status = 'void' THEN 'void' ELSE 'confirmed' END,
       'legacy', '', '历史批次回填', b.created_at, b.created_at
FROM biz_batch b
WHERE EXISTS (SELECT 1 FROM biz_fee f WHERE f.category = 'in' AND f.ref_no = b.batch_no)
  AND NOT EXISTS (
      SELECT 1 FROM biz_inbound_order o WHERE o.inbound_no = 'RK-' || b.batch_no
  );

UPDATE biz_batch
SET inbound_id = (
    SELECT o.id FROM biz_inbound_order o WHERE o.inbound_no = 'RK-' || biz_batch.batch_no
)
WHERE inbound_id IS NULL
  AND EXISTS (SELECT 1 FROM biz_fee f WHERE f.category = 'in' AND f.ref_no = biz_batch.batch_no);

-- ---------- 回填：入库杂费挂到命中批次的入库单 ----------
UPDATE biz_fee
SET inbound_id = (
    SELECT b.inbound_id FROM biz_batch b WHERE b.batch_no = biz_fee.ref_no
)
WHERE category = 'in'
  AND inbound_id IS NULL
  AND EXISTS (
      SELECT 1 FROM biz_batch b WHERE b.batch_no = biz_fee.ref_no AND b.inbound_id IS NOT NULL
  );

-- ---------- 回填清单：命中 / 未命中逐条留痕 ----------
INSERT INTO biz_fee_backfill_log (
    migration, fee_id, ref_no, category, batch_id, inbound_id, result, note, created_at
)
SELECT '0010', f.id, f.ref_no, f.category,
       (SELECT b.id FROM biz_batch b WHERE b.batch_no = f.ref_no),
       f.inbound_id,
       CASE WHEN f.inbound_id IS NULL THEN 'unmatched' ELSE 'matched' END,
       CASE WHEN f.inbound_id IS NULL
            THEN 'ref_no 未匹配到批次，inbound_id 留空'
            ELSE '' END,
       f.created_at
FROM biz_fee f
WHERE f.category = 'in';
