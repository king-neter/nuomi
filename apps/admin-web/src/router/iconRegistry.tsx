import type { ReactNode } from 'react';
import {
  AppstoreOutlined,
  AuditOutlined,
  BarChartOutlined,
  CheckSquareOutlined,
  DashboardOutlined,
  DatabaseOutlined,
  EditOutlined,
  FileTextOutlined,
  HomeOutlined,
  MenuOutlined,
  SafetyCertificateOutlined,
  SafetyOutlined,
  SettingOutlined,
  ShopOutlined,
  TeamOutlined,
  UploadOutlined,
  UserOutlined,
} from '@ant-design/icons';

/**
 * 菜单图标白名单映射。
 * 未知或不安全的 icon key 一律忽略（返回 null）。
 */
const ICON_MAP: Readonly<Record<string, () => ReactNode>> = Object.freeze({
  dashboard: () => <DashboardOutlined />,
  user: () => <UserOutlined />,
  users: () => <TeamOutlined />,
  team: () => <TeamOutlined />,
  safety: () => <SafetyOutlined />,
  shield: () => <SafetyCertificateOutlined />,
  menu: () => <MenuOutlined />,
  audit: () => <AuditOutlined />,
  file: () => <FileTextOutlined />,
  'file-text': () => <FileTextOutlined />,
  setting: () => <SettingOutlined />,
  home: () => <HomeOutlined />,
  chart: () => <BarChartOutlined />,
  'bar-chart': () => <BarChartOutlined />,
  check: () => <CheckSquareOutlined />,
  'check-square': () => <CheckSquareOutlined />,
  edit: () => <EditOutlined />,
  appstore: () => <AppstoreOutlined />,
  database: () => <DatabaseOutlined />,
  shop: () => <ShopOutlined />,
  upload: () => <UploadOutlined />,
});

export const SUPPORTED_MENU_ICON_KEYS = Object.freeze(Object.keys(ICON_MAP));

export function resolveMenuIcon(iconKey?: string | null): ReactNode {
  if (!iconKey) {
    return null;
  }
  if (!Object.prototype.hasOwnProperty.call(ICON_MAP, iconKey)) {
    return null;
  }
  return ICON_MAP[iconKey]();
}
