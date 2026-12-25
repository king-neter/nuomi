-- =============================================================================
-- 收紧员工（EMPLOYEE）管理平台菜单权限：仅保留「营业日报」（admin.dailies）
-- 说明：仅调整 ADMIN 平台菜单绑定，不影响 MINIAPP 平台菜单授权
-- =============================================================================

DELETE FROM role_menus
WHERE role_id IN (SELECT id FROM roles WHERE role_code = 'EMPLOYEE')
  AND menu_id IN (
    SELECT id FROM menus
    WHERE platform = 'ADMIN'
      AND menu_code <> 'admin.dailies'
  );

INSERT INTO role_menus (role_id, menu_id)
SELECT r.id, m.id
FROM roles r
JOIN menus m ON m.platform = 'ADMIN' AND m.menu_code = 'admin.dailies'
WHERE r.role_code = 'EMPLOYEE'
ON CONFLICT (role_id, menu_id) DO NOTHING;

-- 递增 ADMIN 平台菜单版本与 EMPLOYEE 关联用户的权限版本，确保缓存失效
UPDATE menus
SET menu_version = menu_version + 1,
    updated_at = NOW()
WHERE platform = 'ADMIN';

UPDATE users
SET permission_version = permission_version + 1,
    updated_at = NOW()
WHERE id IN (
  SELECT ur.user_id
  FROM user_roles ur
  JOIN roles r ON r.id = ur.role_id
  WHERE r.role_code = 'EMPLOYEE'
);
