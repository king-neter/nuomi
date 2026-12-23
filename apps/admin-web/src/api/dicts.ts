import { apiRequest } from './client';

export interface DictTypeItem {
  id: string;
  dictCode: string;
  dictName: string;
  status: string;
  description: string | null;
  isSystem: boolean;
  itemCount: number;
  createdAt: string;
  updatedAt: string;
}

export interface DictTypeListResponse {
  items: DictTypeItem[];
}

export interface DictItem {
  id: string;
  dictTypeId: string;
  itemLabel: string;
  itemValue: string;
  sortOrder: number;
  tagColor: string | null;
  isDefault: boolean;
  status: string;
  remark: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface DictItemListResponse {
  items: DictItem[];
}

export interface DictDataResponse {
  dictCode: string;
  dictName: string;
  items: DictItem[];
}

export interface CreateDictTypeRequest {
  dictCode: string;
  dictName: string;
  status?: string;
  description?: string | null;
}

export interface UpdateDictTypeRequest {
  dictName?: string;
  status?: string;
  description?: string | null;
}

export interface CreateDictItemRequest {
  itemLabel: string;
  itemValue: string;
  sortOrder?: number;
  tagColor?: string | null;
  isDefault?: boolean;
  status?: string;
  remark?: string | null;
}

export interface UpdateDictItemRequest {
  itemLabel?: string;
  itemValue?: string;
  sortOrder?: number;
  tagColor?: string | null;
  isDefault?: boolean;
  status?: string;
  remark?: string | null;
}

export function fetchDictTypes(params: { keyword?: string; status?: string } = {}): Promise<DictTypeListResponse> {
  const query = new URLSearchParams();
  if (params.keyword?.trim()) {
    query.set('keyword', params.keyword.trim());
  }
  if (params.status) {
    query.set('status', params.status);
  }
  const suffix = query.toString() ? `?${query.toString()}` : '';
  return apiRequest<DictTypeListResponse>(`/dicts/types/list${suffix}`);
}

export function createDictType(payload: CreateDictTypeRequest): Promise<DictTypeItem> {
  return apiRequest<DictTypeItem>('/dicts/types/create', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function updateDictType(id: string, payload: UpdateDictTypeRequest): Promise<DictTypeItem> {
  return apiRequest<DictTypeItem>(`/dicts/types/${encodeURIComponent(id)}/update`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function deleteDictType(id: string): Promise<void> {
  return apiRequest<void>(`/dicts/types/${encodeURIComponent(id)}/delete`, {
    method: 'POST',
  });
}

export function fetchDictItems(typeId: string): Promise<DictItemListResponse> {
  return apiRequest<DictItemListResponse>(`/dicts/types/${encodeURIComponent(typeId)}/items/list`);
}

export function createDictItem(typeId: string, payload: CreateDictItemRequest): Promise<DictItem> {
  return apiRequest<DictItem>(`/dicts/types/${encodeURIComponent(typeId)}/items/create`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function updateDictItem(itemId: string, payload: UpdateDictItemRequest): Promise<DictItem> {
  return apiRequest<DictItem>(`/dicts/items/${encodeURIComponent(itemId)}/update`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function deleteDictItem(itemId: string): Promise<void> {
  return apiRequest<void>(`/dicts/items/${encodeURIComponent(itemId)}/delete`, {
    method: 'POST',
  });
}

export function fetchDictData(dictCode: string): Promise<DictDataResponse> {
  return apiRequest<DictDataResponse>(`/dicts/data/${encodeURIComponent(dictCode)}`);
}
