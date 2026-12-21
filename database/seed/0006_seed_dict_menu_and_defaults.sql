-- =============================================================================
-- NBS 数据字典权限、动态菜单与基础字典增量种子（幂等）
-- =============================================================================

-- 1. 权限编码
INSERT INTO permissions (permission_code, permission_name, permission_type, description)
VALUES
  ('system:dict:list',   '查看字典管理', 'API', '查询字典类型与字典项列表'),
  ('system:dict:create', '新建字典',     'API', '新增字典类型或字典项'),
  ('system:dict:update', '编辑字典',     'API', '修改字典类型或字典项'),
  ('system:dict:delete', '删除字典',     'API', '删除非系统内置字典类型或字典项')
ON CONFLICT (permission_code) DO NOTHING;

-- 2. 绑定角色权限：SUPER_ADMIN 全部，STORE_ADMIN 查看
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
JOIN permissions p ON p.permission_code IN (
  'system:dict:list',
  'system:dict:create',
  'system:dict:update',
  'system:dict:delete'
)
WHERE r.role_code = 'SUPER_ADMIN'
ON CONFLICT (role_id, permission_id) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
JOIN permissions p ON p.permission_code = 'system:dict:list'
WHERE r.role_code = 'STORE_ADMIN'
ON CONFLICT (role_id, permission_id) DO NOTHING;

-- 3. 动态菜单（admin.dicts）
INSERT INTO menus (
  parent_id, platform, menu_code, menu_name, menu_type,
  route_path, component_key, icon, permission_code,
  sort_order, visible, enabled, is_tab, tab_order, menu_version
)
VALUES
  (NULL, 'ADMIN', 'admin.dicts', '字典管理', 'MENU', '/system/dicts', 'admin.dicts', 'database', 'system:dict:list', 35, TRUE, TRUE, FALSE, NULL, 1)
ON CONFLICT (platform, menu_code) DO NOTHING;

INSERT INTO role_menus (role_id, menu_id)
SELECT r.id, m.id
FROM roles r
CROSS JOIN menus m
WHERE r.role_code IN ('SUPER_ADMIN', 'STORE_ADMIN')
  AND m.platform = 'ADMIN'
  AND m.menu_code = 'admin.dicts'
ON CONFLICT (role_id, menu_id) DO NOTHING;

-- 4. 初始系统字典类型
INSERT INTO dict_types (dict_code, dict_name, status, description, is_system)
VALUES
  ('yes_no',        '是否开关',     'ACTIVE', '通用布尔值字典：是=1，否=0', TRUE),
  ('common_status', '通用状态',     'ACTIVE', '通用启用/停用状态',          TRUE),
  ('daily_status',  '营业日报状态', 'ACTIVE', '营业日报审核流转状态',       TRUE),
  ('data_scope',    '数据范围策略', 'ACTIVE', '角色数据权限范围类型',       TRUE)
ON CONFLICT (dict_code) DO NOTHING;

-- 5. 初始字典项
INSERT INTO dict_items (dict_type_id, item_label, item_value, sort_order, tag_color, is_default, status, remark)
SELECT dt.id, v.item_label, v.item_value, v.sort_order, v.tag_color, v.is_default, 'ACTIVE', v.remark
FROM dict_types dt
JOIN (
  VALUES
    ('yes_no',        '是',     '1',              1, 'success',    TRUE,  '真 / 开启 / 同意'),
    ('yes_no',        '否',     '0',              2, 'default',    FALSE, '假 / 关闭 / 拒绝'),
    ('common_status', '启用',   'ACTIVE',         1, 'success',    TRUE,  '正常可用'),
    ('common_status', '停用',   'DISABLED',       2, 'default',    FALSE, '已停用'),
    ('daily_status',  '草稿',   'DRAFT',          1, 'default',    TRUE,  '录入中，可编辑'),
    ('daily_status',  '待审核', 'PENDING_REVIEW', 2, 'processing', FALSE, '已提交待店长审核'),
    ('daily_status',  '已通过', 'APPROVED',       3, 'success',    FALSE, '已审核纳入正式报表'),
    ('daily_status',  '已驳回', 'REJECTED',       4, 'error',      FALSE, '审核驳回待修改'),
    ('daily_status',  '已锁定', 'LOCKED',         5, 'purple',     FALSE, '月结锁定禁止修改'),
    ('data_scope',    '全部',   'ALL',            1, 'blue',       FALSE, '可查看全部数据'),
    ('data_scope',    '本门店', 'STORE',          2, 'cyan',       FALSE, '仅查看本门店数据'),
    ('data_scope',    '本人',   'SELF',           3, 'default',    TRUE,  '仅查看本人录入数据')
) AS v(dict_code, item_label, item_value, sort_order, tag_color, is_default, remark)
  ON dt.dict_code = v.dict_code
ON CONFLICT (dict_type_id, item_value) DO NOTHING;
