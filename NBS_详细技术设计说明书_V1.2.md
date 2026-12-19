# NBS 糯米电竞门店经营数据管理系统

## 详细技术设计说明书（开发实施基线 V1.2）

-   文档状态：供开发实施使用
-   日期：2026-12-19
-   技术路线：React 管理后台 + uni-app 微信小程序 + Rust/Axum 后端 +
    PostgreSQL

## 0. 文档使用规则

本文件是开发基线，不是自由发挥的建议稿。执行模型必须先阅读全文，再按任务编号实施。

1.  不得自行改变已确定技术栈。
2.  不得猜测 Excel 字段、公式或财务口径；未确认内容列为待确认项。
3.  所有正式业务计算由 Rust 后端统一实现。
4.  React 与 uni-app 共用业务 API、权限编码、数据字典和计算规则，但
    UI、路由和菜单展示独立。
5.  菜单可动态配置；小程序页面必须编译时注册，后台不得下发任意可执行代码。
6.  所有写操作经过后端认证、授权、业务校验和数据库事务。
7.  已审核数据不得直接覆盖，必须通过更正流程并保留前后值。
8.  每项任务须有编号、范围、依赖、接口/数据约定、测试和验收标准。
9.  密钥和真实密码不得提交 Git。
10. 偏离本基线必须提交变更申请并更新文档版本。

### 0.1 已确认条件

  项目         决策
  ------------ ------------------------------
  门店         当前一家，数据库预留多门店
  数据来源     小程序录入 + Excel 导入
  审核         员工录入，店长审核
  历史数据     新数据库，逐步迁移旧 Excel
  管理后台     React
  微信小程序   uni-app + Vue 3，不使用 Taro
  后端         Rust + Axum
  权限         后台可配置 RBAC
  菜单         PC 和小程序菜单均由后台管理
  统计         未审核数据不进入正式经营报表

### 0.2 待确认事项

必须取得原始 Excel
和真实导出样本后确认：全部工作表、字段、公式、隐藏列、数据验证、网费/充值/赠送/团购/核销/平台结算/商品收入的定义、退款和负数处理、跨日结算规则、上机计费系统导出格式、商品收银系统导出格式、是否支持班次、历史补录规则、月结锁定规则、微信主体和登录方案。不得根据截图猜测。

------------------------------------------------------------------------

# 1. 项目目标和范围

## 1.1 第一版目标

-   员工通过微信小程序录入每日经营数据、保存草稿并提交审核。
-   店长通过小程序或 React 后台审核、驳回日报。
-   后台管理用户、角色、权限、PC 菜单和小程序菜单。
-   导入上机计费系统及商品收银系统 Excel。
-   Excel 导入先解析、映射、校验、预览、冲突处理，再确认入库。
-   生成日报、月报和 Excel 导出。
-   逐步导入历史数据，保留原文件、批次和来源。
-   具备审计、备份恢复、自动化测试和可重复的本地环境。

## 1.2 范围优先级

**P0：**
本地环境、数据库迁移、登录、RBAC、数据范围、双端动态菜单、日报录入、提交审核、Excel
导入/导出、日报/月报、审计、备份恢复。

**P1：** 商品档案、商品分类、供应商、采购单、采购明细、月度库存/盘点。

**P2：** 外部系统 API 对接、多门店分析、经营大屏、智能预警、企业微信端。

第一版不开发复杂财务总账、税务申报、支付收款或完整 ERP。

------------------------------------------------------------------------

# 2. 技术架构

## 2.1 技术选型

  层次          技术
  ------------- ------------------------------
  PC 管理后台   React + TypeScript + Vite
  PC UI         Ant Design
  微信小程序    uni-app + Vue 3 + TypeScript
  小程序 UI     选择与锁定版本兼容的组件库
  后端          Rust Stable + Axum + Tokio
  ORM           SeaORM
  数据库        PostgreSQL 16
  缓存          Redis 7
  API           REST + OpenAPI 3
  日志          tracing
  容器          Docker Compose
  前端包管理    pnpm workspace
  Rust 项目     Cargo workspace
  版本管理      Git

具体小版本写入锁文件、`rust-toolchain.toml` 和 Docker 镜像
tag。避免使用浮动 `latest` 作为唯一构建依据。

## 2.2 逻辑架构

``` text
React 管理后台 ─────┐
                    ├── HTTPS / REST ── Rust Axum API ── PostgreSQL
uni-app 微信小程序 ─┘                         │
                                             └── Redis
```

原则：

-   PostgreSQL 是唯一正式业务数据源。
-   前端不得直连数据库。
-   后端是权限和业务规则最终执行者。
-   两端共用 API、权限编码、数据字典和计算规则。
-   所有经营业务表保留 `store_id`，初始化一家门店。
-   Redis 是缓存，不是唯一数据源；缓存故障不能导致默认放行。
-   API 前缀统一 `/api/v1`。
-   营业日期用 `DATE`，时间戳用 `TIMESTAMPTZ`。

------------------------------------------------------------------------

# 3. 仓库结构

``` text
nuomi-business-system/
├── apps/
│   ├── admin-web/                 # React + Vite
│   │   └── src/{api,assets,components,layouts,router,stores,permissions,hooks,pages}
│   └── miniapp/                   # uni-app + Vue3
│       ├── pages/
│       ├── components/
│       ├── api/
│       ├── stores/
│       ├── permissions/
│       ├── router/
│       ├── custom-tab-bar/
│       └── pages.json
├── backend/
│   ├── Cargo.toml
│   └── crates/
│       ├── api-server/
│       ├── app-core/
│       ├── auth/
│       ├── user/
│       ├── rbac/
│       ├── menu/
│       ├── store/
│       ├── business/
│       ├── workflow/
│       ├── excel/
│       ├── report/
│       ├── product/
│       ├── purchase/
│       ├── inventory/
│       ├── audit/
│       └── common/
├── database/{migrations,seed,fixtures}/
├── deploy/{docker,scripts,backup}/
├── docs/{requirements,architecture,database,api,excel,testing,deployment}/
├── scripts/
├── docker-compose.yml
├── .env.example
├── pnpm-workspace.yaml
├── package.json
├── rust-toolchain.toml
└── README.md
```

Rust 模块按 domain/application/infrastructure/interfaces 分层。不得把
SQL、权限判断和业务公式全部写在 HTTP handler。

------------------------------------------------------------------------

# 4. 数据库设计

## 4.1 通用约定

-   主键 UUID。
-   金额用 `NUMERIC(14,2)` 或按实际范围提高精度；Rust 使用 Decimal，禁止
    `f32/f64` 存储金额。
-   比率使用明确精度的 NUMERIC。
-   营业日期 DATE，时间戳 TIMESTAMPTZ。
-   重要业务表有 `created_at`、`updated_at`。
-   重要关系使用外键和唯一约束。
-   已审核数据不物理删除。
-   迁移文件纳入 Git；生产环境不得只手工改表而不补迁移。

## 4.2 表清单

  表                      用途               优先级
  ----------------------- ------------------ --------
  stores                  门店               P0
  users                   用户               P0
  user_identities         微信等身份绑定     P0
  roles                   角色               P0
  permissions             权限定义           P0
  user_roles              用户角色           P0
  role_permissions        角色权限           P0
  menus                   PC/小程序菜单      P0
  role_menus              角色可见菜单       P0
  role_data_scopes        角色数据范围       P0
  user_data_scopes        用户数据范围例外   P0
  business_daily          每日经营主记录     P0
  daily_revenue_items     收入明细           P0
  daily_metrics           经营指标           P0
  daily_report_reviews    审核记录           P0
  report_adjustments      已审核数据更正     P0
  import_batches          Excel 导入批次     P0
  import_rows             Excel 暂存行       P0
  import_field_mappings   字段映射           P0
  audit_logs              操作审计           P0
  system_settings         系统配置           P1
  product_categories      商品分类           P1
  products                商品               P1
  suppliers               供应商             P1
  purchase_orders         采购单             P1
  purchase_items          采购明细           P1
  monthly_inventory       月度库存/盘点      P1

## 4.3 用户和身份

### stores

`id UUID PK`, `store_code VARCHAR(32) UNIQUE NOT NULL`,
`store_name VARCHAR(100) NOT NULL`, `address`, `status SMALLINT`,
`created_at`, `updated_at`。

### users

`id UUID PK`, `username VARCHAR(50) UNIQUE`, `password_hash TEXT`,
`real_name VARCHAR(50)`, `phone VARCHAR(30)`, `status`,
`failed_login_count`, `locked_until`, `last_login_at`, `created_at`,
`updated_at`。

状态：`ACTIVE`、`DISABLED`、`LOCKED`。微信用户可以没有本地密码，但必须绑定可信身份。

### user_identities

`id UUID PK`, `user_id FK`, `provider`（如 WECHAT）, `provider_subject`,
`created_at`；对 `(provider, provider_subject)` 建唯一约束。微信 code
换取身份在服务端完成，AppSecret 不得放前端。

## 4.4 RBAC 表

### roles

`id UUID PK`, `role_code UNIQUE`, `role_name`, `description`,
`is_system BOOLEAN`, `status`, `created_at`, `updated_at`。

初始化角色：

  role_code       角色
  --------------- ---------------
  SUPER_ADMIN     超级管理员
  STORE_ADMIN     门店管理员
  STORE_MANAGER   店长
  EMPLOYEE        普通员工
  FINANCE         财务/经营人员

角色是可配置数据，不得把普通业务权限写死为某个角色。系统关键角色可有保护规则。

### permissions

`id UUID PK`, `permission_code UNIQUE`, `permission_name`,
`permission_type`, `description`, `created_at`。类型建议
`API`、`BUTTON`、`PAGE`、`DATA`。

### user_roles

`user_id FK`, `role_id FK`, `assigned_by FK`, `created_at`，主键
`(user_id, role_id)`。

### role_permissions

`role_id FK`, `permission_id FK`, `created_at`，主键
`(role_id, permission_id)`。

### 数据范围表

`role_data_scopes`：`id`, `role_id`, `resource_code`, `scope_type`,
`scope_config JSONB`, `created_at`, `updated_at`。

`user_data_scopes`：用户级例外范围，所有变更审计。

范围类型：`ALL`、`STORE`、`SELF`、`CUSTOM`。第一版至少实现前三种；CUSTOM
未实现时必须明确拒绝，不得静默扩大权限。

## 4.5 菜单表

### menus

建议字段：

-   `id UUID PK`
-   `parent_id UUID NULL FK menus`
-   `platform VARCHAR(20)`：`ADMIN` / `MINIAPP`
-   `menu_code VARCHAR(100)`
-   `menu_name VARCHAR(100)`
-   `menu_type VARCHAR(20)`：`DIRECTORY` / `MENU` / `PAGE` / `ACTION`
-   `route_path VARCHAR(255)`
-   `component_key VARCHAR(100)`
-   `icon VARCHAR(100)`
-   `permission_code VARCHAR(128) NULL`
-   `sort_order INTEGER`
-   `visible BOOLEAN`
-   `enabled BOOLEAN`
-   `is_tab BOOLEAN`
-   `tab_order INTEGER`
-   `meta JSONB`
-   `created_at`, `updated_at`
-   UNIQUE (`platform`, `menu_code`)

`role_menus(role_id, menu_id)` 管理导航可见性；菜单可见性和 API
授权分离。返回菜单前仍须检查关联权限。

### 动态菜单限制

-   React 路由由构建产物注册，`component_key` 只能映射本地白名单组件。
-   uni-app 页面必须在 `pages.json`
    编译注册；后台菜单只能引用本地已注册的路由标识。
-   禁止后端下发任意 JS、Vue 组件路径或可执行代码。
-   菜单新增、排序、启停、角色可见性和已注册页面入口可动态调整。
-   新增真正页面仍需开发、编译并发布小程序。
-   小程序使用自定义 TabBar 才能动态调整已注册页面的底部导航。
-   菜单配置带 `menu_version` 或更新时间用于缓存刷新。

## 4.6 每日经营数据表

### business_daily

`id UUID PK`, `store_id FK`, `business_date DATE`, `status`,
`version INTEGER`, `created_by FK users`, `submitted_by FK users`,
`submitted_at`, `approved_by FK users`, `approved_at`, `locked_at`,
`created_at`, `updated_at`。

唯一约束：`UNIQUE(store_id, business_date)`。当前每门店每天一份日报。未来若支持多班次，增加班次实体，不得随意移除唯一约束。

状态：`DRAFT`、`PENDING_REVIEW`、`REJECTED`、`APPROVED`、`LOCKED`。历史导入未核实数据应保留在暂存/核验流程，不得混入正式统计。

### daily_revenue_items

`id UUID PK`, `daily_id FK`, `category_code`, `category_name_snapshot`,
`amount NUMERIC(14,2)`, `source_type`, `source_import_row_id`, `remark`,
`created_at`, `updated_at`。

来源：`MINI_PROGRAM`、`EXCEL_IMPORT`、`ADMIN_WEB`、`SYSTEM_CALCULATION`。同一分类是否允许多行由业务规则确定；如允许多行，应有明细序号/来源单号，不应盲目合并。

### daily_metrics

`daily_id UUID PK/FK`, `online_count INTEGER`,
`online_duration NUMERIC(12,2)`, `new_members INTEGER`,
`order_count INTEGER`, `consumption_amount NUMERIC(14,2)`
等。其余字段必须从原 Excel
确认后增加。原始指标和计算指标分开；平均时长、客单价、点单率等由后端计算。

### daily_report_reviews

`id UUID PK`, `daily_id FK`, `action`, `reviewer_id FK users`,
`review_comment`, `from_status`, `to_status`, `created_at`。动作包括
`SUBMIT`、`APPROVE`、`REJECT`、`WITHDRAW`、`LOCK`、`UNLOCK`。

### report_adjustments

`id UUID PK`, `daily_id FK`, `requested_by FK`, `approved_by FK`,
`reason TEXT`, `before_data JSONB`, `after_data JSONB`, `status`,
`created_at`,
`approved_at`。更正批准前不得改变正式报表；批准后事务性应用并保留快照。

## 4.7 Excel 导入表

### import_batches

字段：`id`, `file_name`, `file_hash`（SHA-256）, `import_type`,
`source_system`, `store_id`, `date_from`, `date_to`, `imported_by`,
`total_rows`, `valid_rows`, `error_rows`, `conflict_rows`, `status`,
`storage_key`, `created_at`, `confirmed_at`。

状态：`UPLOADED`、`PARSING`、`VALIDATED`、`HAS_ERRORS`、`HAS_CONFLICTS`、`READY_TO_CONFIRM`、`CONFIRMED`、`CANCELLED`、`FAILED`。

### import_rows

`id`, `batch_id`, `sheet_name`, `row_number`, `raw_data JSONB`,
`normalized_data JSONB`, `validation_errors JSONB`,
`conflict_data JSONB`, `target_daily_id`, `status`, `created_at`。

### import_field_mappings

保存
`source_system`、`template_code`、`source_field`、`target_field`、`transform_rule`、`enabled`、`version`
等字段映射。

保存原始文件或受控存储引用，记录
SHA-256。文件哈希只用于重复提示，不替代业务幂等检查。

## 4.8 audit_logs

`id UUID PK`, `actor_user_id FK`, `action`, `resource_type`,
`resource_id`, `request_id`, `before_data JSONB`, `after_data JSONB`,
`ip_address INET`, `user_agent`, `created_at`。

审计只追加，不允许普通用户修改删除；不得记录密码、Token 或密钥。

------------------------------------------------------------------------

# 5. 业务流程

## 5.1 日报状态

``` text
DRAFT --提交--> PENDING_REVIEW
PENDING_REVIEW --通过--> APPROVED
PENDING_REVIEW --驳回--> REJECTED
REJECTED --修改重提--> PENDING_REVIEW
APPROVED --月结锁定--> LOCKED
APPROVED --更正申请并审批--> APPROVED（保留更正审计）
```

规则：

-   员工只可修改自己有权限的 DRAFT/REJECTED。
-   PENDING_REVIEW 不可直接编辑；如允许撤回，必须记录撤回。
-   员工不能审核自己的日报。
-   APPROVED 不允许普通更新或删除。
-   LOCKED 只能经受控解锁流程处理。
-   正式报表只汇总 APPROVED 和业务方明确核验通过的历史数据。
-   状态迁移事务内完成，使用 `version` 乐观锁防并发。

## 5.2 审核

员工保存草稿 → 校验 → 提交 → 店长查看完整字段/来源/异常 → 通过或驳回 →
后端校验权限和非本人审核 → 同一事务更新状态并写审核记录 → 报表更新。

------------------------------------------------------------------------

# 6. RBAC 实施

## 6.1 权限编码

统一 `模块:资源:动作`，例如：

``` text
system:user:list
system:user:create
system:user:update
system:user:disable
system:user:assign-role
system:role:list
system:role:create
system:role:update
system:role:delete
system:role:assign-permission
system:permission:list
system:menu:list
system:menu:create
system:menu:update
system:menu:delete
system:menu:sort
business:daily:list
business:daily:create
business:daily:update
business:daily:submit
business:daily:withdraw
business:daily:approve
business:daily:reject
business:daily:correct
business:excel:upload
business:excel:validate
business:excel:confirm
business:excel:export
business:report:daily
business:report:monthly
business:purchase:create
business:inventory:manage
```

权限编码必须由后端统一注册/种子化，并维护前端共享契约，禁止两端自行创造不同编码。

## 6.2 后端授权顺序

1.  验证用户和会话有效。
2.  获取用户角色及权限。
3.  校验 permission code。
4.  校验资源数据范围。
5.  校验业务状态和对象级规则。
6.  执行事务。

前端隐藏按钮不是安全措施。每个受保护 API 必须在后端强制授权。

## 6.3 缓存

缓存键可采用
`authz:user:{user_id}:v:{permission_version}`。用户禁用、角色变更或权限变更时更新版本/清缓存。缓存不可用时回源数据库，不能默认放行。高风险写操作使用最新授权结果。

## 6.4 初始角色建议

-   普通员工：SELF，录入、提交、查看自己的记录。
-   店长：STORE，审核门店员工日报、查询经营数据。
-   财务/经营人员：按授权查询报表、导入导出，默认不修改日报。
-   门店管理员：门店管理。
-   超级管理员：系统级配置和全部授权。

## 6.5 管理后台权限页面

必须有用户管理、角色管理、权限树、角色权限配置、复制角色、菜单管理、数据范围、角色关联用户、权限审计。保护系统关键角色，不能删除最后一个超级管理员。

------------------------------------------------------------------------

# 7. 动态菜单

## 7.1 两个平台

`menus.platform`：

-   `ADMIN`：React 管理后台；
-   `MINIAPP`：uni-app 微信小程序。

后台菜单管理支持新增、编辑、排序、启停、图标、页面标识、权限绑定、角色可见性和
Tab 配置。

## 7.2 React

启动后获取当前用户、权限、ADMIN 菜单树。`component_key`
只映射本地静态组件白名单。直接访问 URL 时前端路由守卫拒绝无权访问；后端
API 再次授权。禁止把数据库字符串直接拼成任意动态 import 路径。

## 7.3 uni-app

小程序登录后请求：

`GET /api/v1/me/menus?platform=MINIAPP`

页面在 `pages.json` 预先注册，例如：

``` text
pages/index/index
pages/business/edit
pages/business/my-records
pages/business/review
pages/business/detail
pages/report/index
pages/user/index
```

本地路由白名单示例：

``` text
mini.home          -> /pages/index/index
mini.daily.edit    -> /pages/business/edit
mini.daily.mine    -> /pages/business/my-records
mini.daily.review  -> /pages/business/review
mini.report        -> /pages/report/index
mini.profile       -> /pages/user/index
```

未知 `component_key` 必须拒绝并记录。不得接受后端任意路径直接跳转。

使用自定义
TabBar，使已注册页面的底部导航可动态排序/启停。新增真正页面仍需发布小程序新版本。

## 7.4 菜单响应示例

``` json
{
  "platform": "MINIAPP",
  "menuVersion": 12,
  "items": [
    {
      "menuCode": "mini.home",
      "menuName": "首页",
      "menuType": "PAGE",
      "componentKey": "mini.home",
      "icon": "home",
      "sortOrder": 1,
      "isTab": true,
      "permissionCode": null,
      "children": []
    }
  ]
}
```

------------------------------------------------------------------------

# 8. Excel 导入与导出

## 8.1 流程

``` text
上传 → 文件安全检查 → 保存原件/计算哈希 → 建批次
→ 解析工作表和行 → 字段映射/标准化 → 校验
→ 重复检查 → 与现有数据比较冲突 → 预览
→ 授权确认 → 事务写入 → 结果报告/审计
```

## 8.2 冲突规则

员工录入 500 元、Excel 为 520
元时，不自动覆盖、不自动相加。显示原值、导入值、来源和字段，由授权人员选择并填写原因，记录审计，再进入审核流程。

导入模式：

-   `INSERT_ONLY`：仅新增不存在记录；
-   `UPDATE_NON_CONFLICT`：只更新明确无冲突且未锁定的数据；
-   `RECONCILE_ONLY`：只对账，不修改正式数据。

历史数据导入使用独立批次类型和核验状态；未核实数据不进入正式报表。

## 8.3 来源模板

分别为上机计费系统和商品收银系统建立模板和解析器。取得真实样本前不得猜测列名、日期格式或金额含义。

## 8.4 安全要求

-   限制文件大小、类型和格式，默认 `.xlsx`；是否支持 `.xls` 另行确认。
-   不执行宏。
-   不信任未经验证的公式缓存值。
-   导出时防范 CSV/Excel 公式注入，对以 `=`, `+`, `-`, `@`
    开头的用户文本安全处理。
-   错误定位到工作表、行号、列名。
-   批次确认使用事务和幂等控制。
-   原文件存入受控存储，不放公开静态目录。

------------------------------------------------------------------------

# 9. 营业计算与报表

## 9.1 公式字典前置条件

必须从原始 Excel
提取全部工作表、字段、公式、隐藏行列、合并单元格、数据验证、跨表引用、月度汇总和手工字段。输出：

-   Excel 字段映射表；
-   营业计算公式字典；
-   基准测试数据集。

每条公式记录编号、名称、输入字段、表达式、业务含义、精度、舍入规则、空值/零值处理、退款处理、生效日期和版本。

## 9.2 计算规则

-   金额使用 Decimal。
-   正式公式由 Rust 后端统一实现。
-   充值、消费、赠送、团购、核销、平台结算和商品销售必须按业务定义区分，不能未经确认直接相加。
-   月报从审核通过日报汇总。
-   公式变更记录版本和生效日期。
-   计算字段不允许员工直接编辑。

至少选择 30
个真实营业日作为基准，覆盖正常日、团购、充值赠送、退款负数、商品收入变化、缺失数据及导入冲突。金额精确到分，比例按确认精度对账。

------------------------------------------------------------------------

# 10. API 设计

## 10.1 通用规则

-   前缀 `/api/v1`；
-   JSON 请求/响应，文件上传除外；
-   统一错误结构；
-   列表分页、筛选和排序白名单；
-   写操作幂等或使用版本控制；
-   request_id 贯穿日志；
-   OpenAPI 3 作为接口契约；
-   不暴露 SQL、堆栈和密钥。

错误示例：

``` json
{
  "code": "FORBIDDEN",
  "message": "无权执行此操作",
  "requestId": "request-id"
}
```

## 10.2 认证接口

  方法   路径                           说明
  ------ ------------------------------ --------------------
  POST   `/auth/login`                  后台账号登录
  POST   `/auth/refresh`                刷新会话
  POST   `/auth/logout`                 登出/撤销
  POST   `/auth/wechat/login`           微信登录
  GET    `/auth/me`                     当前用户
  GET    `/auth/me/permissions`         权限集合
  GET    `/me/menus?platform=ADMIN`     当前用户 PC 菜单
  GET    `/me/menus?platform=MINIAPP`   当前用户小程序菜单

## 10.3 用户、角色和菜单接口

  方法             路径                        说明
  ---------------- --------------------------- ----------------
  GET/POST         `/users`                    列表/创建
  GET/PUT          `/users/{id}`               详情/修改
  PUT              `/users/{id}/status`        启用/禁用
  PUT              `/users/{id}/roles`         分配角色
  GET/POST         `/roles`                    列表/创建
  GET/PUT/DELETE   `/roles/{id}`               详情/修改/删除
  GET/PUT          `/roles/{id}/permissions`   读取/设置权限
  GET              `/permissions`              权限定义
  GET/POST         `/menus`                    查询/创建
  PUT/DELETE       `/menus/{id}`               修改/删除
  PUT              `/menus/sort`               批量排序
  PUT              `/menus/{id}/status`        启停

所有接口须在 OpenAPI 中补齐 DTO、权限要求、校验和错误码。

## 10.4 日报接口

  方法   路径                                   说明
  ------ -------------------------------------- -------------------
  GET    `/business/dailies`                    列表
  POST   `/business/dailies`                    创建草稿
  GET    `/business/dailies/{id}`               详情
  PUT    `/business/dailies/{id}`               修改草稿/驳回记录
  POST   `/business/dailies/{id}/submit`        提交
  POST   `/business/dailies/{id}/withdraw`      撤回
  POST   `/business/dailies/{id}/approve`       通过
  POST   `/business/dailies/{id}/reject`        驳回
  POST   `/business/dailies/{id}/corrections`   发起更正
  GET    `/business/dailies/{id}/reviews`       审核历史

禁止通过普通 PUT 直接修改状态。

## 10.5 Excel 和报表接口

  方法   路径                       说明
  ------ -------------------------- ----------------
  POST   `/imports`                 上传并创建批次
  GET    `/imports`                 批次列表
  GET    `/imports/{id}`            批次详情
  POST   `/imports/{id}/validate`   校验
  GET    `/imports/{id}/preview`    预览
  POST   `/imports/{id}/confirm`    确认
  POST   `/imports/{id}/cancel`     取消
  GET    `/exports/daily`           日报导出
  GET    `/exports/monthly`         月报导出
  GET    `/reports/overview`        经营总览
  GET    `/reports/daily`           日报汇总
  GET    `/reports/monthly`         月报
  GET    `/reports/trends`          趋势

报表必须应用数据范围过滤，只汇总正式有效数据。

------------------------------------------------------------------------

# 11. 前端设计

## 11.1 React 管理后台

菜单模块：

-   经营总览；
-   营业数据列表/详情；
-   日报审核工作台；
-   Excel 导入批次、预览和冲突处理；
-   日报/月报；
-   用户管理；
-   角色管理；
-   权限管理；
-   PC 菜单管理；
-   小程序菜单管理；
-   商品、采购、库存；
-   操作审计；
-   系统设置。

审核工作台必须展示营业日期、提交人、关键收入合计、异常、来源、修改历史和审核意见，不能只有"通过"按钮。

## 11.2 uni-app 小程序

页面：

-   登录/身份绑定；
-   首页；
-   每日经营数据录入；
-   商品收入录入；
-   我的提交记录；
-   日报详情；
-   审核结果；
-   店长审核列表和详情（按权限显示）；
-   经营报表（按权限开放）；
-   个人中心。

表单分组分步展示，支持草稿、重复提交保护、网络异常提示和状态查询。

## 11.3 共用契约

共用 API
DTO、权限编码、业务分类编码、状态枚举、数据字典和计算结果。两端不得复制不同版本的业务规则。

------------------------------------------------------------------------

# 12. 本地开发环境

## 12.1 推荐环境

Windows 11 + WSL2 Ubuntu 24.04 LTS。团队可使用
macOS/Linux，但版本需锁定。

  工具             版本策略
  ---------------- -----------------------------------
  Rust             Stable，锁入 rust-toolchain.toml
  Node.js          22 LTS
  pnpm             固定版本，packageManager 字段锁定
  PostgreSQL       16，Docker 固定 tag
  Redis            7，Docker 固定 tag
  Docker Desktop   稳定版
  Git              稳定版
  VS Code          稳定版

## 12.2 `.env.example`

``` dotenv
APP_ENV=development
APP_HOST=0.0.0.0
APP_PORT=8080
DATABASE_URL=postgres://nbs_dev:change_me@localhost:5432/nbs_dev
REDIS_URL=redis://localhost:6379
JWT_ACCESS_SECRET=replace_with_local_random_secret
JWT_REFRESH_SECRET=replace_with_local_random_secret
JWT_ACCESS_TTL_SECONDS=900
JWT_REFRESH_TTL_SECONDS=604800
UPLOAD_DIR=./storage/uploads
MAX_UPLOAD_SIZE_MB=20
WECHAT_APP_ID=
WECHAT_APP_SECRET=
```

真实 `.env` 加入 `.gitignore`。生产密钥独立生成，不复用本地密钥。

## 12.3 Docker Compose 要求

本地启动 PostgreSQL、Redis。使用命名
volume、健康检查、非超级用户、固定镜像
tag。停止服务不得默认删除数据卷。可选 MinIO 作为对象存储开发环境。

## 12.4 初始化流程

README 提供经实际验证的完整命令，目标流程：

``` bash
git clone <repository-url>
cd nuomi-business-system
cp .env.example .env
docker compose up -d
pnpm install
cd backend
cargo build
# 运行项目实现的数据库迁移命令
# 运行项目实现的 seed 命令
cargo test
cargo run -p api-server
```

另一个终端：

``` bash
cd apps/admin-web
pnpm dev
```

uni-app 使用项目锁定版本的 HBuilderX 或 CLI 工作流构建微信小程序。README
必须选择并验证一种方式，不得混用未经验证命令。

迁移和 seed 命令需要项目实现，不能假设 Axum/SeaORM 自带某个固定 CLI
命令。

## 12.5 环境验收

全新环境安装成功、Docker 健康、迁移和 seed 成功、Rust
编译测试通过、React 编译通过、uni-app
微信小程序构建通过、前后端连通、数据库重启持久化、备份恢复成功、重启电脑后可按文档启动。

------------------------------------------------------------------------

# 13. 安全设计

-   密码使用 Argon2id 等成熟密码哈希算法，禁止明文/可逆存储。
-   Access Token 短时有效，Refresh Token 可撤销并轮换。
-   登录失败限速和临时锁定。
-   微信登录在服务端完成；密钥只在服务端。
-   用户禁用后，服务端立即拒绝后续受保护操作。
-   所有 API 后端强制授权和数据范围过滤。
-   员工不能审核自己提交的数据。
-   上传限制文件大小、类型和格式。
-   数据库不对公网直接开放。
-   HTTPS 部署。
-   审计不记录密码、Token、密钥。
-   生产数据库账号遵循最小权限。
-   关键操作按风险增加二次确认/重新认证。

------------------------------------------------------------------------

# 14. 备份和运维

第一版目标：

-   每日自动数据库备份；
-   至少保留最近 30 天；
-   备份与生产数据库分开存储；
-   每周恢复演练；
-   备份文件完整性校验；
-   记录备份成功/失败；
-   生产上线前验证完整恢复流程。

初始目标 RPO ≤ 24 小时、RTO ≤ 4 小时。若要求更低数据丢失窗口，增加 WAL
归档/PITR 和异地备份。

------------------------------------------------------------------------

# 15. 测试和验收

## 15.1 测试层次

  层次            内容
  --------------- ------------------------------
  Rust 单元测试   金额、公式、状态、权限
  API 测试        登录、RBAC、菜单、日报、导入
  数据库测试      约束、事务、唯一性、并发
  前端测试        表单、路由守卫、菜单
  集成测试        两端与 Rust 联调
  E2E             员工录入到店长审核到报表
  回归            Excel 基准数据对账
  安全            越权、API 直调、文件上传
  恢复            备份恢复和重启

## 15.2 业务验收

1.  员工创建并保存草稿。
2.  提交后进入待审核。
3.  员工不能审核自己日报。
4.  店长可以通过/驳回。
5.  驳回必须填写原因。
6.  只有审核通过数据进入正式报表。
7.  已审核数据不能普通编辑或物理删除。
8.  更正保留前后值和原因。
9.  同门店同日不产生重复日报。
10. 重复导入有提示且幂等。
11. Excel 冲突不自动覆盖、不自动相加。
12. 导入失败不留下半批正式数据。
13. 未核实历史数据不进入正式报表。
14. 日报/月报与确认后的 Excel 基准一致。

## 15.3 RBAC 验收

-   无审核权限员工调用审核 API 返回 403。
-   直接输入无权 URL 被拒绝。
-   隐藏按钮不影响后端授权。
-   店长只能审核授权范围内日报。
-   员工只能查询授权范围数据。
-   权限变更按设计时限生效。
-   用户禁用后旧会话不能执行受保护操作。
-   普通管理员不能删除最后一个超级管理员。
-   角色删除前检查关联用户。
-   菜单可见性与 API 权限独立验证。

## 15.4 动态菜单验收

-   后台可分别管理 ADMIN 和 MINIAPP 菜单。
-   可排序、启停、设置角色可见性。
-   不同角色登录看到不同菜单。
-   小程序菜单刷新后生效。
-   自定义 TabBar 对已注册页面动态更新。
-   未注册页面标识被拒绝。
-   新增真正页面需发布新小程序版本。
-   无权 API 仍返回 403。

## 15.5 性能初始目标

  项目         目标
  ------------ ----------------
  常规 API     P95 \< 500ms
  日报列表     P95 \< 1s
  月报查询     P95 \< 2s
  基础并发     50 虚拟用户
  已确认数据   不丢失
  并发编辑     版本冲突可检测

性能报告必须注明环境、数据量、并发模型和结果。

------------------------------------------------------------------------

# 16. 开发阶段和里程碑

建议 15 周实施基线，实际工期由团队规模、Excel 复杂度和缺陷数量决定。

  阶段                 周期        交付物
  -------------------- ----------- --------------------------------------
  S1 需求/Excel 分析   第1周       需求、字段字典、公式待确认清单
  S2 本地环境          第2周       仓库、容器、启动文档、迁移
  S3 后端基础          第3周       Axum、日志、错误处理、OpenAPI
  S4 RBAC/菜单         第4-5周     用户、角色、权限、数据范围、双端菜单
  S5 营业业务          第6-7周     日报、提交、审核、更正
  S6 Excel             第8周       导入、预览、冲突、确认、导出
  S7 React             第8-10周    管理后台
  S8 uni-app           第10-11周   小程序
  S9 采购库存          第12周      P1 模块
  S10 集成测试         第13-14周   测试报告、整改
  S11 试运行交付       第15周      历史导入、部署、培训、验收

里程碑：

-   M1 需求冻结：Excel 字段、公式、来源、审核规则确认。
-   M2 环境完成：全新环境可启动。
-   M3 后端完成：认证、数据库、日报和审核可运行。
-   M4 业务闭环：小程序录入、Excel 导入、审核、报表贯通。
-   M5 功能完成：RBAC、动态菜单、管理后台、采购库存完成。
-   M6 最终验收：对账、安全、备份恢复、试运行通过。

前后端可以并行，但必须先确定 OpenAPI 契约和 DTO，不得各自猜字段。

------------------------------------------------------------------------

# 17. AI 模型协作规范

采用"高能力模型设计和审核、执行模型编码、独立测试验证"的闭环。

每项任务必须提供：

-   Task ID；
-   目标和背景；
-   前置依赖；
-   允许修改文件/模块；
-   数据库变更；
-   API 契约；
-   权限要求；
-   状态和异常处理；
-   测试要求；
-   验收标准；
-   禁止事项。

完成报告模板：

``` text
任务编号：
任务名称：
实现内容：
修改文件：
数据库迁移：
新增/修改 API：
权限编码：
测试命令：
测试结果：
未解决问题：
风险：
自检结论：
```

合并前至少执行：

``` bash
cargo fmt --check
cargo clippy --workspace --all-targets --all-features
cargo test --workspace

pnpm lint
pnpm typecheck
pnpm test
pnpm build
```

脚本名称由项目脚手架统一提供。uni-app
还需实际编译到微信小程序，并进行开发者工具/真机验证。

禁止跳过测试声称完成、用 mock
冒充真实接口、硬编码管理员权限、前端自行计算正式金额、把菜单隐藏当权限控制、覆盖已审核数据、提交真实密钥。

------------------------------------------------------------------------

# 18. 首批开发任务

  顺序   Task ID   任务                   完成标准
  ------ --------- ---------------------- --------------------------
  1      NBS-001   仓库和本地环境         全新环境可启动
  2      NBS-002   Rust workspace/Axum    健康检查、日志、配置正常
  3      NBS-003   PostgreSQL 迁移体系    迁移可追踪
  4      NBS-004   React 项目骨架         路由、布局、构建通过
  5      NBS-005   uni-app 项目骨架       微信小程序编译通过
  6      NBS-006   用户和认证             账号/微信身份方案落地
  7      NBS-007   RBAC 后端              API 权限测试通过
  8      NBS-008   角色权限页面           可配置角色权限
  9      NBS-009   双端动态菜单           后台管理并生效
  10     NBS-010   Excel 字段映射         真实样本完成映射
  11     NBS-011   日报和审核             状态闭环通过
  12     NBS-012   Excel 导入引擎         校验、冲突、幂等通过
  13     NBS-013   日报/月报/导出         与基准 Excel 对账通过
  14     NBS-014   小程序业务页面         员工录入和店长审核贯通
  15     NBS-015   集成、安全、恢复测试   最终验收通过

NBS-010 必须在正式解析生产 Excel
前完成。原始文件未提供时，只能开发通用导入框架和测试
fixture，不得编造字段映射。

------------------------------------------------------------------------

# 19. 最终交付清单

-   React 管理后台完整源码；
-   uni-app 微信小程序完整源码；
-   Rust 后端完整源码；
-   数据库迁移和初始化脚本；
-   OpenAPI 文档；
-   Excel 模板、字段映射和公式字典；
-   本地环境搭建手册；
-   `.env.example`；
-   Docker Compose；
-   数据库备份恢复脚本；
-   自动化测试代码；
-   测试报告和整改记录；
-   部署手册；
-   管理员操作手册；
-   员工/店长使用手册；
-   版本发布说明。

------------------------------------------------------------------------

# 20. 架构决策记录（ADR）

  编号      决策                               原因
  --------- ---------------------------------- --------------------
  ADR-001   React 仅用于 PC 管理后台           明确前端职责
  ADR-002   小程序采用 uni-app + Vue3          用户明确指定
  ADR-003   后端 Rust + Axum                   统一业务服务
  ADR-004   PostgreSQL 为唯一业务数据源        数据一致性
  ADR-005   RBAC + 数据范围权限                精细授权
  ADR-006   PC/小程序菜单后台配置              统一管理
  ADR-007   动态菜单 + 静态页面注册            符合小程序编译限制
  ADR-008   Rust 统一计算                      避免多端公式不一致
  ADR-009   Excel 暂存校验后确认               防止错误数据污染
  ADR-010   已审核数据走更正流程               保留历史和审计
  ADR-011   单门店上线，保留 store_id          未来扩展
  ADR-012   高能力模型设计审核、执行模型编码   降低返工

------------------------------------------------------------------------

# 21. 开发启动前置条件

项目负责人需提供或确认：

1.  原始营业数据 Excel 文件（不是截图）。
2.  上机计费系统导出样本。
3.  商品收银系统导出样本。
4.  收入和经营指标定义。
5.  员工、店长、财务等角色实际职责。
6.  小程序主体和微信登录方案。
7.  本地开发主机和生产部署环境基本信息。

材料未齐时，可以先做仓库、开发环境、RBAC 框架、菜单框架和通用 Excel
导入引擎；不得猜测经营公式或生产字段。

**本文件为 NBS V1.2
开发基线。所有执行任务必须引用本文件章节和验收标准。任何偏离必须先提交变更申请并更新文档版本。**
