<script setup lang="ts">
import { computed, ref } from 'vue';
import { onShow } from '@dcloudio/uni-app';
import { PERMISSIONS } from '@/permissions/registry';
import { LOGIN_PAGE_PATH } from '@/router/pageRegistry';
import { useAuthStore } from '@/stores/auth';
import { useBusinessContextStore } from '@/stores/business';
import { useDashboardStore } from '@/stores/dashboard';
import { useMenuStore } from '@/stores/menu';
import { formatDateTime, isServiceHealthy } from '@/utils/display';

const authStore = useAuthStore();
const menuStore = useMenuStore();
const dashboardStore = useDashboardStore();
const businessCtx = useBusinessContextStore();

const showPermissions = ref(false);
const canReview = computed(
  () =>
    authStore.hasPermission(PERMISSIONS.BUSINESS_DAILY_APPROVE) ||
    authStore.hasPermission(PERMISSIONS.BUSINESS_DAILY_REJECT),
);
const dbHealthy = computed(() => isServiceHealthy(dashboardStore.summary?.databaseStatus));
const redisHealthy = computed(() => isServiceHealthy(dashboardStore.summary?.redisStatus));

const groupedPermissions = computed(() => {
  const groups = new Map<string, string[]>();
  for (const code of authStore.permissions) {
    const key = code.split(':')[0] || 'other';
    const label = key === 'system' ? '系统管理权限' : key === 'business' ? '经营业务权限' : '其他权限';
    const list = groups.get(label) ?? [];
    list.push(code);
    groups.set(label, list);
  }
  return Array.from(groups.entries()).map(([label, codes]) => ({ label, codes }));
});

function openHome(): void {
  uni.switchTab({ url: '/pages/index/index' });
}

function openEntry(): void {
  businessCtx.requestCreateDaily();
  uni.navigateTo({ url: '/pages/business/edit' });
}

function openMyRecords(): void {
  uni.navigateTo({ url: '/pages/business/my-records' });
}

function openReport(): void {
  uni.switchTab({ url: '/pages/report/index' });
}

function openReview(): void {
  uni.navigateTo({ url: '/pages/business/review' });
}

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
      <view class="guest-avatar guest-logo-wrap">
        <image
          class="guest-logo-img"
          src="/static/logo.png"
          mode="aspectFit"
        />
      </view>
      <text class="guest-title">欢迎来到糯米电竞</text>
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
        <image
          class="hero-watermark"
          src="/static/logo.png"
          mode="aspectFit"
        />
        <view class="avatar avatar-brand">
          <image
            class="avatar-icon"
            src="/static/personcenter.png"
            mode="aspectFit"
          />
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

      <!-- 常用工作台快捷入口 -->
      <view class="shortcut-card">
        <text class="section-title">常用工作台</text>
        <view class="shortcut-grid">
          <view
            class="shortcut-tile"
            @tap="openHome"
          >
            <image
              class="shortcut-icon"
              src="/static/home.png"
              mode="aspectFit"
            />
            <text class="shortcut-label">营业首页</text>
          </view>
          <view
            class="shortcut-tile"
            @tap="openEntry"
          >
            <view class="shortcut-glyph-wrap edit">
              <text class="shortcut-glyph">✎</text>
            </view>
            <text class="shortcut-label">录入日报</text>
          </view>
          <view
            class="shortcut-tile"
            @tap="openMyRecords"
          >
            <view class="shortcut-glyph-wrap records">
              <text class="shortcut-glyph">▤</text>
            </view>
            <text class="shortcut-label">提交记录</text>
          </view>
          <view
            class="shortcut-tile"
            @tap="openReport"
          >
            <image
              class="shortcut-icon"
              src="/static/managercenter.png"
              mode="aspectFit"
            />
            <text class="shortcut-label">经营月报</text>
          </view>
        </view>
        <view
          v-if="canReview"
          class="review-bar"
          @tap="openReview"
        >
          <view class="review-bar-left">
            <text class="review-bar-title">店长审核工作台</text>
            <text class="review-bar-desc">审批员工提交的每日经营数据</text>
          </view>
          <text class="review-bar-arrow">›</text>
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

      <!-- 授权权限明细（可展开查看） -->
      <view class="info-card">
        <view
          class="collapse-head"
          @tap="showPermissions = !showPermissions"
        >
          <text class="section-title no-margin">已授权权限（{{ authStore.permissions.length }}）</text>
          <text class="collapse-toggle">{{ showPermissions ? '收起 ▲' : '展开 ▼' }}</text>
        </view>
        <view
          v-if="showPermissions"
          class="perm-groups"
        >
          <view
            v-for="group in groupedPermissions"
            :key="group.label"
            class="perm-group"
          >
            <text class="perm-group-title">{{ group.label }}（{{ group.codes.length }}）</text>
            <view class="perm-chips">
              <text
                v-for="code in group.codes"
                :key="code"
                class="perm-chip"
              >
                {{ code }}
              </text>
            </view>
          </view>
        </view>
      </view>

      <!-- 服务状态与版本信息 -->
      <view class="info-card system-card">
        <view class="brand-foot-row">
          <image
            class="brand-foot-logo"
            src="/static/logo.png"
            mode="aspectFit"
          />
          <view class="brand-foot-meta">
            <text class="brand-foot-name">糯米电竞门店管理系统</text>
            <text class="brand-foot-ver">移动端 v0.1.0</text>
          </view>
          <view class="health-dots">
            <text
              class="health-badge"
              :class="dbHealthy ? 'ok' : 'warn'"
            >
              DB
            </text>
            <text
              class="health-badge"
              :class="redisHealthy ? 'ok' : 'warn'"
            >
              Redis
            </text>
          </view>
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

.guest-logo-wrap {
  width: 164rpx;
  height: 136rpx;
  padding: 16rpx;
  background-color: #f8fafc;
  border: 1rpx solid #e2e8f0;
  border-radius: 32rpx;
}

.guest-logo-img {
  width: 100%;
  height: 100%;
}

.profile-hero {
  position: relative;
  overflow: hidden;
  display: flex;
  align-items: center;
  gap: 24rpx;
  padding: 36rpx 28rpx;
  margin-bottom: 20rpx;
  background: linear-gradient(135deg, #0b3b66 0%, #1652a8 55%, #1677ff 100%);
  border-radius: 28rpx;
  box-shadow: 0 14rpx 34rpx rgba(22, 82, 168, 0.22);
}

.hero-watermark {
  position: absolute;
  right: -18rpx;
  bottom: -14rpx;
  width: 170rpx;
  height: 140rpx;
  opacity: 0.14;
  filter: invert(1);
  pointer-events: none;
}

.avatar-brand {
  padding: 16rpx;
  background-color: rgba(255, 255, 255, 0.94);
}

.avatar-icon {
  width: 100%;
  height: 100%;
}

.shortcut-card {
  padding: 26rpx 24rpx;
  margin-bottom: 20rpx;
  background-color: #ffffff;
  border: 1rpx solid #e2e8f0;
  border-radius: 24rpx;
  box-shadow: 0 6rpx 20rpx rgba(15, 23, 42, 0.04);
}

.shortcut-grid {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12rpx;
  margin-top: 8rpx;
}

.shortcut-tile {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  padding: 18rpx 8rpx;
  background-color: #f8fafc;
  border-radius: 18rpx;
}

.shortcut-icon {
  width: 48rpx;
  height: 48rpx;
}

.shortcut-glyph-wrap {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 48rpx;
  height: 48rpx;
  border-radius: 14rpx;
}

.shortcut-glyph-wrap.edit {
  color: #1677ff;
  background-color: #eff6ff;
}

.shortcut-glyph-wrap.records {
  color: #0f766e;
  background-color: #f0fdfa;
}

.shortcut-glyph {
  font-size: 28rpx;
  font-weight: 700;
}

.shortcut-label {
  margin-top: 10rpx;
  font-size: 22rpx;
  font-weight: 500;
  color: #334155;
}

.review-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 18rpx 20rpx;
  margin-top: 18rpx;
  background: linear-gradient(135deg, #eff6ff 0%, #e0eeff 100%);
  border: 1rpx solid #bfdbfe;
  border-radius: 16rpx;
}

.review-bar-left {
  display: flex;
  flex-direction: column;
  gap: 4rpx;
}

.review-bar-title {
  font-size: 26rpx;
  font-weight: 700;
  color: #0b3b66;
}

.review-bar-desc {
  font-size: 21rpx;
  color: #475569;
}

.review-bar-arrow {
  font-size: 36rpx;
  color: #1677ff;
}

.collapse-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.section-title.no-margin {
  margin-bottom: 0;
}

.collapse-toggle {
  font-size: 23rpx;
  font-weight: 600;
  color: #1677ff;
}

.perm-groups {
  margin-top: 18rpx;
  display: flex;
  flex-direction: column;
  gap: 14rpx;
}

.perm-group-title {
  display: block;
  margin-bottom: 8rpx;
  font-size: 22rpx;
  font-weight: 600;
  color: #475569;
}

.perm-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 8rpx;
}

.perm-chip {
  padding: 4rpx 12rpx;
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  font-size: 20rpx;
  color: #1d4ed8;
  background-color: #eff6ff;
  border: 1rpx solid #bfdbfe;
  border-radius: 8rpx;
}

.system-card {
  padding: 20rpx 24rpx;
}

.brand-foot-row {
  display: flex;
  align-items: center;
  gap: 16rpx;
}

.brand-foot-logo {
  width: 64rpx;
  height: 54rpx;
}

.brand-foot-meta {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 2rpx;
}

.brand-foot-name {
  font-size: 24rpx;
  font-weight: 700;
  color: #0f172a;
}

.brand-foot-ver {
  font-size: 20rpx;
  color: #64748b;
}

.health-dots {
  display: flex;
  gap: 8rpx;
}

.health-badge {
  padding: 4rpx 12rpx;
  font-size: 20rpx;
  font-weight: 600;
  border-radius: 999rpx;
}

.health-badge.ok {
  color: #15803d;
  background-color: #dcfce7;
}

.health-badge.warn {
  color: #b45309;
  background-color: #fef3c7;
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
