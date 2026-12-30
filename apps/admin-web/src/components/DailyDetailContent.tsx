import { Alert, Card, Descriptions, Empty, Space, Tag, Timeline, Typography } from 'antd';
import type { DailyRecordDto } from '../api/business';
import { useDictData } from '../hooks/useDictData';
import {
  DAILY_INPUT_GROUPS,
  formatInteger,
  formatPercent,
  formatPlainDecimal,
  getDailyAnomalies,
  getDailyStatusMeta,
  getReviewActionLabel,
  getSourceTypeLabel,
} from '../utils/business';
import { formatDateTime } from '../utils/format';
import { DailyStatusTag } from './DailyStatusTag';
import { MoneyText } from './MoneyText';

export interface DailyDetailContentProps {
  record: DailyRecordDto;
}

const REVIEW_ACTION_COLOR: Record<string, string> = {
  SUBMIT: 'blue',
  WITHDRAW: 'gray',
  APPROVE: 'green',
  REJECT: 'red',
  CORRECT: 'orange',
  LOCK: 'purple',
};

export function DailyDetailContent({ record }: DailyDetailContentProps) {
  const { getDictLabel } = useDictData('daily_status');
  const anomalies = getDailyAnomalies(record);
  const { input, calculated } = record;
  const getStatusLabel = (status: string) => getDictLabel(status, getDailyStatusMeta(status).label);

  return (
    <Space orientation="vertical" size="middle" style={{ width: '100%' }}>
      {anomalies.length > 0 && (
        <Alert
          type="warning"
          showIcon
          title="检测到异常金额提示"
          description={
            <Space orientation="vertical" size={2}>
              {anomalies.map((item) => (
                <Typography.Text key={item.field} style={{ color: 'var(--danger)' }}>
                  • {item.label}
                </Typography.Text>
              ))}
            </Space>
          }
        />
      )}

      <Card size="small" title="基础信息">
        <Descriptions
          size="small"
          bordered
          column={{ xs: 1, sm: 2 }}
          items={[
            { key: 'date', label: '营业日期', children: <Typography.Text strong>{record.businessDate}</Typography.Text> },
            { key: 'status', label: '当前状态', children: <DailyStatusTag status={record.status} /> },
            { key: 'store', label: '门店', children: `${record.storeName}（${record.seatCount} 座）` },
            { key: 'source', label: '录入来源', children: getSourceTypeLabel(record.sourceType) },
            { key: 'creator', label: '创建人', children: record.createdByName || record.createdBy },
            {
              key: 'submitted',
              label: '提交时间',
              children: formatDateTime(record.submittedAt),
            },
            {
              key: 'approver',
              label: '审核人 / 时间',
              span: 2,
              children: record.approvedAt
                ? `${record.approvedByName || record.approvedBy || '-'} / ${formatDateTime(record.approvedAt)}`
                : '-',
            },
            {
              key: 'remark',
              label: '备注',
              span: 2,
              children: record.remark || '-',
            },
          ]}
        />
      </Card>

      <Card size="small" title="后端正式计算指标（Rust Decimal）">
        <Descriptions
          size="small"
          bordered
          column={{ xs: 1, sm: 2 }}
          items={[
            { key: 'netFeeOffline', label: '线下网费合计', children: <MoneyText value={calculated.netFeeOffline} /> },
            { key: 'onlineGroupTotal', label: '线上团购合计', children: <MoneyText value={calculated.onlineGroupTotal} /> },
            { key: 'netFeeTotal', label: '网费总收入', children: <MoneyText value={calculated.netFeeTotal} strong /> },
            { key: 'normalGoodsTotal', label: '常规商品合计', children: <MoneyText value={calculated.normalGoodsTotal} /> },
            { key: 'goodsTotal', label: '商品总收入', children: <MoneyText value={calculated.goodsTotal} strong /> },
            { key: 'totalRevenue', label: '营业总收入', children: <MoneyText value={calculated.totalRevenue} strong /> },
            { key: 'cashShouldDeposit', label: '现金应存', children: <MoneyText value={calculated.cashShouldDeposit} strong /> },
            { key: 'netFeeGrandTotal', label: '网费总计（含赠送/奖励）', children: <MoneyText value={calculated.netFeeGrandTotal} /> },
            { key: 'orderRate', label: '点单率', children: <span className="tabular">{formatPercent(calculated.orderRate)}</span> },
            { key: 'avgDuration', label: '人均上机时长', children: <span className="tabular">{formatPlainDecimal(calculated.avgDuration)} 小时</span> },
            { key: 'avgSpendPerPerson', label: '客单价', children: <MoneyText value={calculated.avgSpendPerPerson} /> },
            { key: 'occupancyRate', label: '上座率', children: <span className="tabular">{formatPercent(calculated.occupancyRate)}</span> },
            { key: 'revenuePerSeat', label: '机效（单机营收）', children: <MoneyText value={calculated.revenuePerSeat} /> },
            {
              key: 'electricityPerSeatDay',
              label: '日单机用电',
              children: calculated.electricityPerSeatDay
                ? <span className="tabular">{formatPlainDecimal(calculated.electricityPerSeatDay, 2)} 度/台/天</span>
                : '-',
            },
            {
              key: 'electricityPerSeatHour',
              label: '单位时长用电',
              children: calculated.electricityPerSeatHour
                ? <span className="tabular">{formatPlainDecimal(calculated.electricityPerSeatHour, 4)} 度/时</span>
                : '-',
            },
          ]}
        />
      </Card>

      <Card size="small" title="原始录入明细（25 项）">
        <Space orientation="vertical" size="small" style={{ width: '100%' }}>
          {DAILY_INPUT_GROUPS.map((group) => (
            <div key={group.key}>
              <Typography.Text type="secondary" strong style={{ display: 'block', marginBottom: 6, fontSize: 12 }}>
                {group.title}
              </Typography.Text>
              <Descriptions
                size="small"
                bordered
                column={{ xs: 1, sm: 2 }}
                items={group.fields.map((field) => {
                  const val = input[field.name];
                  let content;
                  if (field.kind === 'money') {
                    content = <MoneyText value={val as string} />;
                  } else if (field.kind === 'integer') {
                    content = <span className="tabular">{formatInteger(val as number)} {field.unit ?? ''}</span>;
                  } else {
                    content = val === null || val === undefined || val === ''
                      ? '-'
                      : <span className="tabular">{formatPlainDecimal(val as string)} {field.unit ?? ''}</span>;
                  }
                  return {
                    key: field.name,
                    label: field.label,
                    children: content,
                  };
                })}
              />
            </div>
          ))}
        </Space>
      </Card>

      <Card size="small" title={`审核历史（${record.reviews.length} 条）`}>
        {record.reviews.length === 0 ? (
          <Empty description="暂无审核流转记录" image={Empty.PRESENTED_IMAGE_SIMPLE} />
        ) : (
          <Timeline
            items={record.reviews.map((rev) => ({
              key: rev.id,
              color: REVIEW_ACTION_COLOR[rev.action] ?? 'blue',
              content: (
                <Space orientation="vertical" size={2} style={{ width: '100%' }}>
                  <Space size={8} wrap>
                    <Tag color={REVIEW_ACTION_COLOR[rev.action] ?? 'default'} style={{ marginInlineEnd: 0 }}>
                      {getReviewActionLabel(rev.action)}
                    </Tag>
                    <Typography.Text strong>{rev.reviewerName || rev.reviewerId}</Typography.Text>
                    <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                      {formatDateTime(rev.createdAt)}
                    </Typography.Text>
                  </Space>
                  <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                    状态流转：
                    {rev.fromStatus ? `${getStatusLabel(rev.fromStatus)} → ` : ''}
                    {getStatusLabel(rev.toStatus)}
                  </Typography.Text>
                  {rev.reviewComment && (
                    <Typography.Text style={{ fontSize: 13 }}>
                      意见：{rev.reviewComment}
                    </Typography.Text>
                  )}
                </Space>
              ),
            }))}
          />
        )}
      </Card>
    </Space>
  );
}
