import { apiRequest } from './client';

export interface HealthResponse {
  status: string;
  service: string;
  version: string;
  timestamp: string;
  database?: string;
  redis?: string;
}

export function fetchHealth(): Promise<HealthResponse> {
  return apiRequest<HealthResponse>('/health', {
    skipAuth: true,
    skipAuthRefresh: true,
  });
}
