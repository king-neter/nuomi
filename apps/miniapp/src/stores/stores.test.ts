import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createPinia, setActivePinia } from 'pinia';
import { useAuthStore } from './auth';
import {
  extractDynamicEntryMenus,
  extractDynamicTabMenus,
  filterAllowedMiniappMenus,
  useMenuStore,
} from './menu';
import type { MenuItemDto, MenuTreeResponse } from '@/router/menuTypes';

function createMemoryStorage() {
  const map = new Map<string, unknown>();
  return {
    getStorageSync: vi.fn((key: string) => map.get(key) ?? ''),
    setStorageSync: vi.fn((key: string, value: unknown) => {
      map.set(key, value);
    }),
    removeStorageSync: vi.fn((key: string) => {
      map.delete(key);
    }),
  };
}

beforeEach(() => {
  setActivePinia(createPinia());
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe('useAuthStore', () => {
  it('使用 uni storage 持久化会话并在 logout 后清理', async () => {
    const storage = createMemoryStorage();
    const request = vi.fn((options: {
      url: string;
      method: string;
      header: Record<string, string>;
      success: (res: { statusCode: number; data: unknown; header: Record<string, string> }) => void;
    }) => {
      if (options.url.endsWith('/auth/login')) {
        options.success({
          statusCode: 200,
          data: {
            accessToken: 'tok-access',
            refreshToken: 'tok-refresh',
            tokenType: 'Bearer',
            expiresIn: 3600,
            user: {
              id: 'u-1',
              username: 'manager',
              realName: '张店长',
              phone: '13800000000',
              status: 'ACTIVE',
              roles: [{ id: 'r-1', roleCode: 'STORE_MANAGER', roleName: '店长' }],
              lastLoginAt: '2026-12-19T08:00:00Z',
            },
          },
          header: {},
        });
        return;
      }
      if (options.url.endsWith('/auth/me')) {
        options.success({
          statusCode: 200,
          data: {
            id: 'u-1',
            username: 'manager',
            realName: '张店长',
            phone: '13800000000',
            status: 'ACTIVE',
            roles: [{ id: 'r-1', roleCode: 'STORE_MANAGER', roleName: '店长' }],
            lastLoginAt: '2026-12-19T08:00:00Z',
          },
          header: {},
        });
        return;
      }
      if (options.url.endsWith('/auth/me/permissions')) {
        options.success({
          statusCode: 200,
          data: {
            userId: 'u-1',
            permissionVersion: 2,
            permissions: ['business:daily:list', 'business:daily:approve'],
          },
          header: {},
        });
        return;
      }
      if (options.url.endsWith('/auth/logout')) {
        options.success({ statusCode: 204, data: '', header: {} });
      }
    });

    vi.stubGlobal('uni', { ...storage, request });

    const authStore = useAuthStore();
    const ok = await authStore.login('manager', 'secret');
    expect(ok).toBe(true);
    expect(authStore.isAuthenticated).toBe(true);
    expect(authStore.displayName).toBe('张店长');
    expect(authStore.roleNames).toEqual(['店长']);
    expect(authStore.hasPermission('business:daily:approve')).toBe(true);
    expect(authStore.permissionVersion).toBe(2);
    expect(storage.setStorageSync).toHaveBeenCalledWith('nbs_miniapp_access_token', 'tok-access');

    await authStore.logout();
    expect(authStore.isAuthenticated).toBe(false);
    expect(authStore.permissions).toEqual([]);
    expect(storage.removeStorageSync).toHaveBeenCalledWith('nbs_miniapp_access_token');
  });

  it('未输入账号或密码时拒绝发请求', async () => {
    const request = vi.fn();
    vi.stubGlobal('uni', { ...createMemoryStorage(), request });

    const authStore = useAuthStore();
    const ok = await authStore.login('  ', '');
    expect(ok).toBe(false);
    expect(authStore.error).toContain('用户名和密码');
    expect(request).not.toHaveBeenCalled();
  });
});

describe('miniapp menu store helpers', () => {
  it('按本地白名单过滤菜单并生成首页入口与动态 Tab', () => {
    const warnSpy = vi.spyOn(console, 'warn').mockImplementation(() => {});
    const rawItems: MenuItemDto[] = [
      {
        menuCode: 'mini.home',
        menuName: '门店首页',
        menuType: 'PAGE',
        componentKey: 'mini.home',
        routePath: '/evil/override',
        sortOrder: 1,
        isTab: true,
        permissionCode: null,
        children: [],
      },
      {
        menuCode: 'mini.evil',
        menuName: '非法菜单',
        menuType: 'PAGE',
        componentKey: 'mini.unknown',
        routePath: '/pages/evil/index',
        sortOrder: 2,
        isTab: true,
        permissionCode: null,
        children: [],
      },
      {
        menuCode: 'mini.dir',
        menuName: '经营中心',
        menuType: 'DIRECTORY',
        sortOrder: 3,
        isTab: false,
        permissionCode: null,
        children: [
          {
            menuCode: 'mini.review',
            menuName: '店长审核',
            menuType: 'MENU',
            componentKey: 'mini.daily.review',
            sortOrder: 4,
            isTab: false,
            permissionCode: 'business:daily:approve',
            children: [],
          },
          {
            menuCode: 'mini.action',
            menuName: '审核按钮',
            menuType: 'ACTION',
            componentKey: 'mini.daily.review',
            sortOrder: 5,
            isTab: false,
            permissionCode: 'business:daily:approve',
            children: [],
          },
        ],
      },
      {
        menuCode: 'mini.profile',
        menuName: '我的',
        menuType: 'PAGE',
        componentKey: 'mini.profile',
        sortOrder: 10,
        isTab: true,
        permissionCode: null,
        children: [],
      },
    ];

    const filtered = filterAllowedMiniappMenus(rawItems);
    expect(filtered.rejectedKeys).toEqual(['mini.unknown']);
    expect(filtered.items[0]?.routePath).toBe('/pages/index/index');

    const tabs = extractDynamicTabMenus(filtered.items);
    expect(tabs.map((t) => t.menuCode)).toEqual(['mini.home', 'mini.profile']);

    const entries = extractDynamicEntryMenus(filtered.items);
    expect(entries.map((e) => e.menuCode)).toEqual(['mini.home', 'mini.review', 'mini.profile']);

    const menuStore = useMenuStore();
    const response: MenuTreeResponse = {
      platform: 'MINIAPP',
      menuVersion: 7,
      items: rawItems,
    };
    menuStore.applyMenuResponse(response);
    expect(menuStore.menuVersion).toBe(7);
    expect(menuStore.flatEntryMenus.map((e) => e.menuName)).toEqual(['门店首页', '店长审核', '我的']);
    expect(menuStore.tabs.map((t) => t.menuName)).toEqual(['门店首页', '我的']);
    expect(warnSpy).toHaveBeenCalled();
  });
});
