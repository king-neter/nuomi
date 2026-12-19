export type MenuPlatform = 'ADMIN' | 'MINIAPP';

export type MenuType = 'DIRECTORY' | 'MENU' | 'PAGE' | 'ACTION';

export interface MenuItemDto {
  menuCode: string;
  menuName: string;
  menuType: MenuType;
  routePath?: string | null;
  componentKey?: string | null;
  icon?: string | null;
  sortOrder: number;
  isTab: boolean;
  tabOrder?: number | null;
  permissionCode: string | null;
  children: MenuItemDto[];
}

export interface MenuTreeResponse {
  platform: MenuPlatform;
  menuVersion: number;
  items: MenuItemDto[];
}
