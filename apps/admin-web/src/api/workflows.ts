import { apiRequest } from './client';

export interface WorkflowNode {
  id: string;
  definitionId: string;
  nodeOrder: number;
  nodeName: string;
  approverType: 'ROLE' | 'USER';
  approverRef: string;
  approvalMode: 'ANY' | 'ALL';
  scopeMode: 'STORE' | 'ALL';
}

export interface WorkflowNodeInput {
  nodeName: string;
  approverType: 'ROLE' | 'USER';
  approverRef: string;
  approvalMode: 'ANY' | 'ALL';
  scopeMode: 'STORE' | 'ALL';
}

export interface WorkflowDefinition {
  id: string;
  flowCode: string;
  flowName: string;
  bizType: 'BUSINESS_DAILY' | 'REPORT_ADJUSTMENT';
  version: number;
  status: 'ACTIVE' | 'DISABLED';
  description: string | null;
  nodes: WorkflowNode[];
  createdAt: string;
  updatedAt: string;
}

export interface WorkflowDefinitionListResponse {
  items: WorkflowDefinition[];
}

export interface CreateWorkflowDefinitionRequest {
  flowCode: string;
  flowName: string;
  bizType: 'BUSINESS_DAILY' | 'REPORT_ADJUSTMENT';
  status?: 'ACTIVE' | 'DISABLED';
  description?: string | null;
  nodes: WorkflowNodeInput[];
}

export interface UpdateWorkflowDefinitionRequest {
  flowName: string;
  status?: 'ACTIVE' | 'DISABLED';
  description?: string | null;
  nodes: WorkflowNodeInput[];
}

export interface WorkflowTask {
  id: string;
  instanceId: string;
  flowCode: string | null;
  flowName: string | null;
  definitionVersion: number | null;
  bizType: string;
  bizId: string;
  bizDate: string | null;
  storeId: string | null;
  storeName: string | null;
  submittedBy: string | null;
  submittedByName: string | null;
  nodeOrder: number;
  nodeName: string;
  approverType: string;
  approverRef: string;
  scopeMode: string;
  assigneeUserId: string | null;
  assigneeName: string | null;
  instanceStatus: string;
  status: 'PENDING' | 'APPROVED' | 'REJECTED' | 'CANCELLED';
  comment: string | null;
  canHandle: boolean;
  createdAt: string;
  handledAt: string | null;
}

export interface WorkflowTaskListResponse {
  items: WorkflowTask[];
}

export interface WorkflowInstance {
  id: string;
  definitionId: string;
  flowCode: string | null;
  flowName: string | null;
  definitionVersion: number;
  bizType: string;
  bizId: string;
  storeId: string | null;
  submittedBy: string | null;
  submittedByName: string | null;
  currentNodeOrder: number;
  status: string;
  version: number;
  startedAt: string;
  finishedAt: string | null;
  tasks: WorkflowTask[];
}

export interface WorkflowInstanceListResponse {
  items: WorkflowInstance[];
}

export function fetchWorkflowDefinitions(
  params: { bizType?: string; status?: string } = {},
): Promise<WorkflowDefinitionListResponse> {
  const query = new URLSearchParams();
  if (params.bizType) {
    query.set('biz_type', params.bizType);
  }
  if (params.status) {
    query.set('status', params.status);
  }
  const suffix = query.toString() ? `?${query.toString()}` : '';
  return apiRequest<WorkflowDefinitionListResponse>(`/workflows/definitions/list${suffix}`);
}

export function createWorkflowDefinition(
  payload: CreateWorkflowDefinitionRequest,
): Promise<WorkflowDefinition> {
  return apiRequest<WorkflowDefinition>('/workflows/definitions/create', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function updateWorkflowDefinition(
  id: string,
  payload: UpdateWorkflowDefinitionRequest,
): Promise<WorkflowDefinition> {
  return apiRequest<WorkflowDefinition>(`/workflows/definitions/${encodeURIComponent(id)}/update`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function fetchPendingWorkflowTasks(): Promise<WorkflowTaskListResponse> {
  return apiRequest<WorkflowTaskListResponse>('/workflows/tasks/pending');
}

export function fetchDoneWorkflowTasks(scope: 'self' | 'all' = 'self'): Promise<WorkflowTaskListResponse> {
  return apiRequest<WorkflowTaskListResponse>(`/workflows/tasks/done?scope=${scope}`);
}

export function approveWorkflowTask(id: string, comment?: string): Promise<WorkflowInstance> {
  return apiRequest<WorkflowInstance>(`/workflows/tasks/${encodeURIComponent(id)}/approve`, {
    method: 'POST',
    body: JSON.stringify({ comment: comment?.trim() || null }),
  });
}

export function rejectWorkflowTask(id: string, comment: string): Promise<WorkflowInstance> {
  return apiRequest<WorkflowInstance>(`/workflows/tasks/${encodeURIComponent(id)}/reject`, {
    method: 'POST',
    body: JSON.stringify({ comment: comment.trim() }),
  });
}

export function fetchWorkflowInstances(
  bizType: string,
  bizId: string,
): Promise<WorkflowInstanceListResponse> {
  const query = new URLSearchParams({ biz_type: bizType, biz_id: bizId });
  return apiRequest<WorkflowInstanceListResponse>(`/workflows/instances?${query.toString()}`);
}
