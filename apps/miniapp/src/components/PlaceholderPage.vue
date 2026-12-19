<script setup lang="ts">
import CustomTabBar from '@/custom-tab-bar/index.vue';
import { useAuthStore } from '@/stores/auth';

interface Props {
  title: string;
  description: string;
  routePath: string;
  componentKey?: string;
  permissionCodes?: readonly string[];
  badgeText?: string;
  noticeText?: string;
  tabBarPath?: string;
  showBack?: boolean;
}

withDefaults(defineProps<Props>(), {
  componentKey: undefined,
  permissionCodes: () => [],
  badgeText: '待 NBS-010 确认',
  noticeText: '需待 NBS-010 确认真实 Excel 字段与口径后开放录入/审核/报表',
  tabBarPath: undefined,
  showBack: true,
});

const authStore = useAuthStore();

function handleBack(): void {
  try {
    const pages = getCurrentPages();
    if (pages.length > 1) {
      uni.navigateBack();
      return;
    }
  } catch {
    // 无历史栈时回退到首页
  }
  uni.switchTab({ url: '/pages/index/index' });
}

function handleGoHome(): void {
  uni.switchTab({ url: '/pages/index/index' });
}
</script>

<template>
  <view
    class="page-shell"
    :class="{ 'with-tabbar': Boolean(tabBarPath) }"
  >
    <view class="hero-card">
      <view class="badge-row">
        <text class="badge">{{ badgeText }}</text>
      </view>
      <text class="title">{{ title }}</text>
      <text class="desc">{{ description }}</text>
    </view>

    <view class="notice-card">
      <text class="notice-icon">!</text>
      <view class="notice-body">
        <text class="notice-title">功能开放说明</text>
        <text class="notice-text">{{ noticeText }}</text>
      </view>
    </view>

    <view class="card">
      <text class="section-title">页面契约信息</text>
      <view class="meta-list">
        <view class="meta-item">
          <text class="meta-label">路由路径</text>
          <text class="meta-value">{{ routePath }}</text>
        </view>
        <view
          v-if="componentKey"
          class="meta-item"
        >
          <text class="meta-label">组件标识</text>
          <text class="meta-value code">{{ componentKey }}</text>
        </view>
        <view class="meta-item">
          <text class="meta-label">登录状态</text>
          <text
            class="meta-value"
            :class="authStore.isAuthenticated ? 'ok' : 'muted'"
          >
            {{ authStore.isAuthenticated ? `已登录（${authStore.displayName}）` : '未登录' }}
          </text>
        </view>
      </view>

      <view
        v-if="permissionCodes && permissionCodes.length > 0"
        class="perm-section"
      >
        <text class="perm-label">所需权限编码（最终由 Rust 后端强制校验）</text>
        <view class="perm-tags">
          <view
            v-for="code in permissionCodes"
            :key="code"
            class="perm-tag"
            :class="{ granted: authStore.hasPermission(code) }"
          >
            <text class="perm-tag-text">
              {{ authStore.hasPermission(code) ? '✓ ' : '' }}{{ code }}
            </text>
          </view>
        </view>
      </view>

      <slot />

      <view class="action-row">
        <button
          v-if="showBack && !tabBarPath"
          class="btn-secondary"
          @tap="handleBack"
        >
          返回上一页
        </button>
        <button
          class="btn-primary"
          @tap="handleGoHome"
        >
          返回首页
        </button>
      </view>
    </view>

    <!-- #ifdef H5 -->
    <CustomTabBar
      v-if="tabBarPath"
      :active-path="tabBarPath"
    />
    <!-- #endif -->
  </view>
</template>

<style scoped>
.page-shell {
  min-height: 100vh;
  padding: 28rpx 24rpx 48rpx;
  background-color: #f3f6fb;
}

.page-shell.with-tabbar {
  padding-bottom: calc(164rpx + env(safe-area-inset-bottom));
}

.hero-card {
  padding: 36rpx 32rpx;
  margin-bottom: 20rpx;
  background: linear-gradient(135deg, #0f4c81 0%, #1d4ed8 60%, #2563eb 100%);
  border-radius: 24rpx;
  box-shadow: 0 12rpx 32rpx rgba(29, 78, 216, 0.2);
}

.badge-row {
  margin-bottom: 16rpx;
}

.badge {
  display: inline-block;
  padding: 6rpx 18rpx;
  font-size: 22rpx;
  font-weight: 500;
  color: #eff6ff;
  background-color: rgba(255, 255, 255, 0.18);
  border: 1rpx solid rgba(255, 255, 255, 0.28);
  border-radius: 999rpx;
}

.title {
  display: block;
  margin-bottom: 12rpx;
  font-size: 38rpx;
  font-weight: 700;
  color: #ffffff;
}

.desc {
  display: block;
  font-size: 26rpx;
  line-height: 1.6;
  color: rgba(239, 246, 255, 0.92);
}

.notice-card {
  display: flex;
  align-items: flex-start;
  gap: 18rpx;
  padding: 24rpx;
  margin-bottom: 20rpx;
  background-color: #fffbeb;
  border: 1rpx solid #fde68a;
  border-radius: 20rpx;
}

.notice-icon {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  justify-content: center;
  width: 40rpx;
  height: 40rpx;
  margin-top: 2rpx;
  font-size: 26rpx;
  font-weight: 700;
  color: #ffffff;
  background-color: #d97706;
  border-radius: 999rpx;
}

.notice-body {
  flex: 1;
}

.notice-title {
  display: block;
  margin-bottom: 6rpx;
  font-size: 26rpx;
  font-weight: 600;
  color: #92400e;
}

.notice-text {
  display: block;
  font-size: 24rpx;
  line-height: 1.55;
  color: #b45309;
}

.card {
  padding: 28rpx;
  background-color: #ffffff;
  border: 1rpx solid #e2e8f0;
  border-radius: 24rpx;
  box-shadow: 0 6rpx 24rpx rgba(15, 23, 42, 0.04);
}

.section-title {
  display: block;
  margin-bottom: 18rpx;
  font-size: 28rpx;
  font-weight: 600;
  color: #0f172a;
}

.meta-list {
  padding: 16rpx 20rpx;
  background-color: #f8fafc;
  border-radius: 16rpx;
}

.meta-item {
  display: flex;
  justify-content: space-between;
  gap: 16rpx;
  padding: 10rpx 0;
  font-size: 24rpx;
}

.meta-label {
  flex-shrink: 0;
  color: #64748b;
}

.meta-value {
  word-break: break-all;
  text-align: right;
  color: #0f172a;
}

.meta-value.code {
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
}

.meta-value.ok {
  color: #16a34a;
  font-weight: 500;
}

.meta-value.muted {
  color: #64748b;
}

.perm-section {
  margin-top: 22rpx;
}

.perm-label {
  display: block;
  margin-bottom: 12rpx;
  font-size: 23rpx;
  color: #64748b;
}

.perm-tags {
  display: flex;
  flex-wrap: wrap;
  gap: 12rpx;
}

.perm-tag {
  padding: 8rpx 16rpx;
  background-color: #f1f5f9;
  border: 1rpx solid #e2e8f0;
  border-radius: 999rpx;
}

.perm-tag.granted {
  background-color: #f0fdf4;
  border-color: #bbf7d0;
}

.perm-tag-text {
  font-size: 22rpx;
  color: #475569;
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
}

.perm-tag.granted .perm-tag-text {
  color: #15803d;
}

.action-row {
  display: flex;
  gap: 16rpx;
  margin-top: 28rpx;
}

.btn-secondary,
.btn-primary {
  flex: 1;
  height: 84rpx;
  line-height: 84rpx;
  font-size: 28rpx;
  font-weight: 600;
  border-radius: 16rpx;
  text-align: center;
}

.btn-secondary {
  color: #334155;
  background-color: #f1f5f9;
  border: 1rpx solid #cbd5e1;
}

.btn-primary {
  color: #ffffff;
  background: linear-gradient(135deg, #1677ff 0%, #2563eb 100%);
  border: none;
}

.btn-secondary::after,
.btn-primary::after {
  border: none;
}
</style>
