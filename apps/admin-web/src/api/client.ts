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

export interface ApiRequestOptions extends RequestInit {
  /** 跳过自动注入 Authorization 请求头（如登录、刷新、健康检查） */
  skipAuth?: boolean;
  /** 跳过 401 自动 refresh 重试 */
  skipAuthRefresh?: boolean;
}

export interface ApiAuthHandlers {
  getAccessToken: () => string | null;
  refreshAccessToken: () => Promise<string | null>;
  onAuthFailed: () => void;
}

let authHandlers: ApiAuthHandlers | null = null;
let inFlightRefresh: Promise<string | null> | null = null;

export function configureApiAuth(handlers: ApiAuthHandlers | null): void {
  authHandlers = handlers;
  if (!handlers) {
    inFlightRefresh = null;
  }
}

export function buildApiUrl(path: string): string {
  if (path.startsWith(API_PREFIX)) {
    return path;
  }
  return `${API_PREFIX}${path.startsWith('/') ? path : `/${path}`}`;
}

function shouldAttemptRefresh(
  normalizedUrl: string,
  options: ApiRequestOptions,
  isRetry: boolean,
): boolean {
  if (isRetry || options.skipAuthRefresh || options.skipAuth || !authHandlers) {
    return false;
  }
  return (
    !normalizedUrl.startsWith(`${API_PREFIX}/auth/login`) &&
    !normalizedUrl.startsWith(`${API_PREFIX}/auth/refresh`)
  );
}

async function runSingleRefresh(handlers: ApiAuthHandlers): Promise<string | null> {
  if (!inFlightRefresh) {
    inFlightRefresh = Promise.resolve()
      .then(() => handlers.refreshAccessToken())
      .catch(() => null)
      .finally(() => {
        inFlightRefresh = null;
      });
  }
  return inFlightRefresh;
}

async function parseErrorResponse(response: Response): Promise<ApiError> {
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

  return new ApiError(response.status, errorBody);
}

function buildAdminDeviceInfoHeader(): string | null {
  if (typeof navigator === 'undefined') {
    return null;
  }
  try {
    const info = {
      platform: navigator.platform || '',
      language: navigator.language || '',
      screen:
        typeof window !== 'undefined' && window.screen
          ? `${window.screen.width}x${window.screen.height}`
          : '',
      vendor: navigator.vendor || '',
    };
    return encodeURIComponent(JSON.stringify(info));
  } catch {
    return null;
  }
}

async function executeRequest<T>(
  path: string,
  options: ApiRequestOptions,
  isRetry: boolean,
  overrideToken?: string,
): Promise<T> {
  const { skipAuth = false, skipAuthRefresh = false, ...init } = options;
  const normalizedUrl = buildApiUrl(path);
  const headers = new Headers(init.headers);

  if (!headers.has('Accept')) {
    headers.set('Accept', 'application/json');
  }
  if (!headers.has('X-Client-Type')) {
    headers.set('X-Client-Type', 'ADMIN_WEB');
  }
  if (!headers.has('X-Device-Info')) {
    const deviceInfo = buildAdminDeviceInfoHeader();
    if (deviceInfo) {
      headers.set('X-Device-Info', deviceInfo);
    }
  }
  if (init.body && !headers.has('Content-Type') && !(init.body instanceof FormData)) {
    headers.set('Content-Type', 'application/json');
  }

  if (!skipAuth) {
    const token = overrideToken ?? authHandlers?.getAccessToken() ?? null;
    if (token) {
      headers.set('Authorization', `Bearer ${token}`);
    }
  }

  const response = await fetch(normalizedUrl, {
    ...init,
    method: init.method ?? 'POST',
    headers,
    credentials: 'include',
  });

  if (response.status === 401 && shouldAttemptRefresh(normalizedUrl, { skipAuth, skipAuthRefresh }, isRetry)) {
    const handlers = authHandlers;
    if (handlers) {
      const nextToken = await runSingleRefresh(handlers);
      if (nextToken) {
        return executeRequest<T>(path, options, true, nextToken);
      }
      handlers.onAuthFailed();
    }
  }

  if (!response.ok) {
    throw await parseErrorResponse(response);
  }

  if (response.status === 204) {
    return undefined as T;
  }

  return (await response.json()) as T;
}

export async function apiRequest<T>(
  path: string,
  options: ApiRequestOptions = {},
): Promise<T> {
  return executeRequest<T>(path, options, false);
}

export interface ApiDownloadResult {
  blob: Blob;
  filename: string | null;
}

function parseContentDispositionFilename(header: string | null): string | null {
  if (!header) {
    return null;
  }
  const utf8Match = header.match(/filename\*\s*=\s*UTF-8''([^;]+)/i);
  if (utf8Match?.[1]) {
    try {
      return decodeURIComponent(utf8Match[1].trim().replace(/^"|"$/g, ''));
    } catch {
      return utf8Match[1].trim();
    }
  }
  const asciiMatch = header.match(/filename\s*=\s*(?:"([^"]+)"|([^;]+))/i);
  return (asciiMatch?.[1] ?? asciiMatch?.[2] ?? '').trim() || null;
}

async function executeDownload(
  path: string,
  options: ApiRequestOptions,
  isRetry: boolean,
  overrideToken?: string,
): Promise<ApiDownloadResult> {
  const { skipAuth = false, skipAuthRefresh = false, ...init } = options;
  const normalizedUrl = buildApiUrl(path);
  const headers = new Headers(init.headers);

  if (!headers.has('Accept')) {
    headers.set(
      'Accept',
      'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet, application/json',
    );
  }
  if (!headers.has('X-Client-Type')) {
    headers.set('X-Client-Type', 'ADMIN_WEB');
  }
  if (!headers.has('X-Device-Info')) {
    const deviceInfo = buildAdminDeviceInfoHeader();
    if (deviceInfo) {
      headers.set('X-Device-Info', deviceInfo);
    }
  }
  if (!skipAuth) {
    const token = overrideToken ?? authHandlers?.getAccessToken() ?? null;
    if (token) {
      headers.set('Authorization', `Bearer ${token}`);
    }
  }

  const response = await fetch(normalizedUrl, {
    ...init,
    method: init.method ?? 'POST',
    headers,
    credentials: 'include',
  });

  if (response.status === 401 && shouldAttemptRefresh(normalizedUrl, { skipAuth, skipAuthRefresh }, isRetry)) {
    const handlers = authHandlers;
    if (handlers) {
      const nextToken = await runSingleRefresh(handlers);
      if (nextToken) {
        return executeDownload(path, options, true, nextToken);
      }
      handlers.onAuthFailed();
    }
  }

  if (!response.ok) {
    throw await parseErrorResponse(response);
  }

  return {
    blob: await response.blob(),
    filename: parseContentDispositionFilename(response.headers.get('content-disposition')),
  };
}

export async function apiDownload(
  path: string,
  options: ApiRequestOptions = {},
): Promise<ApiDownloadResult> {
  return executeDownload(path, options, false);
}
