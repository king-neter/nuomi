import { useMemo, type ReactNode } from 'react';
import { Button, Result, Spin } from 'antd';
import { Navigate, Route, Routes, useLocation } from 'react-router-dom';
import { AdminLayout } from '../layouts/AdminLayout';
import { ForbiddenPage } from '../pages/ForbiddenPage';
import { LoginPage } from '../pages/LoginPage';
import { NotFoundPage } from '../pages/NotFoundPage';
import { UnknownComponentPage } from '../pages/UnknownComponentPage';
import { PERMISSIONS } from '../permissions/registry';
import { useAuth } from '../stores/authContext';
import { resolveAdminComponent } from './componentRegistry';
import { flattenMenuRoutes } from './menuUtils';

const KNOWN_ROUTE_DEFAULT_PERMISSIONS: Readonly<Record<string, string>> = Object.freeze({
  '/business/dailies': PERMISSIONS.BUSINESS_DAILY_LIST,
  '/business/reviews': PERMISSIONS.BUSINESS_DAILY_APPROVE,
  '/business/reports': PERMISSIONS.BUSINESS_REPORT_MONTHLY,
  '/workflow/tasks': PERMISSIONS.WORKFLOW_TASK_LIST,
  '/system/users': PERMISSIONS.SYSTEM_USER_LIST,
  '/system/roles': PERMISSIONS.SYSTEM_ROLE_LIST,
  '/system/menus': PERMISSIONS.SYSTEM_MENU_LIST,
  '/system/dicts': PERMISSIONS.SYSTEM_DICT_LIST,
  '/system/workflows': PERMISSIONS.WORKFLOW_DEFINITION_LIST,
  '/system/audits': PERMISSIONS.SYSTEM_ROLE_LIST,
});

function RequireAuth({ children }: { children: ReactNode }) {
  const { status, sessionError, retryBootstrap, logout } = useAuth();
  const location = useLocation();

  if (status === 'loading') {
    return (
      <div
        style={{
          minHeight: '100vh',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'center',
          background: 'var(--canvas)',
        }}
      >
        <Spin size="large" description="正在验证登录状态与权限..." />
      </div>
    );
  }

  if (status === 'unauthenticated') {
    return <Navigate to="/login" replace state={{ from: location }} />;
  }

  if (status === 'error') {
    return (
      <div
        style={{
          minHeight: '100vh',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'center',
          background: 'var(--canvas)',
          padding: 24,
        }}
      >
        <Result
          status="error"
          title="初始化会话失败"
          subTitle={sessionError || '无法加载用户信息与菜单配置'}
          extra={[
            <Button key="retry" type="primary" onClick={() => void retryBootstrap()}>
              重试
            </Button>,
            <Button key="logout" onClick={() => void logout()}>
              返回登录
            </Button>,
          ]}
        />
      </div>
    );
  }

  return <>{children}</>;
}

export function AppRouter() {
  const { menus, hasPermission } = useAuth();

  const dynamicRoutes = useMemo(() => flattenMenuRoutes(menus), [menus]);
  const dynamicPaths = useMemo(
    () => new Set(dynamicRoutes.map((route) => route.routePath)),
    [dynamicRoutes],
  );
  const firstAuthorizedPath = useMemo(
    () =>
      dynamicRoutes.find(
        (route) => route.routePath !== '/' && (!route.permissionCode || hasPermission(route.permissionCode)),
      )?.routePath ?? null,
    [dynamicRoutes, hasPermission],
  );

  const renderDynamicElement = (
    componentKey: string | null | undefined,
    permissionCode: string | null,
  ) => {
    if (permissionCode && !hasPermission(permissionCode)) {
      return <ForbiddenPage />;
    }
    const PageComponent = resolveAdminComponent(componentKey);
    if (!PageComponent) {
      return <UnknownComponentPage componentKey={componentKey} />;
    }
    return <PageComponent />;
  };

  return (
    <Routes>
      <Route path="/login" element={<LoginPage />} />
      <Route
        element={
          <RequireAuth>
            <AdminLayout />
          </RequireAuth>
        }
      >
        {dynamicRoutes.map((route) =>
          route.routePath === '/' ? (
            <Route
              key={route.menuCode}
              index
              element={renderDynamicElement(route.componentKey, route.permissionCode)}
            />
          ) : (
            <Route
              key={route.menuCode}
              path={route.routePath}
              element={renderDynamicElement(route.componentKey, route.permissionCode)}
            />
          ),
        )}

        {!dynamicPaths.has('/') && (
          <Route
            index
            element={
              firstAuthorizedPath ? (
                <Navigate to={firstAuthorizedPath} replace />
              ) : (
                <ForbiddenPage />
              )
            }
          />
        )}

        {Object.entries(KNOWN_ROUTE_DEFAULT_PERMISSIONS).map(([path, defaultPermission]) =>
          dynamicPaths.has(path) ? null : (
            <Route
              key={`guard-${path}`}
              path={path}
              element={hasPermission(defaultPermission) ? <NotFoundPage /> : <ForbiddenPage />}
            />
          ),
        )}

        <Route path="/403" element={<ForbiddenPage />} />
        <Route path="*" element={<NotFoundPage />} />
      </Route>
    </Routes>
  );
}
