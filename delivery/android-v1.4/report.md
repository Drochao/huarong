# v1.4 交付报告：后台补齐能力 + App 按原型逐页还原

分支：`feat/android-api-client`（未合并 main、未推送、未部署）
提交：`5132ced`（后端能力）→ `1d9e318`（App 还原）→ `1130897`（迁移修正 + 升级演练，本轮 HEAD）
日期：2026-12-21

## 1. 结论速览

| 项目 | 结果 |
| --- | --- |
| 后端测试 | **81 项全绿**（unit 13 + api_rbac 16 + business 28 + inventory_report 8 + multi_slot 6 + recon_batches 5 + recon_lines 5） |
| App 构建 | `assembleDebug` 通过，versionName `1.4` / versionCode `5` |
| 截图 | 24 张真实 Compose 渲染（Robolectric native graphics），数据全部来自本地真实后台接口 |
| APK | 9,396,950 字节（9.0 MB） |
| APK sha256 | `66ab15b3c5f027dc2d4cf4df29fb4b5f5ceef7c7af22bd13a8335534fe3d395e` |
| bundle | `huarong-feat-android-api-client-1.4.bundle`，21,929,920 字节 |
| 共享目录 | `/trae/shared/agv2_56d0c03d564f72784054ebf0d77156720100b6a0/dev-v1.4/` |

## 2. 后端：迁移 0009（不动历史迁移）

`admin-server/migrations/0009_multi_slot.sql`，不动 0001–0008。

**表结构变更**

1. `biz_batch.slot_id` 改为可空（空 = 库位待定），新增 `backfill`（0/1）、`source`（`legacy/app/office/import/transfer`）、`device_code`（默认 `''`）。
2. 新增 `biz_batch_slot`：一行 = 批次在某库位的箱数/体积/重量与剩余量，`slot_id` 可空；索引 `batch_id`、`slot_id`。
3. `biz_outbound.slot_id` 改为可空，新增 `device_code`。
4. 新增 `biz_outbound_slot`：出库时的逐库位扣减留痕，作废按此精确回补。
5. `biz_transfer.source_slot_id` 改为可空（支持待定批次转仓）。
6. `biz_stocktake_item` 增加 `slot_id`、`actual_slot_id`、`result`（normal/diff）、`note`。

**老数据兼容（关键）**

- 迁移内 `INSERT ... SELECT` 为每个既有批次补一条「单库位、全量在上」的分摊行，剩余量与迁移前一致；老出库单按批次库位补一条 `biz_outbound_slot`；老转仓单原样搬运。
- 历史批次的 `backfill=0 / source='legacy' / device_code=''`，接口默认值不变，老调用方无需改动。
- SQLite 没有 `ALTER COLUMN`，而 sqlx 的 SQLite 迁移固定包一层事务、事务内又不能关外键，直接 DROP 被引用的父表无法提交。因此迁移用 SQLite 官方的 `writable_schema` 方式：只把三张表建表语句里的 `NOT NULL REFERENCES biz_slot(id)` 替换为 `REFERENCES biz_slot(id)`，再 `PRAGMA writable_schema = RESET` 重新加载 schema；数据、索引、外键关系都不动。
- 为防回归，新增老库升级演练测试 `migration_0009_keeps_legacy_single_slot_data`：先只跑 0001–0008 并塞入批次/出库/转仓/盘点老数据，再应用 0009，断言批次、出库单、转仓单、盘点明细原样保留，分摊与设备字段正确回填。

## 3. 接口变更清单与兼容策略

| # | 需求 | 接口变更 | 兼容策略 |
| --- | --- | --- | --- |
| 1 | 批次多库位 | `POST /api/v1/inbound` 新增可选 `slots:[{slotId,boxes,volumeCbm,weightTon}]`；`Batch`/`Outbound`/`StockRow` 新增 `slotCodes`（如 `WH-A-01+WH-A-02`），`slotId` 变为可空 | 不传 `slots` 时行为与旧版完全一致（`slotId` 指定或自动推荐）；只填部分数量时按剩余量平均分摊，合计恒等于单据合计 |
| 2 | 库位待定 | `POST /inbound` 新增 `slotPending:true`；待定批次 `slotId=null`、`slotCode=""`、`slotCodes="待定"`、`slotPending=1`；`PATCH /batches/{id}` 可后补 `slots` | 待定库存照常计入 `/stock`、`/dashboard/summary`；库位占用只在有库位时分摊；老的单库位数据 `slotPending` 恒为 0 |
| 3 | 补录标识与来源 | `POST /inbound` 新增 `backfill:bool`、`source:app|office|import`；`Batch` 返回这两个字段；`GET /reports/detail` 新增 `backfill=yes|no` 过滤，`ReportRow.backfill` 可区分 | 缺省 `backfill=0`、`source=office`（补录且未传来源时记为 `app`）；非法来源直接 400；老报表不带参数时返回全部 |
| 4 | 单据设备留痕 | `POST /inbound`、`POST /outbound` 新增可选 `deviceCode`（≤64 字符，可空）；`Batch`/`Outbound` 返回 `deviceCode`；同时落 `biz_batch.device_code`、`biz_outbound.device_code` | 不传即空串，不做设备绑定校验，老客户端不受影响 |
| 5 | `/stock` 分页 | `/stock` 维持 `page/pageSize/total`，**不传分页参数时返回全部**，传了才截断；`pageSize` 上限 100 | App 首页/出库列表依赖全量；办公室后台继续显式翻页；返回结构不变 |
| 6 | 盘点口径 + clerk 权限 | `POST /stocktakes/{id}/finish` **只落差异记录**，不再回写 `biz_batch.remaining_*` 与 `biz_slot.used_*`；盘点明细新增 `slotId/actualSlotId/slotCode/actualSlotCode/result/note`；`POST` 请求可传 `actualSlotId/result/note`；`clerk` 角色新增 `stocktake:view` | 与 PRD §4.7 对齐；既有「盘点锁仓、禁止出入库」逻辑不变；`result` 不传时按实盘与账面是否一致自动判定 |

**范围外但为支撑原型新增（已在实现中说明理由）**

- `PATCH /api/v1/batches/{id}` 支持改箱数/体积/重量/库位分摊（原实现只能改柜号/唛头/状态）。原型「最近录入 - 改单」必须有此能力；限制为「无有效出库的批次」，已出库需先作废出库，避免库存被改穿。
- `/outbound` 新增 `warehouseId` 过滤参数（作废列表按本仓取当日单据）；`/dashboard/summary` 新增 `warehouseId` 参数与 `todayInbound` 字段（首页「本仓今日计数」）。
- `GET /stocktakes/{id}` 用于现场继续未完成的盘点单。

## 4. App 逐页还原（对齐 `设计+原型/` 仓库端）

| 原型页面 | App 实现 | 数据来源 |
| --- | --- | --- |
| 登录（仅账号密码） | `LoginScreen` | `POST /auth/login` |
| 首页：入库/出库两大按钮 + 本仓今日计数 + 最近录入/补录/库位/盘点 + 作废小入口 | `HomeScreen` | `/dashboard/summary?warehouseId`、`/stock`、`/warehouses/{id}/slots`、`/inbound` |
| 入库 ①选客户 ②选品名 ③核对（唛头档案点选、柜号、箱数/体积、现场杂费）④确认库位（推荐 + 多选 + 每库位箱数 + 待定） | `InCustScreen` / `InItemScreen` / `InConfirmScreen` / `InSlotScreen` / `InOkScreen` | `POST /inbound`（`slots`/`slotPending`/`backfill`/`source=app`/`deviceCode`）、`/fees` |
| 补录（回填进仓日期） | 首页「补录」入口 → 同一入库流程，页头显示补录标识与日期（今天/昨天/前天） | `POST /inbound`（`backfill:true`） |
| 出库 ①选客户 ②选货 ③确认数量 + 仓租预估 + 现场杂费 + 未付杂费 + **应收合计** | `OutCustScreen` / `OutListScreen` / `OutConfirmScreen` / `OutOkScreen` | `/stock?customerId`、`/fees?customerId&paid=0`、`POST /outbound`（后台把该客户未付应收一并结清） |
| 最近录入 / 改单 | `RecentScreen` / `EditInScreen` | `/inbound?warehouseId`、`PATCH /batches/{id}` |
| 作废（密码门 + 今日单据 + 回补） | `VoidPasswordScreen` / `VoidListScreen` / `VoidOkScreen` | `/batches/{id}/void`、`/outbound/{id}/void` |
| 盘点（开始 → 逐单正常/不符 + 实盘箱数体积 + 实际库位 + 说明 → 提交） | `StocktakeStartScreen` / `StocktakeItemScreen` / `StocktakeOkScreen` | `/stocktakes`、`POST /stocktakes`、`POST /stocktakes/{id}/finish` |
| 库位（占用/剩余 + 该库位客户） | `SlotListScreen`（加强） | `/warehouses/{id}/slots` + `/stock` 反推持有客户 |
| 库存（搜索、汇总、库位与待定标识） | `StockScreen` | `/stock` |
| 现场杂费 | 入库核对页、出库确认页内嵌 `FeeListEditor` | `POST /fees` |
| 基础资料（客户费率/品名只读） | `BasicDataScreen` | `/customers`、`/customers/{id}/rates`、`/products` |

配色仍为深蓝品牌色（`WmsColors.Brand #0C1B55`），所有页面保留整页滚动；登录页只有用户名、密码、保持登录、登录按钮，无任何来源或地址文案；首页无「已连接/数据来自」状态，进入即展示数据。

## 5. 删除 / 改名 / 移位说明（均在此说明理由，未擅自删功能）

1. **首页「云端已连接」状态行删除**：v1.3 用户明确要求界面不显示数据来源与连接状态；保留同一行的「今天已录 X 入库 / Y 出库 · 在库 N 批」计数（原型信息仍在）。
2. **首页大标题「华荣仓储 · 仓库端」删除，改为日期 + 星期**：全局顶栏已固定展示品牌，避免 1024×483 下同一屏出现两次品牌与两次「退出登录」（v1.2 用户要求只保留顶栏一个退出）。
3. **作废密码门由原型「4 位数字键盘」改为账号密码输入框**：后台作废接口校验的是登录账号密码（示例 `admin/local-test-12345`），4 位数字无法通过校验；保留「密码门 → 今日单据 → 作废成功」三段结构与遮挡输入。
4. **入库旧单页表单 `IN_FORM` 拆成「核对页 + 库位页」两段**：原型即两段式，旧实现是单页一次性提交，无法承载多库位/待定，页面改名而非删功能。
5. **首页统计行由「在库批次数」补充为「今日入库/出库 + 在库批次数」**：与原型「本仓今日计数」一致，原在库数仍保留。
6. **设备绑定页仍未实现**：本轮按用户要求「身份方式保留账号登录，不做设备绑定后端」，App 只展示后台返回的设备码来源，未新增绑定流程。
7. **首页「重置演示 / 解除演示」入口保持删除**（v1.1 起）：真实接口版不再有本地种子数据，恢复会造成假数据入口。

## 6. 已知缺口与风险

1. **库位查询的客户/唛头**由 `/stock` 的 `slotCodes` 反推（同一库位多个批次时最多显示 2 个客户 + 「等 N 批」）；若要精确到「库位 → 客户/唛头/批次」建议后续补 `GET /slots/{id}/holdings`。
2. **出库应收合计**是前端按后台同一公式（计费天数 × 计费单位 × 单价）预估，再加未付杂费与本次杂费；最终以后台返回的 `rent` 与结清结果为准，两者口径一致但可能有四舍五入级差异。
3. **盘点不回写库存**是 PRD 口径的实现，差异需办公室线下核实；若业务希望「盘盈盘亏直接调整」，需要新增带审批的调整单，不在本轮范围。
4. **`biz_batch.slot_id` 现在表示「主库位」**（第一条有库位的分摊），聚合以 `biz_batch_slot` 为准；外部系统若直接读该列需知悉。
5. HTTP 明文仍是既有风险（生产 `http://`），本轮未改传输层。
6. 迁移 0009 用 `writable_schema` 就地修改三张表的建表语句，建议上线前在生产库副本演练一次（备份 `biz_batch/biz_outbound/biz_transfer`），并在升级后执行 `PRAGMA integrity_check` 确认。

## 7. 复现命令

```bash
# 后端测试（Linux 需 C 工具链；本机用 zig cc 包装，见交付说明）
cd admin-server && cargo test --offline

# 本地起服务（临时库）
rm -rf /tmp/huarong-test && mkdir -p /tmp/huarong-test
DATABASE_URL=sqlite:///tmp/huarong-test/local.db ADMIN_PASSWORD=local-test-12345 ./target/debug/seed
DATABASE_URL=sqlite:///tmp/huarong-test/local.db BIND_ADDR=127.0.0.1:18088 \
  ADMIN_PASSWORD=local-test-12345 ./target/debug/huarong-admin-server

# App 构建
cd android-app && ./gradlew --no-daemon assembleDebug

# 真实渲染截图（数据来自上面这个本地服务）
HUARONG_API_BASE=http://127.0.0.1:18088 HUARONG_API_USER=clerk HUARONG_API_PASS=clerk12345 \
HUARONG_API_ADMIN_USER=admin HUARONG_API_ADMIN_PASS=local-test-12345 HUARONG_SHOT_DIR=/tmp/shots \
./gradlew --no-daemon testDebugUnitTest --tests 'com.huarong.wms.ScreenshotTest'
```

## 8. 截图清单（`screenshots/`，1024×483 与 483×1024 各一组）

`login-*`、`home-*`、`inbound-confirm-*`、`inbound-slot-*`、`outbound-*`、`recent-*`、`edit-*`、`void-*`、`stocktake-*`、`stock-*`、`offline-*`（断网错误态），另加两张滚动取证：`inbound-fee-1024x483.png`（现场杂费）、`outbound-receivable-1024x483.png`（应收合计）。
