-- v0.5.0：业务员、唛头档案、部分转仓、杂费应付与部分核销、登录锁定。

CREATE TABLE IF NOT EXISTS biz_salesperson (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    code       TEXT NOT NULL UNIQUE,
    name       TEXT NOT NULL UNIQUE,
    phone      TEXT NOT NULL DEFAULT '',
    status     TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'disabled')),
    note       TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS biz_mark (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    short_code     TEXT NOT NULL UNIQUE,
    customer_id    INTEGER NOT NULL REFERENCES biz_customer(id),
    salesperson_id INTEGER REFERENCES biz_salesperson(id) ON DELETE SET NULL,
    mark_text      TEXT NOT NULL,
    usage_note     TEXT NOT NULL DEFAULT '',
    container_no   TEXT NOT NULL DEFAULT '',
    status         TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'disabled')),
    created_at     TEXT NOT NULL,
    updated_at     TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_biz_mark_customer ON biz_mark(customer_id);
CREATE INDEX IF NOT EXISTS idx_biz_mark_salesperson ON biz_mark(salesperson_id);

-- 批次关联唛头档案与业务员；mark_no 仍保留短码快照，历史单据不因改唛头回写。
ALTER TABLE biz_batch ADD COLUMN mark_id INTEGER;
ALTER TABLE biz_batch ADD COLUMN salesperson_id INTEGER;
CREATE INDEX IF NOT EXISTS idx_biz_batch_mark ON biz_batch(mark_id);
CREATE INDEX IF NOT EXISTS idx_biz_batch_salesperson ON biz_batch(salesperson_id);

CREATE TABLE IF NOT EXISTS biz_transfer (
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
    status              TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'confirmed', 'cancelled')),
    slot_over           INTEGER NOT NULL DEFAULT 0 CHECK (slot_over IN (0, 1)),
    note                TEXT NOT NULL DEFAULT '',
    created_at          TEXT NOT NULL,
    confirmed_at        TEXT
);

CREATE INDEX IF NOT EXISTS idx_biz_transfer_source ON biz_transfer(source_batch_id);
CREATE INDEX IF NOT EXISTS idx_biz_transfer_status ON biz_transfer(status);
CREATE INDEX IF NOT EXISTS idx_biz_transfer_container ON biz_transfer(container_no);

-- 杂费：应收 / 应付方向、供应商、按金额部分核销。paid 仍表示整笔结清。
ALTER TABLE biz_fee ADD COLUMN direction TEXT NOT NULL DEFAULT 'receivable';
ALTER TABLE biz_fee ADD COLUMN supplier TEXT NOT NULL DEFAULT '';
ALTER TABLE biz_fee ADD COLUMN paid_amount REAL NOT NULL DEFAULT 0;
UPDATE biz_fee SET paid_amount = CASE WHEN paid = 1 THEN amount ELSE 0 END;

CREATE INDEX IF NOT EXISTS idx_biz_fee_direction ON biz_fee(direction);

-- 登录失败计数与锁定、账号停用时间。
ALTER TABLE sys_user ADD COLUMN failed_attempts INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sys_user ADD COLUMN locked_until TEXT;
ALTER TABLE sys_user ADD COLUMN disabled_at TEXT;
