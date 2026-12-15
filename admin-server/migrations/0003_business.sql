-- 业务模块：客户费率、品名、仓库库位、出入库、库存、盘点、杂费、设备。
-- 金额一律 REAL + round2；日期一律 yyyy-MM-dd 文本。

CREATE TABLE IF NOT EXISTS biz_customer (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    code       TEXT NOT NULL UNIQUE,
    name       TEXT NOT NULL,
    alias      TEXT NOT NULL DEFAULT '',
    contact    TEXT NOT NULL DEFAULT '',
    phone      TEXT NOT NULL DEFAULT '',
    status     TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'disabled')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS biz_customer_rate (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    customer_id  INTEGER NOT NULL REFERENCES biz_customer(id) ON DELETE CASCADE,
    name         TEXT NOT NULL,
    unit_price   REAL NOT NULL DEFAULT 0,
    free_days    INTEGER NOT NULL DEFAULT 0,
    billing_unit TEXT NOT NULL DEFAULT 'cbm_day' CHECK (billing_unit IN ('cbm_day', 'ton_day')),
    is_default   INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1)),
    status       TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'disabled')),
    created_at   TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_biz_customer_rate_customer ON biz_customer_rate(customer_id);

CREATE TABLE IF NOT EXISTS biz_product (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    code         TEXT NOT NULL UNIQUE,
    name         TEXT NOT NULL,
    spec         TEXT NOT NULL DEFAULT '',
    density      REAL NOT NULL DEFAULT 0.3,
    billing_unit TEXT NOT NULL DEFAULT 'cbm_day' CHECK (billing_unit IN ('cbm_day', 'ton_day')),
    status       TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'disabled')),
    created_at   TEXT NOT NULL,
    updated_at   TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS biz_warehouse (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    code       TEXT NOT NULL UNIQUE,
    name       TEXT NOT NULL,
    address    TEXT NOT NULL DEFAULT '',
    status     TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'disabled')),
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS biz_slot (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    warehouse_id    INTEGER NOT NULL REFERENCES biz_warehouse(id) ON DELETE CASCADE,
    code            TEXT NOT NULL,
    capacity_cbm    REAL NOT NULL DEFAULT 0,
    max_weight_ton  REAL NOT NULL DEFAULT 0,
    used_cbm        REAL NOT NULL DEFAULT 0,
    used_weight_ton REAL NOT NULL DEFAULT 0,
    status          TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'disabled')),
    UNIQUE (warehouse_id, code)
);

CREATE INDEX IF NOT EXISTS idx_biz_slot_warehouse ON biz_slot(warehouse_id);

CREATE TABLE IF NOT EXISTS biz_batch (
    id                 INTEGER PRIMARY KEY AUTOINCREMENT,
    batch_no           TEXT NOT NULL UNIQUE,
    customer_id        INTEGER NOT NULL REFERENCES biz_customer(id),
    product_id         INTEGER NOT NULL REFERENCES biz_product(id),
    warehouse_id       INTEGER NOT NULL REFERENCES biz_warehouse(id),
    slot_id            INTEGER NOT NULL REFERENCES biz_slot(id),
    container_no       TEXT NOT NULL DEFAULT '',
    mark_no            TEXT NOT NULL DEFAULT '',
    rate_id            INTEGER,
    billing_unit       TEXT NOT NULL DEFAULT 'cbm_day',
    unit_price         REAL NOT NULL DEFAULT 0,
    free_days          INTEGER NOT NULL DEFAULT 0,
    boxes              INTEGER NOT NULL DEFAULT 0,
    volume_cbm         REAL NOT NULL DEFAULT 0,
    weight_ton         REAL NOT NULL DEFAULT 0,
    remaining_boxes    INTEGER NOT NULL DEFAULT 0,
    remaining_cbm      REAL NOT NULL DEFAULT 0,
    remaining_weight_ton REAL NOT NULL DEFAULT 0,
    status             TEXT NOT NULL DEFAULT 'confirmed' CHECK (status IN ('draft', 'confirmed', 'void')),
    inbound_at         TEXT NOT NULL,
    created_at         TEXT NOT NULL,
    updated_at         TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_biz_batch_customer ON biz_batch(customer_id);
CREATE INDEX IF NOT EXISTS idx_biz_batch_status ON biz_batch(status);

CREATE TABLE IF NOT EXISTS biz_outbound (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    out_no     TEXT NOT NULL UNIQUE,
    batch_id   INTEGER NOT NULL REFERENCES biz_batch(id),
    customer_id INTEGER NOT NULL REFERENCES biz_customer(id),
    product_id INTEGER NOT NULL REFERENCES biz_product(id),
    warehouse_id INTEGER NOT NULL REFERENCES biz_warehouse(id),
    slot_id    INTEGER NOT NULL REFERENCES biz_slot(id),
    boxes      INTEGER NOT NULL DEFAULT 0,
    volume_cbm REAL NOT NULL DEFAULT 0,
    weight_ton REAL NOT NULL DEFAULT 0,
    rent       REAL NOT NULL DEFAULT 0,
    is_partial INTEGER NOT NULL DEFAULT 0 CHECK (is_partial IN (0, 1)),
    charge_days INTEGER NOT NULL DEFAULT 0,
    days       INTEGER NOT NULL DEFAULT 0,
    status     TEXT NOT NULL DEFAULT 'confirmed' CHECK (status IN ('draft', 'confirmed', 'void')),
    out_at     TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    voided_at  TEXT
);

CREATE INDEX IF NOT EXISTS idx_biz_outbound_batch ON biz_outbound(batch_id);
CREATE INDEX IF NOT EXISTS idx_biz_outbound_out_at ON biz_outbound(out_at);
CREATE INDEX IF NOT EXISTS idx_biz_outbound_customer ON biz_outbound(customer_id);

CREATE TABLE IF NOT EXISTS biz_stocktake (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    stocktake_no  TEXT NOT NULL UNIQUE,
    warehouse_id  INTEGER NOT NULL REFERENCES biz_warehouse(id),
    status        TEXT NOT NULL DEFAULT 'locked' CHECK (status IN ('locked', 'finished', 'void')),
    note          TEXT NOT NULL DEFAULT '',
    locked_at     TEXT NOT NULL,
    finished_at   TEXT,
    created_at    TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS biz_stocktake_item (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    stocktake_id INTEGER NOT NULL REFERENCES biz_stocktake(id) ON DELETE CASCADE,
    batch_id     INTEGER NOT NULL REFERENCES biz_batch(id),
    book_boxes   INTEGER NOT NULL DEFAULT 0,
    actual_boxes INTEGER NOT NULL DEFAULT 0,
    diff_boxes   INTEGER NOT NULL DEFAULT 0,
    book_cbm     REAL NOT NULL DEFAULT 0,
    actual_cbm   REAL NOT NULL DEFAULT 0,
    diff_cbm     REAL NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_biz_stocktake_item_stocktake ON biz_stocktake_item(stocktake_id);

CREATE TABLE IF NOT EXISTS biz_fee (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    fee_no      TEXT NOT NULL UNIQUE,
    customer_id INTEGER NOT NULL REFERENCES biz_customer(id),
    category    TEXT NOT NULL DEFAULT 'other' CHECK (category IN ('in', 'out', 'other')),
    item        TEXT NOT NULL,
    amount      REAL NOT NULL DEFAULT 0,
    paid        INTEGER NOT NULL DEFAULT 0 CHECK (paid IN (0, 1)),
    fee_date    TEXT NOT NULL,
    ref_no      TEXT NOT NULL DEFAULT '',
    note        TEXT NOT NULL DEFAULT '',
    created_at  TEXT NOT NULL,
    settle_ref  TEXT,
    settle_date TEXT
);

CREATE INDEX IF NOT EXISTS idx_biz_fee_customer_paid ON biz_fee(customer_id, paid);
CREATE INDEX IF NOT EXISTS idx_biz_fee_date ON biz_fee(fee_date);

CREATE TABLE IF NOT EXISTS biz_device (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    device_no    TEXT NOT NULL UNIQUE,
    warehouse_id INTEGER REFERENCES biz_warehouse(id) ON DELETE SET NULL,
    status       TEXT NOT NULL DEFAULT 'unbound' CHECK (status IN ('bound', 'unbound')),
    bound_at     TEXT,
    created_at   TEXT NOT NULL
);
