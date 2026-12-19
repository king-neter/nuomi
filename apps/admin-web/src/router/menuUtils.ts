import type { MenuItemDto } from './menuTypes';

export interface FlattenedMenuRoute {
  menuCode: string;
  menuName: string;
  routePath: string;
  componentKey: string | null | undefined;
  permissionCode: string | null;
  parentKeys: string[];
}

export function normalizeRoutePath(raw?: string | null): string | null {
  if (!raw) {
    return null;
  }
  const trimmed = raw.trim();
  if (!trimmed.startsWith('/')) {
    return null;
  }
  if (trimmed.length > 1 && trimmed.endsWith('/')) {
    return trimmed.slice(0, -1);
  }
  return trimmed;
}

export function sortMenuItems(items: MenuItemDto[]): MenuItemDto[] {
  return [...items].sort((a, b) => a.sortOrder - b.sortOrder);
}

export function flattenMenuRoutes(
  items: MenuItemDto[],
  parentKeys: string[] = [],
): FlattenedMenuRoute[] {
  const result: FlattenedMenuRoute[] = [];
  const seenPaths = new Set<string>();

  const walk = (list: MenuItemDto[], parents: string[]) => {
    for (const item of sortMenuItems(list)) {
      if (item.menuType === 'ACTION') {
        continue;
      }
      const nextParents =
        item.menuType === 'DIRECTORY' ? [...parents, item.menuCode] : parents;

      const normalizedPath = normalizeRoutePath(item.routePath);
      if (item.menuType !== 'DIRECTORY' && normalizedPath && !seenPaths.has(normalizedPath)) {
        seenPaths.add(normalizedPath);
        result.push({
          menuCode: item.menuCode,
          menuName: item.menuName,
          routePath: normalizedPath,
          componentKey: item.componentKey,
          permissionCode: item.permissionCode,
          parentKeys: parents,
        });
      }

      if (item.children && item.children.length > 0) {
        walk(item.children, nextParents);
      }
    }
  };

  walk(items, parentKeys);
  return result;
}
