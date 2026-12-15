-- 对账「出库明细」：结算金额覆盖（一口价）、单笔收款与软撤销、本单杂费。
-- 系统仓租仍由出库时锁定，覆盖只改结算金额，差额单独计算。

ALTER TABLE biz_outbound ADD COLUMN settle_override REAL;
ALTER TABLE biz_outbound ADD COLUMN override_by TEXT NOT NULL DEFAULT '';
ALTER TABLE biz_outbound ADD COLUMN override_reason TEXT NOT NULL DEFAULT '';
ALTER TABLE biz_outbound ADD COLUMN override_at TEXT;

-- 收款记录：一张出库单可多次收款；撤销为软撤销，保留时间与操作人。
CREATE TABLE IF NOT EXISTS biz_receipt (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    outbound_id INTEGER NOT NULL REFERENCES biz_outbound(id),
    amount      REAL NOT NULL DEFAULT 0,
    paid_at     TEXT NOT NULL,
    paid_by     TEXT NOT NULL DEFAULT '',
    reversed_at TEXT,
    reversed_by TEXT,
    created_at  TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_biz_receipt_outbound ON biz_receipt(outbound_id);

-- 杂费可挂到具体出库单，计入「本单杂费」；不挂单时仍为客户级杂费。
ALTER TABLE biz_fee ADD COLUMN outbound_id INTEGER REFERENCES biz_outbound(id);

CREATE INDEX IF NOT EXISTS idx_biz_fee_outbound ON biz_fee(outbound_id);
