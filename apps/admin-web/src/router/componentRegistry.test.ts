import { describe, expect, it } from 'vitest';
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
import { REGISTERED_ADMIN_COMPONENT_KEYS, resolveAdminComponent } from './componentRegistry';
import { resolveMenuIcon } from './iconRegistry';
import { flattenMenuRoutes } from './menuUtils';

describe('resolveAdminComponent', () => {
  it('resolves all registered whitelisted component keys', () => {
    expect(resolveAdminComponent('admin.dashboard')).toBe(DashboardPage);
    expect(resolveAdminComponent('admin.dailies')).toBe(DailiesPage);
    expect(resolveAdminComponent('admin.reviews')).toBe(ReviewsPage);
    expect(resolveAdminComponent('admin.reports')).toBe(ReportsPage);
    expect(resolveAdminComponent('admin.users')).toBe(UsersPage);
    expect(resolveAdminComponent('admin.roles')).toBe(RolesPage);
    expect(resolveAdminComponent('admin.menus')).toBe(MenusPage);
    expect(resolveAdminComponent('admin.dicts')).toBe(DictsPage);
    expect(resolveAdminComponent('admin.audits')).toBe(AuditsPage);
    expect(resolveAdminComponent('admin.workflow.tasks')).toBe(WorkflowTasksPage);
    expect(resolveAdminComponent('admin.workflow.definitions')).toBe(WorkflowDefinitionsPage);
    expect(REGISTERED_ADMIN_COMPONENT_KEYS).toEqual([
      'admin.dashboard',
      'admin.dailies',
      'admin.reviews',
      'admin.reports',
      'admin.users',
      'admin.roles',
      'admin.menus',
      'admin.dicts',
      'admin.audits',
      'admin.workflow.tasks',
      'admin.workflow.definitions',
    ]);
  });

  it('rejects unknown, empty, and prototype-chain keys', () => {
    expect(resolveAdminComponent(null)).toBeNull();
    expect(resolveAdminComponent(undefined)).toBeNull();
    expect(resolveAdminComponent('')).toBeNull();
    expect(resolveAdminComponent('../pages/SecretPage')).toBeNull();
    expect(resolveAdminComponent('toString')).toBeNull();
    expect(resolveAdminComponent('constructor')).toBeNull();
    expect(resolveAdminComponent('__proto__')).toBeNull();
  });
});

describe('resolveMenuIcon', () => {
  it('returns icon node for whitelisted keys and null for unknown/prototype keys', () => {
    expect(resolveMenuIcon('dashboard')).not.toBeNull();
    expect(resolveMenuIcon('file')).not.toBeNull();
    expect(resolveMenuIcon('check')).not.toBeNull();
    expect(resolveMenuIcon('chart')).not.toBeNull();
    expect(resolveMenuIcon('user')).not.toBeNull();
    expect(resolveMenuIcon('safety')).not.toBeNull();
    expect(resolveMenuIcon('menu')).not.toBeNull();
    expect(resolveMenuIcon('audit')).not.toBeNull();
    expect(resolveMenuIcon('unknown-icon')).toBeNull();
    expect(resolveMenuIcon('toString')).toBeNull();
    expect(resolveMenuIcon('__proto__')).toBeNull();
    expect(resolveMenuIcon(null)).toBeNull();
  });
});

describe('flattenMenuRoutes', () => {
  it('flattens nested directory menus in sort order and excludes actions', () => {
    const routes = flattenMenuRoutes([
      {
        menuCode: 'system',
        menuName: '系统管理',
        menuType: 'DIRECTORY',
        sortOrder: 20,
        isTab: false,
        permissionCode: null,
        children: [
          {
            menuCode: 'admin.roles',
            menuName: '角色与权限',
            menuType: 'MENU',
            routePath: '/system/roles/',
            componentKey: 'admin.roles',
            sortOrder: 2,
            isTab: false,
            permissionCode: 'system:role:list',
            children: [],
          },
          {
            menuCode: 'admin.users',
            menuName: '用户管理',
            menuType: 'MENU',
            routePath: '/system/users',
            componentKey: 'admin.users',
            sortOrder: 1,
            isTab: false,
            permissionCode: 'system:user:list',
            children: [
              {
                menuCode: 'admin.users.create',
                menuName: '新建用户',
                menuType: 'ACTION',
                routePath: '/system/users/create',
                componentKey: null,
                sortOrder: 1,
                isTab: false,
                permissionCode: 'system:user:create',
                children: [],
              },
            ],
          },
        ],
      },
      {
        menuCode: 'admin.dashboard',
        menuName: '经营总览',
        menuType: 'PAGE',
        routePath: '/',
        componentKey: 'admin.dashboard',
        sortOrder: 1,
        isTab: false,
        permissionCode: null,
        children: [],
      },
    ]);

    expect(routes.map((r) => r.routePath)).toEqual(['/', '/system/users', '/system/roles']);
    expect(routes[1].parentKeys).toEqual(['system']);
  });
});
