import { App as AntApp, ConfigProvider } from 'antd';
import zhCN from 'antd/locale/zh_CN';
import { BrowserRouter } from 'react-router-dom';
import { AppRouter } from './router/AppRouter';
import { AuthProvider } from './stores/auth';

export function App() {
  return (
    <ConfigProvider
      locale={zhCN}
      theme={{
        token: {
          colorPrimary: '#0b7c82',
          colorInfo: '#0b7c82',
          colorSuccess: '#2e8b57',
          colorWarning: '#d68a24',
          colorError: '#cf3f3f',
          colorLink: '#0b7c82',
          colorText: '#17272d',
          colorTextSecondary: '#5d7178',
          colorTextTertiary: '#8a9ba0',
          colorBorder: '#d5e0e2',
          colorBorderSecondary: '#e2eaec',
          colorBgLayout: '#f3f6f7',
          colorBgContainer: '#ffffff',
          colorFillAlter: '#f6f9fa',
          colorFillTertiary: '#f3f7f8',
          colorFillQuaternary: '#f7fafa',
          borderRadius: 8,
          borderRadiusLG: 14,
          borderRadiusSM: 6,
          controlHeight: 36,
          fontSize: 14,
          fontFamily: "'PingFang SC', 'Microsoft YaHei', 'Noto Sans SC', 'Segoe UI', sans-serif",
          boxShadowSecondary: '0 16px 36px -14px rgba(16, 32, 38, 0.28)',
        },
        components: {
          Layout: {
            headerBg: '#ffffff',
            bodyBg: '#f3f6f7',
            siderBg: '#0c1b22',
            headerHeight: 64,
            headerPadding: '0 24px',
          },
          Card: {
            headerBg: 'transparent',
            headerFontSize: 15,
            paddingLG: 20,
          },
          Table: {
            headerBg: '#f6f9fa',
            headerColor: '#50646a',
            headerSplitColor: 'transparent',
            borderColor: '#e8eff0',
            rowHoverBg: '#f2fafa',
            cellPaddingBlock: 12,
            footerBg: '#fbf7ee',
          },
          Menu: {
            darkItemBg: 'transparent',
            darkSubMenuItemBg: 'transparent',
            itemBorderRadius: 10,
            itemMarginBlock: 3,
            itemHeight: 40,
          },
          Button: {
            primaryShadow: 'none',
            defaultShadow: 'none',
            fontWeight: 500,
          },
          Statistic: {
            contentFontSize: 26,
          },
          Descriptions: {
            labelBg: '#f6f9fa',
          },
          Modal: {
            titleFontSize: 16,
          },
          Input: {
            activeShadow: '0 0 0 3px rgba(11, 124, 130, 0.22)',
          },
        },
      }}
    >
      <AntApp>
        <BrowserRouter>
          <AuthProvider>
            <AppRouter />
          </AuthProvider>
        </BrowserRouter>
      </AntApp>
    </ConfigProvider>
  );
}
