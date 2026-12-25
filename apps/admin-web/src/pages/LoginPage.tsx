import { useState } from 'react';
import {
  AuditOutlined,
  FileDoneOutlined,
  LineChartOutlined,
  LockOutlined,
  UserOutlined,
} from '@ant-design/icons';
import { Alert, Button, Form, Input, Space, Typography } from 'antd';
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
    <div className="login-page">
      <section className="login-hero">
        <div className="login-hero-grid" aria-hidden="true" />
        <div className="login-hero-top">
          <div className="brand-mark" aria-hidden="true">
            糯
          </div>
          <div>
            <div className="login-brand-name">糯米电竞</div>
            <div className="login-brand-sub">经营数据台</div>
          </div>
        </div>

        <div className="login-hero-copy">
          <h1>
            每一笔营收，
            <br />
            都有据可查。
          </h1>
          <p>日报填报、审核流转、月结锁定与经营分析，在一处完成。</p>
        </div>

        <ul className="login-points">
          <li>
            <FileDoneOutlined />
            <span>
              <strong>营业日报</strong>
              22 项原始录入，后端精确计算
            </span>
          </li>
          <li>
            <AuditOutlined />
            <span>
              <strong>审核与月结</strong>
              提交、审核、锁定、更正全程留痕
            </span>
          </li>
          <li>
            <LineChartOutlined />
            <span>
              <strong>经营分析</strong>
              月报、总览与趋势只统计已审核数据
            </span>
          </li>
        </ul>

        <div className="login-hero-foot">糯米电竞门店经营数据管理系统</div>
      </section>

      <section className="login-panel">
        <div className="login-form-wrap">
          <div className="login-form-head">
            <h2>登录管理后台</h2>
            <p>请使用已授权的管理后台账号登录</p>
          </div>

          {error && (
            <Alert
              style={{ marginTop: 20 }}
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

            <Form.Item style={{ marginTop: 8, marginBottom: 4 }}>
              <Button
                className="login-submit"
                type="primary"
                block
                htmlType="submit"
                loading={submitting}
              >
                登录
              </Button>
            </Form.Item>
          </Form>

          <Space orientation="vertical" size={4} style={{ width: '100%' }}>
            <Typography.Text className="login-footnote">
              所有认证与权限校验均由后端服务实时执行
            </Typography.Text>
          </Space>
        </div>
      </section>
    </div>
  );
}
