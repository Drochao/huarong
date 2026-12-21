# 后台 0.10.2 部署包说明

- 包名：`huarong-admin-v0.10.2-linux-amd64.tar.gz`，4,108,188 字节
  sha256 `9eea895f50e7a210228f446a908f04a75c303e87e9f88c4653d3823a34fe3132`
- 结构：`./bin/huarong-admin-server`（5,104,296）、`./bin/seed`（3,030,664）、`./web/`（32 文件）、`./VERSION`（`0.10.2`）
- 静态自检：`ldd` 两个二进制均 `statically linked`；解包后 ELF 解析 `PT_INTERP=0`、`DT_NEEDED=0`。

## 本版变更（相对 0.10.1）

1. `POST /api/v1/outbound` 新增可选 `fees[]`（字段同入库：`item`、`amount`、`category` 默认 `out`、
   `paid`、`feeDate` 默认出库日期、`note`）。出库单、`biz_outbound_slot` 扣减、杂费在同一事务内写入，
   任一失败整体回滚；不传 `fees` 时行为与 0.10.1 一致。
2. 随单杂费在开事务前整体校验，错误点名项目（「杂费「过磅费」金额必须是非负数」等）。
3. 杂费 `ref_no` 写本次出库单号，随后由既有「出库结算点」逻辑把该客户未收应收一并标记已收。
4. `/fees` 接口保留给办公室端；无新增迁移。

## 测试

`cargo test --offline`：97 项全绿。`tests/v143_atomic_fees.rs` 共 10 项，出库侧 5 项：
多库位出库+多杂费同事务、第 2 条非法→无出库/无费用/剩余不变、出库失败→无费用、
同 `clientRequestId` 重试不重复、无 `fees` 兼容旧行为。

## 冒烟（解包 + 临时库）

```
GET  /health                                200 ok
POST /api/v1/auth/login                     200 admin
GET  /api/v1/reports/inventory              200 3 仓库
GET  /api/v1/stock?page=1&pageSize=2        200 total=4 items=2
POST /api/v1/inbound (slots[]+fees[])       201 IN-20261221-0001 / WH-A-01+WH-A-02
POST /api/v1/outbound (fees[])              201 OUT-20261221-0001 isPartial=1
POST /api/v1/outbound 同 clientRequestId    201 同一单据（不重复扣减/计费）
GET  /api/v1/fees?customerId=…              200 随单 2 条，refNo=出库单号，已收 30/120
POST /api/v1/outbound（第 2 条杂费 -1）       400 杂费「过磅费」金额必须是非负数
GET  /api/v1/fees?customerId=…              200 费用条数不变（整单回滚）
```

## 启动

```
DATABASE_URL=sqlite:///var/lib/huarong/admin.db ADMIN_PASSWORD=<初始管理员密码> ./bin/seed
BIND_ADDR=0.0.0.0:8080 DATABASE_URL=sqlite:///var/lib/huarong/admin.db ./bin/huarong-admin-server
```

回滚：换回 0.10.1 包，无迁移差异。
