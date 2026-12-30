import { apiRequest, type ApiRequestOptions } from '@/api/client';

export type DailyRecordStatus =
  | 'DRAFT'
  | 'PENDING_REVIEW'
  | 'REJECTED'
  | 'APPROVED'
  | 'LOCKED';

export type DailySourceType =
  | 'MINI_PROGRAM'
  | 'ADMIN_WEB'
  | 'SYSTEM_CALCULATION';

export interface StoreDto {
  id: string;
  storeCode: string;
  storeName: string;
  seatCount: number;
  dailyOpenHours?: number;
  meterMultiplier?: string;
  electricityUnitPrice?: string;
  otaCommissionRate?: string;
  status: number | string;
}

export interface StoreListResponseDto {
  items: StoreDto[];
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
  electricityPerSeatDay?: string | null;
  electricityPerSeatHour: string | null;
}

export interface DailyReviewHistoryDto {
  id: string;
  action: string;
  reviewerId?: string | null;
  reviewerName?: string | null;
  reviewComment?: string | null;
  comment?: string | null;
  fromStatus?: string | null;
  toStatus?: string | null;
  createdAt: string;
}

export interface DailyRecordDto {
  id: string;
  storeId: string;
  storeName?: string | null;
  seatCount?: number | null;
  businessDate: string;
  status: DailyRecordStatus | string;
  version: number;
  sourceType: DailySourceType | string;
  remark?: string | null;
  input: DailyRawInputDto;
  calculated: DailyCalculatedDto;
  createdBy?: string | null;
  createdByName?: string | null;
  submittedBy?: string | null;
  submittedByName?: string | null;
  submittedAt?: string | null;
  approvedBy?: string | null;
  approvedByName?: string | null;
  approvedAt?: string | null;
  rejectedBy?: string | null;
  rejectedByName?: string | null;
  rejectedAt?: string | null;
  createdAt?: string | null;
  updatedAt?: string | null;
  reviews?: DailyReviewHistoryDto[];
}

export interface DailyListParams {
  month?: string;
  status?: string;
  storeId?: string;
  page?: number;
  pageSize?: number;
}

export interface DailyListResponseDto {
  items: DailyRecordDto[];
  total: number;
  page: number;
  pageSize: number;
}

export interface CreateDailyRequestDto {
  storeId: string;
  businessDate: string;
  sourceType: DailySourceType;
  remark?: string | null;
  input: DailyRawInputDto;
}

export interface UpdateDailyRequestDto {
  version: number;
  remark?: string | null;
  input: DailyRawInputDto;
}

export interface WorkflowActionRequestDto {
  version: number;
  comment?: string;
}

export interface RejectDailyRequestDto {
  version: number;
  comment: string;
}

export interface MonthlyTotalsDto {
  netFeeThirdParty?: string;
  netFeeCash?: string;
  netFeeOffline?: string;
  meituanAmount?: string;
  douyinAmount?: string;
  onlineGroupTotal?: string;
  netFeeTotal?: string;
  normalGoodsTotal?: string;
  goodsTotal?: string;
  totalRevenue?: string;
  cashShouldDeposit?: string;
  netFeeGrandTotal?: string;
  netFeeConsumption?: string;
  onlineCount?: number;
  onlineDuration?: string;
  drinkCups?: number;
  newMembers?: number;
  avgOrderRate?: string;
  avgDuration?: string;
  avgSpendPerPerson?: string;
  avgOccupancyRate?: string;
  avgRevenuePerSeat?: string;
  orderRate?: string;
  occupancyRate?: string;
  revenuePerSeat?: string;
}

export interface MonthlyReportDto {
  month: string;
  storeName: string;
  seatCount: number;
  approvedDays: number;
  pendingDays: number;
  draftOrRejectedDays: number;
  items: DailyRecordDto[];
  totals?: MonthlyTotalsDto | null;
}

export interface OverviewTrendItemDto {
  businessDate: string;
  totalRevenue?: string;
  netFeeTotal?: string;
  goodsTotal?: string;
  occupancyRate?: string;
  onlineCount?: number;
}

export interface BusinessOverviewDto {
  month: string;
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
  avgOrderRate: string;
  avgDuration: string;
  avgSpendPerPerson: string;
  avgOccupancyRate: string;
  avgRevenuePerSeat: string;
  trends?: OverviewTrendItemDto[];
  pendingReviews?: DailyRecordDto[];
}

type RequestOpts = Omit<ApiRequestOptions, 'method' | 'data'>;

function buildQuery(params: Record<string, string | number | undefined | null>): string {
  const parts: string[] = [];
  for (const [key, value] of Object.entries(params)) {
    if (value === undefined || value === null) {
      continue;
    }
    const text = String(value);
    if (text.length === 0) {
      continue;
    }
    parts.push(`${encodeURIComponent(key)}=${encodeURIComponent(text)}`);
  }
  return parts.length > 0 ? `?${parts.join('&')}` : '';
}

export function fetchStores(options: RequestOpts = {}): Promise<StoreListResponseDto> {
  return apiRequest<StoreListResponseDto>('/stores', {
    ...options,
    method: 'POST',
  });
}

export function fetchDailyList(
  params: DailyListParams = {},
  options: RequestOpts = {},
): Promise<DailyListResponseDto> {
  const query = buildQuery({
    month: params.month,
    status: params.status,
    storeId: params.storeId,
    page: params.page ?? 1,
    pageSize: params.pageSize ?? 31,
  });
  return apiRequest<DailyListResponseDto>(`/business/dailies/list${query}`, {
    ...options,
    method: 'POST',
  });
}

export function fetchDailyDetail(id: string, options: RequestOpts = {}): Promise<DailyRecordDto> {
  return apiRequest<DailyRecordDto>(`/business/dailies/${encodeURIComponent(id)}/detail`, {
    ...options,
    method: 'POST',
  });
}

export function createDailyRecord(
  payload: CreateDailyRequestDto,
  options: RequestOpts = {},
): Promise<DailyRecordDto> {
  return apiRequest<DailyRecordDto>('/business/dailies/create', {
    ...options,
    method: 'POST',
    data: payload as unknown as Record<string, unknown>,
  });
}

export function updateDailyRecord(
  id: string,
  payload: UpdateDailyRequestDto,
  options: RequestOpts = {},
): Promise<DailyRecordDto> {
  return apiRequest<DailyRecordDto>(`/business/dailies/${encodeURIComponent(id)}/update`, {
    ...options,
    method: 'POST',
    data: payload as unknown as Record<string, unknown>,
  });
}

export function submitDailyRecord(
  id: string,
  payload: WorkflowActionRequestDto,
  options: RequestOpts = {},
): Promise<DailyRecordDto> {
  return apiRequest<DailyRecordDto>(`/business/dailies/${encodeURIComponent(id)}/submit`, {
    ...options,
    method: 'POST',
    data: payload as unknown as Record<string, unknown>,
  });
}

export function withdrawDailyRecord(
  id: string,
  payload: WorkflowActionRequestDto,
  options: RequestOpts = {},
): Promise<DailyRecordDto> {
  return apiRequest<DailyRecordDto>(`/business/dailies/${encodeURIComponent(id)}/withdraw`, {
    ...options,
    method: 'POST',
    data: payload as unknown as Record<string, unknown>,
  });
}

export function approveDailyRecord(
  id: string,
  payload: WorkflowActionRequestDto,
  options: RequestOpts = {},
): Promise<DailyRecordDto> {
  return apiRequest<DailyRecordDto>(`/business/dailies/${encodeURIComponent(id)}/approve`, {
    ...options,
    method: 'POST',
    data: payload as unknown as Record<string, unknown>,
  });
}

export function rejectDailyRecord(
  id: string,
  payload: RejectDailyRequestDto,
  options: RequestOpts = {},
): Promise<DailyRecordDto> {
  return apiRequest<DailyRecordDto>(`/business/dailies/${encodeURIComponent(id)}/reject`, {
    ...options,
    method: 'POST',
    data: payload as unknown as Record<string, unknown>,
  });
}

export function fetchMonthlyReport(
  month: string,
  options: RequestOpts = {},
): Promise<MonthlyReportDto> {
  const query = buildQuery({ month });
  return apiRequest<MonthlyReportDto>(`/reports/monthly${query}`, {
    ...options,
    method: 'POST',
  });
}

export function fetchBusinessOverview(
  month: string,
  options: RequestOpts = {},
): Promise<BusinessOverviewDto> {
  const query = buildQuery({ month });
  return apiRequest<BusinessOverviewDto>(`/reports/overview${query}`, {
    ...options,
    method: 'POST',
  });
}
