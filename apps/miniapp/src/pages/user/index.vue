<script setup lang="ts">
import { computed } from 'vue';
import { onShow } from '@dcloudio/uni-app';
import CustomTabBar from '@/custom-tab-bar/index.vue';
import { LOGIN_PAGE_PATH } from '@/router/pageRegistry';
import { useAuthStore } from '@/stores/auth';
import { useDashboardStore } from '@/stores/dashboard';
import { useMenuStore } from '@/stores/menu';
import { formatDateTime } from '@/utils/display';

const authStore = useAuthStore();
const menuStore = useMenuStore();
const dashboardStore = useDashboardStore();

const formattedLastLogin = computed(() => formatDateTime(authStore.user?.lastLoginAt));
const statusLabel = computed(() => {
  const status = authStore.user?.status;
  if (!status) {
    return '未知';
  }
  const upper = status.toUpperCase();
  if (upper === 'ACTIVE' || upper === 'ENABLED') {
    return '正常';
  }
  if (upper === 'DISABLED' || upper === 'LOCKED') {
    return '已停用';
  }
  return status;
});

onShow(() => {
  authStore.hydrateFromStorage();
  if (authStore.isAuthenticated) {
    void authStore.refreshProfile();
    if (!dashboardStore.summary) {
      void dashboardStore.refreshSummary();
    }
    if (menuStore.menuVersion === null) {
      void menuStore.refreshMenus();
    }
  }
});

async function handleRefreshMenu(): Promise<void> {
  if (!authStore.isAuthenticated) {
    openLogin();
    return;
  }
  const [menuOk] = await Promise.all([
    menuStore.refreshMenus(),
    authStore.refreshProfile(),
    dashboardStore.refreshSummary(),
  ]);
  if (menuOk) {
    uni.showToast({
      title: `已刷新 v${menuStore.menuVersion ?? ''}`,
      icon: 'success',
    });
  } else {
    uni.showToast({
      title: menuStore.error ?? '刷新失败',
      icon: 'none',
    });
  }
}

function openLogin(): void {
  uni.navigateTo({ url: LOGIN_PAGE_PATH });
}

function handleLogout(): void {
  uni.showModal({
    title: '退出登录',
    content: '确定退出当前账号并清理本地会话吗？',
    confirmText: '退出',
    confirmColor: '#dc2626',
    success: async (res) => {
      if (!res.confirm) {
        return;
      }
      await authStore.logout();
      menuStore.reset();
      dashboardStore.reset();
      uni.showToast({
        title: '已退出登录',
        icon: 'none',
      });
      uni.navigateTo({ url: LOGIN_PAGE_PATH });
    },
  });
}
</script>

<template>
  <view class="user-page">
    <view
      v-if="!authStore.isAuthenticated"
      class="guest-card"
    >
      <view class="guest-avatar">
        <text class="guest-avatar-text">◎</text>
      </view>
      <text class="guest-title">尚未登录</text>
      <text class="guest-desc">登录后可查看个人资料、角色列表、所属门店、拥有权限数及实时菜单版本。</text>
      <button
        class="primary-btn"
        @tap="openLogin"
      >
        前往登录
      </button>
    </view>

    <template v-else>
      <view class="profile-hero">
        <view class="avatar">
          <text class="avatar-text">{{ authStore.displayName.slice(0, 1) }}</text>
        </view>
        <view class="profile-info">
          <view class="name-row">
            <text class="real-name">{{ authStore.displayName }}</text>
            <text class="status-badge">{{ statusLabel }}</text>
          </view>
          <text class="username">@{{ authStore.user?.username ?? '-' }}</text>
          <view class="role-row">
            <text
              v-for="role in authStore.roleNames"
              :key="role"
              class="role-tag"
            >
              {{ role }}
            </text>
            <text
              v-if="authStore.roleNames.length === 0"
              class="role-tag"
            >
              未分配角色
            </text>
          </view>
        </view>
      </view>

      <view class="stat-strip">
        <view class="stat-cell">
          <text class="stat-num">{{ authStore.permissions.length }}</text>
          <text class="stat-label">拥有权限</text>
        </view>
        <view class="stat-divider" />
        <view class="stat-cell">
          <text class="stat-num">{{ menuStore.menuVersion !== null ? `v${menuStore.menuVersion}` : '-' }}</text>
          <text class="stat-label">菜单版本</text>
        </view>
        <view class="stat-divider" />
        <view class="stat-cell">
          <text class="stat-num">{{ menuStore.flatEntryMenus.length }}</text>
          <text class="stat-label">可用入口</text>
        </view>
      </view>

      <view class="info-card">
        <text class="section-title">账号与权限详情</text>
        <view class="info-row">
          <text class="info-label">真实姓名</text>
          <text class="info-value">{{ authStore.user?.realName || '-' }}</text>
        </view>
        <view class="info-row">
          <text class="info-label">登录账号</text>
          <text class="info-value">{{ authStore.user?.username || '-' }}</text>
        </view>
        <view class="info-row">
          <text class="info-label">手机号</text>
          <text class="info-value">{{ authStore.user?.phone || '未绑定' }}</text>
        </view>
        <view class="info-row">
          <text class="info-label">所属门店</text>
          <text class="info-value">{{ dashboardStore.primaryStoreName }}</text>
        </view>
        <view class="info-row">
          <text class="info-label">角色编码</text>
          <text class="info-value mono">
            {{ (authStore.user?.roles ?? []).map((r) => r.roleCode).join(', ') || '-' }}
          </text>
        </view>
        <view class="info-row">
          <text class="info-label">权限版本</text>
          <text class="info-value">
            {{ authStore.permissionVersion !== null ? `v${authStore.permissionVersion}` : '-' }}
          </text>
        </view>
        <view class="info-row no-border">
          <text class="info-label">最近登录</text>
          <text class="info-value">{{ formattedLastLogin }}</text>
        </view>
      </view>

      <view
        v-if="authStore.error || menuStore.error"
        class="error-box"
      >
        <text class="error-text">{{ authStore.error || menuStore.error }}</text>
      </view>

      <view class="action-card">
        <button
          class="action-btn primary"
          :loading="menuStore.loading"
          @tap="handleRefreshMenu"
        >
          ↻ 刷新菜单与权限
        </button>
        <button
          class="action-btn danger"
          @tap="handleLogout"
        >
          退出登录
        </button>
      </view>
    </template>

    <!-- #ifdef H5 -->
    <CustomTabBar active-path="/pages/user/index" />
    <!-- #endif -->
  </view>
</template>

<style scoped>
.user-page {
  min-height: 100vh;
  padding: 24rpx 24rpx calc(168rpx + env(safe-area-inset-bottom));
  background-color: #f3f6fb;
}

.guest-card {
  padding: 56rpx 36rpx;
  margin-top: 40rpx;
  text-align: center;
  background-color: #ffffff;
  border: 1rpx solid #e2e8f0;
  border-radius: 28rpx;
  box-shadow: 0 10rpx 30rpx rgba(15, 23, 42, 0.05);
}

.guest-avatar {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 112rpx;
  height: 112rpx;
  margin: 0 auto 24rpx;
  background-color: #eff6ff;
  border-radius: 999rpx;
}

.guest-avatar-text {
  font-size: 52rpx;
  color: #1677ff;
}

.guest-title {
  display: block;
  font-size: 34rpx;
  font-weight: 700;
  color: #0f172a;
}

.guest-desc {
  display: block;
  margin: 14rpx 0 32rpx;
  font-size: 25rpx;
  line-height: 1.6;
  color: #64748b;
}

.primary-btn {
  width: 100%;
  height: 86rpx;
  line-height: 86rpx;
  font-size: 28rpx;
  font-weight: 600;
  color: #ffffff;
  background: linear-gradient(135deg, #1677ff 0%, #2563eb 100%);
  border: none;
  border-radius: 16rpx;
}

.primary-btn::after {
  border: none;
}

.profile-hero {
  display: flex;
  align-items: center;
  gap: 24rpx;
  padding: 36rpx 28rpx;
  margin-bottom: 20rpx;
  background: linear-gradient(135deg, #0b3b66 0%, #1652a8 55%, #1677ff 100%);
  border-radius: 28rpx;
  box-shadow: 0 14rpx 34rpx rgba(22, 82, 168, 0.22);
}

.avatar {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  justify-content: center;
  width: 104rpx;
  height: 104rpx;
  background-color: rgba(255, 255, 255, 0.22);
  border: 2rpx solid rgba(255, 255, 255, 0.55);
  border-radius: 999rpx;
}

.avatar-text {
  font-size: 42rpx;
  font-weight: 700;
  color: #ffffff;
}

.profile-info {
  flex: 1;
  min-width: 0;
}

.name-row {
  display: flex;
  align-items: center;
  gap: 12rpx;
}

.real-name {
  font-size: 36rpx;
  font-weight: 700;
  color: #ffffff;
}

.status-badge {
  padding: 4rpx 14rpx;
  font-size: 20rpx;
  font-weight: 600;
  color: #dcfce7;
  background-color: rgba(22, 163, 74, 0.45);
  border-radius: 999rpx;
}

.username {
  display: block;
  margin-top: 6rpx;
  font-size: 24rpx;
  color: rgba(239, 246, 255, 0.85);
}

.role-row {
  display: flex;
  flex-wrap: wrap;
  gap: 10rpx;
  margin-top: 12rpx;
}

.role-tag {
  padding: 4rpx 14rpx;
  font-size: 20rpx;
  color: #eff6ff;
  background-color: rgba(255, 255, 255, 0.18);
  border-radius: 999rpx;
}

.stat-strip {
  display: flex;
  align-items: center;
  padding: 24rpx 16rpx;
  margin-bottom: 20rpx;
  background-color: #ffffff;
  border: 1rpx solid #e2e8f0;
  border-radius: 24rpx;
  box-shadow: 0 6rpx 20rpx rgba(15, 23, 42, 0.04);
}

.stat-cell {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
}

.stat-num {
  font-size: 34rpx;
  font-weight: 800;
  color: #0f172a;
}

.stat-label {
  margin-top: 6rpx;
  font-size: 22rpx;
  color: #64748b;
}

.stat-divider {
  width: 1rpx;
  height: 52rpx;
  background-color: #e2e8f0;
}

.info-card {
  padding: 28rpx;
  margin-bottom: 20rpx;
  background-color: #ffffff;
  border: 1rpx solid #e2e8f0;
  border-radius: 24rpx;
  box-shadow: 0 6rpx 20rpx rgba(15, 23, 42, 0.04);
}

.section-title {
  display: block;
  margin-bottom: 14rpx;
  font-size: 28rpx;
  font-weight: 700;
  color: #0f172a;
}

.info-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16rpx;
  padding: 20rpx 0;
  border-bottom: 1rpx solid #f1f5f9;
}

.info-row.no-border {
  border-bottom: none;
  padding-bottom: 6rpx;
}

.info-label {
  flex-shrink: 0;
  font-size: 25rpx;
  color: #64748b;
}

.info-value {
  text-align: right;
  font-size: 25rpx;
  font-weight: 500;
  color: #0f172a;
  word-break: break-all;
}

.info-value.mono {
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  font-size: 23rpx;
}

.error-box {
  padding: 16rpx 20rpx;
  margin-bottom: 20rpx;
  background-color: #fef2f2;
  border: 1rpx solid #fecaca;
  border-radius: 16rpx;
}

.error-text {
  font-size: 23rpx;
  color: #dc2626;
}

.action-card {
  display: flex;
  flex-direction: column;
  gap: 16rpx;
}

.action-btn {
  width: 100%;
  height: 86rpx;
  line-height: 86rpx;
  font-size: 28rpx;
  font-weight: 600;
  border-radius: 18rpx;
}

.action-btn::after {
  border: none;
}

.action-btn.primary {
  color: #ffffff;
  background: linear-gradient(135deg, #1677ff 0%, #2563eb 100%);
  border: none;
}

.action-btn.danger {
  color: #dc2626;
  background-color: #ffffff;
  border: 1rpx solid #fecaca;
}
</style>
