import { apiRequest } from './client';
import type { AuditLogDto, PaginatedResponse } from './types';

export interface FetchAuditLogsParams {
  page?: number;
  pageSize?: number;
  action?: string;
  clientType?: string;
  actorUsername?: string;
  httpMethod?: string;
  requestPath?: string;
  responseStatus?: number;
}

export function fetchAuditLogs(
  params: FetchAuditLogsParams = {},
): Promise<PaginatedResponse<AuditLogDto>> {
  const query = new URLSearchParams();
  query.set('page', String(params.page ?? 1));
  query.set('pageSize', String(params.pageSize ?? 20));
  if (params.action?.trim()) {
    query.set('action', params.action.trim());
  }
  if (params.clientType?.trim()) {
    query.set('clientType', params.clientType.trim());
  }
  if (params.actorUsername?.trim()) {
    query.set('actorUsername', params.actorUsername.trim());
  }
  if (params.httpMethod?.trim()) {
    query.set('httpMethod', params.httpMethod.trim());
  }
  if (params.requestPath?.trim()) {
    query.set('requestPath', params.requestPath.trim());
  }
  if (typeof params.responseStatus === 'number' && Number.isFinite(params.responseStatus)) {
    query.set('responseStatus', String(params.responseStatus));
  }
  return apiRequest<PaginatedResponse<AuditLogDto>>(`/audit-logs?${query.toString()}`);
}
