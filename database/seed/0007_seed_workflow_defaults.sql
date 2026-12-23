-- =============================================================================
-- NBS 审批流权限、管理后台菜单与默认单级审批流种子（幂等）
-- 仅用于管理平台审核与流程配置；小程序暂不开放审核功能。
-- =============================================================================

-- 1. 权限编码
INSERT INTO permissions (permission_code, permission_name, permission_type, description)
VALUES
  ('workflow:definition:list',   '查看流程配置', 'API', '查询审批流定义与节点列表'),
  ('workflow:definition:manage', '管理流程配置', 'API', '新建或更新审批流定义与审批节点'),
  ('workflow:task:list',         '查看审批待办', 'API', '查询本人可处理的待办/已办任务及实例轨迹'),
  ('workflow:task:handle',       '处理审批任务', 'API', '对审批待办任务执行通过或驳回')
ON CONFLICT (permission_code) DO NOTHING;

-- 2. 绑定角色权限：SUPER_ADMIN 全部，STORE_ADMIN / STORE_MANAGER / FINANCE 仅待办查看与处理
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
JOIN permissions p ON p.permission_code IN (
  'workflow:definition:list',
  'workflow:definition:manage',
  'workflow:task:list',
  'workflow:task:handle'
)
WHERE r.role_code = 'SUPER_ADMIN'
ON CONFLICT (role_id, permission_id) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
JOIN permissions p ON p.permission_code IN (
  'workflow:task:list',
  'workflow:task:handle'
)
WHERE r.role_code IN ('STORE_ADMIN', 'STORE_MANAGER', 'FINANCE')
ON CONFLICT (role_id, permission_id) DO NOTHING;

-- 3. 管理后台动态菜单
INSERT INTO menus (
  parent_id, platform, menu_code, menu_name, menu_type,
  route_path, component_key, icon, permission_code,
  sort_order, visible, enabled, is_tab, tab_order, menu_version
)
VALUES
  (NULL, 'ADMIN', 'admin.workflow.tasks',       '我的待办', 'MENU', '/workflow/tasks',   'admin.workflow.tasks',       'check-square', 'workflow:task:list',       5,  TRUE, TRUE, FALSE, NULL, 1),
  (NULL, 'ADMIN', 'admin.workflow.definitions', '流程配置', 'MENU', '/system/workflows', 'admin.workflow.definitions', 'setting',      'workflow:definition:list', 36, TRUE, TRUE, FALSE, NULL, 1)
ON CONFLICT (platform, menu_code) DO NOTHING;

INSERT INTO role_menus (role_id, menu_id)
SELECT r.id, m.id
FROM roles r
CROSS JOIN menus m
WHERE r.role_code IN ('SUPER_ADMIN', 'STORE_ADMIN', 'STORE_MANAGER', 'FINANCE')
  AND m.platform = 'ADMIN'
  AND m.menu_code = 'admin.workflow.tasks'
ON CONFLICT (role_id, menu_id) DO NOTHING;

INSERT INTO role_menus (role_id, menu_id)
SELECT r.id, m.id
FROM roles r
CROSS JOIN menus m
WHERE r.role_code = 'SUPER_ADMIN'
  AND m.platform = 'ADMIN'
  AND m.menu_code = 'admin.workflow.definitions'
ON CONFLICT (role_id, menu_id) DO NOTHING;

-- 4. 默认预置营业日报单级审批流：节点 1 = STORE_MANAGER（或签 / 本店范围）
INSERT INTO workflow_definitions (flow_code, flow_name, biz_type, version, status, description)
VALUES (
  'business_daily_approval',
  '营业日报审批流',
  'BUSINESS_DAILY',
  1,
  'ACTIVE',
  '默认单级审批流：店长审核（后续可在流程配置中追加多级审批节点）'
)
ON CONFLICT (flow_code, version) DO NOTHING;

INSERT INTO workflow_nodes (definition_id, node_order, node_name, approver_type, approver_ref, approval_mode, scope_mode)
SELECT d.id, 1, '店长审核', 'ROLE', 'STORE_MANAGER', 'ANY', 'STORE'
FROM workflow_definitions d
WHERE d.flow_code = 'business_daily_approval'
  AND d.version = 1
ON CONFLICT (definition_id, node_order) DO NOTHING;
