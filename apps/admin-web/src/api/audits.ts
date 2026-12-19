import { apiRequest } from './client';
import type { AuditLogDto, PaginatedResponse } from './types';

export interface FetchAuditLogsParams {
  page?: number;
  pageSize?: number;
}

export function fetchAuditLogs(
  params: FetchAuditLogsParams = {},
): Promise<PaginatedResponse<AuditLogDto>> {
  const query = new URLSearchParams();
  query.set('page', String(params.page ?? 1));
  query.set('pageSize', String(params.pageSize ?? 20));
  return apiRequest<PaginatedResponse<AuditLogDto>>(`/audit-logs?${query.toString()}`);
}
