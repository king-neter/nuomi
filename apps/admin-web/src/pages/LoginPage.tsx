import { useState } from 'react';
import { LockOutlined, UserOutlined } from '@ant-design/icons';
import { Alert, Button, Card, Form, Input, Space, Typography } from 'antd';
import { Navigate, useLocation, useNavigate } from 'react-router-dom';
import { ApiError } from '../api/client';
import { useAuth } from '../stores/authContext';
import { getSafeRedirectPath } from '../utils/format';

interface LoginFormValues {
  username: string;
  password: string;
}

interface LoginErrorState {
  message: string;
  requestId?: string;
}

export function LoginPage() {
  const { status, login } = useAuth();
  const navigate = useNavigate();
  const location = useLocation();
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<LoginErrorState | null>(null);

  if (status === 'authenticated') {
    const redirectPath = getSafeRedirectPath(location.state);
    return <Navigate to={redirectPath} replace />;
  }

  const handleFinish = async (values: LoginFormValues) => {
    setSubmitting(true);
    setError(null);
    try {
      await login(values.username, values.password);
      const redirectPath = getSafeRedirectPath(location.state);
      navigate(redirectPath, { replace: true });
    } catch (err) {
      if (err instanceof ApiError) {
        setError({
          message: err.message || '登录失败，请检查账号或密码',
          requestId: err.requestId,
        });
      } else {
        setError({
          message: err instanceof Error ? err.message : '登录请求失败，请检查网络连接',
        });
      }
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div
      style={{
        minHeight: '100vh',
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        background: 'linear-gradient(135deg, #f0f5ff 0%, #f5f7fa 50%, #e6f4ff 100%)',
        padding: 24,
      }}
    >
      <Card
        style={{
          width: 420,
          maxWidth: '100%',
          boxShadow: '0 8px 28px rgba(15, 23, 42, 0.08)',
          borderRadius: 12,
        }}
      >
        <Space orientation="vertical" size="large" style={{ width: '100%' }}>
          <div style={{ textAlign: 'center', paddingTop: 4 }}>
            <div
              style={{
                width: 48,
                height: 48,
                borderRadius: 12,
                background: '#1677ff',
                color: '#ffffff',
                display: 'inline-flex',
                alignItems: 'center',
                justifyContent: 'center',
                fontWeight: 700,
                fontSize: 16,
                letterSpacing: 1,
                marginBottom: 12,
              }}
            >
              NBS
            </div>
            <Typography.Title level={4} style={{ margin: 0 }}>
              糯米电竞门店经营管理系统
            </Typography.Title>
            <Typography.Text type="secondary">
              请使用已授权的管理后台账号登录
            </Typography.Text>
          </div>

          {error && (
            <Alert
              type="error"
              showIcon
              title={error.message}
              description={error.requestId ? `请求 ID：${error.requestId}` : undefined}
            />
          )}

          <Form<LoginFormValues>
            layout="vertical"
            size="large"
            onFinish={(values) => void handleFinish(values)}
            autoComplete="off"
          >
            <Form.Item
              label="账号"
              name="username"
              rules={[{ required: true, whitespace: true, message: '请输入账号' }]}
            >
              <Input
                prefix={<UserOutlined />}
                placeholder="请输入账号"
                autoComplete="username"
                autoFocus
              />
            </Form.Item>

            <Form.Item
              label="密码"
              name="password"
              rules={[{ required: true, message: '请输入密码' }]}
            >
              <Input.Password
                prefix={<LockOutlined />}
                placeholder="请输入密码"
                autoComplete="current-password"
              />
            </Form.Item>

            <Form.Item style={{ marginBottom: 4 }}>
              <Button type="primary" block htmlType="submit" loading={submitting}>
                登录
              </Button>
            </Form.Item>
          </Form>

          <Typography.Text
            type="secondary"
            style={{ display: 'block', textAlign: 'center', fontSize: 12 }}
          >
            所有认证与权限校验均由后端服务实时执行
          </Typography.Text>
        </Space>
      </Card>
    </div>
  );
}
