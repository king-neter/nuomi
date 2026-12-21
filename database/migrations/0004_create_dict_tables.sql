-- =============================================================================
-- NBS 数据字典表（dict_types / dict_items）
-- 用于统一维护系统键值字典（例如 yes_no：是=1 / 否=0、状态枚举等）。
-- =============================================================================

CREATE TABLE IF NOT EXISTS dict_types (
  id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  dict_code   VARCHAR(64) NOT NULL,
  dict_name   VARCHAR(100) NOT NULL,
  status      VARCHAR(16) NOT NULL DEFAULT 'ACTIVE',
  description TEXT,
  is_system   BOOLEAN NOT NULL DEFAULT FALSE,
  created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  CONSTRAINT uq_dict_types_code UNIQUE (dict_code),
  CONSTRAINT ck_dict_types_status CHECK (status IN ('ACTIVE', 'DISABLED'))
);

CREATE TABLE IF NOT EXISTS dict_items (
  id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  dict_type_id UUID NOT NULL REFERENCES dict_types(id) ON DELETE CASCADE,
  item_label   VARCHAR(100) NOT NULL,
  item_value   VARCHAR(64) NOT NULL,
  sort_order   INT NOT NULL DEFAULT 0,
  tag_color    VARCHAR(32),
  is_default   BOOLEAN NOT NULL DEFAULT FALSE,
  status       VARCHAR(16) NOT NULL DEFAULT 'ACTIVE',
  remark       TEXT,
  created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  updated_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  CONSTRAINT uq_dict_items_type_value UNIQUE (dict_type_id, item_value),
  CONSTRAINT ck_dict_items_status CHECK (status IN ('ACTIVE', 'DISABLED'))
);

CREATE INDEX IF NOT EXISTS idx_dict_items_type_sort ON dict_items (dict_type_id, sort_order, created_at);
