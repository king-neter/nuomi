-- =============================================================================
-- NBS 2026-02 真实核验样本数据（幂等）
-- 来源: 用户提供的《糯米电竞（乐活街店）店营业数据报表》截图
-- 说明: 仅写入已完成逐笔算术核验的 4 天代表性样本（含负数现金 -59.00 与待审核单），
--       其余日期请在取得原 .xlsx 文件后通过导入功能批量校准入库。
-- =============================================================================

DO $$
DECLARE
  v_store_id UUID;
  v_admin_id UUID;
  v_daily_id UUID;
BEGIN
  SELECT id INTO v_store_id FROM stores WHERE store_code = 'STORE_MAIN' LIMIT 1;
  SELECT id INTO v_admin_id FROM users WHERE username = 'admin' LIMIT 1;

  IF v_store_id IS NULL THEN
    RAISE NOTICE 'STORE_MAIN not found, skipping sample seed';
    RETURN;
  END IF;

  -- 1) 2026-02-01（截图第 1 行，已审核 APPROVED）
  INSERT INTO business_daily (
    store_id, business_date, status, version, source_type, remark,
    created_by, submitted_by, submitted_at, approved_by, approved_at
  )
  VALUES (
    v_store_id, DATE '2026-02-01', 'APPROVED', 2, 'EXCEL_IMPORT',
    '2026-02 报表截图第 1 行核验样本（逐项勾稽一致）',
    v_admin_id, v_admin_id, TIMESTAMPTZ '2026-02-02 09:00:00+08',
    v_admin_id, TIMESTAMPTZ '2026-02-02 10:00:00+08'
  )
  ON CONFLICT (store_id, business_date) DO NOTHING
  RETURNING id INTO v_daily_id;

  IF v_daily_id IS NOT NULL THEN
    INSERT INTO daily_metrics (
      daily_id, net_fee_third_party, net_fee_cash, meituan_amount, douyin_amount,
      noodle_sausage_tissue, snacks, fridge_drinks, homemade_goods,
      errand_cigarette_betelnut, rice_noodles, tea_water, prize_parking_voucher,
      voucher_gift_amount, third_party_total, boss_reward, recharge_gift,
      consumption_amount, online_count, online_duration, drink_cups, new_members
    ) VALUES (
      v_daily_id, 1818.00, 630.00, 434.22, 129.55,
      244.50, 171.00, 416.00, 8.00,
      350.00, 0.00, 194.00, 5.00,
      8.00, 3186.00, 0.00, 3879.94,
      5625.00, 113, 544.35, 1, 20
    ) ON CONFLICT (daily_id) DO NOTHING;

    INSERT INTO daily_report_reviews (daily_id, action, reviewer_id, review_comment, from_status, to_status)
    VALUES (v_daily_id, 'APPROVE', v_admin_id, '初始化核验样本导入通过', 'PENDING_REVIEW', 'APPROVED');
  END IF;

  -- 2) 2026-02-02（截图第 2 行，待审核 PENDING_REVIEW，供审核工作台实测）
  v_daily_id := NULL;
  INSERT INTO business_daily (
    store_id, business_date, status, version, source_type, remark,
    created_by, submitted_by, submitted_at
  )
  VALUES (
    v_store_id, DATE '2026-02-02', 'PENDING_REVIEW', 1, 'MINI_PROGRAM',
    '2026-02 报表截图第 2 行核验样本（待店长审核）',
    v_admin_id, v_admin_id, TIMESTAMPTZ '2026-02-03 09:30:00+08'
  )
  ON CONFLICT (store_id, business_date) DO NOTHING
  RETURNING id INTO v_daily_id;

  IF v_daily_id IS NOT NULL THEN
    INSERT INTO daily_metrics (
      daily_id, net_fee_third_party, net_fee_cash, meituan_amount, douyin_amount,
      noodle_sausage_tissue, snacks, fridge_drinks, homemade_goods,
      errand_cigarette_betelnut, rice_noodles, tea_water, prize_parking_voucher,
      voucher_gift_amount, third_party_total, boss_reward, recharge_gift,
      consumption_amount, online_count, online_duration, drink_cups, new_members
    ) VALUES (
      v_daily_id, 3148.00, 200.00, 720.94, 259.10,
      164.00, 136.00, 447.00, 16.00,
      445.00, 0.00, 202.00, 32.00,
      16.00, 4572.50, 0.00, 6116.17,
      7525.64, 154, 741.80, 2, 34
    ) ON CONFLICT (daily_id) DO NOTHING;

    INSERT INTO daily_report_reviews (daily_id, action, reviewer_id, review_comment, from_status, to_status)
    VALUES (v_daily_id, 'SUBMIT', v_admin_id, '提交待审核', 'DRAFT', 'PENDING_REVIEW');
  END IF;

  -- 3) 2026-02-20（截图第 18 行含负数网费现金 -59.00，已审核 APPROVED）
  v_daily_id := NULL;
  INSERT INTO business_daily (
    store_id, business_date, status, version, source_type, remark,
    created_by, submitted_by, submitted_at, approved_by, approved_at
  )
  VALUES (
    v_store_id, DATE '2026-02-20', 'APPROVED', 2, 'EXCEL_IMPORT',
    '2026-02 报表截图第 18 行核验样本（含负数网费现金 -59.00）',
    v_admin_id, v_admin_id, TIMESTAMPTZ '2026-02-21 09:00:00+08',
    v_admin_id, TIMESTAMPTZ '2026-02-21 10:00:00+08'
  )
  ON CONFLICT (store_id, business_date) DO NOTHING
  RETURNING id INTO v_daily_id;

  IF v_daily_id IS NOT NULL THEN
    INSERT INTO daily_metrics (
      daily_id, net_fee_third_party, net_fee_cash, meituan_amount, douyin_amount,
      noodle_sausage_tissue, snacks, fridge_drinks, homemade_goods,
      errand_cigarette_betelnut, rice_noodles, tea_water, prize_parking_voucher,
      voucher_gift_amount, third_party_total, boss_reward, recharge_gift,
      consumption_amount, online_count, online_duration, drink_cups, new_members
    ) VALUES (
      v_daily_id, 3350.00, -59.00, 802.13, 314.15,
      74.50, 154.50, 587.00, 8.00,
      322.00, 246.00, 180.00, 65.20,
      199.00, 4920.70, 0.00, 6460.98,
      10079.32, 217, 972.38, 1, 30
    ) ON CONFLICT (daily_id) DO NOTHING;

    INSERT INTO daily_report_reviews (daily_id, action, reviewer_id, review_comment, from_status, to_status)
    VALUES (v_daily_id, 'APPROVE', v_admin_id, '含负数现金原样保留，勾稽校验通过', 'PENDING_REVIEW', 'APPROVED');
  END IF;

  -- 4) 2026-02-28（截图末行 2月28日，已审核 APPROVED）
  v_daily_id := NULL;
  INSERT INTO business_daily (
    store_id, business_date, status, version, source_type, remark,
    created_by, submitted_by, submitted_at, approved_by, approved_at
  )
  VALUES (
    v_store_id, DATE '2026-02-28', 'APPROVED', 2, 'EXCEL_IMPORT',
    '2026-02 报表截图末行（2月28日）核验样本',
    v_admin_id, v_admin_id, TIMESTAMPTZ '2026-03-01 09:00:00+08',
    v_admin_id, TIMESTAMPTZ '2026-03-01 10:00:00+08'
  )
  ON CONFLICT (store_id, business_date) DO NOTHING
  RETURNING id INTO v_daily_id;

  IF v_daily_id IS NOT NULL THEN
    INSERT INTO daily_metrics (
      daily_id, net_fee_third_party, net_fee_cash, meituan_amount, douyin_amount,
      noodle_sausage_tissue, snacks, fridge_drinks, homemade_goods,
      errand_cigarette_betelnut, rice_noodles, tea_water, prize_parking_voucher,
      voucher_gift_amount, third_party_total, boss_reward, recharge_gift,
      consumption_amount, online_count, online_duration, drink_cups, new_members
    ) VALUES (
      v_daily_id, 6189.00, 269.00, 791.80, 258.63,
      43.50, 92.00, 712.00, 8.00,
      590.00, 181.00, 214.00, 25.00,
      538.00, 7987.50, 0.00, 8275.81,
      11824.33, 252, 1135.08, 1, 29
    ) ON CONFLICT (daily_id) DO NOTHING;

    INSERT INTO daily_report_reviews (daily_id, action, reviewer_id, review_comment, from_status, to_status)
    VALUES (v_daily_id, 'APPROVE', v_admin_id, '初始化 2月28日核验样本通过', 'PENDING_REVIEW', 'APPROVED');
  END IF;
END $$;
