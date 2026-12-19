-- NBS-003 / 0001_init_core_tables.sql
-- P0 核心基础表：门店、用户、外部身份、RBAC、数据范围与双端动态菜单
-- 设计基线：NBS_详细技术设计说明书_V1.2.md 第 4.1 ~ 4.5 节
-- 约定：主键 UUID (PG16 内置 gen_random_uuid())，时间戳 TIMESTAMPTZ，禁止弱约束

-- 1. 门店表
CREATE TABLE IF NOT EXISTS stores (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  store_code VARCHAR(32) NOT NULL UNIQUE,
  store_name VARCHAR(100) NOT NULL,
  address VARCHAR(255),
  status SMALLINT NOT NULL DEFAULT 1,
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  CONSTRAINT ck_stores_status CHECK (status IN (0, 1))
);

COMMENT ON TABLE stores IS '门店主数据表（V1 单门店上线，预留多门店扩展）';
COMMENT ON COLUMN stores.status IS '门店状态：1=启用，0=停用';

-- 2. 用户表
CREATE TABLE IF NOT EXISTS users (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  username VARCHAR(50) UNIQUE,
  password_hash TEXT,
  real_name VARCHAR(50),
  phone VARCHAR(30),
  status VARCHAR(20) NOT NULL DEFAULT 'ACTIVE',
  permission_version INTEGER NOT NULL DEFAULT 1,
  failed_login_count INTEGER NOT NULL DEFAULT 0,
  locked_until TIMESTAMPTZ,
  last_login_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  CONSTRAINT ck_users_status CHECK (status IN ('ACTIVE', 'DISABLED', 'LOCKED')),
  CONSTRAINT ck_users_permission_version CHECK (permission_version >= 1),
  CONSTRAINT ck_users_failed_login_count CHECK (failed_login_count >= 0)
);

CREATE INDEX IF NOT EXISTS idx_users_status ON users (status);
CREATE INDEX IF NOT EXISTS idx_users_phone ON users (phone) WHERE phone IS NOT NULL;

COMMENT ON TABLE users IS '系统用户表（微信用户可无本地密码，但必须绑定可信 user_identities）';
COMMENT ON COLUMN users.password_hash IS 'Argon2id 密码哈希，禁止明文或可逆存储';
COMMENT ON COLUMN users.permission_version IS '权限版本号，用于 authz:user:{user_id}:v:{permission_version} 缓存失效';

-- 3. 用户外部身份绑定表
CREATE TABLE IF NOT EXISTS user_identities (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  provider VARCHAR(32) NOT NULL,
  provider_subject VARCHAR(128) NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  CONSTRAINT uq_user_identities_provider_subject UNIQUE (provider, provider_subject)
);

CREATE INDEX IF NOT EXISTS idx_user_identities_user_id ON user_identities (user_id);

COMMENT ON TABLE user_identities IS '微信等外部可信身份绑定表';
COMMENT ON COLUMN user_identities.provider IS '身份提供方，如 WECHAT';

-- 4. 角色表
CREATE TABLE IF NOT EXISTS roles (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  role_code VARCHAR(50) NOT NULL UNIQUE,
  role_name VARCHAR(100) NOT NULL,
  description TEXT,
  is_system BOOLEAN NOT NULL DEFAULT FALSE,
  status VARCHAR(20) NOT NULL DEFAULT 'ACTIVE',
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  CONSTRAINT ck_roles_status CHECK (status IN ('ACTIVE', 'DISABLED'))
);

COMMENT ON TABLE roles IS 'RBAC 角色表（业务权限通过角色权限关联配置，禁止硬编码普通业务权限）';
COMMENT ON COLUMN roles.is_system IS '是否为系统内置受保护角色';

-- 5. 权限定义表
CREATE TABLE IF NOT EXISTS permissions (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  permission_code VARCHAR(128) NOT NULL UNIQUE,
  permission_name VARCHAR(100) NOT NULL,
  permission_type VARCHAR(20) NOT NULL,
  description TEXT,
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  CONSTRAINT ck_permissions_type CHECK (permission_type IN ('API', 'BUTTON', 'PAGE', 'DATA'))
);

COMMENT ON TABLE permissions IS 'RBAC 权限编码字典表，格式统一为 模块:资源:动作';

-- 6. 用户-角色关联表
CREATE TABLE IF NOT EXISTS user_roles (
  user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  role_id UUID NOT NULL REFERENCES roles(id) ON DELETE RESTRICT,
  assigned_by UUID REFERENCES users(id) ON DELETE SET NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  CONSTRAINT pk_user_roles PRIMARY KEY (user_id, role_id)
);

CREATE INDEX IF NOT EXISTS idx_user_roles_role_id ON user_roles (role_id);

COMMENT ON TABLE user_roles IS '用户与角色多对多关联表';

-- 7. 角色-权限关联表
CREATE TABLE IF NOT EXISTS role_permissions (
  role_id UUID NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
  permission_id UUID NOT NULL REFERENCES permissions(id) ON DELETE RESTRICT,
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  CONSTRAINT pk_role_permissions PRIMARY KEY (role_id, permission_id)
);

CREATE INDEX IF NOT EXISTS idx_role_permissions_permission_id ON role_permissions (permission_id);

COMMENT ON TABLE role_permissions IS '角色与权限多对多关联表';

-- 8. 双端动态菜单表
CREATE TABLE IF NOT EXISTS menus (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  parent_id UUID REFERENCES menus(id) ON DELETE RESTRICT,
  platform VARCHAR(20) NOT NULL,
  menu_code VARCHAR(100) NOT NULL,
  menu_name VARCHAR(100) NOT NULL,
  menu_type VARCHAR(20) NOT NULL,
  route_path VARCHAR(255),
  component_key VARCHAR(100),
  icon VARCHAR(100),
  permission_code VARCHAR(128) REFERENCES permissions(permission_code) ON UPDATE CASCADE ON DELETE SET NULL,
  sort_order INTEGER NOT NULL DEFAULT 0,
  visible BOOLEAN NOT NULL DEFAULT TRUE,
  enabled BOOLEAN NOT NULL DEFAULT TRUE,
  is_tab BOOLEAN NOT NULL DEFAULT FALSE,
  tab_order INTEGER,
  menu_version INTEGER NOT NULL DEFAULT 1,
  meta JSONB NOT NULL DEFAULT '{}'::jsonb,
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  CONSTRAINT uq_menus_platform_code UNIQUE (platform, menu_code),
  CONSTRAINT ck_menus_platform CHECK (platform IN ('ADMIN', 'MINIAPP')),
  CONSTRAINT ck_menus_type CHECK (menu_type IN ('DIRECTORY', 'MENU', 'PAGE', 'ACTION')),
  CONSTRAINT ck_menus_tab_order CHECK (NOT is_tab OR tab_order IS NOT NULL),
  CONSTRAINT ck_menus_version CHECK (menu_version >= 1)
);

CREATE INDEX IF NOT EXISTS idx_menus_platform_order ON menus (platform, enabled, visible, sort_order);
CREATE INDEX IF NOT EXISTS idx_menus_parent_id ON menus (parent_id) WHERE parent_id IS NOT NULL;

COMMENT ON TABLE menus IS 'PC (ADMIN) 与微信小程序 (MINIAPP) 动态菜单表；component_key 仅映射本地静态白名单组件';
COMMENT ON COLUMN menus.menu_version IS '菜单版本号，用于客户端菜单缓存刷新';

-- 9. 角色-菜单可见性关联表
CREATE TABLE IF NOT EXISTS role_menus (
  role_id UUID NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
  menu_id UUID NOT NULL REFERENCES menus(id) ON DELETE CASCADE,
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  CONSTRAINT pk_role_menus PRIMARY KEY (role_id, menu_id)
);

CREATE INDEX IF NOT EXISTS idx_role_menus_menu_id ON role_menus (menu_id);

COMMENT ON TABLE role_menus IS '角色可见菜单表（与 API 权限校验分离）';

-- 10. 角色数据范围表
CREATE TABLE IF NOT EXISTS role_data_scopes (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  role_id UUID NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
  resource_code VARCHAR(100) NOT NULL,
  scope_type VARCHAR(20) NOT NULL,
  scope_config JSONB NOT NULL DEFAULT '{}'::jsonb,
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  CONSTRAINT uq_role_data_scopes_role_resource UNIQUE (role_id, resource_code),
  CONSTRAINT ck_role_data_scopes_type CHECK (scope_type IN ('ALL', 'STORE', 'SELF', 'CUSTOM'))
);

CREATE INDEX IF NOT EXISTS idx_role_data_scopes_resource ON role_data_scopes (resource_code);

COMMENT ON TABLE role_data_scopes IS '角色数据范围表；CUSTOM 未实现时后端必须明确拒绝';

-- 11. 用户数据范围例外表
CREATE TABLE IF NOT EXISTS user_data_scopes (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  resource_code VARCHAR(100) NOT NULL,
  scope_type VARCHAR(20) NOT NULL,
  scope_config JSONB NOT NULL DEFAULT '{}'::jsonb,
  created_by UUID REFERENCES users(id) ON DELETE SET NULL,
  updated_by UUID REFERENCES users(id) ON DELETE SET NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  CONSTRAINT uq_user_data_scopes_user_resource UNIQUE (user_id, resource_code),
  CONSTRAINT ck_user_data_scopes_type CHECK (scope_type IN ('ALL', 'STORE', 'SELF', 'CUSTOM'))
);

CREATE INDEX IF NOT EXISTS idx_user_data_scopes_resource ON user_data_scopes (resource_code);

COMMENT ON TABLE user_data_scopes IS '用户级数据范围例外表，所有变更必须写入 audit_logs';
