# 仓库端 App v1.4.2 交付报告（二轮走查修复）

- 版本：versionName `1.4.2` / versionCode `7`
- 分支：`feat/android-api-client`，提交 `5b59537`
- APK：`huarong-wms-1.4.2-debug.apk`，9,715,722 字节
  sha256 `dbf7c0869d0d63f116c70f40afe1c2a584ed0d0e4f57411904ddd013ae0a24a8`
- 截图：`screenshots/` 共 38 张，Robolectric 真实 Compose 渲染，尺寸 1024×483 / 483×1024
- 后端：本轮无改动，直接复用 `huarong-admin-v0.10.0-linux-amd64.tar.gz`
  （sha256 `358db0742d7fc1557364bde61c6727872d1263e6b56783dfab9479c45433da16`）

## P0

### 1. 超容库位彻底不可选

- `WmsViewModel.toggleInSlot()` 先做「加入后会不会超容」预判，超容直接拒绝并 toast
  「库位 WH-A-01 剩余容量不足，不可选」；任何已选库位一旦超容立即自动移出选择。
- 卡片：超容库位红底红框 + 红字「超出容量」，`clickable(enabled=false)`，没有「选它/已选」。
- 保留警示条与红色标记，不会出现「已选 + 超出容量」。
- 证据：`screenshots/inbound-slot-over-1024x483.png`（红字 + 点击被拒 toast + 无已选）、
  `inbound-slot-over-483x1024.png`。
- 断言：`renderSlotOver` 里 `check(!inSlotPicks.containsKey(nearId))` 且 `check(plans.none { it.over })`。

### 2. 推荐不再回退超容位

- `Fmt.recommendSlot()` 删除 `?: active.maxByOrNull { freeCbm }` 回退，只返回
  `freeCbm >= 所需体积 && freeWeightTon >= 所需重量` 的库位，否则返回 `null`。
- `recommendSlot == null` 时不再显示「推荐 XX / 选它」，改为警示条
  「无可用库位，请选择「库位待定」或调整箱数/体积」；所有超容卡片均不可点，待定可选。
- 证据：`screenshots/inbound-no-slot-1024x483.png`。

## P1

### 3. 杂费合计文案

- 未选任何杂费：显示「未选杂费（点选左侧项目录入金额）」。
- 已选且未付：显示「杂费合计 ¥x · 未付 ¥y」；已选且全部已付：才显示「全部已付」。
- 单条默认仍是「未付」，点选不会自动变已付。
- 证据：`screenshots/inbound-fee-unselected-1024x483.png`、
  `inbound-fee-all-paid-1024x483.png`、`inbound-fee-1024x483.png`（未付态）。

### 4. 杂费保存不再静默吞错

- `saveSceneFees()` 逐条提交并检查结果，任一条失败返回
  「杂费保存失败：<项目> <原因>」，主流程立即中止并保留全部输入。
- 入库改为「先存杂费，再提交入库单」，避免主单成功而杂费少计；出库原本就是杂费先落库，同步改为失败即中止。
- 证据：`screenshots/fee-save-error-1024x483.png`
  （真实 404：客户不存在 → toast「杂费保存失败：装卸费 客户不存在」，仍停在确认库位页，待定保持已选）。
- 断言：失败后 `page == IN_SLOT` 且 `feePickedCount == 1`（输入未丢）。

## P2

| 项 | 处理 | 证据 |
| --- | --- | --- |
| 5. 竖屏「退出」裁切 | 竖屏仓库码改为占剩余宽度右对齐，退出按钮先量宽，外层右留 10dp | `home-portrait-483x1024.png`、`inbound-slot-over-483x1024.png` |
| 6. 出库主按钮颜色 | 首页「出库」由近黑 `Ink` 改为品牌深蓝 `Brand`，与入库一致 | `home-landscape-1024x483.png` |
| 7. 首页仓库信息重复 | 合并为一行「星期一 · 设备即仓库 · 本机仓库 一号仓 · WH-A，录单自动归本仓」，删掉徽标和重复说明 | `home-landscape-1024x483.png`、`home-portrait-483x1024.png` |
| 8. 补录文案 | 改为中性「回填进仓日期」 | `home-landscape-1024x483.png` |
| 9. 入库唛头手填 | 删除手填输入框，改为只读展示「唛头（仅档案点选）」，未选显示「未选唛头」；`onMarkNoChange` 已移除 | `inbound-confirm-1024x483.png`、`inbound-confirm-483x1024.png` |

## 验证

- 截图用例：34 个（全量 33 项绿 + 新增「全部已付」1 项单独跑绿），共 38 张图。
- 后端未改，`cargo test` 结果沿用 0.10.0 的 87 项全绿。
- 已知取舍：入库杂费的 `refNo` 在入库单创建前无法拿到批次号，故留空并在备注写「现场录入」；
  金额、客户、日期、已付标记均完整，办公室仍可按客户结算。

## 构建与回滚

```
cd android-app
JAVA_HOME=<jdk17> ANDROID_HOME=<sdk34> ./gradlew --no-daemon assembleDebug
```

回滚：`git revert 5b59537`，APK 回退用 `release-v1.4.1/huarong-wms-1.4.1-debug.apk`。
未合并 main、未推送、未部署。
