import { useCallback, useEffect, useState } from 'react';
import {
  EditOutlined,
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
  Empty,
  Form,
  Input,
  Modal,
  Popconfirm,
  Select,
  Space,
  Table,
  Tag,
  Typography,
} from 'antd';
import type { ColumnsType } from 'antd/es/table';
import { fetchRoles } from '../api/roles';
import type { RoleItem, UserItem } from '../api/types';
import {
  assignUserRoles,
  createUser,
  fetchUsers,
  updateUser,
  updateUserStatus,
} from '../api/users';
import { PERMISSIONS } from '../permissions/registry';
import { useAuth } from '../stores/authContext';
import { formatDateTime, getErrorMessage } from '../utils/format';

interface CreateUserFormValues {
  username: string;
  password: string;
  realName: string;
  phone?: string;
  roleIds?: string[];
}

interface EditUserFormValues {
  realName: string;
  phone?: string;
}

interface AssignRolesFormValues {
  roleIds: string[];
}

export function UsersPage() {
  const { message } = App.useApp();
  const { user: currentUser, hasPermission, refreshAuthz } = useAuth();

  const canCreate = hasPermission(PERMISSIONS.SYSTEM_USER_CREATE);
  const canUpdate = hasPermission(PERMISSIONS.SYSTEM_USER_UPDATE);
  const canDisable = hasPermission(PERMISSIONS.SYSTEM_USER_DISABLE);
  const canAssignRole = hasPermission(PERMISSIONS.SYSTEM_USER_ASSIGN_ROLE);

  const [items, setItems] = useState<UserItem[]>([]);
  const [total, setTotal] = useState(0);
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(20);
  const [keywordInput, setKeywordInput] = useState('');
  const [keyword, setKeyword] = useState('');
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [roles, setRoles] = useState<RoleItem[]>([]);
  const [rolesLoading, setRolesLoading] = useState(false);
  const [rolesError, setRolesError] = useState<string | null>(null);

  const [createOpen, setCreateOpen] = useState(false);
  const [createSubmitting, setCreateSubmitting] = useState(false);
  const [createForm] = Form.useForm<CreateUserFormValues>();

  const [editingUser, setEditingUser] = useState<UserItem | null>(null);
  const [editSubmitting, setEditSubmitting] = useState(false);
  const [editForm] = Form.useForm<EditUserFormValues>();

  const [assigningUser, setAssigningUser] = useState<UserItem | null>(null);
  const [assignSubmitting, setAssignSubmitting] = useState(false);
  const [assignForm] = Form.useForm<AssignRolesFormValues>();

  const loadUsers = useCallback(
    async (nextPage: number, nextPageSize: number, nextKeyword: string) => {
      setLoading(true);
      setError(null);
      try {
        const res = await fetchUsers({
          page: nextPage,
          pageSize: nextPageSize,
          keyword: nextKeyword,
        });
        setItems(res.items);
        setTotal(res.total);
        setPage(res.page);
        setPageSize(res.pageSize);
      } catch (err) {
        setError(getErrorMessage(err, '获取用户列表失败'));
      } finally {
        setLoading(false);
      }
    },
    [],
  );

  const ensureRolesLoaded = useCallback(async () => {
    if (roles.length > 0 || rolesLoading) {
      return;
    }
    setRolesLoading(true);
    setRolesError(null);
    try {
      const res = await fetchRoles();
      setRoles(res.items);
    } catch (err) {
      setRolesError(getErrorMessage(err, '无法加载角色列表'));
    } finally {
      setRolesLoading(false);
    }
  }, [roles.length, rolesLoading]);

  useEffect(() => {
    let active = true;
    fetchUsers({ page: 1, pageSize: 20, keyword: '' })
      .then((res) => {
        if (!active) {
          return;
        }
        setItems(res.items);
        setTotal(res.total);
        setPage(res.page);
        setPageSize(res.pageSize);
      })
      .catch((err: unknown) => {
        if (active) {
          setError(getErrorMessage(err, '获取用户列表失败'));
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

  const handleSearch = () => {
    const trimmed = keywordInput.trim();
    setKeyword(trimmed);
    void loadUsers(1, pageSize, trimmed);
  };

  const handleReset = () => {
    setKeywordInput('');
    setKeyword('');
    void loadUsers(1, pageSize, '');
  };

  const openCreateModal = () => {
    createForm.resetFields();
    setCreateOpen(true);
    void ensureRolesLoaded();
  };

  const handleCreateSubmit = async (values: CreateUserFormValues) => {
    setCreateSubmitting(true);
    try {
      await createUser({
        username: values.username.trim(),
        password: values.password,
        realName: values.realName.trim(),
        phone: values.phone?.trim() || null,
        roleIds: values.roleIds ?? [],
      });
      message.success('用户创建成功');
      setCreateOpen(false);
      await loadUsers(1, pageSize, keyword);
    } catch (err) {
      message.error(getErrorMessage(err, '创建用户失败'));
    } finally {
      setCreateSubmitting(false);
    }
  };

  const openEditModal = (record: UserItem) => {
    setEditingUser(record);
    editForm.setFieldsValue({
      realName: record.realName ?? '',
      phone: record.phone ?? '',
    });
  };

  const handleEditSubmit = async (values: EditUserFormValues) => {
    if (!editingUser) {
      return;
    }
    setEditSubmitting(true);
    try {
      await updateUser(editingUser.id, {
        realName: values.realName.trim(),
        phone: values.phone?.trim() || null,
      });
      message.success('用户信息已更新');
      setEditingUser(null);
      await loadUsers(page, pageSize, keyword);
    } catch (err) {
      message.error(getErrorMessage(err, '更新用户失败'));
    } finally {
      setEditSubmitting(false);
    }
  };

  const openAssignModal = (record: UserItem) => {
    setAssigningUser(record);
    assignForm.setFieldsValue({
      roleIds: record.roles.map((role) => role.id),
    });
    void ensureRolesLoaded();
  };

  const handleAssignSubmit = async (values: AssignRolesFormValues) => {
    if (!assigningUser) {
      return;
    }
    setAssignSubmitting(true);
    try {
      await assignUserRoles(assigningUser.id, values.roleIds ?? []);
      message.success('角色分配已保存');
      const isSelf = currentUser?.id === assigningUser.id;
      setAssigningUser(null);
      await loadUsers(page, pageSize, keyword);
      if (isSelf) {
        await refreshAuthz().catch(() => undefined);
      }
    } catch (err) {
      message.error(getErrorMessage(err, '分配角色失败'));
    } finally {
      setAssignSubmitting(false);
    }
  };

  const handleToggleStatus = async (record: UserItem) => {
    const nextStatus = record.status === 'ACTIVE' ? 'DISABLED' : 'ACTIVE';
    try {
      await updateUserStatus(record.id, nextStatus);
      message.success(nextStatus === 'ACTIVE' ? '用户已启用' : '用户已禁用');
      await loadUsers(page, pageSize, keyword);
    } catch (err) {
      message.error(getErrorMessage(err, '更新用户状态失败'));
    }
  };

  const roleOptions = roles.map((role) => ({
    label: `${role.roleName} (${role.roleCode})`,
    value: role.id,
  }));

  const columns: ColumnsType<UserItem> = [
    {
      title: '用户名',
      dataIndex: 'username',
      key: 'username',
      width: 150,
      render: (value: string) => <Typography.Text strong>{value}</Typography.Text>,
    },
    {
      title: '姓名',
      dataIndex: 'realName',
      key: 'realName',
      width: 130,
      render: (value: string | null) => value || '-',
    },
    {
      title: '手机号',
      dataIndex: 'phone',
      key: 'phone',
      width: 140,
      render: (value: string | null) => value || '-',
    },
    {
      title: '状态',
      dataIndex: 'status',
      key: 'status',
      width: 100,
      render: (value: string) =>
        value === 'ACTIVE' ? (
          <Tag color="success">启用</Tag>
        ) : (
          <Tag color="error">禁用</Tag>
        ),
    },
    {
      title: '角色',
      dataIndex: 'roles',
      key: 'roles',
      width: 240,
      render: (userRoles: UserItem['roles']) =>
        userRoles.length > 0 ? (
          <Space size={[4, 4]} wrap>
            {userRoles.map((role) => (
              <Tag key={role.id} color="blue">
                {role.roleName}
              </Tag>
            ))}
          </Space>
        ) : (
          <Typography.Text type="secondary">未分配</Typography.Text>
        ),
    },
    {
      title: '最近登录',
      dataIndex: 'lastLoginAt',
      key: 'lastLoginAt',
      width: 175,
      render: (value: string | null) => formatDateTime(value),
    },
    {
      title: '创建时间',
      dataIndex: 'createdAt',
      key: 'createdAt',
      width: 175,
      render: (value: string) => formatDateTime(value),
    },
    {
      title: '操作',
      key: 'actions',
      width: 230,
      fixed: 'right',
      render: (_, record) => {
        const isActive = record.status === 'ACTIVE';
        const isSelf = currentUser?.id === record.id;
        return (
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
            {canAssignRole && (
              <Button
                type="link"
                size="small"
                icon={<TeamOutlined />}
                onClick={() => openAssignModal(record)}
              >
                角色
              </Button>
            )}
            {canDisable && (
              <Popconfirm
                title={isActive ? '确认禁用该用户？' : '确认启用该用户？'}
                description={
                  isActive ? '禁用后该用户将无法登录系统。' : '启用后该用户可恢复登录。'
                }
                onConfirm={() => void handleToggleStatus(record)}
                disabled={isSelf && isActive}
              >
                <Button
                  type="link"
                  size="small"
                  danger={isActive}
                  disabled={isSelf && isActive}
                >
                  {isActive ? '禁用' : '启用'}
                </Button>
              </Popconfirm>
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
            用户管理
          </Typography.Title>
          <Typography.Text type="secondary">
            管理系统账号、启停状态与角色授权
          </Typography.Text>
        </div>
        <Space>
          <Button
            icon={<ReloadOutlined />}
            onClick={() => void loadUsers(page, pageSize, keyword)}
            loading={loading}
          >
            刷新
          </Button>
          {canCreate && (
            <Button type="primary" icon={<PlusOutlined />} onClick={openCreateModal}>
              新建用户
            </Button>
          )}
        </Space>
      </div>

      {error && (
        <Alert
          type="error"
          showIcon
          title="加载用户列表失败"
          description={error}
          action={
            <Button size="small" onClick={() => void loadUsers(page, pageSize, keyword)}>
              重试
            </Button>
          }
        />
      )}

      <Card>
        <Space orientation="vertical" size="middle" style={{ width: '100%' }}>
          <Space wrap>
            <Input
              allowClear
              style={{ width: 260 }}
              placeholder="搜索用户名、姓名或手机号"
              prefix={<SearchOutlined />}
              value={keywordInput}
              onChange={(event) => setKeywordInput(event.target.value)}
              onPressEnter={handleSearch}
            />
            <Button type="primary" onClick={handleSearch}>
              查询
            </Button>
            <Button onClick={handleReset}>重置</Button>
          </Space>

          <Table<UserItem>
            rowKey="id"
            columns={columns}
            dataSource={items}
            loading={loading}
            scroll={{ x: 1260 }}
            locale={{ emptyText: <Empty description="暂无匹配的用户" /> }}
            pagination={{
              current: page,
              pageSize,
              total,
              showSizeChanger: true,
              pageSizeOptions: [10, 20, 50, 100],
              showTotal: (count) => `共 ${count} 位用户`,
              onChange: (nextPage, nextPageSize) => {
                void loadUsers(nextPage, nextPageSize, keyword);
              },
            }}
          />
        </Space>
      </Card>

      <Modal
        title="新建用户"
        open={createOpen}
        onCancel={() => setCreateOpen(false)}
        onOk={() => createForm.submit()}
        confirmLoading={createSubmitting}
        destroyOnHidden
      >
        <Form<CreateUserFormValues>
          form={createForm}
          layout="vertical"
          onFinish={(values) => void handleCreateSubmit(values)}
          autoComplete="off"
        >
          <Form.Item
            label="用户名"
            name="username"
            rules={[
              { required: true, whitespace: true, message: '请输入用户名' },
              { min: 2, max: 64, message: '用户名长度需在 2-64 个字符之间' },
            ]}
          >
            <Input placeholder="请输入登录用户名" />
          </Form.Item>
          <Form.Item
            label="初始密码"
            name="password"
            rules={[
              { required: true, message: '请输入初始密码' },
              { min: 8, message: '密码长度至少为 8 位' },
            ]}
          >
            <Input.Password placeholder="请输入至少 8 位密码" autoComplete="new-password" />
          </Form.Item>
          <Form.Item
            label="真实姓名"
            name="realName"
            rules={[{ required: true, whitespace: true, message: '请输入真实姓名' }]}
          >
            <Input placeholder="请输入真实姓名" />
          </Form.Item>
          <Form.Item label="手机号" name="phone">
            <Input placeholder="选填" />
          </Form.Item>
          <Form.Item label="分配角色" name="roleIds">
            <Select
              mode="multiple"
              placeholder="请选择角色（选填）"
              loading={rolesLoading}
              options={roleOptions}
              allowClear
            />
          </Form.Item>
          {rolesError && (
            <Alert type="warning" showIcon title={rolesError} />
          )}
        </Form>
      </Modal>

      <Modal
        title={`编辑用户：${editingUser?.username ?? ''}`}
        open={Boolean(editingUser)}
        onCancel={() => setEditingUser(null)}
        onOk={() => editForm.submit()}
        confirmLoading={editSubmitting}
        destroyOnHidden
      >
        <Form<EditUserFormValues>
          form={editForm}
          layout="vertical"
          onFinish={(values) => void handleEditSubmit(values)}
        >
          <Form.Item
            label="真实姓名"
            name="realName"
            rules={[{ required: true, whitespace: true, message: '请输入真实姓名' }]}
          >
            <Input placeholder="请输入真实姓名" />
          </Form.Item>
          <Form.Item label="手机号" name="phone">
            <Input placeholder="选填" />
          </Form.Item>
        </Form>
      </Modal>

      <Modal
        title={`分配角色：${assigningUser?.username ?? ''}`}
        open={Boolean(assigningUser)}
        onCancel={() => setAssigningUser(null)}
        onOk={() => assignForm.submit()}
        confirmLoading={assignSubmitting}
        destroyOnHidden
      >
        <Form<AssignRolesFormValues>
          form={assignForm}
          layout="vertical"
          onFinish={(values) => void handleAssignSubmit(values)}
        >
          {rolesError && (
            <Alert
              type="warning"
              showIcon
              style={{ marginBottom: 16 }}
              title={rolesError}
            />
          )}
          <Form.Item label="所属角色" name="roleIds">
            <Select
              mode="multiple"
              placeholder="请选择角色"
              loading={rolesLoading}
              options={roleOptions}
              allowClear
            />
          </Form.Item>
        </Form>
      </Modal>
    </Space>
  );
}
