-- =============================================================================
-- NBS 移除暂不使用的 Excel 导入导出表、菜单、权限及来源枚举（前向迁移）
-- =============================================================================

-- 1. 解除明细表对 import_rows 的外键列引用
ALTER TABLE daily_revenue_items DROP COLUMN IF EXISTS source_import_row_id;

-- 2. 将历史示例日报中的 EXCEL_IMPORT 来源改为 ADMIN_WEB
UPDATE business_daily SET source_type = 'ADMIN_WEB' WHERE source_type = 'EXCEL_IMPORT';
UPDATE daily_revenue_items SET source_type = 'ADMIN_WEB' WHERE source_type = 'EXCEL_IMPORT';

-- 3. 收敛 source_type 约束，移除 EXCEL_IMPORT
ALTER TABLE business_daily DROP CONSTRAINT IF EXISTS ck_business_daily_source_type;
ALTER TABLE business_daily ADD CONSTRAINT ck_business_daily_source_type
  CHECK (source_type IN ('MINI_PROGRAM', 'ADMIN_WEB', 'SYSTEM_CALCULATION'));

ALTER TABLE daily_revenue_items DROP CONSTRAINT IF EXISTS ck_daily_revenue_items_source_type;
ALTER TABLE daily_revenue_items ADD CONSTRAINT ck_daily_revenue_items_source_type
  CHECK (source_type IN ('MINI_PROGRAM', 'ADMIN_WEB', 'SYSTEM_CALCULATION'));

-- 4. 删除 Excel 导入暂存与映射表（当前均为 0 行）
DROP TABLE IF EXISTS import_rows;
DROP TABLE IF EXISTS import_field_mappings;
DROP TABLE IF EXISTS import_batches;

-- 5. 移除动态菜单 admin.imports 与权限编码 business:excel:*（先解除关联表引用）
DELETE FROM role_menus WHERE menu_id IN (
  SELECT id FROM menus WHERE platform = 'ADMIN' AND menu_code = 'admin.imports'
);
DELETE FROM menus WHERE platform = 'ADMIN' AND menu_code = 'admin.imports';

DELETE FROM role_permissions WHERE permission_id IN (
  SELECT id FROM permissions WHERE permission_code LIKE 'business:excel:%'
);
DELETE FROM role_data_scopes WHERE resource_code LIKE 'business:excel%';
DELETE FROM permissions WHERE permission_code LIKE 'business:excel:%';
