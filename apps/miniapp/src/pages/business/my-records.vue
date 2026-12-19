<script setup lang="ts">
import { computed, ref } from 'vue';
import { onShow } from '@dcloudio/uni-app';
import { fetchDailyList, type DailyRecordDto } from '@/api/business';
import { ApiError } from '@/api/client';
import CustomTabBar from '@/custom-tab-bar/index.vue';
import { LOGIN_PAGE_PATH } from '@/router/pageRegistry';
import { useAuthStore } from '@/stores/auth';
import { useBusinessContextStore } from '@/stores/business';
import {
  DEFAULT_BUSINESS_MONTH,
  formatApiError,
  formatMoney,
  formatMonthLabel,
  getSourceTypeLabel,
  getStatusMeta,
  isNegativeDecimal,
  shiftMonth,
} from '@/utils/business';

interface FilterChip {
  value: string;
  label: string;
}

const STATUS_FILTERS: readonly FilterChip[] = [
  { value: '', label: '全部' },
  { value: 'DRAFT', label: '草稿' },
  { value: 'PENDING_REVIEW', label: '待审核' },
  { value: 'REJECTED', label: '已驳回' },
  { value: 'APPROVED', label: '已审核' },
];

const authStore = useAuthStore();
const businessCtx = useBusinessContextStore();

const month = computed(() => businessCtx.selectedMonth || DEFAULT_BUSINESS_MONTH);
const statusFilter = ref('');
const records = ref<DailyRecordDto[]>([]);
const total = ref(0);
const loading = ref(false);
const errorText = ref<string | null>(null);

onShow(() => {
  authStore.hydrateFromStorage();
  if (authStore.isAuthenticated) {
    void loadRecords();
  } else {
    records.value = [];
    total.value = 0;
  }
});

async function loadRecords(): Promise<void> {
  if (!authStore.accessToken) {
    return;
  }
  loading.value = true;
  errorText.value = null;
  try {
    const resp = await fetchDailyList(
      {
        month: month.value,
        status: statusFilter.value,
        page: 1,
        pageSize: 31,
      },
      { accessToken: authStore.accessToken },
    );
    records.value = resp.items ?? [];
    total.value = resp.total ?? records.value.length;
  } catch (err) {
    if (err instanceof ApiError && err.status === 401) {
      authStore.clearSession();
      records.value = [];
      errorText.value = '登录已过期，请重新登录';
      return;
    }
    errorText.value = formatApiError(err, '获取提交记录失败');
  } finally {
    loading.value = false;
  }
}

function handleMonthStep(delta: number): void {
  businessCtx.setMonth(shiftMonth(month.value, delta));
  void loadRecords();
}

function handleMonthPick(e: { detail: { value: string } }): void {
  businessCtx.setMonth(e.detail.value);
  void loadRecords();
}

function handleSelectStatus(val: string): void {
  if (statusFilter.value === val) {
    return;
  }
  statusFilter.value = val;
  void loadRecords();
}

function openDetail(id: string): void {
  uni.navigateTo({ url: `/pages/business/detail?id=${encodeURIComponent(id)}` });
}

function openCreate(): void {
  businessCtx.requestCreateDaily();
  uni.switchTab({ url: '/pages/business/edit' });
}

function openLogin(): void {
  uni.navigateTo({ url: LOGIN_PAGE_PATH });
}

function hasNegativeAlert(item: DailyRecordDto): boolean {
  return (
    isNegativeDecimal(item.input?.netFeeCash) ||
    isNegativeDecimal(item.calculated?.cashShouldDeposit)
  );
}
</script>

<template>
  <view class="records-page">
    <view
      v-if="!authStore.isAuthenticated"
      class="guest-card"
    >
      <text class="guest-title">请先登录后查看记录</text>
      <text class="guest-desc">登录后可按月份与状态筛选门店日报提交记录，点击任意卡片进入详情与操作。</text>
      <button
        class="primary-btn"
        @tap="openLogin"
      >
        前往登录
      </button>
    </view>

    <template v-else>
      <!-- 月份与筛选头部 -->
      <view class="filter-card">
        <view class="month-bar">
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
              <text class="month-text">{{ formatMonthLabel(month) }}</text>
              <text class="month-count">共 {{ total }} 条</text>
            </view>
          </picker>
          <view
            class="month-btn"
            @tap="handleMonthStep(1)"
          >
            <text class="month-btn-text">›</text>
          </view>
        </view>

        <scroll-view
          scroll-x
          class="status-scroll"
        >
          <view class="status-chips">
            <view
              v-for="chip in STATUS_FILTERS"
              :key="chip.value || 'all'"
              class="status-chip"
              :class="{ active: statusFilter === chip.value }"
              @tap="handleSelectStatus(chip.value)"
            >
              <text
                class="status-chip-text"
                :class="{ active: statusFilter === chip.value }"
              >
                {{ chip.label }}
              </text>
            </view>
          </view>
        </scroll-view>
      </view>

      <!-- 错误提示 -->
      <view
        v-if="errorText"
        class="error-banner"
      >
        <text class="error-text">{{ errorText }}</text>
      </view>

      <!-- 列表内容 -->
      <view
        v-if="loading && records.length === 0"
        class="empty-card"
      >
        <text class="empty-text">正在加载日报记录...</text>
      </view>

      <view
        v-else-if="records.length === 0"
        class="empty-card"
      >
        <text class="empty-title">暂无符合条件的日报</text>
        <text class="empty-text">可以切换月份或状态，或者立即新增一条日报记录。</text>
        <button
          class="empty-btn"
          @tap="openCreate"
        >
          ＋ 去录入日报
        </button>
      </view>

      <view
        v-else
        class="record-list"
      >
        <view
          v-for="item in records"
          :key="item.id"
          class="record-card"
          @tap="openDetail(item.id)"
        >
          <view class="record-top">
            <view class="date-wrap">
              <text class="record-date">{{ item.businessDate }}</text>
              <text class="source-tag">{{ getSourceTypeLabel(item.sourceType) }}</text>
            </view>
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

          <view class="record-metrics">
            <view class="rm-cell primary">
              <text class="rm-label">总营业额</text>
              <text
                class="rm-value large"
                :class="{ negative: isNegativeDecimal(item.calculated?.totalRevenue) }"
              >
                {{ formatMoney(item.calculated?.totalRevenue) }}
              </text>
            </view>
            <view class="rm-cell">
              <text class="rm-label">现金应存</text>
              <text
                class="rm-value"
                :class="{ negative: isNegativeDecimal(item.calculated?.cashShouldDeposit) }"
              >
                {{ formatMoney(item.calculated?.cashShouldDeposit) }}
              </text>
            </view>
            <view class="rm-cell">
              <text class="rm-label">上机人次</text>
              <text class="rm-value">{{ item.input?.onlineCount ?? '--' }}</text>
            </view>
            <view class="rm-cell">
              <text class="rm-label">客单价</text>
              <text class="rm-value">{{ formatMoney(item.calculated?.avgSpendPerPerson) }}</text>
            </view>
          </view>

          <view
            v-if="hasNegativeAlert(item)"
            class="neg-alert"
          >
            <text class="neg-alert-text">
              ⚠ 含负值提示：
              <text v-if="isNegativeDecimal(item.input?.netFeeCash)">
                网费现金 {{ formatMoney(item.input?.netFeeCash) }}
              </text>
              <text v-if="isNegativeDecimal(item.calculated?.cashShouldDeposit)">
                现金应存 {{ formatMoney(item.calculated?.cashShouldDeposit) }}
              </text>
            </text>
          </view>

          <view class="record-foot">
            <text class="foot-meta">
              {{ item.storeName || '乐活街店' }} · 版本 v{{ item.version }}
            </text>
            <text class="foot-link">查看详情 ›</text>
          </view>
        </view>
      </view>
    </template>

    <!-- #ifdef H5 -->
    <CustomTabBar active-path="/pages/business/my-records" />
    <!-- #endif -->
  </view>
</template>

<style scoped>
.records-page {
  min-height: 100vh;
  padding: 20rpx 22rpx calc(168rpx + env(safe-area-inset-bottom));
  background-color: #f3f6fb;
}

.guest-card,
.empty-card {
  margin-top: 28rpx;
  padding: 48rpx 32rpx;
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
  line-height: 1.55;
  color: #64748b;
}

.primary-btn,
.empty-btn {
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

.primary-btn::after,
.empty-btn::after {
  border: none;
}

.filter-card {
  padding: 20rpx;
  margin-bottom: 18rpx;
  background-color: #ffffff;
  border: 1rpx solid #e2e8f0;
  border-radius: 22rpx;
  box-shadow: 0 6rpx 20rpx rgba(15, 23, 42, 0.04);
}

.month-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 16rpx;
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
  font-weight: 600;
  color: #334155;
  line-height: 1;
}

.month-center {
  display: flex;
  flex-direction: column;
  align-items: center;
}

.month-text {
  font-size: 32rpx;
  font-weight: 700;
  color: #0f172a;
}

.month-count {
  margin-top: 2rpx;
  font-size: 21rpx;
  color: #64748b;
}

.status-scroll {
  width: 100%;
  white-space: nowrap;
}

.status-chips {
  display: flex;
  gap: 12rpx;
}

.status-chip {
  flex-shrink: 0;
  padding: 10rpx 24rpx;
  background-color: #f1f5f9;
  border-radius: 999rpx;
}

.status-chip.active {
  background-color: #1677ff;
}

.status-chip-text {
  font-size: 23rpx;
  font-weight: 500;
  color: #475569;
}

.status-chip-text.active {
  font-weight: 600;
  color: #ffffff;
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

.record-list {
  display: flex;
  flex-direction: column;
  gap: 16rpx;
}

.record-card {
  padding: 24rpx;
  background-color: #ffffff;
  border: 1rpx solid #e2e8f0;
  border-radius: 22rpx;
  box-shadow: 0 6rpx 18rpx rgba(15, 23, 42, 0.04);
}

.record-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12rpx;
  margin-bottom: 16rpx;
}

.date-wrap {
  display: flex;
  align-items: center;
  gap: 10rpx;
}

.record-date {
  font-size: 30rpx;
  font-weight: 700;
  color: #0f172a;
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
}

.source-tag {
  padding: 4rpx 12rpx;
  font-size: 19rpx;
  color: #475569;
  background-color: #f1f5f9;
  border-radius: 8rpx;
}

.status-badge {
  padding: 6rpx 16rpx;
  font-size: 21rpx;
  font-weight: 600;
  border: 1rpx solid transparent;
  border-radius: 999rpx;
}

.record-metrics {
  display: grid;
  grid-template-columns: repeat(2, 1fr);
  gap: 12rpx;
  padding: 16rpx;
  background-color: #f8fafc;
  border-radius: 16rpx;
}

.rm-cell {
  display: flex;
  flex-direction: column;
}

.rm-label {
  font-size: 20rpx;
  color: #64748b;
}

.rm-value {
  margin-top: 4rpx;
  font-size: 26rpx;
  font-weight: 700;
  color: #0f172a;
}

.rm-value.large {
  font-size: 30rpx;
  color: #0b3b66;
}

.rm-value.negative {
  color: #dc2626;
}

.neg-alert {
  margin-top: 12rpx;
  padding: 10rpx 14rpx;
  background-color: #fef2f2;
  border: 1rpx solid #fecaca;
  border-radius: 12rpx;
}

.neg-alert-text {
  font-size: 21rpx;
  font-weight: 600;
  color: #dc2626;
}

.record-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding-top: 14rpx;
  margin-top: 14rpx;
  border-top: 1rpx solid #f1f5f9;
}

.foot-meta {
  font-size: 21rpx;
  color: #94a3b8;
}

.foot-link {
  font-size: 22rpx;
  font-weight: 600;
  color: #1677ff;
}
</style>
