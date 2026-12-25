import type { MenuPlatform, MenuType } from '../router/menuTypes';

export interface RoleRef {
  id: string;
  roleCode: string;
  roleName: string;
}

export interface UserProfile {
  id: string;
  username: string;
  realName: string | null;
  phone: string | null;
  status: 'ACTIVE' | 'DISABLED' | string;
  roles: RoleRef[];
  lastLoginAt: string | null;
}

export interface LoginRequest {
  username: string;
  password: string;
}

export interface AuthTokenResponse {
  accessToken: string;
  refreshToken: string;
  tokenType: string;
  expiresIn: number;
  user: UserProfile;
}

export interface MyPermissionsResponse {
  userId: string;
  permissionVersion: number;
  permissions: string[];
}

export interface StoreSummaryItem {
  id: string;
  storeCode: string;
  storeName: string;
  status: number | string;
}

export interface AuditLogDto {
  id: string;
  actorUserId: string | null;
  actorUsername: string | null;
  actorDisplayName?: string | null;
  actorRole: string | null;
  action: string;
  resourceType: string;
  resourceId: string | null;
  requestId: string | null;
  clientType: string | null;
  httpMethod: string | null;
  requestPath: string | null;
  requestQuery: string | null;
  requestParams: unknown;
  responseStatus: number | null;
  responseBody: unknown;
  latencyMs: number | null;
  ipAddress: string | null;
  userAgent: string | null;
  deviceInfo: unknown;
  createdAt: string;
  beforeData: unknown;
  afterData: unknown;
}

export interface DashboardSummaryResponse {
  storeCount: number;
  activeUserCount: number;
  totalUserCount: number;
  roleCount: number;
  permissionCount: number;
  adminMenuCount: number;
  miniappMenuCount: number;
  recentAuditCount: number;
  databaseStatus?: string | null;
  redisStatus?: string | null;
  stores: StoreSummaryItem[];
  recentAudits: AuditLogDto[];
}

export interface PaginatedResponse<T> {
  items: T[];
  total: number;
  page: number;
  pageSize: number;
}

export interface UserItem {
  id: string;
  username: string;
  realName: string | null;
  phone: string | null;
  status: 'ACTIVE' | 'DISABLED' | string;
  roles: RoleRef[];
  lastLoginAt: string | null;
  createdAt: string;
}

export interface CreateUserRequest {
  username: string;
  password: string;
  realName: string;
  phone?: string | null;
  roleIds?: string[];
}

export interface UpdateUserRequest {
  realName?: string;
  phone?: string | null;
}

export interface UpdateUserStatusRequest {
  status: 'ACTIVE' | 'DISABLED';
}

export interface AssignUserRolesRequest {
  roleIds: string[];
}

export interface RoleDataScope {
  resourceCode: string;
  scopeType: string;
}

export interface RoleItem {
  id: string;
  roleCode: string;
  roleName: string;
  description: string | null;
  isSystem: boolean;
  status: string;
  userCount: number;
  permissionCount: number;
  dataScopes: RoleDataScope[];
}

export interface CreateRoleRequest {
  roleCode: string;
  roleName: string;
  description?: string | null;
}

export interface UpdateRoleRequest {
  roleName?: string;
  description?: string | null;
}

export interface RolePermissionsResponse {
  roleId: string;
  permissionCodes: string[];
}

export interface PermissionItem {
  id: string;
  permissionCode: string;
  permissionName: string;
  permissionType: string;
  description: string | null;
}

export interface MenuManageItem {
  id: string;
  parentId: string | null;
  platform: MenuPlatform;
  menuCode: string;
  menuName: string;
  menuType: MenuType;
  routePath: string | null;
  componentKey: string | null;
  icon: string | null;
  permissionCode: string | null;
  sortOrder: number;
  visible: boolean;
  enabled: boolean;
  isTab: boolean;
  tabOrder: number | null;
  menuVersion: number;
  createdAt: string;
  updatedAt: string;
}

export interface MenuManageListResponse {
  platform: MenuPlatform;
  menuVersion: number;
  items: MenuManageItem[];
}

export interface CreateMenuRequest {
  platform: MenuPlatform;
  parentId?: string | null;
  menuCode: string;
  menuName: string;
  menuType: MenuType;
  routePath?: string | null;
  componentKey?: string | null;
  icon?: string | null;
  permissionCode?: string | null;
  sortOrder: number;
  visible: boolean;
  enabled: boolean;
  isTab: boolean;
  tabOrder?: number | null;
}

export interface UpdateMenuRequest {
  parentId?: string | null;
  menuName?: string;
  menuType?: MenuType;
  routePath?: string | null;
  componentKey?: string | null;
  icon?: string | null;
  permissionCode?: string | null;
  sortOrder?: number;
  visible?: boolean;
  enabled?: boolean;
  isTab?: boolean;
  tabOrder?: number | null;
}

export interface UpdateMenuStatusRequest {
  enabled: boolean;
  visible?: boolean;
}

export interface SortMenuItem {
  id: string;
  sortOrder: number;
  parentId?: string | null;
  isTab?: boolean;
  tabOrder?: number | null;
}

export interface SortMenusResponse {
  updated: number;
  menuVersion: number;
}
