import { defineStore } from 'pinia';
import { computed, ref } from 'vue';
import {
  ApiError,
  fetchCurrentUser,
  fetchMyPermissions,
  loginWithPassword,
  logoutSession,
} from '@/api/client';
import type { LoginResponseDto, UserProfileDto } from '@/api/types';

const STORAGE_KEYS = {
  accessToken: 'miniapp_access_token',
  refreshToken: 'miniapp_refresh_token',
  user: 'miniapp_user',
} as const;

function readStorage(key: string): unknown {
  try {
    return uni.getStorageSync(key);
  } catch {
    return null;
  }
}

function writeStorage(key: string, value: unknown): void {
  try {
    uni.setStorageSync(key, value);
  } catch {
    // 忽略受限运行环境的存储异常，会话仍保持在内存中
  }
}

function removeStorage(key: string): void {
  try {
    uni.removeStorageSync(key);
  } catch {
    // 忽略受限运行环境的清理异常
  }
}

function parseStoredUser(raw: unknown): UserProfileDto | null {
  if (!raw) {
    return null;
  }
  if (typeof raw === 'string') {
    try {
      const parsed = JSON.parse(raw) as unknown;
      if (parsed && typeof parsed === 'object' && !Array.isArray(parsed)) {
        return parsed as UserProfileDto;
      }
      return null;
    } catch {
      return null;
    }
  }
  if (typeof raw === 'object' && !Array.isArray(raw)) {
    return raw as UserProfileDto;
  }
  return null;
}

function formatErrorMessage(err: unknown, fallback: string): string {
  if (err instanceof ApiError) {
    return err.requestId ? `${err.message}（${err.code} / ${err.requestId}）` : `${err.message}（${err.code}）`;
  }
  return err instanceof Error ? err.message : fallback;
}

export const useAuthStore = defineStore('miniapp-auth', () => {
  const accessToken = ref<string | null>(null);
  const refreshToken = ref<string | null>(null);
  const user = ref<UserProfileDto | null>(null);
  const permissions = ref<string[]>([]);
  const permissionVersion = ref<number | null>(null);
  const loading = ref(false);
  const error = ref<string | null>(null);
  const initialized = ref(false);

  const isAuthenticated = computed(() => Boolean(accessToken.value));
  const displayName = computed(() => user.value?.realName || user.value?.username || '未登录');
  const roleNames = computed(() =>
    (user.value?.roles ?? []).map((role) => role.roleName || role.roleCode).filter(Boolean),
  );
  const roleCodes = computed(() =>
    (user.value?.roles ?? []).map((role) => role.roleCode).filter(Boolean),
  );
  const primaryRoleName = computed(() => roleNames.value[0] ?? '');
  const isReadOnlyAdmin = computed(() => roleCodes.value.includes('SUPER_ADMIN'));
  const canCreateDaily = computed(
    () => !isReadOnlyAdmin.value && permissions.value.includes('business:daily:create'),
  );
  const canUpdateDaily = computed(
    () => !isReadOnlyAdmin.value && permissions.value.includes('business:daily:update'),
  );
  const canSubmitDaily = computed(
    () => !isReadOnlyAdmin.value && permissions.value.includes('business:daily:submit'),
  );
  const canWithdrawDaily = computed(
    () => !isReadOnlyAdmin.value && permissions.value.includes('business:daily:withdraw'),
  );
  const canReviewDaily = computed(
    () =>
      !isReadOnlyAdmin.value &&
      (permissions.value.includes('business:daily:approve') ||
        permissions.value.includes('business:daily:reject')),
  );
  const canViewReports = computed(
    () =>
      isReadOnlyAdmin.value ||
      permissions.value.includes('business:report:daily') ||
      permissions.value.includes('business:report:monthly'),
  );
  const canViewRecords = computed(
    () =>
      isReadOnlyAdmin.value ||
      permissions.value.includes('business:daily:list') ||
      permissions.value.includes('business:daily:approve') ||
      canViewReports.value,
  );

  function hydrateFromStorage(): void {
    if (initialized.value) {
      return;
    }
    const storedAccess = readStorage(STORAGE_KEYS.accessToken);
    const storedRefresh = readStorage(STORAGE_KEYS.refreshToken);
    const storedUser = readStorage(STORAGE_KEYS.user);

    accessToken.value = typeof storedAccess === 'string' && storedAccess.length > 0 ? storedAccess : null;
    refreshToken.value = typeof storedRefresh === 'string' && storedRefresh.length > 0 ? storedRefresh : null;
    user.value = accessToken.value ? parseStoredUser(storedUser) : null;
    initialized.value = true;
  }

  function persistSession(session: LoginResponseDto): void {
    accessToken.value = session.accessToken;
    refreshToken.value = session.refreshToken;
    user.value = session.user;
    error.value = null;
    initialized.value = true;

    writeStorage(STORAGE_KEYS.accessToken, session.accessToken);
    writeStorage(STORAGE_KEYS.refreshToken, session.refreshToken);
    writeStorage(STORAGE_KEYS.user, JSON.stringify(session.user));
  }

  function clearSession(): void {
    accessToken.value = null;
    refreshToken.value = null;
    user.value = null;
    permissions.value = [];
    permissionVersion.value = null;
    error.value = null;
    initialized.value = true;

    removeStorage(STORAGE_KEYS.accessToken);
    removeStorage(STORAGE_KEYS.refreshToken);
    removeStorage(STORAGE_KEYS.user);
  }

  async function refreshProfile(): Promise<boolean> {
    hydrateFromStorage();
    const token = accessToken.value;
    if (!token) {
      return false;
    }

    try {
      const [profile, permResp] = await Promise.all([
        fetchCurrentUser({ accessToken: token }),
        fetchMyPermissions({ accessToken: token }),
      ]);
      user.value = profile;
      permissions.value = permResp.permissions ?? [];
      permissionVersion.value = permResp.permissionVersion ?? null;
      writeStorage(STORAGE_KEYS.user, JSON.stringify(profile));
      error.value = null;
      return true;
    } catch (err) {
      if (err instanceof ApiError && err.status === 401) {
        clearSession();
        error.value = '登录已过期，请重新登录';
        return false;
      }
      error.value = formatErrorMessage(err, '获取用户资料失败');
      return false;
    }
  }

  async function login(username: string, password: string): Promise<boolean> {
    const trimmedUser = username.trim();
    if (!trimmedUser || !password) {
      error.value = '请输入用户名和密码';
      return false;
    }

    loading.value = true;
    error.value = null;
    try {
      const session = await loginWithPassword({
        username: trimmedUser,
        password,
      });
      persistSession(session);
      await refreshProfile();
      return true;
    } catch (err) {
      error.value = formatErrorMessage(err, '登录失败，请检查账号或网络');
      return false;
    } finally {
      loading.value = false;
    }
  }

  async function logout(): Promise<void> {
    const token = accessToken.value;
    if (token) {
      try {
        await logoutSession({ accessToken: token });
      } catch {
        // 即使后端会话已过期或网络断开，也必须清理本地凭证确保可退出
      }
    }
    clearSession();
  }

  function hasPermission(code: string): boolean {
    return permissions.value.includes(code);
  }

  return {
    accessToken,
    refreshToken,
    user,
    permissions,
    permissionVersion,
    loading,
    error,
    initialized,
    isAuthenticated,
    displayName,
    roleNames,
    roleCodes,
    primaryRoleName,
    isReadOnlyAdmin,
    canCreateDaily,
    canUpdateDaily,
    canSubmitDaily,
    canWithdrawDaily,
    canReviewDaily,
    canViewReports,
    canViewRecords,
    hydrateFromStorage,
    persistSession,
    clearSession,
    refreshProfile,
    login,
    logout,
    hasPermission,
  };
});
