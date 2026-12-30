-- =============================================================================
-- 0013: 阶段 1 —— 对齐新门店营业报表模板（合肥高铁西站店 · 87座）
-- 说明：
--   1. 按用户确认，不保留旧「乐活街店（75座）」日报字段及历史测试数据；
--   2. 扩展 stores 配置参数（每日营业小时、电表倍率、电价、OTA默认佣金率）；
--   3. 更新 STORE_MAIN 为「糯米电竞合肥高铁西站店」（87座）；
--   4. 重构 daily_metrics 字段：
--      - rice_noodles -> fried_rice_bowls（炸食盖浇饭）
--      - tea_water -> water_bar_tea（水吧（含茶叶））
--      - prize_parking_voucher -> goods_prize（商品兑奖）
--      - 新增 ice_cream（雪糕）、goods_voucher_deduction（商品卡券抵扣，允许负数）、custom_peripherals（自选外设）
--   5. 更新金额非负约束（使用真实列名 consumption_amount），仅 net_fee_cash 与 goods_voucher_deduction 允许负数。
-- =============================================================================

-- 1. 扩展 stores 门店基础经营参数
ALTER TABLE stores
  ADD COLUMN IF NOT EXISTS daily_open_hours SMALLINT NOT NULL DEFAULT 24,
  ADD COLUMN IF NOT EXISTS meter_multiplier NUMERIC(10,2) NOT NULL DEFAULT 40.00,
  ADD COLUMN IF NOT EXISTS electricity_unit_price NUMERIC(10,4) NOT NULL DEFAULT 1.0000,
  ADD COLUMN IF NOT EXISTS ota_commission_rate NUMERIC(6,4) NOT NULL DEFAULT 0.0700;

DO $$
BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'ck_stores_open_hours') THEN
    ALTER TABLE stores ADD CONSTRAINT ck_stores_open_hours CHECK (daily_open_hours > 0 AND daily_open_hours <= 24);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'ck_stores_meter_multiplier') THEN
    ALTER TABLE stores ADD CONSTRAINT ck_stores_meter_multiplier CHECK (meter_multiplier > 0);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'ck_stores_electricity_unit_price') THEN
    ALTER TABLE stores ADD CONSTRAINT ck_stores_electricity_unit_price CHECK (electricity_unit_price >= 0);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'ck_stores_ota_commission_rate') THEN
    ALTER TABLE stores ADD CONSTRAINT ck_stores_ota_commission_rate CHECK (ota_commission_rate >= 0 AND ota_commission_rate < 1);
  END IF;
END $$;

-- 2. 清理旧日报测试数据（保留用户、角色、菜单、字典、流程定义）
TRUNCATE TABLE
  workflow_tasks,
  workflow_instances,
  report_adjustments,
  daily_report_reviews,
  daily_metrics,
  business_daily
CASCADE;

-- 3. 更新主门店为新模板门店：糯米电竞合肥高铁西站店（87座）
UPDATE stores
SET store_name = '糯米电竞合肥高铁西站店',
    seat_count = 87,
    daily_open_hours = 24,
    meter_multiplier = 40.00,
    electricity_unit_price = 1.0000,
    ota_commission_rate = 0.0700,
    updated_at = NOW()
WHERE store_code = 'STORE_MAIN';

-- 4. 重构 daily_metrics 列结构以对齐新模板
DO $$
BEGIN
  IF EXISTS (
    SELECT 1 FROM information_schema.columns
    WHERE table_schema = 'public' AND table_name = 'daily_metrics' AND column_name = 'rice_noodles'
  ) THEN
    ALTER TABLE daily_metrics RENAME COLUMN rice_noodles TO fried_rice_bowls;
  END IF;
  IF EXISTS (
    SELECT 1 FROM information_schema.columns
    WHERE table_schema = 'public' AND table_name = 'daily_metrics' AND column_name = 'tea_water'
  ) THEN
    ALTER TABLE daily_metrics RENAME COLUMN tea_water TO water_bar_tea;
  END IF;
  IF EXISTS (
    SELECT 1 FROM information_schema.columns
    WHERE table_schema = 'public' AND table_name = 'daily_metrics' AND column_name = 'prize_parking_voucher'
  ) THEN
    ALTER TABLE daily_metrics RENAME COLUMN prize_parking_voucher TO goods_prize;
  END IF;
END $$;

ALTER TABLE daily_metrics
  ADD COLUMN IF NOT EXISTS ice_cream NUMERIC(14,2) NOT NULL DEFAULT 0,
  ADD COLUMN IF NOT EXISTS goods_voucher_deduction NUMERIC(14,2) NOT NULL DEFAULT 0,
  ADD COLUMN IF NOT EXISTS custom_peripherals NUMERIC(14,2) NOT NULL DEFAULT 0;

UPDATE daily_metrics SET consumption_amount = 0 WHERE consumption_amount IS NULL;
ALTER TABLE daily_metrics
  ALTER COLUMN consumption_amount SET DEFAULT 0,
  ALTER COLUMN consumption_amount SET NOT NULL;

-- 5. 重建金额非负约束（仅 net_fee_cash 与 goods_voucher_deduction 允许负数）
ALTER TABLE daily_metrics DROP CONSTRAINT IF EXISTS ck_daily_metrics_amounts_nonnegative;
ALTER TABLE daily_metrics
  ADD CONSTRAINT ck_daily_metrics_amounts_nonnegative CHECK (
    net_fee_third_party >= 0
    AND meituan_amount >= 0
    AND douyin_amount >= 0
    AND noodle_sausage_tissue >= 0
    AND snacks >= 0
    AND fridge_drinks >= 0
    AND homemade_goods >= 0
    AND fried_rice_bowls >= 0
    AND ice_cream >= 0
    AND errand_cigarette_betelnut >= 0
    AND water_bar_tea >= 0
    AND goods_prize >= 0
    AND custom_peripherals >= 0
    AND voucher_gift_amount >= 0
    AND third_party_total >= 0
    AND boss_reward >= 0
    AND recharge_gift >= 0
    AND consumption_amount >= 0
    AND (electricity_usage IS NULL OR electricity_usage >= 0)
  );

COMMENT ON COLUMN daily_metrics.fried_rice_bowls IS '炸食盖浇饭（原 rice_noodles）';
COMMENT ON COLUMN daily_metrics.ice_cream IS '雪糕';
COMMENT ON COLUMN daily_metrics.water_bar_tea IS '水吧（含茶叶，原 tea_water）';
COMMENT ON COLUMN daily_metrics.goods_prize IS '商品兑奖（原 prize_parking_voucher）';
COMMENT ON COLUMN daily_metrics.goods_voucher_deduction IS '商品卡券抵扣（允许负数，如 -170.30）';
COMMENT ON COLUMN daily_metrics.custom_peripherals IS '自选外设';
COMMENT ON CONSTRAINT ck_daily_metrics_amounts_nonnegative ON daily_metrics IS
  '金额非负约束：仅网费收入现金（net_fee_cash）与商品卡券抵扣（goods_voucher_deduction）允许负数';
