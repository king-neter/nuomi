/**
 * 权限编码常量（与 NBS V1.2 第 6.1 节及后端种子注册保持一致）
 * 前端隐藏菜单/按钮仅用于交互展示，最终授权由 Rust 后端强制执行。
 */
export const PERMISSIONS = {
  SYSTEM_USER_LIST: 'system:user:list',
  SYSTEM_USER_CREATE: 'system:user:create',
  SYSTEM_USER_UPDATE: 'system:user:update',
  SYSTEM_USER_DISABLE: 'system:user:disable',
  SYSTEM_USER_ASSIGN_ROLE: 'system:user:assign-role',
  SYSTEM_ROLE_LIST: 'system:role:list',
  SYSTEM_ROLE_CREATE: 'system:role:create',
  SYSTEM_ROLE_UPDATE: 'system:role:update',
  SYSTEM_ROLE_DELETE: 'system:role:delete',
  SYSTEM_ROLE_ASSIGN_PERMISSION: 'system:role:assign-permission',
  SYSTEM_PERMISSION_LIST: 'system:permission:list',
  SYSTEM_MENU_LIST: 'system:menu:list',
  SYSTEM_MENU_CREATE: 'system:menu:create',
  SYSTEM_MENU_UPDATE: 'system:menu:update',
  SYSTEM_MENU_DELETE: 'system:menu:delete',
  SYSTEM_MENU_SORT: 'system:menu:sort',
  SYSTEM_DICT_LIST: 'system:dict:list',
  SYSTEM_DICT_CREATE: 'system:dict:create',
  SYSTEM_DICT_UPDATE: 'system:dict:update',
  SYSTEM_DICT_DELETE: 'system:dict:delete',
  BUSINESS_DAILY_LIST: 'business:daily:list',
  BUSINESS_DAILY_CREATE: 'business:daily:create',
  BUSINESS_DAILY_UPDATE: 'business:daily:update',
  BUSINESS_DAILY_SUBMIT: 'business:daily:submit',
  BUSINESS_DAILY_WITHDRAW: 'business:daily:withdraw',
  BUSINESS_DAILY_APPROVE: 'business:daily:approve',
  BUSINESS_DAILY_REJECT: 'business:daily:reject',
  BUSINESS_DAILY_CORRECT: 'business:daily:correct',
  BUSINESS_REPORT_DAILY: 'business:report:daily',
  BUSINESS_REPORT_MONTHLY: 'business:report:monthly',
  BUSINESS_PURCHASE_CREATE: 'business:purchase:create',
  BUSINESS_INVENTORY_MANAGE: 'business:inventory:manage',
  WORKFLOW_DEFINITION_LIST: 'workflow:definition:list',
  WORKFLOW_DEFINITION_MANAGE: 'workflow:definition:manage',
  WORKFLOW_TASK_LIST: 'workflow:task:list',
  WORKFLOW_TASK_HANDLE: 'workflow:task:handle',
} as const;

export type PermissionCode = (typeof PERMISSIONS)[keyof typeof PERMISSIONS];
