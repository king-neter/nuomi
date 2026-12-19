import type { UserProfile } from '../api/types';

export const SESSION_STORAGE_KEY = 'nbs.admin.session';

export interface StoredSession {
  accessToken: string;
  refreshToken: string;
  tokenType: string;
  expiresIn: number;
  user?: UserProfile;
}

export function readStoredSession(): StoredSession | null {
  try {
    const raw = window.localStorage.getItem(SESSION_STORAGE_KEY);
    if (!raw) {
      return null;
    }
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== 'object') {
      return null;
    }
    const record = parsed as Record<string, unknown>;
    if (
      typeof record.accessToken !== 'string' ||
      !record.accessToken ||
      typeof record.refreshToken !== 'string' ||
      !record.refreshToken
    ) {
      return null;
    }
    return {
      accessToken: record.accessToken,
      refreshToken: record.refreshToken,
      tokenType: typeof record.tokenType === 'string' ? record.tokenType : 'Bearer',
      expiresIn: typeof record.expiresIn === 'number' ? record.expiresIn : 0,
      user: record.user && typeof record.user === 'object' ? (record.user as UserProfile) : undefined,
    };
  } catch {
    return null;
  }
}

export function writeStoredSession(session: StoredSession): void {
  try {
    window.localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify(session));
  } catch {
    // localStorage 不可用时忽略持久化错误
  }
}

export function clearStoredSession(): void {
  try {
    window.localStorage.removeItem(SESSION_STORAGE_KEY);
  } catch {
    // localStorage 不可用时忽略
  }
}
