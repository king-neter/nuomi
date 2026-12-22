-- =============================================================================
-- NBS 将小程序固定底部导航（首页、我的）从动态菜单配置表中移除
-- 说明：首页(/pages/index/index)、报表(/pages/report/index)、我的(/pages/user/index)
--       已由小程序 pages.json 原生 tabBar 默认提供，不再依赖后台动态菜单配置。
-- =============================================================================

DELETE FROM role_menus WHERE menu_id IN (
  SELECT id FROM menus WHERE platform = 'MINIAPP' AND menu_code IN ('mini.home', 'mini.profile')
);
DELETE FROM menus WHERE platform = 'MINIAPP' AND menu_code IN ('mini.home', 'mini.profile');

UPDATE menus
SET is_tab = FALSE, tab_order = NULL
WHERE platform = 'MINIAPP';
