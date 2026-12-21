# 仓库端 App v1.4.4 交付报告（出库杂费随单原子提交）

- 版本：versionName `1.4.4` / versionCode `9`，分支 `feat/android-api-client`
- APK：`huarong-wms-1.4.4-debug.apk`，9,429,726 字节
  sha256 `5d6a277ab03aeb96a735654c44a620f254fc519804ad97284e341e185b2e085e`
- 配套后台：`huarong-admin-v0.10.2-linux-amd64.tar.gz`（`POST /outbound` 新增 `fees[]`）
- 截图：`screenshots/` 共 41 张（1024×483 / 483×1024，Robolectric 真实 Compose 渲染）

## 改动

- App 出库不再调 `/fees` 预存，已选杂费放进 `OutboundRequest.fees` 随出库一次提交；
  出库单、出库库位扣减、杂费由后台同一事务写入。
- `UiState.outRequestId` 在开始出库时生成，成功后才清空；提交失败重试复用同一
  `clientRequestId`，后台幂等回放，不重复计费、不重复扣减库存。
- 提交前校验「已选但金额为空/为 0」的杂费，提示具体项目；失败提示「出库失败：…」，
  停留确认页，箱数/体积/杂费勾选全部保留。
- 删除了原先逐条 `createFee` 的 `saveSceneFees()` 路径（入库、出库都不再使用）。

## 截图证据

| 场景 | 文件 |
| --- | --- |
| 出库杂费随单 + 应收合计同屏（勾选装卸费/叉车费，合计 ¥350 未付，应收合计 ¥350） | `outbound-fee-order-1024x483.png` |
| 出库失败保留输入（真实 404 → toast「出库失败：批次不存在」，仍在确认页，箱数 1/体积 1.0 保留） | `outbound-fail-keep-input-1024x483.png` |
| 出库确认页应收/杂费（竖屏） | `outbound-receivable-483x1024.png`、`outbound-fee-483x1024.png` |

## 验证

- 后端 `cargo test --offline` 97 项全绿，其中 `tests/v143_atomic_fees.rs` 10 项：
  入库 5 项（v1.4.3 已验）+ 出库 5 项（多库位出库+多杂费、第 2 条非法→无出库/无费用、
  出库失败→无费用、同幂等号重试不重复、无 `fees` 兼容旧路径）。
- 0.10.2 包内真实进程冒烟：`POST /outbound` 带 `fees[]` → 201 `OUT-20261221-0001`（部分出库）；
  同 `clientRequestId` 重试返回同一单据；随单杂费 2 条且 `refNo=outNo`、出库结算点标记已收；
  第 2 条杂费 -1 → 400「杂费「过磅费」金额必须是非负数」，费用总数不变；库位扣减只发生一次。
- APK 经 aapt2 校验 `versionCode 9 / versionName 1.4.4`。

## 构建与回滚

```
cd android-app
JAVA_HOME=<jdk17> ANDROID_HOME=<sdk34> ./gradlew --no-daemon assembleDebug
```

回滚：代码 revert 本轮提交；APK 回退 `release-v1.4.3/huarong-wms-1.4.3-debug.apk`，
后台回退 `release-v1.4.3/huarong-admin-v0.10.1-linux-amd64.tar.gz`。
未合并 main、未推送、未部署。
