# 后台 v0.10.0 标准部署包

- 包名：`huarong-admin-v0.10.0-linux-amd64.tar.gz`，4,101,917 字节
- sha256：`358db0742d7fc1557364bde61c6727872d1263e6b56783dfab9479c45433da16`
- 包内结构（仿 v0.9.0）：

```
./bin/huarong-admin-server   5,088,264 字节  sha256 b245cd71e38ee38f2996a4c54afb605f846a8a38d33a5d49954220d93d6639c3
./bin/seed                   3,030,664 字节  sha256 d16884b963e01ae5f4505da324cefb80d2135b2cbfa46f365fccb32876b3c3b1
./web/                       32 个文件（当前 admin-web 构建产物，含 assets/、index.html、图标）
./VERSION                    内容为纯版本号 0.10.0（无换行）
```

## 静态链接确认

沙箱无 `file` 命令，改用 `ldd` + ELF 结构验证，两者结论一致：

```
$ ldd bin/huarong-admin-server
        statically linked
$ ldd bin/seed
        statically linked

ELF 解析（python）：
huarong-admin-server  no PT_INTERP  DT_NEEDED: 0
seed                  no PT_INTERP  DT_NEEDED: 0
```

无 PT_INTERP、无任何 DT_NEEDED，等价于 `file` 的 `statically linked`；
产物为 musl 静态链接（`x86_64-unknown-linux-musl`）。

## 启动冒烟（包内二进制 + 全新临时库）

```
tar xzf huarong-admin-v0.10.0-linux-amd64.tar.gz -C /tmp/pkgtest
DATABASE_URL=sqlite:///tmp/pkgdb/local.db ADMIN_PASSWORD=deploy-test-12345 ./bin/seed
BIND_ADDR=127.0.0.1:18089 DATABASE_URL=sqlite:///tmp/pkgdb/local.db ADMIN_PASSWORD=deploy-test-12345 ./bin/huarong-admin-server
```

结果（真实 HTTP 调用）：

| 检查 | 结果 |
| --- | --- |
| `GET /health` | 200 `{"status":"ok"}` |
| `POST /api/v1/auth/login`（admin） | 200，角色 admin，下发会话 Cookie 与 CSRF |
| `GET /api/v1/reports/inventory` | 200，返回 `month/asOf/items/totals/warehouses`，3 个仓库 |
| `GET /api/v1/stock?page=1&pageSize=2` | 200，`total=4 page=1 pageSize=2`，返回 2 条（分页生效） |
| `POST /api/v1/inbound`（`slots[]` 多库位） | 201，`slotCodes="WH-A-01+WH-A-02"`，10 箱 / 20 方，`deviceCode` 留痕 |
| `POST /api/v1/auth/verify-password`（错误密码） | 400 `{"code":"BAD_REQUEST","message":"密码错误，操作未执行"}` |

## 与 v0.9.0 的接口差异

- 新增 `POST /api/v1/auth/verify-password`：口令门只校验不建会话。
- 新增 `DELETE /api/v1/batches/{id}`：密码确认后删除当日入库单并释放库位占用；
  已有出库/转仓/盘点引用返回 409。
- `PATCH /api/v1/batches/{id}` 新增 `markId`（改单唛头必须取档案）。
- `POST /api/v1/fees` 新增 `paid`；新增权限点 `fee:write`（clerk 可录现场杂费）。
- 无新迁移，沿用 `0009_multi_slot.sql`，老库可直接升级。

## 构建命令（musl 静态）

```
cd admin-server
export PATH=$HOME/toolchain/bin:$PATH
export CC_x86_64_unknown_linux_musl=$HOME/toolchain/bin/cc-musl
export AR_x86_64_unknown_linux_musl=$HOME/toolchain/bin/ar-musl
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=$(ls -d $HOME/.rustup/toolchains/*/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld | head -1)
cargo build --release --target x86_64-unknown-linux-musl --bins --offline
```

## 回滚

- 保留旧包 `deploy-v90/huarong-admin-v0.9.0-linux-amd64.tar.gz`，直接替换 `bin/` 即回到 0.9.0。
- 代码回滚：`git revert 6029fc1`（分支 `feat/android-api-client`）。
- 数据库无需回滚（无新迁移）。

未合并 main、未部署。
