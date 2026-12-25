import { useEffect, useMemo, useSyncExternalStore } from 'react';
import { fetchDictData, type DictItem } from '../api/dicts';

const EMPTY_ITEMS: DictItem[] = [];

const dictCache = new Map<string, DictItem[]>();
const dictInFlight = new Map<string, Promise<DictItem[]>>();
const dictFailed = new Set<string>();
const subscribers = new Set<() => void>();

function notifySubscribers(): void {
  subscribers.forEach((listener) => listener());
}

function subscribe(listener: () => void): () => void {
  subscribers.add(listener);
  return () => {
    subscribers.delete(listener);
  };
}

function ensureDictLoaded(dictCode: string): void {
  if (!dictCode || dictCache.has(dictCode) || dictInFlight.has(dictCode) || dictFailed.has(dictCode)) {
    return;
  }

  const promise = fetchDictData(dictCode)
    .then((res) => {
      dictFailed.delete(dictCode);
      dictCache.set(dictCode, res.items);
      notifySubscribers();
      return res.items;
    })
    .catch(() => {
      dictFailed.add(dictCode);
      notifySubscribers();
      return EMPTY_ITEMS;
    })
    .finally(() => {
      dictInFlight.delete(dictCode);
    });

  dictInFlight.set(dictCode, promise);
}

/**
 * 清理指定或全部字典缓存并通知所有已挂载订阅方重新拉取。
 * 在字典管理页面增删改字典项或字典类型后调用。
 */
export function invalidateDictCache(dictCode?: string): void {
  if (dictCode) {
    dictCache.delete(dictCode);
    dictInFlight.delete(dictCode);
    dictFailed.delete(dictCode);
  } else {
    dictCache.clear();
    dictInFlight.clear();
    dictFailed.clear();
  }
  notifySubscribers();
}

export interface DictDataState {
  items: DictItem[];
  loading: boolean;
  getDictItem: (value: string | null | undefined) => DictItem | undefined;
  getDictLabel: (value: string | null | undefined, fallback?: string) => string;
}

/**
 * 从后端公共字典接口（POST /api/v1/dicts/data/{dictCode}）读取启用字典项。
 * 内置模块级缓存与并发去重，列表场景下多个标签共享同一次请求。
 */
export function useDictData(dictCode: string): DictDataState {
  const items = useSyncExternalStore(
    subscribe,
    () => dictCache.get(dictCode) ?? EMPTY_ITEMS,
    () => EMPTY_ITEMS,
  );

  const hasLoaded = useSyncExternalStore(
    subscribe,
    () => dictCache.has(dictCode) || dictFailed.has(dictCode),
    () => false,
  );

  useEffect(() => {
    ensureDictLoaded(dictCode);
  }, [dictCode, hasLoaded]);

  return useMemo(() => {
    const byValue = new Map(items.map((item) => [item.itemValue, item]));
    const getDictItem = (value: string | null | undefined): DictItem | undefined => {
      if (value === null || value === undefined) {
        return undefined;
      }
      return byValue.get(value);
    };
    const getDictLabel = (value: string | null | undefined, fallback?: string): string => {
      if (value === null || value === undefined || value === '') {
        return fallback ?? '-';
      }
      return byValue.get(value)?.itemLabel ?? fallback ?? value;
    };
    return {
      items,
      loading: !hasLoaded,
      getDictItem,
      getDictLabel,
    };
  }, [items, hasLoaded]);
}
