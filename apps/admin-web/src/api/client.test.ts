import { afterEach, describe, expect, it, vi } from 'vitest';
import { ApiError, apiRequest, buildApiUrl } from './client';

afterEach(() => {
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
});
