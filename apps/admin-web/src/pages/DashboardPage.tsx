import { useEffect, useState } from 'react';
import { ReloadOutlined } from '@ant-design/icons';
import { Alert, Button, Card, Descriptions, Space, Tag, Typography } from 'antd';
import { ApiError } from '../api/client';
import { fetchHealth, type HealthResponse } from '../api/health';

type HealthState =
  | { status: 'loading' }
  | { status: 'ok'; data: HealthResponse }
  | { status: 'error'; message: string; code?: string };

export function DashboardPage() {
  const [health, setHealth] = useState<HealthState>({ status: 'loading' });

  const loadHealth = async () => {
    setHealth({ status: 'loading' });
    try {
      const data = await fetchHealth();
      setHealth({ status: 'ok', data });
    } catch (err) {
      if (err instanceof ApiError) {
        setHealth({ status: 'error', message: err.message, code: err.code });
      } else {
        setHealth({
          status: 'error',
          message: err instanceof Error ? err.message : '无法连接后端服务',
        });
      }
    }
  };

  useEffect(() => {
    let active = true;
    fetchHealth()
      .then((data) => {
        if (active) {
          setHealth({ status: 'ok', data });
        }
      })
      .catch((err: unknown) => {
        if (!active) {
          return;
        }
        if (err instanceof ApiError) {
          setHealth({ status: 'error', message: err.message, code: err.code });
        } else {
          setHealth({
            status: 'error',
            message: err instanceof Error ? err.message : '无法连接后端服务',
          });
        }
      });
    return () => {
      active = false;
    };
  }, []);

  return (
    <Space direction="vertical" size="large" style={{ width: '100%' }}>
      <Alert
        type="info"
        showIcon
        message="NBS-004 React 管理后台骨架已就绪"
        description="当前页仅展示骨架运行状态与后端健康检查结果，不展示模拟经营数据。正式经营总览将在 NBS-006～NBS-013 完成认证、RBAC 与营业接口后接入。"
      />

      <Card
        title="后端服务连通性（GET /api/v1/health）"
        extra={
          <Button
            icon={<ReloadOutlined />}
            onClick={() => void loadHealth()}
            loading={health.status === 'loading'}
          >
            重新检测
          </Button>
        }
      >
        {health.status === 'loading' && (
          <Typography.Text type="secondary">正在检测后端服务...</Typography.Text>
        )}

        {health.status === 'ok' && (
          <Descriptions column={2} bordered size="small">
            <Descriptions.Item label="状态">
              <Tag color="success">{health.data.status}</Tag>
            </Descriptions.Item>
            <Descriptions.Item label="服务名">{health.data.service}</Descriptions.Item>
            <Descriptions.Item label="版本">{health.data.version}</Descriptions.Item>
            <Descriptions.Item label="服务端时间">{health.data.timestamp}</Descriptions.Item>
          </Descriptions>
        )}

        {health.status === 'error' && (
          <Alert
            type="warning"
            showIcon
            message={`后端暂不可达${health.code ? `（${health.code}）` : ''}`}
            description={health.message}
          />
        )}
      </Card>

      <Card title="已预留架构边界">
        <Descriptions column={1} size="small">
          <Descriptions.Item label="动态菜单白名单">
            已建立静态组件白名单解析器（严禁从数据库拼接动态 import 路径）。
          </Descriptions.Item>
          <Descriptions.Item label="权限编码契约">
            已对齐 NBS V1.2 第 6.1 节权限编码常量，后端为最终授权执行者。
          </Descriptions.Item>
          <Descriptions.Item label="统一 API 错误模型">
            已按 /api/v1 前缀与 {'{ code, message, requestId }'} 封装请求客户端。
          </Descriptions.Item>
        </Descriptions>
      </Card>
    </Space>
  );
}
