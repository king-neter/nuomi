-- NBS-003 / 0001_seed_rbac_and_store.sql
-- 幂等初始化数据：默认门店、系统角色、32 个权限编码、默认角色权限、默认数据范围、双端动态菜单骨架
-- 设计基线：NBS_详细技术设计说明书_V1.2.md 第 4.3 ~ 4.5 节、第 6.1 / 6.4 节、第 7.2 / 7.3 节
-- 安全说明：不创建硬编码弱密码超级管理员账户；初始管理员须通过受控引导流程创建（见 docs/database/README.md）

-- 1. 默认门店（V1 单门店上线）
INSERT INTO stores (store_code, store_name, address, status)
VALUES ('STORE_MAIN', '糯米电竞主店', NULL, 1)
ON CONFLICT (store_code) DO NOTHING;

-- 2. 系统内置角色（5 个）
INSERT INTO roles (role_code, role_name, description, is_system, status)
VALUES
  ('SUPER_ADMIN',   '超级管理员',     '系统级配置和全部授权', TRUE, 'ACTIVE'),
  ('STORE_ADMIN',   '门店管理员',     '门店日常管理与用户配置', TRUE, 'ACTIVE'),
  ('STORE_MANAGER', '店长',           '审核门店员工日报、查询经营数据', TRUE, 'ACTIVE'),
  ('EMPLOYEE',      '普通员工',       '录入、提交并查看自己的日报记录', TRUE, 'ACTIVE'),
  ('FINANCE',       '财务/经营人员',  '按授权查询报表、导入导出，默认不修改日报', TRUE, 'ACTIVE')
ON CONFLICT (role_code) DO NOTHING;

-- 3. 权限编码（严格对应 V1.2 第 6.1 节全部 32 个权限编码）
INSERT INTO permissions (permission_code, permission_name, permission_type, description)
VALUES
  ('system:user:list',              '查看用户列表',     'API', '查询系统用户列表与详情'),
  ('system:user:create',            '创建用户',         'API', '新建系统用户'),
  ('system:user:update',            '更新用户',         'API', '编辑系统用户信息'),
  ('system:user:disable',           '禁用/启用用户',    'API', '变更用户状态'),
  ('system:user:assign-role',       '分配用户角色',     'API', '为用户分配或移除角色'),
  ('system:role:list',              '查看角色列表',     'API', '查询角色列表与详情'),
  ('system:role:create',            '创建角色',         'API', '新建角色'),
  ('system:role:update',            '更新角色',         'API', '编辑角色信息'),
  ('system:role:delete',            '删除角色',         'API', '删除非系统保护且无绑定用户的角色'),
  ('system:role:assign-permission', '分配角色权限',     'API', '配置角色权限关联'),
  ('system:permission:list',        '查看权限定义',     'API', '查询系统权限树与定义'),
  ('system:menu:list',              '查看菜单列表',     'API', '查询 PC/小程序菜单配置'),
  ('system:menu:create',            '创建菜单',         'API', '新增菜单项'),
  ('system:menu:update',            '更新菜单',         'API', '编辑或启停菜单项'),
  ('system:menu:delete',            '删除菜单',         'API', '删除菜单项'),
  ('system:menu:sort',              '菜单排序',         'API', '批量调整菜单排序'),
  ('business:daily:list',           '查看日报列表',     'API', '查询经营日报列表与详情'),
  ('business:daily:create',         '创建日报草稿',     'API', '新建每日经营日报草稿'),
  ('business:daily:update',         '修改日报草稿',     'API', '编辑草稿或驳回状态的日报'),
  ('business:daily:submit',         '提交日报',         'API', '提交日报进入待审核'),
  ('business:daily:withdraw',       '撤回日报',         'API', '撤回待审核状态的日报'),
  ('business:daily:approve',        '审核通过日报',     'API', '审核通过门店日报（不可自审）'),
  ('business:daily:reject',         '驳回日报',         'API', '驳回待审核日报并填写原因'),
  ('business:daily:correct',        '更正已审核日报',   'API', '发起或审批已审核日报更正流程'),
  ('business:excel:upload',         '上传 Excel 文件',  'API', '上传导入文件并创建批次'),
  ('business:excel:validate',       '校验 Excel 批次',  'API', '解析映射并校验导入批次'),
  ('business:excel:confirm',        '确认 Excel 导入',  'API', '确认无误后事务性导入暂存数据'),
  ('business:excel:export',         '导出 Excel 报表',  'API', '导出日报或月报 Excel'),
  ('business:report:daily',         '查看经营日报汇总', 'API', '查询正式审核通过的日报汇总'),
  ('business:report:monthly',       '查看经营月报',     'API', '查询正式审核通过的月报与趋势'),
  ('business:purchase:create',      '创建采购单',       'API', '预留 P1 采购单创建权限'),
  ('business:inventory:manage',     '管理库存与盘点',   'API', '预留 P1 月度库存/盘点权限')
ON CONFLICT (permission_code) DO NOTHING;

-- 4. 默认角色-权限关联
-- SUPER_ADMIN：全部 32 个权限
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.role_code = 'SUPER_ADMIN'
ON CONFLICT (role_id, permission_id) DO NOTHING;

-- STORE_ADMIN：门店用户管理 + 角色/权限/菜单查看 + 全部业务权限
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
JOIN permissions p ON p.permission_code IN (
  'system:user:list',
  'system:user:create',
  'system:user:update',
  'system:user:disable',
  'system:user:assign-role',
  'system:role:list',
  'system:permission:list',
  'system:menu:list',
  'business:daily:list',
  'business:daily:create',
  'business:daily:update',
  'business:daily:submit',
  'business:daily:withdraw',
  'business:daily:approve',
  'business:daily:reject',
  'business:daily:correct',
  'business:excel:upload',
  'business:excel:validate',
  'business:excel:confirm',
  'business:excel:export',
  'business:report:daily',
  'business:report:monthly',
  'business:purchase:create',
  'business:inventory:manage'
)
WHERE r.role_code = 'STORE_ADMIN'
ON CONFLICT (role_id, permission_id) DO NOTHING;

-- STORE_MANAGER：审核日报、查看经营数据/报表、导入导出与 P1 采购库存
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
JOIN permissions p ON p.permission_code IN (
  'business:daily:list',
  'business:daily:approve',
  'business:daily:reject',
  'business:daily:correct',
  'business:excel:upload',
  'business:excel:validate',
  'business:excel:confirm',
  'business:excel:export',
  'business:report:daily',
  'business:report:monthly',
  'business:purchase:create',
  'business:inventory:manage'
)
WHERE r.role_code = 'STORE_MANAGER'
ON CONFLICT (role_id, permission_id) DO NOTHING;

-- EMPLOYEE：录入、修改、提交、撤回、查看自己的日报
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

-- FINANCE：查询报表、导入导出，默认不修改日报
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
JOIN permissions p ON p.permission_code IN (
  'business:daily:list',
  'business:excel:upload',
  'business:excel:validate',
  'business:excel:confirm',
  'business:excel:export',
  'business:report:daily',
  'business:report:monthly'
)
WHERE r.role_code = 'FINANCE'
ON CONFLICT (role_id, permission_id) DO NOTHING;

-- 5. 默认角色数据范围
-- SUPER_ADMIN=ALL, STORE_ADMIN=STORE, STORE_MANAGER=STORE, EMPLOYEE=SELF, FINANCE=STORE
INSERT INTO role_data_scopes (role_id, resource_code, scope_type, scope_config)
SELECT r.id, res.resource_code, map.scope_type, '{}'::jsonb
FROM (
  VALUES
    ('SUPER_ADMIN',   'ALL'),
    ('STORE_ADMIN',   'STORE'),
    ('STORE_MANAGER', 'STORE'),
    ('EMPLOYEE',      'SELF'),
    ('FINANCE',       'STORE')
) AS map(role_code, scope_type)
JOIN roles r ON r.role_code = map.role_code
CROSS JOIN (
  VALUES
    ('business:daily'),
    ('business:excel'),
    ('business:report'),
    ('business:purchase'),
    ('business:inventory')
) AS res(resource_code)
ON CONFLICT (role_id, resource_code) DO NOTHING;

-- 6. 双端基础动态菜单骨架（仅引用已规划且静态白名单化的 component_key）
INSERT INTO menus (
  platform, menu_code, menu_name, menu_type, route_path, component_key,
  icon, permission_code, sort_order, visible, enabled, is_tab, tab_order, menu_version, meta
)
VALUES
  -- PC 管理后台（已注册于 apps/admin-web/src/router/componentRegistry.ts）
  ('ADMIN',   'admin.dashboard',   '经营总览', 'PAGE', '/',                          'admin.dashboard',   'dashboard',    NULL,                      1, TRUE, TRUE, FALSE, NULL, 1, '{}'::jsonb),
  -- 微信小程序（对应 V1.2 第 7.3 节本地路由白名单）
  ('MINIAPP', 'mini.home',         '首页',     'PAGE', '/pages/index/index',         'mini.home',         'home',         NULL,                      1, TRUE, TRUE, TRUE,  1,    1, '{}'::jsonb),
  ('MINIAPP', 'mini.daily.edit',   '日报录入', 'PAGE', '/pages/business/edit',       'mini.daily.edit',   'edit',         'business:daily:create',   2, TRUE, TRUE, FALSE, NULL, 1, '{}'::jsonb),
  ('MINIAPP', 'mini.daily.mine',   '我的记录', 'PAGE', '/pages/business/my-records', 'mini.daily.mine',   'file-text',    'business:daily:list',     3, TRUE, TRUE, TRUE,  2,    1, '{}'::jsonb),
  ('MINIAPP', 'mini.daily.review', '日报审核', 'PAGE', '/pages/business/review',     'mini.daily.review', 'check-square', 'business:daily:approve',  4, TRUE, TRUE, FALSE, NULL, 1, '{}'::jsonb),
  ('MINIAPP', 'mini.report',       '经营报表', 'PAGE', '/pages/report/index',        'mini.report',       'bar-chart',    'business:report:daily',   5, TRUE, TRUE, TRUE,  3,    1, '{}'::jsonb),
  ('MINIAPP', 'mini.profile',      '我的',     'PAGE', '/pages/user/index',          'mini.profile',      'user',         NULL,                      6, TRUE, TRUE, TRUE,  4,    1, '{}'::jsonb)
ON CONFLICT (platform, menu_code) DO NOTHING;

-- 7. 角色-菜单可见性
INSERT INTO role_menus (role_id, menu_id)
SELECT r.id, m.id
FROM roles r
JOIN menus m ON (
  (r.role_code IN ('SUPER_ADMIN', 'STORE_ADMIN'))
  OR (
    r.role_code = 'STORE_MANAGER'
    AND (m.platform, m.menu_code) IN (
      ('ADMIN', 'admin.dashboard'),
      ('MINIAPP', 'mini.home'),
      ('MINIAPP', 'mini.daily.mine'),
      ('MINIAPP', 'mini.daily.review'),
      ('MINIAPP', 'mini.report'),
      ('MINIAPP', 'mini.profile')
    )
  )
  OR (
    r.role_code = 'EMPLOYEE'
    AND (m.platform, m.menu_code) IN (
      ('MINIAPP', 'mini.home'),
      ('MINIAPP', 'mini.daily.edit'),
      ('MINIAPP', 'mini.daily.mine'),
      ('MINIAPP', 'mini.profile')
    )
  )
  OR (
    r.role_code = 'FINANCE'
    AND (m.platform, m.menu_code) IN (
      ('ADMIN', 'admin.dashboard'),
      ('MINIAPP', 'mini.home'),
      ('MINIAPP', 'mini.daily.mine'),
      ('MINIAPP', 'mini.report'),
      ('MINIAPP', 'mini.profile')
    )
  )
)
ON CONFLICT (role_id, menu_id) DO NOTHING;
