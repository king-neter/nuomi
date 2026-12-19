import type { ComponentType } from 'react';
import { DashboardPage } from '../pages/DashboardPage';

/**
 * 动态菜单本地静态组件白名单（NBS V1.2 第 7.2 节）
 * 严禁使用数据库字段直接拼接动态 import 路径。
 */
export const ADMIN_COMPONENT_REGISTRY: Readonly<Record<string, ComponentType>> =
  Object.freeze({
    'admin.dashboard': DashboardPage,
  });

export function resolveAdminComponent(componentKey: string | null | undefined): ComponentType | null {
  if (!componentKey) {
    return null;
  }
  if (!Object.prototype.hasOwnProperty.call(ADMIN_COMPONENT_REGISTRY, componentKey)) {
    return null;
  }
  return ADMIN_COMPONENT_REGISTRY[componentKey];
}
