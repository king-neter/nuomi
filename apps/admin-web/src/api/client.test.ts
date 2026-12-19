import { afterEach, describe, expect, it, vi } from 'vitest';
import { ApiError, apiRequest, buildApiUrl, configureApiAuth } from './client';

afterEach(() => {
  configureApiAuth(null);
  vi.restoreAllMocks();
});

describe('api client', () => {
  it('prefixes paths with /api/v1 once', () => {
    expect(buildApiUrl('/health')).toBe('/api/v1/health');
    expect(buildApiUrl('health')).toBe('/api/v1/health');
    expect(buildApiUrl('/api/v1/health')).toBe('/api/v1/health');
  });

  it('parses structured backend errors into ApiError', async () => {
    vi.spyOn(globalThis, 'fetch').mockResolvedValueOnce(
      new Response(
        JSON.stringify({
          code: 'FORBIDDEN',
          message: '无权执行此操作',
          requestId: 'req-123',
        }),
        {
          status: 403,
          headers: { 'Content-Type': 'application/json' },
        },
      ),
    );

    await expect(apiRequest('/business/dailies')).rejects.toMatchObject({
      name: 'ApiError',
      status: 403,
      code: 'FORBIDDEN',
      message: '无权执行此操作',
      requestId: 'req-123',
    });
  });

  it('falls back cleanly when error body is not JSON', async () => {
    vi.spyOn(globalThis, 'fetch').mockResolvedValueOnce(
      new Response('Bad Gateway', {
        status: 502,
        headers: { 'x-request-id': 'req-502' },
      }),
    );

    try {
      await apiRequest('/health');
      expect.unreachable('should have thrown ApiError');
    } catch (err) {
      expect(err).toBeInstanceOf(ApiError);
      const apiErr = err as ApiError;
      expect(apiErr.status).toBe(502);
      expect(apiErr.code).toBe('HTTP_ERROR');
      expect(apiErr.requestId).toBe('req-502');
    }
  });

  it('injects bearer token and retries once after 401 refresh', async () => {
    const refreshAccessToken = vi.fn().mockResolvedValue('token-new');
    const onAuthFailed = vi.fn();

    configureApiAuth({
      getAccessToken: () => 'token-old',
      refreshAccessToken,
      onAuthFailed,
    });

    const fetchSpy = vi
      .spyOn(globalThis, 'fetch')
      .mockResolvedValueOnce(
        new Response(
          JSON.stringify({ code: 'UNAUTHORIZED', message: '令牌已过期' }),
          { status: 401, headers: { 'Content-Type': 'application/json' } },
        ),
      )
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ id: 'u-1' }), {
          status: 200,
          headers: { 'Content-Type': 'application/json' },
        }),
      );

    const data = await apiRequest<{ id: string }>('/auth/me');
    expect(data).toEqual({ id: 'u-1' });
    expect(refreshAccessToken).toHaveBeenCalledTimes(1);
    expect(onAuthFailed).not.toHaveBeenCalled();

    const firstHeaders = new Headers(fetchSpy.mock.calls[0]?.[1]?.headers);
    const secondHeaders = new Headers(fetchSpy.mock.calls[1]?.[1]?.headers);
    expect(firstHeaders.get('Authorization')).toBe('Bearer token-old');
    expect(secondHeaders.get('Authorization')).toBe('Bearer token-new');
  });

  it('deduplicates concurrent refresh calls on parallel 401 responses', async () => {
    const refreshAccessToken = vi.fn(async () => {
      await Promise.resolve();
      return 'token-refreshed';
    });
    const onAuthFailed = vi.fn();

    configureApiAuth({
      getAccessToken: () => 'token-expired',
      refreshAccessToken,
      onAuthFailed,
    });

    vi.spyOn(globalThis, 'fetch').mockImplementation(async (_input, init) => {
      const headers = new Headers(init?.headers);
      if (headers.get('Authorization') === 'Bearer token-refreshed') {
        return new Response(JSON.stringify({ ok: true }), {
          status: 200,
          headers: { 'Content-Type': 'application/json' },
        });
      }
      return new Response(JSON.stringify({ code: 'UNAUTHORIZED', message: 'expired' }), {
        status: 401,
        headers: { 'Content-Type': 'application/json' },
      });
    });

    const [a, b] = await Promise.all([
      apiRequest<{ ok: boolean }>('/auth/me'),
      apiRequest<{ ok: boolean }>('/auth/me/permissions'),
    ]);

    expect(a.ok).toBe(true);
    expect(b.ok).toBe(true);
    expect(refreshAccessToken).toHaveBeenCalledTimes(1);
    expect(onAuthFailed).not.toHaveBeenCalled();
  });

  it('calls onAuthFailed when refresh returns null', async () => {
    const refreshAccessToken = vi.fn().mockResolvedValue(null);
    const onAuthFailed = vi.fn();

    configureApiAuth({
      getAccessToken: () => 'token-old',
      refreshAccessToken,
      onAuthFailed,
    });

    vi.spyOn(globalThis, 'fetch').mockResolvedValueOnce(
      new Response(JSON.stringify({ code: 'UNAUTHORIZED', message: '会话已失效' }), {
        status: 401,
        headers: { 'Content-Type': 'application/json' },
      }),
    );

    await expect(apiRequest('/users')).rejects.toMatchObject({
      name: 'ApiError',
      status: 401,
      code: 'UNAUTHORIZED',
    });
    expect(refreshAccessToken).toHaveBeenCalledTimes(1);
    expect(onAuthFailed).toHaveBeenCalledTimes(1);
  });

  it('skips auth header and refresh for login requests', async () => {
    const refreshAccessToken = vi.fn().mockResolvedValue('should-not-happen');
    const onAuthFailed = vi.fn();

    configureApiAuth({
      getAccessToken: () => 'token-old',
      refreshAccessToken,
      onAuthFailed,
    });

    const fetchSpy = vi.spyOn(globalThis, 'fetch').mockResolvedValueOnce(
      new Response(JSON.stringify({ code: 'UNAUTHORIZED', message: '账号或密码错误' }), {
        status: 401,
        headers: { 'Content-Type': 'application/json' },
      }),
    );

    await expect(
      apiRequest('/auth/login', {
        method: 'POST',
        body: JSON.stringify({ username: 'admin', password: 'wrong' }),
        skipAuth: true,
        skipAuthRefresh: true,
      }),
    ).rejects.toMatchObject({
      status: 401,
      message: '账号或密码错误',
    });

    const headers = new Headers(fetchSpy.mock.calls[0]?.[1]?.headers);
    expect(headers.get('Authorization')).toBeNull();
    expect(refreshAccessToken).not.toHaveBeenCalled();
    expect(onAuthFailed).not.toHaveBeenCalled();
  });
});
