-- no-transaction
-- v1.0：批次多库位、库位待定、补录标识与来源、单据设备留痕、盘点明细字段。
-- 1) 批次/出库/转仓的库位列改为可空（可空 = 库位待定），SQLite 只能重建表。
-- 2) 新增 biz_batch_slot / biz_outbound_slot 两张分摊明细表；老数据按「单库位、全量在上」
--    回填，行为与迁移前完全一致。
-- 3) 补录标识 backfill + 来源 source、设备码 device_code 均为带默认值的可空列，老接口不受影响。
--
-- 说明：sqlx 的 SQLite 迁移总会包一层事务，因此这里用 defer_foreign_keys 延迟外键校验，
-- 让「建新表 → 拷数据 → 删旧表 → 改名」在同一事务内完成。

PRAGMA defer_foreign_keys = ON;

-- ---------- 批次 ----------
CREATE TABLE biz_batch_v9 (
    id                   INTEGER PRIMARY KEY AUTOINCREMENT,
    batch_no             TEXT NOT NULL UNIQUE,
    customer_id          INTEGER NOT NULL REFERENCES biz_customer(id),
    product_id           INTEGER NOT NULL REFERENCES biz_product(id),
    warehouse_id         INTEGER NOT NULL REFERENCES biz_warehouse(id),
    slot_id              INTEGER REFERENCES biz_slot(id),
    container_no         TEXT NOT NULL DEFAULT '',
    mark_no              TEXT NOT NULL DEFAULT '',
    rate_id              INTEGER,
    billing_unit         TEXT NOT NULL DEFAULT 'cbm_day',
    unit_price           REAL NOT NULL DEFAULT 0,
    free_days            INTEGER NOT NULL DEFAULT 0,
    boxes                INTEGER NOT NULL DEFAULT 0,
    volume_cbm           REAL NOT NULL DEFAULT 0,
    weight_ton           REAL NOT NULL DEFAULT 0,
    remaining_boxes      INTEGER NOT NULL DEFAULT 0,
    remaining_cbm        REAL NOT NULL DEFAULT 0,
    remaining_weight_ton REAL NOT NULL DEFAULT 0,
    status               TEXT NOT NULL DEFAULT 'confirmed'
                         CHECK (status IN ('draft', 'confirmed', 'void')),
    inbound_at           TEXT NOT NULL,
    created_at           TEXT NOT NULL,
    updated_at           TEXT NOT NULL,
    mark_id              INTEGER,
    salesperson_id       INTEGER,
    slot_over            INTEGER NOT NULL DEFAULT 0,
    backfill             INTEGER NOT NULL DEFAULT 0 CHECK (backfill IN (0, 1)),
    source               TEXT NOT NULL DEFAULT 'legacy',
    device_code          TEXT NOT NULL DEFAULT ''
);

INSERT INTO biz_batch_v9 (
    id, batch_no, customer_id, product_id, warehouse_id, slot_id, container_no, mark_no,
    rate_id, billing_unit, unit_price, free_days, boxes, volume_cbm, weight_ton,
    remaining_boxes, remaining_cbm, remaining_weight_ton, status, inbound_at, created_at,
    updated_at, mark_id, salesperson_id, slot_over, backfill, source, device_code
)
SELECT id, batch_no, customer_id, product_id, warehouse_id, slot_id, container_no, mark_no,
       rate_id, billing_unit, unit_price, free_days, boxes, volume_cbm, weight_ton,
       remaining_boxes, remaining_cbm, remaining_weight_ton, status, inbound_at, created_at,
       updated_at, mark_id, salesperson_id, COALESCE(slot_over, 0), 0, 'legacy', ''
FROM biz_batch;

DROP TABLE biz_batch;
ALTER TABLE biz_batch_v9 RENAME TO biz_batch;

CREATE INDEX IF NOT EXISTS idx_biz_batch_customer ON biz_batch(customer_id);
CREATE INDEX IF NOT EXISTS idx_biz_batch_status ON biz_batch(status);
CREATE INDEX IF NOT EXISTS idx_biz_batch_mark ON biz_batch(mark_id);
CREATE INDEX IF NOT EXISTS idx_biz_batch_salesperson ON biz_batch(salesperson_id);
CREATE INDEX IF NOT EXISTS idx_biz_batch_slot_over ON biz_batch(slot_over);
CREATE INDEX IF NOT EXISTS idx_biz_batch_backfill ON biz_batch(backfill);

-- 批次库位分摊：一行 = 该批次在某个库位的数量/体积/重量；slot_id 为空表示「待定」。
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

-- 老数据兼容：一个批次一行分摊，库位与数量与迁移前一致。
INSERT INTO biz_batch_slot (
    batch_id, slot_id, boxes, volume_cbm, weight_ton,
    remaining_boxes, remaining_cbm, remaining_weight_ton, created_at, updated_at
)
SELECT id, slot_id, boxes, volume_cbm, weight_ton,
       remaining_boxes, remaining_cbm, remaining_weight_ton, created_at, updated_at
FROM biz_batch;

-- ---------- 出库 ----------
CREATE TABLE biz_outbound_v9 (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    out_no          TEXT NOT NULL UNIQUE,
    batch_id        INTEGER NOT NULL REFERENCES biz_batch(id),
    customer_id     INTEGER NOT NULL REFERENCES biz_customer(id),
    product_id      INTEGER NOT NULL REFERENCES biz_product(id),
    warehouse_id    INTEGER NOT NULL REFERENCES biz_warehouse(id),
    slot_id         INTEGER REFERENCES biz_slot(id),
    boxes           INTEGER NOT NULL DEFAULT 0,
    volume_cbm      REAL NOT NULL DEFAULT 0,
    weight_ton      REAL NOT NULL DEFAULT 0,
    rent            REAL NOT NULL DEFAULT 0,
    is_partial      INTEGER NOT NULL DEFAULT 0 CHECK (is_partial IN (0, 1)),
    charge_days     INTEGER NOT NULL DEFAULT 0,
    days            INTEGER NOT NULL DEFAULT 0,
    status          TEXT NOT NULL DEFAULT 'confirmed'
                    CHECK (status IN ('draft', 'confirmed', 'void')),
    out_at          TEXT NOT NULL,
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL,
    voided_at       TEXT,
    settle_override REAL,
    override_by     TEXT NOT NULL DEFAULT '',
    override_reason TEXT NOT NULL DEFAULT '',
    override_at     TEXT,
    device_code     TEXT NOT NULL DEFAULT ''
);

INSERT INTO biz_outbound_v9 (
    id, out_no, batch_id, customer_id, product_id, warehouse_id, slot_id, boxes, volume_cbm,
    weight_ton, rent, is_partial, charge_days, days, status, out_at, created_at, updated_at,
    voided_at, settle_override, override_by, override_reason, override_at, device_code
)
SELECT id, out_no, batch_id, customer_id, product_id, warehouse_id, slot_id, boxes, volume_cbm,
       weight_ton, rent, is_partial, charge_days, days, status, out_at, created_at, updated_at,
       voided_at, settle_override, override_by, override_reason, override_at, ''
FROM biz_outbound;

DROP TABLE biz_outbound;
ALTER TABLE biz_outbound_v9 RENAME TO biz_outbound;

CREATE INDEX IF NOT EXISTS idx_biz_outbound_batch ON biz_outbound(batch_id);
CREATE INDEX IF NOT EXISTS idx_biz_outbound_out_at ON biz_outbound(out_at);
CREATE INDEX IF NOT EXISTS idx_biz_outbound_customer ON biz_outbound(customer_id);

-- 出库库位分摊：作废时按此精确回补；迁移前的老单据按批次单库位回填。
CREATE TABLE IF NOT EXISTS biz_outbound_slot (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    outbound_id INTEGER NOT NULL REFERENCES biz_outbound(id) ON DELETE CASCADE,
    batch_id   INTEGER NOT NULL REFERENCES biz_batch(id),
    slot_id    INTEGER REFERENCES biz_slot(id),
    boxes      INTEGER NOT NULL DEFAULT 0,
    volume_cbm REAL NOT NULL DEFAULT 0,
    weight_ton REAL NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_biz_outbound_slot_out ON biz_outbound_slot(outbound_id);
CREATE INDEX IF NOT EXISTS idx_biz_outbound_slot_batch ON biz_outbound_slot(batch_id);

INSERT INTO biz_outbound_slot (outbound_id, batch_id, slot_id, boxes, volume_cbm, weight_ton)
SELECT o.id, o.batch_id, b.slot_id, o.boxes, o.volume_cbm, o.weight_ton
FROM biz_outbound o JOIN biz_batch b ON b.id = o.batch_id;

-- ---------- 转仓 ----------
CREATE TABLE biz_transfer_v9 (
    id                  INTEGER PRIMARY KEY AUTOINCREMENT,
    transfer_no         TEXT NOT NULL UNIQUE,
    transfer_date       TEXT NOT NULL,
    customer_id         INTEGER NOT NULL REFERENCES biz_customer(id),
    source_batch_id     INTEGER NOT NULL REFERENCES biz_batch(id),
    source_batch_no     TEXT NOT NULL,
    source_warehouse_id INTEGER NOT NULL REFERENCES biz_warehouse(id),
    source_slot_id      INTEGER REFERENCES biz_slot(id),
    target_warehouse_id INTEGER NOT NULL REFERENCES biz_warehouse(id),
    target_slot_id      INTEGER REFERENCES biz_slot(id),
    target_batch_id     INTEGER REFERENCES biz_batch(id),
    target_batch_no     TEXT,
    container_no        TEXT NOT NULL DEFAULT '',
    mark_no             TEXT NOT NULL DEFAULT '',
    boxes               INTEGER NOT NULL DEFAULT 0,
    volume_cbm          REAL NOT NULL DEFAULT 0,
    weight_ton          REAL NOT NULL DEFAULT 0,
    is_partial          INTEGER NOT NULL DEFAULT 0 CHECK (is_partial IN (0, 1)),
    status              TEXT NOT NULL DEFAULT 'pending'
                        CHECK (status IN ('pending', 'confirmed', 'cancelled', 'reverted')),
    slot_over           INTEGER NOT NULL DEFAULT 0 CHECK (slot_over IN (0, 1)),
    note                TEXT NOT NULL DEFAULT '',
    created_at          TEXT NOT NULL,
    confirmed_at        TEXT,
    reverted_at         TEXT,
    reverted_by         TEXT,
    revert_reason       TEXT NOT NULL DEFAULT '',
    reverse_of_id       INTEGER
);

INSERT INTO biz_transfer_v9 (
    id, transfer_no, transfer_date, customer_id, source_batch_id, source_batch_no,
    source_warehouse_id, source_slot_id, target_warehouse_id, target_slot_id, target_batch_id,
    target_batch_no, container_no, mark_no, boxes, volume_cbm, weight_ton, is_partial, status,
    slot_over, note, created_at, confirmed_at, reverted_at, reverted_by, revert_reason,
    reverse_of_id
)
SELECT id, transfer_no, transfer_date, customer_id, source_batch_id, source_batch_no,
       source_warehouse_id, source_slot_id, target_warehouse_id, target_slot_id, target_batch_id,
       target_batch_no, container_no, mark_no, boxes, volume_cbm, weight_ton, is_partial, status,
       slot_over, note, created_at, confirmed_at, reverted_at, reverted_by, revert_reason,
       reverse_of_id
FROM biz_transfer;

DROP TABLE biz_transfer;
ALTER TABLE biz_transfer_v9 RENAME TO biz_transfer;

CREATE INDEX IF NOT EXISTS idx_biz_transfer_source ON biz_transfer(source_batch_id);
CREATE INDEX IF NOT EXISTS idx_biz_transfer_status ON biz_transfer(status);
CREATE INDEX IF NOT EXISTS idx_biz_transfer_container ON biz_transfer(container_no);
CREATE INDEX IF NOT EXISTS idx_biz_transfer_target_batch ON biz_transfer(target_batch_id);
CREATE INDEX IF NOT EXISTS idx_biz_transfer_reverse_of ON biz_transfer(reverse_of_id);

-- ---------- 盘点明细：库位粒度 + 正常/不符 + 说明 ----------
ALTER TABLE biz_stocktake_item ADD COLUMN slot_id INTEGER;
ALTER TABLE biz_stocktake_item ADD COLUMN actual_slot_id INTEGER;
ALTER TABLE biz_stocktake_item ADD COLUMN result TEXT NOT NULL DEFAULT 'normal';
ALTER TABLE biz_stocktake_item ADD COLUMN note TEXT NOT NULL DEFAULT '';

UPDATE biz_stocktake_item
SET slot_id = (SELECT b.slot_id FROM biz_batch b WHERE b.id = biz_stocktake_item.batch_id)
WHERE slot_id IS NULL;
