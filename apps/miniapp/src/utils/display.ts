import type { DashboardStoreDto } from '@/api/types';

export interface MenuVisualMeta {
  glyph: string;
  accentBg: string;
  accentColor: string;
  hint: string;
}

const DEFAULT_MENU_META: MenuVisualMeta = {
  glyph: '◈',
  accentBg: '#eff6ff',
  accentColor: '#1d4ed8',
  hint: '动态授权入口',
};

const MENU_VISUAL_MAP: Record<string, MenuVisualMeta> = {
  'mini.home': {
    glyph: '⌂',
    accentBg: '#eff6ff',
    accentColor: '#1677ff',
    hint: '门店概览',
  },
  'mini.daily.edit': {
    glyph: '✎',
    accentBg: '#ecfeff',
    accentColor: '#0891b2',
    hint: '日报录入',
  },
  'mini.daily.mine': {
    glyph: '▤',
    accentBg: '#f0fdf4',
    accentColor: '#16a34a',
    hint: '提交记录',
  },
  'mini.daily.review': {
    glyph: '✓',
    accentBg: '#fef3c7',
    accentColor: '#d97706',
    hint: '店长审核',
  },
  'mini.daily.detail': {
    glyph: '☰',
    accentBg: '#f5f3ff',
    accentColor: '#7c3aed',
    hint: '日报明细',
  },
  'mini.report': {
    glyph: '▥',
    accentBg: '#fff1f2',
    accentColor: '#e11d48',
    hint: '经营报表',
  },
  'mini.profile': {
    glyph: '◎',
    accentBg: '#f1f5f9',
    accentColor: '#334155',
    hint: '个人中心',
  },
};

export function getMenuVisualMeta(componentKey: string | null | undefined): MenuVisualMeta {
  if (componentKey && Object.prototype.hasOwnProperty.call(MENU_VISUAL_MAP, componentKey)) {
    return MENU_VISUAL_MAP[componentKey];
  }
  return DEFAULT_MENU_META;
}

export function getTabGlyph(componentKey: string | null | undefined): string {
  return getMenuVisualMeta(componentKey).glyph;
}

export function isServiceHealthy(status: string | null | undefined): boolean {
  if (!status) {
    return false;
  }
  const normalized = status.trim().toUpperCase();
  return (
    normalized === 'UP' ||
    normalized === 'OK' ||
    normalized === 'HEALTHY' ||
    normalized === 'CONNECTED' ||
    normalized === 'ONLINE'
  );
}

export function formatStoreDisplayName(
  stores: readonly DashboardStoreDto[] | undefined,
  explicitStoreName?: string | null,
): string {
  if (explicitStoreName && explicitStoreName.trim().length > 0) {
    return explicitStoreName.trim();
  }
  if (!stores || stores.length === 0) {
    return '暂未返回门店信息';
  }
  const first = stores[0];
  const label = first.storeName || first.storeCode || '';
  if (!label) {
    return `共 ${stores.length} 家门店`;
  }
  return stores.length > 1 ? `${label} 等 ${stores.length} 家` : label;
}

export function formatDateTime(value: string | null | undefined): string {
  if (!value) {
    return '暂无记录';
  }
  const parsed = new Date(value);
  if (Number.isNaN(parsed.getTime())) {
    return value;
  }
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${parsed.getFullYear()}-${pad(parsed.getMonth() + 1)}-${pad(parsed.getDate())} ${pad(parsed.getHours())}:${pad(parsed.getMinutes())}`;
}
