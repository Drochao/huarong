# 华荣仓储 App 1.6.0 交付报告（合入 0.11.0：选仓 + 库位持有 + 盘点提交待审核）

- 交付日期：2026-12-21
- 输入 bundle：`/trae/shared/agv2_56d0c03d564f72784054ebf0d77156720100b6a0/v0.11.0/huarong-feat-inbound-order-slot-holdings-stocktake-review.bundle`
  - 大小 25,666,731 B，SHA-256 `1882bc61ddab72c4eb3452ef8d086a4788bf8182be6ed7d2012b17a3b2df8f51`（与给定一致）
  - 分支头 `0a5a4f6731838ceab3ce91504bebc514fd173155`；已确认合并提交 `a5494cf`（main，App v1.5.1）为其祖先
- 构建方式：bundle 克隆到 `/tmp/huarong-v016`（独立临时目录，未切动工作区分支），只构建 `android-app`；后台用同分支源码构建 0.11.0，仅本地截图使用，已停止。
- 未合并、未推送、未部署。

## 1. 版本与覆盖安装

- `versionCode 12 / versionName 1.6.0`（`aapt2 dump badging` 校验）。
- 对比已上线 1.5.1（versionCode 11）：12 > 11，`applicationId` 与 debug 签名一致，**可直接覆盖安装 1.5.1**，无需卸载。签名证书 SHA-256（两包一致）：`398a14d34ac4d1db6cdedceeaee34003c9538c157e560979d372c62a5748ab2a`。
- 首次启动若本机记住的仓库仍启用则直接进首页；否则回到选仓页（与 1.5.x 行为一致）。

## 2. 三套能力验证

### 2.1 登录后选仓（1.5.x 合并）

- 登录成功拉 `/api/v1/warehouses`，多启用仓进入选仓页；本机记住 `warehouseId`，顶栏显示「仓名 · 编码」并可切换。
- 实测：选仓页展示一号仓/二号仓/三号仓三张卡片；选择一号仓后进入首页，顶栏为「一号仓 · WH-A　切换」；库位页与盘点均为该仓数据。

### 2.2 库位页 `/slots/holdings`

- `GET /api/v1/slots/holdings?warehouseId=…`；库位页顶部显示在库合计，每个库位卡片列出持有批次（客户、唛头、箱数、方量、入库日期），超出折叠。
- 实测：一号仓 3 个库位、在库 3 批 / 35 箱 / 13 方；WH-A-01 持有 2 批、WH-A-02 持有 1 批。

### 2.3 盘点 submit 与未盘确认

- `POST /api/v1/stocktakes/{id}/submit`，带 `items` 与 `confirmUncounted`。
- 有未盘项时先弹「还有 N 项未盘」，列未盘单号并提示「未盘项不会调账，库存保持不变」，确认后才提交，进入待审核并解锁仓库。
- 实测：只盘 1 项后提交，弹窗显示「还有 2 项未盘」及确认/继续盘点按钮；确认后提交成功。
- APK dex 中已确认包含 `/api/v1/slots/holdings`、`/submit`、`confirmUncounted`、`/warehouses?page=1` 字符串。

## 3. 截图（6 张 = 3 个画面 × 横竖）

| 画面 | 1024×483 | 483×1024 |
| --- | --- | --- |
| 登录后选仓 | `warehouse-select-1024x483.png` | `warehouse-select-483x1024.png` |
| 库位持有 | `slot-holdings-1024x483.png` | `slot-holdings-483x1024.png` |
| 盘点未盘确认 | `stocktake-uncounted-1024x483.png` | `stocktake-uncounted-483x1024.png` |

- 渲染：Robolectric 4.14.1 `GraphicsMode.NATIVE` + sdk 34 真实 Compose 绘制；数据来自本地 0.11.0 后台 + `seed`（3 客户 / 6 品名 / 3 仓 9 库位 / 5 入库），另补 2 批当日在库保证盘点 ≥2 项未盘；登录 `clerk / clerk12345`，真实 HTTP；截图前清空本机会话。
- 说明：Compose `AlertDialog` 在独立窗口，activity `decorView` 不含弹窗；盘点两张由「activity 真实渲染 + 最新 Dialog 真实视图按 24dp 边距居中叠加」得到，无模拟数据、无手绘。
- 截图脚手架为临时测试文件，跑完已删除，不进入代码库。

复现命令：

```bash
# 后台（0.11.0 分支源码，仅本地截图）
cd /tmp/huarong-v016/admin-server
PATH=$HOME/toolchain/bin:$PATH cargo build --offline --bins
rm -rf /tmp/huarong-v016db && mkdir -p /tmp/huarong-v016db
DATABASE_URL=sqlite:///tmp/huarong-v016db/local.db ADMIN_PASSWORD=local-test-12345 ./target/debug/seed
BIND_ADDR=127.0.0.1:18088 DATABASE_URL=sqlite:///tmp/huarong-v016db/local.db \
  ADMIN_PASSWORD=local-test-12345 ./target/debug/huarong-admin-server

# App
cd /tmp/huarong-v016/android-app
JAVA_HOME=$HOME/toolchain/jdk-17.0.21.1+2 ANDROID_HOME=$HOME/android-sdk \
  ./gradlew --no-daemon --offline assembleDebug

# 截图（临时脚手架已删除）
HUARONG_API_BASE=http://127.0.0.1:18088 HUARONG_API_USER=clerk HUARONG_API_PASS=clerk12345 \
  HUARONG_SHOT_DIR=/tmp/shots-v016 \
  ./gradlew --no-daemon --offline testDebugUnitTest --tests 'com.huarong.wms.V016Shots'
```

## 4. 交付物与校验值

目录：`release-v0.11.0/android-app-1.6.0/`（共享）/ `delivery/android-v1.6.0-app/`（工作区）

| 文件 | 大小 | SHA-256 |
| --- | --- | --- |
| `huarong-wms-1.6.0-debug.apk` | 9,462,494 B（9.0 MiB） | `1aa1dc8575ef1f3d45a6280cf6385d9261f06c1dd0319dbfb9e1120132de0ece` |
| `screenshots/`（6 张） | 45–97 KB/张 | 见 `SHA256SUMS` |
| `huarong-wms-1.6.0-交付报告.md` | 本文件 | 见 `SHA256SUMS` |
| `SHA256SUMS` | 清单 | `sha256sum -c` 通过 |

## 5. 限制与后续

- 仅 debug 构建，正式发布需 release 签名；`API_BASE_URL` 仍为分支内 `http://47.106.204.96`。
- 本次未合并 main、未推送、未部署；本地临时后台已停止。
- 选仓截图使用种子数据中的三个启用仓；未构造停用仓场景（1.5.0 已单独验收过停用态）。
- 回滚：直接覆盖安装 `release-v1.5.1/huarong-wms-1.5.1-debug.apk` 即可。
