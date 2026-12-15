-- 角色口径从 admin/operator 收敛为 admin/clerk。
-- SQLite 不支持修改 CHECK 约束，只能重建表；旧数据中非 admin 的角色一律映射为 clerk。
CREATE TABLE sys_user_v2 (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    username      TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    display_name  TEXT NOT NULL,
    role          TEXT NOT NULL DEFAULT 'clerk' CHECK (role IN ('admin', 'clerk')),
    status        TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'disabled')),
    created_at    TEXT NOT NULL,
    updated_at    TEXT NOT NULL
);

INSERT INTO sys_user_v2
    (id, username, password_hash, display_name, role, status, created_at, updated_at)
SELECT id, username, password_hash, display_name,
       CASE WHEN role = 'admin' THEN 'admin' ELSE 'clerk' END,
       status, created_at, updated_at
FROM sys_user;

DROP TABLE sys_user;

ALTER TABLE sys_user_v2 RENAME TO sys_user;
