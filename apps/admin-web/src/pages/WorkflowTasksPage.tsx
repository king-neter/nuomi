import {
  CheckOutlined,
  CloseOutlined,
  HistoryOutlined,
  ReloadOutlined,
} from '@ant-design/icons';
import {
  Button,
  Card,
  Drawer,
  Input,
  Modal,
  Space,
  Table,
  Tabs,
  Tag,
  Timeline,
  Typography,
  App,
} from 'antd';
import type { ColumnsType } from 'antd/es/table';
import { useCallback, useEffect, useState } from 'react';
import {
  approveWorkflowTask,
  fetchDoneWorkflowTasks,
  fetchPendingWorkflowTasks,
  fetchWorkflowInstances,
  rejectWorkflowTask,
  type WorkflowInstance,
  type WorkflowTask,
} from '../api/workflows';
import { useAuth } from '../stores/authContext';
import { PERMISSIONS } from '../permissions/registry';

const TASK_STATUS_META: Record<string, { label: string; color: string }> = {
  PENDING: { label: '待处理', color: 'processing' },
  APPROVED: { label: '已通过', color: 'success' },
  REJECTED: { label: '已驳回', color: 'error' },
  CANCELLED: { label: '已取消', color: 'default' },
};

const INSTANCE_STATUS_META: Record<string, { label: string; color: string }> = {
  RUNNING: { label: '审批中', color: 'processing' },
  APPROVED: { label: '已通过', color: 'success' },
  REJECTED: { label: '已驳回', color: 'error' },
  WITHDRAWN: { label: '已撤回', color: 'default' },
};

export function WorkflowTasksPage() {
  const { message } = App.useApp();
  const { user, hasPermission } = useAuth();
  const isSuperAdmin = (user?.roles ?? []).some((r) => r.roleCode === 'SUPER_ADMIN');
  const canHandle = !isSuperAdmin && hasPermission(PERMISSIONS.WORKFLOW_TASK_HANDLE);

  const [activeTab, setActiveTab] = useState<'pending' | 'done'>('pending');
  const [loading, setLoading] = useState(false);
  const [pendingItems, setPendingItems] = useState<WorkflowTask[]>([]);
  const [doneItems, setDoneItems] = useState<WorkflowTask[]>([]);

  const [actionModal, setActionModal] = useState<{
    mode: 'approve' | 'reject';
    task: WorkflowTask;
  } | null>(null);
  const [comment, setComment] = useState('');
  const [submitting, setSubmitting] = useState(false);

  const [traceOpen, setTraceOpen] = useState(false);
  const [traceLoading, setTraceLoading] = useState(false);
  const [traceInstances, setTraceInstances] = useState<WorkflowInstance[]>([]);

  const loadTasks = useCallback(async () => {
    setLoading(true);
    try {
      const [pending, done] = await Promise.all([
        fetchPendingWorkflowTasks(),
        fetchDoneWorkflowTasks('all'),
      ]);
      setPendingItems(pending.items);
      setDoneItems(done.items);
    } catch (err) {
      void message.error(err instanceof Error ? err.message : '加载审批任务失败');
    } finally {
      setLoading(false);
    }
  }, [message]);

  useEffect(() => {
    let cancelled = false;
    Promise.all([fetchPendingWorkflowTasks(), fetchDoneWorkflowTasks('all')])
      .then(([pending, done]) => {
        if (!cancelled) {
          setPendingItems(pending.items);
          setDoneItems(done.items);
        }
      })
      .catch((err) => {
        if (!cancelled) {
          void message.error(err instanceof Error ? err.message : '加载审批任务失败');
        }
      });
    return () => {
      cancelled = true;
    };
  }, [message]);

  const openAction = (mode: 'approve' | 'reject', task: WorkflowTask) => {
    setComment('');
    setActionModal({ mode, task });
  };

  const handleActionSubmit = async () => {
    if (!actionModal) return;
    if (actionModal.mode === 'reject' && !comment.trim()) {
      void message.warning('驳回时必须填写原因');
      return;
    }
    setSubmitting(true);
    try {
      if (actionModal.mode === 'approve') {
        const inst = await approveWorkflowTask(actionModal.task.id, comment);
        void message.success(
          inst.status === 'APPROVED' ? '审批已全部通过，关联单据已生效' : '当前节点通过，已流转至下一节点',
        );
      } else {
        await rejectWorkflowTask(actionModal.task.id, comment);
        void message.success('已驳回审批任务');
      }
      setActionModal(null);
      await loadTasks();
    } catch (err) {
      void message.error(err instanceof Error ? err.message : '审批操作失败');
    } finally {
      setSubmitting(false);
    }
  };

  const openTrace = async (task: WorkflowTask) => {
    setTraceOpen(true);
    setTraceLoading(true);
    try {
      const resp = await fetchWorkflowInstances(task.bizType, task.bizId);
      setTraceInstances(resp.items);
    } catch (err) {
      void message.error(err instanceof Error ? err.message : '加载审批轨迹失败');
    } finally {
      setTraceLoading(false);
    }
  };

  const columns: ColumnsType<WorkflowTask> = [
    {
      title: '流程 / 节点',
      render: (_, r) => (
        <Space direction="vertical" size={0}>
          <Typography.Text strong>{r.flowName ?? r.flowCode ?? '审批流'}</Typography.Text>
          <Typography.Text type="secondary" style={{ fontSize: 12 }}>
            节点 {r.nodeOrder}：{r.nodeName}
          </Typography.Text>
        </Space>
      ),
    },
    {
      title: '业务单据',
      render: (_, r) => (
        <Space direction="vertical" size={0}>
          <span>{r.bizType === 'BUSINESS_DAILY' ? '营业日报' : r.bizType}</span>
          <Typography.Text type="secondary" style={{ fontSize: 12 }}>
            {r.bizDate ?? r.bizId.slice(0, 8)}
            {r.storeName ? ` · ${r.storeName}` : ''}
          </Typography.Text>
        </Space>
      ),
    },
    {
      title: '提交人',
      dataIndex: 'submittedByName',
      width: 110,
      render: (val: string | null) => val || '-',
    },
    {
      title: '当前状态',
      dataIndex: 'status',
      width: 100,
      render: (val: string) => {
        const meta = TASK_STATUS_META[val] ?? { label: val, color: 'default' };
        return <Tag color={meta.color}>{meta.label}</Tag>;
      },
    },
    {
      title: '处理人 / 意见',
      render: (_, r) =>
        r.status === 'PENDING' ? (
          <Typography.Text type="secondary">{r.approverRef}</Typography.Text>
        ) : (
          <Space direction="vertical" size={0}>
            <span>{r.assigneeName ?? '-'}</span>
            <Typography.Text type="secondary" style={{ fontSize: 12 }}>
              {r.comment || '-'}
            </Typography.Text>
          </Space>
        ),
    },
    {
      title: '操作',
      width: 210,
      render: (_, r) => (
        <Space size={4}>
          {activeTab === 'pending' && canHandle && r.canHandle && (
            <>
              <Button
                type="link"
                size="small"
                icon={<CheckOutlined />}
                onClick={() => openAction('approve', r)}
              >
                通过
              </Button>
              <Button
                type="link"
                danger
                size="small"
                icon={<CloseOutlined />}
                onClick={() => openAction('reject', r)}
              >
                驳回
              </Button>
            </>
          )}
          {activeTab === 'pending' && !r.canHandle && (
            <Typography.Text type="secondary" style={{ fontSize: 12 }}>
              {isSuperAdmin ? '只读查看' : '不可自审'}
            </Typography.Text>
          )}
          <Button
            type="link"
            size="small"
            icon={<HistoryOutlined />}
            onClick={() => void openTrace(r)}
          >
            轨迹
          </Button>
        </Space>
      ),
    },
  ];

  return (
    <Space direction="vertical" size={16} style={{ width: '100%' }}>
      <div
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'flex-end',
          flexWrap: 'wrap',
          gap: 12,
        }}
      >
        <Button icon={<ReloadOutlined />} onClick={() => void loadTasks()}>
          刷新
        </Button>
      </div>
      <Card>
        <Tabs
          activeKey={activeTab}
          onChange={(k) => setActiveTab(k as 'pending' | 'done')}
          items={[
            {
              key: 'pending',
              label: `待办 (${pendingItems.length})`,
              children: (
                <Table<WorkflowTask>
                  rowKey="id"
                  loading={loading}
                  columns={columns}
                  dataSource={pendingItems}
                  pagination={{ pageSize: 10 }}
                  scroll={{ x: 860 }}
                />
              ),
            },
            {
              key: 'done',
              label: `已办 / 记录 (${doneItems.length})`,
              children: (
                <Table<WorkflowTask>
                  rowKey="id"
                  loading={loading}
                  columns={columns}
                  dataSource={doneItems}
                  pagination={{ pageSize: 10 }}
                  scroll={{ x: 860 }}
                />
              ),
            },
          ]}
        />
      </Card>

      <Modal
        title={actionModal?.mode === 'approve' ? '审批通过' : '驳回审批'}
        open={Boolean(actionModal)}
        onCancel={() => setActionModal(null)}
        onOk={() => void handleActionSubmit()}
        confirmLoading={submitting}
        okButtonProps={{ danger: actionModal?.mode === 'reject' }}
        destroyOnClose
      >
        <Typography.Paragraph>
          节点：{actionModal?.task.nodeOrder}. {actionModal?.task.nodeName}（
          {actionModal?.task.bizDate ?? actionModal?.task.bizId.slice(0, 8)}）
        </Typography.Paragraph>
        <Input.TextArea
          rows={3}
          value={comment}
          onChange={(e) => setComment(e.target.value)}
          placeholder={
            actionModal?.mode === 'reject' ? '必填：请填写驳回原因' : '选填：可填写审核意见'
          }
        />
      </Modal>

      <Drawer
        title="审批流转轨迹"
        open={traceOpen}
        width={520}
        onClose={() => setTraceOpen(false)}
        loading={traceLoading}
      >
        {traceInstances.length === 0 ? (
          <Typography.Text type="secondary">暂无审批实例记录</Typography.Text>
        ) : (
          traceInstances.map((inst) => {
            const meta = INSTANCE_STATUS_META[inst.status] ?? {
              label: inst.status,
              color: 'default',
            };
            return (
              <Card
                key={inst.id}
                size="small"
                style={{ marginBottom: 16 }}
                title={`${inst.flowName ?? inst.flowCode ?? '审批流'} (v${inst.definitionVersion})`}
                extra={<Tag color={meta.color}>{meta.label}</Tag>}
              >
                <Typography.Paragraph type="secondary" style={{ fontSize: 12 }}>
                  发起人：{inst.submittedByName ?? '-'} · 当前节点序号：{inst.currentNodeOrder}
                </Typography.Paragraph>
                <Timeline
                  items={inst.tasks.map((t) => {
                    const tm = TASK_STATUS_META[t.status] ?? { label: t.status, color: 'gray' };
                    return {
                      color:
                        t.status === 'APPROVED'
                          ? 'green'
                          : t.status === 'REJECTED'
                            ? 'red'
                            : t.status === 'PENDING'
                              ? 'blue'
                              : 'gray',
                      children: (
                        <div>
                          <Typography.Text strong>
                            {t.nodeOrder}. {t.nodeName}
                          </Typography.Text>{' '}
                          <Tag color={tm.color}>{tm.label}</Tag>
                          <div style={{ fontSize: 12, color: '#666' }}>
                            审批对象：{t.approverRef}
                            {t.assigneeName ? ` · 处理人：${t.assigneeName}` : ''}
                          </div>
                          {t.comment && (
                            <div style={{ fontSize: 12, marginTop: 2 }}>意见：{t.comment}</div>
                          )}
                        </div>
                      ),
                    };
                  })}
                />
              </Card>
            );
          })
        )}
      </Drawer>
    </Space>
  );
}
