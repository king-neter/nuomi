import type { MenuPlatform, MenuTreeResponse } from '../router/menuTypes';
import { apiRequest } from './client';
import type {
  AuthTokenResponse,
  LoginRequest,
  MyPermissionsResponse,
  UserProfile,
} from './types';

export function login(payload: LoginRequest): Promise<AuthTokenResponse> {
  return apiRequest<AuthTokenResponse>('/auth/login', {
    method: 'POST',
    body: JSON.stringify(payload),
    skipAuth: true,
    skipAuthRefresh: true,
  });
}

export function refreshSessionToken(refreshToken: string): Promise<AuthTokenResponse> {
  return apiRequest<AuthTokenResponse>('/auth/refresh', {
    method: 'POST',
    body: JSON.stringify({ refreshToken }),
    skipAuth: true,
    skipAuthRefresh: true,
  });
}

export function logout(refreshToken?: string | null): Promise<void> {
  return apiRequest<void>('/auth/logout', {
    method: 'POST',
    body: JSON.stringify(refreshToken ? { refreshToken } : {}),
    skipAuthRefresh: true,
  });
}

export function fetchMe(): Promise<UserProfile> {
  return apiRequest<UserProfile>('/auth/me');
}

export function fetchMyPermissions(): Promise<MyPermissionsResponse> {
  return apiRequest<MyPermissionsResponse>('/auth/me/permissions');
}

export function fetchMyMenus(platform: MenuPlatform = 'ADMIN'): Promise<MenuTreeResponse> {
  return apiRequest<MenuTreeResponse>(`/me/menus?platform=${encodeURIComponent(platform)}`);
}
