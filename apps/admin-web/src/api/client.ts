export interface ApiErrorBody {
  code: string;
  message: string;
  requestId?: string;
}

export class ApiError extends Error {
  readonly status: number;
  readonly code: string;
  readonly requestId?: string;

  constructor(status: number, body: ApiErrorBody) {
    super(body.message);
    this.name = 'ApiError';
    this.status = status;
    this.code = body.code;
    this.requestId = body.requestId;
  }
}

export const API_PREFIX = '/api/v1';

export function buildApiUrl(path: string): string {
  if (path.startsWith(API_PREFIX)) {
    return path;
  }
  return `${API_PREFIX}${path.startsWith('/') ? path : `/${path}`}`;
}

export async function apiRequest<T>(
  path: string,
  init: RequestInit = {},
): Promise<T> {
  const headers = new Headers(init.headers);
  if (!headers.has('Accept')) {
    headers.set('Accept', 'application/json');
  }
  if (init.body && !headers.has('Content-Type') && !(init.body instanceof FormData)) {
    headers.set('Content-Type', 'application/json');
  }

  const response = await fetch(buildApiUrl(path), {
    ...init,
    headers,
    credentials: 'include',
  });

  if (!response.ok) {
    let errorBody: ApiErrorBody = {
      code: 'HTTP_ERROR',
      message: `请求失败（HTTP ${response.status}）`,
      requestId: response.headers.get('x-request-id') ?? undefined,
    };

    try {
      const parsed = (await response.json()) as Partial<ApiErrorBody>;
      if (parsed && typeof parsed.code === 'string' && typeof parsed.message === 'string') {
        errorBody = {
          code: parsed.code,
          message: parsed.message,
          requestId: parsed.requestId ?? errorBody.requestId,
        };
      }
    } catch {
      // 响应体不是 JSON 时保留 HTTP 状态与 requestId
    }

    throw new ApiError(response.status, errorBody);
  }

  if (response.status === 204) {
    return undefined as T;
  }

  return (await response.json()) as T;
}
