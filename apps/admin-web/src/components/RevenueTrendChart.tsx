import { useMemo, useState } from 'react';
import { Empty, Space, Tag, Typography } from 'antd';
import type { OverviewTrendItem } from '../api/business';
import {
  formatCurrency,
  formatInteger,
  formatPercent,
  formatShortDate,
  parseDecimal,
} from '../utils/business';

export interface RevenueTrendChartProps {
  items: OverviewTrendItem[];
  totalNetFee?: string;
  totalGoods?: string;
  totalRevenue?: string;
}

function formatAxisTick(value: number): string {
  if (value >= 10000) {
    return `${(value / 10000).toFixed(1)}w`;
  }
  if (value >= 1000) {
    return `${(value / 1000).toFixed(1)}k`;
  }
  return String(Math.round(value));
}

export function RevenueTrendChart({
  items,
  totalNetFee,
  totalGoods,
  totalRevenue,
}: RevenueTrendChartProps) {
  const [activeDate, setActiveDate] = useState<string | null>(null);

  const chartData = useMemo(() => {
    const parsed = items.map((item) => {
      const net = Math.max(0, parseDecimal(item.netFeeTotal) ?? 0);
      const goods = Math.max(0, parseDecimal(item.goodsTotal) ?? 0);
      const total = Math.max(0, parseDecimal(item.totalRevenue) ?? net + goods);
      return {
        raw: item,
        net,
        goods,
        total,
        stackSum: net + goods,
      };
    });
    const maxVal = parsed.reduce((max, row) => Math.max(max, row.total, row.stackSum), 0);
    const niceMax = maxVal <= 0 ? 1000 : Math.ceil(maxVal / 500) * 500;
    return { parsed, niceMax };
  }, [items]);

  const activeRow = useMemo(() => {
    if (chartData.parsed.length === 0) {
      return null;
    }
    if (activeDate) {
      return chartData.parsed.find((row) => row.raw.businessDate === activeDate) ?? chartData.parsed[chartData.parsed.length - 1];
    }
    return chartData.parsed[chartData.parsed.length - 1];
  }, [activeDate, chartData.parsed]);

  const shareStats = useMemo(() => {
    const net = Math.max(0, parseDecimal(totalNetFee) ?? chartData.parsed.reduce((s, r) => s + r.net, 0));
    const goods = Math.max(0, parseDecimal(totalGoods) ?? chartData.parsed.reduce((s, r) => s + r.goods, 0));
    const total = Math.max(0, parseDecimal(totalRevenue) ?? net + goods);
    const denom = net + goods > 0 ? net + goods : total;
    if (denom <= 0) {
      return { netPct: 0, goodsPct: 0 };
    }
    const netPct = Math.round((net / denom) * 1000) / 10;
    const goodsPct = Math.max(0, Math.round((100 - netPct) * 10) / 10);
    return { netPct, goodsPct };
  }, [chartData.parsed, totalGoods, totalNetFee, totalRevenue]);

  if (items.length === 0) {
    return <Empty description="当前月份暂无已审核趋势数据" />;
  }

  const ticks = [1, 0.75, 0.5, 0.25, 0];

  return (
    <div>
      {/* 占比条与图例 */}
      <div
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          flexWrap: 'wrap',
          gap: 12,
          marginBottom: 12,
        }}
      >
        <Space size={16} wrap>
          <Space size={6}>
            <span
              style={{
                display: 'inline-block',
                width: 12,
                height: 12,
                borderRadius: 2,
                background: '#1677ff',
              }}
            />
            <Typography.Text style={{ fontSize: 12 }}>
              网费总收入（{shareStats.netPct.toFixed(1)}%）
            </Typography.Text>
          </Space>
          <Space size={6}>
            <span
              style={{
                display: 'inline-block',
                width: 12,
                height: 12,
                borderRadius: 2,
                background: '#13c2c2',
              }}
            />
            <Typography.Text style={{ fontSize: 12 }}>
              商品总收入（{shareStats.goodsPct.toFixed(1)}%）
            </Typography.Text>
          </Space>
        </Space>
        <div
          aria-label="网费与商品收入占比"
          style={{
            width: 220,
            maxWidth: '100%',
            height: 10,
            borderRadius: 999,
            overflow: 'hidden',
            display: 'flex',
            background: '#f0f0f0',
          }}
        >
          <div style={{ width: `${shareStats.netPct}%`, background: '#1677ff' }} />
          <div style={{ width: `${shareStats.goodsPct}%`, background: '#13c2c2' }} />
        </div>
      </div>

      {/* 堆叠柱状趋势图 */}
      <div className="nbs-trend-wrap">
        <div className="nbs-trend-chart">
          <div className="nbs-trend-grid" role="img" aria-label="每日网费与商品堆叠营收趋势图">
            {ticks.map((ratio) => (
              <div
                key={ratio}
                className="nbs-trend-grid-line"
                style={{ bottom: `${ratio * 100}%` }}
              >
                <span className="nbs-trend-grid-label">
                  {formatAxisTick(chartData.niceMax * ratio)}
                </span>
              </div>
            ))}

            {chartData.parsed.map((row) => {
              const barHeightPct = Math.min(100, (row.stackSum / chartData.niceMax) * 100);
              const netShare = row.stackSum > 0 ? (row.net / row.stackSum) * 100 : 0;
              const goodsShare = row.stackSum > 0 ? (row.goods / row.stackSum) * 100 : 0;
              const isActive = activeRow?.raw.businessDate === row.raw.businessDate;
              return (
                <div
                  key={row.raw.businessDate}
                  className={`nbs-trend-bar-col${isActive ? ' nbs-trend-bar-col--active' : ''}`}
                  tabIndex={0}
                  onMouseEnter={() => setActiveDate(row.raw.businessDate)}
                  onFocus={() => setActiveDate(row.raw.businessDate)}
                  onClick={() => setActiveDate(row.raw.businessDate)}
                  aria-label={`${row.raw.businessDate} 总营业收入 ${formatCurrency(row.raw.totalRevenue)}`}
                >
                  <div
                    className="nbs-trend-stack"
                    style={{ height: `${Math.max(barHeightPct, row.stackSum > 0 ? 2 : 0)}%` }}
                  >
                    {row.goods > 0 && (
                      <div className="nbs-trend-seg-goods" style={{ height: `${goodsShare}%` }} />
                    )}
                    {row.net > 0 && (
                      <div className="nbs-trend-seg-net" style={{ height: `${netShare}%` }} />
                    )}
                  </div>
                </div>
              );
            })}
          </div>

          <div className="nbs-trend-x-labels">
            {chartData.parsed.map((row) => (
              <div key={row.raw.businessDate} className="nbs-trend-x-label">
                {formatShortDate(row.raw.businessDate)}
              </div>
            ))}
          </div>
        </div>
      </div>

      {/* 选中/悬停当日详情 */}
      {activeRow && (
        <div className="nbs-trend-tooltip-card">
          <Tag color="blue" style={{ marginInlineEnd: 0 }}>
            {activeRow.raw.businessDate}
          </Tag>
          <span>
            总营收：
            <Typography.Text strong className="nbs-tabular">
              {formatCurrency(activeRow.raw.totalRevenue)}
            </Typography.Text>
          </span>
          <span>
            网费：
            <Typography.Text strong className="nbs-tabular" style={{ color: '#1677ff' }}>
              {formatCurrency(activeRow.raw.netFeeTotal)}
            </Typography.Text>
            {activeRow.stackSum > 0 && (
              <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                {' '}({((activeRow.net / activeRow.stackSum) * 100).toFixed(1)}%)
              </Typography.Text>
            )}
          </span>
          <span>
            商品：
            <Typography.Text strong className="nbs-tabular" style={{ color: '#08979c' }}>
              {formatCurrency(activeRow.raw.goodsTotal)}
            </Typography.Text>
            {activeRow.stackSum > 0 && (
              <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                {' '}({((activeRow.goods / activeRow.stackSum) * 100).toFixed(1)}%)
              </Typography.Text>
            )}
          </span>
          <span>
            上座率：
            <Typography.Text strong className="nbs-tabular">
              {formatPercent(activeRow.raw.occupancyRate)}
            </Typography.Text>
          </span>
          <span>
            上机人次：
            <Typography.Text strong className="nbs-tabular">
              {formatInteger(activeRow.raw.onlineCount)}
            </Typography.Text>
          </span>
        </div>
      )}
    </div>
  );
}
