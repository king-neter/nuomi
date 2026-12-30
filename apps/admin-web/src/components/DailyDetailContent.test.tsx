import { render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { DailyRecordDto } from '../api/business';
import * as dictsApi from '../api/dicts';
import { invalidateDictCache } from '../hooks/useDictData';
import { EMPTY_DAILY_INPUT } from '../utils/business';
import { DailyDetailContent } from './DailyDetailContent';

function makeRecord(): DailyRecordDto {
  return {
    id: 'daily-1',
    storeId: 'store-1',
    storeName: '总店',
    seatCount: 80,
    businessDate: '2026-12-25',
    status: 'PENDING_REVIEW',
    version: 1,
    sourceType: 'MINI_PROGRAM',
    remark: null,
    createdBy: 'u-1',
    createdByName: '王大锤',
    submittedBy: 'u-1',
    submittedAt: '2026-12-25T13:03:09Z',
    approvedBy: null,
    approvedByName: null,
    approvedAt: null,
    createdAt: '2026-12-25T13:00:00Z',
    updatedAt: '2026-12-25T13:03:09Z',
    input: { ...EMPTY_DAILY_INPUT },
    calculated: {
      netFeeOffline: '0.00',
      onlineGroupTotal: '0.00',
      netFeeTotal: '0.00',
      normalGoodsTotal: '0.00',
      goodsTotal: '0.00',
      totalRevenue: '0.00',
      cashShouldDeposit: '0.00',
      netFeeGrandTotal: '0.00',
      orderRate: '0.0000',
      avgDuration: '0.00',
      avgSpendPerPerson: '0.00',
      occupancyRate: '0.0000',
      revenuePerSeat: '0.00',
      electricityPerSeatDay: null,
      electricityPerSeatHour: null,
    },
    reviews: [
      {
        id: 'rev-1',
        action: 'SUBMIT',
        reviewerId: 'u-1',
        reviewerName: '王大锤',
        reviewComment: '小程序提交审核',
        fromStatus: 'DRAFT',
        toStatus: 'PENDING_REVIEW',
        createdAt: '2026-12-25T13:03:09Z',
      },
    ],
  };
}

describe('DailyDetailContent status dictionary rendering', () => {
  beforeEach(() => {
    invalidateDictCache();
  });

  afterEach(() => {
    vi.restoreAllMocks();
    invalidateDictCache();
  });

  it('renders dictionary labels instead of raw status codes in review history', async () => {
    const fetchSpy = vi.spyOn(dictsApi, 'fetchDictData').mockResolvedValue({
      dictCode: 'daily_status',
      dictName: '营业日报状态',
      items: [
        {
          id: '1',
          dictTypeId: 'dt-1',
          itemLabel: '草稿中',
          itemValue: 'DRAFT',
          sortOrder: 1,
          tagColor: 'default',
          isDefault: true,
          status: 'ACTIVE',
          remark: null,
          createdAt: '',
          updatedAt: '',
        },
        {
          id: '2',
          dictTypeId: 'dt-1',
          itemLabel: '店长待审',
          itemValue: 'PENDING_REVIEW',
          sortOrder: 2,
          tagColor: 'processing',
          isDefault: false,
          status: 'ACTIVE',
          remark: null,
          createdAt: '',
          updatedAt: '',
        },
      ],
    });

    render(<DailyDetailContent record={makeRecord()} />);

    await waitFor(() => {
      expect(screen.getByText(/状态流转：草稿中 → 店长待审/)).toBeInTheDocument();
    });
    expect(screen.queryByText(/DRAFT/)).not.toBeInTheDocument();
    expect(screen.queryByText(/PENDING_REVIEW/)).not.toBeInTheDocument();
    expect(fetchSpy).toHaveBeenCalledTimes(1);
    expect(fetchSpy).toHaveBeenCalledWith('daily_status');
  });

  it('falls back to readable Chinese labels when dictionary request fails', async () => {
    vi.spyOn(dictsApi, 'fetchDictData').mockRejectedValue(new Error('network error'));

    render(<DailyDetailContent record={makeRecord()} />);

    await waitFor(() => {
      expect(screen.getByText(/状态流转：草稿 → 待审核/)).toBeInTheDocument();
    });
    expect(screen.queryByText(/DRAFT/)).not.toBeInTheDocument();
    expect(screen.queryByText(/PENDING_REVIEW/)).not.toBeInTheDocument();
  });
});
