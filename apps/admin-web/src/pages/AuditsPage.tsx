import { useCallback, useEffect, useState } from 'react';
import { EyeOutlined, ReloadOutlined } from '@ant-design/icons';
import {
  Alert,
  Button,
  Card,
  Col,
  Descriptions,
  Drawer,
  Empty,
  Row,
  Space,
  Table,
  Tag,
  Typography,
} from 'antd';
import type { ColumnsType } from 'antd/es/table';
import { fetchAuditLogs } from '../api/audits';
import type { AuditLogDto } from '../api/types';
import { formatDateTime, formatJson, getErrorMessage } from '../utils/format';

const JSON_PANEL_STYLE = {
  background: '#0f172a',
  color: '#e2e8f0',
  padding: 12,
  borderRadius: 6,
  fontSize: 12,
  lineHeight: 1.55,
  overflow: 'auto',
  maxHeight: 420,
  margin: 0,
  whiteSpace: 'pre-wrap' as const,
  wordBreak: 'break-word' as const,
};

export function AuditsPage() {
  const [items, setItems] = useState<AuditLogDto[]>([]);
  const [total, setTotal] = useState(0);
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(20);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [selected, setSelected] = useState<AuditLogDto | null>(null);

  const loadAudits = useCallback(async (nextPage: number, nextPageSize: number) => {
    setLoading(true);
    setError(null);
    try {
      const res = await fetchAuditLogs({ page: nextPage, pageSize: nextPageSize });
      setItems(res.items);
      setTotal(res.total);
      setPage(res.page);
      setPageSize(res.pageSize);
    } catch (err) {
      setError(getErrorMessage(err, '获取操作审计日志失败'));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    let active = true;
    fetchAuditLogs({ page: 1, pageSize: 20 })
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
          setError(getErrorMessage(err, '获取操作审计日志失败'));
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

  const columns: ColumnsType<AuditLogDto> = [
    {
      title: '操作时间',
      dataIndex: 'createdAt',
      key: 'createdAt',
      width: 180,
      render: (value: string) => formatDateTime(value),
    },
    {
      title: '操作人',
      dataIndex: 'actorUsername',
      key: 'actorUsername',
      width: 140,
      render: (value: string | null) => value || '系统',
    },
    {
      title: '动作',
      dataIndex: 'action',
      key: 'action',
      width: 200,
      render: (value: string) => <Tag color="blue">{value}</Tag>,
    },
    {
      title: '资源类型',
      dataIndex: 'resourceType',
      key: 'resourceType',
      width: 150,
    },
    {
      title: '资源 ID',
      dataIndex: 'resourceId',
      key: 'resourceId',
      width: 200,
      ellipsis: true,
      render: (value: string | null) =>
        value ? <Typography.Text code>{value}</Typography.Text> : '-',
    },
    {
      title: '请求 ID',
      dataIndex: 'requestId',
      key: 'requestId',
      width: 180,
      ellipsis: true,
      render: (value: string | null) =>
        value ? (
          <Typography.Text code copyable={{ text: value }}>
            {value}
          </Typography.Text>
        ) : (
          '-'
        ),
    },
    {
      title: '操作',
      key: 'actions',
      width: 110,
      fixed: 'right',
      render: (_, record) => (
        <Button
          type="link"
          size="small"
          icon={<EyeOutlined />}
          onClick={() => setSelected(record)}
        >
          查看详情
        </Button>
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
            操作审计日志
          </Typography.Title>
          <Typography.Text type="secondary">
            追溯系统关键变更记录及变更前后数据快照（beforeData / afterData）
          </Typography.Text>
        </div>
        <Button
          icon={<ReloadOutlined />}
          onClick={() => void loadAudits(page, pageSize)}
          loading={loading}
        >
          刷新
        </Button>
      </div>

      {error && (
        <Alert
          type="error"
          showIcon
          title="加载审计日志失败"
          description={error}
          action={
            <Button size="small" onClick={() => void loadAudits(page, pageSize)}>
              重试
            </Button>
          }
        />
      )}

      <Card>
        <Table<AuditLogDto>
          rowKey="id"
          columns={columns}
          dataSource={items}
          loading={loading}
          scroll={{ x: 1160 }}
          locale={{ emptyText: <Empty description="暂无审计日志记录" /> }}
          pagination={{
            current: page,
            pageSize,
            total,
            showSizeChanger: true,
            pageSizeOptions: [10, 20, 50, 100],
            showTotal: (count) => `共 ${count} 条记录`,
            onChange: (nextPage, nextPageSize) => {
              void loadAudits(nextPage, nextPageSize);
            },
          }}
        />
      </Card>

      <Drawer
        title="审计日志详情"
        open={Boolean(selected)}
        onClose={() => setSelected(null)}
        size="large"
      >
        {selected && (
          <Space orientation="vertical" size="large" style={{ width: '100%' }}>
            <Descriptions
              bordered
              size="small"
              column={1}
              items={[
                { key: 'id', label: '日志 ID', children: <Typography.Text code>{selected.id}</Typography.Text> },
                { key: 'time', label: '操作时间', children: formatDateTime(selected.createdAt) },
                {
                  key: 'actor',
                  label: '操作人',
                  children: `${selected.actorUsername || '系统'}${selected.actorUserId ? ` (${selected.actorUserId})` : ''}`,
                },
                { key: 'action', label: '动作', children: <Tag color="blue">{selected.action}</Tag> },
                { key: 'resourceType', label: '资源类型', children: selected.resourceType },
                {
                  key: 'resourceId',
                  label: '资源 ID',
                  children: selected.resourceId ? (
                    <Typography.Text code copyable>{selected.resourceId}</Typography.Text>
                  ) : (
                    '-'
                  ),
                },
                {
                  key: 'requestId',
                  label: '请求 ID',
                  children: selected.requestId ? (
                    <Typography.Text code copyable>{selected.requestId}</Typography.Text>
                  ) : (
                    '-'
                  ),
                },
              ]}
            />

            <Row gutter={[16, 16]}>
              <Col xs={24} md={12}>
                <Card size="small" title="变更前（beforeData）">
                  <pre style={JSON_PANEL_STYLE}>{formatJson(selected.beforeData)}</pre>
                </Card>
              </Col>
              <Col xs={24} md={12}>
                <Card size="small" title="变更后（afterData）">
                  <pre style={JSON_PANEL_STYLE}>{formatJson(selected.afterData)}</pre>
                </Card>
              </Col>
            </Row>
          </Space>
        )}
      </Drawer>
    </Space>
  );
}
