<script setup lang="ts">
import { onHide, onLaunch, onShow } from '@dcloudio/uni-app';
import { useAuthStore } from '@/stores/auth';
import { useMenuStore } from '@/stores/menu';

onLaunch(() => {
  const authStore = useAuthStore();
  const menuStore = useMenuStore();
  authStore.hydrateFromStorage();
  if (authStore.isAuthenticated) {
    void authStore.refreshProfile();
    void menuStore.refreshMenus();
  }
});

onShow(() => {
  const authStore = useAuthStore();
  authStore.hydrateFromStorage();
});

onHide(() => {
  // 应用切入后台
});
</script>

<style>
page {
  min-height: 100vh;
  background-color: #f3f6fb;
  color: #0f172a;
  font-size: 28rpx;
  font-family: -apple-system, BlinkMacSystemFont, 'PingFang SC', 'Helvetica Neue', 'Microsoft YaHei', sans-serif;
  box-sizing: border-box;
}

view,
text,
input,
button,
scroll-view {
  box-sizing: border-box;
}

/* #ifdef H5 */
body {
  margin: 0;
  background-color: #e6ecf5;
}

uni-app,
uni-page-wrapper,
uni-page-body {
  max-width: 480px;
  margin: 0 auto;
  min-height: 100vh;
  background-color: #f3f6fb;
  box-shadow: 0 0 40px rgba(15, 23, 42, 0.08);
}

uni-page-head .uni-page-head {
  max-width: 480px;
  left: 50% !important;
  transform: translateX(-50%);
}

/* H5 原生底部 TabBar 居中适配移动端视口 */
.uni-tabbar-bottom {
  max-width: 480px;
  left: 50% !important;
  transform: translateX(-50%);
}
/* #endif */
</style>
