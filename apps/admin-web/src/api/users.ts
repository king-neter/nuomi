import { apiRequest } from './client';
import type {
  CreateUserRequest,
  PaginatedResponse,
  UpdateUserRequest,
  UserItem,
} from './types';

export interface FetchUsersParams {
  page?: number;
  pageSize?: number;
  keyword?: string;
}

export function fetchUsers(params: FetchUsersParams = {}): Promise<PaginatedResponse<UserItem>> {
  const query = new URLSearchParams();
  query.set('page', String(params.page ?? 1));
  query.set('pageSize', String(params.pageSize ?? 20));
  if (params.keyword && params.keyword.trim().length > 0) {
    query.set('keyword', params.keyword.trim());
  }
  return apiRequest<PaginatedResponse<UserItem>>(`/users/list?${query.toString()}`);
}

export function createUser(payload: CreateUserRequest): Promise<UserItem> {
  return apiRequest<UserItem>('/users/create', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function updateUser(id: string, payload: UpdateUserRequest): Promise<UserItem> {
  return apiRequest<UserItem>(`/users/${encodeURIComponent(id)}/update`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function updateUserStatus(id: string, status: 'ACTIVE' | 'DISABLED'): Promise<UserItem> {
  return apiRequest<UserItem>(`/users/${encodeURIComponent(id)}/status`, {
    method: 'POST',
    body: JSON.stringify({ status }),
  });
}

export function assignUserRoles(id: string, roleIds: string[]): Promise<UserItem> {
  return apiRequest<UserItem>(`/users/${encodeURIComponent(id)}/roles`, {
    method: 'POST',
    body: JSON.stringify({ roleIds }),
  });
}
