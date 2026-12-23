import type { MenuPlatform } from '../router/menuTypes';
import { apiRequest } from './client';
import type {
  CreateMenuRequest,
  MenuManageItem,
  MenuManageListResponse,
  SortMenuItem,
  SortMenusResponse,
  UpdateMenuRequest,
  UpdateMenuStatusRequest,
} from './types';

export function fetchManageMenus(platform: MenuPlatform): Promise<MenuManageListResponse> {
  return apiRequest<MenuManageListResponse>(`/menus/list?platform=${encodeURIComponent(platform)}`);
}

export function createMenu(payload: CreateMenuRequest): Promise<MenuManageItem> {
  return apiRequest<MenuManageItem>('/menus/create', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function updateMenu(id: string, payload: UpdateMenuRequest): Promise<MenuManageItem> {
  return apiRequest<MenuManageItem>(`/menus/${encodeURIComponent(id)}/update`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function updateMenuStatus(
  id: string,
  payload: UpdateMenuStatusRequest,
): Promise<MenuManageItem> {
  return apiRequest<MenuManageItem>(`/menus/${encodeURIComponent(id)}/status`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function sortMenus(items: SortMenuItem[]): Promise<SortMenusResponse> {
  return apiRequest<SortMenusResponse>('/menus/sort', {
    method: 'POST',
    body: JSON.stringify({ items }),
  });
}

export function deleteMenu(id: string): Promise<void> {
  return apiRequest<void>(`/menus/${encodeURIComponent(id)}/delete`, {
    method: 'POST',
  });
}
