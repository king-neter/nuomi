import { ApiError } from '../api/client';

export function formatDateTime(value?: string | null): string {
  if (!value) {
    return '-';
  }
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    return value;
  }
  return new Intl.DateTimeFormat('zh-CN', {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    hour12: false,
  }).format(date);
}

export function formatJson(value: unknown): string {
  if (value === null || value === undefined) {
    return 'null';
  }
  if (typeof value === 'string') {
    const trimmed = value.trim();
    if (!trimmed) {
      return '""';
    }
    try {
      const parsed: unknown = JSON.parse(trimmed);
      return JSON.stringify(parsed, null, 2);
    } catch {
      return value;
    }
  }
  try {
    return JSON.stringify(value, null, 2);
  } catch {
    return String(value);
  }
}

export function getErrorMessage(err: unknown, fallback = '操作失败，请稍后重试'): string {
  if (err instanceof ApiError) {
    return err.message || fallback;
  }
  if (err instanceof Error && err.message) {
    return err.message;
  }
  return fallback;
}

export function getSafeRedirectPath(state: unknown): string {
  if (
    state &&
    typeof state === 'object' &&
    'from' in state &&
    state.from &&
    typeof state.from === 'object' &&
    'pathname' in state.from &&
    typeof state.from.pathname === 'string'
  ) {
    const candidate = state.from.pathname;
    if (
      candidate.startsWith('/') &&
      !candidate.startsWith('//') &&
      candidate !== '/login' &&
      candidate !== '/403'
    ) {
      return candidate;
    }
  }
  return '/';
}

const DATA_SCOPE_LABELS: Record<string, string> = {
  ALL: '全部数据',
  STORE: '所属门店',
  SELF: '仅本人',
  CUSTOM: '自定义',
};

export function formatScopeType(scopeType: string): string {
  return DATA_SCOPE_LABELS[scopeType] ?? scopeType;
}
