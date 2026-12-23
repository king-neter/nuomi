-- =============================================================================
-- 小程序菜单角色权限矩阵（幂等）
-- 1. 员工 (EMPLOYEE)：录入数据、查看填报记录（仅本人数据，可修改/撤回自己录入）
-- 2. 门店经营管理员 (STORE_ADMIN)：录入数据、查看填报记录、审核填报记录、查看统计数据
-- 3. 店长 (STORE_MANAGER)：查看填报记录、审核填报记录、查看统计数据
-- 4. 系统超级管理员 (SUPER_ADMIN)：可查看全部菜单，后端强制只读禁止改动业务数据
-- =============================================================================

-- 仅重置 MINIAPP 平台角色菜单绑定，不影响 ADMIN 平台菜单授权
DELETE FROM role_menus
WHERE menu_id IN (SELECT id FROM menus WHERE platform = 'MINIAPP')
  AND role_id IN (
    SELECT id FROM roles WHERE role_code IN ('EMPLOYEE', 'STORE_ADMIN', 'STORE_MANAGER', 'SUPER_ADMIN')
  );

-- 员工 (EMPLOYEE)：录入数据、查看填报记录
INSERT INTO role_menus (role_id, menu_id)
SELECT r.id, m.id
FROM roles r
JOIN menus m ON m.platform = 'MINIAPP' AND m.menu_code IN (
  'mini.daily.edit',
  'mini.daily.mine'
)
WHERE r.role_code = 'EMPLOYEE'
ON CONFLICT (role_id, menu_id) DO NOTHING;

-- 门店经营管理员 (STORE_ADMIN)：录入数据、查看填报记录、审核填报记录、查看统计数据
INSERT INTO role_menus (role_id, menu_id)
SELECT r.id, m.id
FROM roles r
JOIN menus m ON m.platform = 'MINIAPP' AND m.menu_code IN (
  'mini.daily.edit',
  'mini.daily.mine',
  'mini.daily.review',
  'mini.report'
)
WHERE r.role_code = 'STORE_ADMIN'
ON CONFLICT (role_id, menu_id) DO NOTHING;

-- 店长 (STORE_MANAGER)：查看填报记录、审核填报记录、查看统计数据
INSERT INTO role_menus (role_id, menu_id)
SELECT r.id, m.id
FROM roles r
JOIN menus m ON m.platform = 'MINIAPP' AND m.menu_code IN (
  'mini.daily.mine',
  'mini.daily.review',
  'mini.report'
)
WHERE r.role_code = 'STORE_MANAGER'
ON CONFLICT (role_id, menu_id) DO NOTHING;

-- 系统超级管理员 (SUPER_ADMIN)：查看全部小程序菜单（仅只读，后端拦截所有业务写操作）
INSERT INTO role_menus (role_id, menu_id)
SELECT r.id, m.id
FROM roles r
JOIN menus m ON m.platform = 'MINIAPP'
WHERE r.role_code = 'SUPER_ADMIN'
ON CONFLICT (role_id, menu_id) DO NOTHING;

-- 递增菜单版本，确保客户端及时拉取最新菜单树
UPDATE menus
SET menu_version = menu_version + 1,
    updated_at = NOW()
WHERE platform = 'MINIAPP';
