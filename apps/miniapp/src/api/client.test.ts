import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  API_PREFIX,
  ApiError,
  apiRequest,
  buildApiUrl,
  parseApiErrorBody,
} from './client';

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe('buildApiUrl', () => {
  it('统一补齐 /api/v1 前缀并避免重复拼接', () => {
    expect(API_PREFIX).toBe('/api/v1');
    expect(buildApiUrl('/me/menus?platform=MINIAPP')).toBe('/api/v1/me/menus?platform=MINIAPP');
    expect(buildApiUrl('auth/me')).toBe('/api/v1/auth/me');
    expect(buildApiUrl('/api/v1/auth/me')).toBe('/api/v1/auth/me');
    expect(buildApiUrl('/api/v1?health=1')).toBe('/api/v1?health=1');
  });

  it('正确拼接 baseUrl 并去除末尾斜杠', () => {
    expect(buildApiUrl('/auth/me', 'https://api.example.com/')).toBe(
      'https://api.example.com/api/v1/auth/me',
    );
    expect(buildApiUrl('/api/v1/auth/me', 'https://api.example.com///')).toBe(
      'https://api.example.com/api/v1/auth/me',
    );
  });

  it('拒绝空路径', () => {
    expect(() => buildApiUrl('')).toThrowError(/不能为空/);
    expect(() => buildApiUrl('   ')).toThrowError(/不能为空/);
  });
});

describe('parseApiErrorBody', () => {
  it('解析标准后端错误体（对象与 JSON 字符串）', () => {
    expect(
      parseApiErrorBody(403, {
        code: 'FORBIDDEN',
        message: '无权执行此操作',
        requestId: 'req-001',
      }),
    ).toEqual({
      code: 'FORBIDDEN',
      message: '无权执行此操作',
      requestId: 'req-001',
    });

    expect(
      parseApiErrorBody(
        401,
        JSON.stringify({ code: 'UNAUTHORIZED', message: '登录已过期' }),
        { 'X-Request-Id': 'req-hdr-002' },
      ),
    ).toEqual({
      code: 'UNAUTHORIZED',
      message: '登录已过期',
      requestId: 'req-hdr-002',
    });
  });

  it('非 JSON 或字段缺失时回退为安全 HTTP_ERROR 且不泄露原始文本', () => {
    expect(
      parseApiErrorBody(500, 'SQL syntax error at line 1', { 'x-request-id': 'req-500' }),
    ).toEqual({
      code: 'HTTP_ERROR',
      message: '请求失败（HTTP 500）',
      requestId: 'req-500',
    });

    expect(parseApiErrorBody(400, { foo: 'bar' })).toEqual({
      code: 'HTTP_ERROR',
      message: '请求失败（HTTP 400）',
      requestId: undefined,
    });
  });
});

describe('apiRequest', () => {
  it('2xx JSON 正常返回数据，204 返回 undefined，并附带前缀与认证头', async () => {
    const request = vi.fn((options: {
      url: string;
      method: string;
      header: Record<string, string>;
      success: (res: { statusCode: number; data: unknown; header: Record<string, string> }) => void;
    }) => {
      options.success({
        statusCode: 200,
        data: { platform: 'MINIAPP', menuVersion: 3, items: [] },
        header: {},
      });
    });
    vi.stubGlobal('uni', { request });

    const data = await apiRequest<{ menuVersion: number }>('/me/menus?platform=MINIAPP', {
      baseUrl: 'https://api.example.com',
      accessToken: 'token-abc',
    });

    expect(data.menuVersion).toBe(3);
    expect(request).toHaveBeenCalledWith(
      expect.objectContaining({
        url: 'https://api.example.com/api/v1/me/menus?platform=MINIAPP',
        method: 'POST',
        header: expect.objectContaining({
          Accept: 'application/json',
          Authorization: 'Bearer token-abc',
        }),
      }),
    );

    request.mockImplementationOnce((options) => {
      options.success({ statusCode: 204, data: '', header: {} });
    });
    await expect(apiRequest<void>('/auth/logout', { method: 'POST' })).resolves.toBeUndefined();
  });

  it('HTTP 错误抛出 ApiError，网络失败抛出 NETWORK_ERROR', async () => {
    const request = vi.fn((options: {
      success: (res: { statusCode: number; data: unknown; header: Record<string, string> }) => void;
      fail: (err: { errMsg: string }) => void;
    }) => {
      options.success({
        statusCode: 403,
        data: { code: 'FORBIDDEN', message: '无权执行此操作', requestId: 'req-403' },
        header: {},
      });
    });
    vi.stubGlobal('uni', { request });

    await expect(apiRequest('/business/daily/approve', { method: 'POST' })).rejects.toMatchObject({
      name: 'ApiError',
      status: 403,
      code: 'FORBIDDEN',
      message: '无权执行此操作',
      requestId: 'req-403',
    });

    request.mockImplementationOnce((options) => {
      options.fail({ errMsg: 'request:fail timeout' });
    });

    const err = await apiRequest('/auth/me').catch((e: unknown) => e);
    expect(err).toBeInstanceOf(ApiError);
    expect(err).toMatchObject({
      status: 0,
      code: 'NETWORK_ERROR',
    });
  });
});
