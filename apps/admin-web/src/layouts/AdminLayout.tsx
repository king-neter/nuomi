import { useMemo, useState } from 'react';
import {
  LogoutOutlined,
  MenuFoldOutlined,
  MenuUnfoldOutlined,
  ReloadOutlined,
  UserOutlined,
} from '@ant-design/icons';
import { App, Avatar, Button, Dropdown, Layout, Menu } from 'antd';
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
  const { user, menus, logout, refreshAuthz } = useAuth();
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
    <Layout className="admin-shell">
      <Sider
        className="admin-sider"
        collapsible
        trigger={null}
        collapsed={collapsed}
        width={232}
        collapsedWidth={72}
      >
        <div
          className={`admin-brand${collapsed ? ' admin-brand--collapsed' : ''}`}
          onClick={() => navigate('/')}
        >
          <div className="brand-mark" aria-hidden="true">
            糯
          </div>
          {!collapsed && (
            <div className="admin-brand-text">
              <span className="admin-brand-name">糯米电竞</span>
              <span className="admin-brand-sub">经营数据台</span>
            </div>
          )}
        </div>
        <Menu
          className="admin-menu"
          theme="dark"
          mode="inline"
          selectedKeys={selectedKeys}
          defaultOpenKeys={defaultOpenKeys}
          items={menuItems}
          onClick={handleMenuClick}
        />
        <div className="admin-sider-footer">
          <span className="admin-sider-footer-dot" aria-hidden="true" />
          {!collapsed && <span>门店经营数据管理系统</span>}
        </div>
      </Sider>

      <Layout className="admin-body">
        <Header className="admin-header">
          <div className="admin-header-left">
            <Button
              className="icon-btn"
              type="text"
              icon={collapsed ? <MenuUnfoldOutlined /> : <MenuFoldOutlined />}
              onClick={() => setCollapsed((prev) => !prev)}
              aria-label={collapsed ? '展开侧边栏' : '收起侧边栏'}
            />
            <span className="admin-page-title">
              {activeRoute?.menuName ?? '门店经营数据管理系统'}
            </span>
          </div>

          <div className="admin-header-right">
            {primaryRole && (
              <span className="role-pill">
                {primaryRole}
                {user && user.roles.length > 1 ? ` +${user.roles.length - 1}` : ''}
              </span>
            )}
            <Button
              className="icon-btn"
              type="text"
              icon={<ReloadOutlined spin={refreshing} />}
              onClick={() => void handleRefreshAuthz()}
              title="刷新权限与动态菜单"
              aria-label="刷新权限与动态菜单"
            />
            <span className="admin-header-divider" aria-hidden="true" />
            <Dropdown menu={{ items: userDropdownItems }} placement="bottomRight">
              <span className="user-chip">
                <Avatar
                  className="user-avatar"
                  size={26}
                  icon={<UserOutlined />}
                />
                <span className="user-chip-name">
                  {user?.realName || user?.username || '已登录用户'}
                </span>
              </span>
            </Dropdown>
          </div>
        </Header>

        <Content className="admin-content">
          <div className="admin-content-inner">
            <Outlet />
          </div>
        </Content>
      </Layout>
    </Layout>
  );
}
