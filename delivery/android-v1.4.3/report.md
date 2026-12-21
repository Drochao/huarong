# 仓库端 App v1.4.3 交付报告（杂费随单原子提交 + P2）

- 版本：versionName `1.4.3` / versionCode `8`，分支 `feat/android-api-client`
- APK：`huarong-wms-1.4.3-debug.apk`，9,429,726 字节
  sha256 `ec99bc23ce7e36c001ded687634bf4290421dc4ca11f926e952d16bbef5485a2`
- 配套后台：`huarong-admin-v0.10.1-linux-amd64.tar.gz`（新增 `POST /inbound` 的 `fees[]`）
- 截图：`screenshots/` 共 39 张（Robolectric 真实 Compose 渲染，1024×483 / 483×1024）

## P1 杂费原子提交

- `POST /inbound` 请求体新增 `fees[]`；App 不再预保存杂费，把已选杂费随入库一次提交，
  批次、库位、杂费由后台同一事务写入，任一失败整单回滚。
- 同一张入库单的重试复用同一 `clientRequestId`（`UiState.inRequestId` 在开始录入时生成，
  成功后才清空），后台幂等回放，重试不重复入账批次或杂费。
- 提交前先校验「已选但金额为空/为 0」的杂费，直接提示具体项目，不静默丢弃。
- 失败提示带具体原因：`入库失败：<后台信息>`，后台校验错误会点名具体项目
  （如「杂费「叉车使用费」金额必须是非负数」），页面停留在确认库位，全部输入保留。
- 证据：
  - `screenshots/inbound-fail-keep-input-1024x483.png`：真实 404「入库失败：客户不存在」，
    仍停在确认库位页、库位待定保持已选；用例断言 `page == IN_SLOT`、`feePickedCount == 1`。
  - 后端 `tests/v143_atomic_fees.rs` 5 项：多库位+多杂费同事务写入、第 2 条杂费非法→
    无批次/无库位占用/无费用、入库失败→无费用、同 `clientRequestId` 重试不重复、无 `fees` 兼容旧行为。
  - 0.10.1 包冒烟：带 `slots[]+fees[]` 入库 201；同 `clientRequestId` 重试返回同一批次且杂费仍 2 条；
    第 2 条杂费金额 -1 → 400「杂费「叉车使用费」金额必须是非负数」，杂费总数不变。

## P2

| 项 | 处理 | 证据 |
| --- | --- | --- |
| 杂费空态方向写错 | 文案改为「未选杂费（点选列表中的项目）」 | `inbound-fee-unselected-1024x483.png` |
| 首页仓库信息重复 | 正文只留日期与星期，仓库信息只在顶栏一处 | `home-landscape-1024x483.png`、`home-portrait-483x1024.png` |
| 超容卡片「不可选」 | 超容卡片副标题补「· 不可选」，点击仍会弹出拒绝提示 | `inbound-slot-over-1024x483.png`、`inbound-no-slot-1024x483.png` |
| 自动取消超容选中 | 已选库位一旦变为超容立即移出并提示「WH-A-01 超出容量，已自动取消选择」 | `inbound-auto-cancel-over-1024x483.png` |
| 杂费失败保留输入 | 独立截图 | `inbound-fail-keep-input-1024x483.png` |

## 验证

- 截图用例 37 个，本轮受影响 9 个全部重跑通过。
- 后端 `cargo test --offline` 92 项全绿；APK 经 aapt2 校验 `versionCode 8 / versionName 1.4.3`。

## 构建与回滚

```
cd android-app
JAVA_HOME=<jdk17> ANDROID_HOME=<sdk34> ./gradlew --no-daemon assembleDebug
```

回滚：代码 revert 本轮提交；APK 回退 `release-v1.4.2/huarong-wms-1.4.2-debug.apk`，
后台回退 `release-v1.4.2/huarong-admin-v0.10.0-linux-amd64.tar.gz`。
未合并 main、未推送、未部署。
