import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  CheckCircleOutlined,
  CloseCircleOutlined,
  DownloadOutlined,
  EyeOutlined,
  ReloadOutlined,
  SafetyCertificateOutlined,
  UploadOutlined,
  WarningOutlined,
} from '@ant-design/icons';
import {
  Alert,
  App,
  Button,
  Card,
  Descriptions,
  Drawer,
  Empty,
  Input,
  Modal,
  Popconfirm,
  Radio,
  Select,
  Space,
  Table,
  Tag,
  Typography,
  Upload,
} from 'antd';
import type { ColumnsType } from 'antd/es/table';
import { fetchStores, type StoreItem } from '../api/business';
import {
  cancelImportBatch,
  confirmImportBatch,
  downloadImportTemplate,
  fetchImportBatches,
  fetchImportDetail,
  uploadImportFile,
  validateImportBatch,
  type ConflictResolutionAction,
  type ImportBatchDetailResponse,
  type ImportBatchDto,
  type ImportRowDto,
} from '../api/excel';
import { PERMISSIONS } from '../permissions/registry';
import { useAuth } from '../stores/authContext';
import { formatDateTime, getErrorMessage } from '../utils/format';

type ImportModeOption = 'INSERT_ONLY' | 'UPDATE_NON_CONFLICT' | 'RECONCILE_ONLY';

const IMPORT_MODE_OPTIONS: Array<{ value: ImportModeOption; label: string }> = [
  { value: 'INSERT_ONLY', label: '仅新增（INSERT_ONLY）' },
  { value: 'UPDATE_NON_CONFLICT', label: '更新无冲突（UPDATE_NON_CONFLICT）' },
  { value: 'RECONCILE_ONLY', label: '仅对账校验（RECONCILE_ONLY）' },
];

const BATCH_STATUS_META: Record<string, { label: string; color: string }> = {
  UPLOADED: { label: '已上传', color: 'default' },
  PARSING: { label: '解析中', color: 'processing' },
  VALIDATED: { label: '已校验', color: 'blue' },
  HAS_ERRORS: { label: '存在错误', color: 'error' },
  HAS_CONFLICTS: { label: '存在冲突', color: 'warning' },
  READY_TO_CONFIRM: { label: '待确认入库', color: 'cyan' },
  CONFIRMED: { label: '已确认入库', color: 'success' },
  CANCELLED: { label: '已取消', color: 'default' },
  FAILED: { label: '处理失败', color: 'error' },
};

const ROW_STATUS_META: Record<string, { label: string; color: string }> = {
  PENDING: { label: '待处理', color: 'default' },
  VALID: { label: '可入库', color: 'success' },
  ERROR: { label: '校验错误', color: 'error' },
  CONFLICT: { label: '存在冲突', color: 'warning' },
  CONFIRMED: { label: '已入库', color: 'blue' },
  SKIPPED: { label: '已跳过', color: 'default' },
};

interface RowDecisionState {
  action: ConflictResolutionAction;
  reason: string;
}

export function ImportsPage() {
  const { message } = App.useApp();
  const { hasPermission } = useAuth();

  const canUpload = hasPermission(PERMISSIONS.BUSINESS_EXCEL_UPLOAD);
  const canValidate = hasPermission(PERMISSIONS.BUSINESS_EXCEL_VALIDATE);
  const canConfirm = hasPermission(PERMISSIONS.BUSINESS_EXCEL_CONFIRM);

  const [stores, setStores] = useState<StoreItem[]>([]);
  const [batches, setBatches] = useState<ImportBatchDto[]>([]);
  const [total, setTotal] = useState(0);
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(20);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [uploadModalOpen, setUploadModalOpen] = useState(false);
  const [selectedStoreId, setSelectedStoreId] = useState<string>('');
  const [selectedMode, setSelectedMode] = useState<ImportModeOption>('INSERT_ONLY');
  const [pendingFile, setPendingFile] = useState<File | null>(null);
  const [uploading, setUploading] = useState(false);
  const [downloadingTpl, setDownloadingTpl] = useState(false);

  const [detail, setDetail] = useState<ImportBatchDetailResponse | null>(null);
  const [detailLoading, setDetailLoading] = useState(false);
  const [confirmMode, setConfirmMode] = useState<ImportModeOption>('INSERT_ONLY');
  const [decisions, setDecisions] = useState<Record<string, RowDecisionState>>({});
  const [confirming, setConfirming] = useState(false);
  const [validating, setValidating] = useState(false);
  const [cancellingId, setCancellingId] = useState<string | null>(null);

  const loadBatches = useCallback(async (nextPage: number, nextPageSize: number) => {
    setLoading(true);
    setError(null);
    try {
      const res = await fetchImportBatches(nextPage, nextPageSize);
      setBatches(res.items);
      setTotal(res.total);
      setPage(res.page);
      setPageSize(res.pageSize);
    } catch (err) {
      setError(getErrorMessage(err, '获取导入批次失败'));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    let active = true;
    fetchImportBatches(1, 20)
      .then((res) => {
        if (!active) {
          return;
        }
        setBatches(res.items);
        setTotal(res.total);
        setPage(res.page);
        setPageSize(res.pageSize);
        setError(null);
      })
      .catch((err: unknown) => {
        if (active) {
          setError(getErrorMessage(err, '获取导入批次失败'));
        }
      })
      .finally(() => {
        if (active) {
          setLoading(false);
        }
      });
    fetchStores()
      .then((res) => {
        if (!active) {
          return;
        }
        setStores(res.items);
        if (res.items.length > 0) {
          setSelectedStoreId(res.items[0].id);
        }
      })
      .catch(() => undefined);
    return () => {
      active = false;
    };
  }, []);

  const initDecisionsFromDetail = (data: ImportBatchDetailResponse) => {
    const next: Record<string, RowDecisionState> = {};
    for (const row of data.rows) {
      if (row.status === 'CONFLICT') {
        next[row.id] = { action: 'KEEP_EXISTING', reason: '' };
      }
    }
    setDecisions(next);
    const mode = data.batch.importMode as ImportModeOption;
    if (IMPORT_MODE_OPTIONS.some((o) => o.value === mode)) {
      setConfirmMode(mode);
    } else {
      setConfirmMode('INSERT_ONLY');
    }
  };

  const openDetailDrawer = async (batchId: string) => {
    setDetailLoading(true);
    try {
      const data = await fetchImportDetail(batchId);
      setDetail(data);
      initDecisionsFromDetail(data);
    } catch (err) {
      message.error(getErrorMessage(err, '获取导入批次详情失败'));
    } finally {
      setDetailLoading(false);
    }
  };

  const handleDownloadTemplate = async () => {
    setDownloadingTpl(true);
    try {
      const name = await downloadImportTemplate();
      message.success(`已下载模板：${name}`);
    } catch (err) {
      message.error(getErrorMessage(err, '下载导入模板失败'));
    } finally {
      setDownloadingTpl(false);
    }
  };

  const handleUploadSubmit = async () => {
    if (!selectedStoreId) {
      message.warning('请选择目标门店');
      return;
    }
    if (!pendingFile) {
      message.warning('请先选择 .xlsx 文件');
      return;
    }
    setUploading(true);
    try {
      const res = await uploadImportFile({
        file: pendingFile,
        storeId: selectedStoreId,
        importMode: selectedMode,
      });
      message.success(`文件已上传并解析完成（共 ${res.batch.totalRows} 行）`);
      setUploadModalOpen(false);
      setPendingFile(null);
      setDetail(res);
      initDecisionsFromDetail(res);
      await loadBatches(1, pageSize);
    } catch (err) {
      message.error(getErrorMessage(err, '上传 Excel 文件失败'));
    } finally {
      setUploading(false);
    }
  };

  const handleValidate = async (batchId: string) => {
    setValidating(true);
    try {
      const res = await validateImportBatch(batchId);
      setDetail(res);
      initDecisionsFromDetail(res);
      message.success('已完成重新校验与冲突比对');
      await loadBatches(page, pageSize);
    } catch (err) {
      message.error(getErrorMessage(err, '重新校验失败'));
    } finally {
      setValidating(false);
    }
  };

  const handleConfirm = async () => {
    if (!detail) {
      return;
    }
    const conflictRows = detail.rows.filter((r) => r.status === 'CONFLICT');
    const resolutions = conflictRows.map((row) => {
      const state = decisions[row.id] ?? { action: 'KEEP_EXISTING', reason: '' };
      return {
        rowId: row.id,
        action: state.action,
        reason: state.reason.trim() || undefined,
      };
    });
    const missingReason = resolutions.find(
      (r) => r.action === 'USE_IMPORT' && !r.reason,
    );
    if (missingReason) {
      message.warning('选择“采用导入值”的冲突行必须填写覆盖原因');
      return;
    }

    setConfirming(true);
    try {
      const res = await confirmImportBatch(detail.batch.id, {
        mode: confirmMode,
        resolutions,
      });
      message.success(
        `确认入库成功：新增 ${res.insertedCount} 条，更新 ${res.updatedCount} 条，跳过 ${res.skippedCount} 条，对账 ${res.reconciledCount} 条`,
      );
      const latest = await fetchImportDetail(detail.batch.id);
      setDetail(latest);
      await loadBatches(page, pageSize);
    } catch (err) {
      message.error(getErrorMessage(err, '确认导入失败'));
    } finally {
      setConfirming(false);
    }
  };

  const handleCancel = async (batchId: string) => {
    setCancellingId(batchId);
    try {
      await cancelImportBatch(batchId);
      message.success('导入批次已取消');
      if (detail?.batch.id === batchId) {
        const latest = await fetchImportDetail(batchId);
        setDetail(latest);
      }
      await loadBatches(page, pageSize);
    } catch (err) {
      message.error(getErrorMessage(err, '取消批次失败'));
    } finally {
      setCancellingId(null);
    }
  };

  const storeNameMap = useMemo(() => {
    const map = new Map<string, string>();
    for (const s of stores) {
      map.set(s.id, s.storeName);
    }
    return map;
  }, [stores]);

  const batchColumns: ColumnsType<ImportBatchDto> = [
    {
      title: '文件名',
      dataIndex: 'fileName',
      key: 'fileName',
      width: 240,
      ellipsis: true,
      render: (value: string, record) => (
        <Space size={6}>
          <Typography.Text strong>{value}</Typography.Text>
          {record.duplicateHashWarning && (
            <Tag color="warning" icon={<WarningOutlined />} style={{ marginInlineEnd: 0 }}>
              重复文件
            </Tag>
          )}
        </Space>
      ),
    },
    {
      title: '门店',
      dataIndex: 'storeId',
      key: 'storeId',
      width: 160,
      render: (storeId: string) => storeNameMap.get(storeId) || storeId.slice(0, 8),
    },
    {
      title: '导入模式',
      dataIndex: 'importMode',
      key: 'importMode',
      width: 165,
      render: (mode: string) => <Tag>{mode}</Tag>,
    },
    {
      title: '数据日期范围',
      key: 'dateRange',
      width: 200,
      render: (_, r) =>
        r.dateFrom || r.dateTo ? `${r.dateFrom ?? '-'} ~ ${r.dateTo ?? '-'}` : '-',
    },
    {
      title: '行统计',
      key: 'stats',
      width: 210,
      render: (_, r) => (
        <Space size={4} wrap>
          <Tag>总 {r.totalRows}</Tag>
          <Tag color="success">有效 {r.validRows}</Tag>
          {r.errorRows > 0 && <Tag color="error">错 {r.errorRows}</Tag>}
          {r.conflictRows > 0 && <Tag color="warning">冲突 {r.conflictRows}</Tag>}
        </Space>
      ),
    },
    {
      title: '状态',
      dataIndex: 'status',
      key: 'status',
      width: 120,
      render: (status: string) => {
        const meta = BATCH_STATUS_META[status] ?? { label: status, color: 'default' };
        return <Tag color={meta.color}>{meta.label}</Tag>;
      },
    },
    {
      title: '上传时间',
      dataIndex: 'createdAt',
      key: 'createdAt',
      width: 170,
      render: (val: string) => formatDateTime(val),
    },
    {
      title: '操作',
      key: 'actions',
      width: 190,
      fixed: 'right',
      render: (_, record) => {
        const canCancel =
          record.status !== 'CONFIRMED' && record.status !== 'CANCELLED';
        return (
          <Space size={4}>
            <Button
              type="link"
              size="small"
              icon={<EyeOutlined />}
              onClick={() => void openDetailDrawer(record.id)}
            >
              预览/处理
            </Button>
            {canCancel && (canUpload || canConfirm) && (
              <Popconfirm
                title="确认取消该导入批次？"
                description="取消后不会写入任何营业日报数据。"
                onConfirm={() => void handleCancel(record.id)}
              >
                <Button
                  type="link"
                  size="small"
                  danger
                  loading={cancellingId === record.id}
                >
                  取消
                </Button>
              </Popconfirm>
            )}
          </Space>
        );
      },
    },
  ];

  const canConfirmDetail =
    detail !== null &&
    canConfirm &&
    detail.batch.status !== 'CONFIRMED' &&
    detail.batch.status !== 'CANCELLED' &&
    detail.batch.errorRows === 0;

  const canValidateDetail =
    detail !== null &&
    canValidate &&
    detail.batch.status !== 'CONFIRMED' &&
    detail.batch.status !== 'CANCELLED';

  const rowColumns: ColumnsType<ImportRowDto> = [
    {
      title: 'Sheet / 行号',
      key: 'loc',
      width: 130,
      render: (_, r) => (
        <Typography.Text code>
          {r.sheetName}#{r.rowNumber}
        </Typography.Text>
      ),
    },
    {
      title: '营业日期',
      dataIndex: 'businessDate',
      key: 'businessDate',
      width: 118,
      render: (val: string | null) => val || '-',
    },
    {
      title: '状态',
      dataIndex: 'status',
      key: 'status',
      width: 100,
      render: (status: string) => {
        const meta = ROW_STATUS_META[status] ?? { label: status, color: 'default' };
        return <Tag color={meta.color}>{meta.label}</Tag>;
      },
    },
    {
      title: '校验错误 / 冲突对比',
      key: 'details',
      render: (_, row) => {
        if (row.validationErrors && row.validationErrors.length > 0) {
          return (
            <Space orientation="vertical" size={2} style={{ width: '100%' }}>
              {row.validationErrors.map((err, idx) => (
                <Typography.Text key={idx} type="danger" style={{ fontSize: 12 }}>
                  [{err.column || err.field || '单元格'}] {err.message}
                </Typography.Text>
              ))}
            </Space>
          );
        }
        if (row.conflictData) {
          const decision = decisions[row.id] ?? { action: 'KEEP_EXISTING', reason: '' };
          return (
            <Space orientation="vertical" size={6} style={{ width: '100%' }}>
              <Space size={6} wrap>
                <Tag color="orange">已有记录状态：{row.conflictData.existingStatus}</Tag>
                <Tag>版本 v{row.conflictData.existingVersion}</Tag>
                {row.conflictData.immutable && (
                  <Tag color="red">已审核/已锁定禁止覆盖</Tag>
                )}
              </Space>
              {row.conflictData.fields.length > 0 && (
                <div style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
                  {row.conflictData.fields.map((diff) => (
                    <Typography.Text key={diff.field} style={{ fontSize: 12 }}>
                      <Typography.Text strong>{diff.label || diff.field}：</Typography.Text>
                      库值 <Typography.Text code>{diff.existingValue ?? '-'}</Typography.Text>
                      {' → '}导入值{' '}
                      <Typography.Text code type="warning">
                        {diff.importValue ?? '-'}
                      </Typography.Text>
                    </Typography.Text>
                  ))}
                </div>
              )}
              {detail?.batch.status !== 'CONFIRMED' &&
                detail?.batch.status !== 'CANCELLED' &&
                canConfirm && (
                  <Space orientation="vertical" size={4} style={{ width: '100%' }}>
                    <Radio.Group
                      size="small"
                      value={decision.action}
                      onChange={(event) => {
                        setDecisions((prev) => ({
                          ...prev,
                          [row.id]: {
                            ...decision,
                            action: event.target.value as ConflictResolutionAction,
                          },
                        }));
                      }}
                    >
                      <Radio value="KEEP_EXISTING">保留库值</Radio>
                      <Radio value="USE_IMPORT" disabled={row.conflictData.immutable}>
                        采用导入值
                      </Radio>
                      <Radio value="SKIP">跳过此行</Radio>
                    </Radio.Group>
                    {decision.action === 'USE_IMPORT' && (
                      <Input
                        size="small"
                        placeholder="必填：覆盖原因（将写入审计日志）"
                        value={decision.reason}
                        onChange={(event) => {
                          setDecisions((prev) => ({
                            ...prev,
                            [row.id]: {
                              ...decision,
                              reason: event.target.value,
                            },
                          }));
                        }}
                      />
                    )}
                  </Space>
                )}
            </Space>
          );
        }
        return <Typography.Text type="secondary">校验通过，无冲突</Typography.Text>;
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
            Excel 导入中心
          </Typography.Title>
          <Typography.Text type="secondary">
            仅接收 .xlsx 标准模板，执行 SHA-256 哈希查重与字段级冲突预览，绝不自动覆盖或自动相加；新入库记录默认进入草稿（DRAFT）
          </Typography.Text>
        </div>
        <Space wrap>
          <Button
            icon={<DownloadOutlined />}
            loading={downloadingTpl}
            onClick={() => void handleDownloadTemplate()}
          >
            下载导入模板
          </Button>
          <Button
            icon={<ReloadOutlined />}
            loading={loading}
            onClick={() => void loadBatches(page, pageSize)}
          >
            刷新
          </Button>
          {canUpload && (
            <Button
              type="primary"
              icon={<UploadOutlined />}
              onClick={() => {
                setPendingFile(null);
                setUploadModalOpen(true);
              }}
            >
              上传 Excel 导入
            </Button>
          )}
        </Space>
      </div>

      {error && (
        <Alert
          type="error"
          showIcon
          title="加载导入批次失败"
          description={error}
          action={
            <Button size="small" onClick={() => void loadBatches(page, pageSize)}>
              重试
            </Button>
          }
        />
      )}

      <Card>
        <Table<ImportBatchDto>
          rowKey="id"
          columns={batchColumns}
          dataSource={batches}
          loading={loading}
          scroll={{ x: 1320 }}
          locale={{ emptyText: <Empty description="暂无 Excel 导入批次记录" /> }}
          pagination={{
            current: page,
            pageSize,
            total,
            showSizeChanger: true,
            showTotal: (count) => `共 ${count} 个批次`,
            onChange: (nextPage, nextSize) => void loadBatches(nextPage, nextSize),
          }}
        />
      </Card>

      <Modal
        title="上传 Excel 营业日报（.xlsx）"
        open={uploadModalOpen}
        onCancel={() => setUploadModalOpen(false)}
        onOk={() => void handleUploadSubmit()}
        okText="上传并解析校验"
        confirmLoading={uploading}
        destroyOnHidden
      >
        <Space orientation="vertical" size="middle" style={{ width: '100%' }}>
          <Alert
            type="info"
            showIcon
            title="导入安全规则"
            description="系统仅允许 .xlsx 格式，校验 ZIP 文件签名并限制大小；解析结果先进入暂存表供人工核对冲突后再原子事务入库。"
          />
          <div>
            <Typography.Text strong>目标门店</Typography.Text>
            <Select
              style={{ width: '100%', marginTop: 6 }}
              value={selectedStoreId || undefined}
              placeholder="选择门店"
              options={stores.map((s) => ({ value: s.id, label: s.storeName }))}
              onChange={setSelectedStoreId}
            />
          </div>
          <div>
            <Typography.Text strong>默认导入模式</Typography.Text>
            <Select
              style={{ width: '100%', marginTop: 6 }}
              value={selectedMode}
              options={IMPORT_MODE_OPTIONS}
              onChange={setSelectedMode}
            />
          </div>
          <div>
            <Typography.Text strong>选择 Excel 文件</Typography.Text>
            <div style={{ marginTop: 6 }}>
              <Upload.Dragger
                accept=".xlsx"
                maxCount={1}
                beforeUpload={(file) => {
                  setPendingFile(file);
                  return false;
                }}
                onRemove={() => setPendingFile(null)}
                fileList={
                  pendingFile
                    ? [{ uid: 'pending', name: pendingFile.name, status: 'done' }]
                    : []
                }
              >
                <p className="ant-upload-drag-icon">
                  <UploadOutlined />
                </p>
                <p className="ant-upload-text">点击或拖拽 .xlsx 文件至此区域</p>
                <p className="ant-upload-hint">可先点击右上角“下载导入模板”获取标准 23 列表头</p>
              </Upload.Dragger>
            </div>
          </div>
        </Space>
      </Modal>

      <Drawer
        title={detail ? `导入批次详情 · ${detail.batch.fileName}` : '导入批次详情'}
        open={Boolean(detail)}
        loading={detailLoading}
        onClose={() => setDetail(null)}
        size="large"
        styles={{ wrapper: { maxWidth: 1020, width: '100%' } }}
        extra={
          detail ? (
            <Space wrap>
              {canValidateDetail && (
                <Button
                  icon={<SafetyCertificateOutlined />}
                  loading={validating}
                  onClick={() => void handleValidate(detail.batch.id)}
                >
                  重新校验
                </Button>
              )}
              {canConfirmDetail && (
                <>
                  <Select
                    style={{ width: 210 }}
                    size="middle"
                    value={confirmMode}
                    options={IMPORT_MODE_OPTIONS}
                    onChange={setConfirmMode}
                  />
                  <Button
                    type="primary"
                    icon={<CheckCircleOutlined />}
                    loading={confirming}
                    onClick={() => void handleConfirm()}
                  >
                    确认事务入库
                  </Button>
                </>
              )}
            </Space>
          ) : null
        }
      >
        {detail && (
          <Space orientation="vertical" size="middle" style={{ width: '100%' }}>
            {detail.batch.duplicateHashWarning && (
              <Alert
                type="warning"
                showIcon
                title="检测到相同 SHA-256 哈希的历史导入文件"
                description={`关联历史批次 ID：${detail.duplicateBatchIds.join(', ') || '见历史记录'}，请确认避免重复导入。`}
              />
            )}
            {detail.batch.errorRows > 0 && (
              <Alert
                type="error"
                showIcon
                icon={<CloseCircleOutlined />}
                title={`存在 ${detail.batch.errorRows} 行格式或业务校验错误`}
                description="请修正原 Excel 后重新上传，或取消本批次；有错误行时禁止确认入库。"
              />
            )}
            <Descriptions bordered size="small" column={3}>
              <Descriptions.Item label="批次状态">
                <Tag color={BATCH_STATUS_META[detail.batch.status]?.color ?? 'default'}>
                  {BATCH_STATUS_META[detail.batch.status]?.label ?? detail.batch.status}
                </Tag>
              </Descriptions.Item>
              <Descriptions.Item label="导入模式">{detail.batch.importMode}</Descriptions.Item>
              <Descriptions.Item label="来源系统">{detail.batch.sourceSystem}</Descriptions.Item>
              <Descriptions.Item label="总行数">{detail.batch.totalRows}</Descriptions.Item>
              <Descriptions.Item label="有效/冲突/错误">
                {detail.batch.validRows} / {detail.batch.conflictRows} / {detail.batch.errorRows}
              </Descriptions.Item>
              <Descriptions.Item label="确认时间">
                {formatDateTime(detail.batch.confirmedAt)}
              </Descriptions.Item>
              <Descriptions.Item label="SHA-256" span={3}>
                <Typography.Text code copyable style={{ fontSize: 12 }}>
                  {detail.batch.fileHash}
                </Typography.Text>
              </Descriptions.Item>
            </Descriptions>

            <Table<ImportRowDto>
              rowKey="id"
              columns={rowColumns}
              dataSource={detail.rows}
              pagination={{ pageSize: 50, showSizeChanger: true }}
              scroll={{ x: 780 }}
              locale={{ emptyText: <Empty description="该批次无暂存数据行" /> }}
            />
          </Space>
        )}
      </Drawer>
    </Space>
  );
}
