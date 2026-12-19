<script setup lang="ts">
/**
 * 自定义底部悬浮 TabBar（与 src/pages.json 中 tabBar.custom: true 配合）。
 * - 微信小程序端：由框架挂载在底部；
 * - H5 预览端：由各 Tab 页通过 #ifdef H5 条件编译引入。
 * 动态 Tab 排序/显隐严格受限于 src/pages.json tabBar.list 与本地路由白名单。
 */
import { computed, onMounted, ref } from 'vue';
import { onShow } from '@dcloudio/uni-app';
import {
  isRegisteredTabPath,
  resolveMiniappPagePath,
} from '@/router/pageRegistry';
import { useMenuStore } from '@/stores/menu';
import { getTabGlyph } from '@/utils/display';

interface Props {
  activePath?: string;
}

const props = defineProps<Props>();

interface DisplayTabItem {
  menuCode: string;
  componentKey: string;
  text: string;
  pagePath: string;
  glyph: string;
}

const DEFAULT_REGISTERED_TABS: readonly DisplayTabItem[] = [
  { menuCode: 'mini.home', componentKey: 'mini.home', text: '首页', pagePath: '/pages/index/index', glyph: '⌂' },
  { menuCode: 'mini.daily.edit', componentKey: 'mini.daily.edit', text: '录入', pagePath: '/pages/business/edit', glyph: '✎' },
  { menuCode: 'mini.daily.mine', componentKey: 'mini.daily.mine', text: '记录', pagePath: '/pages/business/my-records', glyph: '▤' },
  { menuCode: 'mini.report', componentKey: 'mini.report', text: '报表', pagePath: '/pages/report/index', glyph: '▥' },
  { menuCode: 'mini.profile', componentKey: 'mini.profile', text: '我的', pagePath: '/pages/user/index', glyph: '◎' },
];

const menuStore = useMenuStore();
const detectedPath = ref('/pages/index/index');

const currentPath = computed(() => props.activePath || detectedPath.value);

const displayTabs = computed<readonly DisplayTabItem[]>(() => {
  if (menuStore.menuVersion !== null && menuStore.tabs.length > 0) {
    return menuStore.tabs.map((tab) => ({
      menuCode: tab.menuCode,
      componentKey: tab.componentKey,
      text: tab.menuName,
      pagePath: tab.pagePath,
      glyph: getTabGlyph(tab.componentKey),
    }));
  }
  return DEFAULT_REGISTERED_TABS;
});

function syncCurrentPath(): void {
  try {
    const pages = getCurrentPages();
    const active = pages[pages.length - 1];
    if (active?.route) {
      detectedPath.value = active.route.startsWith('/') ? active.route : `/${active.route}`;
    }
  } catch {
    // 忽略尚未初始化页面栈的情况
  }
}

function handleSwitch(item: DisplayTabItem): void {
  const targetPath = resolveMiniappPagePath(item.componentKey);
  if (!targetPath || !isRegisteredTabPath(targetPath)) {
    console.warn('[custom-tab-bar] 已拒绝未注册或非预注册 Tab 页面跳转:', item.componentKey);
    return;
  }

  if (targetPath === currentPath.value) {
    return;
  }

  uni.switchTab({
    url: targetPath,
    success: () => {
      detectedPath.value = targetPath;
    },
  });
}

onMounted(() => {
  syncCurrentPath();
});

onShow(() => {
  syncCurrentPath();
});
</script>

<template>
  <view class="tab-bar-outer">
    <view class="tab-bar">
      <view
        v-for="item in displayTabs"
        :key="item.menuCode"
        class="tab-item"
        :class="{ active: currentPath === item.pagePath }"
        @tap="handleSwitch(item)"
      >
        <view class="tab-pill">
          <text class="tab-glyph">{{ item.glyph }}</text>
          <text class="tab-text">{{ item.text }}</text>
        </view>
      </view>
    </view>
  </view>
</template>

<style scoped>
.tab-bar-outer {
  position: fixed;
  right: 0;
  bottom: 0;
  left: 0;
  z-index: 999;
  padding: 10rpx 20rpx calc(16rpx + env(safe-area-inset-bottom));
  pointer-events: none;
}

/* #ifdef H5 */
.tab-bar-outer {
  max-width: 480px;
  margin: 0 auto;
}
/* #endif */

.tab-bar {
  display: flex;
  align-items: center;
  justify-content: space-around;
  height: 112rpx;
  padding: 8rpx 10rpx;
  background-color: rgba(255, 255, 255, 0.96);
  backdrop-filter: blur(16px);
  border: 1rpx solid rgba(226, 232, 240, 0.9);
  border-radius: 999rpx;
  box-shadow: 0 12rpx 36rpx rgba(15, 23, 42, 0.12);
  pointer-events: auto;
}

.tab-item {
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: center;
  height: 100%;
}

.tab-pill {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  min-width: 96rpx;
  height: 88rpx;
  padding: 0 14rpx;
  border-radius: 999rpx;
  transition: background-color 0.2s ease, transform 0.15s ease;
}

.tab-item.active .tab-pill {
  background: linear-gradient(135deg, #eff6ff 0%, #dbeafe 100%);
}

.tab-glyph {
  font-size: 32rpx;
  line-height: 1.1;
  color: #64748b;
}

.tab-text {
  margin-top: 4rpx;
  font-size: 20rpx;
  line-height: 1.1;
  color: #64748b;
  white-space: nowrap;
}

.tab-item.active .tab-glyph,
.tab-item.active .tab-text {
  font-weight: 600;
  color: #1677ff;
}
</style>
