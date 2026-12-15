-- PRD v2.0 差异对齐：
-- 1) 批次增加「超限」标记：手工选择超出容量/承重的库位时允许入库，但单据标记。
-- 2) 关键写接口幂等：同一 clientRequestId 重复提交返回首次结果。

ALTER TABLE biz_batch ADD COLUMN slot_over INTEGER NOT NULL DEFAULT 0;
CREATE INDEX IF NOT EXISTS idx_biz_batch_slot_over ON biz_batch(slot_over);

CREATE TABLE IF NOT EXISTS biz_idempotency (
    client_request_id TEXT PRIMARY KEY,
    scope             TEXT NOT NULL,
    response_json     TEXT NOT NULL,
    created_at        TEXT NOT NULL
);
