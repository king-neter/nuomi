import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  DeleteOutlined,
  EditOutlined,
  KeyOutlined,
  PlusOutlined,
  ReloadOutlined,
  SearchOutlined,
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
  Space,
  Spin,
  Table,
  Tag,
  Tooltip,
  Typography,
} from 'antd';
import type { ColumnsType } from 'antd/es/table';
import {
  createRole,
  deleteRole,
  fetchPermissions,
  fetchRolePermissions,
  fetchRoles,
  updateRole,
  updateRolePermissions,
} from '../api/roles';
import type { PermissionItem, RoleItem } from '../api/types';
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
      const [permListRes, rolePermRes] = await Promise.all([
        allPermissions.length > 0
          ? Promise.resolve({ items: allPermissions })
          : fetchPermissions(),
        fetchRolePermissions(record.id),
      ]);
      setAllPermissions(permListRes.items);
      setCheckedCodes(rolePermRes.permissionCodes);
    } catch (err) {
      setPermError(getErrorMessage(err, '加载角色权限配置失败'));
    } finally {
      setPermLoading(false);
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
      width: 230,
      fixed: 'right',
      render: (_, record) => (
        <Space size={4}>
          <Button
            type="link"
            size="small"
            icon={<KeyOutlined />}
            onClick={() => void openPermissionDrawer(record)}
          >
            {canAssignPerm ? '配置权限' : '查看权限'}
          </Button>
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
          scroll={{ x: 1240 }}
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
              <Card size="small" title="数据范围策略（只读展示）">
                {permDrawerRole.dataScopes.length > 0 ? (
                  <Space size={[6, 6]} wrap>
                    {permDrawerRole.dataScopes.map((scope) => (
                      <Tag key={`${scope.resourceCode}-${scope.scopeType}`} color="cyan">
                        {scope.resourceCode}：{formatScopeType(scope.scopeType)}
                      </Tag>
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
    </Space>
  );
}
