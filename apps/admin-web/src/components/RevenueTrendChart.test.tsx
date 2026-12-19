import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { RevenueTrendChart } from './RevenueTrendChart';

describe('RevenueTrendChart', () => {
  it('renders empty state when no trend items are provided', () => {
    render(<RevenueTrendChart items={[]} />);
    expect(screen.getByText('当前月份暂无已审核趋势数据')).toBeInTheDocument();
  });

  it('renders stacked daily bars and updates tooltip details on hover', () => {
    render(
      <RevenueTrendChart
        totalNetFee="3000.00"
        totalGoods="1000.00"
        totalRevenue="4000.00"
        items={[
          {
            businessDate: '2026-02-01',
            totalRevenue: '1800.00',
            netFeeTotal: '1400.00',
            goodsTotal: '400.00',
            occupancyRate: '0.6250',
            onlineCount: 55,
          },
          {
            businessDate: '2026-02-02',
            totalRevenue: '2200.00',
            netFeeTotal: '1600.00',
            goodsTotal: '600.00',
            occupancyRate: '0.7100',
            onlineCount: 68,
          },
        ]}
      />,
    );

    expect(screen.getByText('网费总收入（75.0%）')).toBeInTheDocument();
    expect(screen.getByText('商品总收入（25.0%）')).toBeInTheDocument();
    // 默认展示最后一天
    expect(screen.getByText('2026-02-02')).toBeInTheDocument();
    expect(screen.getByText('¥2,200.00')).toBeInTheDocument();

    // 悬停切换到第一天
    fireEvent.mouseEnter(screen.getByLabelText('2026-02-01 总营业收入 ¥1,800.00'));
    expect(screen.getByText('2026-02-01')).toBeInTheDocument();
    expect(screen.getByText('¥1,800.00')).toBeInTheDocument();
    expect(screen.getByText('62.50%')).toBeInTheDocument();
  });
});
