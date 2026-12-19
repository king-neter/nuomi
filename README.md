# NBS 糯米电竞门店经营数据管理系统

设计实施基线：[NBS_详细技术设计说明书_V1.2.md](./NBS_详细技术设计说明书_V1.2.md)

## 当前进度

- `NBS-001`（仓库和本地环境骨架）：已完成目录结构、版本锁定、`.env.example`、`docker-compose.yml`、非超级用户初始化脚本，并在 `192.168.176.130` 上容器化运行 PostgreSQL 16 + Redis 7（原有 MySQL/原生 Redis 已卸载）。
- `NBS-002`（Rust workspace / Axum 骨架）：16 个 crate 工作区、`common` 统一错误/RequestId、`app-core` 脱敏配置、`api-server` 健康检查端点与单元测试已通过。
- `NBS-003`（PostgreSQL 迁移体系与幂等 Seed）：已完成 `0001`/`0002` 迁移（21 张表：20 张 P0 业务表 + `schema_migrations`）、`0001_seed_rbac_and_store.sql`、`scripts/db-migrate.{sh,ps1}` 与 [docs/database/README.md](./docs/database/README.md)，并在远端 `nbs-postgres` 上通过非超级用户 `nbs_dev` 两次幂等执行与约束违例测试。
- `NBS-004`（React 管理后台骨架）：`apps/admin-web` 已通过 `pnpm lint` / `pnpm typecheck` / `pnpm test`（5/5） / `pnpm build`。
- `NBS-005`（uni-app 微信小程序骨架）：`apps/miniapp`（Vue 3 + TS + Vite，不使用 Taro）已完成 8 个预注册页面、路由白名单、自定义 TabBar 与双端一致契约，通过 `typecheck` / `test`（11/11） / `build:mp-weixin`（`lint` 0 error / 28 style warning）。
- `NBS-006 / 007 / 008 / 009 / 011`（真实认证、RBAC、双端动态菜单与乐活街店营业闭环）：已完成 SeaORM/Redis 接入、Argon2id + JWT 轮换撤销、审计日志、门店/日报/审核/更正/月报/总览真实 API、`business` 纯 Rust `Decimal` 统一计算引擎（含截图第 1 行、第 18 行负数 `-59.00` 精确对账）、PC 管理后台全套真实页面与 uni-app 小程序（H5 预览 + 微信小程序）全套营业录入/记录/审核/详情/月报页面。
- 字段与公式口径：[docs/excel/NBS-010_字段与公式草案_乐活街店.md](./docs/excel/NBS-010_字段与公式草案_乐活街店.md)（已基于 `2026-02` 报表截图逐笔核验；当前数据库预置 4 天 100% 核验样本，其余日期待取得原 `.xlsx` 文件后导入校准）。
- 外部依赖说明：容器化基础设施已部署在 `192.168.176.130`（`/opt/nbs-infra`，Docker `26.1.4` + Compose `v2.27.1`，运行 `nbs-postgres` `5432` 与 `nbs-redis` `6379`，密码存于远端 `/opt/nbs-infra/.env` 权限 `600`）；远端原有 MySQL `8.4.6` 与原生 Redis `7.4.5` 已彻底清理卸载，统一容器化。本机 Windows 已安装 `Rust 1.100.1`（`rustfmt`/`clippy`）+ `MSVC C++ Build Tools`，无需 WSL2 / Docker Desktop。

## 技术栈与锁定版本

| 层次 | 选型 | 锁定配置 |
| --- | --- | --- |
| PC 管理后台 | React + TypeScript + Vite + Ant Design | `apps/admin-web`（待 NBS-004） |
| 微信小程序 | uni-app + Vue 3 + TypeScript | `apps/miniapp`（待 NBS-005） |
| 后端 | Rust + Axum + Tokio + SeaORM | `rust-toolchain.toml`（`1.100.1`） |
| 数据库 | PostgreSQL 16 | `postgres:16.16-alpine3.23` |
| 缓存 | Redis 7 | `redis:7.4.12-alpine3.22` |
| Node / 包管理 | Node.js 22 LTS + pnpm | `package.json`（`pnpm@10.34.10`） |

## 目录结构

```text
.
├── apps/
│   ├── admin-web/        # React 管理后台（src 子目录已预建）
│   └── miniapp/          # uni-app 微信小程序（目录已预建）
├── backend/
│   └── crates/           # Rust workspace crates（NBS-002 初始化）
├── database/
│   ├── migrations/       # 数据库迁移（NBS-003 初始化）
│   ├── seed/             # 种子数据
│   └── fixtures/         # 测试样例数据
├── deploy/
│   ├── docker/           # 容器初始化脚本
│   ├── scripts/          # 部署脚本
│   └── backup/           # 备份脚本（备份文件已忽略）
├── docs/                 # 需求、架构、数据库、API、Excel、测试、部署文档
├── scripts/              # 辅助脚本
├── storage/              # 受控本地上传目录（内容不入 Git）
├── docker-compose.yml
├── .env.example
├── package.json
├── pnpm-workspace.yaml
└── rust-toolchain.toml
```

## 环境前置说明

推荐环境：Windows 11 + WSL2 Ubuntu 24.04 LTS + Docker Desktop + Rust `1.100.1` + Node.js 22 LTS + pnpm `10.34.10`。

在当前执行机上检查结果（2026-12-19）：

- 已就绪：`git 2.51.0`、`node v22.22.0`、`corepack 0.34.0`
- 未安装 / 未启用：`Rust / Cargo`、`Docker Desktop`、`WSL2`、`pnpm`（可通过 `corepack enable` 启用）

> 在 Docker、Rust 和 pnpm 尚未就绪前，以下启动命令尚未在本机实际跑通。安装后请逐条验证并更新状态。

## 本地启动流程（目标命令）

1. 复制环境变量模板并修改密码/密钥（`.env` 禁止提交 Git）：

   ```bash
   cp .env.example .env
   ```

2. 启动 PostgreSQL 16 与 Redis 7（首次启动会通过 init 脚本创建非超级用户 `APP_DB_USER`）：

   ```bash
   docker compose up -d
   docker compose ps
   ```

   停止服务（保留命名卷中的数据，不会删除数据库）：

   ```bash
   docker compose stop
   ```

   > 严禁在未备份情况下执行 `docker compose down -v`，否则会删除命名卷 `nbs_pg_data` 和 `nbs_redis_data`。

3. 启用 pnpm 并安装前端依赖：

   ```bash
   corepack enable
   pnpm install
   ```

4. 后端与前端应用启动命令将在 `NBS-002`～`NBS-005` 完成后补充为实测命令。

## 开发红线

- 禁止提交 `.env`、真实密码、Token、AppSecret 或密钥到 Git。
- 金额字段统一使用 PostgreSQL `NUMERIC` 与 Rust `Decimal`，禁止浮点。
- 未取得真实 Excel 样本和口径确认前，不得猜测生产字段与经营公式。
- 合并前检查命令将在脚手架就绪后启用：`cargo fmt --check`、`cargo clippy`、`cargo test --workspace`、`pnpm lint`、`pnpm typecheck`、`pnpm test`、`pnpm build`。
