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
  return apiRequest<RoleListResponse>('/roles');
}

export function createRole(payload: CreateRoleRequest): Promise<RoleItem> {
  return apiRequest<RoleItem>('/roles', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function updateRole(id: string, payload: UpdateRoleRequest): Promise<RoleItem> {
  return apiRequest<RoleItem>(`/roles/${encodeURIComponent(id)}`, {
    method: 'PUT',
    body: JSON.stringify(payload),
  });
}

export function deleteRole(id: string): Promise<void> {
  return apiRequest<void>(`/roles/${encodeURIComponent(id)}`, {
    method: 'DELETE',
  });
}

export function fetchRolePermissions(id: string): Promise<RolePermissionsResponse> {
  return apiRequest<RolePermissionsResponse>(`/roles/${encodeURIComponent(id)}/permissions`);
}

export function updateRolePermissions(
  id: string,
  permissionCodes: string[],
): Promise<RolePermissionsResponse> {
  return apiRequest<RolePermissionsResponse>(`/roles/${encodeURIComponent(id)}/permissions`, {
    method: 'PUT',
    body: JSON.stringify({ permissionCodes }),
  });
}

export function fetchPermissions(): Promise<PermissionListResponse> {
  return apiRequest<PermissionListResponse>('/permissions');
}
