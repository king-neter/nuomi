export interface RoleSummaryDto {
  id: string;
  roleCode: string;
  roleName: string;
}

export interface UserProfileDto {
  id: string;
  username: string;
  realName?: string | null;
  phone?: string | null;
  status: string;
  roles: RoleSummaryDto[];
  lastLoginAt?: string | null;
  storeId?: string | null;
  storeName?: string | null;
}

export interface LoginRequestDto {
  username: string;
  password: string;
}

export interface LoginResponseDto {
  accessToken: string;
  refreshToken: string;
  tokenType: string;
  expiresIn: number;
  user: UserProfileDto;
}

export interface UserPermissionsResponseDto {
  userId: string;
  permissionVersion: number;
  permissions: string[];
}

export interface DashboardStoreDto {
  id: string;
  storeCode: string;
  storeName: string;
  status: number;
}

export interface DashboardAuditDto {
  id: string;
  actorUserId?: string | null;
  actorUsername?: string | null;
  action: string;
  resourceType: string;
  resourceId?: string | null;
  requestId?: string | null;
  createdAt: string;
}

export interface DashboardSummaryResponseDto {
  storeCount: number;
  activeUserCount: number;
  totalUserCount: number;
  roleCount: number;
  permissionCount: number;
  adminMenuCount: number;
  miniappMenuCount: number;
  recentAuditCount: number;
  databaseStatus: string;
  redisStatus: string;
  stores: DashboardStoreDto[];
  recentAudits: DashboardAuditDto[];
}
