import { apiDownload, apiRequest, type ApiDownloadResult } from './client';
import type { PaginatedResponse } from './types';

export type DailyStatus =
  | 'DRAFT'
  | 'PENDING_REVIEW'
  | 'APPROVED'
  | 'REJECTED'
  | 'LOCKED'
  | string;

export type DailySourceType = 'ADMIN_WEB' | 'MINI_PROGRAM' | string;

export interface StoreItem {
  id: string;
  storeCode: string;
  storeName: string;
  seatCount: number;
  dailyOpenHours: number;
  meterMultiplier: string;
  electricityUnitPrice: string;
  otaCommissionRate: string;
  status: number | string;
}

export interface StoreListResponse {
  items: StoreItem[];
}

export interface DailyRawInputDto {
  netFeeThirdParty: string;
  netFeeCash: string;
  meituanAmount: string;
  douyinAmount: string;
  noodleSausageTissue: string;
  snacks: string;
  fridgeDrinks: string;
  homemadeGoods: string;
  friedRiceBowls: string;
  iceCream: string;
  errandCigaretteBetelnut: string;
  waterBarTea: string;
  goodsPrize: string;
  goodsVoucherDeduction: string;
  customPeripherals: string;
  voucherGiftAmount: string;
  thirdPartyTotal: string;
  bossReward: string;
  rechargeGift: string;
  netFeeConsumption: string;
  onlineCount: number;
  onlineDuration: string;
  drinkCups: number;
  newMembers: number;
  electricityUsage: string | null;
}

export interface DailyCalculatedDto {
  netFeeOffline: string;
  onlineGroupTotal: string;
  netFeeTotal: string;
  normalGoodsTotal: string;
  goodsTotal: string;
  totalRevenue: string;
  cashShouldDeposit: string;
  netFeeGrandTotal: string;
  orderRate: string;
  avgDuration: string;
  avgSpendPerPerson: string;
  occupancyRate: string;
  revenuePerSeat: string;
  electricityPerSeatDay: string | null;
  electricityPerSeatHour: string | null;
}

export interface DailyReviewDto {
  id: string;
  action: string;
  reviewerId: string;
  reviewerName: string | null;
  reviewComment: string | null;
  fromStatus: string | null;
  toStatus: string;
  createdAt: string;
}

export interface DailyRecordDto {
  id: string;
  storeId: string;
  storeName: string;
  seatCount: number;
  businessDate: string;
  status: DailyStatus;
  version: number;
  sourceType: DailySourceType;
  remark: string | null;
  createdBy: string;
  createdByName: string | null;
  submittedBy: string | null;
  submittedAt: string | null;
  approvedBy: string | null;
  approvedByName: string | null;
  approvedAt: string | null;
  input: DailyRawInputDto;
  calculated: DailyCalculatedDto;
  reviews: DailyReviewDto[];
  createdAt: string;
  updatedAt: string;
}

export interface FetchDailiesParams {
  month?: string;
  status?: string;
  storeId?: string;
  page?: number;
  pageSize?: number;
}

export interface CreateDailyRequest {
  storeId: string;
  businessDate: string;
  sourceType?: 'ADMIN_WEB' | 'MINI_PROGRAM';
  remark?: string;
  input: DailyRawInputDto;
}

export interface UpdateDailyRequest {
  version: number;
  remark?: string;
  input: DailyRawInputDto;
}

export interface DailyTransitionRequest {
  version: number;
  comment?: string;
}

export interface RejectDailyRequest {
  version: number;
  comment: string;
}

export interface CreateCorrectionRequest {
  reason: string;
  input: DailyRawInputDto;
}

export interface CorrectionResponse {
  id: string;
  dailyId: string;
  status: string;
  reason: string;
  createdAt: string;
}

export interface MonthlyTotalsDto {
  netFeeThirdParty: string;
  netFeeCash: string;
  netFeeOffline: string;
  meituanAmount: string;
  douyinAmount: string;
  onlineGroupTotal: string;
  netFeeTotal: string;
  noodleSausageTissue: string;
  snacks: string;
  fridgeDrinks: string;
  homemadeGoods: string;
  friedRiceBowls: string;
  iceCream: string;
  errandCigaretteBetelnut: string;
  waterBarTea: string;
  goodsPrize: string;
  goodsVoucherDeduction: string;
  customPeripherals: string;
  normalGoodsTotal: string;
  goodsTotal: string;
  totalRevenue: string;
  voucherGiftAmount: string;
  thirdPartyTotal: string;
  cashShouldDeposit: string;
  bossReward: string;
  rechargeGift: string;
  netFeeGrandTotal: string;
  netFeeConsumption: string;
  onlineCount: number;
  onlineDuration: string;
  drinkCups: number;
  newMembers: number;
  electricityUsage: string;
  electricityPerSeatDay: string;
  electricityPerSeatHour: string;
  orderRate: string;
  avgDuration: string;
  avgSpendPerPerson: string;
  avgOccupancyRate: string;
  avgRevenuePerSeat: string;
}

export interface MonthlyReportResponse {
  month: string;
  storeName: string;
  seatCount: number;
  approvedDays: number;
  pendingDays: number;
  draftOrRejectedDays: number;
  items: DailyRecordDto[];
  totals: MonthlyTotalsDto;
}

export interface OverviewTrendItem {
  businessDate: string;
  totalRevenue: string;
  netFeeTotal: string;
  goodsTotal: string;
  occupancyRate: string;
  onlineCount: number;
}

export interface OverviewReportResponse {
  month: string;
  storeId: string | null;
  storeName: string;
  seatCount: number;
  approvedDays: number;
  pendingDays: number;
  totalRevenue: string;
  netFeeTotal: string;
  goodsTotal: string;
  cashShouldDeposit: string;
  netFeeConsumption: string;
  onlineCount: number;
  onlineDuration: string;
  newMembers: number;
  electricityUsage: string;
  avgElectricityPerSeatDay: string;
  avgOrderRate: string;
  avgDuration: string;
  avgSpendPerPerson: string;
  avgOccupancyRate: string;
  avgRevenuePerSeat: string;
  trends: OverviewTrendItem[];
  pendingReviews: DailyRecordDto[];
}

export function fetchStores(): Promise<StoreListResponse> {
  return apiRequest<StoreListResponse>('/stores');
}

export function fetchDailies(
  params: FetchDailiesParams = {},
): Promise<PaginatedResponse<DailyRecordDto>> {
  const query = new URLSearchParams();
  if (params.month) {
    query.set('month', params.month);
  }
  if (params.status) {
    query.set('status', params.status);
  }
  if (params.storeId) {
    query.set('storeId', params.storeId);
  }
  query.set('page', String(params.page ?? 1));
  query.set('pageSize', String(params.pageSize ?? 31));
  return apiRequest<PaginatedResponse<DailyRecordDto>>(`/business/dailies/list?${query.toString()}`);
}

export function exportDailiesExcel(
  params: { month?: string; status?: string; storeId?: string } = {},
): Promise<ApiDownloadResult> {
  const query = new URLSearchParams();
  if (params.month) {
    query.set('month', params.month);
  }
  if (params.status) {
    query.set('status', params.status);
  }
  if (params.storeId) {
    query.set('storeId', params.storeId);
  }
  const suffix = query.toString() ? `?${query.toString()}` : '';
  return apiDownload(`/business/dailies/export${suffix}`, { method: 'POST' });
}

export function fetchDailyDetail(id: string): Promise<DailyRecordDto> {
  return apiRequest<DailyRecordDto>(`/business/dailies/${encodeURIComponent(id)}/detail`);
}

export function createDaily(payload: CreateDailyRequest): Promise<DailyRecordDto> {
  return apiRequest<DailyRecordDto>('/business/dailies/create', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function updateDaily(id: string, payload: UpdateDailyRequest): Promise<DailyRecordDto> {
  return apiRequest<DailyRecordDto>(`/business/dailies/${encodeURIComponent(id)}/update`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function submitDaily(
  id: string,
  payload: DailyTransitionRequest,
): Promise<DailyRecordDto> {
  return apiRequest<DailyRecordDto>(`/business/dailies/${encodeURIComponent(id)}/submit`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function withdrawDaily(
  id: string,
  payload: DailyTransitionRequest,
): Promise<DailyRecordDto> {
  return apiRequest<DailyRecordDto>(`/business/dailies/${encodeURIComponent(id)}/withdraw`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function approveDaily(
  id: string,
  payload: DailyTransitionRequest,
): Promise<DailyRecordDto> {
  return apiRequest<DailyRecordDto>(`/business/dailies/${encodeURIComponent(id)}/approve`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function rejectDaily(id: string, payload: RejectDailyRequest): Promise<DailyRecordDto> {
  return apiRequest<DailyRecordDto>(`/business/dailies/${encodeURIComponent(id)}/reject`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function createDailyCorrection(
  id: string,
  payload: CreateCorrectionRequest,
): Promise<CorrectionResponse> {
  return apiRequest<CorrectionResponse>(
    `/business/dailies/${encodeURIComponent(id)}/corrections`,
    {
      method: 'POST',
      body: JSON.stringify(payload),
    },
  );
}

export interface AdjustmentItemDto {
  id: string;
  dailyId: string;
  businessDate: string | null;
  requestedBy: string | null;
  requestedByName: string | null;
  approvedBy: string | null;
  approvedByName: string | null;
  reason: string;
  beforeData: Record<string, unknown>;
  afterData: Record<string, unknown>;
  status: string;
  createdAt: string;
  approvedAt: string | null;
}

export interface AdjustmentListResponse {
  items: AdjustmentItemDto[];
}

export function lockDaily(id: string, payload: DailyTransitionRequest): Promise<DailyRecordDto> {
  return apiRequest<DailyRecordDto>(`/business/dailies/${encodeURIComponent(id)}/lock`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function unlockDaily(
  id: string,
  payload: RejectDailyRequest,
): Promise<DailyRecordDto> {
  return apiRequest<DailyRecordDto>(`/business/dailies/${encodeURIComponent(id)}/unlock`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function fetchCorrections(status?: string): Promise<AdjustmentListResponse> {
  const query = new URLSearchParams();
  if (status) {
    query.set('status', status);
  }
  const suffix = query.toString() ? `?${query.toString()}` : '';
  return apiRequest<AdjustmentListResponse>(`/business/corrections${suffix}`);
}

export function approveCorrection(id: string): Promise<AdjustmentItemDto> {
  return apiRequest<AdjustmentItemDto>(
    `/business/corrections/${encodeURIComponent(id)}/approve`,
    { method: 'POST' },
  );
}

export function rejectCorrection(id: string, reason: string): Promise<AdjustmentItemDto> {
  return apiRequest<AdjustmentItemDto>(
    `/business/corrections/${encodeURIComponent(id)}/reject`,
    {
      method: 'POST',
      body: JSON.stringify({ reason }),
    },
  );
}

export function fetchMonthlyReport(month: string, storeId?: string): Promise<MonthlyReportResponse> {
  const query = new URLSearchParams({ month });
  if (storeId) {
    query.set('storeId', storeId);
  }
  return apiRequest<MonthlyReportResponse>(`/reports/monthly?${query.toString()}`);
}

export function fetchOverviewReport(month: string, storeId?: string): Promise<OverviewReportResponse> {
  const query = new URLSearchParams({ month });
  if (storeId) {
    query.set('storeId', storeId);
  }
  return apiRequest<OverviewReportResponse>(`/reports/overview?${query.toString()}`);
}
