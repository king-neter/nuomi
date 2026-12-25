<script setup lang="ts">
/**
 * 自定义底部 TabBar（与 src/pages.json 中 tabBar.custom: true 配合）。
 * 由各 Tab 页直接引入渲染，共享 Pinia 响应式状态；
 * 根据登录状态、角色权限及后端下发的 MINIAPP 菜单动态显隐「统计报表」Tab。
 */
import { computed, onMounted } from 'vue';
import {
  isRegisteredTabPath,
  resolveMiniappPagePath,
} from '@/router/pageRegistry';
import { useAuthStore } from '@/stores/auth';
import { useMenuStore, type MiniappEntryItem, type MiniappTabItem } from '@/stores/menu';
import { useTabBarStore } from '@/stores/tabbar';

interface Props {
  activePath?: string;
}

const props = defineProps<Props>();

interface DisplayTabItem {
  menuCode: string;
  componentKey: string;
  text: string;
  pagePath: string;
  iconPath: string;
  selectedIconPath: string;
}

const authStore = useAuthStore();
const menuStore = useMenuStore();
const tabBarStore = useTabBarStore();

const currentPath = computed(() => props.activePath || tabBarStore.activePath);

const canShowReportTab = computed(() => {
  if (!authStore.isAuthenticated) {
    return false;
  }
  if (!authStore.canViewReports) {
    return false;
  }
  if (menuStore.menuVersion !== null) {
    const hasReportMenu = menuStore.tabs.some((tab: MiniappTabItem) => tab.componentKey === 'mini.report')
      || menuStore.flatEntryMenus.some((item: MiniappEntryItem) => item.componentKey === 'mini.report');
    return hasReportMenu;
  }
  return true;
});

const displayTabs = computed<readonly DisplayTabItem[]>(() => {
  const tabs: DisplayTabItem[] = [
    {
      menuCode: 'mini.home',
      componentKey: 'mini.home',
      text: '首页',
      pagePath: '/pages/index/index',
      iconPath: '/static/home1.png',
      selectedIconPath: '/static/home.png',
    },
  ];

  if (canShowReportTab.value) {
    tabs.push({
      menuCode: 'mini.report',
      componentKey: 'mini.report',
      text: '统计报表',
      pagePath: '/pages/report/index',
      iconPath: '/static/managercenter2.png',
      selectedIconPath: '/static/managercenter.png',
    });
  }

  tabs.push({
    menuCode: 'mini.profile',
    componentKey: 'mini.profile',
    text: '我的',
    pagePath: '/pages/user/index',
    iconPath: '/static/personcenter3.png',
    selectedIconPath: '/static/personcenter.png',
  });

  return tabs;
});

function syncFromCurrentPages(): void {
  try {
    const pages = getCurrentPages();
    const active = pages[pages.length - 1];
    if (active?.route) {
      tabBarStore.setActivePath(active.route);
    }
  } catch {
    // 忽略尚未初始化页面栈的情况
  }
}

function handleSwitch(item: DisplayTabItem): void {
  const targetPath = resolveMiniappPagePath(item.componentKey);
  if (!targetPath || !isRegisteredTabPath(targetPath)) {
    console.warn('[CustomTabBar] 已拒绝未注册或非预注册 Tab 页面跳转:', item.componentKey);
    return;
  }

  if (targetPath === currentPath.value) {
    return;
  }

  tabBarStore.setActivePath(targetPath);
  uni.switchTab({
    url: targetPath,
  });
}

onMounted(() => {
  authStore.hydrateFromStorage();
  syncFromCurrentPages();
});
</script>

<template>
  <view class="tab-bar-wrap">
    <view class="tab-bar">
      <view
        v-for="item in displayTabs"
        :key="item.menuCode"
        class="tab-item"
        :class="{ active: currentPath === item.pagePath }"
        @tap="handleSwitch(item)"
      >
        <image
          class="tab-icon"
          :src="currentPath === item.pagePath ? item.selectedIconPath : item.iconPath"
          mode="aspectFit"
        />
        <text class="tab-text">{{ item.text }}</text>
      </view>
    </view>
  </view>
</template>

<style scoped>
.tab-bar-wrap {
  position: fixed;
  right: 0;
  bottom: 0;
  left: 0;
  z-index: 999;
  padding-bottom: env(safe-area-inset-bottom);
  background-color: #ffffff;
  border-top: 1rpx solid #e2e8f0;
  box-shadow: 0 -4rpx 16rpx rgba(15, 23, 42, 0.04);
}

/* #ifdef H5 */
.tab-bar-wrap {
  max-width: 480px;
  margin: 0 auto;
}
/* #endif */

.tab-bar {
  display: flex;
  align-items: center;
  justify-content: space-around;
  height: 100rpx;
}

.tab-item {
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  height: 100%;
  gap: 6rpx;
}

.tab-icon {
  width: 44rpx;
  height: 44rpx;
}

.tab-text {
  font-size: 20rpx;
  line-height: 1.2;
  color: #64748b;
}

.tab-item.active .tab-text {
  font-weight: 600;
  color: #1677ff;
}
</style>
