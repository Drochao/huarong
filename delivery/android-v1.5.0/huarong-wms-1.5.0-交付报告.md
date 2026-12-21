# 华荣仓储现场端 v1.5.0 交付报告（登录后选仓）

- 交付日期：2026-12-21
- 交付范围：**只补材料，不改代码**。产品代码与 APK 均未变更，APK SHA-256 与 v1.5.0 复核时完全一致。
- 截图：8 张真实 Compose 渲染图（1024×483 / 483×1024 各 4 张）
- 代码基线：`feat/android-api-client` @ `c3a678d`
- 后台：未改动，`GET /api/v1/warehouses` 已满足选仓所需，无需接口配合。

## 1. 交付物与校验值

目录：`release-v1.5.0/`

| 文件 | 大小 | SHA-256 |
| --- | --- | --- |
| `huarong-wms-1.5.0-debug.apk` | 9,744,319 B（9.3 MiB） | `95f2ddb56cf70113939f44af5840d3493b52eb94cd01c7c2bd94556c65f3e05b` |
| `huarong-feat-android-api-client-1.5.0.bundle` | 21 MiB | `68cded72fd58db3ebdef822a5ef14af768da23c319c79f717ee50e824a49e775` |
| `screenshots/`（8 张） | 36–60 KB/张 | 见 `SHA256SUMS` |
| `huarong-wms-1.5.0-交付报告.md` | 本文件 | 见 `SHA256SUMS` |

APK 版本：`versionCode 10 / versionName 1.5.0`（`aapt2 dump badging` 校验）。

## 2. 本轮功能（截图对照用）

1. 登录成功后拉 `/api/v1/warehouses`；只认可 `status=active` 的仓。
2. 多仓：进入选仓页，现场选一次，选中结果写入本机 `warehouse_id`。
3. 单仓：自动选中并直达首页，不出现选仓页。
4. 顶栏显示「仓名 · 编码」，多启用仓时可点并带「切换 / ⇄」；切换后重新加载该仓库位、库存、最近录入与首页计数。
5. 退出登录不清除本机选仓；重新登录直接回到上次仓。
6. 设备码只在顶栏/选仓页展示，不做绑定；代码中已无「一号仓 / WH-A」写死。

## 3. 验收项 → 截图对照

8 张 = 4 个关键界面态 × 横竖各一套。停用仓状态与选仓页同屏，合并为同一张，避免同页重复。

| 验收项 | 文件名（横屏 1024×483） | 文件名（竖屏 483×1024） | 画面要点 |
| --- | --- | --- | --- |
| 选仓页 | `warehouse-select-1024x483.png` | `warehouse-select-483x1024.png` | 三仓卡片（一号仓 WH-A、二号仓 WH-B、三号仓 WH-C）；标题与说明；底部「设备 HR-xxxx · 李倩」仅展示 |
| 停用仓 | 同上（WH-C 卡片） | 同上（WH-C 卡片） | 三号仓 WH-C 带「停用」徽标、卡片置灰且不可点，无「当前」标记 |
| 单仓直进首页 | `warehouse-single-home-1024x483.png` | `warehouse-single-home-483x1024.png` | 仅一号仓启用时登录后直达首页；顶栏「一号仓 · WH-A」，**无**切换入口；首页数据为本仓（占用 1/3、在库 1 批） |
| 顶栏「仓名 · 编码 + ⇄」 | `warehouse-switched-home-1024x483.png` | `warehouse-switched-home-483x1024.png` | 横屏顶栏「二号仓 · WH-B　切换」；竖屏按窄屏设计显示「WH-B ⇄」 |
| 切仓后首页 | 同上 | 同上 | 选二号仓后回首页：库位占用 2/3、在库 2 批，与一号仓数据区分；顶栏仓名同步变化 |
| 退出重登回上次仓 | `warehouse-relogin-home-1024x483.png` | `warehouse-relogin-home-483x1024.png` | 退出登录 → 重新登录，未回选仓页，直接回到上次的二号仓首页，顶栏仍为「二号仓 · WH-B / WH-B ⇄」 |

说明：竖屏顶栏按 `maxWidth < 700dp` 的既有设计只显示仓库编码与切换符号，仓名全称由横屏截图覆盖；这属于 v1.5.0 已复核的实现，本轮未改。

## 4. 截图是怎么来的（真实渲染，非拼接）

- 渲染器：Robolectric 4.14.1 + `GraphicsMode.NATIVE` + `sdk 34`，Compose 实际绘制后从 `decorView` 取位图。
- 分辨率：`w1024dp-h483dp-land-mdpi` → 1024×483；`w483dp-h1024dp-port-mdpi` → 483×1024（已逐张校验 PNG 头）。
- 数据：本地 `admin-server` 0.10.2（仓库当前源码 `cargo build --offline --bins`），临时库 `/tmp/huarong-v150/local.db`，`seed` 生成 3 客户 / 6 品名 / 3 仓 9 库位 / 5 入库 / 2 出库 / 2 杂费 / 2 设备。
  - 多仓态：WH-A、WH-B `active`，WH-C `disabled`（直接改本地临时库 `biz_warehouse.status`）。
  - 单仓态：仅 WH-A `active`。
- 登录：`clerk / clerk12345`，走真实 HTTP 会话；每次截图前清空本机会话，模拟首次登录。
- 截图脚手架为临时测试文件，跑完已删除，未进入代码库、未改动任何产品代码。

复现命令：

```bash
# 1) 后台（仓库内 admin-server）
cd admin-server
PATH=$HOME/toolchain/bin:$PATH cargo build --offline --bins
rm -rf /tmp/huarong-v150 && mkdir -p /tmp/huarong-v150
DATABASE_URL=sqlite:///tmp/huarong-v150/local.db ADMIN_PASSWORD=local-test-12345 ./target/debug/seed
BIND_ADDR=127.0.0.1:18088 DATABASE_URL=sqlite:///tmp/huarong-v150/local.db \
  ADMIN_PASSWORD=local-test-12345 ./target/debug/huarong-admin-server

# 2) 截图（临时脚手架，交付时已移除）
cd android-app
HUARONG_API_BASE=http://127.0.0.1:18088 HUARONG_API_USER=clerk HUARONG_API_PASS=clerk12345 \
  HUARONG_SHOT_DIR=/tmp/shots-v150 \
  ./gradlew --no-daemon --offline testDebugUnitTest --tests 'com.huarong.wms.WarehouseV15Shots'
```

## 5. 代码与 APK 未变动的证据

- `git status`：无源码改动（仅 `delivery/android-v1.5.0/` 下交付产物为未跟踪/被忽略文件），分支 `feat/android-api-client`，HEAD `c3a678d`。
- APK `95f2ddb5…` 与上一轮复核通过的 v1.5.0 APK 完全一致（本轮只复制、未重新打包）。
- `git bundle verify` 通过：包含 `refs/heads/feat/android-api-client = c3a678d`，且为完整历史。

## 6. 已知边界与说明

- 单仓判定口径为「启用中仓库数 = 1」；停用仓不参与自动选中、不显示「当前」标记、不可点击。
- 选仓页顶栏显示「未选择仓库」，多启用仓时仍保留切换入口，点击回到同一页。
- 若本机记住的仓被停用且只剩一个启用仓，重新登录会自动选中剩下的那个仓（不会卡在选仓页）。
- bundle 21 MiB 含完整历史，体积与 1.4.4 交付包同量级。
- 本次未改后台业务逻辑，也未引入设备绑定。

## 7. 回滚

- APK：回退安装 `release-v1.4.4/huarong-wms-1.4.4-debug.apk`。
- 代码：`git revert c3a678d`（或切回 `8faee70`）；本机 `warehouse_id` 在旧版逻辑中会被忽略，无需清数据。
