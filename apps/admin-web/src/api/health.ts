import { apiRequest } from './client';

export interface HealthResponse {
  status: string;
  service: string;
  version: string;
  timestamp: string;
}

export function fetchHealth(): Promise<HealthResponse> {
  return apiRequest<HealthResponse>('/health');
}
