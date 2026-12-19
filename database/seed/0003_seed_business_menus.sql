-- =============================================================================
-- NBS 管理后台营业闭环菜单增量种子（幂等）
-- =============================================================================

INSERT INTO menus (
  parent_id, platform, menu_code, menu_name, menu_type,
  route_path, component_key, icon, permission_code,
  sort_order, visible, enabled, is_tab, tab_order, menu_version
)
VALUES
  (NULL, 'ADMIN', 'admin.dailies', '营业日报',   'MENU', '/business/dailies', 'admin.dailies', 'file',    'business:daily:list',    2, TRUE, TRUE, FALSE, NULL, 1),
  (NULL, 'ADMIN', 'admin.reviews', '审核工作台', 'MENU', '/business/reviews', 'admin.reviews', 'check',   'business:daily:approve', 3, TRUE, TRUE, FALSE, NULL, 1),
  (NULL, 'ADMIN', 'admin.reports', '经营月报',   'MENU', '/business/reports', 'admin.reports', 'chart',   'business:report:monthly',4, TRUE, TRUE, FALSE, NULL, 1)
ON CONFLICT (platform, menu_code) DO NOTHING;

INSERT INTO role_menus (role_id, menu_id)
SELECT r.id, m.id
FROM roles r
CROSS JOIN menus m
WHERE r.role_code IN ('SUPER_ADMIN', 'STORE_ADMIN', 'STORE_MANAGER')
  AND m.platform = 'ADMIN'
  AND m.menu_code IN ('admin.dailies', 'admin.reviews', 'admin.reports')
ON CONFLICT (role_id, menu_id) DO NOTHING;

INSERT INTO role_menus (role_id, menu_id)
SELECT r.id, m.id
FROM roles r
CROSS JOIN menus m
WHERE r.role_code IN ('EMPLOYEE', 'FINANCE')
  AND m.platform = 'ADMIN'
  AND m.menu_code IN ('admin.dailies', 'admin.reports')
ON CONFLICT (role_id, menu_id) DO NOTHING;
