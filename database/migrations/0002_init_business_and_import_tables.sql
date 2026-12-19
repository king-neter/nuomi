-- NBS-003 / 0002_init_business_and_import_tables.sql
-- P0 经营数据、审核更正、Excel 导入与操作审计表
-- 设计基线：NBS_详细技术设计说明书_V1.2.md 第 4.6 ~ 4.8 节、第 5 节、第 8 节
-- 红线：未取得原始 Excel 样本前，不得猜测生产字段、退款规则或计算公式

-- 1. Excel 导入批次表（置于 import_rows 之前以满足外键依赖）
CREATE TABLE IF NOT EXISTS import_batches (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  file_name VARCHAR(255) NOT NULL,
  file_hash CHAR(64) NOT NULL,
  import_type VARCHAR(40) NOT NULL,
  import_mode VARCHAR(30) NOT NULL DEFAULT 'INSERT_ONLY',
  source_system VARCHAR(64) NOT NULL,
  store_id UUID NOT NULL REFERENCES stores(id) ON DELETE RESTRICT,
  date_from DATE,
  date_to DATE,
  imported_by UUID REFERENCES users(id) ON DELETE SET NULL,
  total_rows INTEGER NOT NULL DEFAULT 0,
  valid_rows INTEGER NOT NULL DEFAULT 0,
  error_rows INTEGER NOT NULL DEFAULT 0,
  conflict_rows INTEGER NOT NULL DEFAULT 0,
  status VARCHAR(30) NOT NULL DEFAULT 'UPLOADED',
  storage_key VARCHAR(512) NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  confirmed_at TIMESTAMPTZ,
  CONSTRAINT ck_import_batches_mode CHECK (
    import_mode IN ('INSERT_ONLY', 'UPDATE_NON_CONFLICT', 'RECONCILE_ONLY')
  ),
  CONSTRAINT ck_import_batches_status CHECK (
    status IN (
      'UPLOADED',
      'PARSING',
      'VALIDATED',
      'HAS_ERRORS',
      'HAS_CONFLICTS',
      'READY_TO_CONFIRM',
      'CONFIRMED',
      'CANCELLED',
      'FAILED'
    )
  ),
  CONSTRAINT ck_import_batches_counts CHECK (
    total_rows >= 0 AND valid_rows >= 0 AND error_rows >= 0 AND conflict_rows >= 0
  ),
  CONSTRAINT ck_import_batches_date_range CHECK (
    date_to IS NULL OR date_from IS NULL OR date_to >= date_from
  )
);

CREATE INDEX IF NOT EXISTS idx_import_batches_store_created ON import_batches (store_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_import_batches_file_hash ON import_batches (file_hash);
CREATE INDEX IF NOT EXISTS idx_import_batches_status ON import_batches (status);
CREATE INDEX IF NOT EXISTS idx_import_batches_source_status ON import_batches (source_system, status);

COMMENT ON TABLE import_batches IS 'Excel 导入批次表；file_hash (SHA-256) 仅用于重复提示，不替代业务幂等检查';
COMMENT ON COLUMN import_batches.storage_key IS '原文件在受控存储中的引用键，禁止指向公开静态目录';

-- 2. 每日经营主记录表
CREATE TABLE IF NOT EXISTS business_daily (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  store_id UUID NOT NULL REFERENCES stores(id) ON DELETE RESTRICT,
  business_date DATE NOT NULL,
  status VARCHAR(30) NOT NULL DEFAULT 'DRAFT',
  version INTEGER NOT NULL DEFAULT 1,
  created_by UUID REFERENCES users(id) ON DELETE SET NULL,
  submitted_by UUID REFERENCES users(id) ON DELETE SET NULL,
  submitted_at TIMESTAMPTZ,
  approved_by UUID REFERENCES users(id) ON DELETE SET NULL,
  approved_at TIMESTAMPTZ,
  locked_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  CONSTRAINT uq_business_daily_store_date UNIQUE (store_id, business_date),
  CONSTRAINT ck_business_daily_status CHECK (
    status IN ('DRAFT', 'PENDING_REVIEW', 'REJECTED', 'APPROVED', 'LOCKED')
  ),
  CONSTRAINT ck_business_daily_version CHECK (version >= 1)
);

CREATE INDEX IF NOT EXISTS idx_business_daily_status_date ON business_daily (status, business_date DESC);
CREATE INDEX IF NOT EXISTS idx_business_daily_store_status_date ON business_daily (store_id, status, business_date DESC);
CREATE INDEX IF NOT EXISTS idx_business_daily_created_by ON business_daily (created_by) WHERE created_by IS NOT NULL;

COMMENT ON TABLE business_daily IS '每日经营日报主表（每门店每天一份；未来若支持多班次需新增班次实体，不得随意移除唯一约束）';
COMMENT ON COLUMN business_daily.version IS '乐观锁版本号，状态迁移与并发更新必须在事务中校验';

-- 3. Excel 导入暂存行表
CREATE TABLE IF NOT EXISTS import_rows (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  batch_id UUID NOT NULL REFERENCES import_batches(id) ON DELETE CASCADE,
  sheet_name VARCHAR(128) NOT NULL,
  row_number INTEGER NOT NULL,
  raw_data JSONB NOT NULL DEFAULT '{}'::jsonb,
  normalized_data JSONB,
  validation_errors JSONB NOT NULL DEFAULT '[]'::jsonb,
  conflict_data JSONB,
  target_daily_id UUID REFERENCES business_daily(id) ON DELETE SET NULL,
  status VARCHAR(30) NOT NULL DEFAULT 'PENDING',
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  CONSTRAINT uq_import_rows_batch_sheet_row UNIQUE (batch_id, sheet_name, row_number),
  CONSTRAINT ck_import_rows_row_number CHECK (row_number >= 1),
  CONSTRAINT ck_import_rows_status CHECK (
    status IN ('PENDING', 'VALID', 'ERROR', 'CONFLICT', 'CONFIRMED', 'SKIPPED')
  )
);

CREATE INDEX IF NOT EXISTS idx_import_rows_batch_status ON import_rows (batch_id, status);
CREATE INDEX IF NOT EXISTS idx_import_rows_target_daily ON import_rows (target_daily_id) WHERE target_daily_id IS NOT NULL;

COMMENT ON TABLE import_rows IS 'Excel 解析暂存行表；未确认入库前不得污染正式经营表';

-- 4. Excel 字段映射表
CREATE TABLE IF NOT EXISTS import_field_mappings (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  source_system VARCHAR(64) NOT NULL,
  template_code VARCHAR(64) NOT NULL,
  source_field VARCHAR(128) NOT NULL,
  target_field VARCHAR(128) NOT NULL,
  transform_rule JSONB,
  enabled BOOLEAN NOT NULL DEFAULT TRUE,
  version INTEGER NOT NULL DEFAULT 1,
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  CONSTRAINT uq_import_field_mappings_key UNIQUE (source_system, template_code, source_field, version),
  CONSTRAINT ck_import_field_mappings_version CHECK (version >= 1)
);

CREATE INDEX IF NOT EXISTS idx_import_field_mappings_lookup ON import_field_mappings (source_system, template_code, enabled);

COMMENT ON TABLE import_field_mappings IS 'Excel 导入字段映射表；取得真实样本前不得编造生产字段映射（NBS-010）';

-- 5. 每日收入明细表
CREATE TABLE IF NOT EXISTS daily_revenue_items (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  daily_id UUID NOT NULL REFERENCES business_daily(id) ON DELETE RESTRICT,
  category_code VARCHAR(64) NOT NULL,
  category_name_snapshot VARCHAR(128) NOT NULL,
  amount NUMERIC(14,2) NOT NULL,
  source_type VARCHAR(30) NOT NULL,
  source_import_row_id UUID REFERENCES import_rows(id) ON DELETE SET NULL,
  remark TEXT,
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  CONSTRAINT ck_daily_revenue_items_source_type CHECK (
    source_type IN ('MINI_PROGRAM', 'EXCEL_IMPORT', 'ADMIN_WEB', 'SYSTEM_CALCULATION')
  )
);

CREATE INDEX IF NOT EXISTS idx_daily_revenue_items_daily_cat ON daily_revenue_items (daily_id, category_code);
CREATE INDEX IF NOT EXISTS idx_daily_revenue_items_import_row ON daily_revenue_items (source_import_row_id) WHERE source_import_row_id IS NOT NULL;

COMMENT ON TABLE daily_revenue_items IS '每日收入明细表；金额统一 NUMERIC(14,2)，禁止浮点存储。退款/负数口径待取得原始 Excel 后确认';
COMMENT ON COLUMN daily_revenue_items.category_name_snapshot IS '录入当时的收入分类名称快照，避免字典变更影响历史日报';

-- 6. 每日经营原始指标表（仅包含 V1.2 第 4.6 节明确列出的字段）
-- 注意：其余原始字段须取得原始 Excel 样本并确认业务口径后，通过新增迁移文件扩展！
-- 平均时长、客单价、点单率等派生指标由 Rust 后端统一计算，不作为可编辑原始字段入表。
CREATE TABLE IF NOT EXISTS daily_metrics (
  daily_id UUID PRIMARY KEY REFERENCES business_daily(id) ON DELETE RESTRICT,
  online_count INTEGER,
  online_duration NUMERIC(12,2),
  new_members INTEGER,
  order_count INTEGER,
  consumption_amount NUMERIC(14,2),
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  CONSTRAINT ck_daily_metrics_online_count CHECK (online_count IS NULL OR online_count >= 0),
  CONSTRAINT ck_daily_metrics_online_duration CHECK (online_duration IS NULL OR online_duration >= 0),
  CONSTRAINT ck_daily_metrics_new_members CHECK (new_members IS NULL OR new_members >= 0),
  CONSTRAINT ck_daily_metrics_order_count CHECK (order_count IS NULL OR order_count >= 0)
);

COMMENT ON TABLE daily_metrics IS '每日经营原始指标表；其余字段待取得原始 Excel 样本确认后通过后续迁移扩展，禁止猜测字段与公式';
COMMENT ON COLUMN daily_metrics.consumption_amount IS '消费金额（暂不设 >=0 约束，退款与负数处理口径待原始 Excel 确认）';

-- 7. 日报审核流水表
CREATE TABLE IF NOT EXISTS daily_report_reviews (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  daily_id UUID NOT NULL REFERENCES business_daily(id) ON DELETE RESTRICT,
  action VARCHAR(20) NOT NULL,
  reviewer_id UUID REFERENCES users(id) ON DELETE SET NULL,
  review_comment TEXT,
  from_status VARCHAR(30) NOT NULL,
  to_status VARCHAR(30) NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  CONSTRAINT ck_daily_report_reviews_action CHECK (
    action IN ('SUBMIT', 'APPROVE', 'REJECT', 'WITHDRAW', 'LOCK', 'UNLOCK')
  ),
  CONSTRAINT ck_daily_report_reviews_from_status CHECK (
    from_status IN ('DRAFT', 'PENDING_REVIEW', 'REJECTED', 'APPROVED', 'LOCKED')
  ),
  CONSTRAINT ck_daily_report_reviews_to_status CHECK (
    to_status IN ('DRAFT', 'PENDING_REVIEW', 'REJECTED', 'APPROVED', 'LOCKED')
  )
);

CREATE INDEX IF NOT EXISTS idx_daily_report_reviews_daily_created ON daily_report_reviews (daily_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_daily_report_reviews_reviewer ON daily_report_reviews (reviewer_id) WHERE reviewer_id IS NOT NULL;

COMMENT ON TABLE daily_report_reviews IS '日报提交/审核/驳回/撤回/锁定/解锁流水表';

-- 8. 已审核数据更正申请表
CREATE TABLE IF NOT EXISTS report_adjustments (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  daily_id UUID NOT NULL REFERENCES business_daily(id) ON DELETE RESTRICT,
  requested_by UUID REFERENCES users(id) ON DELETE SET NULL,
  approved_by UUID REFERENCES users(id) ON DELETE SET NULL,
  reason TEXT NOT NULL,
  before_data JSONB NOT NULL,
  after_data JSONB NOT NULL,
  status VARCHAR(20) NOT NULL DEFAULT 'PENDING',
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  approved_at TIMESTAMPTZ,
  CONSTRAINT ck_report_adjustments_status CHECK (
    status IN ('PENDING', 'APPROVED', 'REJECTED', 'CANCELLED')
  )
);

CREATE INDEX IF NOT EXISTS idx_report_adjustments_daily_status ON report_adjustments (daily_id, status);
CREATE INDEX IF NOT EXISTS idx_report_adjustments_status_created ON report_adjustments (status, created_at DESC);

COMMENT ON TABLE report_adjustments IS '已审核日报更正申请表；批准前不得变更正式数据，批准后须事务性应用并保留前后快照';

-- 9. 操作审计日志表（只追加）
CREATE TABLE IF NOT EXISTS audit_logs (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  actor_user_id UUID REFERENCES users(id) ON DELETE SET NULL,
  action VARCHAR(100) NOT NULL,
  resource_type VARCHAR(64) NOT NULL,
  resource_id VARCHAR(128),
  request_id VARCHAR(128),
  before_data JSONB,
  after_data JSONB,
  ip_address INET,
  user_agent TEXT,
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_audit_logs_resource ON audit_logs (resource_type, resource_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_audit_logs_actor ON audit_logs (actor_user_id, created_at DESC) WHERE actor_user_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_audit_logs_request_id ON audit_logs (request_id) WHERE request_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_audit_logs_created_at ON audit_logs (created_at DESC);

COMMENT ON TABLE audit_logs IS '操作审计表：只追加（append-only），严禁普通业务账号 UPDATE/DELETE；禁止记录密码、Token、AppSecret 或密钥';
