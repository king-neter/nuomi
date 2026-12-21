-- =============================================================================
-- NBS Excel 导入工作台菜单增量种子（幂等）
-- =============================================================================

INSERT INTO menus (
  parent_id, platform, menu_code, menu_name, menu_type,
  route_path, component_key, icon, permission_code,
  sort_order, visible, enabled, is_tab, tab_order, menu_version
)
VALUES
  (NULL, 'ADMIN', 'admin.imports', 'Excel 导入', 'MENU', '/business/imports', 'admin.imports', 'upload', 'business:excel:upload', 5, TRUE, TRUE, FALSE, NULL, 1)
ON CONFLICT (platform, menu_code) DO NOTHING;

INSERT INTO role_menus (role_id, menu_id)
SELECT r.id, m.id
FROM roles r
CROSS JOIN menus m
WHERE r.role_code IN ('SUPER_ADMIN', 'STORE_ADMIN', 'FINANCE')
  AND m.platform = 'ADMIN'
  AND m.menu_code = 'admin.imports'
ON CONFLICT (role_id, menu_id) DO NOTHING;
