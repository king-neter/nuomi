import { apiDownloadFile, apiRequest } from './client';

export interface ImportBatchDto {
  id: string;
  fileName: string;
  fileHash: string;
  importType: string;
  importMode: string;
  sourceSystem: string;
  storeId: string;
  dateFrom: string | null;
  dateTo: string | null;
  importedBy: string | null;
  totalRows: number;
  validRows: number;
  errorRows: number;
  conflictRows: number;
  status: string;
  duplicateHashWarning: boolean;
  createdAt: string;
  updatedAt: string;
  confirmedAt: string | null;
}

export interface ImportBatchListResponse {
  items: ImportBatchDto[];
  total: number;
  page: number;
  pageSize: number;
}

export interface ImportCellError {
  column?: string;
  field?: string;
  code?: string;
  message: string;
}

export interface ImportFieldConflict {
  field: string;
  label?: string;
  existingValue: string | null;
  importValue: string | null;
}

export interface ImportConflictData {
  existingDailyId: string;
  existingStatus: string;
  existingVersion: number;
  immutable: boolean;
  fields: ImportFieldConflict[];
}

export interface ImportRowDto {
  id: string;
  batchId: string;
  sheetName: string;
  rowNumber: number;
  businessDate: string | null;
  rawData: Record<string, unknown>;
  normalizedData: Record<string, unknown> | null;
  validationErrors: ImportCellError[];
  conflictData: ImportConflictData | null;
  targetDailyId: string | null;
  status: string;
}

export interface ImportBatchDetailResponse {
  batch: ImportBatchDto;
  duplicateBatchIds: string[];
  rows: ImportRowDto[];
}

export type ConflictResolutionAction = 'KEEP_EXISTING' | 'USE_IMPORT' | 'SKIP';

export interface RowResolutionPayload {
  rowId: string;
  action: ConflictResolutionAction;
  reason?: string;
}

export interface ConfirmBatchRequest {
  mode?: 'INSERT_ONLY' | 'UPDATE_NON_CONFLICT' | 'RECONCILE_ONLY';
  resolutions: RowResolutionPayload[];
}

export interface ConfirmBatchResponse {
  batch: ImportBatchDto;
  insertedCount: number;
  updatedCount: number;
  skippedCount: number;
  reconciledCount: number;
}

export interface UploadImportParams {
  file: File;
  storeId: string;
  importMode?: 'INSERT_ONLY' | 'UPDATE_NON_CONFLICT' | 'RECONCILE_ONLY';
}

export function fetchImportBatches(page = 1, pageSize = 20): Promise<ImportBatchListResponse> {
  const query = new URLSearchParams({
    page: String(page),
    pageSize: String(pageSize),
  });
  return apiRequest<ImportBatchListResponse>(`/imports?${query.toString()}`);
}

export function fetchImportDetail(id: string): Promise<ImportBatchDetailResponse> {
  return apiRequest<ImportBatchDetailResponse>(`/imports/${encodeURIComponent(id)}`);
}

export function uploadImportFile(params: UploadImportParams): Promise<ImportBatchDetailResponse> {
  const formData = new FormData();
  formData.append('file', params.file);
  formData.append('storeId', params.storeId);
  formData.append('importType', 'DAILY_REPORT');
  formData.append('importMode', params.importMode ?? 'INSERT_ONLY');
  formData.append('sourceSystem', 'LEHUO_EXCEL');
  return apiRequest<ImportBatchDetailResponse>('/imports', {
    method: 'POST',
    body: formData,
  });
}

export function validateImportBatch(id: string): Promise<ImportBatchDetailResponse> {
  return apiRequest<ImportBatchDetailResponse>(`/imports/${encodeURIComponent(id)}/validate`, {
    method: 'POST',
  });
}

export function confirmImportBatch(
  id: string,
  payload: ConfirmBatchRequest,
): Promise<ConfirmBatchResponse> {
  return apiRequest<ConfirmBatchResponse>(`/imports/${encodeURIComponent(id)}/confirm`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function cancelImportBatch(id: string): Promise<ImportBatchDto> {
  return apiRequest<ImportBatchDto>(`/imports/${encodeURIComponent(id)}/cancel`, {
    method: 'POST',
  });
}

export function downloadImportTemplate(): Promise<string> {
  return apiDownloadFile('/exports/template', 'NBS_daily_import_template.xlsx');
}

export function downloadDailyExport(month: string): Promise<string> {
  const query = new URLSearchParams({ month });
  return apiDownloadFile(`/exports/daily?${query.toString()}`, `NBS_daily_${month}.xlsx`);
}

export function downloadMonthlyExport(month: string): Promise<string> {
  const query = new URLSearchParams({ month });
  return apiDownloadFile(`/exports/monthly?${query.toString()}`, `NBS_monthly_${month}.xlsx`);
}
