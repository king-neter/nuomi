import type { ComponentType } from 'react';
import { AuditsPage } from '../pages/AuditsPage';
import { DailiesPage } from '../pages/DailiesPage';
import { DashboardPage } from '../pages/DashboardPage';
import { DictsPage } from '../pages/DictsPage';
import { MenusPage } from '../pages/MenusPage';
import { ReportsPage } from '../pages/ReportsPage';
import { ReviewsPage } from '../pages/ReviewsPage';
import { RolesPage } from '../pages/RolesPage';
import { UsersPage } from '../pages/UsersPage';
import { WorkflowDefinitionsPage } from '../pages/WorkflowDefinitionsPage';
import { WorkflowTasksPage } from '../pages/WorkflowTasksPage';

/**
 * 动态菜单本地静态组件白名单（NBS V1.2 第 7.2 节）
 * 严禁使用数据库字段直接拼接动态 import 路径。
 */
export const ADMIN_COMPONENT_REGISTRY: Readonly<Record<string, ComponentType>> =
  Object.freeze({
    'admin.dashboard': DashboardPage,
    'admin.dailies': DailiesPage,
    'admin.reviews': ReviewsPage,
    'admin.reports': ReportsPage,
    'admin.users': UsersPage,
    'admin.roles': RolesPage,
    'admin.menus': MenusPage,
    'admin.dicts': DictsPage,
    'admin.audits': AuditsPage,
    'admin.workflow.tasks': WorkflowTasksPage,
    'admin.workflow.definitions': WorkflowDefinitionsPage,
  });

export const REGISTERED_ADMIN_COMPONENT_KEYS = Object.freeze(
  Object.keys(ADMIN_COMPONENT_REGISTRY),
);

export function resolveAdminComponent(componentKey: string | null | undefined): ComponentType | null {
  if (!componentKey) {
    return null;
  }
  if (!Object.prototype.hasOwnProperty.call(ADMIN_COMPONENT_REGISTRY, componentKey)) {
    return null;
  }
  return ADMIN_COMPONENT_REGISTRY[componentKey];
}
