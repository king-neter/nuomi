import { useCallback, useEffect, useState } from 'react';
import { EyeOutlined, ReloadOutlined, SearchOutlined } from '@ant-design/icons';
import {
  Alert,
  Button,
  Card,
  Col,
  Descriptions,
  Drawer,
  Empty,
  Input,
  Row,
  Select,
  Space,
  Table,
  Tag,
  Tooltip,
  Typography,
} from 'antd';
import type { ColumnsType } from 'antd/es/table';
import { fetchAuditLogs, type FetchAuditLogsParams } from '../api/audits';
import type { AuditLogDto } from '../api/types';
import { formatAuditAction } from '../utils/audit';
import { formatDateTime, formatJson, getErrorMessage } from '../utils/format';

const JSON_PANEL_STYLE = {
  background: '#0f172a',
  color: '#e2e8f0',
  padding: 12,
  borderRadius: 6,
  fontSize: 12,
  lineHeight: 1.55,
  overflow: 'auto',
  maxHeight: 360,
  margin: 0,
  whiteSpace: 'pre-wrap' as const,
  wordBreak: 'break-word' as const,
};

const CLIENT_TYPE_META: Record<string, { label: string; color: string }> = {
  ADMIN_WEB: { label: '管理后台', color: 'blue' },
  MINIAPP: { label: '小程序', color: 'green' },
  UNKNOWN: { label: '未知端', color: 'default' },
};

const METHOD_COLORS: Record<string, string> = {
  GET: 'cyan',
  POST: 'blue',
  PUT: 'orange',
  DELETE: 'red',
};

const ROLE_LABELS: Record<string, string> = {
  EMPLOYEE: '员工',
  STORE_ADMIN: '经营管理员',
  STORE_MANAGER: '店长',
  SUPER_ADMIN: '超级管理员',
};

function renderRoleTags(roleText: string | null) {
  if (!roleText) {
    return '-';
  }
  const roles = roleText
    .split(',')
    .map((item) => item.trim())
    .filter(Boolean);
  if (roles.length === 0) {
    return '-';
  }
  return (
    <Space size={4} wrap>
      {roles.map((role) => (
        <Tag key={role}>{ROLE_LABELS[role] ?? role}</Tag>
      ))}
    </Space>
  );
}

function renderStatusTag(status: number | null) {
  if (status === null || status === undefined) {
    return '-';
  }
  const color = status >= 500 ? 'red' : status >= 400 ? 'orange' : 'success';
  return <Tag color={color}>{status}</Tag>;
}

export function AuditsPage() {
  const [items, setItems] = useState<AuditLogDto[]>([]);
  const [total, setTotal] = useState(0);
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(20);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [selected, setSelected] = useState<AuditLogDto | null>(null);

  const [clientType, setClientType] = useState<string | undefined>(undefined);
  const [httpMethod, setHttpMethod] = useState<string | undefined>(undefined);
  const [actorUsername, setActorUsername] = useState('');
  const [keyword, setKeyword] = useState('');

  const buildFilter = useCallback(
    (nextPage: number, nextPageSize: number): FetchAuditLogsParams => ({
      page: nextPage,
      pageSize: nextPageSize,
      clientType,
      httpMethod,
      actorUsername: actorUsername.trim() || undefined,
      requestPath: keyword.trim() || undefined,
    }),
    [actorUsername, clientType, httpMethod, keyword],
  );

  const loadAudits = useCallback(
    async (nextPage: number, nextPageSize: number) => {
      setLoading(true);
      setError(null);
      try {
        const res = await fetchAuditLogs(buildFilter(nextPage, nextPageSize));
        setItems(res.items);
        setTotal(res.total);
        setPage(res.page);
        setPageSize(res.pageSize);
      } catch (err) {
        setError(getErrorMessage(err, '获取操作审计日志失败'));
      } finally {
        setLoading(false);
      }
    },
    [buildFilter],
  );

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

  const handleReset = () => {
    setClientType(undefined);
    setHttpMethod(undefined);
    setActorUsername('');
    setKeyword('');
    setLoading(true);
    setError(null);
    fetchAuditLogs({ page: 1, pageSize })
      .then((res) => {
        setItems(res.items);
        setTotal(res.total);
        setPage(res.page);
        setPageSize(res.pageSize);
      })
      .catch((err: unknown) => {
        setError(getErrorMessage(err, '获取操作审计日志失败'));
      })
      .finally(() => {
        setLoading(false);
      });
  };

  const columns: ColumnsType<AuditLogDto> = [
    {
      title: '操作时间',
      dataIndex: 'createdAt',
      key: 'createdAt',
      width: 170,
      render: (value: string) => formatDateTime(value),
    },
    {
      title: '来源端',
      dataIndex: 'clientType',
      key: 'clientType',
      width: 96,
      render: (value: string | null) => {
        if (!value) {
          return <Tag>变更快照</Tag>;
        }
        const meta = CLIENT_TYPE_META[value] ?? { label: value, color: 'default' };
        return <Tag color={meta.color}>{meta.label}</Tag>;
      },
    },
    {
      title: '操作人',
      key: 'actorDisplayName',
      width: 120,
      ellipsis: true,
      render: (_, r) => r.actorDisplayName || r.actorUsername || '未登录/系统',
    },
    {
      title: '角色',
      dataIndex: 'actorRole',
      key: 'actorRole',
      width: 140,
      render: (value: string | null) => renderRoleTags(value),
    },
    {
      title: 'IP 地址',
      dataIndex: 'ipAddress',
      key: 'ipAddress',
      width: 130,
      render: (value: string | null) =>
        value ? <Typography.Text code>{value}</Typography.Text> : '-',
    },
    {
      title: '请求接口',
      key: 'requestPath',
      width: 260,
      ellipsis: true,
      render: (_, r) =>
        r.requestPath ? (
          <Space size={4}>
            {r.httpMethod && (
              <Tag color={METHOD_COLORS[r.httpMethod] ?? 'default'}>{r.httpMethod}</Tag>
            )}
            <Typography.Text code ellipsis>
              {r.requestPath}
            </Typography.Text>
          </Space>
        ) : (
          '-'
        ),
    },
    {
      title: '动作',
      key: 'action',
      width: 300,
      ellipsis: true,
      render: (_, r) => {
        const desc = formatAuditAction(r);
        if (desc === '-') {
          return '-';
        }
        return (
          <Tooltip title={desc}>
            <Tag color="blue" style={{ maxWidth: '100%', overflow: 'hidden', textOverflow: 'ellipsis', verticalAlign: 'middle' }}>
              {desc}
            </Tag>
          </Tooltip>
        );
      },
    },
    {
      title: '状态 / 耗时',
      key: 'statusLatency',
      width: 120,
      render: (_, r) =>
        r.responseStatus !== null ? (
          <Space size={4}>
            {renderStatusTag(r.responseStatus)}
            {r.latencyMs !== null && (
              <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                {r.latencyMs}ms
              </Typography.Text>
            )}
          </Space>
        ) : (
          '-'
        ),
    },
    {
      title: '请求 ID',
      dataIndex: 'requestId',
      key: 'requestId',
      width: 150,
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
      width: 96,
      fixed: 'right',
      render: (_, record) => (
        <Button
          type="link"
          size="small"
          icon={<EyeOutlined />}
          onClick={() => setSelected(record)}
        >
          详情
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
          justifyContent: 'flex-end',
          flexWrap: 'wrap',
          gap: 12,
        }}
      >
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
        <Space wrap size={12} style={{ marginBottom: 16 }}>
          <Select
            allowClear
            placeholder="来源端"
            style={{ width: 130 }}
            value={clientType}
            onChange={(val) => setClientType(val)}
            options={[
              { label: '管理后台', value: 'ADMIN_WEB' },
              { label: '小程序', value: 'MINIAPP' },
              { label: '未知端', value: 'UNKNOWN' },
            ]}
          />
          <Select
            allowClear
            placeholder="请求方法"
            style={{ width: 120 }}
            value={httpMethod}
            onChange={(val) => setHttpMethod(val)}
            options={[
              { label: 'GET', value: 'GET' },
              { label: 'POST', value: 'POST' },
              { label: 'PUT', value: 'PUT' },
              { label: 'DELETE', value: 'DELETE' },
            ]}
          />
          <Input
            allowClear
            placeholder="操作人用户名"
            style={{ width: 160 }}
            value={actorUsername}
            onChange={(e) => setActorUsername(e.target.value)}
            onPressEnter={() => void loadAudits(1, pageSize)}
          />
          <Input
            allowClear
            placeholder="接口路径关键词"
            style={{ width: 220 }}
            value={keyword}
            onChange={(e) => setKeyword(e.target.value)}
            onPressEnter={() => void loadAudits(1, pageSize)}
          />
          <Button
            type="primary"
            icon={<SearchOutlined />}
            onClick={() => void loadAudits(1, pageSize)}
          >
            查询
          </Button>
          <Button onClick={handleReset}>重置</Button>
        </Space>

        <Table<AuditLogDto>
          rowKey="id"
          columns={columns}
          dataSource={items}
          loading={loading}
          scroll={{ x: 1740 }}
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
              column={2}
              items={[
                {
                  key: 'id',
                  label: '日志 ID',
                  span: 2,
                  children: <Typography.Text code>{selected.id}</Typography.Text>,
                },
                { key: 'time', label: '操作时间', children: formatDateTime(selected.createdAt) },
                {
                  key: 'clientType',
                  label: '来源端',
                  children: selected.clientType ? (
                    <Tag color={CLIENT_TYPE_META[selected.clientType]?.color ?? 'default'}>
                      {CLIENT_TYPE_META[selected.clientType]?.label ?? selected.clientType}
                    </Tag>
                  ) : (
                    '业务变更快照'
                  ),
                },
                {
                  key: 'actor',
                  label: '操作人',
                  children: `${selected.actorDisplayName || selected.actorUsername || '未登录/系统'}${
                    selected.actorUserId ? ` (${selected.actorUserId})` : ''
                  }`,
                },
                { key: 'actorRole', label: '角色', children: renderRoleTags(selected.actorRole) },
                {
                  key: 'ip',
                  label: 'IP 地址',
                  children: selected.ipAddress ? (
                    <Typography.Text code>{selected.ipAddress}</Typography.Text>
                  ) : (
                    '-'
                  ),
                },
                {
                  key: 'statusLatency',
                  label: '状态 / 耗时',
                  children:
                    selected.responseStatus !== null ? (
                      <Space size={6}>
                        {renderStatusTag(selected.responseStatus)}
                        <span>{selected.latencyMs ?? 0} ms</span>
                      </Space>
                    ) : (
                      '-'
                    ),
                },
                {
                  key: 'endpoint',
                  label: '请求接口',
                  span: 2,
                  children: selected.requestPath ? (
                    <Space size={6} wrap>
                      {selected.httpMethod && (
                        <Tag color={METHOD_COLORS[selected.httpMethod] ?? 'default'}>
                          {selected.httpMethod}
                        </Tag>
                      )}
                      <Typography.Text code>
                        {selected.requestPath}
                        {selected.requestQuery ? `?${selected.requestQuery}` : ''}
                      </Typography.Text>
                    </Space>
                  ) : (
                    '-'
                  ),
                },
                {
                  key: 'action',
                  label: '动作',
                  span: 2,
                  children: (() => {
                    const desc = formatAuditAction(selected);
                    return desc === '-' ? '-' : <Tag color="blue">{desc}</Tag>;
                  })(),
                },
                {
                  key: 'resource',
                  label: '资源',
                  span: 2,
                  children: (
                    <Space size={6} wrap>
                      <span>{selected.resourceType || '-'}</span>
                      {selected.resourceId && (
                        <Typography.Text code>{selected.resourceId}</Typography.Text>
                      )}
                    </Space>
                  ),
                },
                {
                  key: 'requestId',
                  label: '请求 ID',
                  span: 2,
                  children: selected.requestId ? (
                    <Typography.Text code copyable>
                      {selected.requestId}
                    </Typography.Text>
                  ) : (
                    '-'
                  ),
                },
                {
                  key: 'ua',
                  label: 'User-Agent',
                  span: 2,
                  children: (
                    <Typography.Text style={{ fontSize: 12, wordBreak: 'break-all' }}>
                      {selected.userAgent || '-'}
                    </Typography.Text>
                  ),
                },
              ]}
            />

            {Boolean(selected.deviceInfo) && (
              <Card size="small" title="设备信息（deviceInfo）">
                <pre style={JSON_PANEL_STYLE}>{formatJson(selected.deviceInfo)}</pre>
              </Card>
            )}

            {(selected.requestParams !== null || selected.responseBody !== null) && (
              <Row gutter={[16, 16]}>
                <Col xs={24} md={12}>
                  <Card size="small" title="请求入参（已脱敏）">
                    <pre style={JSON_PANEL_STYLE}>{formatJson(selected.requestParams)}</pre>
                  </Card>
                </Col>
                <Col xs={24} md={12}>
                  <Card size="small" title="响应出参（已脱敏）">
                    <pre style={JSON_PANEL_STYLE}>{formatJson(selected.responseBody)}</pre>
                  </Card>
                </Col>
              </Row>
            )}

            {(selected.beforeData !== null || selected.afterData !== null) && (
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
            )}
          </Space>
        )}
      </Drawer>
    </Space>
  );
}
