# NBS 后端服务导览（Rust + Axum + SeaORM）

本目录是 NBS 糯米电竞门店经营数据管理系统的 Rust Workspace，采用多模块结构，包含 **17 个子工程（crate）**。

## 一、17 个 crate 分组总览

### 1. 启动入口与公共基础（3 个）

| Crate 目录 | 职责说明 |
| --- | --- |
| `api-server` | 唯一可运行 HTTP 服务端（默认 `127.0.0.1:8080`），负责路由分发、CORS、RequestId、JWT 鉴权 |
| `app-core` | 环境变量配置（`config.rs`）、PG/Redis 连接池（`infra.rs`）、Argon2id 密码哈希（`password.rs`）及 19 张表 SeaORM Entity（`entities/`） |
| `common` | 统一错误枚举 `AppError`、HTTP 错误体映射、`RequestId` |

### 2. 已实现核心业务模块（9 个）

| Crate 目录 | 职责说明 |
| --- | --- |
| `auth` | 登录、JWT 签发与校验、Refresh Token 轮换与吊销 |
| `user` | 用户增改查、启停用、防禁用最后一个超管、角色绑定 |
| `rbac` | 角色管理、角色复制、角色成员、32 项权限矩阵、数据范围策略（拒绝 `CUSTOM`） |
| `menu` | 管理后台（`ADMIN`）与小程序（`MINIAPP`）动态菜单树、组件白名单、角色菜单可见性 |
| `audit` | 审计日志写入与分页查询 |
| `workflow` | 营业日报状态机（草稿/待审/通过/驳回/锁定/解锁）、乐观锁、禁止自审 |
| `business` | 门店查询、营业日报 CRUD、更正申请与审批、乐活街店 `Decimal` 公式引擎（`calc.rs`）、月报/总览/趋势 |
| `excel` | `.xlsx` 上传解析、SHA-256 哈希查重、字段级冲突预览、事务确认入库，以及防公式注入的模板/日报/月报导出 |
| `dict` | 字典管理：维护字典类型（如 `yes_no`）与字典项（如 `是: 1`、`否: 0`），提供启停用、排序与公共查询接口 |

### 3. P1 预留空壳模块（5 个，尚未实现）

以下 5 个 crate 目前仅包含占位骨架（各约 10 行），留待后续 P1 阶段开发；当前门店与月报查询暂在 `business` 中实现：

- `store`：多门店扩展与供应商管理
- `product`：商品与分类 SKU 管理
- `purchase`：采购进货记录
- `inventory`：月底盘点、耗材统计与利润率计算
- `report`：跨店对比、同比/环比与分析报表

## 二、单个业务模块内部分层

每个已实现业务模块固定按 4 层拆分：

| 文件 | 职责说明 |
| --- | --- |
| `domain.rs` | 纯业务规则、状态流转、参数校验与常量（**不访问数据库**） |
| `infrastructure.rs` | 全部数据库读写逻辑（使用 SeaORM Entity，**零手写 SQL**） |
| `application.rs` | 业务编排、数据库事务控制、审计日志写入 |
| `interfaces.rs` | 模块对外接口层占位（实际 HTTP 路由统一收敛在 `api-server/src/routes/`） |
| `lib.rs` | 导出当前模块下的子模块 |

> `business/src/calc.rs` 是独立的纯 `rust_decimal::Decimal` 计算引擎，负责将 22 项原始营业输入精确计算为正式财务与经营指标。

## 三、请求调用链示例

以“新增营业日报 `POST /api/v1/business/dailies`”为例：

1. `crates/api-server/src/main.rs`：加载环境变量并初始化 PG / Redis / `AppState`
2. `crates/api-server/src/lib.rs`：经过 `TraceLayer` → `request_id_middleware` → `CorsLayer`
3. `crates/api-server/src/routes/mod.rs`：匹配 `/api/v1/business/dailies` → `routes::business::create_daily`
4. `crates/api-server/src/security.rs`：通过 `AuthUser` 提取器校验 JWT、用户状态、Redis/DB 权限编码
5. `crates/business/src/application.rs`：`BusinessService::create_daily` 编排事务、调用 `calc.rs` 重算指标、写审计日志
6. `crates/business/src/infrastructure.rs`：`DailyRepository` 操作 `app_core::entities::business_daily` 与 `daily_metrics`

## 四、`api-server/src/routes/` 路由索引

| 路由文件 | 对应接口前缀 / 作用 |
| --- | --- |
| `health.rs` | `/health`、`/healthz`（服务与依赖健康检查） |
| `auth.rs` | `/auth/{login,refresh,logout,me,me/permissions}`（认证与当前用户） |
| `me.rs` | `/me/menus`（当前用户双端动态菜单树） |
| `dashboard.rs` | `/dashboard/summary`（首页总览汇总） |
| `business.rs` | `/stores`、`/business/dailies*`、`/business/corrections*`（门店、日报、锁定/解锁、更正审批） |
| `reports.rs` | `/reports/{monthly,overview,trends}`（经营月报、总览与趋势） |
| `excel.rs` | `/imports*`、`/exports/{template,daily,monthly}`（Excel 导入导出） |
| `users.rs` | `/users*`（用户管理与角色分配） |
| `roles.rs` | `/roles*`、`/permissions`（角色 CRUD、复制、成员、数据范围、菜单与权限） |
| `menus.rs` | `/menus*`（双端菜单管理与排序） |
| `dicts.rs` | `/dicts*`（字典类型/字典项 CRUD 与 `/dicts/data/{dictCode}` 查询） |
| `audits.rs` | `/audit-logs`（审计日志分页查询） |

## 五、常用开发与验证命令

```powershell
# 代码格式检查
cargo fmt --all -- --check

# 静态检查（零警告要求）
cargo clippy --workspace --all-targets -- -D warnings

# 运行全部单元测试
cargo test --workspace

# 本地运行服务端（需先在仓库根目录加载 .env 到当前进程环境变量）
cargo run --manifest-path backend/Cargo.toml --package api-server --bin api-server
```

> IDEA 启动注意事项：Working directory 设为仓库根目录，Command 设为 `run --manifest-path backend/Cargo.toml --package api-server --bin api-server`，并通过 EnvFile 插件或环境变量列表注入根目录 `.env`。
