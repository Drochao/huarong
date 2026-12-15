# 管理后台 MVP 骨架启动说明

对应架构方案 v1.4：Rust + Axum + SQLx + SQLite / Vue 3 + TypeScript + Element Plus。
本轮只验证技术栈节奏，不接真实业务数据，不做权限矩阵和部署。

## 1. 代码位置

```text
admin-server/                 Rust 后端
  Cargo.toml
  migrations/0001_init.sql    SQLite 迁移
  src/main.rs                 启动、迁移、初始化管理员
  src/app.rs                  Axum Router、/health、/ready
  src/auth.rs                 登录/登出、会话 Cookie、CSRF、Argon2id
  src/db.rs                   SQLite 连接池与 PRAGMA
  src/error.rs                统一错误响应

admin-web/                    Vue 3 前端
  src/views/LoginView.vue     登录页
  src/views/DashboardView.vue 库存看板占位页
  src/stores/auth.ts          登录态
  src/api/http.ts             fetch 封装、CSRF、错误提示
  vite.config.ts              /api 代理到 127.0.0.1:8080
```

## 2. 环境要求

- Rust 1.85+（本机验证用 1.96.0）
- C 编译器（SQLx bundled SQLite 需要；本机为 gcc 14）
- Node.js 20+、npm 10+（本机验证用 Node 22 / npm 10）
- 不需要 MySQL、Redis、Docker、JRE

## 3. 启动后端

```bash
cd admin-server
cargo build
BIND_ADDR=127.0.0.1:8080 \
DATABASE_URL=sqlite://data/huarong.db \
COOKIE_SECURE=false \
ADMIN_PASSWORD='请替换为生产强口令' \
cargo run
```

首次启动会：

1. 创建 `admin-server/data/huarong.db`；
2. 执行 `migrations/` 下的全部迁移；
3. **仅当 `sys_user` 为空**时，创建管理员 `admin`，口令取 `ADMIN_PASSWORD`（Argon2id 哈希）。

> 生产环境必须显式设置 `ADMIN_PASSWORD`。默认口令只在本地空库首次启动时兜底，不会覆盖已有账号，也不应在生产沿用。

默认地址：`http://127.0.0.1:8080`

健康检查：

```bash
curl -s http://127.0.0.1:8080/health
curl -s http://127.0.0.1:8080/ready
```

重置本地演示数据：

```bash
# 先停掉后端
rm -rf admin-server/data
# 再按上面的命令启动
```

环境变量：

| 变量 | 默认值 | 说明 |
|---|---|---|
| `BIND_ADDR` | `127.0.0.1:8080` | 后端监听地址 |
| `DATABASE_URL` | `sqlite://data/huarong.db` | SQLite 文件 |
| `COOKIE_SECURE` | `false` | 本地 HTTP 用 false；生产 HTTPS 必须 true |
| `ADMIN_PASSWORD` | `admin12345`（仅本地兜底） | 仅在空库首次启动时用于创建 `admin`；生产必须显式覆盖 |
| `SESSION_HOURS` | `8` | 会话有效期 |

## 4. 启动前端

```bash
cd admin-web
npm install
npm run dev
```

打开：`http://127.0.0.1:5173/login`

登录账号：本地空库首次启动时由你设置的 `ADMIN_PASSWORD` 决定；生产环境口令同样只由该环境变量决定。

### 演示库种子账号（仅演示库）

`admin-server/src/bin/seed.rs` 会写入 `admin`（口令取 `ADMIN_PASSWORD`，未设置时兜底 `admin12345`）和 `clerk / clerk12345`。这些账号**仅用于演示库**，不要在真实生产库执行 seed，也不要把演示口令带到生产。

Vite 把 `/api`、`/health`、`/ready` 代理到 `127.0.0.1:8080`，所以浏览器同源，不需要 CORS。

## 5. 构建校验

```bash
cd admin-server
cargo build
cargo build --release

cd ../admin-web
npm run build
```

前端构建产物在 `admin-web/dist/`。

## 6. 已验证的接口

| 方法 | 路径 | 说明 |
|---|---|---|
| GET | `/health` | 进程存活，不查库 |
| GET | `/ready` | `SELECT 1` 检查 SQLite |
| POST | `/api/v1/auth/login` | 用户名/密码，成功设置会话 Cookie 与 CSRF Cookie |
| GET | `/api/v1/auth/me` | 需要会话 Cookie |
| POST | `/api/v1/auth/logout` | 需要会话 Cookie + `X-CSRF-Token` |

curl 验证 CSRF：

```bash
curl -c /tmp/cj.txt -H 'Content-Type: application/json' \
  -d "{\"username\":\"admin\",\"password\":\"${ADMIN_PASSWORD}\"}" \
  http://127.0.0.1:8080/api/v1/auth/login

CSRF=$(awk '$6=="huarong_csrf"{print $7}' /tmp/cj.txt)
curl -b /tmp/cj.txt -H "X-CSRF-Token: $CSRF" -X POST \
  http://127.0.0.1:8080/api/v1/auth/logout
```

## 7. 已完成 / 未完成

已完成：

- 前后端分目录，统一启动说明；
- SQLite 迁移与连接池（WAL、busy_timeout、foreign_keys、synchronous=NORMAL）；
- 首次启动初始化管理员，Argon2id 哈希；
- 登录 / 登出 / 当前用户接口；
- 会话 Cookie（HttpOnly、SameSite=Lax）与 CSRF 双提交校验；
- `/health`、`/ready`；
- 登录页、库存看板占位页、错误提示、登出；
- `cargo build`、`cargo build --release`、`npm run build` 通过；
- 浏览器实测：登录 → 看板 → 登出。

未完成（本轮明确不做）：

- 真实库存/出入库/仓租数据与接口；
- 权限矩阵、用户管理、改密、登录限流/锁定；
- 请求 ID、审计日志、分页/导出；
- 单元测试/集成测试；
- Nginx、systemd、TLS、部署脚本；
- Redis、Docker、多实例。

## 8. 本地安全注意

- 首次空库才会创建默认管理员，生产口令由 `ADMIN_PASSWORD` 决定；上线前必须显式设置强口令或删除默认账号。
- `seed` 脚本中的演示账号与口令仅用于演示库，禁止在真实生产库执行。
- `COOKIE_SECURE=false` 只适用于本地 HTTP；生产 HTTPS 必须设 `true`。
- SQLite 文件在 `admin-server/data/`，已加入 `.gitignore`，不要提交。
- 登录失败暂无频率限制；不要暴露到公网做长期使用。
