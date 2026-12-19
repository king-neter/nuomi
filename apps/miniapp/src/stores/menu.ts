import { defineStore } from 'pinia';
import { computed, ref } from 'vue';
import { ApiError, fetchMiniappMenus } from '@/api/client';
import type { MenuItemDto, MenuTreeResponse } from '@/router/menuTypes';
import {
  isRegisteredTabPath,
  resolveMiniappPagePath,
} from '@/router/pageRegistry';
import { useAuthStore } from '@/stores/auth';

export interface MiniappTabItem {
  menuCode: string;
  menuName: string;
  componentKey: string;
  pagePath: string;
  icon: string | null;
  sortOrder: number;
  tabOrder: number | null;
}

export interface MiniappEntryItem {
  menuCode: string;
  menuName: string;
  componentKey: string;
  pagePath: string;
  icon: string | null;
  sortOrder: number;
  isTab: boolean;
  permissionCode: string | null;
}

export interface FilteredMiniappMenusResult {
  items: MenuItemDto[];
  rejectedKeys: string[];
}

/**
 * 递归过滤后端下发的 MINIAPP 菜单：
 * - PAGE / MENU 必须命中本地静态白名单（pageRegistry.ts），未知 componentKey 一律拒绝并记录；
 * - DIRECTORY 仅在存在合法子节点时保留；
 * - ACTION 不作为可跳转页面展示。
 */
export function filterAllowedMiniappMenus(
  items: readonly MenuItemDto[],
): FilteredMiniappMenusResult {
  const rejectedKeys: string[] = [];

  const filterNodeList = (nodes: readonly MenuItemDto[]): MenuItemDto[] => {
    const result: MenuItemDto[] = [];

    for (const node of nodes) {
      if (node.menuType === 'ACTION') {
        continue;
      }

      if (node.menuType === 'DIRECTORY') {
        const filteredChildren = filterNodeList(node.children ?? []);
        if (filteredChildren.length > 0) {
          result.push({
            ...node,
            children: filteredChildren,
          });
        }
        continue;
      }

      const resolvedPath = resolveMiniappPagePath(node.componentKey, (badKey) => {
        rejectedKeys.push(badKey ?? '(empty)');
      });

      if (!resolvedPath) {
        continue;
      }

      const filteredChildren = filterNodeList(node.children ?? []);
      result.push({
        ...node,
        // 安全保障：路由路径始终由本地白名单决定，忽略后端下发的任意 routePath
        routePath: resolvedPath,
        children: filteredChildren,
      });
    }

    return result.sort((a, b) => a.sortOrder - b.sortOrder);
  };

  return {
    items: filterNodeList(items),
    rejectedKeys,
  };
}

/**
 * 从白名单过滤后的菜单树提取自定义 TabBar 配置。
 * 约束：仅限已在 pages.json 的 tabBar.list 预注册的页面，按 sortOrder 升序排列。
 */
export function extractDynamicTabMenus(items: readonly MenuItemDto[]): MiniappTabItem[] {
  const tabs: MiniappTabItem[] = [];

  const walk = (nodes: readonly MenuItemDto[]) => {
    for (const node of nodes) {
      if (node.isTab && (node.menuType === 'PAGE' || node.menuType === 'MENU')) {
        const resolvedPath = resolveMiniappPagePath(node.componentKey);
        if (resolvedPath && node.componentKey && isRegisteredTabPath(resolvedPath)) {
          tabs.push({
            menuCode: node.menuCode,
            menuName: node.menuName,
            componentKey: node.componentKey,
            pagePath: resolvedPath,
            icon: node.icon ?? null,
            sortOrder: node.sortOrder,
            tabOrder: typeof node.tabOrder === 'number' ? node.tabOrder : null,
          });
        }
      }
      if (node.children?.length) {
        walk(node.children);
      }
    }
  };

  walk(items);
  return tabs.sort((a, b) => (a.tabOrder ?? a.sortOrder) - (b.tabOrder ?? b.sortOrder));
}

/**
 * 扁平化提取所有白名单内可跳转页面入口，用于首页动态菜单宫格渲染。
 */
export function extractDynamicEntryMenus(items: readonly MenuItemDto[]): MiniappEntryItem[] {
  const entries: MiniappEntryItem[] = [];
  const seenCodes = new Set<string>();

  const walk = (nodes: readonly MenuItemDto[]) => {
    for (const node of nodes) {
      if (node.menuType === 'PAGE' || node.menuType === 'MENU') {
        const resolvedPath = resolveMiniappPagePath(node.componentKey);
        if (resolvedPath && node.componentKey && !seenCodes.has(node.menuCode)) {
          seenCodes.add(node.menuCode);
          entries.push({
            menuCode: node.menuCode,
            menuName: node.menuName,
            componentKey: node.componentKey,
            pagePath: resolvedPath,
            icon: node.icon ?? null,
            sortOrder: node.sortOrder,
            isTab: Boolean(node.isTab),
            permissionCode: node.permissionCode ?? null,
          });
        }
      }
      if (node.children?.length) {
        walk(node.children);
      }
    }
  };

  walk(items);
  return entries.sort((a, b) => a.sortOrder - b.sortOrder);
}

/**
 * 管理后端下发的 MINIAPP 动态菜单与 menuVersion 刷新状态。
 * 未登录时保持空菜单（不造假数据冒充授权菜单），前端隐藏/显示仅作交互展示。
 */
export const useMenuStore = defineStore('miniapp-menu', () => {
  const menuVersion = ref<number | null>(null);
  const items = ref<MenuItemDto[]>([]);
  const tabs = ref<MiniappTabItem[]>([]);
  const rejectedKeys = ref<string[]>([]);
  const loading = ref(false);
  const error = ref<string | null>(null);
  const lastUpdatedAt = ref<string | null>(null);

  const flatEntryMenus = computed<MiniappEntryItem[]>(() => extractDynamicEntryMenus(items.value));

  function applyMenuResponse(response: MenuTreeResponse): void {
    if (response.platform !== 'MINIAPP') {
      error.value = `菜单平台不匹配：期望 MINIAPP，实际收到 ${response.platform}`;
      return;
    }

    const filtered = filterAllowedMiniappMenus(response.items ?? []);
    if (filtered.rejectedKeys.length > 0) {
      console.warn('[miniapp-menu] 已拒绝未注册的 componentKey:', filtered.rejectedKeys);
    }

    menuVersion.value = response.menuVersion;
    items.value = filtered.items;
    tabs.value = extractDynamicTabMenus(filtered.items);
    rejectedKeys.value = filtered.rejectedKeys;
    error.value = null;
    lastUpdatedAt.value = new Date().toISOString();
  }

  async function refreshMenus(fetcher?: () => Promise<MenuTreeResponse>): Promise<boolean> {
    const authStore = useAuthStore();
    if (!fetcher) {
      authStore.hydrateFromStorage();
      if (!authStore.accessToken) {
        reset();
        error.value = '请先登录后拉取小程序菜单';
        return false;
      }
    }

    const actualFetcher =
      fetcher ?? (() => fetchMiniappMenus({ accessToken: authStore.accessToken ?? undefined }));

    loading.value = true;
    error.value = null;
    try {
      const response = await actualFetcher();
      applyMenuResponse(response);
      return error.value === null;
    } catch (err) {
      if (err instanceof ApiError) {
        if (err.status === 401 && !fetcher) {
          authStore.clearSession();
          reset();
          error.value = '登录已过期，请重新登录';
          return false;
        }
        error.value = `${err.message}（${err.code}${err.requestId ? ` / ${err.requestId}` : ''}）`;
      } else {
        error.value = err instanceof Error ? err.message : '菜单刷新失败';
      }
      return false;
    } finally {
      loading.value = false;
    }
  }

  function reset(): void {
    menuVersion.value = null;
    items.value = [];
    tabs.value = [];
    rejectedKeys.value = [];
    loading.value = false;
    error.value = null;
    lastUpdatedAt.value = null;
  }

  return {
    menuVersion,
    items,
    tabs,
    flatEntryMenus,
    rejectedKeys,
    loading,
    error,
    lastUpdatedAt,
    applyMenuResponse,
    refreshMenus,
    reset,
  };
});
