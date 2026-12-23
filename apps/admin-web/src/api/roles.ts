import { apiRequest } from './client';
import type {
  CreateRoleRequest,
  PermissionItem,
  RoleItem,
  RolePermissionsResponse,
  UpdateRoleRequest,
} from './types';

export interface RoleListResponse {
  items: RoleItem[];
}

export interface PermissionListResponse {
  items: PermissionItem[];
}

export function fetchRoles(): Promise<RoleListResponse> {
  return apiRequest<RoleListResponse>('/roles/list');
}

export function createRole(payload: CreateRoleRequest): Promise<RoleItem> {
  return apiRequest<RoleItem>('/roles/create', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function updateRole(id: string, payload: UpdateRoleRequest): Promise<RoleItem> {
  return apiRequest<RoleItem>(`/roles/${encodeURIComponent(id)}/update`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function deleteRole(id: string): Promise<void> {
  return apiRequest<void>(`/roles/${encodeURIComponent(id)}/delete`, {
    method: 'POST',
  });
}

export function fetchRolePermissions(id: string): Promise<RolePermissionsResponse> {
  return apiRequest<RolePermissionsResponse>(`/roles/${encodeURIComponent(id)}/permissions/get`);
}

export function updateRolePermissions(
  id: string,
  permissionCodes: string[],
): Promise<RolePermissionsResponse> {
  return apiRequest<RolePermissionsResponse>(`/roles/${encodeURIComponent(id)}/permissions/set`, {
    method: 'POST',
    body: JSON.stringify({ permissionCodes }),
  });
}

export interface RoleUserBrief {
  id: string;
  username: string;
  realName: string | null;
  status: string;
}

export interface RoleDataScopeItem {
  resourceCode: string;
  scopeType: string;
}

export interface RoleDataScopesResponse {
  roleId: string;
  dataScopes: RoleDataScopeItem[];
}

export interface RoleMenusResponse {
  roleId: string;
  menuIds: string[];
}

export interface CopyRoleRequest {
  roleCode: string;
  roleName: string;
  description?: string | null;
}

export function fetchPermissions(): Promise<PermissionListResponse> {
  return apiRequest<PermissionListResponse>('/permissions');
}

export function copyRole(id: string, payload: CopyRoleRequest): Promise<RoleItem> {
  return apiRequest<RoleItem>(`/roles/${encodeURIComponent(id)}/copy`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function fetchRoleUsers(id: string): Promise<RoleUserBrief[]> {
  return apiRequest<RoleUserBrief[]>(`/roles/${encodeURIComponent(id)}/users`);
}

export function fetchRoleDataScopes(id: string): Promise<RoleDataScopesResponse> {
  return apiRequest<RoleDataScopesResponse>(`/roles/${encodeURIComponent(id)}/data-scopes/get`);
}

export function updateRoleDataScopes(
  id: string,
  scopes: RoleDataScopeItem[],
): Promise<RoleDataScopesResponse> {
  return apiRequest<RoleDataScopesResponse>(`/roles/${encodeURIComponent(id)}/data-scopes/set`, {
    method: 'POST',
    body: JSON.stringify({ scopes }),
  });
}

export function fetchRoleMenus(id: string): Promise<RoleMenusResponse> {
  return apiRequest<RoleMenusResponse>(`/roles/${encodeURIComponent(id)}/menus/get`);
}

export function updateRoleMenus(id: string, menuIds: string[]): Promise<RoleMenusResponse> {
  return apiRequest<RoleMenusResponse>(`/roles/${encodeURIComponent(id)}/menus/set`, {
    method: 'POST',
    body: JSON.stringify({ menuIds }),
  });
}
