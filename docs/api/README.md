# NBS API 契约说明

本目录维护 NBS（糯米电竞门店经营数据管理系统，开发实施基线 V1.2）的 REST API 基础契约：

- [openapi.yaml](./openapi.yaml)：OpenAPI 3.1.0 完整契约定义，供 React 管理后台、uni-app 微信小程序与 Rust/Axum 后端共用。

## 统一约定

1. **路径前缀**：所有业务接口挂载于 `/api/v1`；存活探针同时暴露在根路径 `GET /healthz` 与 `GET /api/v1/health`。
2. **错误结构**：统一返回 `{ code, message, requestId }`，与 Rust `nbs-common::ErrorBody` 保持一致；严禁暴露 SQL、堆栈、密钥或内部凭据。
3. **链路追踪**：请求头支持 `x-request-id`，响应头原样回传或由服务端生成 UUID。
4. **分页与排序白名单**：列表接口统一使用 `page`、`pageSize`、`sortBy`、`sortOrder`；`sortBy` 严格限定为各接口声明的白名单枚举值。
5. **金额与日期**：金额字段统一使用十进制字符串（`DecimalAmount`），严禁使用浮点数；日期为 `YYYY-MM-DD`，时间戳为 RFC 3339 / ISO 8601。
6. **幂等与并发控制**：创建/导入确认支持 `Idempotency-Key`；日报编辑与状态流转强制校验 `expectedVersion`（乐观锁）。

## 权限标注（`x-permission`）

每个受保护接口在 `openapi.yaml` 中均使用 `x-permission` 标注设计基线第 6.1 节定义的 32 个标准权限编码之一（`模块:资源:动作`）。仅需登录态即可访问的本人接口（如 `/auth/me`、`/auth/me/permissions`、`/me/menus`）标注为 `x-permission: null`。

> 菜单可见性与 API 授权相互独立；前端隐藏按钮或菜单不能替代后端授权校验。

## 关键状态枚举

| 枚举 | 取值 | 对应 Rust 领域模块 |
| --- | --- | --- |
| `UserStatus` | `ACTIVE` / `DISABLED` / `LOCKED` | `nbs-auth` |
| `DataScope` | `ALL` / `STORE` / `SELF` / `CUSTOM`（未实现默认拒绝） | `nbs-rbac` |
| `MenuPlatform` | `ADMIN` / `MINIAPP` | `nbs-menu` |
| `MenuType` | `DIRECTORY` / `MENU` / `PAGE` / `ACTION` | `nbs-menu` |
| `DailyStatus` | `DRAFT` / `PENDING_REVIEW` / `REJECTED` / `APPROVED` / `LOCKED` | `nbs-workflow` / `nbs-business` |
| `ReviewAction` | `SUBMIT` / `APPROVE` / `REJECT` / `WITHDRAW` / `LOCK` / `UNLOCK` | `nbs-workflow` |
| `DailySourceType` | `MINI_PROGRAM` / `EXCEL_IMPORT` / `ADMIN_WEB` / `SYSTEM_CALCULATION` | `nbs-business` |
| `HistoricalVerificationStatus` | `NOT_HISTORICAL` / `PENDING_VERIFICATION` / `VERIFIED` / `REJECTED` | `nbs-business` |
| `ImportBatchStatus` | `UPLOADED` / `PARSING` / `VALIDATED` / `HAS_ERRORS` / `HAS_CONFLICTS` / `READY_TO_CONFIRM` / `CONFIRMED` / `CANCELLED` / `FAILED` | Excel 导入（NBS-012） |
| `ImportMode` | `INSERT_ONLY` / `UPDATE_NON_CONFLICT` / `RECONCILE_ONLY` | Excel 导入（NBS-012） |

## 待确认项（`TODO(NBS-010)`）

以下内容必须取得原始营业 Excel 及计费/收银系统真实导出样本后方可冻结，当前契约仅保留占位结构，**不得猜测字段或财务公式**：

- `DailyRevenueItemInput` / `DailyRevenueItem`：收入分类编码字典与同分类多行规则；
- `DailyMetrics`：除设计基线第 4.6 节基础字段外的扩展指标、退款/负数处理及后端衍生计算公式；
- `ImportBatchSummary` / `ImportRowPreview`：`importType`、`sourceSystem`、源列名与标准化字段映射；
- `OverviewReport` / `DailyReportSummary` / `MonthlyReportSummary` / `TrendPoint`：汇总口径与计算指标明细。

## 后续扩展提示

- 日报月结锁定（`LOCK`）、受控解锁（`UNLOCK`）与更正申请审批接口在后续任务中补齐并同步更新 `openapi.yaml`；其核心状态机规则已在 `backend/crates/workflow/src/domain.rs` 中先行落地。
