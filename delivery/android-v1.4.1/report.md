# 仓库端 App v1.4.1 交付报告（v1.4 走查修复）

- 版本：versionName `1.4.1` / versionCode `6`
- 分支：`feat/android-api-client`，提交 `17ab23b`（后端 `6029fc1`）
- APK：`huarong-wms-1.4.1-debug.apk`，9,413,342 字节
  sha256 `a9c697b2194a8b83ece15e59df5184b30955cd3a1df7b41bea77115a762de5b8`
- 截图：`screenshots/` 共 34 张，全部为 Robolectric 真实 Compose 渲染，
  尺寸严格 1024×483 或 483×1024；数据来自本地临时库 + 种子数据，无本地假数据。

## P0（已清零）

### 1. 入库库位超容必须不可选、不可提交

- 入库第 2 页按后台 `distribute` 同口径做分摊预估（`WmsViewModel.inSlotPlans()`），
  逐库位判断 `体积 > 剩余体积 || 重量 > 剩余承重`。
- 超容库位：红底红框 + 红字「超出容量」，页面出现红色警示条
  「超出容量：WH-A-01，红字库位不可提交，请改选库位或调整箱数分摊」。
- 已满库位（剩余 ≤ 0）：灰字「已满」+「不可选」，点击无效。
- 提交按钮变为禁用态「有库位超出容量，不可提交」；`submitInbound()` 再次校验，
  超容直接 toast 拒绝，不发出请求（双保险）。
- 证据：
  - `screenshots/inbound-slot-over-1024x483.png`（红字+警示条+已满不可选）
  - `screenshots/inbound-slot-over-483x1024.png`（竖屏可见禁用按钮文案）
- 口径说明：后端超容仍按既有规则「只标记 `slot_over` 不阻断」，本轮只在 App 侧阻断，
  未改后端入库校验。

## P1（全部处理）

### 2. 补录日期相对日

- 改为 `DateUtil.daysBetween(today, date)` 计算差值：0 今天 / 1 昨天 / 2 前天 / N 天前，不再写死。
- 证据：`screenshots/inbound-confirm-1024x483.png`、`inbound-confirm-483x1024.png`
  显示「今天 12-21 / 昨天 12-20 / 前天 12-19」（12-19 正确显示前天）。

### 3. 作废密码门真校验

- 后端新增 `POST /api/v1/auth/verify-password`（只校验当前账号密码，不建会话）。
- App 在 `confirmVoidPassword()` 里先调用校验，失败停在密码门并红字「密码错误，操作未执行」，
  不再进入今日单据列表；通过后才拉取今日单据。
- 证据（同一轮真实接口操作）：
  - `screenshots/void-gate-error-1024x483.png`（错误密码 → 红字拦截，仍在密码门）
  - `screenshots/void-list-1024x483.png`（正确密码 → 今日单据）
  - `screenshots/void-ok-1024x483.png`（作废成功）
  - `screenshots/void-stock-before-1024x483.png`（作废前：10 批 / 81 箱 / 100.68 方 / 49.33 吨）
  - `screenshots/void-stock-after-1024x483.png`（作废后：9 批 / 78 箱 / 96.68 方 / 47.93 吨）
- 截图用例外还断言：作废后箱数正好 -3、库位占用同步释放，否则用例失败。

### 4. 现场杂费已付/未付、删除、合计

- 每条杂费新增「已付/未付」开关与「×」删除；底部显示「杂费合计 ¥x · 未付 ¥y」。
- 只有未付杂费计入出库应收与后台结算；已付项落库时直接标记 `paid=1`、`paid_amount=金额`。
- 后端 `POST /api/v1/fees` 新增可选 `paid`；新增 `fee:write` 权限给 clerk（此前 clerk 无
  recon:write，现场杂费实际会被 403 静默丢弃，本次一并修复）。
- 证据：`screenshots/outbound-receivable-483x1024.png`（未付开关、×、合计/未付、应收合计）、
  `inbound-fee-1024x483.png`、`outbound-fee-483x1024.png`。

### 5. 出库摘要唛头与部分出库

- 摘要新增「唛头」行；部分出库时按钮为「确认部分出库 · 应收 ¥x」，
  并提示「部分出库：剩余 N 箱 / X 方退回库存，按原批次继续计租」；整批则提示批次关闭。
- 出库成功页部分出库标题为「已部分出库」。
- 证据：`screenshots/outbound-receivable-483x1024.png`、`outbound-1024x483.png`。

### 6. 唛头档案原文与改单点选

- 入库唛头档案卡同时显示短码与客户原文首行（如「C003-02 / 顺达五金制品厂 唛头 2 / 常走 2 号柜」）。
- 改单页删除唛头自由文本框，只能从该客户唛头档案点选；后端 `PATCH /batches/{id}` 支持 `markId`，
  以档案短码覆盖 `markNo` 并校验归属客户，传错客户返回 400。
- 证据：`screenshots/inbound-confirm-1024x483.png`、`edit-1024x483.png`、`edit-483x1024.png`。

### 7. 仓库命名与选择统一

- 首页去掉仓库选择胶囊，明确「设备即仓库 / 本机已绑定本仓，录单自动归到本仓，不用选仓」。
- 首页、库存页、基础资料、顶栏统一显示「一号仓 · WH-A」（`Fmt.warehouseLabel`），
  不再混用 WH-A 与「一号仓」；库存页取消跨仓切换。
- 证据：`screenshots/home-landscape-1024x483.png`、`home-portrait-483x1024.png`、
  `stock-1024x483.png`、`stock-483x1024.png`。

### 8. 最近录入唛头列与删除入口

- 每行新增「唛头 xxx」，有删除条件的行（当日、无出库记录）显示红色「删除」。
- 点删除弹出密码面板，说明「删除后不可恢复，库位占用同步释放」，失败红字提示。
- 后端新增 `DELETE /api/v1/batches/{id}`：当前账号密码确认后物理删除，释放库位占用；
  已有出库/转仓/盘点引用时返回 409（避免孤儿单据），前端不会展示删除入口但不依赖前端兜底。
- 证据：`screenshots/recent-delete-483x1024.png`、`recent-1024x483.png`、`recent-483x1024.png`。

## 后端接口/迁移与验证

- 无新迁移（沿用 `0009`）；接口变更：
  - `POST /api/v1/auth/verify-password`（登录即可，CSRF 必带）
  - `DELETE /api/v1/batches/{id}`（`movement:create`）
  - `PATCH /api/v1/batches/{id}` 新增 `markId`
  - `POST /api/v1/fees` 新增 `paid`
  - 权限新增 `fee:write`（clerk 可用），`POST /fees` 由 `recon:write` 改为 `fee:write`
- `cargo test --offline`：87 项全绿（单测 13 + 集成 74，其中新增 `tests/v141_app_api.rs` 6 项）。
- 截图用例 `ScreenshotTest`：30 项全绿（干净临时库跑完一轮）。

## 构建与回滚

```
cd android-app
JAVA_HOME=<jdk17> ANDROID_HOME=<sdk34> ./gradlew --no-daemon assembleDebug
# 产物 app/build/outputs/apk/debug/app-debug.apk
```

回滚：`git revert 17ab23b`（App）/ `git revert 6029fc1`（后端）；APK 可回到
`huarong-wms-1.4-debug.apk`（dev-v1.4 目录）。未合并 main、未推送、未部署。
