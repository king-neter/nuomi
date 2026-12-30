import { useCallback, useEffect, useMemo, useState } from 'react';
import { ReloadOutlined, WarningOutlined } from '@ant-design/icons';
import {
  Alert,
  Button,
  Card,
  Col,
  Empty,
  Row,
  Select,
  Space,
  Spin,
  Statistic,
  Table,
  Tag,
  Tooltip,
  Typography,
} from 'antd';
import type { ColumnsType } from 'antd/es/table';
import {
  fetchMonthlyReport,
  fetchStores,
  type DailyRecordDto,
  type MonthlyReportResponse,
  type StoreItem,
} from '../api/business';
import { MoneyText } from '../components/MoneyText';
import { MonthSelector } from '../components/MonthSelector';
import { PERMISSIONS } from '../permissions/registry';
import { useAuth } from '../stores/authContext';
import {
  DEFAULT_BUSINESS_MONTH,
  formatInteger,
  formatPercent,
  formatPlainDecimal,
  getDailyAnomalies,
  isNegativeDecimal,
} from '../utils/business';
import { getErrorMessage } from '../utils/format';
import '../styles/business.css';

export function ReportsPage() {
  const { hasPermission } = useAuth();
  const canViewReports =
    hasPermission(PERMISSIONS.BUSINESS_REPORT_DAILY) ||
    hasPermission(PERMISSIONS.BUSINESS_REPORT_MONTHLY);

  const [month, setMonth] = useState<string>(DEFAULT_BUSINESS_MONTH);
  const [stores, setStores] = useState<StoreItem[]>([]);
  const [storeId, setStoreId] = useState<string | undefined>(undefined);
  const [report, setReport] = useState<MonthlyReportResponse | null>(null);
  const [loading, setLoading] = useState(canViewReports);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!canViewReports) {
      return;
    }
    let active = true;
    fetchStores()
      .then((res) => {
        if (active) {
          setStores(res.items);
        }
      })
      .catch(() => {
        // 门店下拉加载失败时不阻塞报表查询（后端默认首店）
      });
    return () => {
      active = false;
    };
  }, [canViewReports]);

  const loadReport = useCallback(async (targetMonth: string, targetStoreId?: string) => {
    if (!canViewReports) {
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const res = await fetchMonthlyReport(targetMonth, targetStoreId);
      setReport(res);
    } catch (err) {
      setError(getErrorMessage(err, '获取经营月报失败'));
    } finally {
      setLoading(false);
    }
  }, [canViewReports]);

  useEffect(() => {
    if (!canViewReports) {
      return;
    }
    let active = true;
    fetchMonthlyReport(month, storeId)
      .then((res) => {
        if (!active) {
          return;
        }
        setReport(res);
        setError(null);
      })
      .catch((err: unknown) => {
        if (active) {
          setError(getErrorMessage(err, '获取经营月报失败'));
        }
      })
      .finally(() => {
        if (active) {
          setLoading(false);
        }
      });
    return () => {
      active = false;
    };
  }, [month, storeId, canViewReports]);

  const columns: ColumnsType<DailyRecordDto> = useMemo(
    () => [
      {
        title: '日期',
        dataIndex: 'businessDate',
        key: 'businessDate',
        fixed: 'left',
        width: 118,
        onHeaderCell: () => ({ className: 'grp-date' }),
        render: (date: string, record) => {
          const anomalies = getDailyAnomalies(record);
          return (
            <Space size={4}>
              <Typography.Text strong>{date}</Typography.Text>
              {anomalies.length > 0 && (
                <Tooltip title={anomalies.map((a) => a.label).join('；')}>
                  <WarningOutlined style={{ color: 'var(--danger)' }} />
                </Tooltip>
              )}
            </Space>
          );
        },
      },
      {
        title: '网费总收入',
        onHeaderCell: () => ({ className: 'grp-net' }),
        children: [
          {
            title: '第三方网费',
            key: 'netFeeThirdParty',
            align: 'right',
            width: 96,
            onHeaderCell: () => ({ className: 'grp-net' }),
            render: (_, r) => <MoneyText value={r.input.netFeeThirdParty} currency={false} />,
          },
          {
            title: '现金网费',
            key: 'netFeeCash',
            align: 'right',
            width: 88,
            onHeaderCell: () => ({ className: 'grp-net' }),
            render: (_, r) => <MoneyText value={r.input.netFeeCash} currency={false} />,
          },
          {
            title: '线下小计',
            key: 'netFeeOffline',
            align: 'right',
            width: 92,
            className: 'col-subtotal',
            onHeaderCell: () => ({ className: 'grp-net' }),
            render: (_, r) => <MoneyText value={r.calculated.netFeeOffline} currency={false} strong />,
          },
          {
            title: '美团',
            key: 'meituanAmount',
            align: 'right',
            width: 84,
            onHeaderCell: () => ({ className: 'grp-net' }),
            render: (_, r) => <MoneyText value={r.input.meituanAmount} currency={false} />,
          },
          {
            title: '抖音',
            key: 'douyinAmount',
            align: 'right',
            width: 84,
            onHeaderCell: () => ({ className: 'grp-net' }),
            render: (_, r) => <MoneyText value={r.input.douyinAmount} currency={false} />,
          },
          {
            title: '线上小计',
            key: 'onlineGroupTotal',
            align: 'right',
            width: 92,
            className: 'col-subtotal',
            onHeaderCell: () => ({ className: 'grp-net' }),
            render: (_, r) => <MoneyText value={r.calculated.onlineGroupTotal} currency={false} strong />,
          },
          {
            title: '网费合计',
            key: 'netFeeTotal',
            align: 'right',
            width: 98,
            className: 'col-subtotal',
            onHeaderCell: () => ({ className: 'grp-net' }),
            render: (_, r) => <MoneyText value={r.calculated.netFeeTotal} currency={false} strong />,
          },
        ],
      },
      {
        title: '商品收入',
        onHeaderCell: () => ({ className: 'grp-goods' }),
        children: [
          {
            title: '泡面/烤肠/纸巾',
            key: 'noodleSausageTissue',
            align: 'right',
            width: 108,
            onHeaderCell: () => ({ className: 'grp-goods' }),
            render: (_, r) => <MoneyText value={r.input.noodleSausageTissue} currency={false} />,
          },
          {
            title: '零食',
            key: 'snacks',
            align: 'right',
            width: 78,
            onHeaderCell: () => ({ className: 'grp-goods' }),
            render: (_, r) => <MoneyText value={r.input.snacks} currency={false} />,
          },
          {
            title: '冰柜饮品',
            key: 'fridgeDrinks',
            align: 'right',
            width: 88,
            onHeaderCell: () => ({ className: 'grp-goods' }),
            render: (_, r) => <MoneyText value={r.input.fridgeDrinks} currency={false} />,
          },
          {
            title: '自制商品',
            key: 'homemadeGoods',
            align: 'right',
            width: 88,
            onHeaderCell: () => ({ className: 'grp-goods' }),
            render: (_, r) => <MoneyText value={r.input.homemadeGoods} currency={false} />,
          },
          {
            title: '炸食盖浇饭',
            key: 'friedRiceBowls',
            align: 'right',
            width: 96,
            onHeaderCell: () => ({ className: 'grp-goods' }),
            render: (_, r) => <MoneyText value={r.input.friedRiceBowls} currency={false} />,
          },
          {
            title: '雪糕',
            key: 'iceCream',
            align: 'right',
            width: 78,
            onHeaderCell: () => ({ className: 'grp-goods' }),
            render: (_, r) => <MoneyText value={r.input.iceCream} currency={false} />,
          },
          {
            title: '跑腿香烟代购',
            key: 'errandCigaretteBetelnut',
            align: 'right',
            width: 102,
            onHeaderCell: () => ({ className: 'grp-goods' }),
            render: (_, r) => <MoneyText value={r.input.errandCigaretteBetelnut} currency={false} />,
          },
          {
            title: '水吧（含茶叶）',
            key: 'waterBarTea',
            align: 'right',
            width: 108,
            onHeaderCell: () => ({ className: 'grp-goods' }),
            render: (_, r) => <MoneyText value={r.input.waterBarTea} currency={false} />,
          },
          {
            title: '商品兑奖',
            key: 'goodsPrize',
            align: 'right',
            width: 88,
            onHeaderCell: () => ({ className: 'grp-goods' }),
            render: (_, r) => <MoneyText value={r.input.goodsPrize} currency={false} />,
          },
          {
            title: '商品卡券抵扣',
            key: 'goodsVoucherDeduction',
            align: 'right',
            width: 104,
            onHeaderCell: () => ({ className: 'grp-goods' }),
            render: (_, r) => <MoneyText value={r.input.goodsVoucherDeduction} currency={false} />,
          },
          {
            title: '普通商品总额',
            key: 'normalGoodsTotal',
            align: 'right',
            width: 104,
            className: 'col-subtotal',
            onHeaderCell: () => ({ className: 'grp-goods' }),
            render: (_, r) => <MoneyText value={r.calculated.normalGoodsTotal} currency={false} strong />,
          },
          {
            title: '自选外设',
            key: 'customPeripherals',
            align: 'right',
            width: 88,
            onHeaderCell: () => ({ className: 'grp-goods' }),
            render: (_, r) => <MoneyText value={r.input.customPeripherals} currency={false} />,
          },
          {
            title: '商品总收入',
            key: 'goodsTotal',
            align: 'right',
            width: 98,
            className: 'col-subtotal',
            onHeaderCell: () => ({ className: 'grp-goods' }),
            render: (_, r) => <MoneyText value={r.calculated.goodsTotal} currency={false} strong />,
          },
        ],
      },
      {
        title: '营业收入情况',
        onHeaderCell: () => ({ className: 'grp-revenue' }),
        children: [
          {
            title: '总营业收入',
            key: 'totalRevenue',
            align: 'right',
            width: 102,
            className: 'col-subtotal',
            onHeaderCell: () => ({ className: 'grp-revenue' }),
            render: (_, r) => <MoneyText value={r.calculated.totalRevenue} currency={false} strong />,
          },
          {
            title: '抵用券/赠送',
            key: 'voucherGiftAmount',
            align: 'right',
            width: 94,
            onHeaderCell: () => ({ className: 'grp-revenue' }),
            render: (_, r) => <MoneyText value={r.input.voucherGiftAmount} currency={false} />,
          },
          {
            title: '第三方总额',
            key: 'thirdPartyTotal',
            align: 'right',
            width: 94,
            onHeaderCell: () => ({ className: 'grp-revenue' }),
            render: (_, r) => <MoneyText value={r.input.thirdPartyTotal} currency={false} />,
          },
          {
            title: '现金应存',
            key: 'cashShouldDeposit',
            align: 'right',
            width: 94,
            className: 'col-subtotal',
            onHeaderCell: () => ({ className: 'grp-revenue' }),
            render: (_, r) => <MoneyText value={r.calculated.cashShouldDeposit} currency={false} strong />,
          },
        ],
      },
      {
        title: '优惠网费及总额',
        onHeaderCell: () => ({ className: 'grp-discount' }),
        children: [
          {
            title: '老板奖励',
            key: 'bossReward',
            align: 'right',
            width: 88,
            onHeaderCell: () => ({ className: 'grp-discount' }),
            render: (_, r) => <MoneyText value={r.input.bossReward} currency={false} />,
          },
          {
            title: '充值赠送',
            key: 'rechargeGift',
            align: 'right',
            width: 88,
            onHeaderCell: () => ({ className: 'grp-discount' }),
            render: (_, r) => <MoneyText value={r.input.rechargeGift} currency={false} />,
          },
          {
            title: '网费总计',
            key: 'netFeeGrandTotal',
            align: 'right',
            width: 98,
            className: 'col-subtotal',
            onHeaderCell: () => ({ className: 'grp-discount' }),
            render: (_, r) => <MoneyText value={r.calculated.netFeeGrandTotal} currency={false} strong />,
          },
          {
            title: '网费消费',
            key: 'netFeeConsumption',
            align: 'right',
            width: 98,
            onHeaderCell: () => ({ className: 'grp-discount' }),
            render: (_, r) => <MoneyText value={r.input.netFeeConsumption} currency={false} />,
          },
        ],
      },
      {
        title: '其他数据',
        onHeaderCell: () => ({ className: 'grp-other' }),
        children: [
          {
            title: '上机人次',
            key: 'onlineCount',
            align: 'right',
            width: 82,
            onHeaderCell: () => ({ className: 'grp-other' }),
            render: (_, r) => formatInteger(r.input.onlineCount),
          },
          {
            title: '上机时长(h)',
            key: 'onlineDuration',
            align: 'right',
            width: 96,
            onHeaderCell: () => ({ className: 'grp-other' }),
            render: (_, r) => formatPlainDecimal(r.input.onlineDuration),
          },
          {
            title: '饮品杯数',
            key: 'drinkCups',
            align: 'right',
            width: 80,
            onHeaderCell: () => ({ className: 'grp-other' }),
            render: (_, r) => formatInteger(r.input.drinkCups),
          },
          {
            title: '新增会员',
            key: 'newMembers',
            align: 'right',
            width: 80,
            onHeaderCell: () => ({ className: 'grp-other' }),
            render: (_, r) => formatInteger(r.input.newMembers),
          },
        ],
      },
      {
        title: '数据输出',
        onHeaderCell: () => ({ className: 'grp-output' }),
        children: [
          {
            title: '点单率',
            key: 'orderRate',
            align: 'right',
            width: 80,
            onHeaderCell: () => ({ className: 'grp-output' }),
            render: (_, r) => formatPercent(r.calculated.orderRate),
          },
          {
            title: '人均时长(h)',
            key: 'avgDuration',
            align: 'right',
            width: 94,
            onHeaderCell: () => ({ className: 'grp-output' }),
            render: (_, r) => formatPlainDecimal(r.calculated.avgDuration),
          },
          {
            title: '客单价',
            key: 'avgSpendPerPerson',
            align: 'right',
            width: 84,
            onHeaderCell: () => ({ className: 'grp-output' }),
            render: (_, r) => <MoneyText value={r.calculated.avgSpendPerPerson} currency={false} />,
          },
          {
            title: '上座率',
            key: 'occupancyRate',
            align: 'right',
            width: 84,
            onHeaderCell: () => ({ className: 'grp-output' }),
            render: (_, r) => formatPercent(r.calculated.occupancyRate),
          },
          {
            title: '机效',
            key: 'revenuePerSeat',
            align: 'right',
            width: 84,
            onHeaderCell: () => ({ className: 'grp-output' }),
            render: (_, r) => <MoneyText value={r.calculated.revenuePerSeat} currency={false} />,
          },
        ],
      },
    ],
    [],
  );

  const totals = report?.totals;
  const uncountedDays = (report?.pendingDays ?? 0) + (report?.draftOrRejectedDays ?? 0);

  return (
    <Space orientation="vertical" size="large" style={{ width: '100%' }}>
      <div
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: report ? 'space-between' : 'flex-end',
          flexWrap: 'wrap',
          gap: 12,
        }}
      >
        {report && (
          <Tag color="blue" style={{ marginInlineEnd: 0 }}>
            {report.storeName} · {report.seatCount} 座
          </Tag>
        )}
        <Space wrap>
          {stores.length > 0 && (
            <Select
              value={storeId ?? stores[0]?.id}
              style={{ minWidth: 200 }}
              options={stores.map((s) => ({
                label: `${s.storeName}（${s.seatCount}座）`,
                value: s.id,
              }))}
              onChange={(next) => setStoreId(next)}
            />
          )}
          <MonthSelector value={month} onChange={setMonth} />
          <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void loadReport(month, storeId)}>
            刷新
          </Button>
        </Space>
      </div>

      {report && (
        <Alert
          type={uncountedDays > 0 ? 'warning' : 'success'}
          showIcon
          title={`口径说明：当前仅汇总已审核（APPROVED / LOCKED）数据，已纳入 ${report.approvedDays} 天`}
          description={
            uncountedDays > 0
              ? `尚有 ${report.pendingDays} 天待审核、${report.draftOrRejectedDays} 天草稿/已驳回未纳入统计。完成审核后月报合计将自动更新。`
              : '本月所有已录入日报均已审核纳入统计。'
          }
        />
      )}

      {error && (
        <Alert
          type="error"
          showIcon
          title="加载经营月报失败"
          description={error}
          action={
            <Button size="small" onClick={() => void loadReport(month)}>
              重试
            </Button>
          }
        />
      )}

      {!canViewReports ? (
        <Card style={{ textAlign: 'center', padding: 48 }}>
          <Empty description="当前角色无统计报表查看权限" />
        </Card>
      ) : loading && !report ? (
        <Card style={{ textAlign: 'center', padding: 48 }}>
          <Spin size="large" description="正在生成经营月报..." />
        </Card>
      ) : report && totals ? (
        <>
          <Row gutter={[12, 12]}>
            <Col xs={12} sm={8} lg={4}>
              <Card size="small" className="kpi-card kpi-card--primary">
                <Statistic
                  title="月营业总收入"
                  value={formatPlainDecimal(totals.totalRevenue)}
                  prefix="¥"
                  styles={{ content: { fontSize: 18, fontVariantNumeric: 'tabular-nums' } }}
                />
              </Card>
            </Col>
            <Col xs={12} sm={8} lg={4}>
              <Card size="small" className="kpi-card kpi-card--net">
                <Statistic
                  title="网费总收入"
                  value={formatPlainDecimal(totals.netFeeTotal)}
                  prefix="¥"
                  styles={{ content: { fontSize: 18, fontVariantNumeric: 'tabular-nums' } }}
                />
              </Card>
            </Col>
            <Col xs={12} sm={8} lg={4}>
              <Card size="small" className="kpi-card kpi-card--goods">
                <Statistic
                  title="商品总收入"
                  value={formatPlainDecimal(totals.goodsTotal)}
                  prefix="¥"
                  styles={{ content: { fontSize: 18, fontVariantNumeric: 'tabular-nums' } }}
                />
              </Card>
            </Col>
            <Col xs={12} sm={8} lg={4}>
              <Card
                size="small"
                className={`kpi-card ${isNegativeDecimal(totals.cashShouldDeposit) ? 'kpi-card--danger' : 'kpi-card--cash'}`}
              >
                <Statistic
                  title="现金应存合计"
                  value={formatPlainDecimal(totals.cashShouldDeposit)}
                  prefix="¥"
                  styles={{
                    content: {
                      fontSize: 18,
                      fontVariantNumeric: 'tabular-nums',
                      color: isNegativeDecimal(totals.cashShouldDeposit) ? 'var(--danger)' : undefined,
                    },
                  }}
                />
              </Card>
            </Col>
            <Col xs={12} sm={8} lg={4}>
              <Card size="small" className="kpi-card kpi-card--ops">
                <Statistic
                  title="平均上座率"
                  value={formatPercent(totals.avgOccupancyRate)}
                  styles={{ content: { fontSize: 18, fontVariantNumeric: 'tabular-nums' } }}
                />
              </Card>
            </Col>
            <Col xs={12} sm={8} lg={4}>
              <Card size="small" className="kpi-card kpi-card--ops">
                <Statistic
                  title="平均机效"
                  value={formatPlainDecimal(totals.avgRevenuePerSeat)}
                  prefix="¥"
                  styles={{ content: { fontSize: 18, fontVariantNumeric: 'tabular-nums' } }}
                />
              </Card>
            </Col>
          </Row>

          <Card
            title={`${report.month} 月度经营明细台账（${report.items.length} 天已审核）`}
            extra={
              <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                可左右滚动查看全部 34 项指标列
              </Typography.Text>
            }
          >
            <Table<DailyRecordDto>
              className="report-table"
              rowKey="id"
              bordered
              size="small"
              loading={loading}
              columns={columns}
              dataSource={report.items}
              pagination={false}
              scroll={{ x: 'max-content', y: 560 }}
              locale={{ emptyText: <Empty description={`${month} 暂无已审核营业数据`} /> }}
              summary={() => (
                <Table.Summary fixed="bottom">
                  <Table.Summary.Row>
                    <Table.Summary.Cell index={0}>
                      <Typography.Text strong>月度合计 / 均值</Typography.Text>
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={1} align="right">
                      <MoneyText value={totals.netFeeThirdParty} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={2} align="right">
                      <MoneyText value={totals.netFeeCash} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={3} align="right">
                      <MoneyText value={totals.netFeeOffline} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={4} align="right">
                      <MoneyText value={totals.meituanAmount} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={5} align="right">
                      <MoneyText value={totals.douyinAmount} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={6} align="right">
                      <MoneyText value={totals.onlineGroupTotal} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={7} align="right">
                      <MoneyText value={totals.netFeeTotal} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={8} align="right">
                      <MoneyText value={totals.noodleSausageTissue} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={9} align="right">
                      <MoneyText value={totals.snacks} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={10} align="right">
                      <MoneyText value={totals.fridgeDrinks} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={11} align="right">
                      <MoneyText value={totals.homemadeGoods} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={12} align="right">
                      <MoneyText value={totals.friedRiceBowls} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={13} align="right">
                      <MoneyText value={totals.iceCream} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={14} align="right">
                      <MoneyText value={totals.errandCigaretteBetelnut} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={15} align="right">
                      <MoneyText value={totals.waterBarTea} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={16} align="right">
                      <MoneyText value={totals.goodsPrize} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={17} align="right">
                      <MoneyText value={totals.goodsVoucherDeduction} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={18} align="right">
                      <MoneyText value={totals.normalGoodsTotal} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={19} align="right">
                      <MoneyText value={totals.customPeripherals} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={20} align="right">
                      <MoneyText value={totals.goodsTotal} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={21} align="right">
                      <MoneyText value={totals.totalRevenue} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={22} align="right">
                      <MoneyText value={totals.voucherGiftAmount} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={23} align="right">
                      <MoneyText value={totals.thirdPartyTotal} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={24} align="right">
                      <MoneyText value={totals.cashShouldDeposit} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={25} align="right">
                      <MoneyText value={totals.bossReward} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={26} align="right">
                      <MoneyText value={totals.rechargeGift} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={27} align="right">
                      <MoneyText value={totals.netFeeGrandTotal} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={28} align="right">
                      <MoneyText value={totals.netFeeConsumption} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={29} align="right">
                      {formatInteger(totals.onlineCount)}
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={30} align="right">
                      {formatPlainDecimal(totals.onlineDuration)}
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={31} align="right">
                      {formatInteger(totals.drinkCups)}
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={32} align="right">
                      {formatInteger(totals.newMembers)}
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={33} align="right">
                      {formatPercent(totals.orderRate)}
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={34} align="right">
                      {formatPlainDecimal(totals.avgDuration)}
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={35} align="right">
                      <MoneyText value={totals.avgSpendPerPerson} currency={false} strong />
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={36} align="right">
                      {formatPercent(totals.avgOccupancyRate)}
                    </Table.Summary.Cell>
                    <Table.Summary.Cell index={37} align="right">
                      <MoneyText value={totals.avgRevenuePerSeat} currency={false} strong />
                    </Table.Summary.Cell>
                  </Table.Summary.Row>
                </Table.Summary>
              )}
            />
          </Card>
        </>
      ) : null}
    </Space>
  );
}
