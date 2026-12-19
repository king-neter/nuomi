import { apiRequest } from './client';
import type { DashboardSummaryResponse } from './types';

export function fetchDashboardSummary(): Promise<DashboardSummaryResponse> {
  return apiRequest<DashboardSummaryResponse>('/dashboard/summary');
}
