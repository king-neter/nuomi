import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  MINIAPP_PAGE_REGISTRY,
  assertMiniappPagePath,
  isRegisteredMiniappPageKey,
  navigateByComponentKey,
  resolveMiniappPagePath,
} from './pageRegistry';

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe('MINIAPP_PAGE_REGISTRY', () => {
  it('映射所有 7 个白名单 componentKey 到已注册页面路径', () => {
    expect(MINIAPP_PAGE_REGISTRY).toEqual({
      'mini.home': '/pages/index/index',
      'mini.daily.edit': '/pages/business/edit',
      'mini.daily.mine': '/pages/business/my-records',
      'mini.daily.review': '/pages/business/review',
      'mini.daily.detail': '/pages/business/detail',
      'mini.report': '/pages/report/index',
      'mini.profile': '/pages/user/index',
    });

    for (const [key, expectedPath] of Object.entries(MINIAPP_PAGE_REGISTRY)) {
      expect(isRegisteredMiniappPageKey(key)).toBe(true);
      expect(resolveMiniappPagePath(key)).toBe(expectedPath);
      expect(assertMiniappPagePath(key)).toBe(expectedPath);
    }
  });

  it('拒绝未知 componentKey、空值及任意路径拼接', () => {
    const invalidKeys = [
      '',
      null,
      undefined,
      'mini.unknown',
      '/pages/index/index',
      '/pages/evil/hack',
      '../auth/login',
      'https://evil.example/page',
    ];

    for (const key of invalidKeys) {
      const onRejected = vi.fn();
      expect(isRegisteredMiniappPageKey(key)).toBe(false);
      expect(resolveMiniappPagePath(key, onRejected)).toBeNull();
      expect(onRejected).toHaveBeenCalledWith(key);
      expect(() => assertMiniappPagePath(key)).toThrowError(/未注册的小程序页面标识/);
    }
  });

  it('拒绝原型链属性名防止对象查表逃逸', () => {
    const prototypeKeys = ['toString', 'constructor', '__proto__', 'valueOf', 'hasOwnProperty'];

    for (const key of prototypeKeys) {
      expect(isRegisteredMiniappPageKey(key)).toBe(false);
      expect(resolveMiniappPagePath(key)).toBeNull();
      expect(() => assertMiniappPagePath(key)).toThrowError(/未注册的小程序页面标识/);
    }
  });

  it('navigateByComponentKey 对 Tab 页调用 switchTab、普通页调用 navigateTo、未知 key 拒绝调用', () => {
    const switchTab = vi.fn();
    const navigateTo = vi.fn();
    const warnSpy = vi.spyOn(console, 'warn').mockImplementation(() => {});

    vi.stubGlobal('uni', { switchTab, navigateTo });

    expect(navigateByComponentKey('mini.home')).toBe(true);
    expect(switchTab).toHaveBeenCalledWith({ url: '/pages/index/index' });
    expect(navigateTo).not.toHaveBeenCalled();

    switchTab.mockClear();
    expect(navigateByComponentKey('mini.report')).toBe(true);
    expect(switchTab).toHaveBeenCalledWith({ url: '/pages/report/index' });
    expect(navigateTo).not.toHaveBeenCalled();

    expect(navigateByComponentKey('mini.daily.review')).toBe(true);
    expect(navigateTo).toHaveBeenCalledWith({ url: '/pages/business/review' });

    switchTab.mockClear();
    navigateTo.mockClear();

    expect(navigateByComponentKey('constructor')).toBe(false);
    expect(navigateByComponentKey('/pages/evil/index')).toBe(false);
    expect(switchTab).not.toHaveBeenCalled();
    expect(navigateTo).not.toHaveBeenCalled();
    expect(warnSpy).toHaveBeenCalledTimes(2);
  });
});
