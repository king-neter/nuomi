import { useCallback, useEffect, useState } from 'react';
import {
  DeleteOutlined,
  EditOutlined,
  PlusOutlined,
  ReloadOutlined,
  SearchOutlined,
} from '@ant-design/icons';
import {
  Alert,
  App,
  Button,
  Card,
  Col,
  Empty,
  Form,
  Input,
  InputNumber,
  Modal,
  Popconfirm,
  Row,
  Select,
  Space,
  Switch,
  Table,
  Tag,
  Tooltip,
  Typography,
} from 'antd';
import type { ColumnsType } from 'antd/es/table';
import {
  createDictItem,
  createDictType,
  deleteDictItem,
  deleteDictType,
  fetchDictItems,
  fetchDictTypes,
  updateDictItem,
  updateDictType,
  type DictItem,
  type DictTypeItem,
} from '../api/dicts';
import { PERMISSIONS } from '../permissions/registry';
import { useAuth } from '../stores/authContext';
import { getErrorMessage } from '../utils/format';

interface DictTypeFormValues {
  dictCode: string;
  dictName: string;
  status: string;
  description?: string;
}

interface DictItemFormValues {
  itemLabel: string;
  itemValue: string;
  sortOrder: number;
  tagColor?: string;
  isDefault: boolean;
  status: string;
  remark?: string;
}

const STATUS_OPTIONS = [
  { value: 'ACTIVE', label: '启用' },
  { value: 'DISABLED', label: '停用' },
];

const TAG_COLOR_OPTIONS = [
  { value: 'default', label: '默认灰' },
  { value: 'success', label: '成功绿' },
  { value: 'processing', label: '进行蓝' },
  { value: 'warning', label: '警告橙' },
  { value: 'error', label: '错误红' },
  { value: 'blue', label: '蓝色' },
  { value: 'cyan', label: '青色' },
  { value: 'gold', label: '金色' },
  { value: 'purple', label: '紫色' },
];

export function DictsPage() {
  const { message } = App.useApp();
  const { hasPermission } = useAuth();

  const canCreate = hasPermission(PERMISSIONS.SYSTEM_DICT_CREATE);
  const canUpdate = hasPermission(PERMISSIONS.SYSTEM_DICT_UPDATE);
  const canDelete = hasPermission(PERMISSIONS.SYSTEM_DICT_DELETE);

  const [keyword, setKeyword] = useState('');
  const [types, setTypes] = useState<DictTypeItem[]>([]);
  const [typesLoading, setTypesLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [selectedType, setSelectedType] = useState<DictTypeItem | null>(null);

  const [items, setItems] = useState<DictItem[]>([]);
  const [itemsLoading, setItemsLoading] = useState(false);

  const [typeModalOpen, setTypeModalOpen] = useState(false);
  const [editingType, setEditingType] = useState<DictTypeItem | null>(null);
  const [typeSaving, setTypeSaving] = useState(false);
  const [typeForm] = Form.useForm<DictTypeFormValues>();

  const [itemModalOpen, setItemModalOpen] = useState(false);
  const [editingItem, setEditingItem] = useState<DictItem | null>(null);
  const [itemSaving, setItemSaving] = useState(false);
  const [itemForm] = Form.useForm<DictItemFormValues>();

  const loadTypes = useCallback(async (search = '', preferredId?: string) => {
    setTypesLoading(true);
    setError(null);
    try {
      const res = await fetchDictTypes({ keyword: search || undefined });
      setTypes(res.items);
      setSelectedType((prev) => {
        const targetId = preferredId ?? prev?.id;
        if (targetId) {
          const found = res.items.find((t) => t.id === targetId);
          if (found) {
            return found;
          }
        }
        return res.items[0] ?? null;
      });
    } catch (err) {
      setError(getErrorMessage(err, '获取字典类型失败'));
    } finally {
      setTypesLoading(false);
    }
  }, []);

  const loadItems = useCallback(async (typeId: string) => {
    setItemsLoading(true);
    try {
      const res = await fetchDictItems(typeId);
      setItems(res.items);
    } catch (err) {
      message.error(getErrorMessage(err, '获取字典项失败'));
      setItems([]);
    } finally {
      setItemsLoading(false);
    }
  }, [message]);

  useEffect(() => {
    let active = true;
    fetchDictTypes()
      .then((res) => {
        if (!active) {
          return;
        }
        setTypes(res.items);
        setSelectedType(res.items[0] ?? null);
        setError(null);
      })
      .catch((err: unknown) => {
        if (active) {
          setError(getErrorMessage(err, '获取字典类型失败'));
        }
      })
      .finally(() => {
        if (active) {
          setTypesLoading(false);
        }
      });
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    if (!selectedType) {
      return;
    }
    let active = true;
    fetchDictItems(selectedType.id)
      .then((res) => {
        if (active) {
          setItems(res.items);
        }
      })
      .catch((err: unknown) => {
        if (active) {
          message.error(getErrorMessage(err, '获取字典项失败'));
          setItems([]);
        }
      });
    return () => {
      active = false;
    };
  }, [selectedType, message]);

  const openCreateTypeModal = () => {
    setEditingType(null);
    typeForm.setFieldsValue({
      dictCode: '',
      dictName: '',
      status: 'ACTIVE',
      description: '',
    });
    setTypeModalOpen(true);
  };

  const openEditTypeModal = (record: DictTypeItem) => {
    setEditingType(record);
    typeForm.setFieldsValue({
      dictCode: record.dictCode,
      dictName: record.dictName,
      status: record.status,
      description: record.description ?? '',
    });
    setTypeModalOpen(true);
  };

  const handleSaveType = async (values: DictTypeFormValues) => {
    setTypeSaving(true);
    try {
      let saved: DictTypeItem;
      if (editingType) {
        saved = await updateDictType(editingType.id, {
          dictName: values.dictName.trim(),
          status: values.status,
          description: values.description?.trim() ?? '',
        });
        message.success('字典类型已更新');
      } else {
        saved = await createDictType({
          dictCode: values.dictCode.trim(),
          dictName: values.dictName.trim(),
          status: values.status,
          description: values.description?.trim() || null,
        });
        message.success('字典类型创建成功');
      }
      setTypeModalOpen(false);
      await loadTypes(keyword, saved.id);
    } catch (err) {
      message.error(getErrorMessage(err, editingType ? '更新字典类型失败' : '创建字典类型失败'));
    } finally {
      setTypeSaving(false);
    }
  };

  const handleDeleteType = async (record: DictTypeItem) => {
    try {
      await deleteDictType(record.id);
      message.success('字典类型已删除');
      const nextPreferred = selectedType?.id === record.id ? undefined : selectedType?.id;
      await loadTypes(keyword, nextPreferred);
    } catch (err) {
      message.error(getErrorMessage(err, '删除字典类型失败'));
    }
  };

  const openCreateItemModal = () => {
    if (!selectedType) {
      return;
    }
    setEditingItem(null);
    const nextSort = items.length > 0 ? Math.max(...items.map((i) => i.sortOrder)) + 1 : 1;
    itemForm.setFieldsValue({
      itemLabel: '',
      itemValue: '',
      sortOrder: nextSort,
      tagColor: 'default',
      isDefault: false,
      status: 'ACTIVE',
      remark: '',
    });
    setItemModalOpen(true);
  };

  const openEditItemModal = (record: DictItem) => {
    setEditingItem(record);
    itemForm.setFieldsValue({
      itemLabel: record.itemLabel,
      itemValue: record.itemValue,
      sortOrder: record.sortOrder,
      tagColor: record.tagColor ?? 'default',
      isDefault: record.isDefault,
      status: record.status,
      remark: record.remark ?? '',
    });
    setItemModalOpen(true);
  };

  const handleSaveItem = async (values: DictItemFormValues) => {
    if (!selectedType) {
      return;
    }
    setItemSaving(true);
    try {
      if (editingItem) {
        await updateDictItem(editingItem.id, {
          itemLabel: values.itemLabel.trim(),
          itemValue: values.itemValue.trim(),
          sortOrder: values.sortOrder,
          tagColor: values.tagColor ?? 'default',
          isDefault: values.isDefault,
          status: values.status,
          remark: values.remark?.trim() ?? '',
        });
        message.success('字典项已更新');
      } else {
        await createDictItem(selectedType.id, {
          itemLabel: values.itemLabel.trim(),
          itemValue: values.itemValue.trim(),
          sortOrder: values.sortOrder,
          tagColor: values.tagColor ?? 'default',
          isDefault: values.isDefault,
          status: values.status,
          remark: values.remark?.trim() || null,
        });
        message.success('字典项创建成功');
      }
      setItemModalOpen(false);
      await Promise.all([loadItems(selectedType.id), loadTypes(keyword, selectedType.id)]);
    } catch (err) {
      message.error(getErrorMessage(err, editingItem ? '更新字典项失败' : '创建字典项失败'));
    } finally {
      setItemSaving(false);
    }
  };

  const handleDeleteItem = async (record: DictItem) => {
    if (!selectedType) {
      return;
    }
    try {
      await deleteDictItem(record.id);
      message.success('字典项已删除');
      await Promise.all([loadItems(selectedType.id), loadTypes(keyword, selectedType.id)]);
    } catch (err) {
      message.error(getErrorMessage(err, '删除字典项失败'));
    }
  };

  const typeColumns: ColumnsType<DictTypeItem> = [
    {
      title: '字典名称 / 编码',
      key: 'name',
      render: (_, r) => (
        <Space orientation="vertical" size={0}>
          <Space size={6}>
            <Typography.Text strong>{r.dictName}</Typography.Text>
            {r.isSystem && (
              <Tag color="gold" style={{ marginInlineEnd: 0 }}>
                内置
              </Tag>
            )}
          </Space>
          <Typography.Text code style={{ fontSize: 12 }}>
            {r.dictCode}
          </Typography.Text>
        </Space>
      ),
    },
    {
      title: '项数',
      dataIndex: 'itemCount',
      key: 'itemCount',
      width: 64,
      align: 'center',
    },
    {
      title: '状态',
      dataIndex: 'status',
      key: 'status',
      width: 72,
      render: (status: string) =>
        status === 'ACTIVE' ? (
          <Tag color="success" style={{ marginInlineEnd: 0 }}>
            启用
          </Tag>
        ) : (
          <Tag style={{ marginInlineEnd: 0 }}>停用</Tag>
        ),
    },
    {
      title: '操作',
      key: 'actions',
      width: 88,
      render: (_, record) => (
        <Space size={2} onClick={(e) => e.stopPropagation()}>
          {canUpdate && (
            <Button
              type="link"
              size="small"
              icon={<EditOutlined />}
              onClick={() => openEditTypeModal(record)}
            />
          )}
          {canDelete &&
            (record.isSystem ? (
              <Tooltip title="系统内置字典禁止删除">
                <Button type="link" size="small" danger icon={<DeleteOutlined />} disabled />
              </Tooltip>
            ) : (
              <Popconfirm
                title={`确认删除字典「${record.dictName}」？`}
                description="将同时删除该字典下的全部字典项。"
                onConfirm={() => void handleDeleteType(record)}
              >
                <Button type="link" size="small" danger icon={<DeleteOutlined />} />
              </Popconfirm>
            ))}
        </Space>
      ),
    },
  ];

  const itemColumns: ColumnsType<DictItem> = [
    {
      title: '显示标签',
      dataIndex: 'itemLabel',
      key: 'itemLabel',
      width: 140,
      render: (label: string, r) => (
        <Space size={6}>
          <Tag color={r.tagColor || 'default'} style={{ marginInlineEnd: 0 }}>
            {label}
          </Tag>
          {r.isDefault && (
            <Tag color="blue" style={{ marginInlineEnd: 0 }}>
              默认
            </Tag>
          )}
        </Space>
      ),
    },
    {
      title: '字典键值',
      dataIndex: 'itemValue',
      key: 'itemValue',
      width: 140,
      render: (val: string) => <Typography.Text code>{val}</Typography.Text>,
    },
    {
      title: '排序',
      dataIndex: 'sortOrder',
      key: 'sortOrder',
      width: 72,
      align: 'center',
    },
    {
      title: '状态',
      dataIndex: 'status',
      key: 'status',
      width: 80,
      render: (status: string) =>
        status === 'ACTIVE' ? (
          <Tag color="success">启用</Tag>
        ) : (
          <Tag color="default">停用</Tag>
        ),
    },
    {
      title: '备注',
      dataIndex: 'remark',
      key: 'remark',
      ellipsis: true,
      render: (val: string | null) => val || '-',
    },
    {
      title: '操作',
      key: 'actions',
      width: 130,
      render: (_, record) => (
        <Space size={2}>
          {canUpdate && (
            <Button
              type="link"
              size="small"
              icon={<EditOutlined />}
              onClick={() => openEditItemModal(record)}
            >
              编辑
            </Button>
          )}
          {canDelete && (
            <Popconfirm
              title={`确认删除字典项「${record.itemLabel}」？`}
              onConfirm={() => void handleDeleteItem(record)}
            >
              <Button type="link" size="small" danger icon={<DeleteOutlined />}>
                删除
              </Button>
            </Popconfirm>
          )}
        </Space>
      ),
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
            字典管理
          </Typography.Title>
          <Typography.Text type="secondary">
            统一维护系统键值字典（例如 yes_no：是=1，否=0），提供公共查询接口 /api/v1/dicts/data/{'{dictCode}'}
          </Typography.Text>
        </div>
        <Space>
          <Button
            icon={<ReloadOutlined />}
            loading={typesLoading}
            onClick={() => void loadTypes(keyword, selectedType?.id)}
          >
            刷新
          </Button>
          {canCreate && (
            <Button type="primary" icon={<PlusOutlined />} onClick={openCreateTypeModal}>
              新建字典类型
            </Button>
          )}
        </Space>
      </div>

      {error && (
        <Alert
          type="error"
          showIcon
          title="加载字典列表失败"
          description={error}
          action={
            <Button size="small" onClick={() => void loadTypes(keyword, selectedType?.id)}>
              重试
            </Button>
          }
        />
      )}

      <Row gutter={[16, 16]}>
        <Col xs={24} lg={10}>
          <Card
            size="small"
            title="字典类型"
            extra={
              <Input
                allowClear
                size="small"
                style={{ width: 180 }}
                prefix={<SearchOutlined />}
                placeholder="编码或名称"
                value={keyword}
                onChange={(e) => setKeyword(e.target.value)}
                onPressEnter={() => void loadTypes(keyword, selectedType?.id)}
              />
            }
          >
            <Table<DictTypeItem>
              rowKey="id"
              size="small"
              loading={typesLoading}
              columns={typeColumns}
              dataSource={types}
              pagination={false}
              locale={{ emptyText: <Empty description="暂无字典类型" /> }}
              onRow={(record) => ({
                onClick: () => setSelectedType(record),
                style: {
                  cursor: 'pointer',
                  background: selectedType?.id === record.id ? '#e6f4ff' : undefined,
                },
              })}
            />
          </Card>
        </Col>

        <Col xs={24} lg={14}>
          <Card
            size="small"
            title={
              selectedType ? (
                <Space size={8} wrap>
                  <span>字典项 · {selectedType.dictName}</span>
                  <Typography.Text code>{selectedType.dictCode}</Typography.Text>
                </Space>
              ) : (
                '字典项'
              )
            }
            extra={
              selectedType && canCreate ? (
                <Button
                  type="primary"
                  size="small"
                  icon={<PlusOutlined />}
                  onClick={openCreateItemModal}
                >
                  新增字典项
                </Button>
              ) : null
            }
          >
            {selectedType ? (
              <Table<DictItem>
                rowKey="id"
                size="small"
                loading={itemsLoading}
                columns={itemColumns}
                dataSource={items}
                pagination={false}
                scroll={{ x: 640 }}
                locale={{ emptyText: <Empty description="该字典暂无明细项" /> }}
              />
            ) : (
              <Empty description="请在左侧选择一个字典类型" />
            )}
          </Card>
        </Col>
      </Row>

      <Modal
        title={editingType ? `编辑字典类型：${editingType.dictCode}` : '新建字典类型'}
        open={typeModalOpen}
        onCancel={() => setTypeModalOpen(false)}
        onOk={() => typeForm.submit()}
        confirmLoading={typeSaving}
        destroyOnHidden
      >
        <Form<DictTypeFormValues>
          form={typeForm}
          layout="vertical"
          onFinish={(values) => void handleSaveType(values)}
        >
          <Form.Item
            label="字典编码"
            name="dictCode"
            rules={[
              { required: true, whitespace: true, message: '请输入字典编码' },
              {
                pattern: /^[a-z][a-z0-9_]{1,63}$/,
                message: '以小写字母开头，仅含小写字母、数字和下划线（如 yes_no）',
              },
            ]}
          >
            <Input placeholder="例如：yes_no" disabled={Boolean(editingType)} />
          </Form.Item>
          <Form.Item
            label="字典名称"
            name="dictName"
            rules={[{ required: true, whitespace: true, message: '请输入字典名称' }]}
          >
            <Input placeholder="例如：是否开关" />
          </Form.Item>
          <Form.Item label="状态" name="status" rules={[{ required: true }]}>
            <Select options={STATUS_OPTIONS} />
          </Form.Item>
          <Form.Item label="说明" name="description">
            <Input.TextArea rows={3} placeholder="选填，描述字典用途" />
          </Form.Item>
        </Form>
      </Modal>

      <Modal
        title={editingItem ? `编辑字典项：${editingItem.itemLabel}` : '新增字典项'}
        open={itemModalOpen}
        onCancel={() => setItemModalOpen(false)}
        onOk={() => itemForm.submit()}
        confirmLoading={itemSaving}
        destroyOnHidden
      >
        <Form<DictItemFormValues>
          form={itemForm}
          layout="vertical"
          onFinish={(values) => void handleSaveItem(values)}
        >
          <Form.Item
            label="显示标签"
            name="itemLabel"
            rules={[{ required: true, whitespace: true, message: '请输入显示标签' }]}
          >
            <Input placeholder="例如：是" />
          </Form.Item>
          <Form.Item
            label="字典键值"
            name="itemValue"
            rules={[{ required: true, whitespace: true, message: '请输入字典键值' }]}
          >
            <Input placeholder="例如：1" />
          </Form.Item>
          <Row gutter={12}>
            <Col span={8}>
              <Form.Item label="排序" name="sortOrder" rules={[{ required: true }]}>
                <InputNumber style={{ width: '100%' }} precision={0} />
              </Form.Item>
            </Col>
            <Col span={8}>
              <Form.Item label="标签颜色" name="tagColor">
                <Select options={TAG_COLOR_OPTIONS} />
              </Form.Item>
            </Col>
            <Col span={8}>
              <Form.Item label="状态" name="status" rules={[{ required: true }]}>
                <Select options={STATUS_OPTIONS} />
              </Form.Item>
            </Col>
          </Row>
          <Form.Item label="设为默认项" name="isDefault" valuePropName="checked">
            <Switch />
          </Form.Item>
          <Form.Item label="备注" name="remark">
            <Input.TextArea rows={2} placeholder="选填" />
          </Form.Item>
        </Form>
      </Modal>
    </Space>
  );
}
