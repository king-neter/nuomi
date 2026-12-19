import { createContext, useContext } from 'react';
import type { UserProfile } from '../api/types';
import type { MenuItemDto } from '../router/menuTypes';

export type AuthStatus = 'loading' | 'authenticated' | 'unauthenticated' | 'error';

export interface AuthContextValue {
  status: AuthStatus;
  user: UserProfile | null;
  permissions: string[];
  permissionVersion: number;
  menus: MenuItemDto[];
  menuVersion: number;
  sessionError: string | null;
  login: (username: string, password: string) => Promise<void>;
  logout: () => Promise<void>;
  retryBootstrap: () => Promise<void>;
  refreshMenus: () => Promise<void>;
  refreshAuthz: () => Promise<void>;
  hasPermission: (permissionCode?: string | null) => boolean;
}

export const AuthContext = createContext<AuthContextValue | null>(null);

export function useAuth(): AuthContextValue {
  const ctx = useContext(AuthContext);
  if (!ctx) {
    throw new Error('useAuth 必须在 AuthProvider 内使用');
  }
  return ctx;
}
