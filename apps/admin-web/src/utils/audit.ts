import type { AuditLogDto } from '../api/types';

function pickJsonStr(value: unknown, keys: string[]): string | null {
  if (!value || typeof value !== 'object') {
    return null;
  }
  const root = value as Record<string, unknown>;
  const candidate =
    root.body && typeof root.body === 'object' ? (root.body as Record<string, unknown>) : root;
  for (const key of keys) {
    const raw = candidate[key];
    if (typeof raw === 'string' && raw.trim()) {
      return raw.trim();
    }
  }
  return null;
}

function formatWithId(prefix: string, id: string | null | undefined, suffix: string): string {
  const cleanId = id?.trim();
  return cleanId ? `${prefix}（${cleanId}）${suffix}` : `${prefix}${suffix}`;
}

const BUSINESS_ACTION_MAP: Readonly<Record<string, [string, string]>> = Object.freeze({
  AUTH_LOGIN_SUCCESS: ['账号登录成功', ''],
  AUTH_LOGIN_FAILED: ['账号登录失败', ''],
  AUTH_LOGOUT: ['账号登出', ''],
  USER_CREATE: ['新增用户', '数据'],
  USER_UPDATE: ['修改用户', '数据'],
  USER_STATUS_CHANGE: ['变更用户', '状态数据'],
  USER_ASSIGN_ROLES: ['分配用户', '角色数据'],
  ROLE_CREATE: ['新增角色', '数据'],
  ROLE_UPDATE: ['修改角色', '数据'],
  ROLE_DELETE: ['删除角色', '数据'],
  ROLE_COPY: ['复制角色', '数据'],
  ROLE_ASSIGN_PERMISSIONS: ['设置角色', '权限配置'],
  ROLE_SET_DATA_SCOPES: ['设置角色', '数据范围'],
  ROLE_SET_MENUS: ['设置角色', '菜单配置'],
  MENU_CREATE: ['新增菜单', '数据'],
  MENU_UPDATE: ['修改菜单', '数据'],
  MENU_STATUS_CHANGE: ['变更菜单', '状态数据'],
  MENU_SORT: ['调整菜单排序', '数据'],
  MENU_DELETE: ['删除菜单', '数据'],
  DICT_TYPE_CREATE: ['新增字典类型', '数据'],
  DICT_TYPE_UPDATE: ['修改字典类型', '数据'],
  DICT_TYPE_DELETE: ['删除字典类型', '数据'],
  DICT_ITEM_CREATE: ['新增字典项', '数据'],
  DICT_ITEM_UPDATE: ['修改字典项', '数据'],
  DICT_ITEM_DELETE: ['删除字典项', '数据'],
  WORKFLOW_DEFINITION_CREATE: ['新增审批流程定义', '数据'],
  DAILY_CREATE: ['新增营业日报', '数据'],
  DAILY_UPDATE: ['修改营业日报', '数据'],
  DAILY_SUBMIT: ['提交营业日报', '审核'],
  DAILY_WITHDRAW: ['撤回营业日报', '审核'],
  DAILY_APPROVE: ['审核通过营业日报', '数据'],
  DAILY_REJECT: ['审核驳回营业日报', '数据'],
  DAILY_LOCK: ['锁定营业日报', '数据'],
  DAILY_UNLOCK: ['解锁营业日报', '数据'],
  DAILY_CORRECTION_REQUEST: ['提交日报更正申请', '数据'],
  DAILY_CORRECTION_APPROVE: ['通过日报更正申请', '数据'],
  DAILY_CORRECTION_REJECT: ['驳回日报更正申请', '数据'],
});

function describeByRequestPath(record: AuditLogDto): string | null {
  if (!record.requestPath) {
    return null;
  }
  const trimmed = record.requestPath.replace(/^\/api\/v1\//, '').replace(/^\/+/, '');
  const segs = trimmed.split('/').filter(Boolean);
  const respId = pickJsonStr(record.responseBody, ['id']);
  const actor = record.actorUsername?.trim() || null;

  if (segs[0] === 'auth') {
    if (segs[1] === 'login') {
      return formatWithId('账号登录', pickJsonStr(record.requestParams, ['username']) ?? actor, '');
    }
    if (segs[1] === 'refresh') return '刷新登录令牌';
    if (segs[1] === 'logout') return formatWithId('账号登出', actor, '');
    if (segs[1] === 'me' && segs[2] === 'permissions') {
      return formatWithId('查询当前用户权限', actor, '');
    }
    if (segs[1] === 'me') return formatWithId('查询当前用户信息', actor, '');
  }
  if (segs[0] === 'me' && segs[1] === 'menus') {
    return formatWithId('查询当前用户菜单', actor, '');
  }
  if (segs[0] === 'users') {
    if (segs[1] === 'list') return '查询用户列表';
    if (segs[1] === 'create') {
      return formatWithId('新增用户', respId ?? pickJsonStr(record.requestParams, ['username']), '数据');
    }
    if (segs[2] === 'update') return formatWithId('修改用户', segs[1], '数据');
    if (segs[2] === 'status') return formatWithId('变更用户', segs[1], '状态数据');
    if (segs[2] === 'roles') return formatWithId('分配用户', segs[1], '角色数据');
  }
  if (segs[0] === 'roles') {
    if (segs[1] === 'list') return '查询角色列表';
    if (segs[1] === 'create') {
      return formatWithId('新增角色', respId ?? pickJsonStr(record.requestParams, ['roleCode']), '数据');
    }
    if (segs[2] === 'update') return formatWithId('修改角色', segs[1], '数据');
    if (segs[2] === 'delete') return formatWithId('删除角色', segs[1], '数据');
    if (segs[2] === 'copy') return formatWithId('复制角色', segs[1], '数据');
    if (segs[2] === 'users') return formatWithId('查询角色', segs[1], '成员列表');
    if (segs[2] === 'data-scopes' && segs[3] === 'get') return formatWithId('查询角色', segs[1], '数据范围');
    if (segs[2] === 'data-scopes' && segs[3] === 'set') return formatWithId('设置角色', segs[1], '数据范围');
    if (segs[2] === 'menus' && segs[3] === 'get') return formatWithId('查询角色', segs[1], '菜单配置');
    if (segs[2] === 'menus' && segs[3] === 'set') return formatWithId('设置角色', segs[1], '菜单配置');
    if (segs[2] === 'permissions' && segs[3] === 'get') return formatWithId('查询角色', segs[1], '权限配置');
    if (segs[2] === 'permissions' && segs[3] === 'set') return formatWithId('设置角色', segs[1], '权限配置');
  }
  if (segs[0] === 'permissions') return '查询权限列表';
  if (segs[0] === 'menus') {
    if (segs[1] === 'list') return '查询菜单列表';
    if (segs[1] === 'create') {
      return formatWithId('新增菜单', respId ?? pickJsonStr(record.requestParams, ['menuCode']), '数据');
    }
    if (segs[1] === 'sort') return '调整菜单排序数据';
    if (segs[2] === 'update') return formatWithId('修改菜单', segs[1], '数据');
    if (segs[2] === 'delete') return formatWithId('删除菜单', segs[1], '数据');
    if (segs[2] === 'status') return formatWithId('变更菜单', segs[1], '状态数据');
  }
  if (segs[0] === 'audit-logs') return '查询审计日志列表';
  if (segs[0] === 'dicts') {
    if (segs[1] === 'types' && segs[2] === 'list') return '查询字典类型列表';
    if (segs[1] === 'types' && segs[2] === 'create') {
      return formatWithId('新增字典类型', respId ?? pickJsonStr(record.requestParams, ['dictCode']), '数据');
    }
    if (segs[1] === 'types' && segs[3] === 'update') return formatWithId('修改字典类型', segs[2], '数据');
    if (segs[1] === 'types' && segs[3] === 'delete') return formatWithId('删除字典类型', segs[2], '数据');
    if (segs[1] === 'types' && segs[3] === 'items' && segs[4] === 'list') {
      return formatWithId('查询字典类型', segs[2], '字典项列表');
    }
    if (segs[1] === 'types' && segs[3] === 'items' && segs[4] === 'create') {
      return formatWithId(
        '新增字典项',
        respId ?? pickJsonStr(record.requestParams, ['itemValue']) ?? segs[2],
        '数据',
      );
    }
    if (segs[1] === 'items' && segs[3] === 'update') return formatWithId('修改字典项', segs[2], '数据');
    if (segs[1] === 'items' && segs[3] === 'delete') return formatWithId('删除字典项', segs[2], '数据');
    if (segs[1] === 'data' && segs[2]) return formatWithId('查询字典', segs[2], '数据');
  }
  if (segs[0] === 'workflows') {
    if (segs[1] === 'definitions' && segs[2] === 'list') return '查询审批流程定义列表';
    if (segs[1] === 'definitions' && segs[2] === 'create') {
      return formatWithId(
        '新增审批流程定义',
        respId ?? pickJsonStr(record.requestParams, ['workflowCode']),
        '数据',
      );
    }
    if (segs[1] === 'definitions' && segs[3] === 'update') {
      return formatWithId('修改审批流程定义', segs[2], '数据');
    }
    if (segs[1] === 'tasks' && segs[2] === 'pending') return '查询待办审批任务列表';
    if (segs[1] === 'tasks' && segs[2] === 'done') return '查询已办审批任务列表';
    if (segs[1] === 'tasks' && segs[3] === 'approve') return formatWithId('审批通过任务', segs[2], '数据');
    if (segs[1] === 'tasks' && segs[3] === 'reject') return formatWithId('审批驳回任务', segs[2], '数据');
    if (segs[1] === 'instances') return '查询审批流程实例列表';
  }
  if (segs[0] === 'stores') return '查询门店列表';
  if (segs[0] === 'dashboard' && segs[1] === 'summary') return '查询工作台概览数据';
  if (segs[0] === 'business') {
    if (segs[1] === 'dailies' && segs[2] === 'list') return '查询营业日报列表';
    if (segs[1] === 'dailies' && segs[2] === 'create') {
      return formatWithId('新增营业日报', respId ?? pickJsonStr(record.requestParams, ['businessDate']), '数据');
    }
    if (segs[1] === 'dailies' && segs[3] === 'detail') return formatWithId('查询营业日报', segs[2], '详情');
    if (segs[1] === 'dailies' && segs[3] === 'update') return formatWithId('修改营业日报', segs[2], '数据');
    if (segs[1] === 'dailies' && segs[3] === 'submit') return formatWithId('提交营业日报', segs[2], '审核');
    if (segs[1] === 'dailies' && segs[3] === 'withdraw') return formatWithId('撤回营业日报', segs[2], '审核');
    if (segs[1] === 'dailies' && segs[3] === 'approve') return formatWithId('审核通过营业日报', segs[2], '数据');
    if (segs[1] === 'dailies' && segs[3] === 'reject') return formatWithId('审核驳回营业日报', segs[2], '数据');
    if (segs[1] === 'dailies' && segs[3] === 'lock') return formatWithId('锁定营业日报', segs[2], '数据');
    if (segs[1] === 'dailies' && segs[3] === 'unlock') return formatWithId('解锁营业日报', segs[2], '数据');
    if (segs[1] === 'dailies' && segs[3] === 'corrections') {
      return formatWithId('提交日报更正申请', respId ?? segs[2], '数据');
    }
    if (segs[1] === 'dailies' && segs[3] === 'reviews') return formatWithId('查询营业日报', segs[2], '审核历史');
    if (segs[1] === 'corrections' && !segs[2]) return '查询日报更正申请列表';
    if (segs[1] === 'corrections' && segs[3] === 'approve') return formatWithId('通过日报更正申请', segs[2], '数据');
    if (segs[1] === 'corrections' && segs[3] === 'reject') return formatWithId('驳回日报更正申请', segs[2], '数据');
  }
  if (segs[0] === 'reports') {
    if (segs[1] === 'monthly') return '查询经营月报数据';
    if (segs[1] === 'overview') return '查询经营概览报表数据';
    if (segs[1] === 'trends') return '查询经营趋势报表数据';
  }
  return null;
}

/**
 * 将审计日志动作格式化为带数据唯一标识的中文详细描述。
 * 后端新写入的描述直接透传；历史记录（API_* 或业务编码）按接口路径/资源 ID 还原。
 */
export function formatAuditAction(record: AuditLogDto): string {
  const rawAction = record.action?.trim() ?? '';
  if (!rawAction) {
    return describeByRequestPath(record) ?? '-';
  }

  // 后端已直接写入中文详细描述
  if (!/^[A-Z0-9_]+$/.test(rawAction)) {
    return rawAction;
  }

  const businessMeta = BUSINESS_ACTION_MAP[rawAction];
  if (businessMeta) {
    const [prefix, suffix] = businessMeta;
    const id =
      record.resourceId ??
      (rawAction.startsWith('AUTH_')
        ? pickJsonStr(record.requestParams, ['username']) ?? record.actorUsername
        : pickJsonStr(record.responseBody, ['id']) ?? pickJsonStr(record.afterData, ['id']));
    return formatWithId(prefix, id, suffix);
  }

  const pathDesc = describeByRequestPath(record);
  if (pathDesc) {
    return pathDesc;
  }

  return formatWithId(rawAction, record.resourceId, '');
}
