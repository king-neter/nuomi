import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import {
  fetchMe,
  fetchMyMenus,
  fetchMyPermissions,
  login as loginApi,
  logout as logoutApi,
  refreshSessionToken,
} from '../api/auth';
import { ApiError, configureApiAuth } from '../api/client';
import type { UserProfile } from '../api/types';
import type { MenuItemDto } from '../router/menuTypes';
import { getErrorMessage } from '../utils/format';
import { AuthContext, type AuthContextValue, type AuthStatus } from './authContext';
import {
  clearStoredSession,
  readStoredSession,
  writeStoredSession,
  type StoredSession,
} from './sessionStorage';

interface AuthState {
  status: AuthStatus;
  user: UserProfile | null;
  permissions: string[];
  permissionVersion: number;
  menus: MenuItemDto[];
  menuVersion: number;
  sessionError: string | null;
}

const EMPTY_AUTH_STATE: AuthState = {
  status: 'unauthenticated',
  user: null,
  permissions: [],
  permissionVersion: 0,
  menus: [],
  menuVersion: 0,
  sessionError: null,
};

function isUnauthorizedError(err: unknown): boolean {
  return err instanceof ApiError && err.status === 401;
}

export function AuthProvider({ children }: { children: ReactNode }) {
  const sessionRef = useRef<StoredSession | null>(readStoredSession());
  const [state, setState] = useState<AuthState>(() =>
    sessionRef.current
      ? {
          ...EMPTY_AUTH_STATE,
          status: 'loading',
          user: sessionRef.current.user ?? null,
        }
      : EMPTY_AUTH_STATE,
  );

  const clearSessionState = useCallback(() => {
    sessionRef.current = null;
    clearStoredSession();
    setState(EMPTY_AUTH_STATE);
  }, []);

  const persistSession = useCallback((session: StoredSession) => {
    sessionRef.current = session;
    writeStoredSession(session);
  }, []);

  const loadAuthorizedContext = useCallback(async () => {
    const [me, perms, menuTree] = await Promise.all([
      fetchMe(),
      fetchMyPermissions(),
      fetchMyMenus('ADMIN'),
    ]);

    if (sessionRef.current) {
      persistSession({
        ...sessionRef.current,
        user: me,
      });
    }

    setState({
      status: 'authenticated',
      user: me,
      permissions: perms.permissions,
      permissionVersion: perms.permissionVersion,
      menus: menuTree.items,
      menuVersion: menuTree.menuVersion,
      sessionError: null,
    });
  }, [persistSession]);

  useEffect(() => {
    configureApiAuth({
      getAccessToken: () => sessionRef.current?.accessToken ?? readStoredSession()?.accessToken ?? null,
      refreshAccessToken: async () => {
        const current = sessionRef.current ?? readStoredSession();
        if (!current?.refreshToken) {
          return null;
        }
        try {
          const refreshed = await refreshSessionToken(current.refreshToken);
          const nextSession: StoredSession = {
            accessToken: refreshed.accessToken,
            refreshToken: refreshed.refreshToken,
            tokenType: refreshed.tokenType,
            expiresIn: refreshed.expiresIn,
            user: refreshed.user,
          };
          persistSession(nextSession);
          setState((prev) => ({
            ...prev,
            user: refreshed.user,
          }));
          return nextSession.accessToken;
        } catch {
          return null;
        }
      },
      onAuthFailed: () => {
        clearSessionState();
      },
    });

    return () => {
      configureApiAuth(null);
    };
  }, [clearSessionState, persistSession]);

  const bootstrapSession = useCallback(async () => {
    const stored = sessionRef.current ?? readStoredSession();
    if (!stored) {
      clearSessionState();
      return;
    }
    sessionRef.current = stored;
    setState((prev) => ({
      ...prev,
      status: 'loading',
      sessionError: null,
    }));

    try {
      await loadAuthorizedContext();
    } catch (err) {
      if (isUnauthorizedError(err)) {
        clearSessionState();
        return;
      }
      setState((prev) => ({
        ...prev,
        status: 'error',
        sessionError: getErrorMessage(err, '加载用户信息与权限失败，请检查后端服务后重试'),
      }));
    }
  }, [clearSessionState, loadAuthorizedContext]);

  useEffect(() => {
    if (!sessionRef.current) {
      return;
    }
    let cancelled = false;
    (async () => {
      try {
        const [me, perms, menuTree] = await Promise.all([
          fetchMe(),
          fetchMyPermissions(),
          fetchMyMenus('ADMIN'),
        ]);
        if (cancelled) {
          return;
        }
        if (sessionRef.current) {
          persistSession({
            ...sessionRef.current,
            user: me,
          });
        }
        setState({
          status: 'authenticated',
          user: me,
          permissions: perms.permissions,
          permissionVersion: perms.permissionVersion,
          menus: menuTree.items,
          menuVersion: menuTree.menuVersion,
          sessionError: null,
        });
      } catch (err) {
        if (cancelled) {
          return;
        }
        if (isUnauthorizedError(err)) {
          clearSessionState();
          return;
        }
        setState((prev) => ({
          ...prev,
          status: 'error',
          sessionError: getErrorMessage(err, '加载用户信息与权限失败，请检查后端服务后重试'),
        }));
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [clearSessionState, persistSession]);

  const login = useCallback(
    async (username: string, password: string) => {
      const tokenResp = await loginApi({ username: username.trim(), password });
      persistSession({
        accessToken: tokenResp.accessToken,
        refreshToken: tokenResp.refreshToken,
        tokenType: tokenResp.tokenType,
        expiresIn: tokenResp.expiresIn,
        user: tokenResp.user,
      });

      setState((prev) => ({
        ...prev,
        status: 'loading',
        user: tokenResp.user,
        sessionError: null,
      }));

      try {
        await loadAuthorizedContext();
      } catch (err) {
        if (isUnauthorizedError(err)) {
          clearSessionState();
        } else {
          setState((prev) => ({
            ...prev,
            status: 'error',
            sessionError: getErrorMessage(err, '登录成功，但拉取权限或菜单失败'),
          }));
        }
        throw err;
      }
    },
    [clearSessionState, loadAuthorizedContext, persistSession],
  );

  const logout = useCallback(async () => {
    const currentRefreshToken = sessionRef.current?.refreshToken ?? readStoredSession()?.refreshToken;
    try {
      await logoutApi(currentRefreshToken);
    } catch {
      // 后端注销失败时仍清理本地会话，确保用户可安全退出
    } finally {
      clearSessionState();
    }
  }, [clearSessionState]);

  const refreshMenus = useCallback(async () => {
    const menuTree = await fetchMyMenus('ADMIN');
    setState((prev) => ({
      ...prev,
      menus: menuTree.items,
      menuVersion: menuTree.menuVersion,
    }));
  }, []);

  const refreshAuthz = useCallback(async () => {
    const [perms, menuTree] = await Promise.all([
      fetchMyPermissions(),
      fetchMyMenus('ADMIN'),
    ]);
    setState((prev) => ({
      ...prev,
      permissions: perms.permissions,
      permissionVersion: perms.permissionVersion,
      menus: menuTree.items,
      menuVersion: menuTree.menuVersion,
    }));
  }, []);

  const permissionSet = useMemo(() => new Set(state.permissions), [state.permissions]);

  const hasPermission = useCallback(
    (permissionCode?: string | null) => {
      if (!permissionCode) {
        return true;
      }
      return permissionSet.has(permissionCode);
    },
    [permissionSet],
  );

  const value = useMemo<AuthContextValue>(
    () => ({
      status: state.status,
      user: state.user,
      permissions: state.permissions,
      permissionVersion: state.permissionVersion,
      menus: state.menus,
      menuVersion: state.menuVersion,
      sessionError: state.sessionError,
      login,
      logout,
      retryBootstrap: bootstrapSession,
      refreshMenus,
      refreshAuthz,
      hasPermission,
    }),
    [
      state,
      login,
      logout,
      bootstrapSession,
      refreshMenus,
      refreshAuthz,
      hasPermission,
    ],
  );

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>;
}
