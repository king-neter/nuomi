-- =============================================================================
-- NBS 轻量级数据库驱动审批流表（workflow_*）
-- 支持可配置多级节点、版本快照、待办/已办任务与防自审留痕。
-- =============================================================================

-- 1. 流程定义表
CREATE TABLE IF NOT EXISTS workflow_definitions (
  id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  flow_code    VARCHAR(64) NOT NULL,
  flow_name    VARCHAR(100) NOT NULL,
  biz_type     VARCHAR(64) NOT NULL,
  version      INT NOT NULL DEFAULT 1,
  status       VARCHAR(16) NOT NULL DEFAULT 'ACTIVE',
  description  TEXT,
  created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  updated_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  CONSTRAINT uq_workflow_definitions_code_version UNIQUE (flow_code, version),
  CONSTRAINT ck_workflow_definitions_version CHECK (version >= 1),
  CONSTRAINT ck_workflow_definitions_status CHECK (status IN ('ACTIVE', 'DISABLED')),
  CONSTRAINT ck_workflow_definitions_biz_type CHECK (biz_type IN ('BUSINESS_DAILY', 'REPORT_ADJUSTMENT'))
);

CREATE INDEX IF NOT EXISTS idx_workflow_definitions_biz_status
  ON workflow_definitions (biz_type, status, version DESC);

COMMENT ON TABLE workflow_definitions IS '审批流定义表；修改节点配置会生成新版本，不影响在途实例';

-- 2. 审批节点表
CREATE TABLE IF NOT EXISTS workflow_nodes (
  id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  definition_id  UUID NOT NULL REFERENCES workflow_definitions(id) ON DELETE CASCADE,
  node_order     INT NOT NULL,
  node_name      VARCHAR(100) NOT NULL,
  approver_type  VARCHAR(24) NOT NULL,
  approver_ref   VARCHAR(64) NOT NULL,
  approval_mode  VARCHAR(16) NOT NULL DEFAULT 'ANY',
  scope_mode     VARCHAR(16) NOT NULL DEFAULT 'STORE',
  created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  updated_at     TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  CONSTRAINT uq_workflow_nodes_def_order UNIQUE (definition_id, node_order),
  CONSTRAINT ck_workflow_nodes_order CHECK (node_order >= 1),
  CONSTRAINT ck_workflow_nodes_approver_type CHECK (approver_type IN ('ROLE', 'USER')),
  CONSTRAINT ck_workflow_nodes_approval_mode CHECK (approval_mode IN ('ANY', 'ALL')),
  CONSTRAINT ck_workflow_nodes_scope_mode CHECK (scope_mode IN ('STORE', 'ALL'))
);

CREATE INDEX IF NOT EXISTS idx_workflow_nodes_def_order
  ON workflow_nodes (definition_id, node_order);

COMMENT ON TABLE workflow_nodes IS '审批流有序节点表；approver_type=ROLE 时 approver_ref 为角色编码，USER 时为用户 UUID';

-- 3. 流程实例表
CREATE TABLE IF NOT EXISTS workflow_instances (
  id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  definition_id       UUID NOT NULL REFERENCES workflow_definitions(id) ON DELETE RESTRICT,
  definition_version  INT NOT NULL,
  biz_type            VARCHAR(64) NOT NULL,
  biz_id              UUID NOT NULL,
  store_id            UUID REFERENCES stores(id) ON DELETE SET NULL,
  submitted_by        UUID REFERENCES users(id) ON DELETE SET NULL,
  current_node_order  INT NOT NULL DEFAULT 1,
  status              VARCHAR(24) NOT NULL DEFAULT 'RUNNING',
  version             INT NOT NULL DEFAULT 1,
  started_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  finished_at         TIMESTAMPTZ,
  updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  CONSTRAINT ck_workflow_instances_status CHECK (status IN ('RUNNING', 'APPROVED', 'REJECTED', 'WITHDRAWN')),
  CONSTRAINT ck_workflow_instances_biz_type CHECK (biz_type IN ('BUSINESS_DAILY', 'REPORT_ADJUSTMENT')),
  CONSTRAINT ck_workflow_instances_version CHECK (version >= 1)
);

CREATE UNIQUE INDEX IF NOT EXISTS uq_workflow_instances_running_biz
  ON workflow_instances (biz_type, biz_id)
  WHERE status = 'RUNNING';

CREATE INDEX IF NOT EXISTS idx_workflow_instances_biz
  ON workflow_instances (biz_type, biz_id, started_at DESC);

CREATE INDEX IF NOT EXISTS idx_workflow_instances_status_store
  ON workflow_instances (status, store_id, started_at DESC);

COMMENT ON TABLE workflow_instances IS '审批流实例表；同一业务单据同时最多允许 1 个 RUNNING 实例';

-- 4. 审批任务表（待办 / 已办）
CREATE TABLE IF NOT EXISTS workflow_tasks (
  id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  instance_id         UUID NOT NULL REFERENCES workflow_instances(id) ON DELETE CASCADE,
  node_id             UUID NOT NULL REFERENCES workflow_nodes(id) ON DELETE RESTRICT,
  node_order          INT NOT NULL,
  node_name_snapshot  VARCHAR(100) NOT NULL,
  approver_type       VARCHAR(24) NOT NULL,
  approver_ref        VARCHAR(64) NOT NULL,
  scope_mode          VARCHAR(16) NOT NULL,
  assignee_user_id    UUID REFERENCES users(id) ON DELETE SET NULL,
  status              VARCHAR(16) NOT NULL DEFAULT 'PENDING',
  comment             TEXT,
  created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  handled_at          TIMESTAMPTZ,
  CONSTRAINT ck_workflow_tasks_approver_type CHECK (approver_type IN ('ROLE', 'USER')),
  CONSTRAINT ck_workflow_tasks_scope_mode CHECK (scope_mode IN ('STORE', 'ALL')),
  CONSTRAINT ck_workflow_tasks_status CHECK (status IN ('PENDING', 'APPROVED', 'REJECTED', 'CANCELLED'))
);

CREATE INDEX IF NOT EXISTS idx_workflow_tasks_pending_lookup
  ON workflow_tasks (status, approver_type, approver_ref, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_workflow_tasks_instance_node
  ON workflow_tasks (instance_id, node_order, created_at);

CREATE INDEX IF NOT EXISTS idx_workflow_tasks_assignee_done
  ON workflow_tasks (assignee_user_id, handled_at DESC)
  WHERE assignee_user_id IS NOT NULL;

COMMENT ON TABLE workflow_tasks IS '审批流任务表；记录节点待办与实际处理人/意见轨迹';
