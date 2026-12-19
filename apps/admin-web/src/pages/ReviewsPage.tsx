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
  Segmented,
  Space,
  Table,
  Tag,
  Typography,
} from 'antd';
import type { ColumnsType } from 'antd/es/table';
import {
  approveDaily,
  fetchDailies,
  fetchDailyDetail,
  rejectDaily,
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
  const { hasPermission } = useAuth();

  const canApprove = hasPermission(PERMISSIONS.BUSINESS_DAILY_APPROVE);
  const canReject = hasPermission(PERMISSIONS.BUSINESS_DAILY_REJECT);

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
      render: (date: string) => <Typography.Text strong className="nbs-tabular">{date}</Typography.Text>,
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
            {pending && canApprove && (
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
            {pending && canReject && (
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

      <Card>
        <Table<DailyRecordDto>
          rowKey="id"
          columns={columns}
          dataSource={items}
          loading={loading}
          scroll={{ x: 1460 }}
          rowClassName={(record) => (getDailyAnomalies(record).length > 0 ? 'nbs-anomaly-row' : '')}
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
          detailRecord && detailRecord.status === 'PENDING_REVIEW' ? (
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
    </Space>
  );
}
