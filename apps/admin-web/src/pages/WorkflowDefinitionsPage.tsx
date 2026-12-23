import {
  DeleteOutlined,
  EditOutlined,
  PlusOutlined,
  ReloadOutlined,
} from '@ant-design/icons';
import {
  Button,
  Card,
  Form,
  Input,
  Modal,
  Select,
  Space,
  Table,
  Tag,
  Typography,
  App,
} from 'antd';
import type { ColumnsType } from 'antd/es/table';
import { useCallback, useEffect, useState } from 'react';
import {
  createWorkflowDefinition,
  fetchWorkflowDefinitions,
  updateWorkflowDefinition,
  type WorkflowDefinition,
  type WorkflowNodeInput,
} from '../api/workflows';
import { useAuth } from '../stores/authContext';
import { PERMISSIONS } from '../permissions/registry';

const BIZ_TYPE_LABELS: Record<string, string> = {
  BUSINESS_DAILY: '营业日报',
  REPORT_ADJUSTMENT: '更正申请',
};

const ROLE_OPTIONS = [
  { label: '经营管理员 / 店长（任一）', value: 'STORE_ADMIN,STORE_MANAGER' },
  { label: '门店经营管理员 (STORE_ADMIN)', value: 'STORE_ADMIN' },
  { label: '店长 (STORE_MANAGER)', value: 'STORE_MANAGER' },
  { label: '员工 (EMPLOYEE)', value: 'EMPLOYEE' },
  { label: '系统超级管理员 (SUPER_ADMIN)', value: 'SUPER_ADMIN' },
];

interface DefinitionFormValues {
  flowCode: string;
  flowName: string;
  bizType: 'BUSINESS_DAILY' | 'REPORT_ADJUSTMENT';
  status: 'ACTIVE' | 'DISABLED';
  description?: string;
  nodes: WorkflowNodeInput[];
}

export function WorkflowDefinitionsPage() {
  const { message } = App.useApp();
  const { hasPermission } = useAuth();
  const canManage = hasPermission(PERMISSIONS.WORKFLOW_DEFINITION_MANAGE);

  const [loading, setLoading] = useState(false);
  const [items, setItems] = useState<WorkflowDefinition[]>([]);
  const [modalOpen, setModalOpen] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [editing, setEditing] = useState<WorkflowDefinition | null>(null);
  const [form] = Form.useForm<DefinitionFormValues>();

  const loadDefinitions = useCallback(async () => {
    setLoading(true);
    try {
      const resp = await fetchWorkflowDefinitions();
      setItems(resp.items);
    } catch (err) {
      void message.error(err instanceof Error ? err.message : '加载流程定义失败');
    } finally {
      setLoading(false);
    }
  }, [message]);

  useEffect(() => {
    let cancelled = false;
    fetchWorkflowDefinitions()
      .then((resp) => {
        if (!cancelled) {
          setItems(resp.items);
        }
      })
      .catch((err) => {
        if (!cancelled) {
          void message.error(err instanceof Error ? err.message : '加载流程定义失败');
        }
      });
    return () => {
      cancelled = true;
    };
  }, [message]);

  const openCreateModal = () => {
    setEditing(null);
    form.setFieldsValue({
      flowCode: '',
      flowName: '',
      bizType: 'BUSINESS_DAILY',
      status: 'ACTIVE',
      description: '',
      nodes: [
        {
          nodeName: '店长审核',
          approverType: 'ROLE',
          approverRef: 'STORE_MANAGER',
          approvalMode: 'ANY',
          scopeMode: 'STORE',
        },
      ],
    });
    setModalOpen(true);
  };

  const openEditModal = (record: WorkflowDefinition) => {
    setEditing(record);
    form.setFieldsValue({
      flowCode: record.flowCode,
      flowName: record.flowName,
      bizType: record.bizType,
      status: record.status,
      description: record.description ?? '',
      nodes: record.nodes.map((n) => ({
        nodeName: n.nodeName,
        approverType: n.approverType,
        approverRef: n.approverRef,
        approvalMode: n.approvalMode,
        scopeMode: n.scopeMode,
      })),
    });
    setModalOpen(true);
  };

  const handleSubmit = async () => {
    const values = await form.validateFields();
    setSubmitting(true);
    try {
      if (editing) {
        await updateWorkflowDefinition(editing.id, {
          flowName: values.flowName,
          status: values.status,
          description: values.description || null,
          nodes: values.nodes,
        });
        void message.success('已发布新版本流程配置，不影响在途实例');
      } else {
        await createWorkflowDefinition({
          flowCode: values.flowCode,
          flowName: values.flowName,
          bizType: values.bizType,
          status: values.status,
          description: values.description || null,
          nodes: values.nodes,
        });
        void message.success('流程定义创建成功');
      }
      setModalOpen(false);
      await loadDefinitions();
    } catch (err) {
      void message.error(err instanceof Error ? err.message : '保存流程定义失败');
    } finally {
      setSubmitting(false);
    }
  };

  const columns: ColumnsType<WorkflowDefinition> = [
    { title: '流程编码', dataIndex: 'flowCode', width: 200 },
    { title: '流程名称', dataIndex: 'flowName', width: 160 },
    {
      title: '业务类型',
      dataIndex: 'bizType',
      width: 120,
      render: (val: string) => <Tag color="blue">{BIZ_TYPE_LABELS[val] ?? val}</Tag>,
    },
    {
      title: '版本',
      dataIndex: 'version',
      width: 80,
      render: (val: number) => <Tag>v{val}</Tag>,
    },
    {
      title: '状态',
      dataIndex: 'status',
      width: 90,
      render: (val: string) => (
        <Tag color={val === 'ACTIVE' ? 'success' : 'default'}>
          {val === 'ACTIVE' ? '启用' : '停用'}
        </Tag>
      ),
    },
    {
      title: '审批节点',
      dataIndex: 'nodes',
      render: (nodes: WorkflowDefinition['nodes']) => (
        <Space wrap size={[4, 4]}>
          {nodes.map((n) => (
            <Tag key={n.id} color="processing">
              {n.nodeOrder}. {n.nodeName}（{n.approverRef} ·{' '}
              {n.approvalMode === 'ALL' ? '会签' : '或签'}）
            </Tag>
          ))}
        </Space>
      ),
    },
    {
      title: '说明',
      dataIndex: 'description',
      ellipsis: true,
      render: (val: string | null) => val || '-',
    },
    {
      title: '操作',
      width: 120,
      render: (_, record) =>
        canManage ? (
          <Button
            type="link"
            size="small"
            icon={<EditOutlined />}
            onClick={() => openEditModal(record)}
          >
            发新版
          </Button>
        ) : (
          '-'
        ),
    },
  ];

  return (
    <Space direction="vertical" size={16} style={{ width: '100%' }}>
      <Card
        title="审批流配置"
        extra={
          <Space>
            <Button icon={<ReloadOutlined />} onClick={() => void loadDefinitions()}>
              刷新
            </Button>
            {canManage && (
              <Button type="primary" icon={<PlusOutlined />} onClick={openCreateModal}>
                新建流程
              </Button>
            )}
          </Space>
        }
      >
        <Typography.Paragraph type="secondary" style={{ marginBottom: 12 }}>
          修改已有流程会自动生成新版本（旧版本停用保留），正在审批中的历史单据仍按发起时快照继续流转。
        </Typography.Paragraph>
        <Table<WorkflowDefinition>
          rowKey="id"
          loading={loading}
          columns={columns}
          dataSource={items}
          pagination={{ pageSize: 10 }}
          scroll={{ x: 960 }}
        />
      </Card>

      <Modal
        title={editing ? `基于 ${editing.flowCode} v${editing.version} 发布新版本` : '新建审批流'}
        open={modalOpen}
        width={760}
        onCancel={() => setModalOpen(false)}
        onOk={() => void handleSubmit()}
        confirmLoading={submitting}
        destroyOnClose
      >
        <Form form={form} layout="vertical">
          <Space style={{ width: '100%' }} size={16} wrap>
            <Form.Item
              name="flowCode"
              label="流程编码"
              rules={[{ required: true, message: '请输入流程编码' }]}
              style={{ width: 220 }}
            >
              <Input disabled={Boolean(editing)} placeholder="如 business_daily_approval" />
            </Form.Item>
            <Form.Item
              name="flowName"
              label="流程名称"
              rules={[{ required: true, message: '请输入流程名称' }]}
              style={{ width: 220 }}
            >
              <Input placeholder="如 营业日报审批流" />
            </Form.Item>
            <Form.Item name="bizType" label="业务类型" style={{ width: 140 }}>
              <Select
                disabled={Boolean(editing)}
                options={[
                  { label: '营业日报', value: 'BUSINESS_DAILY' },
                  { label: '更正申请', value: 'REPORT_ADJUSTMENT' },
                ]}
              />
            </Form.Item>
            <Form.Item name="status" label="状态" style={{ width: 100 }}>
              <Select
                options={[
                  { label: '启用', value: 'ACTIVE' },
                  { label: '停用', value: 'DISABLED' },
                ]}
              />
            </Form.Item>
          </Space>

          <Form.Item name="description" label="说明">
            <Input.TextArea rows={2} placeholder="选填，说明适用范围或变更原因" />
          </Form.Item>

          <Typography.Text strong>有序审批节点</Typography.Text>
          <Form.List
            name="nodes"
            rules={[
              {
                validator: async (_, nodes) => {
                  if (!nodes || nodes.length < 1) {
                    return Promise.reject(new Error('至少需要配置 1 个审批节点'));
                  }
                },
              },
            ]}
          >
            {(fields, { add, remove }, { errors }) => (
              <div style={{ marginTop: 8 }}>
                {fields.map(({ key, name, ...restField }, index) => (
                  <Card
                    key={key}
                    size="small"
                    style={{ marginBottom: 8 }}
                    title={`节点 ${index + 1}`}
                    extra={
                      fields.length > 1 ? (
                        <Button
                          type="text"
                          danger
                          size="small"
                          icon={<DeleteOutlined />}
                          onClick={() => remove(name)}
                        >
                          移除
                        </Button>
                      ) : null
                    }
                  >
                    <Space wrap size={12} style={{ width: '100%' }}>
                      <Form.Item
                        {...restField}
                        name={[name, 'nodeName']}
                        label="节点名称"
                        rules={[{ required: true, message: '请输入节点名称' }]}
                        style={{ marginBottom: 0, width: 150 }}
                      >
                        <Input placeholder="如 财务复核" />
                      </Form.Item>
                      <Form.Item
                        {...restField}
                        name={[name, 'approverType']}
                        label="审批人类型"
                        style={{ marginBottom: 0, width: 110 }}
                      >
                        <Select
                          options={[
                            { label: '角色', value: 'ROLE' },
                            { label: '用户UUID', value: 'USER' },
                          ]}
                        />
                      </Form.Item>
                      <Form.Item
                        noStyle
                        shouldUpdate={(prev, cur) =>
                          prev.nodes?.[name]?.approverType !== cur.nodes?.[name]?.approverType
                        }
                      >
                        {({ getFieldValue }) => {
                          const type = getFieldValue(['nodes', name, 'approverType']);
                          return (
                            <Form.Item
                              {...restField}
                              name={[name, 'approverRef']}
                              label={type === 'USER' ? '用户 UUID' : '审批角色'}
                              rules={[{ required: true, message: '请填写审批对象' }]}
                              style={{ marginBottom: 0, width: 200 }}
                            >
                              {type === 'USER' ? (
                                <Input placeholder="输入用户 UUID" />
                              ) : (
                                <Select options={ROLE_OPTIONS} />
                              )}
                            </Form.Item>
                          );
                        }}
                      </Form.Item>
                      <Form.Item
                        {...restField}
                        name={[name, 'approvalMode']}
                        label="模式"
                        style={{ marginBottom: 0, width: 96 }}
                      >
                        <Select
                          options={[
                            { label: '或签', value: 'ANY' },
                            { label: '会签', value: 'ALL' },
                          ]}
                        />
                      </Form.Item>
                      <Form.Item
                        {...restField}
                        name={[name, 'scopeMode']}
                        label="范围"
                        style={{ marginBottom: 0, width: 96 }}
                      >
                        <Select
                          options={[
                            { label: '本店', value: 'STORE' },
                            { label: '全局', value: 'ALL' },
                          ]}
                        />
                      </Form.Item>
                    </Space>
                  </Card>
                ))}
                <Button
                  type="dashed"
                  block
                  icon={<PlusOutlined />}
                  onClick={() =>
                    add({
                      nodeName: `审批节点 ${fields.length + 1}`,
                      approverType: 'ROLE',
                      approverRef: 'STORE_MANAGER',
                      approvalMode: 'ANY',
                      scopeMode: 'ALL',
                    })
                  }
                >
                  添加审批节点
                </Button>
                <Form.ErrorList errors={errors} />
              </div>
            )}
          </Form.List>
        </Form>
      </Modal>
    </Space>
  );
}
