# 后台 0.11.0 交付说明（入库单 / 库位持有 / 盘点差异审核）

- 分支：`feat/inbound-order-slot-holdings-stocktake-review`（基线 `origin/main 9ef327b`，未合并 main、未部署）
- 设计说明（先行提交）：[2026-12-21-入库单-库位持有-盘点审核设计说明.md](../../docs/2026-12-21-入库单-库位持有-盘点审核设计说明.md)
- 服务端包：`huarong-admin-v0.11.0-linux-amd64.tar.gz`，4,053,512 字节
  sha256 `1ce60ce930230d9d3cf602b6a772d9433f39e9fc174f13c1ac9ae33825256036`
- 结构：`./bin/huarong-admin-server`（5,074,224，sha256 `684b8718cdba01990b27eb556763e739f61e58b3e96ec7108dd9c94bc038154b`）、
  `./bin/seed`（2,889,712）、`./web/`（34 文件，1.8M）、`./VERSION`（`0.11.0`）
- 静态自检：`ldd bin/huarong-admin-server` → `statically linked`。
- 二次修订（同版本重出包）：审核调账补体积口径修正，见 §3「调账体积口径」。迁移文件未改动。
- 三次修订：分支已**普通 merge `origin/main a5494cf`（App v1.5.1 登录后选仓）**，App 版本升到
  `versionCode 12 / versionName 1.6.0`，后台仍为 0.11.0；服务端二进制与迁移无变化（包内容不变）。
- 四次修订：后台 0.11.0 走查三处不通过已修（入库单界面、盘点详情 1024 溢出、盘点列表差异列）+ 三项 P2；
  服务端只加两个只读聚合字段（无迁移），前端新增「入库单」页并重出包，见文末「走查修复」。

## 本版变更

### 1. 入库单实体

- 新增迁移 `0010_inbound_orders.sql`（纯增量，旧二进制可忽略）：
  `biz_inbound_order`、`biz_batch.inbound_id`、`biz_fee.inbound_id`、
  回填清单 `biz_fee_backfill_log`。
- `POST /api/v1/inbound` 支持可选 `inboundId`（挂到已有入库单，一单多批次）；不传则本批新建一张
  `RK-yyyyMMdd-####` 入库单。`fees[]` 与批次、库位分摊、入库单在同一事务内写入，任一失败整单回滚。
- 新增 `GET /api/v1/inbound-orders`（分页，含 `batchCount / boxes / volumeCbm / feeCount / feeTotal`）
  与 `GET /api/v1/inbound-orders/{id}`（单头 + `batches[]` + `fees[]`），权限 `record:view`。
- `GET /api/v1/inbound`（批次列表）新增 `inboundId` 字段，便于回溯所属入库单。

### 2. 精确库位持有

- 新增 `GET /api/v1/slots/holdings?warehouseId=&slotId=&pending=`（权限 `slot:view`），
  直接读 `biz_batch_slot.remaining_*`：出库按 confirmed 扣减、作废回补都在该表完成，不再从 `/stock` 反推。
- 返回 `{ warehouseId, items[], totals{boxes, volumeCbm, weightTon, batches} }`；
  `slotId IS NULL` 的待定库存以 `slotCode='待定'` 返回并排在末尾。

### 3. 盘点差异审核 / 调账

- 新增迁移 `0011_stocktake_review.sql`：
  状态枚举收敛为 `locked / submitted / approved / rejected / void`（`finished → submitted`）；
  补 `submitted_at / reviewed_at / reviewed_by / review_note`；明细补 `counted`；新增调账流水 `biz_stock_adjustment`。
  SQLite 不能改 CHECK 且明细外键引用盘点单，沿用 0009 的 `writable_schema` 就地替换建表语句。
- 接口：`POST /stocktakes/{id}/submit`（提交实盘，`{items, confirmUncounted}`）、
  `/approve`（审核通过并调账）、`/reject`（驳回，必填原因）、`/void`（仅 locked/submitted）；`/finish` 移除。
- 提交只落差异、不改库存，并解除仓库锁定；**部分提交** 存在未盘项且未 `confirmUncounted=true` 时返回 400，
  列出未盘批次号，绝不静默按账面通过。未盘行 `counted=0`，审核时跳过。
- 审核通过按差异调账（复刻设计说明 §8）：盘亏复用 `alloc::deduct` 按多库位剩余量比例扣减；
  盘盈计入账面库位（无账面库位时计入实盘库位，两者皆无只调批次总量）；调整后夹在 `[0, 原始入库量]`；
  重量按体积差占原体积比例折算（体积为 0 时退化为箱数比例）；逐行写 `biz_stock_adjustment`
  （调整前后箱数/体积/重量、原因、盘点单号、操作人）。驳回只改状态，不动任何数据。
- **调账体积口径（本次修订）**：此前只按箱数差额调账，会出现「30 箱 / 7 方」这类体积不一致。现在：
  提交了实盘体积（`actualCbm` 与账面不同）就以实际值调账；只填箱数时按
  `实盘箱数 / 账面箱数` 折算账面体积（`round3` 保留 3 位小数）后再叠加；账面 0 箱无法按比例折算，
  体积保持不变、只调箱数（不产生 NaN / 越界）。调账流水 `before_cbm / after_cbm` 记录折算后的生效值。
  判定说明：`actualCbm` 与账面相同视为「未填」，因为客户端（后台/App）总把输入框默认值带上来，
  用「是否与账面不同」区分「实测/未实测」最贴近现场语义。
- 权限：新增 `stocktake:write`（clerk + admin）与 `stocktake:review`（仅 admin）。
  修正越权：此前盘点全部写接口映射到 `stocktake:view`，clerk 仅凭只读权限即可创建/完成盘点；
  现在创建/提交要 `stocktake:write`，审核/驳回/作废要 `stocktake:review`，未登记路由仍是默认拒绝。

### 4. 后台与 App

- 后台「盘点记录」：状态徽标（盘点中/待审核/已审核/已驳回/已作废）+ 待审核 KPI + 状态筛选；
  详情展示已盘/未盘、审核信息与调账流水；锁定期可逐项勾「已盘」录实盘数并提交
  （有未盘项时二次确认并列出批次号）；待审核单仅管理员可见「审核通过并调账 / 驳回」。
- App 库位页改用 `/slots/holdings`：卡片展示每个库位的持有批次、客户、唛头、在库箱数/体积、入库日期，
  待定库位单独成卡；删除从 `/stock` 反推的 `slotHolders()`。
- App 盘点：实盘数默认为空（= 未盘），点「正常」带入账面数；提交只带已录入项，
  有未盘项时弹确认框列出批次号；成功页文案改为「待管理员审核，审核通过后才调整库存」。
- **App 基线合并（v1.6.0）**：普通 merge `origin/main a5494cf`（App v1.5.1「登录后选仓」），
  ort 自动合并无冲突文件；保留 v1.5.1 的登录选仓页、顶栏仓名与切仓逻辑，同时保留本次库位持有与
  盘点 submit 改动。合并后补两处衔接：`selectWarehouse` 重置 `slotHoldings / slotTotals`
  （避免切仓后残留上一仓持有数据）、`SlotHoldingTotals` 导入。`versionCode 11→12`、
  `versionName 1.5.1→1.6.0`。本沙箱无 Android SDK，App 未出 APK，只做静态检查（见 §测试）。

## 迁移演练

真实文件库演练（`sqlite3` 建 0001–0009 旧库 → 灌历史批次/杂费/已完盘点 → 执行 0010、0011）：

```
== 迁移前 ==
batch=1 fee=3 stocktake=1 item=1
-- applied 0010_inbound_orders.sql
-- applied 0011_stocktake_review.sql

== 入库单 ==
(1, 'RK-IN-OLD-0001', 'confirmed', 'legacy', '历史批次回填')
== 批次回填 ==
('IN-OLD-0001', 1, 10, 10)
== 杂费回填 ==
('FY-OLD-0001', 'in', 'IN-OLD-0001', 1)
('FY-OLD-0002', 'in', 'IN-OLD-9999', None)      ← 匹配不上，inbound_id 留空
('FY-OLD-0003', 'out', 'IN-OLD-0001', None)     ← 出库杂费不参与回填
== 回填清单 ==
('0010', 1, 'IN-OLD-0001', 'matched', '')
('0010', 2, 'IN-OLD-9999', 'unmatched', 'ref_no 未匹配到批次，inbound_id 留空')
== 未命中清单 ==
('IN-OLD-9999',)
== 盘点状态映射 ==
('PD-OLD-0001', 'submitted', '2026-01-03', '')
(1, 1, 10, 9, -1, 1)                            ← finished → submitted，明细 counted=1
== 新状态可写入 ==
PD-OLD-0001 -> approved                        ← CHECK 已就地替换
== 数据未丢 ==
batch=1 fee=3 stocktake=1 item=1
```

未命中清单导出 SQL：

```sql
SELECT * FROM biz_fee_backfill_log WHERE migration = '0010' AND result = 'unmatched';
```

同一演练也固化为集成测试 `tests/v011_review.rs::migration_0010_0011_backfill_and_map_legacy_data`。

## 测试

`cargo test --offline`：**106 项全绿**（基线 97 + 新增 9）。
新增 `tests/v011_review.rs` 9 项：

| 用例 | 覆盖 |
|---|---|
| `inbound_order_groups_batches_and_fees` | 随单 fees 挂单、一单多批次、列表/详情合计、跨单校验 404 |
| `slot_holdings_follow_confirmed_outbound_and_pending` | 多库位持有、出库扣减、作废回补、待定库位单列 |
| `stocktake_partial_submit_requires_confirmation_and_review_adjusts_stock` | 未确认 400 且列批次号、确认提交、clerk 审核 403、admin 审核调账与流水、未盘行不调账、已审核不可作废 |
| `stocktake_approve_books_surplus_within_original_volume` | 盘盈计入库位、夹在原始入库量内、原因自动生成 |
| `stocktake_approve_derives_cbm_from_box_ratio_when_actual_cbm_missing` | 只填箱数：30 箱/7 方盘成 27 箱 → 6.3 方、重量 3.5→3.15、流水前后体积 |
| `stocktake_approve_uses_submitted_actual_cbm` | 同时填箱数与体积：27 箱/6.0 方 → 用 6.0 方，不按比例折算 |
| `stocktake_approve_with_zero_book_boxes_keeps_cbm` | 账面 0 箱：体积保持不变、只调箱数、无 NaN |
| `stocktake_reject_only_changes_status` | 驳回必填原因、只改状态、无流水 |
| `migration_0010_0011_backfill_and_map_legacy_data` | 0010/0011 迁移演练 |

同步改造的既有用例：`business.rs::stocktake_lock_blocks_movement`、
`multi_slot.rs::stocktake_submit_does_not_write_back_stock_and_clerk_cannot_approve`（原 `/finish` 口径）。

构建：

- `cargo build --release --offline --target x86_64-unknown-linux-musl`：成功（静态链接）。
- `cd admin-web && npm ci && npm run build`：`vue-tsc --noEmit` 通过，`vite build` 成功。
- **App 未构建**：本沙箱无 JDK 与 Android SDK，`./gradlew assembleDebug` 无法执行；
  Kotlin/Compose 侧只做了源码与接口契约对齐（`SlotHolding`、`SubmitStocktakeRequest`、`counted` 等），
  需在有 JDK 17 + Android SDK 34 的环境补构建与真机回归。
- App 合并后静态检查（代替编译）：21 个 `.kt` 文件括号/大括号配平、无冲突标记；`Page` 枚举 23 项与
  `ScreenRouter` 的 23 个分支一一对应（含 `SELECT_WAREHOUSE` 与 `SLOTS`）；
  `WarehouseSelectScreen` 依赖的 `selectWarehouse / logout / reload / ui` 均存在；
  库位页引用的 `slotHoldings / slotTotals.batches / holdingsOf / pendingHoldings` 与
  `SlotHoldingTotals` 字段一致；盘点页引用的 `stUncounted / submitStocktake / confirmStocktakeSubmit`
  存在；全仓已无 `finishStocktake / slotHolders / /finish` 残留引用；ViewModel 无重复函数定义。

## 冒烟（release 二进制 + 迁移库）

```
GET  /health                                   200 {"status":"ok"}
GET  /api/v1/inbound-orders?warehouseId=1      200 回填单 RK-IN-OLD-0001 legacy 1 批次 10 箱 杂费 1 合计 120
POST /api/v1/inbound (fees 2 条)               201 inboundId=2, RK-20261221-0001
POST /api/v1/inbound (同 inboundId)            201 一单两批次
GET  /api/v1/inbound-orders/2                  200 批次 2 / 箱 7 / 方 8 / 杂费 2 / 合计 110，fees.inboundId=2
GET  /api/v1/slots/holdings?warehouseId=1      200 3 批 / 17 箱 / 20 方 / 7 吨
POST /api/v1/stocktakes                        201 PD-20261221-0001 明细 3 未盘 3
POST /api/v1/stocktakes/1/submit（未确认）      400 还有 2 项未盘（IN-20261221-0001、IN-20261221-0002）…
POST /api/v1/stocktakes/1/submit（确认）        200 submitted 已盘 1 未盘 2
GET  /api/v1/slots/holdings                    200 库存未变 17 箱（审核前不调账）
POST /api/v1/stocktakes/1/approve              200 approved，流水 IN-OLD-0001 W9-01 10→9 / 12→11
GET  /api/v1/slots/holdings                    200 16 箱 / 19 方 / 6.75 吨
POST /api/v1/stocktakes/1/void                 409 已审核不可作废
```

体积口径专项冒烟（同 release 二进制 + 迁移库，密度 0.5）：

```
A) 30 箱 / 7 方 → 只填实盘 27 箱（不传 actualCbm）
   submit diffCbm=0.0
   approve 流水 boxes 30 -> 27、cbm 7.0 -> 6.3、weight 3.5 -> 3.15
   持有     IN-20261221-0001 27 箱 6.3 方 3.15 吨
B) 30 箱 / 7 方 → 实盘 27 箱 / 6.0 方（同时填体积）
   approve 流水 boxes 30 -> 27、cbm 7.0 -> 6.0（按实际值，不折算成 6.3）
```

## 启动

```
DATABASE_URL=sqlite:///var/lib/huarong/admin.db ADMIN_PASSWORD=<初始管理员密码> ./bin/seed
BIND_ADDR=0.0.0.0:8080 DATABASE_URL=sqlite:///var/lib/huarong/admin.db ./bin/huarong-admin-server
./web 由反向代理静态托管（构建产物，接口同源）
```

迁移在服务启动时由 sqlx 自动执行（0010、0011）。

## 回滚

1. 停服，备份 `data/huarong.db` 及 `-wal/-shm`（或 `sqlite3 .backup`）。
2. **仅上了 0010**：旧二进制可直接启动（新增表与可空列对旧代码透明），只回退二进制即可。
3. **上了 0011**：旧二进制写入 `finished` 会违反新 CHECK，必须
   「停服 → 恢复迁移前数据库备份 → 回退旧二进制」；不提供向下迁移，
   避免把已审核的调账反向冲销（调账流水保留在备份中）。
4. 前端回退到 0.10.x 的 `web/` 即可，无接口破坏性变更（`/stocktakes/{id}/finish` 已移除，
   旧前端若仍调用需一并回退）。

## 缺口与遗留

- App 未构建、未出 APK（无 JDK / Android SDK）；App 侧尚未做管理员审核入口（按设计说明属范围外）。
- 提交后即解锁仓库，审核按提交时的差异增量叠加；「审核前持续锁仓」需另行确认后实现。
- 入库单独立开单 UI、库位搬迁/移库、审核后撤销调账均不在本版范围。

## 走查修复（后台 0.11.0 第三次验收）

### 1. 入库单列表 / 详情界面

- 服务端：`GET /inbound-orders` 与 `/inbound-orders/{id}` 字段不变，`InboundOrder` 增加只读聚合
  `unlinkedFeeCount`——引用本单批次（`ref_no` 命中本单 `batch_no`）但 `inbound_id` 仍为空的入库杂费条数，
  即历史回填未匹配或后补的「未挂单」杂费。纯 SQL 派生，无迁移。
- 前端：新增 [InboundOrdersView.vue](../../admin-web/src/views/InboundOrdersView.vue)，侧栏「入库单」入口
  （权限 `record:view`，路由 `/inbound-orders`）。列表列：入库单号、入库日期、客户、仓库、批次数、箱数、
  体积、杂费合计（含项数）、未挂单、来源、详情；KPI 显示单数 / 批次 / 箱数 / 杂费合计 / 未挂单条数。
- 详情弹窗：单头信息（含状态、来源、设备码、未挂单条数）+ **批次明细**（批次号、品名、库位、箱数、体积、
  在库、入库日期、入库单）+ **杂费明细**（单号、项目、类别、金额、已付、费用日期、关联批次、挂单状态）。
  批次行的「入库单」列取 `batch.inboundId`，为空时显示 `无入库单`（历史批次无入库单的兜底展示）。

### 2. 盘点详情弹窗 1024 溢出

- 弹窗宽度由固定 `1080px` 改为 `min(1080px, calc(100vw - 32px))`，`top` 收到 `4vh`。
- 新增全局样式 `.wide-dialog`：内容区 `max-height: calc(100vh - 210px)` 内部滚动，底部按钮条
  `position: sticky; bottom: 0`；关闭按钮与底部按钮不再被挤出视口。
- 弹窗内明细 / 调账表加 `scrollbar-always-on`，并在 ≤1200px 显示「明细表较宽，可左右滑动查看右侧列」提示。

### 3. 盘点列表差异列

- 服务端：`Stocktake` 增加 `diffBoxes` / `diffCbm`（仅统计 `counted=1` 的已盘明细，SUM 派生，无迁移）。
- 前端：列表新增「差异箱数 / 差异体积」两列，盘盈补 `+` 号并标红；一行未盘时显示 `—`，避免误读为 0。

### P2

- 状态用词统一为「已通过」：列表徽标、状态筛选、详情、成功提示与类型注释全部改口，全仓已无「已审核」。
- 调账流水「时间」列改名「调账时间」并加宽到 168px（重量列回收 10px 平衡总宽），不再截断时间。
- ≤1200px 列表显示「表格较宽，可左右滑动查看…」提示；入库单页 5 个 KPI 收紧基准宽度，1024 下仍单行。

### 1440 / 1024 自检（Chrome headless，真实后端 + 演示库）

| 检查项 | 1440×900 | 1024×768 |
|---|---|---|
| 入库单列表列 | 11 列齐全，无横向溢出 | 11 列齐全，卡内滚动 + 提示显示 |
| 入库单详情弹窗宽度 | 1080 | 992（= 1024 - 32） |
| 弹窗是否在视口内 | 是 | 是 |
| 底部「关闭」在视口内 / 滚动后仍可见 | 是 / 是 | 是 / 是 |
| 右上关闭按钮在视口内 | 是 | 是 |
| 盘点列表差异列 | 差异箱数 -2 / 差异体积 -1.500 | 同上 |
| 盘点详情 | 已通过徽标、调账流水表正常 | 内容区 `max-height:558px` 内部滚动，按钮不溢出 |
| 页面级横向溢出 | 无 | 无 |
| 控制台报错 | 无 | 无 |

自检脚本：`/tmp/ui-check/check.js`（puppeteer-core + 系统 Chrome），截图在 `/tmp/ui-check/shots/`。
