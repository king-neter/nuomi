<script setup lang="ts">
import { computed, ref } from 'vue';
import { onShow } from '@dcloudio/uni-app';
import { fetchMonthlyReport, type MonthlyReportDto } from '@/api/business';
import { ApiError } from '@/api/client';
import { LOGIN_PAGE_PATH } from '@/router/pageRegistry';
import { useAuthStore } from '@/stores/auth';
import { useBusinessContextStore } from '@/stores/business';
import { useTabBarStore } from '@/stores/tabbar';
import CustomTabBar from '@/components/CustomTabBar.vue';
import {
  DEFAULT_BUSINESS_MONTH,
  calcDisplayRatioPercent,
  formatApiError,
  formatMoney,
  formatMonthLabel,
  formatPercent,
  getStatusMeta,
  isNegativeDecimal,
  shiftMonth,
} from '@/utils/business';

const authStore = useAuthStore();
const businessCtx = useBusinessContextStore();
const tabBarStore = useTabBarStore();

const month = computed(() => businessCtx.selectedMonth || DEFAULT_BUSINESS_MONTH);
const report = ref<MonthlyReportDto | null>(null);
const loading = ref(false);
const errorText = ref<string | null>(null);

const totals = computed(() => report.value?.totals ?? null);

const netFeeRatio = computed(() =>
  calcDisplayRatioPercent(totals.value?.netFeeTotal, totals.value?.totalRevenue),
);
const goodsRatio = computed(() => {
  if (!totals.value) {
    return 0;
  }
  const nf = netFeeRatio.value;
  if (nf === 0 && Number(totals.value.goodsTotal ?? 0) <= 0) {
    return 0;
  }
  return Math.max(0, 100 - nf);
});

const summaryCells = computed(() => {
  const t = totals.value;
  if (!t) {
    return [];
  }
  return [
    { key: 'onlineCount', label: '上机人次', value: String(t.onlineCount ?? 0), accent: '#0f172a' },
    {
      key: 'occupancyRate',
      label: '平均上座率',
      value: formatPercent(t.avgOccupancyRate ?? t.occupancyRate),
      accent: '#7c3aed',
    },
    {
      key: 'revenuePerSeat',
      label: '平均机效',
      value: formatMoney(t.avgRevenuePerSeat ?? t.revenuePerSeat),
      accent: '#d97706',
    },
    {
      key: 'avgSpend',
      label: '客单价',
      value: formatMoney(t.avgSpendPerPerson),
      accent: '#0f766e',
    },
    {
      key: 'cashDeposit',
      label: '现金应存',
      value: formatMoney(t.cashShouldDeposit),
      accent: isNegativeDecimal(t.cashShouldDeposit) ? '#dc2626' : '#16a34a',
    },
    {
      key: 'newMembers',
      label: '新增会员',
      value: String(t.newMembers ?? 0),
      accent: '#1677ff',
    },
  ];
});

onShow(() => {
  tabBarStore.setActivePath('/pages/report/index');
  authStore.hydrateFromStorage();
  if (authStore.isAuthenticated) {
    if (authStore.canViewReports) {
      void loadReport();
    } else {
      report.value = null;
      errorText.value = null;
    }
  } else {
    report.value = null;
  }
});

async function loadReport(): Promise<void> {
  if (!authStore.accessToken || !authStore.canViewReports) {
    return;
  }
  loading.value = true;
  errorText.value = null;
  try {
    report.value = await fetchMonthlyReport(month.value, {
      accessToken: authStore.accessToken,
    });
  } catch (err) {
    if (err instanceof ApiError && err.status === 401) {
      authStore.clearSession();
      report.value = null;
      errorText.value = '登录已过期，请重新登录';
      return;
    }
    errorText.value = formatApiError(err, '获取经营月报失败');
  } finally {
    loading.value = false;
  }
}

function handleMonthStep(delta: number): void {
  businessCtx.setMonth(shiftMonth(month.value, delta));
  void loadReport();
}

function handleMonthPick(e: { detail: { value: string } }): void {
  businessCtx.setMonth(e.detail.value);
  void loadReport();
}

function openDetail(id: string): void {
  uni.navigateTo({ url: `/pages/business/detail?id=${encodeURIComponent(id)}` });
}

function openReview(): void {
  uni.navigateTo({ url: '/pages/business/review' });
}

function openLogin(): void {
  uni.navigateTo({ url: LOGIN_PAGE_PATH });
}
</script>

<template>
  <view class="report-page">
    <view
      v-if="!authStore.isAuthenticated"
      class="guest-card"
    >
      <text class="guest-title">请先登录后查看经营报表</text>
      <text class="guest-desc">正式月报仅统计已审核通过的营业日报，所有指标由后端 Decimal 引擎汇总。</text>
      <button
        class="primary-btn"
        @tap="openLogin"
      >
        前往登录
      </button>
    </view>

    <view
      v-else-if="!authStore.canViewReports"
      class="empty-card"
    >
      <text class="empty-text">当前角色无统计报表查看权限</text>
    </view>

    <template v-else>
      <!-- 月份切换 -->
      <view class="month-card">
        <view
          class="month-btn"
          @tap="handleMonthStep(-1)"
        >
          <text class="month-btn-text">‹</text>
        </view>
        <picker
          mode="date"
          fields="month"
          :value="month"
          @change="handleMonthPick"
        >
          <view class="month-center">
            <text class="month-title">{{ formatMonthLabel(month) }}</text>
            <text class="month-sub">{{ report?.storeName || '当前门店' }}</text>
          </view>
        </picker>
        <view
          class="month-btn"
          @tap="handleMonthStep(1)"
        >
          <text class="month-btn-text">›</text>
        </view>
      </view>

      <view
        v-if="errorText"
        class="error-banner"
      >
        <text class="error-text">{{ errorText }}</text>
      </view>

      <view
        v-if="loading && !report"
        class="empty-card"
      >
        <text class="empty-text">正在生成月度经营报表...</text>
      </view>

      <template v-else-if="report">
        <!-- 月度汇总英雄卡 -->
        <view class="summary-hero">
          <view class="hero-row-top">
            <text class="hero-label">月度正式总营收</text>
            <text class="seat-pill">{{ report.seatCount }} 台机位</text>
          </view>
          <text class="hero-amount">{{ formatMoney(totals?.totalRevenue) }}</text>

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
          <view class="mix-row">
            <text class="mix-item">网费 {{ formatMoney(totals?.netFeeTotal) }}（{{ netFeeRatio }}%）</text>
            <text class="mix-item">商品 {{ formatMoney(totals?.goodsTotal) }}（{{ goodsRatio }}%）</text>
          </view>

          <view class="day-stats">
            <view class="day-stat">
              <text class="day-num">{{ report.approvedDays }}</text>
              <text class="day-lbl">已审核天数</text>
            </view>
            <view class="day-divider" />
            <view class="day-stat">
              <text class="day-num warn">{{ report.pendingDays }}</text>
              <text class="day-lbl">待审核天数</text>
            </view>
            <view class="day-divider" />
            <view class="day-stat">
              <text class="day-num">{{ report.draftOrRejectedDays }}</text>
              <text class="day-lbl">草稿/驳回</text>
            </view>
          </view>
        </view>

        <!-- 待审核提示 -->
        <view
          v-if="report.pendingDays > 0"
          class="pending-tip"
          @tap="openReview"
        >
          <text class="pending-tip-text">
            ⚠ 另有 {{ report.pendingDays }} 天日报处于待审核状态，未计入正式月报汇总
          </text>
          <text class="pending-tip-link">去审核 ›</text>
        </view>

        <!-- 汇总指标 6 宫格 -->
        <view class="card">
          <text class="card-title">月度核心指标</text>
          <view class="metrics-grid">
            <view
              v-for="cell in summaryCells"
              :key="cell.key"
              class="metric-box"
            >
              <text
                class="metric-val"
                :style="{ color: cell.accent }"
              >
                {{ cell.value }}
              </text>
              <text class="metric-lbl">{{ cell.label }}</text>
            </view>
          </view>
        </view>

        <!-- 逐日已审核营收列表 -->
        <view class="section-head">
          <text class="section-title">逐日已审核营收明细</text>
          <text class="section-count">{{ report.items.length }} 天</text>
        </view>

        <view
          v-if="report.items.length === 0"
          class="empty-card"
        >
          <text class="empty-title">本月暂无已审核日报</text>
          <text class="empty-text">请在日报通过审核后查看正式月度逐日数据。</text>
        </view>

        <view
          v-else
          class="daily-list"
        >
          <view
            v-for="item in report.items"
            :key="item.id"
            class="daily-card"
            @tap="openDetail(item.id)"
          >
            <view class="dc-top">
              <view class="dc-date-wrap">
                <text class="dc-date">{{ item.businessDate }}</text>
                <text
                  class="status-badge"
                  :style="{
                    color: getStatusMeta(item.status).color,
                    backgroundColor: getStatusMeta(item.status).bg,
                    borderColor: getStatusMeta(item.status).border,
                  }"
                >
                  {{ getStatusMeta(item.status).label }}
                </text>
              </view>
              <text class="dc-total">{{ formatMoney(item.calculated?.totalRevenue) }}</text>
            </view>

            <view class="dc-metrics">
              <text class="dc-m">网费 {{ formatMoney(item.calculated?.netFeeTotal) }}</text>
              <text class="dc-m">商品 {{ formatMoney(item.calculated?.goodsTotal) }}</text>
              <text
                class="dc-m"
                :class="{ negative: isNegativeDecimal(item.calculated?.cashShouldDeposit) }"
              >
                现金 {{ formatMoney(item.calculated?.cashShouldDeposit) }}
              </text>
            </view>

            <view class="dc-foot">
              <text class="dc-foot-info">
                上机 {{ item.input?.onlineCount ?? 0 }} 人 · 上座率 {{ formatPercent(item.calculated?.occupancyRate) }} · 机效 {{ formatMoney(item.calculated?.revenuePerSeat) }}
              </text>
              <text class="dc-arrow">›</text>
            </view>
          </view>
        </view>
      </template>
    </template>

    <CustomTabBar active-path="/pages/report/index" />
  </view>
</template>

<style scoped>
.report-page {
  min-height: 100vh;
  padding: 20rpx 22rpx calc(168rpx + env(safe-area-inset-bottom));
  background-color: #f3f6fb;
}

.guest-card,
.empty-card {
  margin-top: 24rpx;
  padding: 46rpx 32rpx;
  text-align: center;
  background-color: #ffffff;
  border: 1rpx solid #e2e8f0;
  border-radius: 24rpx;
}

.guest-title,
.empty-title {
  display: block;
  font-size: 30rpx;
  font-weight: 700;
  color: #0f172a;
}

.guest-desc,
.empty-text {
  display: block;
  margin: 12rpx 0 24rpx;
  font-size: 24rpx;
  color: #64748b;
  line-height: 1.5;
}

.primary-btn {
  width: 100%;
  height: 82rpx;
  line-height: 82rpx;
  font-size: 27rpx;
  font-weight: 600;
  color: #ffffff;
  background: linear-gradient(135deg, #1677ff 0%, #2563eb 100%);
  border: none;
  border-radius: 16rpx;
}

.primary-btn::after {
  border: none;
}

.month-card {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 18rpx 20rpx;
  margin-bottom: 18rpx;
  background-color: #ffffff;
  border: 1rpx solid #e2e8f0;
  border-radius: 22rpx;
  box-shadow: 0 6rpx 18rpx rgba(15, 23, 42, 0.04);
}

.month-btn {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 64rpx;
  height: 64rpx;
  background-color: #f1f5f9;
  border-radius: 16rpx;
}

.month-btn-text {
  font-size: 36rpx;
  color: #334155;
  line-height: 1;
}

.month-center {
  text-align: center;
}

.month-title {
  display: block;
  font-size: 32rpx;
  font-weight: 700;
  color: #0f172a;
}

.month-sub {
  display: block;
  margin-top: 2rpx;
  font-size: 21rpx;
  color: #64748b;
}

.error-banner {
  padding: 16rpx 20rpx;
  margin-bottom: 16rpx;
  background-color: #fef2f2;
  border: 1rpx solid #fecaca;
  border-radius: 16rpx;
}

.error-text {
  font-size: 23rpx;
  color: #dc2626;
}

.summary-hero {
  padding: 28rpx 26rpx;
  margin-bottom: 16rpx;
  background: linear-gradient(135deg, #1677ff 0%, #3b8eff 55%, #69b1ff 100%);
  border-radius: 26rpx;
  box-shadow: 0 14rpx 34rpx rgba(22, 82, 168, 0.22);
}

.hero-row-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.hero-label {
  font-size: 23rpx;
  color: rgba(239, 246, 255, 0.88);
}

.seat-pill {
  padding: 4rpx 14rpx;
  font-size: 20rpx;
  color: #eff6ff;
  background-color: rgba(255, 255, 255, 0.18);
  border-radius: 999rpx;
}

.hero-amount {
  display: block;
  margin: 10rpx 0 18rpx;
  font-size: 50rpx;
  font-weight: 800;
  color: #ffffff;
  line-height: 1.15;
}

.mix-bar {
  display: flex;
  height: 12rpx;
  overflow: hidden;
  background-color: rgba(255, 255, 255, 0.2);
  border-radius: 999rpx;
}

.mix-seg {
  height: 100%;
}

.mix-seg.netfee {
  background-color: #93c5fd;
}

.mix-seg.goods {
  background-color: #67e8f9;
}

.mix-row {
  display: flex;
  justify-content: space-between;
  gap: 12rpx;
  margin-top: 10rpx;
}

.mix-item {
  font-size: 20rpx;
  color: rgba(239, 246, 255, 0.92);
}

.day-stats {
  display: flex;
  align-items: center;
  margin-top: 22rpx;
  padding-top: 18rpx;
  border-top: 1rpx solid rgba(255, 255, 255, 0.18);
}

.day-stat {
  flex: 1;
  text-align: center;
}

.day-num {
  display: block;
  font-size: 32rpx;
  font-weight: 800;
  color: #ffffff;
}

.day-num.warn {
  color: #fde68a;
}

.day-lbl {
  display: block;
  margin-top: 4rpx;
  font-size: 20rpx;
  color: rgba(239, 246, 255, 0.8);
}

.day-divider {
  width: 1rpx;
  height: 44rpx;
  background-color: rgba(255, 255, 255, 0.2);
}

.pending-tip {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12rpx;
  padding: 14rpx 18rpx;
  margin-bottom: 16rpx;
  background-color: #fffbeb;
  border: 1rpx solid #fde68a;
  border-radius: 16rpx;
}

.pending-tip-text {
  flex: 1;
  font-size: 22rpx;
  color: #92400e;
  line-height: 1.4;
}

.pending-tip-link {
  flex-shrink: 0;
  font-size: 22rpx;
  font-weight: 600;
  color: #b45309;
}

.card {
  padding: 24rpx;
  margin-bottom: 20rpx;
  background-color: #ffffff;
  border: 1rpx solid #e2e8f0;
  border-radius: 22rpx;
  box-shadow: 0 6rpx 18rpx rgba(15, 23, 42, 0.04);
}

.card-title {
  display: block;
  margin-bottom: 16rpx;
  font-size: 28rpx;
  font-weight: 700;
  color: #0f172a;
}

.metrics-grid {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 12rpx;
}

.metric-box {
  display: flex;
  flex-direction: column;
  align-items: center;
  padding: 18rpx 8rpx;
  background-color: #f8fafc;
  border: 1rpx solid #f1f5f9;
  border-radius: 14rpx;
}

.metric-val {
  font-size: 25rpx;
  font-weight: 800;
  line-height: 1.2;
}

.metric-lbl {
  margin-top: 6rpx;
  font-size: 20rpx;
  color: #64748b;
}

.section-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 4rpx 6rpx 14rpx;
}

.section-title {
  font-size: 28rpx;
  font-weight: 700;
  color: #0f172a;
}

.section-count {
  font-size: 22rpx;
  color: #64748b;
}

.daily-list {
  display: flex;
  flex-direction: column;
  gap: 14rpx;
}

.daily-card {
  padding: 22rpx 24rpx;
  background-color: #ffffff;
  border: 1rpx solid #e2e8f0;
  border-radius: 20rpx;
  box-shadow: 0 4rpx 14rpx rgba(15, 23, 42, 0.03);
}

.dc-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12rpx;
}

.dc-date-wrap {
  display: flex;
  align-items: center;
  gap: 10rpx;
}

.dc-date {
  font-size: 28rpx;
  font-weight: 700;
  color: #0f172a;
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
}

.status-badge {
  padding: 4rpx 12rpx;
  font-size: 19rpx;
  font-weight: 600;
  border: 1rpx solid transparent;
  border-radius: 999rpx;
}

.dc-total {
  font-size: 32rpx;
  font-weight: 800;
  color: #0b3b66;
}

.dc-metrics {
  display: flex;
  flex-wrap: wrap;
  gap: 16rpx;
  margin-top: 12rpx;
}

.dc-m {
  font-size: 22rpx;
  color: #475569;
}

.dc-m.negative {
  font-weight: 600;
  color: #dc2626;
}

.dc-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-top: 12rpx;
  padding-top: 10rpx;
  border-top: 1rpx solid #f1f5f9;
}

.dc-foot-info {
  font-size: 21rpx;
  color: #64748b;
}

.dc-arrow {
  font-size: 30rpx;
  color: #94a3b8;
}
</style>
