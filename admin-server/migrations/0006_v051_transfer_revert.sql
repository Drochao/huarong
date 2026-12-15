-- 转仓撤销：状态新增 reverted，补审计字段与反向流水关联。
-- SQLite 无法直接修改 CHECK，重建 biz_transfer。

CREATE TABLE biz_transfer_v051 (
    id                  INTEGER PRIMARY KEY AUTOINCREMENT,
    transfer_no         TEXT NOT NULL UNIQUE,
    transfer_date       TEXT NOT NULL,
    customer_id         INTEGER NOT NULL REFERENCES biz_customer(id),
    source_batch_id     INTEGER NOT NULL REFERENCES biz_batch(id),
    source_batch_no     TEXT NOT NULL,
    source_warehouse_id INTEGER NOT NULL REFERENCES biz_warehouse(id),
    source_slot_id      INTEGER NOT NULL REFERENCES biz_slot(id),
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

INSERT INTO biz_transfer_v051 (
    id, transfer_no, transfer_date, customer_id, source_batch_id, source_batch_no,
    source_warehouse_id, source_slot_id, target_warehouse_id, target_slot_id,
    target_batch_id, target_batch_no, container_no, mark_no, boxes, volume_cbm,
    weight_ton, is_partial, status, slot_over, note, created_at, confirmed_at
)
SELECT id, transfer_no, transfer_date, customer_id, source_batch_id, source_batch_no,
       source_warehouse_id, source_slot_id, target_warehouse_id, target_slot_id,
       target_batch_id, target_batch_no, container_no, mark_no, boxes, volume_cbm,
       weight_ton, is_partial, status, slot_over, note, created_at, confirmed_at
FROM biz_transfer;

DROP TABLE biz_transfer;
ALTER TABLE biz_transfer_v051 RENAME TO biz_transfer;

CREATE INDEX IF NOT EXISTS idx_biz_transfer_source ON biz_transfer(source_batch_id);
CREATE INDEX IF NOT EXISTS idx_biz_transfer_status ON biz_transfer(status);
CREATE INDEX IF NOT EXISTS idx_biz_transfer_container ON biz_transfer(container_no);
CREATE INDEX IF NOT EXISTS idx_biz_transfer_target_batch ON biz_transfer(target_batch_id);
CREATE INDEX IF NOT EXISTS idx_biz_transfer_reverse_of ON biz_transfer(reverse_of_id);
