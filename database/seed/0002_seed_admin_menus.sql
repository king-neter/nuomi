-- =============================================================================
-- NBS 管理后台动态菜单增量种子（幂等）
-- 新增: admin.users / admin.roles / admin.menus / admin.audits
-- 仅引用 apps/admin-web 静态组件白名单 key，不写入弱密码或虚假业务数据。
-- =============================================================================

INSERT INTO menus (
  parent_id, platform, menu_code, menu_name, menu_type,
  route_path, component_key, icon, permission_code,
  sort_order, visible, enabled, is_tab, tab_order, menu_version
)
VALUES
  (NULL, 'ADMIN', 'admin.users',  '用户管理',     'MENU', '/system/users',  'admin.users',  'user',   'system:user:list', 10, TRUE, TRUE, FALSE, NULL, 1),
  (NULL, 'ADMIN', 'admin.roles',  '角色与权限',   'MENU', '/system/roles',  'admin.roles',  'safety', 'system:role:list', 20, TRUE, TRUE, FALSE, NULL, 1),
  (NULL, 'ADMIN', 'admin.menus',  '双端菜单管理', 'MENU', '/system/menus',  'admin.menus',  'menu',   'system:menu:list', 30, TRUE, TRUE, FALSE, NULL, 1),
  (NULL, 'ADMIN', 'admin.audits', '操作审计日志', 'MENU', '/system/audits', 'admin.audits', 'audit',  'system:role:list', 40, TRUE, TRUE, FALSE, NULL, 1)
ON CONFLICT (platform, menu_code) DO NOTHING;

-- 为 SUPER_ADMIN、STORE_ADMIN 绑定全部新增后台管理菜单
INSERT INTO role_menus (role_id, menu_id)
SELECT r.id, m.id
FROM roles r
CROSS JOIN menus m
WHERE r.role_code IN ('SUPER_ADMIN', 'STORE_ADMIN')
  AND m.platform = 'ADMIN'
  AND m.menu_code IN ('admin.users', 'admin.roles', 'admin.menus', 'admin.audits')
ON CONFLICT (role_id, menu_id) DO NOTHING;
