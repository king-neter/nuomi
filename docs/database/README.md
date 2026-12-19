# NBS 数据库设计、迁移与 Seed 说明（NBS-003）

设计基线：[NBS_详细技术设计说明书_V1.2.md](../../NBS_详细技术设计说明书_V1.2.md)（第 4、5、6、7、8、10、12.4 节）

## 1. 目录结构

```text
database/
├── migrations/
│   ├── 0001_init_core_tables.sql                # P0 核心基础表（11 张）
│   └── 0002_init_business_and_import_tables.sql # P0 经营、审核、导入与审计表（9 张）
├── seed/
│   └── 0001_seed_rbac_and_store.sql             # 幂等基础 Seed
└── fixtures/                                    # 脱敏测试样例（待 NBS-010 后按需补充）

scripts/
├── db-migrate.sh                                # Linux / macOS / WSL2 / CI 迁移与 Seed 工具（LF）
└── db-migrate.ps1                               # Windows PowerShell 迁移与 Seed 工具
```

## 2. 迁移命名与追踪规范

- 文件名格式：`<四位递增版本号>_<英文小写下划线描述>.sql`，例如 `0001_init_core_tables.sql`。
- 追踪表：`schema_migrations`（由迁移脚本自动创建并维护）：
  - `version VARCHAR(32) PRIMARY KEY`：版本号（如 `0001`、`0002`）；
  - `name VARCHAR(255) NOT NULL`：迁移文件名；
  - `checksum CHAR(64) NOT NULL`：文件内容的 SHA-256 十六进制摘要；
  - `applied_at TIMESTAMPTZ NOT NULL DEFAULT NOW()`：应用时间。
- 事务原子性：每条迁移脚本由 runner 自动包裹在 `BEGIN ... COMMIT` 中，并开启 `ON_ERROR_STOP=1`，与 `INSERT INTO schema_migrations` 同事务提交。
- 禁止篡改已执行迁移：若已应用的 `version` 对应文件校验和发生变化，runner 会立即报错并中止执行。任何结构变更必须通过**新增更高版本迁移文件**完成。
- 换行与编码：`.sql` / `.sh` / `.md` 统一 UTF-8 无 BOM + LF；`.ps1` 遵循 `.gitattributes` 使用 CRLF。

## 3. 执行方式

### Linux / macOS / WSL2 / 服务器容器

```bash
# 方式一：通过 DATABASE_URL（严禁在日志中打印真实密码）
export DATABASE_URL="postgres://nbs_dev:<password>@127.0.0.1:5432/nbs_dev"
./scripts/db-migrate.sh --all           # 执行迁移 + Seed（默认）
./scripts/db-migrate.sh --migrate-only  # 仅执行迁移
./scripts/db-migrate.sh --seed-only     # 仅执行 Seed
./scripts/db-migrate.sh --status        # 查看已应用迁移清单

# 方式二：直接进入 PostgreSQL 容器执行（使用非超级用户 nbs_dev）
PGUSER=nbs_dev PGDATABASE=nbs_dev PGPASSWORD="<password>" \
  ./scripts/db-migrate.sh --docker-container nbs-postgres --all
```

### Windows PowerShell

```powershell
$env:DATABASE_URL = "postgres://nbs_dev:<password>@127.0.0.1:5432/nbs_dev"
.\scripts\db-migrate.ps1 -Mode all
.\scripts\db-migrate.ps1 -Mode status
```

## 4. P0 表结构清单（共 20 张业务表 + 1 张迁移表）

### 通用约定（V1.2 第 4.1 节）

- 主键统一 `UUID`，使用 PostgreSQL 16 内置 `gen_random_uuid()`（无需额外超级用户扩展）；
- 金额统一 `NUMERIC(14,2)`，禁止使用浮点类型；比率字段使用明确精度 `NUMERIC`；
- 营业日期使用 `DATE`，时间戳统一使用 `TIMESTAMPTZ`；
- 重要表包含 `created_at`、`updated_at`、必要外键、唯一约束、CHECK 枚举约束与索引；
- 已审核数据禁止物理删除（相关外键使用 `ON DELETE RESTRICT`）。

### `0001_init_core_tables.sql`（11 张）

| 表名 | 用途 | 关键约束 |
| --- | --- | --- |
| `stores` | 门店主数据（预留多门店） | `UNIQUE(store_code)`、`CHECK(status IN (0,1))` |
| `users` | 系统用户 | `UNIQUE(username)`、`CHECK(status IN ('ACTIVE','DISABLED','LOCKED'))`、`permission_version >= 1` |
| `user_identities` | 微信等外部身份绑定 | `UNIQUE(provider, provider_subject)`、FK `users` |
| `roles` | RBAC 角色 | `UNIQUE(role_code)`、`is_system`、`CHECK(status IN ('ACTIVE','DISABLED'))` |
| `permissions` | 权限编码字典 | `UNIQUE(permission_code)`、`CHECK(permission_type IN ('API','BUTTON','PAGE','DATA'))` |
| `user_roles` | 用户-角色关联 | `PK(user_id, role_id)`、`role_id ON DELETE RESTRICT` |
| `role_permissions` | 角色-权限关联 | `PK(role_id, permission_id)`、`permission_id ON DELETE RESTRICT` |
| `menus` | PC / 小程序动态菜单 | `UNIQUE(platform, menu_code)`、`CHECK(platform IN ('ADMIN','MINIAPP'))`、`CHECK(NOT is_tab OR tab_order IS NOT NULL)`、FK `permissions(permission_code)` |
| `role_menus` | 角色可见菜单 | `PK(role_id, menu_id)` |
| `role_data_scopes` | 角色数据范围 | `UNIQUE(role_id, resource_code)`、`CHECK(scope_type IN ('ALL','STORE','SELF','CUSTOM'))` |
| `user_data_scopes` | 用户数据范围例外 | `UNIQUE(user_id, resource_code)`、`CHECK(scope_type IN ('ALL','STORE','SELF','CUSTOM'))` |

### `0002_init_business_and_import_tables.sql`（9 张）

| 表名 | 用途 | 关键约束 |
| --- | --- | --- |
| `import_batches` | Excel 导入批次 | `import_mode` 枚举、9 种 `status` 枚举、非负行数计数、日期范围校验 |
| `business_daily` | 每日经营主记录 | `UNIQUE(store_id, business_date)`、5 种 `status` 枚举、乐观锁 `version >= 1` |
| `import_rows` | Excel 导入暂存行 | `UNIQUE(batch_id, sheet_name, row_number)`、`row_number >= 1`、6 种 `status` 枚举 |
| `import_field_mappings` | Excel 字段映射 | `UNIQUE(source_system, template_code, source_field, version)` |
| `daily_revenue_items` | 每日收入明细 | `amount NUMERIC(14,2)`、4 种 `source_type` 枚举、FK `business_daily` (`RESTRICT`) |
| `daily_metrics` | 每日原始经营指标 | `PK/FK daily_id` (`RESTRICT`)，仅含 V1.2 第 4.6 节明确字段 |
| `daily_report_reviews` | 审核与状态变更流水 | `action` 6 种枚举、`from_status`/`to_status` 5 种枚举 |
| `report_adjustments` | 已审核数据更正申请 | 保留 `before_data`/`after_data` JSONB 快照与 `reason` |
| `audit_logs` | 操作审计日志（只追加） | `ip_address INET`、多维索引；严禁普通业务账号 `UPDATE`/`DELETE` |

> **审计日志保护说明**：应用数据库账号在生产环境中对 `audit_logs` 应仅授予 `SELECT` 和 `INSERT` 权限（撤销 `UPDATE`/`DELETE`/`TRUNCATE`），并严禁将密码、Token、AppSecret 或密钥写入 `before_data`/`after_data`。

## 5. Seed 初始化内容与安全说明

`database/seed/0001_seed_rbac_and_store.sql` 全部使用 `ON CONFLICT ... DO NOTHING`，可重复安全执行：

- 1 家默认门店：`STORE_MAIN`（占位名称「糯米电竞主店」，可后续按真实门店资料修改）；
- 5 个系统内置角色：`SUPER_ADMIN`、`STORE_ADMIN`、`STORE_MANAGER`、`EMPLOYEE`、`FINANCE`（`is_system = TRUE`）；
- 32 个权限编码：与 V1.2 第 6.1 节及 `apps/admin-web/src/permissions/registry.ts` 完全一致；
- 默认角色-权限矩阵：按 V1.2 第 6.4 节建议分配（可由后台后续调整）；
- 默认角色数据范围（覆盖 `business:daily`、`business:excel`、`business:report`、`business:purchase`、`business:inventory`）：
  - `SUPER_ADMIN`：`ALL`
  - `STORE_ADMIN`：`STORE`
  - `STORE_MANAGER`：`STORE`
  - `EMPLOYEE`：`SELF`
  - `FINANCE`：`STORE`
- 基础动态菜单骨架（仅引用已规划的 `component_key`）：
  - `ADMIN`：`admin.dashboard`
  - `MINIAPP`：`mini.home`、`mini.daily.edit`、`mini.daily.mine`、`mini.daily.review`、`mini.report`、`mini.profile`
- **不创建硬编码弱密码超级管理员账户**：初始管理员必须通过受控的引导流程（如一次性 CLI 引导命令从环境变量/交互式输入读取强密码并用 Argon2id 哈希写入，或部署后立即修改并审计）创建。

## 6. 回滚与备份原则

- 生产环境默认采用**前向修复（roll-forward）**而非破坏性回滚；若确需回退结构变更，先恢复备份或编写新的补偿迁移。
- 执行任何结构迁移或批量数据订正前，必须先执行 `pg_dump` 逻辑备份并校验文件完整性（目标：每日自动备份、保留至少 30 天、RPO ≤ 24 小时、RTO ≤ 4 小时）。
- 严禁在未备份情况下执行 `docker compose down -v` 或 `DROP TABLE` / `TRUNCATE`。

## 7. 待确认字段清单（红线）

在取得原始 Excel 文件和上机计费/商品收银系统真实导出样本（NBS-010）前，以下内容**暂未建模或未设硬性业务约束**，不得臆测：

1. `daily_metrics` 的其余原始指标字段（当前仅建 `online_count`、`online_duration`、`new_members`、`order_count`、`consumption_amount`）；
2. 收入分类字典（网费、充值、赠送、团购、核销、平台结算、商品收入的精确定义与归集关系）；
3. 退款与负数金额处理规则（因此当前 `daily_revenue_items.amount` 与 `daily_metrics.consumption_amount` 暂未加 `>= 0` 约束）；
4. 跨日结算规则、是否支持多班次（若后续支持需新增班次实体，不可直接删除 `UNIQUE(store_id, business_date)`）；
5. `import_field_mappings` 中的真实来源系统列名、日期格式与转换规则；
6. 派生经营指标公式（平均时长、客单价、点单率等），待公式字典确认后由 Rust 后端统一计算；
7. 月结锁定规则与历史数据补录/核验口径。
