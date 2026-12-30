import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  approveDailyRecord,
  createDailyRecord,
  fetchBusinessOverview,
  fetchDailyDetail,
  fetchDailyList,
  fetchMonthlyReport,
  fetchStores,
  rejectDailyRecord,
  submitDailyRecord,
  updateDailyRecord,
  withdrawDailyRecord,
} from '@/api/business';
import {
  buildRawInputPayload,
  createEmptyRawInputForm,
  formatMoney,
  formatMonthLabel,
  formatPercent,
  getStatusMeta,
  isNegativeDecimal,
  shiftMonth,
} from './business';

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe('business formatting helpers', () => {
  it('正确格式化金额并保留负号与千分位', () => {
    expect(formatMoney('4400.27')).toBe('¥4,400.27');
    expect(formatMoney('-59.00')).toBe('-¥59.00');
    expect(formatMoney('-0.00')).toBe('¥0.00');
    expect(formatMoney('0')).toBe('¥0.00');
    expect(formatMoney('190592.59', { withSymbol: false })).toBe('190,592.59');
    expect(formatMoney(null)).toBe('--');
  });

  it('纯字符串移位格式化比率，避免浮点误差', () => {
    expect(formatPercent('0.0088')).toBe('0.88%');
    expect(formatPercent('0.6306')).toBe('63.06%');
    expect(formatPercent('1.0000')).toBe('100.00%');
    expect(formatPercent('0')).toBe('0.00%');
    expect(formatPercent('12.5%')).toBe('12.5%');
    expect(formatPercent(null)).toBe('--');
  });

  it('准确识别负数十进制字符串', () => {
    expect(isNegativeDecimal('-59.00')).toBe(true);
    expect(isNegativeDecimal('-0.01')).toBe(true);
    expect(isNegativeDecimal('-0.00')).toBe(false);
    expect(isNegativeDecimal('0.00')).toBe(false);
    expect(isNegativeDecimal('630.00')).toBe(false);
    expect(isNegativeDecimal(null)).toBe(false);
  });

  it('月份加减与展示文本正确', () => {
    expect(shiftMonth('2026-02', -1)).toBe('2026-01');
    expect(shiftMonth('2026-01', -1)).toBe('2025-12');
    expect(shiftMonth('2026-12', 1)).toBe('2027-01');
    expect(formatMonthLabel('2026-02')).toBe('2026年2月');
    expect(getStatusMeta('PENDING_REVIEW').label).toBe('待审核');
  });
});

describe('buildRawInputPayload', () => {
  it('允许 netFeeCash 输入负数并原样提交，选填用电量留空为 null', () => {
    const form = createEmptyRawInputForm();
    form.netFeeThirdParty = '3350';
    form.netFeeCash = '-59.00';
    form.goodsVoucherDeduction = '-170.30';
    form.onlineCount = '217';
    form.onlineDuration = '972.38';
    form.electricityUsage = '';

    const result = buildRawInputPayload(form);
    expect(result.ok).toBe(true);
    if (result.ok) {
      expect(result.input.netFeeThirdParty).toBe('3350.00');
      expect(result.input.netFeeCash).toBe('-59.00');
      expect(result.input.goodsVoucherDeduction).toBe('-170.30');
      expect(result.input.onlineCount).toBe(217);
      expect(result.input.electricityUsage).toBeNull();
    }
  });

  it('拒绝非法金额或非负整数字段', () => {
    const form = createEmptyRawInputForm();
    form.netFeeThirdParty = '-10';
    expect(buildRawInputPayload(form).ok).toBe(false);

    const form2 = createEmptyRawInputForm();
    form2.onlineCount = '12.5';
    expect(buildRawInputPayload(form2).ok).toBe(false);
  });
});

describe('business api client', () => {
  it('封装全部 11 个真实业务接口并附带 Bearer token', async () => {
    const calls: Array<{ url: string; method: string; auth?: string; data?: unknown }> = [];
    const request = vi.fn((options: {
      url: string;
      method: string;
      header: Record<string, string>;
      data?: unknown;
      success: (res: { statusCode: number; data: unknown; header: Record<string, string> }) => void;
    }) => {
      calls.push({
        url: options.url,
        method: options.method,
        auth: options.header.Authorization,
        data: options.data,
      });
      options.success({ statusCode: 200, data: { items: [] }, header: {} });
    });
    vi.stubGlobal('uni', { request });

    const opts = { accessToken: 'jwt-test' };
    const sampleInput = buildRawInputPayload(createEmptyRawInputForm());
    expect(sampleInput.ok).toBe(true);
    if (!sampleInput.ok) {
      return;
    }

    await fetchStores(opts);
    await fetchDailyList({ month: '2026-02', status: 'PENDING_REVIEW', page: 1, pageSize: 31 }, opts);
    await fetchDailyDetail('d-1', opts);
    await createDailyRecord(
      { storeId: 's-1', businessDate: '2026-02-02', sourceType: 'MINI_PROGRAM', input: sampleInput.input },
      opts,
    );
    await updateDailyRecord('d-1', { version: 1, input: sampleInput.input }, opts);
    await submitDailyRecord('d-1', { version: 1, comment: '提交' }, opts);
    await withdrawDailyRecord('d-1', { version: 2 }, opts);
    await approveDailyRecord('d-1', { version: 3 }, opts);
    await rejectDailyRecord('d-1', { version: 3, comment: '金额不一致' }, opts);
    await fetchMonthlyReport('2026-02', opts);
    await fetchBusinessOverview('2026-02', opts);

    expect(calls.length).toBe(11);
    expect(calls.every((c) => c.auth === 'Bearer jwt-test')).toBe(true);
    expect(calls[0]).toMatchObject({ url: '/api/v1/stores', method: 'POST' });
    expect(calls[1]).toMatchObject({
      url: '/api/v1/business/dailies/list?month=2026-02&status=PENDING_REVIEW&page=1&pageSize=31',
      method: 'POST',
    });
    expect(calls[2]).toMatchObject({ url: '/api/v1/business/dailies/d-1/detail', method: 'POST' });
    expect(calls[3]).toMatchObject({ url: '/api/v1/business/dailies/create', method: 'POST' });
    expect(calls[4]).toMatchObject({ url: '/api/v1/business/dailies/d-1/update', method: 'POST' });
    expect(calls[5]).toMatchObject({ url: '/api/v1/business/dailies/d-1/submit', method: 'POST' });
    expect(calls[6]).toMatchObject({ url: '/api/v1/business/dailies/d-1/withdraw', method: 'POST' });
    expect(calls[7]).toMatchObject({ url: '/api/v1/business/dailies/d-1/approve', method: 'POST' });
    expect(calls[8]).toMatchObject({
      url: '/api/v1/business/dailies/d-1/reject',
      method: 'POST',
      data: { version: 3, comment: '金额不一致' },
    });
    expect(calls[9]).toMatchObject({ url: '/api/v1/reports/monthly?month=2026-02', method: 'POST' });
    expect(calls[10]).toMatchObject({ url: '/api/v1/reports/overview?month=2026-02', method: 'POST' });
  });
});
