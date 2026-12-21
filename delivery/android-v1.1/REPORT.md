# Android 现场端 v1.1 接入生产后台 · 交付说明

## 1. 范围与结果

第一期范围：**登录 + 基础资料 + 入库 + 出库 + 库存**。

- 移除全部演示逻辑：内置种子数据、本地 JSON 持久化、`重置演示` / `解绑演示` / `模拟断网` / 补录 / 盘点 / 作废 / 最近录入等演示入口与对应页面已删除。
- App 启动后必须登录生产后台；数据全部来自 `/api/v1`，本地只保留会话、CSRF、服务器地址、用户名、设备码和当前仓库选择。
- 保留深蓝品牌配色与整页滚动；解除横屏锁定，横屏（1024×483）与竖屏（483×1024）均可用。
- 版本：`versionCode 2` / `versionName 1.1`（原 1 / 1.0）。

分支：`feat/android-api-client`（未合并 main、未推送）。

## 2. 交付物

| 产物 | 路径 |
|---|---|
| Debug APK | `delivery/android-v1.1/apk/huarong-wms-1.1-debug.apk` |
| APK 大小 | 9,481,352 字节 |
| APK SHA-256 | `2e00a41ac004ac4d2d83ae0806c6d47e70d139637b37d43ee87001ea70484d43` |
| 本地库截图（8 张） | `delivery/android-v1.1/screenshots/local/` |
| 生产只读截图（8 张） | `delivery/android-v1.1/screenshots/production/` |
| 生产只读接口原始响应 | `delivery/android-v1.1/evidence/production/` |
| 本地测试报告（JUnit XML） | `delivery/android-v1.1/evidence/local/` |

截图均为 Robolectric **native graphics 真实 Compose 渲染**（非 HTML 示意），每组含登录、入库、出库、库存四个页面：

- 横屏：`*-landscape-1024x483.png`
- 竖屏：`*-portrait-483x1024.png`
- 本地库截图左侧显示 `http://127.0.0.1:18088`，生产截图显示 `http://47.106.204.96`，页面无任何演示入口。

## 3. 架构与关键实现

| 文件 | 职责 |
|---|---|
| `data/ApiClient.kt` | HTTP 客户端：登录、会话 Cookie 保存、CSRF 双提交、错误码映射；使用 JDK `HttpURLConnection`，不新增第三方网络库 |
| `data/SessionStore.kt` | SharedPreferences 保存服务器地址、用户名、Cookie、CSRF、用户信息、设备码、当前仓库；**不保存密码** |
| `data/ApiModels.kt` | 与 admin-server camelCase 输出逐字段对应的 DTO |
| `WmsViewModel.kt` | 登录态、基础资料、库存、入库/出库流程；401 统一回登录页 |
| `ui/LoginScreen.kt` | 服务器地址可配置（默认 `http://47.106.204.96`）、用户名/密码输入、错误提示、保持登录 |
| `ui/HomeScreen.kt` | 全仓在库汇总、仓库切换、四个主入口、退出登录 |
| `ui/BasicDataScreens.kt` | 客户 + 费率、品名、仓库与库位（只读） |
| `ui/InboundScreens.kt` | 客户 → 品名 → 数量/体积/日期/柜号唛头 → 库位 → 提交 |
| `ui/OutboundScreens.kt` | 客户 → 在库批次 → 数量 → 预估仓租 → 提交 |
| `ui/StockScreen.kt` | 实时库存、汇总、关键字搜索、仓库切换 |

鉴权流程：

1. `POST /api/v1/auth/login` 返回 `user` 与 `csrfToken`，同时 `Set-Cookie` 下发 `huarong_session`（HttpOnly）与 `huarong_csrf`。
2. App 自行维护 Cookie（等效 CookieJar），写请求带 `X-CSRF-Token`。
3. 冷启动有会话时先 `GET /api/v1/auth/me` 校验；401 清除本地会话并回登录页。
4. 退出登录：`POST /api/v1/auth/logout`（带 CSRF）后清除 Cookie、CSRF、用户信息。
5. 写请求附带 `clientRequestId`（UUID），复用后台幂等能力。

## 4. App 功能 ↔ 后台接口映射

| App 功能 | 方法 | 后台接口 | 说明 |
|---|---|---|---|
| 登录 | POST | `/api/v1/auth/login` | 用户名/密码；返回 CSRF 与用户权限 |
| 会话校验 | GET | `/api/v1/auth/me` | 冷启动恢复会话 |
| 退出登录 | POST | `/api/v1/auth/logout` | 需 `X-CSRF-Token` |
| 首页汇总 | GET | `/api/v1/dashboard/summary` | 全仓在库批次/箱/方、今日出库 |
| 客户列表 | GET | `/api/v1/customers?page=1&pageSize=100` | 入库/出库选客户 |
| 客户费率 | GET | `/api/v1/customers/{id}/rates` | 基础资料页展示 |
| 品名列表 | GET | `/api/v1/products?page=1&pageSize=100` | 入库选品名、密度展示 |
| 仓库列表 | GET | `/api/v1/warehouses?page=1&pageSize=100` | 本机选择当前仓库并持久化 |
| 库位列表 | GET | `/api/v1/warehouses/{id}/slots` | 入库选库位、库位情况页 |
| 库存查询 | GET | `/api/v1/stock?warehouseId=&customerId=&keyword=&pageSize=100` | 库存页、出库选批次 |
| 入库提交 | POST | `/api/v1/inbound` | `customerId/productId/warehouseId/slotId/boxes/volumeCbm/inboundAt/containerNo/markNo/clientRequestId` |
| 出库提交 | POST | `/api/v1/outbound` | `batchId/boxes/volumeCbm/outAt/clientRequestId` |

后台已有但第一期未接入：`/inbound`、`/outbound` 列表查询、`/marks`、`/devices`、`/fees`、`/stocktakes`、`/transfers`、`/batches/{id}` 改单/作废、对账与报表。对应 App 页面已移除，避免展示无法真实提交的入口。

## 5. 验证记录

### 5.1 本地服务 + 临时库（允许写入）

- 后台：仓库内 admin-server 的已构建二进制（v0.9.0），临时库 `/tmp/huarong-test/local.db`，`ADMIN_PASSWORD=local-test-12345`，执行 seed 后启动于 `127.0.0.1:18088`。
- `LocalApiFlowTest`：真实 HTTP 登录 → 拉客户/品名/仓库/库位 → **POST 入库** → **POST 出库**（部分出库）→ 复查库存剩余 1 箱，全部断言通过。
- `ScreenshotTest`：8 张截图，登录与列表数据均来自该临时库。

### 5.2 生产 47.106.204.96（只读）

仅执行登录与 GET，未调用任何 POST/PATCH/DELETE 业务写接口，未作废任何单据。

| 接口 | 结果 |
|---|---|
| `POST /api/v1/auth/login`（clerk） | 200 |
| `GET /api/v1/auth/me` | 200 |
| `GET /api/v1/dashboard/summary` | 200 |
| `GET /api/v1/customers?pageSize=100` | 200 |
| `GET /api/v1/products?pageSize=100` | 200 |
| `GET /api/v1/warehouses?pageSize=100` | 200 |
| `GET /api/v1/slots?warehouseId=1` | 200 |
| `GET /api/v1/stock?pageSize=100` | 200 |
| `GET /api/v1/inbound?pageSize=5` | 200 |
| `GET /api/v1/outbound?pageSize=5` | 200 |

生产截图可见 `里水仓 / WH-A`、`IN-20261213-0004 / 华东物流有限公司 / 铝型材 / WH-A-02` 等生产数据，证明数据来自生产接口。

> 说明：登录使用仓库文档中的演示种子账号 `clerk`，管理员口令未知，因此未做管理员权限相关验证，也未尝试猜测口令。

## 6. 仍缺的接口与风险

| # | 类型 | 缺口/风险 | 影响 | 建议 |
|---|---|---|---|---|
| 1 | 缺接口 | **无设备端绑定/注册接口**。`/api/v1/devices` 只有办公室 CRUD（`device:view/write`，clerk 无权限），没有“绑定码 → 仓库”的握手或心跳 | App 无法确认自己在哪个仓、也无法被后台管理 | 后台补 `POST /api/v1/devices/bind`（绑定码 + 设备指纹）与 `GET /api/v1/devices/me`；当前 App 用本地持久化设备码展示，不阻塞主流程 |
| 2 | 缺接口 | **无“当前设备默认仓库”下发** | 操作员需在首页手动切仓，选错仓会导致入库到错误仓库 | 随设备绑定接口下发 `warehouseId`，App 只读展示 |
| 3 | 契约限制 | `biz_batch` 只有单个 `slot_id`，**一个批次只能落一个库位** | 旧演示支持多库位分摊；实际大票货需拆多单 | 后台支持批次多库位明细，或 App 明确提示拆单 |
| 4 | 缺接口 | 出库前**未付杂费汇总**没有面向现场的轻量接口（recon 接口字段多、面向办公室） | App 出库页只能显示仓租预估；杂费由后台出库时自动结清 | 补 `GET /api/v1/customers/{id}/unpaid-fees/summary` |
| 5 | 契约限制 | `/api/v1/stock` 支持分页但 App 本期只取前 100 条 | 在库超过 100 笔时列表不完整（页面会显示“显示 100 笔”） | 下一期做分页/加载更多 |
| 6 | 缺接口 | 无离线批量补传接口 | 断网无法录入；本期要求联网使用 | 若现场网络不稳，后台补批量幂等接口 + App 本地队列 |
| 7 | 安全 | **HTTP 明文**：`http://47.106.204.96` 上登录口令、会话 Cookie、CSRF token 均可被同网段嗅探或中间人截获；App 为兼容现状开启 `usesCleartextTraffic="true"` | 账号可被劫持，单据可被伪造 | 生产尽快启用 HTTPS（`COOKIE_SECURE=1`），App 默认地址改 `https://`，并关闭明文流量 |
| 8 | 安全 | 生产仍在用仓库文档中的演示种子账号 `clerk`，且沿用了公开的默认口令 | 弱口令 + 演示账号对外可用，高风险 | 立即修改/停用演示账号，按人发放账号 |
| 9 | 安全 | 会话 Cookie/CSRF 存在 SharedPreferences 明文 | Root 设备可读取会话 | 后续改用 EncryptedSharedPreferences/Keystore |
| 10 | 契约 | 会话到期后无 refresh 接口，App 直接回登录页 | 操作中断需重新登录（后台默认 8 小时） | 可接受；如需长会话用“保持登录”（7 天） |
| 11 | 范围 | 盘点、作废/改单、转仓、对账、报表、唛头档案选择、打印、语音均未接入 | 现场只能完成第一期五类操作 | 按版本迭代，接口已在后台就绪 |
| 12 | 其他 | 设备码仅展示，不参与鉴权 | 无法防止非授权设备登录 | 随 #1 一并解决 |

## 7. 复现与回滚

构建（JDK 17 + Android SDK 34）：

```bash
cd android-app
./gradlew assembleDebug
# 产物：app/build/outputs/apk/debug/app-debug.apk
```

本地全量测试（临时库，允许写）：

```bash
cd android-app
HUARONG_API_BASE=http://127.0.0.1:18088 \
HUARONG_API_USER=clerk HUARONG_API_PASS=clerk12345 \
HUARONG_SHOT_DIR=/tmp/shots \
./gradlew testDebugUnitTest
```

回滚：删除分支 `feat/android-api-client` 即可；`main` 未被修改，APK 为独立产物，不影响线上服务与生产库。

## 8. 已知行为差异（相对旧演示版）

1. 移除设备绑定页，改为登录后在本机选择仓库；设备码本地生成展示。
2. 移除杂费录入与“出库结清杂费”展示；后台仍会在出库时自动结清应收杂费。
3. 移除多库位分摊，改为单库位 + 后台自动推荐（或手工指定，超限由后台标记）。
4. 移除盘点、作废、改单、补录、最近录入、模拟断网等演示入口。
5. 入库重量由后台按品名密度计算，App 仅展示预估值。
6. 出库日期固定为当天（后台支持指定日期，第一期未开放）。
