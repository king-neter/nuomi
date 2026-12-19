-- =============================================================================
-- NBS 0003: 扩展乐活街店营业日报真实字段与门店电脑台数
-- 依据: docs/excel/NBS-010_字段与公式草案_乐活街店.md（2026-02 真实报表）
-- 说明: 所有原始字段均允许按用户输入保存；网费收入现金允许负数/零/正数；
--       正式计算字段（网费线下收入、总营收、现金应存、上座率、机效等）由 Rust 后端 Decimal 统一计算。
-- =============================================================================

ALTER TABLE stores
  ADD COLUMN IF NOT EXISTS seat_count INTEGER NOT NULL DEFAULT 75
    CHECK (seat_count > 0);

UPDATE stores
SET store_name = '糯米电竞（乐活街店）',
    seat_count = 75,
    updated_at = NOW()
WHERE store_code = 'STORE_MAIN';

-- 扩展 business_daily 来源类型与备注
ALTER TABLE business_daily
  ADD COLUMN IF NOT EXISTS source_type VARCHAR(32) NOT NULL DEFAULT 'MINI_PROGRAM'
    CHECK (source_type IN ('MINI_PROGRAM', 'EXCEL_IMPORT', 'ADMIN_WEB', 'SYSTEM_CALCULATION')),
  ADD COLUMN IF NOT EXISTS remark TEXT;

-- 扩展 daily_metrics 覆盖全部 22 项用户输入原始字段
ALTER TABLE daily_metrics
  ADD COLUMN IF NOT EXISTS net_fee_third_party NUMERIC(14,2) NOT NULL DEFAULT 0,
  ADD COLUMN IF NOT EXISTS net_fee_cash NUMERIC(14,2) NOT NULL DEFAULT 0,
  ADD COLUMN IF NOT EXISTS meituan_amount NUMERIC(14,2) NOT NULL DEFAULT 0,
  ADD COLUMN IF NOT EXISTS douyin_amount NUMERIC(14,2) NOT NULL DEFAULT 0,
  ADD COLUMN IF NOT EXISTS noodle_sausage_tissue NUMERIC(14,2) NOT NULL DEFAULT 0,
  ADD COLUMN IF NOT EXISTS snacks NUMERIC(14,2) NOT NULL DEFAULT 0,
  ADD COLUMN IF NOT EXISTS fridge_drinks NUMERIC(14,2) NOT NULL DEFAULT 0,
  ADD COLUMN IF NOT EXISTS homemade_goods NUMERIC(14,2) NOT NULL DEFAULT 0,
  ADD COLUMN IF NOT EXISTS errand_cigarette_betelnut NUMERIC(14,2) NOT NULL DEFAULT 0,
  ADD COLUMN IF NOT EXISTS rice_noodles NUMERIC(14,2) NOT NULL DEFAULT 0,
  ADD COLUMN IF NOT EXISTS tea_water NUMERIC(14,2) NOT NULL DEFAULT 0,
  ADD COLUMN IF NOT EXISTS prize_parking_voucher NUMERIC(14,2) NOT NULL DEFAULT 0,
  ADD COLUMN IF NOT EXISTS voucher_gift_amount NUMERIC(14,2) NOT NULL DEFAULT 0,
  ADD COLUMN IF NOT EXISTS third_party_total NUMERIC(14,2) NOT NULL DEFAULT 0,
  ADD COLUMN IF NOT EXISTS boss_reward NUMERIC(14,2) NOT NULL DEFAULT 0,
  ADD COLUMN IF NOT EXISTS recharge_gift NUMERIC(14,2) NOT NULL DEFAULT 0,
  ADD COLUMN IF NOT EXISTS drink_cups INTEGER NOT NULL DEFAULT 0 CHECK (drink_cups >= 0),
  ADD COLUMN IF NOT EXISTS electricity_usage NUMERIC(12,2);

COMMENT ON COLUMN daily_metrics.net_fee_cash IS '网费收入现金：按用户输入原样保存（允许负数）';
COMMENT ON COLUMN daily_metrics.consumption_amount IS '网费消耗（计费系统消耗额）';
COMMENT ON COLUMN stores.seat_count IS '门店电脑台数（用于计算上座率与机效，乐活街店当前 75）';
