-- =============================================================================
-- 0012: 收紧 daily_metrics 金额字段非负约束（第二道防线）
-- 背景：非负规则此前仅由前端校验，绕过 UI 直接调 API 可写入负数金额。
-- 规则（与 backend/crates/business/src/domain.rs validate_raw_input 保持一致）：
--   1. 仅「网费收入现金」（net_fee_cash）允许负数/零/正数，按用户输入原样保存；
--   2. 其余 16 个金额字段（NUMERIC(14,2)）一律 >= 0；
--   3. 用电量（electricity_usage，NUMERIC(12,2)）可为空，非空时 >= 0；
--   4. online_count / online_duration / drink_cups 已有 >= 0 约束（0002 / 0003）。
-- =============================================================================

DO $$
BEGIN
  IF NOT EXISTS (
    SELECT 1 FROM pg_constraint WHERE conname = 'ck_daily_metrics_amounts_nonnegative'
  ) THEN
    ALTER TABLE daily_metrics
      ADD CONSTRAINT ck_daily_metrics_amounts_nonnegative CHECK (
        net_fee_third_party >= 0
        AND meituan_amount >= 0
        AND douyin_amount >= 0
        AND noodle_sausage_tissue >= 0
        AND snacks >= 0
        AND fridge_drinks >= 0
        AND homemade_goods >= 0
        AND errand_cigarette_betelnut >= 0
        AND rice_noodles >= 0
        AND tea_water >= 0
        AND prize_parking_voucher >= 0
        AND voucher_gift_amount >= 0
        AND third_party_total >= 0
        AND boss_reward >= 0
        AND recharge_gift >= 0
        AND net_fee_consumption >= 0
        AND (electricity_usage IS NULL OR electricity_usage >= 0)
      );
  END IF;
END $$;

COMMENT ON CONSTRAINT ck_daily_metrics_amounts_nonnegative ON daily_metrics IS
  '金额非负约束：仅网费收入现金（net_fee_cash）允许负数，其余金额字段与用电量（非空时）一律 >= 0';
