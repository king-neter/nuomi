import { describe, expect, it } from 'vitest';
import type { DailyRecordDto } from '../api/business';
import {
  DAILY_INPUT_GROUPS,
  EMPTY_DAILY_INPUT,
  formatCurrency,
  formatPercent,
  formatPlainDecimal,
  getDailyAnomalies,
  isNegativeDecimal,
  normalizeDailyInputPayload,
  shiftMonth,
  validateDecimalString,
} from './business';

function buildMockRecord(overrides?: {
  netFeeCash?: string;
  cashShouldDeposit?: string;
}): DailyRecordDto {
  return {
    id: 'd-1',
    storeId: 's-1',
    storeName: '糯米电竞合肥高铁西站店',
    seatCount: 87,
    businessDate: '2026-02-01',
    status: 'PENDING_REVIEW',
    version: 1,
    sourceType: 'ADMIN_WEB',
    remark: null,
    createdBy: 'u-1',
    createdByName: '店长',
    submittedBy: 'u-1',
    submittedAt: '2026-02-01T10:00:00Z',
    approvedBy: null,
    approvedByName: null,
    approvedAt: null,
    input: {
      ...EMPTY_DAILY_INPUT,
      netFeeCash: overrides?.netFeeCash ?? '0.00',
    },
    calculated: {
      netFeeOffline: '100.00',
      onlineGroupTotal: '200.00',
      netFeeTotal: '300.00',
      normalGoodsTotal: '50.00',
      goodsTotal: '80.00',
      totalRevenue: '380.00',
      cashShouldDeposit: overrides?.cashShouldDeposit ?? '100.00',
      netFeeGrandTotal: '350.00',
      orderRate: '0.0088',
      avgDuration: '4.50',
      avgSpendPerPerson: '38.00',
      occupancyRate: '0.6306',
      revenuePerSeat: '4.75',
      electricityPerSeatDay: null,
      electricityPerSeatHour: null,
    },
    reviews: [],
    createdAt: '2026-02-01T09:00:00Z',
    updatedAt: '2026-02-01T10:00:00Z',
  };
}

describe('business formatting helpers', () => {
  it('formats currency accurately including negative values and large numbers', () => {
    expect(formatCurrency('1234.5')).toBe('¥1,234.50');
    expect(formatCurrency('-59.00')).toBe('¥-59.00');
    expect(formatCurrency('-0.00')).toBe('¥0.00');
    expect(formatCurrency('9999999.99')).toBe('¥9,999,999.99');
    expect(formatCurrency(null)).toBe('-');
    expect(formatPlainDecimal('-59')).toBe('-59.00');
  });

  it('detects negative decimal strings reliably', () => {
    expect(isNegativeDecimal('-59.00')).toBe(true);
    expect(isNegativeDecimal('-0.01')).toBe(true);
    expect(isNegativeDecimal('-0.00')).toBe(false);
    expect(isNegativeDecimal('0.00')).toBe(false);
    expect(isNegativeDecimal('12.34')).toBe(false);
  });

  it('formats decimal ratios as percentages', () => {
    expect(formatPercent('0.6306')).toBe('63.06%');
    expect(formatPercent('0.0088')).toBe('0.88%');
    expect(formatPercent(null)).toBe('-');
  });

  it('shifts month strings across year boundaries', () => {
    expect(shiftMonth('2026-02', -1)).toBe('2026-01');
    expect(shiftMonth('2026-01', -1)).toBe('2025-12');
    expect(shiftMonth('2026-12', 1)).toBe('2027-01');
  });
});

describe('business daily input schema and validation', () => {
  it('contains all 25 DailyRawInputDto fields across 4 groups', () => {
    const allFields = DAILY_INPUT_GROUPS.flatMap((g) => g.fields);
    expect(allFields).toHaveLength(25);
    expect(new Set(allFields.map((f) => f.name)).size).toBe(25);
    const cashField = allFields.find((f) => f.name === 'netFeeCash');
    expect(cashField?.allowNegative).toBe(true);
    const deductionField = allFields.find((f) => f.name === 'goodsVoucherDeduction');
    expect(deductionField?.allowNegative).toBe(true);
  });

  it('validates signed and non-negative decimal inputs', async () => {
    await expect(
      validateDecimalString('-59.00', { allowNegative: true, label: '现金网费' }),
    ).resolves.toBeUndefined();
    await expect(
      validateDecimalString('-10.00', { allowNegative: false, label: '零食' }),
    ).rejects.toThrow();
    await expect(
      validateDecimalString('', { optional: true, label: '当日用电量' }),
    ).resolves.toBeUndefined();
    await expect(
      validateDecimalString('abc', { allowNegative: true, label: '现金网费' }),
    ).rejects.toThrow();
  });

  it('preserves negative netFeeCash and converts blank electricityUsage to null', () => {
    const normalized = normalizeDailyInputPayload({
      ...EMPTY_DAILY_INPUT,
      netFeeCash: '-59.00',
      electricityUsage: '   ',
      onlineCount: 42,
    });
    expect(normalized.netFeeCash).toBe('-59.00');
    expect(normalized.electricityUsage).toBeNull();
    expect(normalized.onlineCount).toBe(42);
  });

  it('detects negative cash anomalies on daily records', () => {
    expect(getDailyAnomalies(buildMockRecord())).toEqual([]);
    const anomalies = getDailyAnomalies(
      buildMockRecord({ netFeeCash: '-59.00', cashShouldDeposit: '-12.50' }),
    );
    expect(anomalies).toHaveLength(2);
    expect(anomalies[0].label).toContain('¥-59.00');
    expect(anomalies[1].label).toContain('¥-12.50');
  });
});
