# 后台 0.10.1 部署包说明

- 包名：`huarong-admin-v0.10.1-linux-amd64.tar.gz`，4,106,717 字节
  sha256 `9f8acec60140483f5898b9c2a9dcbce049d39486edd4de4114d193a3da9f2238`
- 结构：`./bin/huarong-admin-server`（5,102,792）、`./bin/seed`（3,030,632）、`./web/`（32 个文件）、`./VERSION`（`0.10.1`）
- 静态链接：`ldd` 两个二进制均为 `statically linked`；沙箱无 `file`，用 ELF 解析补充证据：
  无 `PT_INTERP`、`DT_NEEDED` 条目数为 0。

## 本版变更（相对 0.10.0）

1. `POST /api/v1/inbound` 新增可选 `fees[]`：`item`、`amount`、`category`（默认 `in`）、
   `paid`、`feeDate`（默认取进仓日期）、`note`。批次、批次库位、库位占用、杂费在同一事务内写入，
   任一失败整体回滚；不传 `fees` 时行为与 0.10.0 完全一致。
2. 随单杂费在开事务前整体校验，错误信息点名项目：
   「杂费「叉车使用费」金额必须是非负数」「杂费「X」类别只能是 in、out 或 other」等。
3. 杂费单号在事务内按 `FY-YYYYMMDD-####` 生成，`ref_no` 写入批次号，`direction=receivable`。
4. `/fees` 等办公室端接口保持不变。
5. 无新增迁移，沿用 0009。

## 测试

`cargo test --offline`：92 项全绿，其中 `tests/v143_atomic_fees.rs` 5 项覆盖：
多库位+多杂费同事务、第 2 条杂费非法→无批次/无库位/无费用、入库失败→无费用、
同 `clientRequestId` 重试不重复、不传 `fees` 的旧行为。

## 冒烟（解包后在临时库上跑）

```
GET  /health                                  200 {"status":"ok"}
POST /api/v1/auth/login                       200 admin
GET  /api/v1/reports/inventory                200 3 个仓库
GET  /api/v1/stock?page=1&pageSize=2          200 total=4 items=2
POST /api/v1/inbound (slots[]+fees[])         201 IN-20261221-0001 / WH-A-01+WH-A-02
POST /api/v1/inbound 同 clientRequestId 重试   201 同一批次
GET  /api/v1/fees?customerId=…                200 关联本单 2 条（已付 150）
POST /api/v1/inbound（第 2 条杂费 -1）          400 杂费「叉车使用费」金额必须是非负数
GET  /api/v1/fees?customerId=…                200 仍为 2 条（整单回滚）
```

## 启动

```
DATABASE_URL=sqlite:///var/lib/huarong/admin.db ADMIN_PASSWORD=<初始管理员密码> ./bin/seed
BIND_ADDR=0.0.0.0:8080 DATABASE_URL=sqlite:///var/lib/huarong/admin.db ./bin/huarong-admin-server
```

回滚：换回 0.10.0 包即可，数据无迁移差异。
