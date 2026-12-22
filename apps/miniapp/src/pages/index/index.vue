<script setup lang="ts">
import { computed, ref } from 'vue';
import { onShow } from '@dcloudio/uni-app';
import { fetchBusinessOverview, type BusinessOverviewDto } from '@/api/business';
import { ApiError } from '@/api/client';
import { LOGIN_PAGE_PATH, navigateByComponentKey } from '@/router/pageRegistry';
import { useAuthStore } from '@/stores/auth';
import { useBusinessContextStore } from '@/stores/business';
import { useDashboardStore } from '@/stores/dashboard';
import { useMenuStore, type MiniappEntryItem } from '@/stores/menu';
import {
  DEFAULT_BUSINESS_MONTH,
  calcDisplayRatioPercent,
  formatApiError,
  formatMoney,
  formatMonthLabel,
  formatPercent,
  isNegativeDecimal,
  shiftMonth,
} from '@/utils/business';
import { getMenuVisualMeta, isServiceHealthy } from '@/utils/display';

const authStore = useAuthStore();
const menuStore = useMenuStore();
const dashboardStore = useDashboardStore();
const businessCtx = useBusinessContextStore();

const overview = ref<BusinessOverviewDto | null>(null);
const overviewLoading = ref(false);
const overviewError = ref<string | null>(null);
const activeMonth = computed(() => businessCtx.selectedMonth || DEFAULT_BUSINESS_MONTH);

const dbHealthy = computed(() => isServiceHealthy(dashboardStore.summary?.databaseStatus));
const redisHealthy = computed(() => isServiceHealthy(dashboardStore.summary?.redisStatus));
// 首页、个人中心属于底部默认固定导航，不作为动态业务菜单重复渲染
const FIXED_NAV_KEYS = new Set(['mini.home', 'mini.profile']);
const dynamicMenus = computed<MiniappEntryItem[]>(() =>
  menuStore.flatEntryMenus.filter((item: MiniappEntryItem) => !FIXED_NAV_KEYS.has(item.componentKey)),
);

const heroStoreName = computed(() => {
  if (overview.value?.storeName) {
    return overview.value.storeName;
  }
  return dashboardStore.primaryStoreName;
});

const netFeeRatio = computed(() =>
  calcDisplayRatioPercent(overview.value?.netFeeTotal, overview.value?.totalRevenue),
);
const goodsRatio = computed(() => {
  if (!overview.value) {
    return 0;
  }
  const nf = netFeeRatio.value;
  if (nf === 0 && Number(overview.value.goodsTotal) <= 0) {
    return 0;
  }
  return Math.max(0, 100 - nf);
});

const overviewKpis = computed(() => {
  const o = overview.value;
  if (!o) {
    return [];
  }
  return [
    { key: 'netFee', label: '网费总收入', value: formatMoney(o.netFeeTotal), accent: '#1677ff' },
    { key: 'goods', label: '商品总收入', value: formatMoney(o.goodsTotal), accent: '#0891b2' },
    { key: 'occupancy', label: '平均上座率', value: formatPercent(o.avgOccupancyRate), accent: '#7c3aed' },
    { key: 'spend', label: '客单价', value: formatMoney(o.avgSpendPerPerson), accent: '#0f766e' },
    { key: 'seatRev', label: '平均机效', value: formatMoney(o.avgRevenuePerSeat), accent: '#d97706' },
    {
      key: 'cash',
      label: '现金应存',
      value: formatMoney(o.cashShouldDeposit),
      accent: isNegativeDecimal(o.cashShouldDeposit) ? '#dc2626' : '#16a34a',
    },
  ];
});

onShow(() => {
  authStore.hydrateFromStorage();
  if (authStore.isAuthenticated) {
    void loadAll();
  } else {
    overview.value = null;
    overviewError.value = null;
  }
});

async function loadOverview(): Promise<void> {
  if (!authStore.accessToken) {
    overview.value = null;
    return;
  }
  overviewLoading.value = true;
  overviewError.value = null;
  try {
    overview.value = await fetchBusinessOverview(activeMonth.value, {
      accessToken: authStore.accessToken,
    });
  } catch (err) {
    if (err instanceof ApiError && err.status === 401) {
      authStore.clearSession();
      overview.value = null;
      overviewError.value = '登录已过期，请重新登录';
      return;
    }
    overviewError.value = formatApiError(err, '获取营业概览失败');
  } finally {
    overviewLoading.value = false;
  }
}

async function loadAll(): Promise<void> {
  const tasks: Promise<unknown>[] = [loadOverview(), dashboardStore.refreshSummary()];
  if (!authStore.user || authStore.permissions.length === 0) {
    tasks.push(authStore.refreshProfile());
  }
  if (menuStore.menuVersion === null && !menuStore.loading) {
    tasks.push(menuStore.refreshMenus());
  }
  await Promise.all(tasks);
}

async function handleRefreshMenus(): Promise<void> {
  if (!authStore.isAuthenticated) {
    openLogin();
    return;
  }
  const [menuOk] = await Promise.all([
    menuStore.refreshMenus(),
    loadOverview(),
    dashboardStore.refreshSummary(),
    authStore.refreshProfile(),
  ]);
  if (menuOk) {
    uni.showToast({
      title: `菜单已更新 v${menuStore.menuVersion ?? ''}`,
      icon: 'success',
    });
  } else if (menuStore.error) {
    uni.showToast({
      title: '菜单刷新失败',
      icon: 'none',
    });
  }
}

function handleOpenMenu(componentKey: string): void {
  const navigated = navigateByComponentKey(componentKey);
  if (!navigated) {
    uni.showToast({
      title: '该菜单暂未在本地注册',
      icon: 'none',
    });
  }
}

function handleShiftMonth(delta: number): void {
  const next = shiftMonth(activeMonth.value, delta);
  businessCtx.setMonth(next);
  void loadOverview();
}

function openMyRecords(): void {
  uni.navigateTo({ url: '/pages/business/my-records' });
}

function openDailyDetail(id: string): void {
  uni.navigateTo({ url: `/pages/business/detail?id=${encodeURIComponent(id)}` });
}

function openReview(): void {
  uni.navigateTo({ url: '/pages/business/review' });
}

function openReport(): void {
  uni.switchTab({ url: '/pages/report/index' });
}

function openEntry(): void {
  businessCtx.requestCreateDaily();
  uni.navigateTo({ url: '/pages/business/edit' });
}

function openLogin(): void {
  uni.navigateTo({ url: LOGIN_PAGE_PATH });
}

function openProfile(): void {
  uni.switchTab({ url: '/pages/user/index' });
}
</script>

<template>
  <view class="home-page">
    <!-- 顶部渐变品牌卡 -->
    <view class="hero-card">
      <view class="hero-top">
        <view class="brand-chip">
          <view class="brand-logo-pill">
            <image
              class="brand-logo-mini"
              src="/static/logo.png"
              mode="aspectFit"
            />
          </view>
          <text class="brand-chip-text">糯米电竞门店助手</text>
        </view>
        <text
          v-if="authStore.isAuthenticated"
          class="store-pill"
        >
          {{ heroStoreName }}
        </text>
      </view>

      <view
        v-if="authStore.isAuthenticated"
        class="hero-user-row"
        @tap="openProfile"
      >
        <view class="avatar">
          <text class="avatar-text">{{ authStore.displayName.slice(0, 1) }}</text>
        </view>
        <view class="user-meta">
          <text class="user-greeting">你好，{{ authStore.displayName }}</text>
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
              暂无角色
            </text>
          </view>
        </view>
        <text class="hero-arrow">›</text>
      </view>

      <view
        v-else
        class="hero-guest"
      >
        <text class="guest-title">欢迎使用 NBS 移动端</text>
        <text class="guest-desc">登录后查看门店真实营业概览、日报录入、店长审核与经营月报。</text>
        <button
          class="hero-login-btn"
          @tap="openLogin"
        >
          立即登录
        </button>
      </view>
    </view>

    <!-- 未登录引导卡 -->
    <view
      v-if="!authStore.isAuthenticated"
      class="section-card guide-card"
    >
      <text class="guide-badge">未登录状态</text>
      <text class="guide-title">请先完成账号登录</text>
      <text class="guide-desc">
        为保证权限与财务数据安全，首页不展示模拟营业额或伪造菜单。登录后将实时同步门店营业概览与授权功能入口。
      </text>
      <button
        class="primary-btn"
        @tap="openLogin"
      >
        前往登录页
      </button>
    </view>

    <!-- 已登录：真实营业概览卡 -->
    <view
      v-if="authStore.isAuthenticated"
      class="section-card overview-card"
    >
      <view class="section-header">
        <view class="section-title-group">
          <text class="section-title">营业概览</text>
          <view class="month-switcher">
            <text
              class="month-step"
              @tap="handleShiftMonth(-1)"
            >
              ‹
            </text>
            <text class="month-chip">{{ formatMonthLabel(activeMonth) }}</text>
            <text
              class="month-step"
              @tap="handleShiftMonth(1)"
            >
              ›
            </text>
          </view>
        </view>
        <view
          class="mini-action-btn"
          @tap="loadOverview"
        >
          <text class="mini-action-text">{{ overviewLoading ? '刷新中...' : '刷新' }}</text>
        </view>
      </view>

      <view
        v-if="overviewError"
        class="inline-error"
      >
        <text class="inline-error-text">{{ overviewError }}</text>
      </view>

      <template v-if="overview">
        <view class="revenue-hero">
          <view class="revenue-hero-left">
            <text class="revenue-hero-label">月总营收（已审核 {{ overview.approvedDays }} 天）</text>
            <text
              class="revenue-hero-value"
              :class="{ negative: isNegativeDecimal(overview.totalRevenue) }"
            >
              {{ formatMoney(overview.totalRevenue) }}
            </text>
          </view>
          <view class="seat-badge">
            <text class="seat-badge-num">{{ overview.seatCount }}</text>
            <text class="seat-badge-label">台机位</text>
          </view>
        </view>

        <!-- 网费 / 商品占比条 -->
        <view class="mix-bar-wrap">
          <view class="mix-bar">
            <view
              class="mix-seg netfee"
              :style="{ width: `${netFeeRatio}%` }"
            />
            <view
              class="mix-seg goods"
              :style="{ width: `${goodsRatio}%` }"
            />
          </view>
          <view class="mix-legend">
            <view class="legend-item">
              <view class="legend-dot netfee" />
              <text class="legend-text">网费 {{ netFeeRatio }}%</text>
            </view>
            <view class="legend-item">
              <view class="legend-dot goods" />
              <text class="legend-text">商品 {{ goodsRatio }}%</text>
            </view>
            <text class="legend-extra">上机 {{ overview.onlineCount }} 人次</text>
          </view>
        </view>

        <!-- 待审核提醒条 -->
        <view
          v-if="overview.pendingDays > 0"
          class="pending-banner"
          @tap="openReview"
        >
          <view class="pending-banner-left">
            <text class="pending-dot">!</text>
            <text class="pending-text">
              当前有 <text class="pending-num">{{ overview.pendingDays }}</text> 天日报待审核，暂未计入正式月营收
            </text>
          </view>
          <text class="pending-link">去审核 ›</text>
        </view>

        <!-- 6 项核心指标 -->
        <view class="metrics-grid">
          <view
            v-for="kpi in overviewKpis"
            :key="kpi.key"
            class="metric-item"
          >
            <text
              class="metric-value"
              :style="{ color: kpi.accent }"
            >
              {{ kpi.value }}
            </text>
            <text class="metric-label">{{ kpi.label }}</text>
          </view>
        </view>

        <!-- 待审核日报速览 -->
        <view
          v-if="overview.pendingReviews && overview.pendingReviews.length > 0"
          class="pending-list"
        >
          <view class="pending-list-head">
            <text class="pending-list-title">待审核日报（{{ overview.pendingReviews.length }}）</text>
            <text
              class="pending-list-more"
              @tap="openReview"
            >
              全部审核 ›
            </text>
          </view>
          <view
            v-for="row in overview.pendingReviews.slice(0, 3)"
            :key="row.id"
            class="pending-row"
            @tap="openDailyDetail(row.id)"
          >
            <view class="pending-row-left">
              <text class="pending-date">{{ row.businessDate }}</text>
              <text class="pending-meta">{{ row.createdByName || '员工提交' }} · v{{ row.version }}</text>
            </view>
            <text class="pending-amount">{{ formatMoney(row.calculated.totalRevenue) }}</text>
          </view>
        </view>

        <!-- 快捷操作 -->
        <view class="quick-actions">
          <view
            class="quick-btn primary"
            @tap="openEntry"
          >
            <text class="quick-btn-text primary">＋ 录入日报</text>
          </view>
          <view
            class="quick-btn"
            @tap="openMyRecords"
          >
            <text class="quick-btn-text">我的记录</text>
          </view>
          <view
            class="quick-btn"
            @tap="openReport"
          >
            <image
              class="quick-btn-icon"
              src="/static/managercenter.png"
              mode="aspectFit"
            />
            <text class="quick-btn-text">经营月报</text>
          </view>
        </view>
      </template>

      <view
        v-else-if="!overviewError"
        class="empty-box"
      >
        <text class="empty-text">{{ overviewLoading ? '正在加载门店营业概览...' : '暂无营业概览数据' }}</text>
      </view>
    </view>

    <!-- 已登录：动态菜单宫格 -->
    <view
      v-if="authStore.isAuthenticated"
      class="section-card"
    >
      <view class="section-header">
        <view class="section-title-group">
          <text class="section-title">功能菜单</text>
          <text class="version-badge">
            {{ menuStore.menuVersion !== null ? `v${menuStore.menuVersion}` : '未拉取' }}
          </text>
        </view>
        <view
          class="mini-action-btn primary"
          @tap="handleRefreshMenus"
        >
          <text class="mini-action-text primary">
            {{ menuStore.loading ? '同步中...' : '↻ 刷新菜单' }}
          </text>
        </view>
      </view>

      <view
        v-if="menuStore.error"
        class="inline-error"
      >
        <text class="inline-error-text">{{ menuStore.error }}</text>
      </view>

      <view
        v-if="dynamicMenus.length > 0"
        class="menu-grid"
      >
        <view
          v-for="item in dynamicMenus"
          :key="item.menuCode"
          class="menu-tile"
          @tap="handleOpenMenu(item.componentKey)"
        >
          <view
            class="menu-icon-wrap"
            :style="{
              backgroundColor: getMenuVisualMeta(item.componentKey).accentBg,
              color: getMenuVisualMeta(item.componentKey).accentColor,
            }"
          >
            <text class="menu-glyph">{{ getMenuVisualMeta(item.componentKey).glyph }}</text>
          </view>
          <text class="menu-name">{{ item.menuName }}</text>
          <text class="menu-hint">{{ getMenuVisualMeta(item.componentKey).hint }}</text>
        </view>
      </view>

      <view
        v-else-if="!menuStore.error"
        class="empty-box"
      >
        <text class="empty-text">
          {{ menuStore.loading ? '正在拉取动态菜单...' : '当前账号暂无已授权的小程序菜单' }}
        </text>
      </view>

      <view
        v-if="menuStore.rejectedKeys.length > 0"
        class="rejected-tip"
      >
        <text class="rejected-tip-text">
          已安全拦截未注册组件：{{ menuStore.rejectedKeys.join(', ') }}
        </text>
      </view>
    </view>

    <!-- 已登录：简洁服务状态条 -->
    <view
      v-if="authStore.isAuthenticated && dashboardStore.summary"
      class="infra-strip"
    >
      <view
        class="infra-pill"
        :class="dbHealthy ? 'healthy' : 'warn'"
      >
        <view class="infra-dot" />
        <text class="infra-label">DB</text>
        <text class="infra-status">{{ dashboardStore.summary.databaseStatus }}</text>
      </view>
      <view
        class="infra-pill"
        :class="redisHealthy ? 'healthy' : 'warn'"
      >
        <view class="infra-dot" />
        <text class="infra-label">Redis</text>
        <text class="infra-status">{{ dashboardStore.summary.redisStatus }}</text>
      </view>
      <view class="infra-pill info">
        <text class="infra-label">门店</text>
        <text class="infra-status">{{ dashboardStore.summary.storeCount }} 家</text>
      </view>
    </view>

  </view>
</template>

<style scoped>
.home-page {
  min-height: 100vh;
  padding: 24rpx 24rpx calc(210rpx + env(safe-area-inset-bottom));
  background-color: #f3f6fb;
}

.hero-card {
  padding: 32rpx 28rpx;
  margin-bottom: 22rpx;
  background: linear-gradient(135deg, #0b3b66 0%, #1652a8 52%, #1677ff 100%);
  border-radius: 28rpx;
  box-shadow: 0 16rpx 36rpx rgba(22, 82, 168, 0.24);
}

.hero-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12rpx;
  margin-bottom: 26rpx;
}

.brand-chip {
  display: flex;
  align-items: center;
  gap: 10rpx;
  padding: 6rpx 16rpx 6rpx 6rpx;
  background-color: rgba(255, 255, 255, 0.16);
  border-radius: 999rpx;
}

.brand-logo-pill {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 48rpx;
  height: 44rpx;
  padding: 4rpx 6rpx;
  background-color: #ffffff;
  border-radius: 999rpx;
}

.brand-logo-mini {
  width: 100%;
  height: 100%;
}

.month-switcher {
  display: flex;
  align-items: center;
  gap: 6rpx;
}

.month-step {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 36rpx;
  height: 36rpx;
  font-size: 28rpx;
  line-height: 1;
  color: #475569;
  background-color: #f1f5f9;
  border-radius: 999rpx;
}

.pending-list {
  padding: 16rpx 18rpx;
  margin-bottom: 16rpx;
  background-color: #f8fafc;
  border: 1rpx solid #e2e8f0;
  border-radius: 16rpx;
}

.pending-list-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 10rpx;
}

.pending-list-title {
  font-size: 23rpx;
  font-weight: 700;
  color: #334155;
}

.pending-list-more {
  font-size: 22rpx;
  font-weight: 600;
  color: #1677ff;
}

.pending-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 12rpx 0;
  border-top: 1rpx solid #e2e8f0;
}

.pending-row-left {
  display: flex;
  flex-direction: column;
  gap: 4rpx;
}

.pending-date {
  font-size: 24rpx;
  font-weight: 600;
  color: #0f172a;
}

.pending-meta {
  font-size: 20rpx;
  color: #64748b;
}

.pending-amount {
  font-size: 26rpx;
  font-weight: 700;
  color: #0b3b66;
}

.quick-btn-icon {
  width: 28rpx;
  height: 28rpx;
  margin-right: 8rpx;
}

.brand-chip-dot {
  width: 12rpx;
  height: 12rpx;
  background-color: #4ade80;
  border-radius: 999rpx;
}

.brand-chip-text {
  font-size: 22rpx;
  font-weight: 600;
  color: #ffffff;
}

.store-pill {
  max-width: 260rpx;
  padding: 8rpx 16rpx;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 21rpx;
  color: #eff6ff;
  background-color: rgba(15, 23, 42, 0.25);
  border-radius: 999rpx;
}

.hero-user-row {
  display: flex;
  align-items: center;
  gap: 20rpx;
}

.avatar {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  justify-content: center;
  width: 84rpx;
  height: 84rpx;
  background: rgba(255, 255, 255, 0.22);
  border: 2rpx solid rgba(255, 255, 255, 0.5);
  border-radius: 999rpx;
}

.avatar-text {
  font-size: 36rpx;
  font-weight: 700;
  color: #ffffff;
}

.user-meta {
  flex: 1;
  min-width: 0;
}

.user-greeting {
  display: block;
  font-size: 34rpx;
  font-weight: 700;
  color: #ffffff;
}

.role-row {
  display: flex;
  flex-wrap: wrap;
  gap: 10rpx;
  margin-top: 8rpx;
}

.role-tag {
  padding: 4rpx 14rpx;
  font-size: 20rpx;
  color: #eff6ff;
  background-color: rgba(255, 255, 255, 0.18);
  border-radius: 999rpx;
}

.hero-arrow {
  font-size: 40rpx;
  color: rgba(255, 255, 255, 0.75);
}

.hero-guest {
  padding-top: 6rpx;
}

.guest-title {
  display: block;
  font-size: 38rpx;
  font-weight: 700;
  color: #ffffff;
}

.guest-desc {
  display: block;
  margin-top: 10rpx;
  font-size: 25rpx;
  line-height: 1.55;
  color: rgba(239, 246, 255, 0.9);
}

.hero-login-btn {
  width: 240rpx;
  height: 76rpx;
  line-height: 76rpx;
  margin: 24rpx 0 0;
  font-size: 26rpx;
  font-weight: 600;
  color: #1d4ed8;
  background-color: #ffffff;
  border: none;
  border-radius: 999rpx;
}

.hero-login-btn::after {
  border: none;
}

.section-card {
  padding: 26rpx 24rpx;
  margin-bottom: 22rpx;
  background-color: #ffffff;
  border: 1rpx solid #e2e8f0;
  border-radius: 24rpx;
  box-shadow: 0 8rpx 24rpx rgba(15, 23, 42, 0.04);
}

.guide-card {
  text-align: center;
  padding: 40rpx 32rpx;
}

.guide-badge {
  display: inline-block;
  padding: 6rpx 18rpx;
  margin-bottom: 16rpx;
  font-size: 22rpx;
  font-weight: 500;
  color: #1677ff;
  background-color: #eff6ff;
  border-radius: 999rpx;
}

.guide-title {
  display: block;
  font-size: 32rpx;
  font-weight: 700;
  color: #0f172a;
}

.guide-desc {
  display: block;
  margin: 14rpx 0 28rpx;
  font-size: 24rpx;
  line-height: 1.65;
  color: #64748b;
}

.primary-btn {
  width: 100%;
  height: 84rpx;
  line-height: 84rpx;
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

.section-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12rpx;
  margin-bottom: 18rpx;
}

.section-title-group {
  display: flex;
  align-items: center;
  gap: 12rpx;
}

.section-title {
  font-size: 30rpx;
  font-weight: 700;
  color: #0f172a;
}

.month-chip {
  padding: 4rpx 14rpx;
  font-size: 21rpx;
  font-weight: 600;
  color: #0f766e;
  background-color: #f0fdfa;
  border: 1rpx solid #99f6e4;
  border-radius: 999rpx;
}

.version-badge {
  padding: 4rpx 14rpx;
  font-size: 20rpx;
  font-weight: 600;
  color: #1d4ed8;
  background-color: #eff6ff;
  border: 1rpx solid #bfdbfe;
  border-radius: 999rpx;
}

.mini-action-btn {
  padding: 10rpx 20rpx;
  background-color: #f1f5f9;
  border-radius: 999rpx;
}

.mini-action-btn.primary {
  background-color: #eff6ff;
  border: 1rpx solid #bfdbfe;
}

.mini-action-text {
  font-size: 22rpx;
  font-weight: 500;
  color: #475569;
}

.mini-action-text.primary {
  color: #1677ff;
  font-weight: 600;
}

.inline-error {
  padding: 16rpx 20rpx;
  margin-bottom: 16rpx;
  background-color: #fef2f2;
  border: 1rpx solid #fecaca;
  border-radius: 14rpx;
}

.inline-error-text {
  font-size: 23rpx;
  color: #dc2626;
}

.revenue-hero {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16rpx;
  padding: 22rpx 24rpx;
  margin-bottom: 16rpx;
  background: linear-gradient(135deg, #f0f7ff 0%, #e0eeff 100%);
  border: 1rpx solid #dbeafe;
  border-radius: 18rpx;
}

.revenue-hero-left {
  flex: 1;
  min-width: 0;
}

.revenue-hero-label {
  display: block;
  font-size: 22rpx;
  color: #475569;
}

.revenue-hero-value {
  display: block;
  margin-top: 6rpx;
  font-size: 46rpx;
  font-weight: 800;
  line-height: 1.15;
  color: #0b3b66;
}

.revenue-hero-value.negative {
  color: #dc2626;
}

.seat-badge {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  min-width: 100rpx;
  padding: 12rpx 16rpx;
  background-color: #ffffff;
  border-radius: 16rpx;
  box-shadow: 0 4rpx 12rpx rgba(22, 119, 255, 0.08);
}

.seat-badge-num {
  font-size: 32rpx;
  font-weight: 800;
  color: #1677ff;
  line-height: 1.1;
}

.seat-badge-label {
  margin-top: 4rpx;
  font-size: 19rpx;
  color: #64748b;
}

.mix-bar-wrap {
  margin-bottom: 18rpx;
}

.mix-bar {
  display: flex;
  height: 14rpx;
  overflow: hidden;
  background-color: #f1f5f9;
  border-radius: 999rpx;
}

.mix-seg {
  height: 100%;
}

.mix-seg.netfee {
  background-color: #1677ff;
}

.mix-seg.goods {
  background-color: #06b6d4;
}

.mix-legend {
  display: flex;
  align-items: center;
  gap: 20rpx;
  margin-top: 10rpx;
}

.legend-item {
  display: flex;
  align-items: center;
  gap: 8rpx;
}

.legend-dot {
  width: 12rpx;
  height: 12rpx;
  border-radius: 999rpx;
}

.legend-dot.netfee {
  background-color: #1677ff;
}

.legend-dot.goods {
  background-color: #06b6d4;
}

.legend-text {
  font-size: 21rpx;
  color: #475569;
}

.legend-extra {
  margin-left: auto;
  font-size: 21rpx;
  color: #64748b;
}

.pending-banner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12rpx;
  padding: 14rpx 18rpx;
  margin-bottom: 18rpx;
  background-color: #fffbeb;
  border: 1rpx solid #fde68a;
  border-radius: 14rpx;
}

.pending-banner-left {
  display: flex;
  align-items: center;
  gap: 10rpx;
  flex: 1;
  min-width: 0;
}

.pending-dot {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  justify-content: center;
  width: 30rpx;
  height: 30rpx;
  font-size: 20rpx;
  font-weight: 800;
  color: #ffffff;
  background-color: #d97706;
  border-radius: 999rpx;
}

.pending-text {
  font-size: 22rpx;
  color: #92400e;
  line-height: 1.4;
}

.pending-num {
  font-weight: 800;
  color: #b45309;
}

.pending-link {
  flex-shrink: 0;
  font-size: 22rpx;
  font-weight: 600;
  color: #b45309;
}

.metrics-grid {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 12rpx;
}

.metric-item {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 18rpx 8rpx;
  background-color: #f8fafc;
  border: 1rpx solid #f1f5f9;
  border-radius: 16rpx;
}

.metric-value {
  font-size: 26rpx;
  font-weight: 800;
  line-height: 1.2;
}

.metric-label {
  margin-top: 6rpx;
  font-size: 20rpx;
  color: #64748b;
  text-align: center;
}

.quick-actions {
  display: flex;
  gap: 14rpx;
  margin-top: 18rpx;
}

.quick-btn {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  height: 72rpx;
  background-color: #f1f5f9;
  border-radius: 14rpx;
}

.quick-btn.primary {
  background-color: #1677ff;
}

.quick-btn-text {
  font-size: 25rpx;
  font-weight: 600;
  color: #334155;
}

.quick-btn-text.primary {
  color: #ffffff;
}

.menu-grid {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 16rpx;
}

.menu-tile {
  display: flex;
  flex-direction: column;
  align-items: center;
  padding: 24rpx 12rpx 20rpx;
  background-color: #f8fafc;
  border: 1rpx solid #eef2f6;
  border-radius: 20rpx;
}

.menu-icon-wrap {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 76rpx;
  height: 76rpx;
  margin-bottom: 14rpx;
  border-radius: 22rpx;
}

.menu-glyph {
  font-size: 34rpx;
  font-weight: 700;
}

.menu-name {
  font-size: 24rpx;
  font-weight: 600;
  color: #0f172a;
  text-align: center;
  line-height: 1.3;
}

.menu-hint {
  margin-top: 6rpx;
  font-size: 20rpx;
  color: #64748b;
}

.empty-box {
  padding: 36rpx 20rpx;
  text-align: center;
  background-color: #f8fafc;
  border-radius: 16rpx;
}

.empty-text {
  font-size: 24rpx;
  color: #64748b;
}

.rejected-tip {
  margin-top: 16rpx;
  padding: 12rpx 16rpx;
  background-color: #fffbeb;
  border-radius: 12rpx;
}

.rejected-tip-text {
  font-size: 21rpx;
  color: #b45309;
}

.infra-strip {
  display: flex;
  gap: 12rpx;
  padding: 4rpx 0 8rpx;
}

.infra-pill {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8rpx;
  padding: 12rpx 14rpx;
  border-radius: 14rpx;
  border: 1rpx solid #e2e8f0;
  background-color: #ffffff;
}

.infra-pill.healthy {
  border-color: #bbf7d0;
  background-color: #f0fdf4;
}

.infra-pill.warn {
  border-color: #fde68a;
  background-color: #fffbeb;
}

.infra-dot {
  width: 10rpx;
  height: 10rpx;
  border-radius: 999rpx;
  background-color: #d97706;
}

.infra-pill.healthy .infra-dot {
  background-color: #16a34a;
}

.infra-label {
  font-size: 20rpx;
  font-weight: 600;
  color: #475569;
}

.infra-status {
  font-size: 20rpx;
  font-weight: 600;
  color: #15803d;
}

.infra-pill.warn .infra-status {
  color: #b45309;
}

.infra-pill.info .infra-status {
  color: #1d4ed8;
}
</style>
