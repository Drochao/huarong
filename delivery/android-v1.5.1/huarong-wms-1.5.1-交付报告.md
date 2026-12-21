# 华荣仓储现场端 v1.5.1 交付报告（切仓后「最近录入」修复）

- 交付日期：2026-12-21
- 交付范围：修复「切仓后最近录入未刷新」一处，重出 APK；仅重截「切仓后首页」横竖两张，其余 6 张沿用 v1.5.0。
- 代码基线：`feat/android-api-client` @ `717a19a`（修复提交；其父 `73d4cf1` 为 v1.5.0 报告文档提交，`c3a678d` 为 v1.5.0 功能提交）
- 后台：未改动。

## 1. 问题与修复

- 现象：顶栏切仓后，首页看板显示「在库 2 批」，但「最近录入」显示「本仓最近 0 批」；退出重登则正常。
- 根因：`selectWarehouse()` 先把 `recent` 清空，随后只调用 `loadWarehouseDataQuietly()`（仅 slots + stock），没有像登录路径那样拉 `inboundList`，导致最近录入一直为空。
- 修复（`android-app/app/src/main/java/com/huarong/wms/WmsViewModel.kt`）：切仓后的加载改为与登录同口径的完整加载 `loadWarehouseData(warehouse.id)`，一次刷新库位、库存、最近录入；其余逻辑与清空动作不动。

```kotlin
viewModelScope.launch {
    refreshDashboardQuietly()
    // 与登录后首次加载同口径：库位、库存、最近录入一起刷新，避免切仓后「最近录入」仍为空。
    loadWarehouseData(warehouse.id)
}
```

- 版本：`versionCode 11 / versionName 1.5.1`。

## 2. 验证

- 自动化：截图脚手架在切仓后断言 `page == HOME && warehouseId == WH-B && slots 非空 && recent 非空`，并校验 `recent.size == 2`，通过。
- 视觉：新截的切仓后首页「最近录入」为「本仓最近 2 批 · 可改单」，与看板「在库 2 批」一致；横竖屏一致。
- 构建：`./gradlew --no-daemon --offline assembleDebug` 成功；`aapt2 dump badging` 确认 `versionCode='11' versionName='1.5.1'`。

## 3. 交付物与校验值

目录：`release-v1.5.1/`

| 文件 | 大小 | SHA-256 |
| --- | --- | --- |
| `huarong-wms-1.5.1-debug.apk` | 9,446,110 B（9.0 MiB） | `b9c9a7dd4e9fe54b237fdb61807f926bf9a963661191768a69bd908d9ebce742` |
| `huarong-feat-android-api-client-1.5.1.bundle` | 21 MiB | `2ffba024965262834b0a69f38b6841256329894794860fecbc283fff6244d928` |
| `huarong-wms-1.5.1-交付报告.md` | 本文件 | 见 `SHA256SUMS` |
| `screenshots/`（8 张） | 8 张 PNG | 见 `SHA256SUMS` |

Bundle：`git bundle verify` 通过，含 `refs/heads/feat/android-api-client = 717a19ae324f9a192c550f04e117dda5a7cf013f`，完整历史。

## 4. 截图（8 张，2 张更新）

| 验收项 | 1024×483 | 483×1024 | 本次状态 |
| --- | --- | --- | --- |
| 选仓页 + 停用仓 | `warehouse-select-1024x483.png` | `warehouse-select-483x1024.png` | 沿用 v1.5.0（哈希不变） |
| 单仓直进首页（顶栏无切换） | `warehouse-single-home-1024x483.png` | `warehouse-single-home-483x1024.png` | 沿用 v1.5.0（哈希不变） |
| 顶栏「仓名 · 编码 + ⇄」+ 切仓后首页 | `warehouse-switched-home-1024x483.png` | `warehouse-switched-home-483x1024.png` | **本次重截**：最近录入 2 批 |
| 退出重登回上次仓 | `warehouse-relogin-home-1024x483.png` | `warehouse-relogin-home-483x1024.png` | 沿用 v1.5.0（哈希不变） |

截图口径与 v1.5.0 一致：Robolectric 4.14.1 `GraphicsMode.NATIVE` + sdk 34 真实 Compose 渲染；本地 `admin-server` 0.10.2 + 临时库 `seed` 数据（WH-A、WH-B 启用，WH-C 停用）；真实 HTTP 登录 `clerk/clerk12345`；截图前清空本机会话。

复现命令：

```bash
# 后台
cd admin-server
PATH=$HOME/toolchain/bin:$PATH cargo build --offline --bins
rm -rf /tmp/huarong-v150 && mkdir -p /tmp/huarong-v150
DATABASE_URL=sqlite:///tmp/huarong-v150/local.db ADMIN_PASSWORD=local-test-12345 ./target/debug/seed
BIND_ADDR=127.0.0.1:18088 DATABASE_URL=sqlite:///tmp/huarong-v150/local.db \
  ADMIN_PASSWORD=local-test-12345 ./target/debug/huarong-admin-server

# 切仓后首页重截（临时脚手架，交付时已移除）
cd android-app
HUARONG_API_BASE=http://127.0.0.1:18088 HUARONG_API_USER=clerk HUARONG_API_PASS=clerk12345 \
  HUARONG_SHOT_DIR=/tmp/shots-v151 \
  ./gradlew --no-daemon --offline testDebugUnitTest --tests 'com.huarong.wms.WarehouseSwitchShots'
```

## 5. 未扩大改动

- 仅改 `WmsViewModel.selectWarehouse()` 的加载调用与版本号，未动 UI、接口、后台与其他页面。
- 截图脚手架为临时测试文件，跑完已删除；产品代码之外无仓库改动（交付产物除外）。
- 顶栏、选仓页、单仓行为与 v1.5.0 完全一致。

## 6. 回滚

- APK：回退安装 `release-v1.5.0/huarong-wms-1.5.0-debug.apk`（sha `95f2ddb5…`）。
- 代码：`git revert 717a19a` 即可回到 v1.5.0 行为（切仓后最近录入为空的老问题会复现）。
