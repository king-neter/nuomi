import { useCallback, useEffect, useState } from 'react';
import {
  AppstoreOutlined,
  AuditOutlined,
  BarChartOutlined,
  DatabaseOutlined,
  DollarOutlined,
  ReloadOutlined,
  RiseOutlined,
  SafetyOutlined,
  ShopOutlined,
  ShoppingOutlined,
  TeamOutlined,
  UsergroupAddOutlined,
  WalletOutlined,
  WarningOutlined,
} from '@ant-design/icons';
import {
  Alert,
  Badge,
  Button,
  Card,
  Col,
  Descriptions,
  Empty,
  Row,
  Space,
  Spin,
  Statistic,
  Table,
  Tag,
  Typography,
} from 'antd';
import type { ColumnsType } from 'antd/es/table';
import { useNavigate } from 'react-router-dom';
import {
  fetchOverviewReport,
  type DailyRecordDto,
  type OverviewReportResponse,
} from '../api/business';
import { fetchDashboardSummary } from '../api/dashboard';
import { fetchHealth, type HealthResponse } from '../api/health';
import type { AuditLogDto, DashboardSummaryResponse, StoreSummaryItem } from '../api/types';
import { DailyStatusTag } from '../components/DailyStatusTag';
import { MoneyText } from '../components/MoneyText';
import { MonthSelector } from '../components/MonthSelector';
import { RevenueTrendChart } from '../components/RevenueTrendChart';
import { useAuth } from '../stores/authContext';
import {
  DEFAULT_BUSINESS_MONTH,
  formatInteger,
  formatPercent,
  formatPlainDecimal,
  getDailyAnomalies,
  isNegativeDecimal,
} from '../utils/business';
import { formatDateTime, getErrorMessage } from '../utils/format';
import '../styles/business.css';

function isHealthyStatus(value?: string | null): boolean {
  if (!value) {
    return false;
  }
  const normalized = value.toLowerCase();
  return normalized === 'ok' || normalized === 'up' || normalized === 'healthy' || normalized === 'connected';
}

function renderHealthTag(label: string, status?: string | null) {
  if (!status) {
    return <Tag>未知</Tag>;
  }
  const ok = isHealthyStatus(status);
  return (
    <Badge
      status={ok ? 'success' : 'error'}
      text={
        <Space size={6}>
          <span>{label}</span>
          <Tag color={ok ? 'success' : 'error'} style={{ marginInlineEnd: 0 }}>
            {status}
          </Tag>
        </Space>
      }
    />
  );
}

function isStoreActive(status: number | string): boolean {
  return status === 1 || status === '1' || status === 'ACTIVE' || status === 'active';
}

export function DashboardPage() {
  const navigate = useNavigate();
  const { user, hasPermission } = useAuth();
  const isSuperAdmin = (user?.roles ?? []).some((r) => r.roleCode === 'SUPER_ADMIN');
  const canViewReports =
    hasPermission('business:report:daily') || hasPermission('business:report:monthly');
  const canReview =
    hasPermission('business:daily:approve') || hasPermission('business:daily:reject');

  const [month, setMonth] = useState<string>(DEFAULT_BUSINESS_MONTH);
  const [overview, setOverview] = useState<OverviewReportResponse | null>(null);
  const [overviewError, setOverviewError] = useState<string | null>(null);
  const [overviewLoading, setOverviewLoading] = useState(canViewReports);

  const [summary, setSummary] = useState<DashboardSummaryResponse | null>(null);
  const [health, setHealth] = useState<HealthResponse | null>(null);
  const [summaryError, setSummaryError] = useState<string | null>(null);
  const [summaryLoading, setSummaryLoading] = useState(true);

  const loadOverview = useCallback(async (targetMonth: string) => {
    if (!canViewReports) {
      setOverview(null);
      setOverviewError(null);
      setOverviewLoading(false);
      return;
    }
    setOverviewLoading(true);
    setOverviewError(null);
    try {
      const res = await fetchOverviewReport(targetMonth);
      setOverview(res);
    } catch (err) {
      setOverviewError(getErrorMessage(err, '获取营业经营数据失败'));
    } finally {
      setOverviewLoading(false);
    }
  }, [canViewReports]);

  const loadSystemSummary = useCallback(async () => {
    setSummaryLoading(true);
    setSummaryError(null);
    try {
      const [summaryRes, healthRes] = await Promise.all([
        fetchDashboardSummary(),
        isSuperAdmin ? fetchHealth().catch(() => null) : Promise.resolve(null),
      ]);
      setSummary(summaryRes);
      setHealth(healthRes);
    } catch (err) {
      setSummaryError(getErrorMessage(err, '获取系统运行总览失败'));
    } finally {
      setSummaryLoading(false);
    }
  }, [isSuperAdmin]);

  useEffect(() => {
    if (!canViewReports) {
      return;
    }
    let active = true;
    fetchOverviewReport(month)
      .then((res) => {
        if (!active) {
          return;
        }
        setOverview(res);
        setOverviewError(null);
      })
      .catch((err: unknown) => {
        if (active) {
          setOverviewError(getErrorMessage(err, '获取营业经营数据失败'));
        }
      })
      .finally(() => {
        if (active) {
          setOverviewLoading(false);
        }
      });
    return () => {
      active = false;
    };
  }, [month, canViewReports]);

  useEffect(() => {
    let active = true;
    Promise.all([
      fetchDashboardSummary(),
      isSuperAdmin ? fetchHealth().catch(() => null) : Promise.resolve(null),
    ])
      .then(([summaryRes, healthRes]) => {
        if (!active) {
          return;
        }
        setSummary(summaryRes);
        setHealth(healthRes);
        setSummaryError(null);
      })
      .catch((err: unknown) => {
        if (active) {
          setSummaryError(getErrorMessage(err, '获取系统运行总览失败'));
        }
      })
      .finally(() => {
        if (active) {
          setSummaryLoading(false);
        }
      });
    return () => {
      active = false;
    };
  }, [isSuperAdmin]);

  const handleRefreshAll = () => {
    void loadOverview(month);
    void loadSystemSummary();
  };

  const pendingColumns: ColumnsType<DailyRecordDto> = [
    {
      title: '营业日期',
      dataIndex: 'businessDate',
      key: 'businessDate',
      width: 120,
      render: (date: string, record) => {
        const hasAnomaly = getDailyAnomalies(record).length > 0;
        return (
          <Space size={4}>
            <Typography.Text strong className="tabular">
              {date}
            </Typography.Text>
            {hasAnomaly && <WarningOutlined style={{ color: 'var(--danger)' }} />}
          </Space>
        );
      },
    },
    {
      title: '状态',
      dataIndex: 'status',
      key: 'status',
      width: 90,
      render: (status: string) => <DailyStatusTag status={status} />,
    },
    {
      title: '营业总收入',
      key: 'totalRevenue',
      align: 'right',
      render: (_, r) => <MoneyText value={r.calculated.totalRevenue} strong />,
    },
    {
      title: '现金应存',
      key: 'cashShouldDeposit',
      align: 'right',
      render: (_, r) => <MoneyText value={r.calculated.cashShouldDeposit} strong />,
    },
    {
      title: '提交人',
      key: 'creator',
      render: (_, r) => r.createdByName || r.submittedBy || '-',
    },
  ];

  const storeColumns: ColumnsType<StoreSummaryItem> = [
    {
      title: '门店编码',
      dataIndex: 'storeCode',
      key: 'storeCode',
      render: (code: string) => <Typography.Text code>{code}</Typography.Text>,
    },
    {
      title: '门店名称',
      dataIndex: 'storeName',
      key: 'storeName',
    },
    {
      title: '状态',
      dataIndex: 'status',
      key: 'status',
      width: 100,
      render: (status: number | string) =>
        isStoreActive(status) ? <Tag color="success">营业中</Tag> : <Tag color="default">停用</Tag>,
    },
  ];

  const auditColumns: ColumnsType<AuditLogDto> = [
    {
      title: '时间',
      dataIndex: 'createdAt',
      key: 'createdAt',
      width: 180,
      render: (value: string) => formatDateTime(value),
    },
    {
      title: '操作人',
      key: 'actorDisplayName',
      width: 130,
      render: (_, r) => r.actorDisplayName || r.actorUsername || '系统',
    },
    {
      title: '动作',
      dataIndex: 'action',
      key: 'action',
      width: 180,
      render: (value: string) => <Tag color="blue">{value}</Tag>,
    },
    {
      title: '资源类型',
      dataIndex: 'resourceType',
      key: 'resourceType',
      width: 140,
    },
    {
      title: '资源 ID',
      dataIndex: 'resourceId',
      key: 'resourceId',
      ellipsis: true,
      render: (value: string | null) =>
        value ? <Typography.Text code>{value}</Typography.Text> : '-',
    },
  ];

  const loading = overviewLoading || summaryLoading;

  return (
    <Space orientation="vertical" size="large" style={{ width: '100%' }}>
      <div
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: overview ? 'space-between' : 'flex-end',
          flexWrap: 'wrap',
          gap: 12,
        }}
      >
        {overview && (
          <Tag color="blue" style={{ marginInlineEnd: 0 }}>
            {overview.storeName} · {overview.seatCount} 座
          </Tag>
        )}
        <Space wrap>
          <MonthSelector value={month} onChange={setMonth} />
          <Button icon={<ReloadOutlined />} onClick={handleRefreshAll} loading={loading}>
            刷新数据
          </Button>
        </Space>
      </div>

      {/* 统计口径提示 */}
      {overview && (
        <Alert
          type={overview.pendingDays > 0 ? 'info' : 'success'}
          showIcon
          title={`仅统计已审核 APPROVED/LOCKED 数据，当前已审核 ${overview.approvedDays} 天 / 待审核 ${overview.pendingDays} 天`}
          action={
            <Space size={8}>
              {overview.pendingDays > 0 && canReview && (
                <Button
                  size="small"
                  type="primary"
                  onClick={() => navigate('/business/reviews')}
                >
                  去审核 ({overview.pendingDays})
                </Button>
              )}
              <Button size="small" onClick={() => navigate('/business/reports')}>
                查看月报
              </Button>
            </Space>
          }
        />
      )}

      {overviewError && (
        <Alert
          type="error"
          showIcon
          title="加载营业经营指标失败"
          description={overviewError}
          action={
            <Button size="small" onClick={() => void loadOverview(month)}>
              重试
            </Button>
          }
        />
      )}

      {/* 核心营业指标卡片 */}
      {overviewLoading && !overview ? (
        <Card style={{ textAlign: 'center', padding: 48 }}>
          <Spin size="large" description="正在加载营业经营看板..." />
        </Card>
      ) : overview ? (
        <>
          <Row gutter={[16, 16]}>
            <Col xs={24} sm={12} lg={6}>
              <Card className="kpi-card kpi-card--primary">
                <Statistic
                  title="月总营业收入"
                  value={formatPlainDecimal(overview.totalRevenue)}
                  prefix={<DollarOutlined />}
                  suffix="元"
                  styles={{ content: { fontVariantNumeric: 'tabular-nums' } }}
                />
              </Card>
            </Col>
            <Col xs={24} sm={12} lg={6}>
              <Card className="kpi-card kpi-card--net">
                <Statistic
                  title="网费总收入"
                  value={formatPlainDecimal(overview.netFeeTotal)}
                  prefix={<BarChartOutlined />}
                  suffix="元"
                  styles={{ content: { fontVariantNumeric: 'tabular-nums', color: 'var(--brand-600)' } }}
                />
              </Card>
            </Col>
            <Col xs={24} sm={12} lg={6}>
              <Card className="kpi-card kpi-card--goods">
                <Statistic
                  title="商品总收入"
                  value={formatPlainDecimal(overview.goodsTotal)}
                  prefix={<ShoppingOutlined />}
                  suffix="元"
                  styles={{ content: { fontVariantNumeric: 'tabular-nums', color: 'var(--amber-700)' } }}
                />
              </Card>
            </Col>
            <Col xs={24} sm={12} lg={6}>
              <Card
                className={`kpi-card ${isNegativeDecimal(overview.cashShouldDeposit) ? 'kpi-card--danger' : 'kpi-card--cash'}`}
              >
                <Statistic
                  title="现金应存"
                  value={formatPlainDecimal(overview.cashShouldDeposit)}
                  prefix={<WalletOutlined />}
                  suffix="元"
                  styles={{
                    content: {
                      fontVariantNumeric: 'tabular-nums',
                      color: isNegativeDecimal(overview.cashShouldDeposit) ? 'var(--danger)' : undefined,
                    },
                  }}
                />
              </Card>
            </Col>
            <Col xs={24} sm={12} lg={6}>
              <Card className="kpi-card kpi-card--ops">
                <Statistic
                  title="上机人次"
                  value={formatInteger(overview.onlineCount)}
                  prefix={<UsergroupAddOutlined />}
                  suffix="人次"
                  styles={{ content: { fontVariantNumeric: 'tabular-nums' } }}
                />
              </Card>
            </Col>
            <Col xs={24} sm={12} lg={6}>
              <Card className="kpi-card kpi-card--ops">
                <Statistic
                  title="客单价"
                  value={formatPlainDecimal(overview.avgSpendPerPerson)}
                  prefix="¥"
                  styles={{ content: { fontVariantNumeric: 'tabular-nums' } }}
                />
              </Card>
            </Col>
            <Col xs={24} sm={12} lg={6}>
              <Card className="kpi-card kpi-card--ops">
                <Statistic
                  title="平均上座率"
                  value={formatPercent(overview.avgOccupancyRate)}
                  prefix={<RiseOutlined />}
                  styles={{ content: { fontVariantNumeric: 'tabular-nums' } }}
                />
              </Card>
            </Col>
            <Col xs={24} sm={12} lg={6}>
              <Card className="kpi-card kpi-card--ops">
                <Statistic
                  title="平均机效"
                  value={formatPlainDecimal(overview.avgRevenuePerSeat)}
                  prefix="¥"
                  suffix="/座·日"
                  styles={{ content: { fontVariantNumeric: 'tabular-nums' } }}
                />
              </Card>
            </Col>
          </Row>

          {/* 每日趋势图 + 辅助指标 */}
          <Card
            title={`${overview.month} 每日营收趋势（网费总收入 + 商品总收入 = 总营业收入）`}
            extra={
              <Space size={16} wrap>
                <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                  网费消费：<MoneyText value={overview.netFeeConsumption} />
                </Typography.Text>
                <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                  新增会员：{formatInteger(overview.newMembers)} 人
                </Typography.Text>
                <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                  平均点单率：{formatPercent(overview.avgOrderRate)}
                </Typography.Text>
                <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                  人均时长：{formatPlainDecimal(overview.avgDuration)} h
                </Typography.Text>
              </Space>
            }
          >
            <RevenueTrendChart
              items={overview.trends}
              totalNetFee={overview.netFeeTotal}
              totalGoods={overview.goodsTotal}
              totalRevenue={overview.totalRevenue}
            />
          </Card>

          {/* 待审核快捷入口 */}
          <Card
            title={
              <Space size={8}>
                <AuditOutlined />
                <span>待审核日报快捷入口</span>
                <Tag color={overview.pendingReviews.length > 0 ? 'processing' : 'default'}>
                  {overview.pendingReviews.length} 条
                </Tag>
              </Space>
            }
            extra={
              <Space size={8}>
                <Button type="link" onClick={() => navigate('/business/dailies')}>
                  营业日报
                </Button>
                <Button type="link" onClick={() => navigate('/business/reviews')}>
                  进入审核工作台
                </Button>
              </Space>
            }
          >
            <Table<DailyRecordDto>
              rowKey="id"
              columns={pendingColumns}
              dataSource={overview.pendingReviews}
              pagination={false}
              size="small"
              scroll={{ x: 640 }}
              locale={{ emptyText: <Empty description={`${month} 当前无待审核日报`} /> }}
            />
          </Card>
        </>
      ) : null}

      {/* 系统资源与基础设施健康状态 */}
      {summaryError && (
        <Alert
          type="error"
          showIcon
          title="加载系统运行状态失败"
          description={summaryError}
          action={
            <Button size="small" onClick={() => void loadSystemSummary()}>
              重试
            </Button>
          }
        />
      )}

      {summary ? (
        <>
          <Row gutter={[16, 16]}>
            <Col xs={24} sm={12} lg={6}>
              <Card>
                <Statistic
                  title="门店总数"
                  value={summary.storeCount}
                  prefix={<ShopOutlined />}
                />
              </Card>
            </Col>
            <Col xs={24} sm={12} lg={6}>
              <Card>
                <Statistic
                  title="活跃用户 / 总用户"
                  value={summary.activeUserCount}
                  suffix={`/ ${summary.totalUserCount}`}
                  prefix={<TeamOutlined />}
                />
              </Card>
            </Col>
            <Col xs={24} sm={12} lg={6}>
              <Card>
                <Statistic
                  title="角色 / 权限编码"
                  value={summary.roleCount}
                  suffix={`/ ${summary.permissionCount}`}
                  prefix={<SafetyOutlined />}
                />
              </Card>
            </Col>
            <Col xs={24} sm={12} lg={6}>
              <Card>
                <Statistic
                  title="近期审计记录"
                  value={summary.recentAuditCount}
                  prefix={<AuditOutlined />}
                />
              </Card>
            </Col>
          </Row>

          <Row gutter={[16, 16]}>
            {isSuperAdmin && (
              <Col xs={24} lg={10}>
                <Card
                  title={
                    <Space size={8}>
                      <DatabaseOutlined />
                      <span>基础设施健康状态</span>
                    </Space>
                  }
                  style={{ height: '100%' }}
                >
                  <Descriptions
                    column={1}
                    bordered
                    size="small"
                    items={[
                      {
                        key: 'pg',
                        label: 'PostgreSQL 数据库',
                        children: renderHealthTag('DB', summary.databaseStatus),
                      },
                      {
                        key: 'redis',
                        label: 'Redis 缓存',
                        children: renderHealthTag('Redis', summary.redisStatus),
                      },
                      {
                        key: 'adminMenus',
                        label: '管理后台菜单数',
                        children: (
                          <Space size={6}>
                            <AppstoreOutlined />
                            <span>{summary.adminMenuCount} 项</span>
                          </Space>
                        ),
                      },
                      {
                        key: 'miniappMenus',
                        label: '微信小程序菜单数',
                        children: (
                          <Space size={6}>
                            <AppstoreOutlined />
                            <span>{summary.miniappMenuCount} 项</span>
                          </Space>
                        ),
                      },
                      ...(health
                        ? [
                            {
                              key: 'service',
                              label: '后端服务',
                              children: health.service,
                            },
                            {
                              key: 'time',
                              label: '服务端时间',
                              children: formatDateTime(health.timestamp),
                            },
                          ]
                        : []),
                    ]}
                  />
                </Card>
              </Col>
            )}

            <Col xs={24} lg={isSuperAdmin ? 14 : 24}>
              <Card
                title={
                  <Space size={8}>
                    <ShopOutlined />
                    <span>门店列表</span>
                  </Space>
                }
                style={{ height: '100%' }}
              >
                <Table<StoreSummaryItem>
                  rowKey="id"
                  columns={storeColumns}
                  dataSource={summary.stores}
                  pagination={false}
                  size="small"
                  locale={{ emptyText: <Empty description="暂无门店数据" /> }}
                />
              </Card>
            </Col>
          </Row>

          <Card
            title="最新操作审计记录"
            extra={
              hasPermission('system:role:list') ? (
                <Button type="link" onClick={() => navigate('/system/audits')}>
                  查看全部审计
                </Button>
              ) : null
            }
          >
            <Table<AuditLogDto>
              rowKey="id"
              columns={auditColumns}
              dataSource={summary.recentAudits}
              pagination={false}
              size="small"
              scroll={{ x: 760 }}
              locale={{ emptyText: <Empty description="暂无审计记录" /> }}
            />
          </Card>
        </>
      ) : null}
    </Space>
  );
}
