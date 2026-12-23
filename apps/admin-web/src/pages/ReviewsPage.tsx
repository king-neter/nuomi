import { useCallback, useEffect, useState } from 'react';
import {
  CheckCircleOutlined,
  CloseCircleOutlined,
  EyeOutlined,
  ReloadOutlined,
  WarningOutlined,
} from '@ant-design/icons';
import {
  Alert,
  App,
  Button,
  Card,
  Drawer,
  Empty,
  Form,
  Input,
  Modal,
  Popconfirm,
  Segmented,
  Space,
  Table,
  Tabs,
  Tag,
  Typography,
} from 'antd';
import type { ColumnsType } from 'antd/es/table';
import {
  approveCorrection,
  approveDaily,
  fetchCorrections,
  fetchDailies,
  fetchDailyDetail,
  rejectCorrection,
  rejectDaily,
  type AdjustmentItemDto,
  type DailyRecordDto,
} from '../api/business';
import { DailyDetailContent } from '../components/DailyDetailContent';
import { DailyStatusTag } from '../components/DailyStatusTag';
import { MoneyText } from '../components/MoneyText';
import { MonthSelector } from '../components/MonthSelector';
import { PERMISSIONS } from '../permissions/registry';
import { useAuth } from '../stores/authContext';
import {
  DEFAULT_BUSINESS_MONTH,
  getDailyAnomalies,
  getSourceTypeLabel,
} from '../utils/business';
import { formatDateTime, getErrorMessage } from '../utils/format';
import '../styles/business.css';

interface ReviewCommentForm {
  comment?: string;
}

interface RejectCommentForm {
  comment: string;
}

const QUEUE_OPTIONS = [
  { label: '待审核', value: 'PENDING_REVIEW' },
  { label: '全部状态', value: '' },
  { label: '已通过', value: 'APPROVED' },
  { label: '已驳回', value: 'REJECTED' },
];

export function ReviewsPage() {
  const { message, modal } = App.useApp();
  const { user, hasPermission } = useAuth();
  const isSuperAdmin = (user?.roles ?? []).some((r) => r.roleCode === 'SUPER_ADMIN');

  const canApprove = !isSuperAdmin && hasPermission(PERMISSIONS.BUSINESS_DAILY_APPROVE);
  const canReject = !isSuperAdmin && hasPermission(PERMISSIONS.BUSINESS_DAILY_REJECT);
  const canCorrect = !isSuperAdmin && hasPermission(PERMISSIONS.BUSINESS_DAILY_CORRECT);
  const isSelfSubmitted = (record: DailyRecordDto) =>
    Boolean(user?.id && record.submittedBy === user.id);

  const [activeTab, setActiveTab] = useState<'dailies' | 'corrections'>('dailies');
  const [month, setMonth] = useState<string>(DEFAULT_BUSINESS_MONTH);
  const [statusFilter, setStatusFilter] = useState<string>('PENDING_REVIEW');
  const [items, setItems] = useState<DailyRecordDto[]>([]);
  const [total, setTotal] = useState(0);
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(31);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  const [detailRecord, setDetailRecord] = useState<DailyRecordDto | null>(null);
  const [detailLoading, setDetailLoading] = useState(false);

  const [approveTarget, setApproveTarget] = useState<DailyRecordDto | null>(null);
  const [approving, setApproving] = useState(false);
  const [approveForm] = Form.useForm<ReviewCommentForm>();

  const [rejectTarget, setRejectTarget] = useState<DailyRecordDto | null>(null);
  const [rejecting, setRejecting] = useState(false);
  const [rejectForm] = Form.useForm<RejectCommentForm>();

  const [corrections, setCorrections] = useState<AdjustmentItemDto[]>([]);
  const [correctionsLoading, setCorrectionsLoading] = useState(false);
  const [correctionStatus, setCorrectionStatus] = useState<string>('PENDING');
  const [rejectAdjTarget, setRejectAdjTarget] = useState<AdjustmentItemDto | null>(null);
  const [rejectingAdj, setRejectingAdj] = useState(false);
  const [rejectAdjForm] = Form.useForm<{ reason: string }>();

  const loadCorrections = useCallback(async (status: string) => {
    setCorrectionsLoading(true);
    try {
      const res = await fetchCorrections(status || undefined);
      setCorrections(res.items);
    } catch (err) {
      message.error(getErrorMessage(err, '获取更正申请列表失败'));
    } finally {
      setCorrectionsLoading(false);
    }
  }, [message]);

  useEffect(() => {
    if (activeTab !== 'corrections') {
      return;
    }
    let active = true;
    fetchCorrections(correctionStatus || undefined)
      .then((res) => {
        if (active) {
          setCorrections(res.items);
        }
      })
      .catch((err: unknown) => {
        if (active) {
          message.error(getErrorMessage(err, '获取更正申请列表失败'));
        }
      });
    return () => {
      active = false;
    };
  }, [activeTab, correctionStatus, message]);

  const handleApproveCorrection = async (record: AdjustmentItemDto) => {
    setActionError(null);
    try {
      await approveCorrection(record.id);
      message.success(`更正申请（${record.businessDate ?? record.dailyId}）已审批通过并原子生效`);
      await loadCorrections(correctionStatus);
    } catch (err) {
      showBackendError('更正审批通过失败', err);
    }
  };

  const handleConfirmRejectCorrection = async () => {
    if (!rejectAdjTarget) {
      return;
    }
    const values = await rejectAdjForm.validateFields();
    setRejectingAdj(true);
    setActionError(null);
    try {
      await rejectCorrection(rejectAdjTarget.id, values.reason.trim());
      message.success('更正申请已驳回');
      setRejectAdjTarget(null);
      await loadCorrections(correctionStatus);
    } catch (err) {
      setRejectAdjTarget(null);
      showBackendError('更正审批驳回失败', err);
    } finally {
      setRejectingAdj(false);
    }
  };

  const loadQueue = useCallback(
    async (nextMonth: string, nextStatus: string, nextPage: number, nextPageSize: number) => {
      setLoading(true);
      setError(null);
      try {
        const res = await fetchDailies({
          month: nextMonth,
          status: nextStatus || undefined,
          page: nextPage,
          pageSize: nextPageSize,
        });
        setItems(res.items);
        setTotal(res.total);
        setPage(res.page);
        setPageSize(res.pageSize);
      } catch (err) {
        setError(getErrorMessage(err, '获取审核队列失败'));
      } finally {
        setLoading(false);
      }
    },
    [],
  );

  useEffect(() => {
    let active = true;
    fetchDailies({
      month,
      status: statusFilter || undefined,
      page,
      pageSize,
    })
      .then((res) => {
        if (!active) {
          return;
        }
        setItems(res.items);
        setTotal(res.total);
        setPage(res.page);
        setPageSize(res.pageSize);
        setError(null);
      })
      .catch((err: unknown) => {
        if (active) {
          setError(getErrorMessage(err, '获取审核队列失败'));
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
  }, [month, statusFilter, page, pageSize]);

  const showBackendError = (title: string, err: unknown) => {
    const msg = getErrorMessage(err, title);
    setActionError(msg);
    modal.error({
      title,
      content: msg,
      okText: '我知道了',
    });
  };

  const openDetail = async (record: DailyRecordDto) => {
    setDetailRecord(record);
    setDetailLoading(true);
    try {
      const latest = await fetchDailyDetail(record.id);
      setDetailRecord(latest);
    } catch {
      // 保留列表项数据展示
    } finally {
      setDetailLoading(false);
    }
  };

  const openApproveModal = (record: DailyRecordDto) => {
    setApproveTarget(record);
    approveForm.resetFields();
  };

  const openRejectModal = (record: DailyRecordDto) => {
    setRejectTarget(record);
    rejectForm.resetFields();
  };

  const handleConfirmApprove = async () => {
    if (!approveTarget) {
      return;
    }
    const values = await approveForm.validateFields();
    setApproving(true);
    setActionError(null);
    try {
      const updated = await approveDaily(approveTarget.id, {
        version: approveTarget.version,
        comment: values.comment?.trim() || undefined,
      });
      message.success(`日报 ${updated.businessDate} 已审核通过`);
      setApproveTarget(null);
      if (detailRecord?.id === updated.id) {
        setDetailRecord(updated);
      }
      await loadQueue(month, statusFilter, page, pageSize);
    } catch (err) {
      setApproveTarget(null);
      showBackendError('审核通过失败', err);
    } finally {
      setApproving(false);
    }
  };

  const handleConfirmReject = async () => {
    if (!rejectTarget) {
      return;
    }
    const values = await rejectForm.validateFields();
    setRejecting(true);
    setActionError(null);
    try {
      const updated = await rejectDaily(rejectTarget.id, {
        version: rejectTarget.version,
        comment: values.comment.trim(),
      });
      message.success(`日报 ${updated.businessDate} 已驳回`);
      setRejectTarget(null);
      if (detailRecord?.id === updated.id) {
        setDetailRecord(updated);
      }
      await loadQueue(month, statusFilter, page, pageSize);
    } catch (err) {
      setRejectTarget(null);
      showBackendError('审核驳回失败', err);
    } finally {
      setRejecting(false);
    }
  };

  const columns: ColumnsType<DailyRecordDto> = [
    {
      title: '营业日期',
      dataIndex: 'businessDate',
      key: 'businessDate',
      width: 120,
      fixed: 'left',
      render: (date: string) => <Typography.Text strong className="tabular">{date}</Typography.Text>,
    },
    {
      title: '状态 / 来源',
      key: 'status',
      width: 165,
      render: (_, r) => (
        <Space size={4} wrap>
          <DailyStatusTag status={r.status} />
          <Tag style={{ marginInlineEnd: 0, fontSize: 11 }}>{getSourceTypeLabel(r.sourceType)}</Tag>
        </Space>
      ),
    },
    {
      title: '提交人 / 时间',
      key: 'submitter',
      width: 180,
      render: (_, r) => (
        <Space orientation="vertical" size={0}>
          <Typography.Text style={{ fontSize: 13 }}>
            {r.createdByName || r.submittedBy || '-'}
          </Typography.Text>
          <Typography.Text type="secondary" style={{ fontSize: 12 }}>
            {formatDateTime(r.submittedAt)}
          </Typography.Text>
        </Space>
      ),
    },
    {
      title: '网费总收入',
      key: 'netFeeTotal',
      width: 115,
      align: 'right',
      render: (_, r) => <MoneyText value={r.calculated.netFeeTotal} />,
    },
    {
      title: '商品总收入',
      key: 'goodsTotal',
      width: 115,
      align: 'right',
      render: (_, r) => <MoneyText value={r.calculated.goodsTotal} />,
    },
    {
      title: '营业总收入',
      key: 'totalRevenue',
      width: 120,
      align: 'right',
      render: (_, r) => <MoneyText value={r.calculated.totalRevenue} strong />,
    },
    {
      title: '现金应存',
      key: 'cashShouldDeposit',
      width: 115,
      align: 'right',
      render: (_, r) => <MoneyText value={r.calculated.cashShouldDeposit} strong />,
    },
    {
      title: '异常提示',
      key: 'anomalies',
      width: 220,
      render: (_, r) => {
        const anomalies = getDailyAnomalies(r);
        if (anomalies.length === 0) {
          return <Typography.Text type="secondary">无异常</Typography.Text>;
        }
        return (
          <Space orientation="vertical" size={2}>
            {anomalies.map((a) => (
              <Tag
                key={a.field}
                color="error"
                icon={<WarningOutlined />}
                style={{ marginInlineEnd: 0, whiteSpace: 'normal' }}
              >
                {a.label}
              </Tag>
            ))}
          </Space>
        );
      },
    },
    {
      title: '审核历史',
      key: 'reviews',
      width: 110,
      render: (_, r) => <Typography.Text type="secondary">{r.reviews.length} 条记录</Typography.Text>,
    },
    {
      title: '操作',
      key: 'actions',
      width: 220,
      fixed: 'right',
      render: (_, record) => {
        const pending = record.status === 'PENDING_REVIEW';
        return (
          <Space size={2} wrap>
            <Button
              type="link"
              size="small"
              icon={<EyeOutlined />}
              onClick={() => void openDetail(record)}
            >
              详情
            </Button>
            {pending && canApprove && !isSelfSubmitted(record) && (
              <Button
                type="link"
                size="small"
                style={{ color: '#389e0d' }}
                icon={<CheckCircleOutlined />}
                onClick={() => openApproveModal(record)}
              >
                通过
              </Button>
            )}
            {pending && canReject && !isSelfSubmitted(record) && (
              <Button
                type="link"
                size="small"
                danger
                icon={<CloseCircleOutlined />}
                onClick={() => openRejectModal(record)}
              >
                驳回
              </Button>
            )}
          </Space>
        );
      },
    },
  ];

  return (
    <Space orientation="vertical" size="large" style={{ width: '100%' }}>
      <div
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          flexWrap: 'wrap',
          gap: 12,
        }}
      >
        <div>
          <Typography.Title level={4} style={{ margin: 0 }}>
            审核工作台
          </Typography.Title>
          <Typography.Text type="secondary">
            核对营业日报现金应存与异常负数提示，系统严格执行“禁止自审”规则
          </Typography.Text>
        </div>
        <Space wrap>
          <Segmented
            value={statusFilter}
            options={QUEUE_OPTIONS}
            onChange={(val) => {
              setStatusFilter(String(val));
              setPage(1);
            }}
          />
          <MonthSelector
            value={month}
            onChange={(next) => {
              setMonth(next);
              setPage(1);
            }}
          />
          <Button
            icon={<ReloadOutlined />}
            loading={loading}
            onClick={() => void loadQueue(month, statusFilter, page, pageSize)}
          >
            刷新
          </Button>
        </Space>
      </div>

      {actionError && (
        <Alert
          type="error"
          showIcon
          closable
          onClose={() => setActionError(null)}
          title="审核操作未完成"
          description={actionError}
        />
      )}

      {isSuperAdmin && (
        <Alert
          type="info"
          showIcon
          title="系统超级管理员为只读查看模式：可浏览审核队列与更正申请，禁止执行通过或驳回操作。"
        />
      )}

      {error && (
        <Alert
          type="error"
          showIcon
          title="加载审核队列失败"
          description={error}
          action={
            <Button size="small" onClick={() => void loadQueue(month, statusFilter, page, pageSize)}>
              重试
            </Button>
          }
        />
      )}

      <Tabs
        activeKey={activeTab}
        onChange={(key) => setActiveTab(key as 'dailies' | 'corrections')}
        items={[
          {
            key: 'dailies',
            label: '日报审核队列',
            children: (
              <Card>
                <Table<DailyRecordDto>
                  rowKey="id"
                  columns={columns}
                  dataSource={items}
                  loading={loading}
                  scroll={{ x: 1460 }}
                  rowClassName={(record) => (getDailyAnomalies(record).length > 0 ? 'anomaly-row' : '')}
                  locale={{
                    emptyText: (
                      <Empty
                        description={
                          statusFilter === 'PENDING_REVIEW'
                            ? `${month} 当前无待审核日报`
                            : `${month} 暂无符合条件的日报记录`
                        }
                      />
                    ),
                  }}
                  pagination={{
                    current: page,
                    pageSize,
                    total,
                    showSizeChanger: true,
                    pageSizeOptions: [15, 31, 50],
                    showTotal: (count) => `共 ${count} 条记录`,
                    onChange: (nextPage, nextPageSize) => {
                      setPage(nextPage);
                      setPageSize(nextPageSize);
                    },
                  }}
                />
              </Card>
            ),
          },
          {
            key: 'corrections',
            label: '更正申请审批',
            children: (
              <Card
                extra={
                  <Space>
                    <Segmented
                      value={correctionStatus}
                      options={[
                        { label: '待审批', value: 'PENDING' },
                        { label: '已通过', value: 'APPROVED' },
                        { label: '已驳回', value: 'REJECTED' },
                        { label: '全部', value: '' },
                      ]}
                      onChange={(val) => setCorrectionStatus(String(val))}
                    />
                    <Button
                      icon={<ReloadOutlined />}
                      loading={correctionsLoading}
                      onClick={() => void loadCorrections(correctionStatus)}
                    >
                      刷新
                    </Button>
                  </Space>
                }
              >
                <Table<AdjustmentItemDto>
                  rowKey="id"
                  loading={correctionsLoading}
                  dataSource={corrections}
                  scroll={{ x: 960 }}
                  locale={{ emptyText: <Empty description="暂无符合条件的更正申请" /> }}
                  columns={[
                    {
                      title: '营业日期',
                      dataIndex: 'businessDate',
                      key: 'businessDate',
                      width: 120,
                      render: (v: string | null) => v || '-',
                    },
                    {
                      title: '申请人',
                      dataIndex: 'requestedByName',
                      key: 'requestedByName',
                      width: 130,
                      render: (v: string | null, r) => v || r.requestedBy || '-',
                    },
                    {
                      title: '更正原因',
                      dataIndex: 'reason',
                      key: 'reason',
                      ellipsis: true,
                    },
                    {
                      title: '状态',
                      dataIndex: 'status',
                      key: 'status',
                      width: 100,
                      render: (s: string) => {
                        const color =
                          s === 'APPROVED' ? 'success' : s === 'REJECTED' ? 'error' : 'processing';
                        return <Tag color={color}>{s}</Tag>;
                      },
                    },
                    {
                      title: '申请时间',
                      dataIndex: 'createdAt',
                      key: 'createdAt',
                      width: 170,
                      render: (v: string) => formatDateTime(v),
                    },
                    {
                      title: '操作',
                      key: 'actions',
                      width: 170,
                      render: (_, r) =>
                        r.status === 'PENDING' && canCorrect ? (
                          <Space size={4}>
                            <Popconfirm
                              title="确认通过此更正申请？"
                              description="将原子更新正式日报并重算后端指标，禁止自审。"
                              onConfirm={() => void handleApproveCorrection(r)}
                            >
                              <Button type="link" size="small" style={{ color: '#389e0d' }}>
                                通过
                              </Button>
                            </Popconfirm>
                            <Button
                              type="link"
                              size="small"
                              danger
                              onClick={() => {
                                setRejectAdjTarget(r);
                                rejectAdjForm.resetFields();
                              }}
                            >
                              驳回
                            </Button>
                          </Space>
                        ) : (
                          <Typography.Text type="secondary">
                            {r.approvedByName || '-'}
                          </Typography.Text>
                        ),
                    },
                  ]}
                />
              </Card>
            ),
          },
        ]}
      />

      {/* 审核详情抽屉 */}
      <Drawer
        title={
          detailRecord ? (
            <Space size={8}>
              <span>审核详情 · {detailRecord.businessDate}</span>
              <DailyStatusTag status={detailRecord.status} />
            </Space>
          ) : (
            '审核详情'
          )
        }
        open={Boolean(detailRecord)}
        loading={detailLoading}
        onClose={() => setDetailRecord(null)}
        size="large"
        styles={{ wrapper: { maxWidth: 820, width: '100%' } }}
        extra={
          detailRecord && detailRecord.status === 'PENDING_REVIEW' && !isSelfSubmitted(detailRecord) ? (
            <Space>
              {canReject && (
                <Button
                  danger
                  icon={<CloseCircleOutlined />}
                  onClick={() => openRejectModal(detailRecord)}
                >
                  驳回
                </Button>
              )}
              {canApprove && (
                <Button
                  type="primary"
                  icon={<CheckCircleOutlined />}
                  onClick={() => openApproveModal(detailRecord)}
                >
                  通过
                </Button>
              )}
            </Space>
          ) : null
        }
      >
        {detailRecord && <DailyDetailContent record={detailRecord} />}
      </Drawer>

      {/* 审核通过弹窗 */}
      <Modal
        title={`审核通过 · ${approveTarget?.businessDate ?? ''}`}
        open={Boolean(approveTarget)}
        onCancel={() => setApproveTarget(null)}
        onOk={() => void handleConfirmApprove()}
        okText="确认通过"
        confirmLoading={approving}
        destroyOnHidden
      >
        {approveTarget && getDailyAnomalies(approveTarget).length > 0 && (
          <Alert
            type="warning"
            showIcon
            style={{ marginBottom: 12 }}
            title="该日报存在负数异常，请确认已核实线下凭证"
            description={getDailyAnomalies(approveTarget).map((a) => a.label).join('；')}
          />
        )}
        <Form<ReviewCommentForm> form={approveForm} layout="vertical">
          <Form.Item name="comment" label="审核意见（选填）">
            <Input.TextArea rows={3} maxLength={500} placeholder="可填写复核备注" />
          </Form.Item>
        </Form>
      </Modal>

      {/* 审核驳回弹窗 */}
      <Modal
        title={`审核驳回 · ${rejectTarget?.businessDate ?? ''}`}
        open={Boolean(rejectTarget)}
        onCancel={() => setRejectTarget(null)}
        onOk={() => void handleConfirmReject()}
        okText="确认驳回"
        okButtonProps={{ danger: true }}
        confirmLoading={rejecting}
        destroyOnHidden
      >
        <Form<RejectCommentForm> form={rejectForm} layout="vertical">
          <Form.Item
            name="comment"
            label="驳回原因"
            rules={[
              { required: true, message: '驳回时必须填写驳回原因' },
              { whitespace: true, message: '驳回原因不能为空白字符' },
            ]}
          >
            <Input.TextArea
              rows={4}
              maxLength={500}
              showCount
              placeholder="请明确指出需要修改的项目与原因，方便录入人修正后重新提交"
            />
          </Form.Item>
        </Form>
      </Modal>

      <Modal
        title={`驳回更正申请 · ${rejectAdjTarget?.businessDate ?? ''}`}
        open={Boolean(rejectAdjTarget)}
        onCancel={() => setRejectAdjTarget(null)}
        onOk={() => void handleConfirmRejectCorrection()}
        okText="确认驳回"
        okButtonProps={{ danger: true }}
        confirmLoading={rejectingAdj}
        destroyOnHidden
      >
        <Form<{ reason: string }> form={rejectAdjForm} layout="vertical">
          <Form.Item
            name="reason"
            label="驳回原因"
            rules={[
              { required: true, message: '驳回时必须填写原因' },
              { whitespace: true, message: '驳回原因不能为空白' },
            ]}
          >
            <Input.TextArea rows={3} maxLength={500} showCount placeholder="请填写驳回原因" />
          </Form.Item>
        </Form>
      </Modal>
    </Space>
  );
}
