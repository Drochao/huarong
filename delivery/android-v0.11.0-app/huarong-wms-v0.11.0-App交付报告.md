# 华荣仓储 App v0.11.0 分支交付报告（库位持有 + 盘点提交待审核）

- 交付日期：2026-12-21
- 输入 bundle：`/trae/shared/agv2_56d0c03d564f72784054ebf0d77156720100b6a0/v0.11.0/huarong-feat-inbound-order-slot-holdings-stocktake-review.bundle`
  - 大小 25,646,611 B，SHA-256 `ebe97f0a134680fcc0b55cfd8bdb7122d8f68f9139270df76889ac66dc2db20a`（与给定值一致）
  - `git bundle list-heads`：`bab4e9a2d7541391c32b94110ef15379d491e96c refs/heads/feat/inbound-order-slot-holdings-stocktake-review`、`9ef327b62298acf0570d87a91cc6ec84694243a2 refs/heads/main`
- 构建方式：bundle 克隆到临时目录 `/tmp/huarong-v011`（独立 clone，未切动工作区的 `feat/android-api-client`），只构建 `android-app`；后台用同分支源码构建 0.11.0 仅用于本地截图，未部署。
- 未合并、未推送、未部署。

## 1. APK 版本说明（需注意）

- 分支 `android-app/app/build.gradle.kts` 仍是 `versionCode 9 / versionName 1.4.4`，按要求**沿用分支现有设置，未改版本号**。
- 注意：已上线 App 为 v1.5.1（versionCode 11）。该包 versionCode 更低，**不能覆盖安装到已装 1.5.1 的设备**，验证时需卸载旧版或装在干净设备；若后续要并入 1.5.x 主线，需先回并并重设版本号。

## 2. 本次验证点

### 2.1 库位页改用 `/slots/holdings`

- 接口：`ApiClient.slotHoldings()` → `GET /api/v1/slots/holdings?warehouseId=…`。
- 页面：库位情况页顶部显示「在库 N 批 / N 箱 / N 方」合计；每个库位卡片展示该库位当前持有的批次（客户、唛头、箱数、方量、入库日期），超出折叠为「另 N 批」；待定库位单独成卡。
- 实测：截图 `slot-holdings-*` 中一号仓 3 个库位、在库 3 批 / 35 箱 / 13 方，WH-A-01 持有 2 批、WH-A-02 持有 1 批，数据来自该接口而非旧的在库清单拼接。

### 2.2 盘点提交走 submit，未盘项需确认

- 接口：`ApiClient.submitStocktake()` → `POST /api/v1/stocktakes/{id}/submit`，请求体含 `items` 与 `confirmUncounted`。
- 交互：实盘数默认留空 = 未盘；点「正常」带入账面数。提交时若存在未盘项，先弹「还有 N 项未盘」确认框，列出未盘单号并提示「未盘项不会调账，库存保持不变」，可选「继续盘点」或「确认提交」；确认后才带 `confirmUncounted=true` 提交，进入待审核并解锁仓库。
- 实测：截图 `stocktake-uncounted-*` 为只盘 1 项后提交，弹窗显示「还有 2 项未盘」及未盘单号、确认按钮；确认提交后进入待审核。
- APK 内已确认包含 `slots/holdings`、`/submit`、`confirmUncounted` 字符串（classes4/5.dex 校验）。

### 2.3 登录 / 选仓（与预期有差异）

- 该分支基线为 `9ef327b`，**不包含 1.5.x「登录后选仓」功能**（代码中无 `SELECT_WAREHOUSE` / `selectWarehouse`）。登录成功后自动取首个启用仓直达首页，没有选仓页。
- 因此本次只提供**登录页**横竖截图，没有「选仓页」可截。若验收要求登录/选仓，需要把 1.5.x 合入该分支后再出包，请确认。

## 3. 截图（6 张 = 3 个画面 × 横竖）

| 画面 | 1024×483 | 483×1024 |
| --- | --- | --- |
| 登录页 | `login-1024x483.png` | `login-483x1024.png` |
| 库位持有 | `slot-holdings-1024x483.png` | `slot-holdings-483x1024.png` |
| 盘点提交未盘确认 | `stocktake-uncounted-1024x483.png` | `stocktake-uncounted-483x1024.png` |

- 渲染：Robolectric 4.14.1 `GraphicsMode.NATIVE` + sdk 34，真实 Compose 绘制；数据来自本地 0.11.0 后台 + `seed`（3 客户 / 6 品名 / 3 仓 9 库位 / 5 入库），另补 2 批当日在库以保证盘点有 2 项以上未盘；登录 `clerk / clerk12345`，真实 HTTP。
- 说明：Compose `AlertDialog` 位于独立窗口，Robolectric 的 activity `decorView` 不含弹窗；盘点两张截图由「activity 真实渲染 + 最新 Dialog 视图（真实渲染结果）按平台 24dp 边距居中叠加」得到，未使用任何模拟数据或手绘内容。
- 截图脚手架为临时测试文件，跑完已删除，未进入代码库。

复现命令：

```bash
# 后台（0.11.0 分支源码，仅本地截图用）
cd /tmp/huarong-v011/admin-server
PATH=$HOME/toolchain/bin:$PATH cargo build --offline --bins
rm -rf /tmp/huarong-v011db && mkdir -p /tmp/huarong-v011db
DATABASE_URL=sqlite:///tmp/huarong-v011db/local.db ADMIN_PASSWORD=local-test-12345 ./target/debug/seed
BIND_ADDR=127.0.0.1:18088 DATABASE_URL=sqlite:///tmp/huarong-v011db/local.db \
  ADMIN_PASSWORD=local-test-12345 ./target/debug/huarong-admin-server

# App 构建
cd /tmp/huarong-v011/android-app
JAVA_HOME=$HOME/toolchain/jdk-17.0.21.1+2 ANDROID_HOME=$HOME/android-sdk \
  ./gradlew --no-daemon --offline assembleDebug

# 截图（临时脚手架已删除）
cd /tmp/huarong-v011/android-app
HUARONG_API_BASE=http://127.0.0.1:18088 HUARONG_API_USER=clerk HUARONG_API_PASS=clerk12345 \
  HUARONG_SHOT_DIR=/tmp/shots-v011 \
  ./gradlew --no-daemon --offline testDebugUnitTest --tests 'com.huarong.wms.V011Shots'
```

## 4. 交付物与校验值

目录：`release-v0.11.0/android-app/`（共享）/ `delivery/android-v0.11.0-app/`（工作区）

| 文件 | 大小 | SHA-256 |
| --- | --- | --- |
| `huarong-wms-v0.11.0-debug.apk` | 9,446,110 B（9.0 MiB） | `42aca12518baf2a33986ea620992feb8d4098fab769c8ccb7490789f80cdb3ac` |
| `screenshots/`（6 张） | 27–97 KB/张 | 见 `SHA256SUMS` |
| `huarong-wms-v0.11.0-App交付报告.md` | 本文件 | 见 `SHA256SUMS` |
| `SHA256SUMS` | 清单 | `sha256sum -c` 通过 |

APK：`versionCode 9 / versionName 1.4.4`（`aapt2 dump badging` 校验）。

## 5. 限制与后续

- 版本号低于已上线 1.5.1，无法覆盖安装（见 §1）。
- 分支不含 1.5.x 登录后选仓（见 §2.3）。
- 未合并 main、未推送、未部署；本地临时后台已停止。
- 如需把该分支能力合入当前主线，应基于 `feat/android-api-client`（v1.5.1）重新合并并重设 versionCode，再出安装包。
