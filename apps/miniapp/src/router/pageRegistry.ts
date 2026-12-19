/**
 * 小程序本地静态路由白名单（与 src/pages.json 中预注册页面及 NBS V1.2 第 7.3 节一致）。
 * 安全约束：
 * - 后端下发的 componentKey 只能命中本表；
 * - 未知 componentKey 或原型链属性名必须拒绝，严禁将后端字符串直接拼成任意跳转路径。
 */
export const MINIAPP_PAGE_REGISTRY = Object.freeze({
  'mini.home': '/pages/index/index',
  'mini.daily.edit': '/pages/business/edit',
  'mini.daily.mine': '/pages/business/my-records',
  'mini.daily.review': '/pages/business/review',
  'mini.daily.detail': '/pages/business/detail',
  'mini.report': '/pages/report/index',
  'mini.profile': '/pages/user/index',
} as const);

export type MiniappComponentKey = keyof typeof MINIAPP_PAGE_REGISTRY;

/**
 * 与 src/pages.json 中 tabBar.list 预注册路径严格一致。
 * 动态 Tab 调整（排序/显隐）仅限下列已注册页面，新增页面需发布新版小程序。
 */
export const REGISTERED_TAB_PATHS: ReadonlySet<string> = new Set([
  '/pages/index/index',
  '/pages/business/edit',
  '/pages/business/my-records',
  '/pages/report/index',
  '/pages/user/index',
]);

export const LOGIN_PAGE_PATH = '/pages/auth/login';

export function isRegisteredMiniappPageKey(
  componentKey: string | null | undefined,
): componentKey is MiniappComponentKey {
  if (typeof componentKey !== 'string' || componentKey.length === 0) {
    return false;
  }
  return Object.prototype.hasOwnProperty.call(MINIAPP_PAGE_REGISTRY, componentKey);
}

/**
 * 解析白名单页面路径。未知 componentKey 返回 null 并可选记录告警，严禁拼接任意路径。
 */
export function resolveMiniappPagePath(
  componentKey: string | null | undefined,
  onRejected?: (key: string | null | undefined) => void,
): string | null {
  if (!isRegisteredMiniappPageKey(componentKey)) {
    onRejected?.(componentKey);
    return null;
  }
  return MINIAPP_PAGE_REGISTRY[componentKey];
}

/**
 * 严格解析白名单页面路径，未知 componentKey 抛出明确错误。
 */
export function assertMiniappPagePath(componentKey: string | null | undefined): string {
  const path = resolveMiniappPagePath(componentKey);
  if (!path) {
    throw new Error(`未注册的小程序页面标识（componentKey）: ${String(componentKey)}`);
  }
  return path;
}

export function isRegisteredTabPath(pagePath: string): boolean {
  return REGISTERED_TAB_PATHS.has(pagePath);
}

/**
 * 仅允许跳转到白名单内的已注册页面；tab 页面使用 switchTab，普通页面使用 navigateTo。
 */
export function navigateByComponentKey(
  componentKey: string | null | undefined,
  onRejected?: (key: string | null | undefined) => void,
): boolean {
  const pagePath = resolveMiniappPagePath(componentKey, onRejected);
  if (!pagePath) {
    console.warn('[miniapp-router] 已拒绝未注册的 componentKey:', componentKey);
    return false;
  }

  if (isRegisteredTabPath(pagePath)) {
    uni.switchTab({ url: pagePath });
  } else {
    uni.navigateTo({ url: pagePath });
  }
  return true;
}
