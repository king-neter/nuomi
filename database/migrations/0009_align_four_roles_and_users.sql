-- =============================================================================
-- 角色、用户、权限与默认审批流调整迁移（幂等）
-- 1. 系统仅保留 4 个角色：EMPLOYEE(员工)、STORE_ADMIN(门店经营管理员)、
--    STORE_MANAGER(店长)、SUPER_ADMIN(系统超级管理员)，移除 FINANCE。
-- 2. 配置 4 个标准用户：
--    王小可 (wxk) -> EMPLOYEE
--    王大锤 (wdc) -> STORE_ADMIN
--    吴彦祖 (wyz) -> STORE_MANAGER
--    刘德华 (sadmin) -> SUPER_ADMIN
--    旧 admin 账号设为 DISABLED 保留历史关联数据。
-- 3. 精确收敛各角色权限、数据范围与菜单。
-- 4. 默认营业日报审批流保持单级审批，由 STORE_ADMIN 或 STORE_MANAGER 任一通过/打回。
-- =============================================================================

-- 1. 移除旧 FINANCE 角色及其关联
DELETE FROM user_roles
WHERE role_id IN (SELECT id FROM roles WHERE role_code = 'FINANCE');

DELETE FROM role_permissions
WHERE role_id IN (SELECT id FROM roles WHERE role_code = 'FINANCE');

DELETE FROM role_menus
WHERE role_id IN (SELECT id FROM roles WHERE role_code = 'FINANCE');

DELETE FROM role_data_scopes
WHERE role_id IN (SELECT id FROM roles WHERE role_code = 'FINANCE');

DELETE FROM roles WHERE role_code = 'FINANCE';

-- 2. 更新 4 个标准角色名称与描述
UPDATE roles
SET role_name = '员工',
    description = '仅可填报日报，审核前可撤回并修改重新提交',
    is_system = TRUE,
    updated_at = NOW()
WHERE role_code = 'EMPLOYEE';

UPDATE roles
SET role_name = '门店经营管理员',
    description = '可填报、修改日报，也可审核/打回并查看经营报表',
    is_system = TRUE,
    updated_at = NOW()
WHERE role_code = 'STORE_ADMIN';

UPDATE roles
SET role_name = '店长',
    description = '可审核/打回日报并查看门店日报与经营报表',
    is_system = TRUE,
    updated_at = NOW()
WHERE role_code = 'STORE_MANAGER';

UPDATE roles
SET role_name = '系统超级管理员',
    description = '拥有系统全部权限，可配置双端菜单、角色权限、字典与审批流',
    is_system = TRUE,
    updated_at = NOW()
WHERE role_code = 'SUPER_ADMIN';

-- 3. 更新 sadmin 姓名，停用旧 admin 账号，新增 wxk / wdc / wyz（沿用 sadmin 的 Argon2id 哈希）
UPDATE users
SET real_name = '刘德华',
    status = 'ACTIVE',
    permission_version = permission_version + 1,
    updated_at = NOW()
WHERE username = 'sadmin';

UPDATE users
SET status = 'DISABLED',
    permission_version = permission_version + 1,
    updated_at = NOW()
WHERE username = 'admin';

INSERT INTO users (username, password_hash, real_name, status, permission_version)
SELECT v.username,
       (SELECT password_hash FROM users WHERE username = 'sadmin' LIMIT 1),
       v.real_name,
       'ACTIVE',
       1
FROM (
  VALUES
    ('wxk', '王小可'),
    ('wdc', '王大锤'),
    ('wyz', '吴彦祖')
) AS v(username, real_name)
ON CONFLICT (username) DO UPDATE
SET real_name = EXCLUDED.real_name,
    status = 'ACTIVE',
    updated_at = NOW();

-- 4. 重置 4 个用户的角色绑定（严格一一对应）
DELETE FROM user_roles
WHERE user_id IN (SELECT id FROM users WHERE username IN ('wxk', 'wdc', 'wyz', 'sadmin'));

INSERT INTO user_roles (user_id, role_id)
SELECT u.id, r.id
FROM (
  VALUES
    ('wxk',    'EMPLOYEE'),
    ('wdc',    'STORE_ADMIN'),
    ('wyz',    'STORE_MANAGER'),
    ('sadmin', 'SUPER_ADMIN')
) AS map(username, role_code)
JOIN users u ON u.username = map.username
JOIN roles r ON r.role_code = map.role_code
ON CONFLICT (user_id, role_id) DO NOTHING;

-- 5. 重置 4 个角色的权限集合
DELETE FROM role_permissions
WHERE role_id IN (SELECT id FROM roles WHERE role_code IN ('EMPLOYEE', 'STORE_ADMIN', 'STORE_MANAGER', 'SUPER_ADMIN'));

-- 5.1 EMPLOYEE：仅日报填报、修改、提交、撤回、查看本人记录
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
JOIN permissions p ON p.permission_code IN (
  'business:daily:list',
  'business:daily:create',
  'business:daily:update',
  'business:daily:submit',
  'business:daily:withdraw'
)
WHERE r.role_code = 'EMPLOYEE'
ON CONFLICT (role_id, permission_id) DO NOTHING;

-- 5.2 STORE_ADMIN（门店经营管理员）：填报 + 修改 + 提交/撤回 + 审核/打回 + 报表 + 待办
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
JOIN permissions p ON p.permission_code IN (
  'business:daily:list',
  'business:daily:create',
  'business:daily:update',
  'business:daily:submit',
  'business:daily:withdraw',
  'business:daily:approve',
  'business:daily:reject',
  'business:report:daily',
  'business:report:monthly',
  'workflow:task:list',
  'workflow:task:handle'
)
WHERE r.role_code = 'STORE_ADMIN'
ON CONFLICT (role_id, permission_id) DO NOTHING;

-- 5.3 STORE_MANAGER（店长）：查看 + 审核/打回 + 报表 + 待办
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
JOIN permissions p ON p.permission_code IN (
  'business:daily:list',
  'business:daily:approve',
  'business:daily:reject',
  'business:report:daily',
  'business:report:monthly',
  'workflow:task:list',
  'workflow:task:handle'
)
WHERE r.role_code = 'STORE_MANAGER'
ON CONFLICT (role_id, permission_id) DO NOTHING;

-- 5.4 SUPER_ADMIN（系统超级管理员）：全部权限
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.role_code = 'SUPER_ADMIN'
ON CONFLICT (role_id, permission_id) DO NOTHING;

-- 6. 刷新 4 个角色的数据范围
DELETE FROM role_data_scopes
WHERE role_id IN (SELECT id FROM roles WHERE role_code IN ('EMPLOYEE', 'STORE_ADMIN', 'STORE_MANAGER', 'SUPER_ADMIN'));

INSERT INTO role_data_scopes (role_id, resource_code, scope_type)
SELECT r.id, v.resource_code, v.scope_type
FROM roles r
JOIN (
  VALUES
    ('EMPLOYEE',      'business_daily', 'SELF'),
    ('STORE_ADMIN',   'business_daily', 'STORE'),
    ('STORE_ADMIN',   'report',         'STORE'),
    ('STORE_MANAGER', 'business_daily', 'STORE'),
    ('STORE_MANAGER', 'report',         'STORE'),
    ('SUPER_ADMIN',   'business_daily', 'ALL'),
    ('SUPER_ADMIN',   'report',         'ALL')
) AS v(role_code, resource_code, scope_type) ON r.role_code = v.role_code
ON CONFLICT (role_id, resource_code) DO UPDATE
SET scope_type = EXCLUDED.scope_type;

-- 7. 刷新 4 个角色的双端菜单授权
DELETE FROM role_menus
WHERE role_id IN (SELECT id FROM roles WHERE role_code IN ('EMPLOYEE', 'STORE_ADMIN', 'STORE_MANAGER', 'SUPER_ADMIN'));

-- EMPLOYEE：后台总览/营业日报 + 小程序日报录入/我的记录
INSERT INTO role_menus (role_id, menu_id)
SELECT r.id, m.id
FROM roles r
JOIN menus m ON (m.platform, m.menu_code) IN (
  ('ADMIN', 'admin.dashboard'),
  ('ADMIN', 'admin.dailies'),
  ('MINIAPP', 'mini.daily.edit'),
  ('MINIAPP', 'mini.daily.mine')
)
WHERE r.role_code = 'EMPLOYEE'
ON CONFLICT (role_id, menu_id) DO NOTHING;

-- STORE_ADMIN：后台业务/审核/报表/待办 + 小程序录入/记录/报表（小程序暂不开放审核）
INSERT INTO role_menus (role_id, menu_id)
SELECT r.id, m.id
FROM roles r
JOIN menus m ON (m.platform, m.menu_code) IN (
  ('ADMIN', 'admin.dashboard'),
  ('ADMIN', 'admin.dailies'),
  ('ADMIN', 'admin.reviews'),
  ('ADMIN', 'admin.reports'),
  ('ADMIN', 'admin.workflow.tasks'),
  ('MINIAPP', 'mini.daily.edit'),
  ('MINIAPP', 'mini.daily.mine'),
  ('MINIAPP', 'mini.report')
)
WHERE r.role_code = 'STORE_ADMIN'
ON CONFLICT (role_id, menu_id) DO NOTHING;

-- STORE_MANAGER：后台总览/日报/审核/报表/待办 + 小程序记录/报表
INSERT INTO role_menus (role_id, menu_id)
SELECT r.id, m.id
FROM roles r
JOIN menus m ON (m.platform, m.menu_code) IN (
  ('ADMIN', 'admin.dashboard'),
  ('ADMIN', 'admin.dailies'),
  ('ADMIN', 'admin.reviews'),
  ('ADMIN', 'admin.reports'),
  ('ADMIN', 'admin.workflow.tasks'),
  ('MINIAPP', 'mini.daily.mine'),
  ('MINIAPP', 'mini.report')
)
WHERE r.role_code = 'STORE_MANAGER'
ON CONFLICT (role_id, menu_id) DO NOTHING;

-- SUPER_ADMIN：全部菜单
INSERT INTO role_menus (role_id, menu_id)
SELECT r.id, m.id
FROM roles r
CROSS JOIN menus m
WHERE r.role_code = 'SUPER_ADMIN'
ON CONFLICT (role_id, menu_id) DO NOTHING;

-- 8. 提升 4 位用户 permission_version，确保 Redis 旧权限缓存立即失效
UPDATE users
SET permission_version = permission_version + 1,
    updated_at = NOW()
WHERE username IN ('wxk', 'wdc', 'wyz', 'sadmin');

-- 9. 发布默认单级审批流 v2：门店经营管理员(STORE_ADMIN) 或 店长(STORE_MANAGER) 任一通过/打回
UPDATE workflow_definitions
SET status = 'DISABLED', updated_at = NOW()
WHERE flow_code = 'business_daily_approval' AND status = 'ACTIVE';

INSERT INTO workflow_definitions (flow_code, flow_name, biz_type, version, status, description)
VALUES (
  'business_daily_approval',
  '营业日报审批流',
  'BUSINESS_DAILY',
  2,
  'ACTIVE',
  '默认单级审批流：门店经营管理员或店长任一角色审核通过即可，不通过可打回'
)
ON CONFLICT (flow_code, version) DO UPDATE
SET status = 'ACTIVE',
    description = EXCLUDED.description,
    updated_at = NOW();

INSERT INTO workflow_nodes (definition_id, node_order, node_name, approver_type, approver_ref, approval_mode, scope_mode)
SELECT d.id, 1, '经营管理员/店长审核', 'ROLE', 'STORE_ADMIN,STORE_MANAGER', 'ANY', 'STORE'
FROM workflow_definitions d
WHERE d.flow_code = 'business_daily_approval'
  AND d.version = 2
ON CONFLICT (definition_id, node_order) DO UPDATE
SET node_name = EXCLUDED.node_name,
    approver_ref = EXCLUDED.approver_ref,
    approval_mode = EXCLUDED.approval_mode,
    scope_mode = EXCLUDED.scope_mode,
    updated_at = NOW();

-- 同步更新当前在途 PENDING 待办任务的审批对象，确保 wdc 和 wyz 都能直接看到并处理
UPDATE workflow_tasks wt
SET approver_ref = 'STORE_ADMIN,STORE_MANAGER',
    node_name_snapshot = '经营管理员/店长审核'
FROM workflow_instances wi
WHERE wt.instance_id = wi.id
  AND wi.status = 'RUNNING'
  AND wi.biz_type = 'BUSINESS_DAILY'
  AND wt.status = 'PENDING';
