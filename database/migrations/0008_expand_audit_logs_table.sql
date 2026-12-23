-- =============================================================================
-- NBS 全链路接口审计日志扩展迁移
-- 目标：支撑小程序与管理平台每次功能接口调用的完整留痕
-- 涵盖：端类型、操作人快照/角色、请求方法/路径/查询串/脱敏入参、
--       响应状态码/脱敏出参/耗时、客户端 IP（改 VARCHAR 兼容 SeaORM）、设备信息、UA。
-- =============================================================================

-- 1. ip_address 由 INET 转为 VARCHAR(64)，便于 ORM 直接读写 IPv4/IPv6（保留既有值）
ALTER TABLE audit_logs
  ALTER COLUMN ip_address TYPE VARCHAR(64) USING host(ip_address);

-- 2. 新增全链路接口审计字段（均为可空，完全兼容历史记录）
ALTER TABLE audit_logs
  ADD COLUMN IF NOT EXISTS client_type     VARCHAR(24),
  ADD COLUMN IF NOT EXISTS actor_username  VARCHAR(100),
  ADD COLUMN IF NOT EXISTS actor_role      VARCHAR(255),
  ADD COLUMN IF NOT EXISTS http_method     VARCHAR(10),
  ADD COLUMN IF NOT EXISTS request_path    VARCHAR(255),
  ADD COLUMN IF NOT EXISTS request_query   TEXT,
  ADD COLUMN IF NOT EXISTS request_params  JSONB,
  ADD COLUMN IF NOT EXISTS response_status INT,
  ADD COLUMN IF NOT EXISTS response_body   JSONB,
  ADD COLUMN IF NOT EXISTS latency_ms      BIGINT,
  ADD COLUMN IF NOT EXISTS device_info     JSONB;

-- 3. 索引：端类型、请求路径、状态码、时间范围查询
CREATE INDEX IF NOT EXISTS idx_audit_logs_client_created
  ON audit_logs (client_type, created_at DESC)
  WHERE client_type IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_audit_logs_path_created
  ON audit_logs (request_path, created_at DESC)
  WHERE request_path IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_audit_logs_status_created
  ON audit_logs (response_status, created_at DESC)
  WHERE response_status IS NOT NULL;

-- 4. 字段注释
COMMENT ON COLUMN audit_logs.client_type IS '客户端来源：ADMIN_WEB / MINIAPP / UNKNOWN';
COMMENT ON COLUMN audit_logs.actor_username IS '操作人用户名快照（兼容未登录失败与用户后续改名）';
COMMENT ON COLUMN audit_logs.actor_role IS '操作人角色编码快照（逗号分隔）';
COMMENT ON COLUMN audit_logs.http_method IS 'HTTP 请求方法（GET/POST/PUT/DELETE 等）';
COMMENT ON COLUMN audit_logs.request_path IS '请求路径（如 /api/v1/business/dailies）';
COMMENT ON COLUMN audit_logs.request_query IS 'URL 查询字符串';
COMMENT ON COLUMN audit_logs.request_params IS '脱敏后的请求入参 JSON';
COMMENT ON COLUMN audit_logs.response_status IS 'HTTP 响应状态码';
COMMENT ON COLUMN audit_logs.response_body IS '脱敏后的响应出参 JSON（超长截断）';
COMMENT ON COLUMN audit_logs.latency_ms IS '接口处理耗时（毫秒）';
COMMENT ON COLUMN audit_logs.ip_address IS '客户端 IP 地址（IPv4/IPv6）';
COMMENT ON COLUMN audit_logs.user_agent IS 'HTTP User-Agent 原始头';
COMMENT ON COLUMN audit_logs.device_info IS '客户端上报的结构化设备信息 JSON';
