import { useMemo, useState } from 'react';
import {
  LogoutOutlined,
  MenuFoldOutlined,
  MenuUnfoldOutlined,
  ReloadOutlined,
  UserOutlined,
} from '@ant-design/icons';
import {
  App,
  Avatar,
  Button,
  Dropdown,
  Layout,
  Menu,
  Space,
  Tag,
  Typography,
} from 'antd';
import type { MenuProps } from 'antd';
import { Outlet, useLocation, useNavigate } from 'react-router-dom';
import { resolveMenuIcon } from '../router/iconRegistry';
import type { MenuItemDto } from '../router/menuTypes';
import { flattenMenuRoutes, normalizeRoutePath, sortMenuItems } from '../router/menuUtils';
import { useAuth } from '../stores/authContext';
import { getErrorMessage } from '../utils/format';

const { Header, Sider, Content } = Layout;

type AntMenuItem = NonNullable<MenuProps['items']>[number];

function buildAntMenuItems(items: MenuItemDto[]): AntMenuItem[] {
  const result: AntMenuItem[] = [];
  for (const item of sortMenuItems(items)) {
    if (item.menuType === 'ACTION') {
      continue;
    }
    const icon = resolveMenuIcon(item.icon);
    const childItems = item.children ? buildAntMenuItems(item.children) : [];

    if (item.menuType === 'DIRECTORY') {
      if (childItems.length === 0) {
        continue;
      }
      result.push({
        key: item.menuCode,
        icon: icon ?? undefined,
        label: item.menuName,
        children: childItems,
      });
      continue;
    }

    const path = normalizeRoutePath(item.routePath);
    if (!path) {
      continue;
    }

    result.push({
      key: path,
      icon: icon ?? undefined,
      label: item.menuName,
    });
  }
  return result;
}

export function AdminLayout() {
  const { message } = App.useApp();
  const { user, menus, menuVersion, logout, refreshAuthz } = useAuth();
  const [collapsed, setCollapsed] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const location = useLocation();
  const navigate = useNavigate();

  const menuItems = useMemo(() => buildAntMenuItems(menus), [menus]);
  const flattenedRoutes = useMemo(() => flattenMenuRoutes(menus), [menus]);

  const currentPath = normalizeRoutePath(location.pathname) ?? '/';
  const activeRoute = useMemo(
    () => flattenedRoutes.find((route) => route.routePath === currentPath),
    [currentPath, flattenedRoutes],
  );

  const selectedKeys = activeRoute ? [activeRoute.routePath] : [currentPath];
  const defaultOpenKeys = activeRoute?.parentKeys ?? [];

  const handleMenuClick: MenuProps['onClick'] = ({ key }) => {
    if (key.startsWith('/')) {
      navigate(key);
    }
  };

  const handleRefreshAuthz = async () => {
    setRefreshing(true);
    try {
      await refreshAuthz();
      message.success('权限与动态菜单已刷新');
    } catch (err) {
      message.error(getErrorMessage(err, '刷新失败，请稍后重试'));
    } finally {
      setRefreshing(false);
    }
  };

  const handleLogout = async () => {
    await logout();
    navigate('/login', { replace: true });
  };

  const userDropdownItems: MenuProps['items'] = [
    {
      key: 'refresh',
      icon: <ReloadOutlined />,
      label: '刷新权限与菜单',
      onClick: () => void handleRefreshAuthz(),
    },
    { type: 'divider' },
    {
      key: 'logout',
      icon: <LogoutOutlined />,
      danger: true,
      label: '退出登录',
      onClick: () => void handleLogout(),
    },
  ];

  const primaryRole = user?.roles[0]?.roleName;

  return (
    <Layout style={{ minHeight: '100vh' }}>
      <Sider
        collapsible
        trigger={null}
        collapsed={collapsed}
        width={220}
        theme="dark"
        style={{
          boxShadow: '2px 0 8px rgba(0, 0, 0, 0.08)',
        }}
      >
        <div
          style={{
            height: 60,
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            gap: 10,
            color: '#ffffff',
            fontWeight: 600,
            fontSize: 15,
            letterSpacing: 0.4,
            borderBottom: '1px solid rgba(255, 255, 255, 0.1)',
            cursor: 'pointer',
          }}
          onClick={() => navigate('/')}
        >
          <div
            style={{
              width: 28,
              height: 28,
              borderRadius: 6,
              background: '#1677ff',
              display: 'inline-flex',
              alignItems: 'center',
              justifyContent: 'center',
              fontSize: 11,
              fontWeight: 700,
            }}
          >
            NBS
          </div>
          {!collapsed && <span>糯米电竞后台</span>}
        </div>
        <Menu
          theme="dark"
          mode="inline"
          selectedKeys={selectedKeys}
          defaultOpenKeys={defaultOpenKeys}
          items={menuItems}
          onClick={handleMenuClick}
          style={{ borderInlineEnd: 0, paddingTop: 8 }}
        />
      </Sider>

      <Layout>
        <Header
          style={{
            background: '#ffffff',
            padding: '0 24px 0 12px',
            height: 60,
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
            borderBottom: '1px solid #f0f0f0',
          }}
        >
          <Space size="middle">
            <Button
              type="text"
              icon={collapsed ? <MenuUnfoldOutlined /> : <MenuFoldOutlined />}
              onClick={() => setCollapsed((prev) => !prev)}
              aria-label={collapsed ? '展开侧边栏' : '收起侧边栏'}
            />
            <Typography.Text strong style={{ fontSize: 15 }}>
              {activeRoute?.menuName ?? '门店经营数据管理系统'}
            </Typography.Text>
          </Space>

          <Space size="middle">
            <Tag color="blue" style={{ marginInlineEnd: 0 }}>
              菜单 v{menuVersion}
            </Tag>
            {primaryRole && (
              <Tag color="geekblue" style={{ marginInlineEnd: 0 }}>
                {primaryRole}
                {user && user.roles.length > 1 ? ` +${user.roles.length - 1}` : ''}
              </Tag>
            )}
            <Button
              type="text"
              icon={<ReloadOutlined spin={refreshing} />}
              onClick={() => void handleRefreshAuthz()}
              title="刷新权限与动态菜单"
              aria-label="刷新权限与动态菜单"
            />
            <Dropdown menu={{ items: userDropdownItems }} placement="bottomRight">
              <Space style={{ cursor: 'pointer', padding: '0 4px' }} size={8}>
                <Avatar size="small" icon={<UserOutlined />} style={{ background: '#1677ff' }} />
                <Typography.Text>{user?.realName || user?.username || '已登录用户'}</Typography.Text>
              </Space>
            </Dropdown>
          </Space>
        </Header>

        <Content
          style={{
            padding: 24,
            background: '#f5f7fa',
            minHeight: 'calc(100vh - 60px)',
          }}
        >
          <div style={{ maxWidth: 1440, margin: '0 auto' }}>
            <Outlet />
          </div>
        </Content>
      </Layout>
    </Layout>
  );
}
