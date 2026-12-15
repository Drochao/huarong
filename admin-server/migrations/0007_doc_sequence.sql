-- v0.5.3：单号序列，避免按行数生成导致的号段空洞与唯一键冲突。
-- 每个「前缀 + 日期」一行，通过 UPSERT 原子递增，天然并发安全。

CREATE TABLE IF NOT EXISTS biz_doc_seq (
    prefix   TEXT NOT NULL,
    seq_date TEXT NOT NULL,
    next_no  INTEGER NOT NULL,
    PRIMARY KEY (prefix, seq_date)
);
