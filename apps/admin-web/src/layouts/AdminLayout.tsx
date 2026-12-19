import { useState } from 'react';
import {
  DashboardOutlined,
  LoginOutlined,
  SafetyOutlined,
} from '@ant-design/icons';
import { Layout, Menu, Space, Tag, Typography } from 'antd';
import type { MenuProps } from 'antd';
import { Outlet, useLocation, useNavigate } from 'react-router-dom';

const { Header, Sider, Content } = Layout;

const STATIC_SKELETON_MENUS: MenuProps['items'] = [
  {
    key: '/',
    icon: <DashboardOutlined />,
    label: '经营总览',
  },
  {
    key: '/403',
    icon: <SafetyOutlined />,
    label: '无权访问示例',
  },
  {
    key: '/login',
    icon: <LoginOutlined />,
    label: '登录页骨架',
  },
];

export function AdminLayout() {
  const [collapsed, setCollapsed] = useState(false);
  const location = useLocation();
  const navigate = useNavigate();

  const handleMenuClick: MenuProps['onClick'] = ({ key }) => {
    navigate(key);
  };

  return (
    <Layout style={{ minHeight: '100vh' }}>
      <Sider
        collapsible
        collapsed={collapsed}
        onCollapse={setCollapsed}
        theme="dark"
      >
        <div
          style={{
            height: 56,
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            color: '#ffffff',
            fontWeight: 600,
            fontSize: 15,
            letterSpacing: 0.5,
            borderBottom: '1px solid rgba(255, 255, 255, 0.12)',
          }}
        >
          {collapsed ? 'NBS' : 'NBS 糯米电竞'}
        </div>
        <Menu
          theme="dark"
          mode="inline"
          selectedKeys={[location.pathname]}
          items={STATIC_SKELETON_MENUS}
          onClick={handleMenuClick}
        />
      </Sider>

      <Layout>
        <Header
          style={{
            background: '#ffffff',
            padding: '0 24px',
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
            borderBottom: '1px solid #f0f0f0',
          }}
        >
          <Typography.Text strong style={{ fontSize: 16 }}>
            门店经营数据管理系统
          </Typography.Text>
          <Space size="middle">
            <Tag color="blue">骨架阶段 (NBS-004)</Tag>
            <Typography.Text type="secondary">
              动态菜单将在 NBS-009 接入后端
            </Typography.Text>
          </Space>
        </Header>

        <Content style={{ margin: 24 }}>
          <Outlet />
        </Content>
      </Layout>
    </Layout>
  );
}
