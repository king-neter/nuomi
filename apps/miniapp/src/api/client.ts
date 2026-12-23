import type { MenuTreeResponse } from '@/router/menuTypes';
import type {
  DashboardSummaryResponseDto,
  LoginRequestDto,
  LoginResponseDto,
  UserPermissionsResponseDto,
  UserProfileDto,
} from '@/api/types';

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

export type HttpMethod = 'GET' | 'POST' | 'PUT' | 'DELETE';

export interface ApiRequestOptions {
  method?: HttpMethod;
  data?: string | Record<string, unknown> | ArrayBuffer;
  header?: Record<string, string>;
  baseUrl?: string;
  accessToken?: string;
  timeout?: number;
}

function getHeaderCaseInsensitive(
  headers: Record<string, unknown> | undefined,
  name: string,
): string | undefined {
  if (!headers) {
    return undefined;
  }
  const target = name.toLowerCase();
  for (const [key, value] of Object.entries(headers)) {
    if (key.toLowerCase() === target && typeof value === 'string' && value.length > 0) {
      return value;
    }
  }
  return undefined;
}

function readConfiguredBaseUrl(): string {
  // 直接静态读取 import.meta.env.VITE_API_BASE_URL，避免 Vite 在 mp-weixin CJS 产物中注入 require("url")
  const raw = import.meta.env.VITE_API_BASE_URL;
  return typeof raw === 'string' ? raw.trim() : '';
}

function normalizeBaseUrl(baseUrl?: string): string {
  if (typeof baseUrl === 'string' && baseUrl.trim().length > 0) {
    return baseUrl.trim().replace(/\/+$/, '');
  }
  return readConfiguredBaseUrl().replace(/\/+$/, '');
}

/**
 * 统一构造 /api/v1 请求地址。
 * - 自动补齐 /api/v1 前缀并避免重复拼接；
 * - 若配置 baseUrl（如微信小程序合法域名），自动去除末尾斜杠后拼接。
 */
export function buildApiUrl(path: string, baseUrl?: string): string {
  const trimmed = path.trim();
  if (!trimmed) {
    throw new Error('API 请求路径不能为空');
  }
  const normalizedPath = trimmed.startsWith('/') ? trimmed : `/${trimmed}`;
  const prefixedPath =
    normalizedPath === API_PREFIX || normalizedPath.startsWith(`${API_PREFIX}/`) || normalizedPath.startsWith(`${API_PREFIX}?`)
      ? normalizedPath
      : `${API_PREFIX}${normalizedPath}`;

  const origin = normalizeBaseUrl(baseUrl);
  return origin ? `${origin}${prefixedPath}` : prefixedPath;
}

/**
 * 解析后端统一错误体 { code, message, requestId }。
 * 非 JSON 或结构不合法时回退到安全的 HTTP_ERROR，不暴露内部异常或原始响应文本。
 */
export function parseApiErrorBody(
  statusCode: number,
  data: unknown,
  header?: Record<string, unknown>,
): ApiErrorBody {
  const fallbackRequestId = getHeaderCaseInsensitive(header, 'x-request-id');
  const fallback: ApiErrorBody = {
    code: 'HTTP_ERROR',
    message: `请求失败（HTTP ${statusCode}）`,
    requestId: fallbackRequestId,
  };

  let candidate: unknown = data;
  if (typeof candidate === 'string') {
    try {
      candidate = JSON.parse(candidate) as unknown;
    } catch {
      return fallback;
    }
  }

  if (!candidate || typeof candidate !== 'object' || Array.isArray(candidate)) {
    return fallback;
  }

  const record = candidate as Record<string, unknown>;
  if (typeof record.code === 'string' && record.code.length > 0 && typeof record.message === 'string') {
    return {
      code: record.code,
      message: record.message,
      requestId: typeof record.requestId === 'string' && record.requestId.length > 0
        ? record.requestId
        : fallbackRequestId,
    };
  }

  return fallback;
}

let cachedMiniappDeviceInfo: string | null | undefined;

function buildMiniappDeviceInfoHeader(): string | null {
  if (cachedMiniappDeviceInfo !== undefined) {
    return cachedMiniappDeviceInfo;
  }
  try {
    if (typeof uni !== 'undefined' && typeof uni.getSystemInfoSync === 'function') {
      const sys = uni.getSystemInfoSync();
      const info = {
        brand: sys.brand ?? '',
        model: sys.model ?? '',
        system: sys.system ?? '',
        platform: sys.platform ?? '',
        uniPlatform: sys.uniPlatform ?? '',
        sdkVersion: sys.SDKVersion ?? '',
        appVersion: sys.appVersion ?? '',
        screen: sys.screenWidth && sys.screenHeight ? `${sys.screenWidth}x${sys.screenHeight}` : '',
      };
      cachedMiniappDeviceInfo = encodeURIComponent(JSON.stringify(info));
    } else {
      cachedMiniappDeviceInfo = null;
    }
  } catch {
    cachedMiniappDeviceInfo = null;
  }
  return cachedMiniappDeviceInfo;
}

/**
 * 基于 uni.request 的统一 /api/v1 请求封装。
 * 严禁在此处返回 mock 假数据冒充真实后端响应。
 */
export function apiRequest<T>(path: string, options: ApiRequestOptions = {}): Promise<T> {
  const headers: Record<string, string> = {
    Accept: 'application/json',
    'X-Client-Type': 'MINIAPP',
    ...options.header,
  };

  if (!getHeaderCaseInsensitive(headers, 'x-device-info')) {
    const deviceInfo = buildMiniappDeviceInfoHeader();
    if (deviceInfo) {
      headers['X-Device-Info'] = deviceInfo;
    }
  }

  if (options.data !== undefined && !getHeaderCaseInsensitive(headers, 'content-type')) {
    headers['Content-Type'] = 'application/json';
  }

  if (options.accessToken && !getHeaderCaseInsensitive(headers, 'authorization')) {
    headers.Authorization = `Bearer ${options.accessToken}`;
  }

  const url = buildApiUrl(path, options.baseUrl);
  const method = options.method ?? 'POST';

  return new Promise<T>((resolve, reject) => {
    uni.request({
      url,
      method,
      data: options.data,
      header: headers,
      timeout: options.timeout ?? 15000,
      success: (res) => {
        const statusCode = res.statusCode ?? 0;
        const responseHeaders =
          res.header && typeof res.header === 'object'
            ? (res.header as Record<string, unknown>)
            : undefined;

        if (statusCode < 200 || statusCode >= 300) {
          reject(new ApiError(statusCode, parseApiErrorBody(statusCode, res.data, responseHeaders)));
          return;
        }

        if (statusCode === 204) {
          resolve(undefined as T);
          return;
        }

        resolve(res.data as T);
      },
      fail: (err) => {
        reject(
          new ApiError(0, {
            code: 'NETWORK_ERROR',
            message: err?.errMsg ? `网络请求失败：${err.errMsg}` : '网络请求失败，请检查网络连接',
          }),
        );
      },
    });
  });
}

/**
 * 获取当前用户的小程序动态菜单（NBS V1.2 第 7.3 / 10.2 节）。
 */
export function fetchMiniappMenus(options: Omit<ApiRequestOptions, 'method' | 'data'> = {}): Promise<MenuTreeResponse> {
  return apiRequest<MenuTreeResponse>('/me/menus?platform=MINIAPP', {
    ...options,
    method: 'POST',
  });
}

/**
 * 账号密码登录。
 */
export function loginWithPassword(
  payload: LoginRequestDto,
  options: Omit<ApiRequestOptions, 'method' | 'data'> = {},
): Promise<LoginResponseDto> {
  return apiRequest<LoginResponseDto>('/auth/login', {
    ...options,
    method: 'POST',
    data: {
      username: payload.username,
      password: payload.password,
    },
  });
}

/**
 * 退出登录（吊销当前服务端会话）。
 */
export function logoutSession(options: Omit<ApiRequestOptions, 'method' | 'data'> = {}): Promise<void> {
  return apiRequest<void>('/auth/logout', {
    ...options,
    method: 'POST',
  });
}

/**
 * 获取当前登录用户信息。
 */
export function fetchCurrentUser(options: Omit<ApiRequestOptions, 'method' | 'data'> = {}): Promise<UserProfileDto> {
  return apiRequest<UserProfileDto>('/auth/me', {
    ...options,
    method: 'POST',
  });
}

/**
 * 获取当前登录用户权限编码列表。
 */
export function fetchMyPermissions(
  options: Omit<ApiRequestOptions, 'method' | 'data'> = {},
): Promise<UserPermissionsResponseDto> {
  return apiRequest<UserPermissionsResponseDto>('/auth/me/permissions', {
    ...options,
    method: 'POST',
  });
}

/**
 * 获取系统状态总览（真实后端统计与基础设施状态）。
 */
export function fetchDashboardSummary(
  options: Omit<ApiRequestOptions, 'method' | 'data'> = {},
): Promise<DashboardSummaryResponseDto> {
  return apiRequest<DashboardSummaryResponseDto>('/dashboard/summary', {
    ...options,
    method: 'POST',
  });
}
