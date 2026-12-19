import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  ArrowDownOutlined,
  ArrowUpOutlined,
  DeleteOutlined,
  EditOutlined,
  PlusOutlined,
  ReloadOutlined,
  SaveOutlined,
} from '@ant-design/icons';
import {
  Alert,
  App,
  AutoComplete,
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
  Tabs,
  Tag,
  Typography,
} from 'antd';
import type { ColumnsType } from 'antd/es/table';
import {
  createMenu,
  deleteMenu,
  fetchManageMenus,
  sortMenus,
  updateMenu,
  updateMenuStatus,
} from '../api/menus';
import { fetchPermissions } from '../api/roles';
import type { MenuManageItem, PermissionItem } from '../api/types';
import { PERMISSIONS } from '../permissions/registry';
import { REGISTERED_ADMIN_COMPONENT_KEYS } from '../router/componentRegistry';
import { resolveMenuIcon, SUPPORTED_MENU_ICON_KEYS } from '../router/iconRegistry';
import type { MenuPlatform, MenuType } from '../router/menuTypes';
import { useAuth } from '../stores/authContext';
import { getErrorMessage } from '../utils/format';

interface MenuFormValues {
  platform: MenuPlatform;
  parentId?: string | null;
  menuCode: string;
  menuName: string;
  menuType: MenuType;
  routePath?: string;
  componentKey?: string;
  icon?: string;
  permissionCode?: string;
  sortOrder: number;
  visible: boolean;
  enabled: boolean;
  isTab: boolean;
  tabOrder?: number | null;
}

const MENU_TYPE_OPTIONS: { label: string; value: MenuType }[] = [
  { label: '目录 (DIRECTORY)', value: 'DIRECTORY' },
  { label: '菜单 (MENU)', value: 'MENU' },
  { label: '页面 (PAGE)', value: 'PAGE' },
  { label: '按钮/操作 (ACTION)', value: 'ACTION' },
];

const MENU_TYPE_COLORS: Record<MenuType, string> = {
  DIRECTORY: 'purple',
  MENU: 'blue',
  PAGE: 'cyan',
  ACTION: 'default',
};

export function MenusPage() {
  const { message } = App.useApp();
  const { hasPermission, refreshMenus } = useAuth();

  const canCreate = hasPermission(PERMISSIONS.SYSTEM_MENU_CREATE);
  const canUpdate = hasPermission(PERMISSIONS.SYSTEM_MENU_UPDATE);
  const canDelete = hasPermission(PERMISSIONS.SYSTEM_MENU_DELETE);
  const canSort = hasPermission(PERMISSIONS.SYSTEM_MENU_SORT);

  const [platform, setPlatform] = useState<MenuPlatform>('ADMIN');
  const [items, setItems] = useState<MenuManageItem[]>([]);
  const [menuVersion, setMenuVersion] = useState<number>(0);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [sortDraft, setSortDraft] = useState<Record<string, number>>({});
  const [sortSaving, setSortSaving] = useState(false);
  const [statusBusyId, setStatusBusyId] = useState<string | null>(null);

  const [permissions, setPermissions] = useState<PermissionItem[]>([]);

  const [modalOpen, setModalOpen] = useState(false);
  const [editingMenu, setEditingMenu] = useState<MenuManageItem | null>(null);
  const [submitting, setSubmitting] = useState(false);
  const [form] = Form.useForm<MenuFormValues>();
  const isTabValue = Form.useWatch('isTab', form);

  const loadMenus = useCallback(async (targetPlatform: MenuPlatform) => {
    setLoading(true);
    setError(null);
    try {
      const res = await fetchManageMenus(targetPlatform);
      setItems([...res.items].sort((a, b) => a.sortOrder - b.sortOrder));
      setMenuVersion(res.menuVersion);
      setSortDraft({});
    } catch (err) {
      setError(getErrorMessage(err, '获取菜单列表失败'));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    let active = true;
    fetchManageMenus(platform)
      .then((res) => {
        if (!active) {
          return;
        }
        setItems([...res.items].sort((a, b) => a.sortOrder - b.sortOrder));
        setMenuVersion(res.menuVersion);
        setSortDraft({});
      })
      .catch((err: unknown) => {
        if (active) {
          setError(getErrorMessage(err, '获取菜单列表失败'));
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
  }, [platform]);

  const ensurePermissionsLoaded = useCallback(async () => {
    if (permissions.length > 0) {
      return;
    }
    try {
      const res = await fetchPermissions();
      setPermissions(res.items);
    } catch {
      // 无权限读取权限字典时允许手动输入 permissionCode
    }
  }, [permissions.length]);

  const syncSidebarIfAdmin = useCallback(async () => {
    if (platform === 'ADMIN') {
      await refreshMenus().catch(() => undefined);
    }
  }, [platform, refreshMenus]);

  const dirtySortIds = useMemo(() => {
    return Object.entries(sortDraft).filter(([id, val]) => {
      const item = items.find((m) => m.id === id);
      return item && item.sortOrder !== val;
    });
  }, [items, sortDraft]);

  const openCreateModal = () => {
    setEditingMenu(null);
    form.resetFields();
    const maxSort = items.reduce((max, item) => Math.max(max, item.sortOrder), 0);
    form.setFieldsValue({
      platform,
      parentId: null,
      menuType: 'MENU',
      sortOrder: maxSort + 10,
      visible: true,
      enabled: true,
      isTab: false,
      tabOrder: null,
    });
    setModalOpen(true);
    void ensurePermissionsLoaded();
  };

  const openEditModal = (record: MenuManageItem) => {
    setEditingMenu(record);
    form.setFieldsValue({
      platform: record.platform,
      parentId: record.parentId ?? null,
      menuCode: record.menuCode,
      menuName: record.menuName,
      menuType: record.menuType,
      routePath: record.routePath ?? '',
      componentKey: record.componentKey ?? '',
      icon: record.icon ?? undefined,
      permissionCode: record.permissionCode ?? '',
      sortOrder: record.sortOrder,
      visible: record.visible,
      enabled: record.enabled,
      isTab: record.isTab,
      tabOrder: record.tabOrder,
    });
    setModalOpen(true);
    void ensurePermissionsLoaded();
  };

  const handleModalSubmit = async (values: MenuFormValues) => {
    setSubmitting(true);
    try {
      const normalizedPayload = {
        parentId: values.parentId || null,
        menuName: values.menuName.trim(),
        menuType: values.menuType,
        routePath: values.routePath?.trim() || null,
        componentKey: values.componentKey?.trim() || null,
        icon: values.icon?.trim() || null,
        permissionCode: values.permissionCode?.trim() || null,
        sortOrder: values.sortOrder,
        visible: values.visible,
        enabled: values.enabled,
        isTab: values.isTab,
        tabOrder: values.isTab ? (values.tabOrder ?? null) : null,
      };

      if (editingMenu) {
        await updateMenu(editingMenu.id, normalizedPayload);
        message.success('菜单已更新');
      } else {
        await createMenu({
          platform: values.platform,
          menuCode: values.menuCode.trim(),
          ...normalizedPayload,
        });
        message.success('菜单创建成功');
      }

      setModalOpen(false);
      await loadMenus(platform);
      await syncSidebarIfAdmin();
    } catch (err) {
      message.error(getErrorMessage(err, editingMenu ? '更新菜单失败' : '创建菜单失败'));
    } finally {
      setSubmitting(false);
    }
  };

  const handleStatusChange = async (
    record: MenuManageItem,
    enabled: boolean,
    visible: boolean,
  ) => {
    setStatusBusyId(record.id);
    try {
      await updateMenuStatus(record.id, { enabled, visible });
      message.success('菜单状态已更新');
      await loadMenus(platform);
      await syncSidebarIfAdmin();
    } catch (err) {
      message.error(getErrorMessage(err, '更新菜单状态失败'));
    } finally {
      setStatusBusyId(null);
    }
  };

  const handleDelete = async (record: MenuManageItem) => {
    try {
      await deleteMenu(record.id);
      message.success('菜单已删除');
      await loadMenus(platform);
      await syncSidebarIfAdmin();
    } catch (err) {
      message.error(getErrorMessage(err, '删除菜单失败'));
    }
  };

  const handleSaveSortDraft = async () => {
    if (dirtySortIds.length === 0) {
      return;
    }
    setSortSaving(true);
    try {
      const payload = dirtySortIds.map(([id, sortOrder]) => ({
        id,
        sortOrder,
      }));
      const res = await sortMenus(payload);
      message.success(`排序已保存（更新 ${res.updated} 项，版本 v${res.menuVersion}）`);
      await loadMenus(platform);
      await syncSidebarIfAdmin();
    } catch (err) {
      message.error(getErrorMessage(err, '保存排序失败'));
    } finally {
      setSortSaving(false);
    }
  };

  const handleMove = async (index: number, direction: -1 | 1) => {
    const targetIndex = index + direction;
    if (targetIndex < 0 || targetIndex >= items.length) {
      return;
    }
    const current = items[index];
    const target = items[targetIndex];
    const nextCurrentOrder =
      current.sortOrder === target.sortOrder
        ? target.sortOrder + direction
        : target.sortOrder;
    const nextTargetOrder = current.sortOrder;

    setSortSaving(true);
    try {
      await sortMenus([
        { id: current.id, sortOrder: nextCurrentOrder },
        { id: target.id, sortOrder: nextTargetOrder },
      ]);
      message.success('菜单顺序已调整');
      await loadMenus(platform);
      await syncSidebarIfAdmin();
    } catch (err) {
      message.error(getErrorMessage(err, '调整排序失败'));
    } finally {
      setSortSaving(false);
    }
  };

  const parentOptions = useMemo(
    () =>
      items
        .filter((item) => !editingMenu || item.id !== editingMenu.id)
        .map((item) => ({
          label: `${item.menuName} (${item.menuCode})`,
          value: item.id,
        })),
    [editingMenu, items],
  );

  const iconOptions = useMemo(
    () =>
      SUPPORTED_MENU_ICON_KEYS.map((key) => ({
        value: key,
        label: (
          <Space size={8}>
            {resolveMenuIcon(key)}
            <span>{key}</span>
          </Space>
        ),
      })),
    [],
  );

  const permissionOptions = useMemo(
    () =>
      permissions.map((perm) => ({
        value: perm.permissionCode,
        label: `${perm.permissionCode} — ${perm.permissionName}`,
      })),
    [permissions],
  );

  const componentKeyOptions = useMemo(
    () =>
      platform === 'ADMIN'
        ? REGISTERED_ADMIN_COMPONENT_KEYS.map((key) => ({ value: key }))
        : [],
    [platform],
  );

  const columns: ColumnsType<MenuManageItem> = [
    {
      title: '排序',
      dataIndex: 'sortOrder',
      key: 'sortOrder',
      width: 145,
      render: (value: number, record, index) => (
        <Space size={4}>
          {canSort ? (
            <>
              <InputNumber
                size="small"
                style={{ width: 64 }}
                value={sortDraft[record.id] ?? value}
                onChange={(nextVal) => {
                  if (typeof nextVal === 'number') {
                    setSortDraft((prev) => ({ ...prev, [record.id]: nextVal }));
                  }
                }}
              />
              <Button
                type="text"
                size="small"
                icon={<ArrowUpOutlined />}
                disabled={index === 0 || sortSaving}
                onClick={() => void handleMove(index, -1)}
                title="上移"
              />
              <Button
                type="text"
                size="small"
                icon={<ArrowDownOutlined />}
                disabled={index === items.length - 1 || sortSaving}
                onClick={() => void handleMove(index, 1)}
                title="下移"
              />
            </>
          ) : (
            value
          )}
        </Space>
      ),
    },
    {
      title: '菜单名称',
      dataIndex: 'menuName',
      key: 'menuName',
      width: 165,
      render: (value: string, record) => (
        <Space size={6}>
          {resolveMenuIcon(record.icon)}
          <Typography.Text strong>{value}</Typography.Text>
        </Space>
      ),
    },
    {
      title: 'menuCode',
      dataIndex: 'menuCode',
      key: 'menuCode',
      width: 165,
      render: (value: string) => <Typography.Text code>{value}</Typography.Text>,
    },
    {
      title: '类型',
      dataIndex: 'menuType',
      key: 'menuType',
      width: 100,
      render: (value: MenuType) => (
        <Tag color={MENU_TYPE_COLORS[value] ?? 'default'}>{value}</Tag>
      ),
    },
    {
      title: 'routePath',
      dataIndex: 'routePath',
      key: 'routePath',
      width: 180,
      ellipsis: true,
      render: (value: string | null) => value || '-',
    },
    {
      title: 'componentKey',
      dataIndex: 'componentKey',
      key: 'componentKey',
      width: 165,
      render: (value: string | null) =>
        value ? <Typography.Text code>{value}</Typography.Text> : '-',
    },
    {
      title: 'permissionCode',
      dataIndex: 'permissionCode',
      key: 'permissionCode',
      width: 180,
      ellipsis: true,
      render: (value: string | null) =>
        value ? <Tag color="blue">{value}</Tag> : <Typography.Text type="secondary">公开</Typography.Text>,
    },
    {
      title: 'isTab',
      dataIndex: 'isTab',
      key: 'isTab',
      width: 95,
      align: 'center',
      render: (value: boolean, record) =>
        value ? (
          <Tag color="geekblue">Tab{record.tabOrder != null ? ` #${record.tabOrder}` : ''}</Tag>
        ) : (
          <Typography.Text type="secondary">否</Typography.Text>
        ),
    },
    {
      title: '启用',
      dataIndex: 'enabled',
      key: 'enabled',
      width: 80,
      align: 'center',
      render: (value: boolean, record) => (
        <Switch
          size="small"
          checked={value}
          disabled={!canUpdate}
          loading={statusBusyId === record.id}
          onChange={(checked) => void handleStatusChange(record, checked, record.visible)}
        />
      ),
    },
    {
      title: '显示',
      dataIndex: 'visible',
      key: 'visible',
      width: 80,
      align: 'center',
      render: (value: boolean, record) => (
        <Switch
          size="small"
          checked={value}
          disabled={!canUpdate}
          loading={statusBusyId === record.id}
          onChange={(checked) => void handleStatusChange(record, record.enabled, checked)}
        />
      ),
    },
    {
      title: '操作',
      key: 'actions',
      width: 140,
      fixed: 'right',
      render: (_, record) => (
        <Space size={4}>
          {canUpdate && (
            <Button
              type="link"
              size="small"
              icon={<EditOutlined />}
              onClick={() => openEditModal(record)}
            >
              编辑
            </Button>
          )}
          {canDelete && (
            <Popconfirm
              title={`确认删除菜单「${record.menuName}」？`}
              description="删除后将同步递增菜单版本号。"
              onConfirm={() => void handleDelete(record)}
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
          <Space size={8} align="center">
            <Typography.Title level={4} style={{ margin: 0 }}>
              双端菜单管理
            </Typography.Title>
            <Tag color="processing">菜单版本 v{menuVersion}</Tag>
          </Space>
          <div>
            <Typography.Text type="secondary">
              管理 PC 管理后台与微信小程序动态菜单；管理后台变更后将自动刷新左侧导航
            </Typography.Text>
          </div>
        </div>
        <Space>
          {canSort && dirtySortIds.length > 0 && (
            <Button
              type="primary"
              ghost
              icon={<SaveOutlined />}
              loading={sortSaving}
              onClick={() => void handleSaveSortDraft()}
            >
              保存排序 ({dirtySortIds.length})
            </Button>
          )}
          <Button
            icon={<ReloadOutlined />}
            onClick={() => void loadMenus(platform)}
            loading={loading}
          >
            刷新
          </Button>
          {canCreate && (
            <Button type="primary" icon={<PlusOutlined />} onClick={openCreateModal}>
              新建菜单
            </Button>
          )}
        </Space>
      </div>

      {error && (
        <Alert
          type="error"
          showIcon
          title="加载菜单列表失败"
          description={error}
          action={
            <Button size="small" onClick={() => void loadMenus(platform)}>
              重试
            </Button>
          }
        />
      )}

      <Card>
        <Tabs
          activeKey={platform}
          onChange={(nextKey) => {
            setError(null);
            setLoading(true);
            setPlatform(nextKey as MenuPlatform);
          }}
          items={[
            { key: 'ADMIN', label: 'PC 管理后台 (ADMIN)' },
            { key: 'MINIAPP', label: '微信小程序 (MINIAPP)' },
          ]}
        />

        <Table<MenuManageItem>
          rowKey="id"
          columns={columns}
          dataSource={items}
          loading={loading}
          scroll={{ x: 1440 }}
          pagination={false}
          locale={{ emptyText: <Empty description="当前端暂无菜单配置" /> }}
        />
      </Card>

      <Modal
        title={editingMenu ? `编辑菜单：${editingMenu.menuCode}` : `新建菜单（${platform}）`}
        open={modalOpen}
        width={640}
        onCancel={() => setModalOpen(false)}
        onOk={() => form.submit()}
        confirmLoading={submitting}
        destroyOnHidden
      >
        <Form<MenuFormValues>
          form={form}
          layout="vertical"
          onFinish={(values) => void handleModalSubmit(values)}
        >
          <Row gutter={16}>
            <Col span={12}>
              <Form.Item label="所属平台" name="platform" rules={[{ required: true }]}>
                <Select
                  disabled
                  options={[
                    { label: 'PC 管理后台 (ADMIN)', value: 'ADMIN' },
                    { label: '微信小程序 (MINIAPP)', value: 'MINIAPP' },
                  ]}
                />
              </Form.Item>
            </Col>
            <Col span={12}>
              <Form.Item label="父级菜单" name="parentId">
                <Select
                  allowClear
                  disabled={Boolean(editingMenu)}
                  placeholder="无（顶级菜单）"
                  options={parentOptions}
                />
              </Form.Item>
            </Col>
          </Row>

          <Row gutter={16}>
            <Col span={12}>
              <Form.Item
                label="菜单编码 (menuCode)"
                name="menuCode"
                rules={[{ required: true, whitespace: true, message: '请输入 menuCode' }]}
              >
                <Input placeholder="例如：admin.reports" disabled={Boolean(editingMenu)} />
              </Form.Item>
            </Col>
            <Col span={12}>
              <Form.Item
                label="菜单名称"
                name="menuName"
                rules={[{ required: true, whitespace: true, message: '请输入菜单名称' }]}
              >
                <Input placeholder="例如：经营报表" />
              </Form.Item>
            </Col>
          </Row>

          <Row gutter={16}>
            <Col span={12}>
              <Form.Item
                label="菜单类型"
                name="menuType"
                rules={[{ required: true, message: '请选择菜单类型' }]}
              >
                <Select disabled={Boolean(editingMenu)} options={MENU_TYPE_OPTIONS} />
              </Form.Item>
            </Col>
            <Col span={12}>
              <Form.Item label="图标 (icon)" name="icon">
                <Select allowClear showSearch placeholder="选择白名单图标" options={iconOptions} />
              </Form.Item>
            </Col>
          </Row>

          <Row gutter={16}>
            <Col span={12}>
              <Form.Item label="路由路径 (routePath)" name="routePath">
                <Input placeholder={platform === 'ADMIN' ? '/system/users' : '/pages/index/index'} />
              </Form.Item>
            </Col>
            <Col span={12}>
              <Form.Item
                label="组件标识 (componentKey)"
                name="componentKey"
                tooltip="管理后台仅渲染本地静态白名单内已注册的 componentKey"
              >
                <AutoComplete
                  options={componentKeyOptions}
                  placeholder={platform === 'ADMIN' ? '如 admin.users' : '如 mini.home'}
                  allowClear
                />
              </Form.Item>
            </Col>
          </Row>

          <Row gutter={16}>
            <Col span={16}>
              <Form.Item label="权限编码 (permissionCode)" name="permissionCode">
                <AutoComplete
                  options={permissionOptions}
                  placeholder="留空表示无需额外权限"
                  allowClear
                  filterOption={(inputValue, option) =>
                    (option?.label ?? '').toLowerCase().includes(inputValue.toLowerCase()) ||
                    (option?.value ?? '').toLowerCase().includes(inputValue.toLowerCase())
                  }
                />
              </Form.Item>
            </Col>
            <Col span={8}>
              <Form.Item
                label="排序号"
                name="sortOrder"
                rules={[{ required: true, message: '请输入排序号' }]}
              >
                <InputNumber style={{ width: '100%' }} />
              </Form.Item>
            </Col>
          </Row>

          <Row gutter={16}>
            <Col span={6}>
              <Form.Item label="启用" name="enabled" valuePropName="checked">
                <Switch />
              </Form.Item>
            </Col>
            <Col span={6}>
              <Form.Item label="可见" name="visible" valuePropName="checked">
                <Switch />
              </Form.Item>
            </Col>
            <Col span={6}>
              <Form.Item label="底部 Tab" name="isTab" valuePropName="checked">
                <Switch />
              </Form.Item>
            </Col>
            <Col span={6}>
              <Form.Item label="Tab 顺序" name="tabOrder">
                <InputNumber style={{ width: '100%' }} disabled={!isTabValue} min={1} />
              </Form.Item>
            </Col>
          </Row>
        </Form>
      </Modal>
    </Space>
  );
}
