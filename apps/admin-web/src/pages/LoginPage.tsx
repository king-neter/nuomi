import { Alert, Button, Card, Form, Input, Typography } from 'antd';
import { useNavigate } from 'react-router-dom';

export function LoginPage() {
  const navigate = useNavigate();

  return (
    <div
      style={{
        minHeight: '100vh',
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        background: '#f5f5f5',
        padding: 24,
      }}
    >
      <Card style={{ width: 400 }} title="NBS 糯米电竞管理后台">
        <Alert
          type="warning"
          showIcon
          style={{ marginBottom: 20 }}
          message="认证接口待接入（NBS-006）"
          description="骨架阶段不提供假登录或 mock token，避免冒充真实认证流程。"
        />
        <Form layout="vertical" disabled>
          <Form.Item label="账号" name="username">
            <Input placeholder="请输入账号" />
          </Form.Item>
          <Form.Item label="密码" name="password">
            <Input.Password placeholder="请输入密码" />
          </Form.Item>
          <Form.Item>
            <Button type="primary" block htmlType="submit">
              登录
            </Button>
          </Form.Item>
        </Form>
        <div style={{ textAlign: 'center' }}>
          <Typography.Link onClick={() => navigate('/')}>
            返回经营总览骨架
          </Typography.Link>
        </div>
      </Card>
    </div>
  );
}
