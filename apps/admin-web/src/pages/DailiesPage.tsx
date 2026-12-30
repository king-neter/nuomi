import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  DownloadOutlined,
  EditOutlined,
  EyeOutlined,
  LockOutlined,
  PlusOutlined,
  ReloadOutlined,
  RollbackOutlined,
  SendOutlined,
  UnlockOutlined,
  WarningOutlined,
} from '@ant-design/icons';
import {
  Alert,
  App,
  Button,
  Card,
  Divider,
  Drawer,
  Empty,
  Form,
  Input,
  Modal,
  Popconfirm,
  Select,
  Space,
  Table,
  Tag,
  Tooltip,
  Typography,
} from 'antd';
import type { ColumnsType } from 'antd/es/table';
import {
  createDaily,
  createDailyCorrection,
  exportDailiesExcel,
  fetchDailies,
  fetchDailyDetail,
  fetchStores,
  lockDaily,
  submitDaily,
  unlockDaily,
  updateDaily,
  withdrawDaily,
  type DailyRawInputDto,
  type DailyRecordDto,
  type StoreItem,
} from '../api/business';
import { DailyDetailContent } from '../components/DailyDetailContent';
import { DailyInputFormFields } from '../components/DailyInputFormFields';
import { DailyStatusTag } from '../components/DailyStatusTag';
import { MoneyText } from '../components/MoneyText';
import { MonthSelector } from '../components/MonthSelector';
import { useDictData } from '../hooks/useDictData';
import { PERMISSIONS } from '../permissions/registry';
import { useAuth } from '../stores/authContext';
import {
  DAILY_STATUS_OPTIONS,
  DEFAULT_BUSINESS_MONTH,
  EMPTY_DAILY_INPUT,
  formatInteger,
  formatPercent,
  getDailyAnomalies,
  getDefaultBusinessDateForMonth,
  getSourceTypeLabel,
  normalizeDailyInputPayload,
  type DailyInputFieldKey,
} from '../utils/business';
import { getErrorMessage } from '../utils/format';
import '../styles/business.css';

interface DailyFormValues {
  storeId: string;
  businessDate: string;
  remark?: string;
  input: DailyRawInputDto;
}

interface CorrectionFormValues {
  reason: string;
  input: DailyRawInputDto;
}

function getInputRecord(input: DailyRawInputDto): Record<DailyInputFieldKey, string | number | null | undefined> {
  return input as unknown as Record<DailyInputFieldKey, string | number | null | undefined>;
}

export function DailiesPage() {
  const { message } = App.useApp();
  const { user, hasPermission } = useAuth();
  const { items: dailyStatusItems } = useDictData('daily_status');
  const statusFilterOptions =
    dailyStatusItems.length > 0
      ? [
          { label: '全部状态', value: '' },
          ...dailyStatusItems.map((item) => ({ label: item.itemLabel, value: item.itemValue })),
        ]
      : DAILY_STATUS_OPTIONS;
  const isSuperAdmin = (user?.roles ?? []).some((r) => r.roleCode === 'SUPER_ADMIN');

  const canCreate = !isSuperAdmin && hasPermission(PERMISSIONS.BUSINESS_DAILY_CREATE);
  const canUpdate = !isSuperAdmin && hasPermission(PERMISSIONS.BUSINESS_DAILY_UPDATE);
  const canSubmit = !isSuperAdmin && hasPermission(PERMISSIONS.BUSINESS_DAILY_SUBMIT);
  const canWithdraw = !isSuperAdmin && hasPermission(PERMISSIONS.BUSINESS_DAILY_WITHDRAW);
  const canCorrect = !isSuperAdmin && hasPermission(PERMISSIONS.BUSINESS_DAILY_CORRECT);
  const canApprove = !isSuperAdmin && hasPermission(PERMISSIONS.BUSINESS_DAILY_APPROVE);
  const canLock = canApprove || canCorrect;
  const isOwnRecord = (record: DailyRecordDto) =>
    Boolean(user?.id && record.createdBy === user.id);

  const [month, setMonth] = useState<string>(DEFAULT_BUSINESS_MONTH);
  const [statusFilter, setStatusFilter] = useState<string>('');
  const [storeIdFilter, setStoreIdFilter] = useState<string | undefined>(undefined);
  const [items, setItems] = useState<DailyRecordDto[]>([]);
  const [total, setTotal] = useState(0);
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(31);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [actingId, setActingId] = useState<string | null>(null);
  const [exporting, setExporting] = useState(false);

  const [stores, setStores] = useState<StoreItem[]>([]);
  const [editorOpen, setEditorOpen] = useState(false);
  const [editingRecord, setEditingRecord] = useState<DailyRecordDto | null>(null);
  const [saving, setSaving] = useState(false);
  const [form] = Form.useForm<DailyFormValues>();

  const [detailRecord, setDetailRecord] = useState<DailyRecordDto | null>(null);
  const [detailLoading, setDetailLoading] = useState(false);
  const [correctionOpen, setCorrectionOpen] = useState(false);
  const [correctionSubmitting, setCorrectionSubmitting] = useState(false);
  const [correctionForm] = Form.useForm<CorrectionFormValues>();
  const [unlockTarget, setUnlockTarget] = useState<DailyRecordDto | null>(null);
  const [unlocking, setUnlocking] = useState(false);
  const [unlockForm] = Form.useForm<{ comment: string }>();

  const loadDailies = useCallback(
    async (nextMonth: string, nextStatus: string, nextPage: number, nextPageSize: number) => {
      setLoading(true);
      setError(null);
      try {
        const res = await fetchDailies({
          month: nextMonth,
          status: nextStatus || undefined,
          storeId: storeIdFilter,
          page: nextPage,
          pageSize: nextPageSize,
        });
        setItems(res.items);
        setTotal(res.total);
        setPage(res.page);
        setPageSize(res.pageSize);
      } catch (err) {
        setError(getErrorMessage(err, '获取营业日报列表失败'));
      } finally {
        setLoading(false);
      }
    },
    [storeIdFilter],
  );

  useEffect(() => {
    let active = true;
    fetchStores()
      .then((res) => {
        if (active) {
          setStores(res.items);
        }
      })
      .catch(() => {
        // 门店加载失败时在打开新建表单时提示
      });
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    let active = true;
    fetchDailies({
      month,
      status: statusFilter || undefined,
      storeId: storeIdFilter,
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
          setError(getErrorMessage(err, '获取营业日报列表失败'));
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
  }, [month, statusFilter, storeIdFilter, page, pageSize]);

  const defaultStoreId = useMemo(() => stores[0]?.id ?? '', [stores]);

  const openCreateDrawer = () => {
    setEditingRecord(null);
    form.setFieldsValue({
      storeId: defaultStoreId,
      businessDate: getDefaultBusinessDateForMonth(month),
      remark: '',
      input: { ...EMPTY_DAILY_INPUT },
    });
    setEditorOpen(true);
  };

  const openEditDrawer = (record: DailyRecordDto) => {
    setEditingRecord(record);
    form.setFieldsValue({
      storeId: record.storeId,
      businessDate: record.businessDate,
      remark: record.remark ?? '',
      input: { ...record.input },
    });
    setEditorOpen(true);
  };

  const openDetailDrawer = async (record: DailyRecordDto, openCorrection = false) => {
    setDetailRecord(record);
    setCorrectionOpen(false);
    setDetailLoading(true);
    try {
      const latest = await fetchDailyDetail(record.id);
      setDetailRecord(latest);
      if (openCorrection && latest.status === 'APPROVED') {
        correctionForm.setFieldsValue({
          reason: '',
          input: { ...latest.input },
        });
        setCorrectionOpen(true);
      }
    } catch (err) {
      message.warning(getErrorMessage(err, '拉取最新日报详情失败，暂展示列表缓存数据'));
      if (openCorrection && record.status === 'APPROVED') {
        correctionForm.setFieldsValue({
          reason: '',
          input: { ...record.input },
        });
        setCorrectionOpen(true);
      }
    } finally {
      setDetailLoading(false);
    }
  };

  const handleSave = async () => {
    const values = await form.validateFields();
    const inputPayload = normalizeDailyInputPayload(getInputRecord(values.input));
    setSaving(true);
    try {
      let saved: DailyRecordDto;
      if (editingRecord) {
        saved = await updateDaily(editingRecord.id, {
          version: editingRecord.version,
          remark: values.remark?.trim() || undefined,
          input: inputPayload,
        });
        message.success(`日报 ${saved.businessDate} 已更新，已按后端 Decimal 重算`);
      } else {
        saved = await createDaily({
          storeId: values.storeId,
          businessDate: values.businessDate,
          sourceType: 'ADMIN_WEB',
          remark: values.remark?.trim() || undefined,
          input: inputPayload,
        });
        message.success(`日报 ${saved.businessDate} 创建成功，已按后端 Decimal 计算完成`);
      }
      setEditorOpen(false);
      await loadDailies(month, statusFilter, 1, pageSize);
      setDetailRecord(saved);
    } catch (err) {
      message.error(getErrorMessage(err, editingRecord ? '更新营业日报失败' : '创建营业日报失败'));
    } finally {
      setSaving(false);
    }
  };

  const handleExportExcel = async () => {
    setExporting(true);
    try {
      const { blob, filename } = await exportDailiesExcel({
        month,
        status: statusFilter || undefined,
        storeId: storeIdFilter,
      });
      const url = URL.createObjectURL(blob);
      const link = document.createElement('a');
      link.href = url;
      link.download = filename || `营业日报_${month}.xlsx`;
      document.body.appendChild(link);
      link.click();
      document.body.removeChild(link);
      URL.revokeObjectURL(url);
      message.success('营业日报 Excel 已导出');
    } catch (err) {
      message.error(getErrorMessage(err, '导出营业日报 Excel 失败'));
    } finally {
      setExporting(false);
    }
  };

  const handleSubmitRecord = async (record: DailyRecordDto) => {
    setActingId(record.id);
    try {
      const updated = await submitDaily(record.id, { version: record.version });
      message.success(`日报 ${updated.businessDate} 已提交审核`);
      if (detailRecord?.id === updated.id) {
        setDetailRecord(updated);
      }
      await loadDailies(month, statusFilter, page, pageSize);
    } catch (err) {
      message.error(getErrorMessage(err, '提交审核失败'));
    } finally {
      setActingId(null);
    }
  };

  const handleWithdrawRecord = async (record: DailyRecordDto) => {
    setActingId(record.id);
    try {
      const updated = await withdrawDaily(record.id, { version: record.version });
      message.success(`日报 ${updated.businessDate} 已撤回至草稿`);
      if (detailRecord?.id === updated.id) {
        setDetailRecord(updated);
      }
      await loadDailies(month, statusFilter, page, pageSize);
    } catch (err) {
      message.error(getErrorMessage(err, '撤回日报失败'));
    } finally {
      setActingId(null);
    }
  };

  const handleLockRecord = async (record: DailyRecordDto) => {
    setActingId(record.id);
    try {
      const updated = await lockDaily(record.id, { version: record.version });
      message.success(`日报 ${updated.businessDate} 已月结锁定`);
      if (detailRecord?.id === updated.id) {
        setDetailRecord(updated);
      }
      await loadDailies(month, statusFilter, page, pageSize);
    } catch (err) {
      message.error(getErrorMessage(err, '锁定日报失败'));
    } finally {
      setActingId(null);
    }
  };

  const handleConfirmUnlock = async () => {
    if (!unlockTarget) {
      return;
    }
    const values = await unlockForm.validateFields();
    setUnlocking(true);
    try {
      const updated = await unlockDaily(unlockTarget.id, {
        version: unlockTarget.version,
        comment: values.comment.trim(),
      });
      message.success(`日报 ${updated.businessDate} 已解锁`);
      setUnlockTarget(null);
      if (detailRecord?.id === updated.id) {
        setDetailRecord(updated);
      }
      await loadDailies(month, statusFilter, page, pageSize);
    } catch (err) {
      message.error(getErrorMessage(err, '解锁日报失败'));
    } finally {
      setUnlocking(false);
    }
  };

  const handleSubmitCorrection = async () => {
    if (!detailRecord) {
      return;
    }
    const values = await correctionForm.validateFields();
    setCorrectionSubmitting(true);
    try {
      const res = await createDailyCorrection(detailRecord.id, {
        reason: values.reason.trim(),
        input: normalizeDailyInputPayload(getInputRecord(values.input)),
      });
      message.success(`更正申请已提交（单号：${res.id}，状态：${res.status}）`);
      setCorrectionOpen(false);
      await openDetailDrawer(detailRecord, false);
    } catch (err) {
      message.error(getErrorMessage(err, '提交更正申请失败'));
    } finally {
      setCorrectionSubmitting(false);
    }
  };

  const columns: ColumnsType<DailyRecordDto> = [
    {
      title: '营业日期',
      dataIndex: 'businessDate',
      key: 'businessDate',
      width: 145,
      fixed: 'left',
      render: (date: string, record) => {
        const anomalies = getDailyAnomalies(record);
        return (
          <Space size={6}>
            <Typography.Text strong className="tabular">
              {date}
            </Typography.Text>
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
      title: '状态 / 来源',
      dataIndex: 'status',
      key: 'status',
      width: 165,
      render: (status: string, record) => (
        <Space size={4} wrap>
          <DailyStatusTag status={status} />
          <Tag style={{ marginInlineEnd: 0, fontSize: 11 }}>{getSourceTypeLabel(record.sourceType)}</Tag>
        </Space>
      ),
    },
    {
      title: '网费总收入',
      key: 'netFeeTotal',
      width: 120,
      align: 'right',
      render: (_, r) => <MoneyText value={r.calculated.netFeeTotal} />,
    },
    {
      title: '商品总收入',
      key: 'goodsTotal',
      width: 120,
      align: 'right',
      render: (_, r) => <MoneyText value={r.calculated.goodsTotal} />,
    },
    {
      title: '营业总收入',
      key: 'totalRevenue',
      width: 128,
      align: 'right',
      render: (_, r) => <MoneyText value={r.calculated.totalRevenue} strong />,
    },
    {
      title: '现金应存',
      key: 'cashShouldDeposit',
      width: 120,
      align: 'right',
      render: (_, r) => <MoneyText value={r.calculated.cashShouldDeposit} strong />,
    },
    {
      title: '上机人次',
      key: 'onlineCount',
      width: 96,
      align: 'right',
      render: (_, r) => <span className="tabular">{formatInteger(r.input.onlineCount)}</span>,
    },
    {
      title: '客单价',
      key: 'avgSpendPerPerson',
      width: 100,
      align: 'right',
      render: (_, r) => <MoneyText value={r.calculated.avgSpendPerPerson} />,
    },
    {
      title: '上座率',
      key: 'occupancyRate',
      width: 96,
      align: 'right',
      render: (_, r) => <span className="tabular">{formatPercent(r.calculated.occupancyRate)}</span>,
    },
    {
      title: '机效',
      key: 'revenuePerSeat',
      width: 100,
      align: 'right',
      render: (_, r) => <MoneyText value={r.calculated.revenuePerSeat} />,
    },
    {
      title: '操作',
      key: 'actions',
      width: 240,
      fixed: 'right',
      render: (_, record) => {
        const editable = record.status === 'DRAFT' || record.status === 'REJECTED';
        const submittable = record.status === 'DRAFT' || record.status === 'REJECTED';
        const withdrawable = record.status === 'PENDING_REVIEW';
        const correctable = record.status === 'APPROVED';
        const lockable = record.status === 'APPROVED';
        const unlockable = record.status === 'LOCKED';
        const busy = actingId === record.id;

        return (
          <Space size={2} wrap>
            <Button
              type="link"
              size="small"
              icon={<EyeOutlined />}
              onClick={() => void openDetailDrawer(record, false)}
            >
              查看
            </Button>
            {editable && canUpdate && isOwnRecord(record) && (
              <Button
                type="link"
                size="small"
                icon={<EditOutlined />}
                onClick={() => openEditDrawer(record)}
              >
                编辑
              </Button>
            )}
            {submittable && canSubmit && isOwnRecord(record) && (
              <Popconfirm
                title={`确认提交 ${record.businessDate} 日报审核？`}
                description="提交后将进入待审核队列，审核前如需修改请先撤回。"
                okText="确认提交"
                cancelText="取消"
                onConfirm={() => void handleSubmitRecord(record)}
              >
                <Button type="link" size="small" icon={<SendOutlined />} loading={busy}>
                  提交
                </Button>
              </Popconfirm>
            )}
            {withdrawable && canWithdraw && isOwnRecord(record) && (
              <Popconfirm
                title={`确认撤回 ${record.businessDate} 日报？`}
                description="撤回后状态将回到草稿，可重新编辑并提交。"
                okText="确认撤回"
                cancelText="取消"
                onConfirm={() => void handleWithdrawRecord(record)}
              >
                <Button type="link" size="small" danger icon={<RollbackOutlined />} loading={busy}>
                  撤回
                </Button>
              </Popconfirm>
            )}
            {correctable && canCorrect && (
              <Button
                type="link"
                size="small"
                onClick={() => void openDetailDrawer(record, true)}
              >
                更正
              </Button>
            )}
            {lockable && canLock && (
              <Popconfirm
                title={`确认月结锁定 ${record.businessDate} 日报？`}
                description="锁定后将禁止更正与覆盖导入，如需调整必须填写原因解锁。"
                onConfirm={() => void handleLockRecord(record)}
              >
                <Button type="link" size="small" icon={<LockOutlined />} loading={busy}>
                  锁定
                </Button>
              </Popconfirm>
            )}
            {unlockable && canCorrect && (
              <Button
                type="link"
                size="small"
                danger
                icon={<UnlockOutlined />}
                onClick={() => {
                  setUnlockTarget(record);
                  unlockForm.resetFields();
                }}
              >
                解锁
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
          justifyContent: 'flex-end',
          flexWrap: 'wrap',
          gap: 12,
        }}
      >
        <Space wrap>
          {stores.length > 0 && (
            <Select
              allowClear
              placeholder="全部门店"
              value={storeIdFilter}
              style={{ minWidth: 190 }}
              options={stores.map((s) => ({
                label: `${s.storeName}（${s.seatCount}座）`,
                value: s.id,
              }))}
              onChange={(next) => {
                setStoreIdFilter(next);
                setPage(1);
              }}
            />
          )}
          <MonthSelector
            value={month}
            onChange={(next) => {
              setMonth(next);
              setPage(1);
            }}
          />
          <Select
            value={statusFilter}
            options={statusFilterOptions}
            style={{ width: 130 }}
            onChange={(next) => {
              setStatusFilter(next);
              setPage(1);
            }}
          />
          <Button
            icon={<ReloadOutlined />}
            loading={loading}
            onClick={() => void loadDailies(month, statusFilter, page, pageSize)}
          >
            刷新
          </Button>
          <Button
            icon={<DownloadOutlined />}
            loading={exporting}
            onClick={() => void handleExportExcel()}
          >
            导出 Excel
          </Button>
          {canCreate && (
            <Button type="primary" icon={<PlusOutlined />} onClick={openCreateDrawer}>
              新增日报
            </Button>
          )}
        </Space>
      </div>

      {isSuperAdmin && (
        <Alert
          type="info"
          showIcon
          title="系统超级管理员为只读查看模式：可浏览全部日报记录，禁止新增、修改、提交、撤回或锁定业务数据。"
        />
      )}

      {error && (
        <Alert
          type="error"
          showIcon
          title="加载营业日报失败"
          description={error}
          action={
            <Button size="small" onClick={() => void loadDailies(month, statusFilter, page, pageSize)}>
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
          scroll={{ x: 1380 }}
          rowClassName={(record) => (getDailyAnomalies(record).length > 0 ? 'anomaly-row' : '')}
          locale={{ emptyText: <Empty description={`${month} 暂无符合条件的营业日报`} /> }}
          pagination={{
            current: page,
            pageSize,
            total,
            showSizeChanger: true,
            pageSizeOptions: [15, 31, 50],
            showTotal: (count) => `共 ${count} 条日报`,
            onChange: (nextPage, nextPageSize) => {
              setPage(nextPage);
              setPageSize(nextPageSize);
            },
          }}
        />
      </Card>

      {/* 新建 / 编辑抽屉 */}
      <Drawer
        title={
          editingRecord
            ? `编辑营业日报 · ${editingRecord.businessDate}`
            : '新增营业日报'
        }
        open={editorOpen}
        onClose={() => setEditorOpen(false)}
        size="large"
        destroyOnHidden
        styles={{ wrapper: { maxWidth: 820, width: '100%' } }}
        extra={
          <Space>
            <Button onClick={() => setEditorOpen(false)}>取消</Button>
            <Button type="primary" loading={saving} onClick={() => void handleSave()}>
              保存并由后端计算
            </Button>
          </Space>
        }
      >
        <Alert
          type="info"
          showIcon
          style={{ marginBottom: 16 }}
          title="计算口径说明"
          description="保存时仅提交 25 项原始录入值，线下网费、线上团购总额、普通商品总额、营业总收入、现金应存、点单率、客单价、上座率与机效均由 Rust 后端 Decimal 引擎精确计算返回。现金网费与商品卡券抵扣支持负数。"
        />

        <Form<DailyFormValues>
          form={form}
          layout="vertical"
          initialValues={{
            storeId: defaultStoreId,
            businessDate: getDefaultBusinessDateForMonth(month),
            input: { ...EMPTY_DAILY_INPUT },
          }}
        >
          <Card size="small" title="基础信息" style={{ marginBottom: 16 }}>
            <Space wrap align="start" style={{ width: '100%' }} size="middle">
              <Form.Item
                name="storeId"
                label="所属门店"
                rules={[{ required: true, message: '请选择门店' }]}
                style={{ minWidth: 220 }}
              >
                <Select
                  disabled={Boolean(editingRecord)}
                  placeholder="请选择门店"
                  options={stores.map((s) => ({
                    label: `${s.storeName}（${s.seatCount} 座）`,
                    value: s.id,
                  }))}
                />
              </Form.Item>
              <Form.Item
                name="businessDate"
                label="营业日期"
                rules={[{ required: true, message: '请选择营业日期' }]}
                style={{ minWidth: 180 }}
              >
                <Input type="date" disabled={Boolean(editingRecord)} />
              </Form.Item>
              <Form.Item name="remark" label="备注（选填）" style={{ minWidth: 260, flex: 1 }}>
                <Input placeholder="异常说明、活动备注等" maxLength={250} />
              </Form.Item>
            </Space>
          </Card>

          <DailyInputFormFields />
        </Form>
      </Drawer>

      {/* 详情与更正申请抽屉 */}
      <Drawer
        title={
          detailRecord ? (
            <Space size={8}>
              <span>日报详情 · {detailRecord.businessDate}</span>
              <DailyStatusTag status={detailRecord.status} />
            </Space>
          ) : (
            '日报详情'
          )
        }
        open={Boolean(detailRecord)}
        loading={detailLoading}
        onClose={() => {
          setDetailRecord(null);
          setCorrectionOpen(false);
        }}
        size="large"
        styles={{ wrapper: { maxWidth: 820, width: '100%' } }}
        extra={
          detailRecord ? (
            <Space>
              {(detailRecord.status === 'DRAFT' || detailRecord.status === 'REJECTED') &&
                canUpdate &&
                isOwnRecord(detailRecord) && (
                <Button
                  icon={<EditOutlined />}
                  onClick={() => {
                    const target = detailRecord;
                    setDetailRecord(null);
                    openEditDrawer(target);
                  }}
                >
                  编辑
                </Button>
              )}
              {detailRecord.status === 'APPROVED' && canCorrect && !correctionOpen && (
                <Button
                  type="primary"
                  onClick={() => {
                    correctionForm.setFieldsValue({
                      reason: '',
                      input: { ...detailRecord.input },
                    });
                    setCorrectionOpen(true);
                  }}
                >
                  发起更正申请
                </Button>
              )}
            </Space>
          ) : null
        }
      >
        {detailRecord && (
          <Space orientation="vertical" size="large" style={{ width: '100%' }}>
            <DailyDetailContent record={detailRecord} />

            {detailRecord.status === 'APPROVED' && canCorrect && correctionOpen && (
              <>
                <Divider style={{ margin: '8px 0' }} />
                <Card
                  size="small"
                  title="发起已通过日报更正申请"
                  extra={
                    <Button size="small" onClick={() => setCorrectionOpen(false)}>
                      收起
                    </Button>
                  }
                >
                  <Alert
                    type="warning"
                    showIcon
                    style={{ marginBottom: 16 }}
                    title="已审核通过的日报不可直接覆盖"
                    description="请填写更正原因并调整需要修正的原始字段，提交后系统将保留原账目快照并生成待处理更正记录。"
                  />
                  <Form<CorrectionFormValues> form={correctionForm} layout="vertical">
                    <Form.Item
                      name="reason"
                      label="更正原因"
                      rules={[
                        { required: true, message: '请填写更正原因' },
                        { whitespace: true, message: '更正原因不能为空' },
                      ]}
                    >
                      <Input.TextArea
                        rows={3}
                        maxLength={500}
                        showCount
                        placeholder="请详细说明需要更正的字段、差额来源及凭证情况"
                      />
                    </Form.Item>
                    <DailyInputFormFields />
                    <div style={{ marginTop: 16, textAlign: 'right' }}>
                      <Space>
                        <Button onClick={() => setCorrectionOpen(false)}>取消</Button>
                        <Button
                          type="primary"
                          loading={correctionSubmitting}
                          onClick={() => void handleSubmitCorrection()}
                        >
                          提交更正申请
                        </Button>
                      </Space>
                    </div>
                  </Form>
                </Card>
              </>
            )}
          </Space>
        )}
      </Drawer>

      <Modal
        title={`解锁月结日报 · ${unlockTarget?.businessDate ?? ''}`}
        open={Boolean(unlockTarget)}
        onCancel={() => setUnlockTarget(null)}
        onOk={() => void handleConfirmUnlock()}
        okText="确认解锁"
        okButtonProps={{ danger: true }}
        confirmLoading={unlocking}
        destroyOnHidden
      >
        <Form<{ comment: string }> form={unlockForm} layout="vertical">
          <Form.Item
            name="comment"
            label="解锁原因"
            rules={[
              { required: true, message: '解锁时必须填写原因' },
              { whitespace: true, message: '解锁原因不能为空白' },
            ]}
          >
            <Input.TextArea rows={3} maxLength={500} showCount placeholder="请填写解锁原因（写入审核与审计日志）" />
          </Form.Item>
        </Form>
      </Modal>
    </Space>
  );
}
