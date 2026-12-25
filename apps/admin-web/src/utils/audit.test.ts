import { describe, expect, it } from 'vitest';
import type { AuditLogDto } from '../api/types';
import { formatAuditAction } from './audit';

function makeLog(overrides: Partial<AuditLogDto>): AuditLogDto {
  return {
    id: 'log-1',
    actorUserId: 'u-1',
    actorUsername: 'sadmin',
    actorRole: 'SUPER_ADMIN',
    action: '',
    resourceType: '',
    resourceId: null,
    requestId: 'req-1',
    clientType: 'ADMIN_WEB',
    httpMethod: 'POST',
    requestPath: null,
    requestQuery: null,
    requestParams: null,
    responseStatus: 200,
    responseBody: null,
    latencyMs: 10,
    beforeData: null,
    afterData: null,
    ipAddress: '127.0.0.1',
    userAgent: null,
    deviceInfo: null,
    createdAt: '2026-12-25T13:00:00Z',
    ...overrides,
  };
}

describe('formatAuditAction', () => {
  it('passes through detailed Chinese descriptions from backend directly', () => {
    expect(
      formatAuditAction(
        makeLog({ action: '修改字典项（550e8400-e29b-41d4-a716-446655440000）数据' }),
      ),
    ).toBe('修改字典项（550e8400-e29b-41d4-a716-446655440000）数据');
  });

  it('translates legacy API_* actions using path IDs and responseBody.id', () => {
    expect(
      formatAuditAction(
        makeLog({
          action: 'API_POST_DICTS_TYPES_ID_ITEMS_LIST',
          requestPath: '/api/v1/dicts/types/11111111-2222-3333-4444-555555555555/items/list',
        }),
      ),
    ).toBe('查询字典类型（11111111-2222-3333-4444-555555555555）字典项列表');

    expect(
      formatAuditAction(
        makeLog({
          action: 'API_POST_USERS_CREATE',
          requestPath: '/api/v1/users/create',
          responseBody: { id: '660e8400-e29b-41d4-a716-446655440001' },
        }),
      ),
    ).toBe('新增用户（660e8400-e29b-41d4-a716-446655440001）数据');

    expect(
      formatAuditAction(
        makeLog({
          action: 'API_POST_AUDIT_LOGS',
          requestPath: '/api/v1/audit-logs',
        }),
      ),
    ).toBe('查询审计日志列表');

    expect(
      formatAuditAction(
        makeLog({
          action: 'API_POST_DICTS_DATA_DAILY_STATUS',
          requestPath: '/api/v1/dicts/data/daily_status',
        }),
      ),
    ).toBe('查询字典（daily_status）数据');
  });

  it('translates business snapshot action codes with resourceId', () => {
    expect(
      formatAuditAction(
        makeLog({
          action: 'DICT_ITEM_UPDATE',
          resourceId: 'item-123',
        }),
      ),
    ).toBe('修改字典项（item-123）数据');

    expect(
      formatAuditAction(
        makeLog({
          action: 'AUTH_LOGIN_SUCCESS',
          actorUsername: 'wangdachui',
        }),
      ),
    ).toBe('账号登录成功（wangdachui）');
  });
});
