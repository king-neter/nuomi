import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  CopyOutlined,
  DeleteOutlined,
  EditOutlined,
  KeyOutlined,
  MenuOutlined,
  PlusOutlined,
  ReloadOutlined,
  SearchOutlined,
  TeamOutlined,
} from '@ant-design/icons';
import {
  Alert,
  App,
  Button,
  Card,
  Checkbox,
  Divider,
  Drawer,
  Empty,
  Form,
  Input,
  Modal,
  Popconfirm,
  Select,
  Space,
  Spin,
  Table,
  Tag,
  Tooltip,
  Typography,
} from 'antd';
import type { ColumnsType } from 'antd/es/table';
import { fetchManageMenus } from '../api/menus';
import {
  copyRole,
  createRole,
  deleteRole,
  fetchPermissions,
  fetchRoleDataScopes,
  fetchRoleMenus,
  fetchRolePermissions,
  fetchRoles,
  fetchRoleUsers,
  updateRole,
  updateRoleDataScopes,
  updateRoleMenus,
  updateRolePermissions,
  type RoleDataScopeItem,
  type RoleUserBrief,
} from '../api/roles';
import type { MenuManageItem, PermissionItem, RoleItem } from '../api/types';
import { PERMISSIONS } from '../permissions/registry';
import { useAuth } from '../stores/authContext';
import { formatScopeType, getErrorMessage } from '../utils/format';

interface RoleFormValues {
  roleCode: string;
  roleName: string;
  description?: string;
}

const GROUP_LABELS: Record<string, string> = {
  'system:user': '系统管理 · 用户',
  'system:role': '系统管理 · 角色',
  'system:permission': '系统管理 · 权限',
  'system:menu': '系统管理 · 菜单',
  'system:dict': '系统管理 · 字典管理',
  'business:daily': '经营业务 · 日报',
  'business:excel': '经营业务 · Excel 导入导出',
  'business:report': '经营业务 · 经营报表',
  'business:purchase': '经营业务 · 采购',
  'business:inventory': '经营业务 · 库存盘点',
};

function getPermissionGroupKey(permissionCode: string): string {
  const parts = permissionCode.split(':');
  if (parts.length >= 2) {
    return `${parts[0]}:${parts[1]}`;
  }
  return 'other';
}

export function RolesPage() {
  const { message } = App.useApp();
  const { hasPermission, refreshAuthz } = useAuth();

  const canCreate = hasPermission(PERMISSIONS.SYSTEM_ROLE_CREATE);
  const canUpdate = hasPermission(PERMISSIONS.SYSTEM_ROLE_UPDATE);
  const canDelete = hasPermission(PERMISSIONS.SYSTEM_ROLE_DELETE);
  const canAssignPerm = hasPermission(PERMISSIONS.SYSTEM_ROLE_ASSIGN_PERMISSION);

  const [roles, setRoles] = useState<RoleItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [roleModalOpen, setRoleModalOpen] = useState(false);
  const [editingRole, setEditingRole] = useState<RoleItem | null>(null);
  const [roleSubmitting, setRoleSubmitting] = useState(false);
  const [roleForm] = Form.useForm<RoleFormValues>();

  const [permDrawerRole, setPermDrawerRole] = useState<RoleItem | null>(null);
  const [allPermissions, setAllPermissions] = useState<PermissionItem[]>([]);
  const [checkedCodes, setCheckedCodes] = useState<string[]>([]);
  const [permKeyword, setPermKeyword] = useState('');
  const [permLoading, setPermLoading] = useState(false);
  const [permSaving, setPermSaving] = useState(false);
  const [permError, setPermError] = useState<string | null>(null);
  const [editingScopes, setEditingScopes] = useState<RoleDataScopeItem[]>([]);
  const [scopeSaving, setScopeSaving] = useState(false);

  const [copySourceRole, setCopySourceRole] = useState<RoleItem | null>(null);
  const [copySubmitting, setCopySubmitting] = useState(false);
  const [copyForm] = Form.useForm<RoleFormValues>();

  const [usersDrawerRole, setUsersDrawerRole] = useState<RoleItem | null>(null);
  const [roleUsers, setRoleUsers] = useState<RoleUserBrief[]>([]);
  const [roleUsersLoading, setRoleUsersLoading] = useState(false);

  const [menusDrawerRole, setMenusDrawerRole] = useState<RoleItem | null>(null);
  const [adminMenus, setAdminMenus] = useState<MenuManageItem[]>([]);
  const [miniappMenus, setMiniappMenus] = useState<MenuManageItem[]>([]);
  const [checkedMenuIds, setCheckedMenuIds] = useState<string[]>([]);
  const [menusLoading, setMenusLoading] = useState(false);
  const [menusSaving, setMenusSaving] = useState(false);

  const loadRoles = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await fetchRoles();
      setRoles(res.items);
    } catch (err) {
      setError(getErrorMessage(err, '获取角色列表失败'));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    let active = true;
    fetchRoles()
      .then((res) => {
        if (active) {
          setRoles(res.items);
        }
      })
      .catch((err: unknown) => {
        if (active) {
          setError(getErrorMessage(err, '获取角色列表失败'));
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
  }, []);

  const openCreateModal = () => {
    setEditingRole(null);
    roleForm.resetFields();
    setRoleModalOpen(true);
  };

  const openEditModal = (record: RoleItem) => {
    setEditingRole(record);
    roleForm.setFieldsValue({
      roleCode: record.roleCode,
      roleName: record.roleName,
      description: record.description ?? '',
    });
    setRoleModalOpen(true);
  };

  const handleRoleSubmit = async (values: RoleFormValues) => {
    setRoleSubmitting(true);
    try {
      if (editingRole) {
        await updateRole(editingRole.id, {
          roleName: values.roleName.trim(),
          description: values.description?.trim() || null,
        });
        message.success('角色已更新');
      } else {
        await createRole({
          roleCode: values.roleCode.trim().toUpperCase(),
          roleName: values.roleName.trim(),
          description: values.description?.trim() || null,
        });
        message.success('角色创建成功');
      }
      setRoleModalOpen(false);
      await loadRoles();
    } catch (err) {
      message.error(getErrorMessage(err, editingRole ? '更新角色失败' : '创建角色失败'));
    } finally {
      setRoleSubmitting(false);
    }
  };

  const handleDeleteRole = async (record: RoleItem) => {
    try {
      await deleteRole(record.id);
      message.success('角色已删除');
      await loadRoles();
    } catch (err) {
      message.error(getErrorMessage(err, '删除角色失败'));
    }
  };

  const openPermissionDrawer = async (record: RoleItem) => {
    setPermDrawerRole(record);
    setPermKeyword('');
    setPermError(null);
    setPermLoading(true);
    try {
      const [permListRes, rolePermRes, scopeRes] = await Promise.all([
        allPermissions.length > 0
          ? Promise.resolve({ items: allPermissions })
          : fetchPermissions(),
        fetchRolePermissions(record.id),
        fetchRoleDataScopes(record.id),
      ]);
      setAllPermissions(permListRes.items);
      setCheckedCodes(rolePermRes.permissionCodes);
      setEditingScopes(scopeRes.dataScopes);
    } catch (err) {
      setPermError(getErrorMessage(err, '加载角色权限配置失败'));
    } finally {
      setPermLoading(false);
    }
  };

  const openCopyModal = (record: RoleItem) => {
    setCopySourceRole(record);
    copyForm.setFieldsValue({
      roleCode: `${record.roleCode}_COPY`,
      roleName: `${record.roleName}（副本）`,
      description: record.description ?? '',
    });
  };

  const handleCopyRoleSubmit = async (values: RoleFormValues) => {
    if (!copySourceRole) {
      return;
    }
    setCopySubmitting(true);
    try {
      await copyRole(copySourceRole.id, {
        roleCode: values.roleCode.trim().toUpperCase(),
        roleName: values.roleName.trim(),
        description: values.description?.trim() || null,
      });
      message.success('已复制角色及其权限、菜单与数据范围');
      setCopySourceRole(null);
      await loadRoles();
    } catch (err) {
      message.error(getErrorMessage(err, '复制角色失败'));
    } finally {
      setCopySubmitting(false);
    }
  };

  const openUsersDrawer = async (record: RoleItem) => {
    setUsersDrawerRole(record);
    setRoleUsersLoading(true);
    try {
      const users = await fetchRoleUsers(record.id);
      setRoleUsers(users);
    } catch (err) {
      message.error(getErrorMessage(err, '获取角色成员失败'));
      setRoleUsers([]);
    } finally {
      setRoleUsersLoading(false);
    }
  };

  const openMenusDrawer = async (record: RoleItem) => {
    setMenusDrawerRole(record);
    setMenusLoading(true);
    try {
      const [admRes, miniRes, roleMenusRes] = await Promise.all([
        fetchManageMenus('ADMIN'),
        fetchManageMenus('MINIAPP'),
        fetchRoleMenus(record.id),
      ]);
      setAdminMenus(admRes.items);
      setMiniappMenus(miniRes.items);
      setCheckedMenuIds(roleMenusRes.menuIds);
    } catch (err) {
      message.error(getErrorMessage(err, '加载角色菜单配置失败'));
    } finally {
      setMenusLoading(false);
    }
  };

  const handleSaveRoleMenus = async () => {
    if (!menusDrawerRole) {
      return;
    }
    setMenusSaving(true);
    try {
      await updateRoleMenus(menusDrawerRole.id, checkedMenuIds);
      message.success('角色菜单可见性已保存');
      setMenusDrawerRole(null);
      await refreshAuthz().catch(() => undefined);
    } catch (err) {
      message.error(getErrorMessage(err, '保存角色菜单失败'));
    } finally {
      setMenusSaving(false);
    }
  };

  const handleSaveDataScopes = async () => {
    if (!permDrawerRole) {
      return;
    }
    setScopeSaving(true);
    try {
      const cleaned = editingScopes
        .map((s) => ({
          resourceCode: s.resourceCode.trim().toLowerCase(),
          scopeType: s.scopeType,
        }))
        .filter((s) => s.resourceCode.length > 0);
      await updateRoleDataScopes(permDrawerRole.id, cleaned);
      message.success('数据范围策略已更新');
      await loadRoles();
    } catch (err) {
      message.error(getErrorMessage(err, '保存数据范围失败'));
    } finally {
      setScopeSaving(false);
    }
  };

  const handleSavePermissions = async () => {
    if (!permDrawerRole) {
      return;
    }
    setPermSaving(true);
    try {
      await updateRolePermissions(permDrawerRole.id, checkedCodes);
      message.success('角色权限已保存');
      setPermDrawerRole(null);
      await loadRoles();
      await refreshAuthz().catch(() => undefined);
    } catch (err) {
      message.error(getErrorMessage(err, '保存角色权限失败'));
    } finally {
      setPermSaving(false);
    }
  };

  const groupedPermissions = useMemo(() => {
    const q = permKeyword.trim().toLowerCase();
    const groups = new Map<string, PermissionItem[]>();

    for (const perm of allPermissions) {
      if (q) {
        const hay = `${perm.permissionCode} ${perm.permissionName} ${perm.description ?? ''}`.toLowerCase();
        if (!hay.includes(q)) {
          continue;
        }
      }
      const key = getPermissionGroupKey(perm.permissionCode);
      const list = groups.get(key) ?? [];
      list.push(perm);
      groups.set(key, list);
    }

    return Array.from(groups.entries()).map(([key, items]) => ({
      key,
      label: GROUP_LABELS[key] ?? key,
      items,
    }));
  }, [allPermissions, permKeyword]);

  const checkedSet = useMemo(() => new Set(checkedCodes), [checkedCodes]);

  const toggleSinglePermission = (code: string, checked: boolean) => {
    setCheckedCodes((prev) => {
      const next = new Set(prev);
      if (checked) {
        next.add(code);
      } else {
        next.delete(code);
      }
      return Array.from(next);
    });
  };

  const toggleGroupPermissions = (groupItems: PermissionItem[], checked: boolean) => {
    setCheckedCodes((prev) => {
      const next = new Set(prev);
      for (const item of groupItems) {
        if (checked) {
          next.add(item.permissionCode);
        } else {
          next.delete(item.permissionCode);
        }
      }
      return Array.from(next);
    });
  };

  const columns: ColumnsType<RoleItem> = [
    {
      title: '角色编码',
      dataIndex: 'roleCode',
      key: 'roleCode',
      width: 170,
      render: (value: string) => <Typography.Text code>{value}</Typography.Text>,
    },
    {
      title: '角色名称',
      dataIndex: 'roleName',
      key: 'roleName',
      width: 170,
      render: (value: string, record) => (
        <Space size={6}>
          <Typography.Text strong>{value}</Typography.Text>
          {record.isSystem && <Tag color="gold">系统内置</Tag>}
        </Space>
      ),
    },
    {
      title: '描述',
      dataIndex: 'description',
      key: 'description',
      ellipsis: true,
      render: (value: string | null) => value || '-',
    },
    {
      title: '数据范围',
      dataIndex: 'dataScopes',
      key: 'dataScopes',
      width: 240,
      render: (scopes: RoleItem['dataScopes']) =>
        scopes.length > 0 ? (
          <Space size={[4, 4]} wrap>
            {scopes.map((scope) => (
              <Tag key={`${scope.resourceCode}-${scope.scopeType}`} color="cyan">
                {scope.resourceCode}: {formatScopeType(scope.scopeType)}
              </Tag>
            ))}
          </Space>
        ) : (
          <Typography.Text type="secondary">未配置</Typography.Text>
        ),
    },
    {
      title: '用户数',
      dataIndex: 'userCount',
      key: 'userCount',
      width: 85,
      align: 'center',
    },
    {
      title: '权限数',
      dataIndex: 'permissionCount',
      key: 'permissionCount',
      width: 85,
      align: 'center',
    },
    {
      title: '状态',
      dataIndex: 'status',
      key: 'status',
      width: 90,
      render: (value: string) =>
        value === 'ACTIVE' ? (
          <Tag color="success">启用</Tag>
        ) : (
          <Tag color="default">{value}</Tag>
        ),
    },
    {
      title: '操作',
      key: 'actions',
      width: 390,
      fixed: 'right',
      render: (_, record) => (
        <Space size={2} wrap>
          <Button
            type="link"
            size="small"
            icon={<KeyOutlined />}
            onClick={() => void openPermissionDrawer(record)}
          >
            {canAssignPerm ? '权限/范围' : '查看权限'}
          </Button>
          <Button
            type="link"
            size="small"
            icon={<MenuOutlined />}
            onClick={() => void openMenusDrawer(record)}
          >
            菜单
          </Button>
          <Button
            type="link"
            size="small"
            icon={<TeamOutlined />}
            onClick={() => void openUsersDrawer(record)}
          >
            成员
          </Button>
          {canCreate && (
            <Button
              type="link"
              size="small"
              icon={<CopyOutlined />}
              onClick={() => openCopyModal(record)}
            >
              复制
            </Button>
          )}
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
          {canDelete &&
            (record.isSystem ? (
              <Tooltip title="系统内置角色禁止删除">
                <Button type="link" size="small" danger icon={<DeleteOutlined />} disabled>
                  删除
                </Button>
              </Tooltip>
            ) : (
              <Popconfirm
                title={`确认删除角色「${record.roleName}」？`}
                description="请确保该角色下已无绑定用户。"
                onConfirm={() => void handleDeleteRole(record)}
              >
                <Button type="link" size="small" danger icon={<DeleteOutlined />}>
                  删除
                </Button>
              </Popconfirm>
            ))}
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
            角色与权限
          </Typography.Title>
          <Typography.Text type="secondary">
            管理系统角色、查看数据范围策略，并按模块分组分配功能权限
          </Typography.Text>
        </div>
        <Space>
          <Button icon={<ReloadOutlined />} onClick={() => void loadRoles()} loading={loading}>
            刷新
          </Button>
          {canCreate && (
            <Button type="primary" icon={<PlusOutlined />} onClick={openCreateModal}>
              新建角色
            </Button>
          )}
        </Space>
      </div>

      {error && (
        <Alert
          type="error"
          showIcon
          title="加载角色列表失败"
          description={error}
          action={
            <Button size="small" onClick={() => void loadRoles()}>
              重试
            </Button>
          }
        />
      )}

      <Card>
        <Table<RoleItem>
          rowKey="id"
          columns={columns}
          dataSource={roles}
          loading={loading}
          scroll={{ x: 1400 }}
          pagination={false}
          locale={{ emptyText: <Empty description="暂无角色数据" /> }}
        />
      </Card>

      <Modal
        title={editingRole ? `编辑角色：${editingRole.roleCode}` : '新建角色'}
        open={roleModalOpen}
        onCancel={() => setRoleModalOpen(false)}
        onOk={() => roleForm.submit()}
        confirmLoading={roleSubmitting}
        destroyOnHidden
      >
        <Form<RoleFormValues>
          form={roleForm}
          layout="vertical"
          onFinish={(values) => void handleRoleSubmit(values)}
        >
          <Form.Item
            label="角色编码"
            name="roleCode"
            rules={[
              { required: true, whitespace: true, message: '请输入角色编码' },
              {
                pattern: /^[A-Z][A-Z0-9_]*$/,
                message: '建议使用大写字母、数字和下划线（如 OPS_VIEWER）',
              },
            ]}
          >
            <Input
              placeholder="例如：OPS_VIEWER"
              disabled={Boolean(editingRole)}
            />
          </Form.Item>
          <Form.Item
            label="角色名称"
            name="roleName"
            rules={[{ required: true, whitespace: true, message: '请输入角色名称' }]}
          >
            <Input placeholder="例如：运营只读" />
          </Form.Item>
          <Form.Item label="角色描述" name="description">
            <Input.TextArea rows={3} placeholder="选填，说明该角色的职责与授权边界" />
          </Form.Item>
        </Form>
      </Modal>

      <Drawer
        title={
          permDrawerRole
            ? `权限配置 · ${permDrawerRole.roleName} (${permDrawerRole.roleCode})`
            : '权限配置'
        }
        open={Boolean(permDrawerRole)}
        onClose={() => setPermDrawerRole(null)}
        size="large"
        extra={
          canAssignPerm ? (
            <Space>
              <Button onClick={() => setPermDrawerRole(null)}>取消</Button>
              <Button
                type="primary"
                loading={permSaving}
                disabled={permLoading}
                onClick={() => void handleSavePermissions()}
              >
                保存权限
              </Button>
            </Space>
          ) : null
        }
      >
        {permLoading ? (
          <div style={{ textAlign: 'center', padding: 48 }}>
            <Spin size="large" description="正在加载权限定义..." />
          </div>
        ) : permError ? (
          <Alert type="error" showIcon title="加载权限失败" description={permError} />
        ) : (
          <Space orientation="vertical" size="middle" style={{ width: '100%' }}>
            {permDrawerRole && (
              <Card
                size="small"
                title="数据范围策略（不支持 CUSTOM）"
                extra={
                  canAssignPerm ? (
                    <Space size={6}>
                      <Button
                        size="small"
                        onClick={() =>
                          setEditingScopes((prev) => [
                            ...prev,
                            { resourceCode: 'business_daily', scopeType: 'SELF' },
                          ])
                        }
                      >
                        新增规则
                      </Button>
                      <Button
                        size="small"
                        type="primary"
                        loading={scopeSaving}
                        onClick={() => void handleSaveDataScopes()}
                      >
                        保存范围
                      </Button>
                    </Space>
                  ) : null
                }
              >
                {editingScopes.length > 0 ? (
                  <Space orientation="vertical" size={6} style={{ width: '100%' }}>
                    {editingScopes.map((scope, idx) => (
                      <Space key={idx} style={{ width: '100%' }}>
                        <Input
                          size="small"
                          style={{ width: 180 }}
                          placeholder="资源编码，如 business_daily"
                          value={scope.resourceCode}
                          disabled={!canAssignPerm}
                          onChange={(e) => {
                            const val = e.target.value;
                            setEditingScopes((prev) =>
                              prev.map((item, i) =>
                                i === idx ? { ...item, resourceCode: val } : item,
                              ),
                            );
                          }}
                        />
                        <Select
                          size="small"
                          style={{ width: 160 }}
                          value={scope.scopeType}
                          disabled={!canAssignPerm}
                          options={[
                            { value: 'SELF', label: '本人数据（SELF）' },
                            { value: 'STORE', label: '本门店（STORE）' },
                            { value: 'ALL', label: '全部数据（ALL）' },
                          ]}
                          onChange={(val) => {
                            setEditingScopes((prev) =>
                              prev.map((item, i) =>
                                i === idx ? { ...item, scopeType: val } : item,
                              ),
                            );
                          }}
                        />
                        {canAssignPerm && (
                          <Button
                            size="small"
                            danger
                            type="text"
                            onClick={() =>
                              setEditingScopes((prev) => prev.filter((_, i) => i !== idx))
                            }
                          >
                            移除
                          </Button>
                        )}
                      </Space>
                    ))}
                  </Space>
                ) : (
                  <Typography.Text type="secondary">未配置数据范围规则</Typography.Text>
                )}
              </Card>
            )}

            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'space-between',
                flexWrap: 'wrap',
                gap: 8,
              }}
            >
              <Input
                allowClear
                style={{ width: 260 }}
                prefix={<SearchOutlined />}
                placeholder="筛选权限编码或名称"
                value={permKeyword}
                onChange={(event) => setPermKeyword(event.target.value)}
              />
              <Typography.Text type="secondary">
                已选 <Typography.Text strong>{checkedCodes.length}</Typography.Text> /{' '}
                {allPermissions.length} 项权限
              </Typography.Text>
            </div>

            {groupedPermissions.length === 0 ? (
              <Empty description="未找到匹配的权限项" />
            ) : (
              groupedPermissions.map((group) => {
                const selectedInGroup = group.items.filter((item) =>
                  checkedSet.has(item.permissionCode),
                ).length;
                const allChecked = selectedInGroup === group.items.length;
                const indeterminate = selectedInGroup > 0 && !allChecked;

                return (
                  <Card
                    key={group.key}
                    size="small"
                    title={
                      <Checkbox
                        checked={allChecked}
                        indeterminate={indeterminate}
                        disabled={!canAssignPerm}
                        onChange={(event) =>
                          toggleGroupPermissions(group.items, event.target.checked)
                        }
                      >
                        <Space size={8}>
                          <span>{group.label}</span>
                          <Tag style={{ marginInlineEnd: 0 }}>
                            {selectedInGroup}/{group.items.length}
                          </Tag>
                        </Space>
                      </Checkbox>
                    }
                  >
                    <Space orientation="vertical" size={8} style={{ width: '100%' }}>
                      {group.items.map((perm) => (
                        <div key={perm.id}>
                          <Checkbox
                            checked={checkedSet.has(perm.permissionCode)}
                            disabled={!canAssignPerm}
                            onChange={(event) =>
                              toggleSinglePermission(perm.permissionCode, event.target.checked)
                            }
                          >
                            <Space size={6} wrap>
                              <Typography.Text strong>{perm.permissionName}</Typography.Text>
                              <Typography.Text code style={{ fontSize: 12 }}>
                                {perm.permissionCode}
                              </Typography.Text>
                            </Space>
                          </Checkbox>
                          {perm.description && (
                            <div style={{ paddingLeft: 24 }}>
                              <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                                {perm.description}
                              </Typography.Text>
                            </div>
                          )}
                        </div>
                      ))}
                    </Space>
                  </Card>
                );
              })
            )}

            <Divider style={{ margin: '8px 0' }} />
            <Typography.Text type="secondary" style={{ fontSize: 12 }}>
              保存后权限版本将立即更新，后端接口按最新授权矩阵实时校验。
            </Typography.Text>
          </Space>
        )}
      </Drawer>

      <Modal
        title={copySourceRole ? `复制角色：${copySourceRole.roleName}` : '复制角色'}
        open={Boolean(copySourceRole)}
        onCancel={() => setCopySourceRole(null)}
        onOk={() => copyForm.submit()}
        confirmLoading={copySubmitting}
        destroyOnHidden
      >
        <Form<RoleFormValues>
          form={copyForm}
          layout="vertical"
          onFinish={(values) => void handleCopyRoleSubmit(values)}
        >
          <Form.Item
            label="新角色编码"
            name="roleCode"
            rules={[
              { required: true, whitespace: true, message: '请输入新角色编码' },
              {
                pattern: /^[A-Z][A-Z0-9_]*$/,
                message: '请使用大写字母、数字和下划线',
              },
            ]}
          >
            <Input />
          </Form.Item>
          <Form.Item
            label="新角色名称"
            name="roleName"
            rules={[{ required: true, whitespace: true, message: '请输入新角色名称' }]}
          >
            <Input />
          </Form.Item>
          <Form.Item label="描述" name="description">
            <Input.TextArea rows={3} />
          </Form.Item>
        </Form>
      </Modal>

      <Drawer
        title={usersDrawerRole ? `角色成员 · ${usersDrawerRole.roleName}` : '角色成员'}
        open={Boolean(usersDrawerRole)}
        onClose={() => setUsersDrawerRole(null)}
        size="medium"
      >
        <Table<RoleUserBrief>
          rowKey="id"
          loading={roleUsersLoading}
          dataSource={roleUsers}
          pagination={false}
          locale={{ emptyText: <Empty description="暂无用户绑定此角色" /> }}
          columns={[
            { title: '用户名', dataIndex: 'username', key: 'username' },
            {
              title: '姓名',
              dataIndex: 'realName',
              key: 'realName',
              render: (v: string | null) => v || '-',
            },
            {
              title: '状态',
              dataIndex: 'status',
              key: 'status',
              render: (v: string) =>
                v === 'ACTIVE' ? <Tag color="success">启用</Tag> : <Tag>{v}</Tag>,
            },
          ]}
        />
      </Drawer>

      <Drawer
        title={
          menusDrawerRole
            ? `菜单可见性 · ${menusDrawerRole.roleName}`
            : '菜单可见性'
        }
        open={Boolean(menusDrawerRole)}
        onClose={() => setMenusDrawerRole(null)}
        size="large"
        extra={
          canAssignPerm ? (
            <Space>
              <Button onClick={() => setMenusDrawerRole(null)}>取消</Button>
              <Button
                type="primary"
                loading={menusSaving}
                disabled={menusLoading}
                onClick={() => void handleSaveRoleMenus()}
              >
                保存菜单
              </Button>
            </Space>
          ) : null
        }
      >
        {menusLoading ? (
          <div style={{ textAlign: 'center', padding: 48 }}>
            <Spin size="large" description="正在加载菜单..." />
          </div>
        ) : (
          <Space orientation="vertical" size="middle" style={{ width: '100%' }}>
            {[
              { title: '管理后台菜单（ADMIN）', items: adminMenus },
              { title: '小程序菜单（MINIAPP）', items: miniappMenus },
            ].map((section) => (
              <Card key={section.title} size="small" title={section.title}>
                {section.items.length === 0 ? (
                  <Empty description="暂无菜单" />
                ) : (
                  <Checkbox.Group
                    style={{ width: '100%' }}
                    value={checkedMenuIds}
                    disabled={!canAssignPerm}
                    onChange={(vals) => {
                      const otherIds = checkedMenuIds.filter(
                        (id) => !section.items.some((m) => m.id === id),
                      );
                      setCheckedMenuIds([...otherIds, ...(vals as string[])]);
                    }}
                  >
                    <Space orientation="vertical" size={6} style={{ width: '100%' }}>
                      {section.items.map((m) => (
                        <Checkbox key={m.id} value={m.id}>
                          <Space size={6}>
                            <Typography.Text strong={m.menuType === 'DIRECTORY'}>
                              {m.menuName}
                            </Typography.Text>
                            <Tag style={{ marginInlineEnd: 0 }}>{m.menuType}</Tag>
                            <Typography.Text code style={{ fontSize: 12 }}>
                              {m.menuCode}
                            </Typography.Text>
                          </Space>
                        </Checkbox>
                      ))}
                    </Space>
                  </Checkbox.Group>
                )}
              </Card>
            ))}
          </Space>
        )}
      </Drawer>
    </Space>
  );
}
