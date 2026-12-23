<script setup lang="ts">
import { computed, ref } from 'vue';
import { onShow } from '@dcloudio/uni-app';
import {
  approveDailyRecord,
  fetchDailyList,
  rejectDailyRecord,
  type DailyRecordDto,
} from '@/api/business';
import { ApiError } from '@/api/client';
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
import { formatDateTime } from '@/utils/display';

const authStore = useAuthStore();
const businessCtx = useBusinessContextStore();

const mode = ref<'pending' | 'all'>('pending');
const month = computed(() => businessCtx.selectedMonth || DEFAULT_BUSINESS_MONTH);
const items = ref<DailyRecordDto[]>([]);
const loading = ref(false);
const errorText = ref<string | null>(null);
const operatingId = ref<string | null>(null);

// 驳回弹层状态
const rejectModalVisible = ref(false);
const rejectTarget = ref<DailyRecordDto | null>(null);
const rejectComment = ref('');
const rejectError = ref<string | null>(null);

onShow(() => {
  authStore.hydrateFromStorage();
  if (authStore.isAuthenticated) {
    void loadQueue();
  }
});

async function loadQueue(): Promise<void> {
  if (!authStore.accessToken) {
    return;
  }
  loading.value = true;
  errorText.value = null;
  try {
    const resp = await fetchDailyList(
      {
        month: mode.value === 'all' ? month.value : undefined,
        status: mode.value === 'pending' ? 'PENDING_REVIEW' : '',
        page: 1,
        pageSize: 31,
      },
      { accessToken: authStore.accessToken },
    );
    items.value = resp.items ?? [];
  } catch (err) {
    if (err instanceof ApiError && err.status === 401) {
      authStore.clearSession();
      items.value = [];
      errorText.value = '登录已过期，请重新登录';
      return;
    }
    errorText.value = formatApiError(err, '加载审核队列失败');
  } finally {
    loading.value = false;
  }
}

function switchMode(nextMode: 'pending' | 'all'): void {
  if (mode.value === nextMode) {
    return;
  }
  mode.value = nextMode;
  void loadQueue();
}

function handleMonthStep(delta: number): void {
  businessCtx.setMonth(shiftMonth(month.value, delta));
  void loadQueue();
}

function openDetail(id: string): void {
  uni.navigateTo({ url: `/pages/business/detail?id=${encodeURIComponent(id)}` });
}

function handleApprove(item: DailyRecordDto): void {
  if (!authStore.accessToken) {
    openLogin();
    return;
  }
  uni.showModal({
    title: '确认审核通过',
    content: `确定通过 ${item.businessDate} 的营业日报（总营收 ${formatMoney(item.calculated?.totalRevenue)}）吗？`,
    confirmText: '确认通过',
    confirmColor: '#16a34a',
    success: async (res) => {
      if (!res.confirm || !authStore.accessToken) {
        return;
      }
      operatingId.value = item.id;
      try {
        await approveDailyRecord(
          item.id,
          { version: item.version, comment: '店长审核通过' },
          { accessToken: authStore.accessToken },
        );
        uni.showToast({ title: '已审核通过', icon: 'success' });
        await loadQueue();
      } catch (err) {
        const msg = formatApiError(err, '审核通过失败');
        errorText.value = msg;
        uni.showModal({
          title: '审核被拒绝',
          content: msg,
          showCancel: false,
        });
      } finally {
        operatingId.value = null;
      }
    },
  });
}

function openRejectModal(item: DailyRecordDto): void {
  rejectTarget.value = item;
  rejectComment.value = '';
  rejectError.value = null;
  rejectModalVisible.value = true;
}

function closeRejectModal(): void {
  if (operatingId.value) {
    return;
  }
  rejectModalVisible.value = false;
  rejectTarget.value = null;
  rejectComment.value = '';
  rejectError.value = null;
}

async function confirmReject(): Promise<void> {
  const target = rejectTarget.value;
  if (!target || !authStore.accessToken) {
    return;
  }
  const trimmed = rejectComment.value.trim();
  if (!trimmed) {
    rejectError.value = '请输入驳回原因（必填）';
    return;
  }

  operatingId.value = target.id;
  rejectError.value = null;
  try {
    await rejectDailyRecord(
      target.id,
      { version: target.version, comment: trimmed },
      { accessToken: authStore.accessToken },
    );
    rejectModalVisible.value = false;
    rejectTarget.value = null;
    uni.showToast({ title: '已驳回该日报', icon: 'none' });
    await loadQueue();
  } catch (err) {
    const msg = formatApiError(err, '驳回失败');
    rejectError.value = msg;
    uni.showModal({
      title: '操作被拒绝',
      content: msg,
      showCancel: false,
    });
  } finally {
    operatingId.value = null;
  }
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

function isPending(item: DailyRecordDto): boolean {
  return item.status.toUpperCase() === 'PENDING_REVIEW';
}

function canActOnItem(item: DailyRecordDto): boolean {
  if (!isPending(item) || !authStore.canReviewDaily) {
    return false;
  }
  return !(item.submittedBy && authStore.user?.id && item.submittedBy === authStore.user.id);
}
</script>

<template>
  <view class="review-page">
    <view
      v-if="!authStore.isAuthenticated"
      class="guest-card"
    >
      <text class="guest-title">请先登录后进行审核</text>
      <text class="guest-desc">审核权限与禁止自审规则由 Rust 后端强制校验。</text>
      <button
        class="primary-btn"
        @tap="openLogin"
      >
        前往登录
      </button>
    </view>

    <view
      v-else-if="!authStore.canReviewDaily && !authStore.isReadOnlyAdmin"
      class="guest-card"
    >
      <text class="guest-title">当前角色无审核权限</text>
      <text class="guest-desc">仅门店经营管理员与店长可审核或驳回填报记录。</text>
    </view>

    <template v-else>
      <view
        v-if="authStore.isReadOnlyAdmin"
        class="error-banner"
        style="background-color: #fffbeb; border-color: #fde68a;"
      >
        <text
          class="error-text"
          style="color: #b45309;"
        >
          系统超级管理员仅限查看审核列表，不可执行通过或驳回操作。
        </text>
      </view>

      <!-- 顶部切换卡 -->
      <view class="top-card">
        <view class="seg-tabs">
          <view
            class="seg-tab"
            :class="{ active: mode === 'pending' }"
            @tap="switchMode('pending')"
          >
            <text
              class="seg-tab-text"
              :class="{ active: mode === 'pending' }"
            >
              待审核队列
            </text>
          </view>
          <view
            class="seg-tab"
            :class="{ active: mode === 'all' }"
            @tap="switchMode('all')"
          >
            <text
              class="seg-tab-text"
              :class="{ active: mode === 'all' }"
            >
              全部日报
            </text>
          </view>
        </view>

        <view
          v-if="mode === 'all'"
          class="month-row"
        >
          <view
            class="month-btn"
            @tap="handleMonthStep(-1)"
          >
            <text class="month-btn-text">‹</text>
          </view>
          <text class="month-label">{{ formatMonthLabel(month) }}</text>
          <view
            class="month-btn"
            @tap="handleMonthStep(1)"
          >
            <text class="month-btn-text">›</text>
          </view>
        </view>

        <view class="top-summary">
          <text class="summary-text">
            {{ mode === 'pending' ? '当前待审核' : '当前月份共' }} {{ items.length }} 条
          </text>
          <text
            class="refresh-link"
            @tap="loadQueue"
          >
            {{ loading ? '刷新中...' : '↻ 刷新' }}
          </text>
        </view>
      </view>

      <!-- 错误提示 -->
      <view
        v-if="errorText"
        class="error-banner"
      >
        <text class="error-text">{{ errorText }}</text>
      </view>

      <!-- 列表 -->
      <view
        v-if="loading && items.length === 0"
        class="empty-card"
      >
        <text class="empty-text">正在加载审核列表...</text>
      </view>

      <view
        v-else-if="items.length === 0"
        class="empty-card"
      >
        <text class="empty-title">{{ mode === 'pending' ? '暂无待审核日报' : '该月暂无日报' }}</text>
        <text class="empty-text">所有提交单据均已处理完成。</text>
      </view>

      <view
        v-else
        class="queue-list"
      >
        <view
          v-for="item in items"
          :key="item.id"
          class="queue-card"
        >
          <view
            class="card-body"
            @tap="openDetail(item.id)"
          >
            <view class="card-head">
              <view class="head-left">
                <text class="date-text">{{ item.businessDate }}</text>
                <text class="source-pill">{{ getSourceTypeLabel(item.sourceType) }}</text>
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

            <view class="kpi-grid">
              <view class="kpi-box highlight">
                <text class="kpi-label">营业总收入</text>
                <text class="kpi-val big">{{ formatMoney(item.calculated?.totalRevenue) }}</text>
              </view>
              <view class="kpi-box">
                <text class="kpi-label">现金应存</text>
                <text
                  class="kpi-val"
                  :class="{ negative: isNegativeDecimal(item.calculated?.cashShouldDeposit) }"
                >
                  {{ formatMoney(item.calculated?.cashShouldDeposit) }}
                </text>
              </view>
              <view class="kpi-box">
                <text class="kpi-label">网费总收入</text>
                <text class="kpi-val">{{ formatMoney(item.calculated?.netFeeTotal) }}</text>
              </view>
              <view class="kpi-box">
                <text class="kpi-label">商品总收入</text>
                <text class="kpi-val">{{ formatMoney(item.calculated?.goodsTotal) }}</text>
              </view>
            </view>

            <view
              v-if="hasNegativeAlert(item)"
              class="neg-alert"
            >
              <text class="neg-alert-text">
                ⚠ 异常/负值提醒：
                <text v-if="isNegativeDecimal(item.input?.netFeeCash)">
                  网费现金 {{ formatMoney(item.input?.netFeeCash) }}
                </text>
                <text v-if="isNegativeDecimal(item.calculated?.cashShouldDeposit)">
                  现金应存 {{ formatMoney(item.calculated?.cashShouldDeposit) }}
                </text>
              </text>
            </view>

            <view class="meta-line">
              <text class="meta-text">
                提交人：{{ item.submittedByName || item.createdByName || '未记录' }}
              </text>
              <text class="meta-text">{{ formatDateTime(item.submittedAt || item.updatedAt) }}</text>
            </view>

            <view
              v-if="item.remark"
              class="remark-box"
            >
              <text class="remark-text">备注：{{ item.remark }}</text>
            </view>
          </view>

          <!-- 操作按钮 -->
          <view class="card-actions">
            <view
              class="btn-link"
              @tap="openDetail(item.id)"
            >
              <text class="btn-link-text">详情</text>
            </view>
            <template v-if="canActOnItem(item)">
              <button
                class="op-btn reject"
                :disabled="operatingId === item.id"
                @tap.stop="openRejectModal(item)"
              >
                驳回
              </button>
              <button
                class="op-btn approve"
                :loading="operatingId === item.id"
                :disabled="operatingId === item.id"
                @tap.stop="handleApprove(item)"
              >
                通过
              </button>
            </template>
            <text
              v-else-if="isPending(item) && authStore.isReadOnlyAdmin"
              class="meta-text"
            >
              只读查看
            </text>
          </view>
        </view>
      </view>
    </template>

    <!-- 驳回原因弹层 -->
    <view
      v-if="rejectModalVisible"
      class="modal-mask"
      @tap="closeRejectModal"
    >
      <view
        class="modal-sheet"
        @tap.stop
      >
        <text class="modal-title">驳回营业日报</text>
        <text class="modal-sub">
          {{ rejectTarget?.businessDate }} · 总营收 {{ formatMoney(rejectTarget?.calculated?.totalRevenue) }}
        </text>
        <textarea
          v-model="rejectComment"
          class="modal-textarea"
          placeholder="请输入驳回原因（必填，将反馈给提交人）"
          :maxlength="300"
          :disabled="Boolean(operatingId)"
        />
        <text
          v-if="rejectError"
          class="modal-error"
        >
          {{ rejectError }}
        </text>
        <view class="modal-actions">
          <button
            class="modal-btn cancel"
            :disabled="Boolean(operatingId)"
            @tap="closeRejectModal"
          >
            取消
          </button>
          <button
            class="modal-btn confirm"
            :loading="Boolean(operatingId)"
            :disabled="Boolean(operatingId)"
            @tap="confirmReject"
          >
            确认驳回
          </button>
        </view>
      </view>
    </view>
  </view>
</template>

<style scoped>
.review-page {
  min-height: 100vh;
  padding: 20rpx 22rpx 60rpx;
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
  color: #64748b;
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

.top-card {
  padding: 20rpx;
  margin-bottom: 18rpx;
  background-color: #ffffff;
  border: 1rpx solid #e2e8f0;
  border-radius: 22rpx;
  box-shadow: 0 6rpx 18rpx rgba(15, 23, 42, 0.04);
}

.seg-tabs {
  display: flex;
  padding: 6rpx;
  background-color: #f1f5f9;
  border-radius: 16rpx;
}

.seg-tab {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  height: 68rpx;
  border-radius: 12rpx;
}

.seg-tab.active {
  background-color: #ffffff;
  box-shadow: 0 4rpx 10rpx rgba(15, 23, 42, 0.08);
}

.seg-tab-text {
  font-size: 25rpx;
  font-weight: 500;
  color: #64748b;
}

.seg-tab-text.active {
  font-weight: 700;
  color: #1677ff;
}

.month-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-top: 16rpx;
}

.month-btn {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 56rpx;
  height: 56rpx;
  background-color: #f1f5f9;
  border-radius: 14rpx;
}

.month-btn-text {
  font-size: 32rpx;
  color: #334155;
}

.month-label {
  font-size: 28rpx;
  font-weight: 700;
  color: #0f172a;
}

.top-summary {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-top: 16rpx;
  padding-top: 14rpx;
  border-top: 1rpx solid #f1f5f9;
}

.summary-text {
  font-size: 22rpx;
  color: #64748b;
}

.refresh-link {
  font-size: 22rpx;
  font-weight: 600;
  color: #1677ff;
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
  line-height: 1.45;
  color: #dc2626;
}

.queue-list {
  display: flex;
  flex-direction: column;
  gap: 18rpx;
}

.queue-card {
  overflow: hidden;
  background-color: #ffffff;
  border: 1rpx solid #e2e8f0;
  border-radius: 22rpx;
  box-shadow: 0 6rpx 18rpx rgba(15, 23, 42, 0.04);
}

.card-body {
  padding: 24rpx 24rpx 18rpx;
}

.card-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10rpx;
  margin-bottom: 16rpx;
}

.head-left {
  display: flex;
  align-items: center;
  gap: 10rpx;
}

.date-text {
  font-size: 30rpx;
  font-weight: 700;
  color: #0f172a;
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
}

.source-pill {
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

.kpi-grid {
  display: grid;
  grid-template-columns: repeat(2, 1fr);
  gap: 12rpx;
}

.kpi-box {
  padding: 14rpx 16rpx;
  background-color: #f8fafc;
  border-radius: 14rpx;
}

.kpi-box.highlight {
  background-color: #eff6ff;
}

.kpi-label {
  display: block;
  font-size: 20rpx;
  color: #64748b;
}

.kpi-val {
  display: block;
  margin-top: 4rpx;
  font-size: 26rpx;
  font-weight: 700;
  color: #0f172a;
}

.kpi-val.big {
  font-size: 30rpx;
  color: #0b3b66;
}

.kpi-val.negative {
  color: #dc2626;
}

.neg-alert {
  margin-top: 14rpx;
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

.meta-line {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10rpx;
  margin-top: 14rpx;
}

.meta-text {
  font-size: 21rpx;
  color: #64748b;
}

.remark-box {
  margin-top: 12rpx;
  padding: 12rpx 14rpx;
  background-color: #f8fafc;
  border-radius: 12rpx;
}

.remark-text {
  font-size: 22rpx;
  color: #475569;
  line-height: 1.45;
}

.card-actions {
  display: flex;
  align-items: center;
  gap: 14rpx;
  padding: 14rpx 24rpx 18rpx;
  border-top: 1rpx solid #f1f5f9;
  background-color: #fcfdff;
}

.btn-link {
  padding: 10rpx 16rpx;
  margin-right: auto;
}

.btn-link-text {
  font-size: 24rpx;
  font-weight: 600;
  color: #1677ff;
}

.op-btn {
  min-width: 144rpx;
  height: 68rpx;
  line-height: 68rpx;
  margin: 0;
  padding: 0 28rpx;
  font-size: 25rpx;
  font-weight: 600;
  border-radius: 14rpx;
}

.op-btn::after {
  border: none;
}

.op-btn.reject {
  color: #dc2626;
  background-color: #fef2f2;
  border: 1rpx solid #fecaca;
}

.op-btn.approve {
  color: #ffffff;
  background-color: #16a34a;
  border: none;
}

.modal-mask {
  position: fixed;
  top: 0;
  right: 0;
  bottom: 0;
  left: 0;
  z-index: 1000;
  display: flex;
  align-items: flex-end;
  justify-content: center;
  background-color: rgba(15, 23, 42, 0.45);
}

.modal-sheet {
  width: 100%;
  max-width: 480px;
  padding: 32rpx 28rpx calc(32rpx + env(safe-area-inset-bottom));
  background-color: #ffffff;
  border-top-left-radius: 28rpx;
  border-top-right-radius: 28rpx;
}

.modal-title {
  display: block;
  font-size: 32rpx;
  font-weight: 700;
  color: #0f172a;
}

.modal-sub {
  display: block;
  margin-top: 6rpx;
  font-size: 23rpx;
  color: #64748b;
}

.modal-textarea {
  width: 100%;
  height: 180rpx;
  padding: 18rpx;
  margin-top: 20rpx;
  font-size: 26rpx;
  line-height: 1.5;
  color: #0f172a;
  background-color: #f8fafc;
  border: 1rpx solid #cbd5e1;
  border-radius: 16rpx;
}

.modal-error {
  display: block;
  margin-top: 10rpx;
  font-size: 22rpx;
  color: #dc2626;
}

.modal-actions {
  display: flex;
  gap: 16rpx;
  margin-top: 24rpx;
}

.modal-btn {
  flex: 1;
  height: 80rpx;
  line-height: 80rpx;
  font-size: 26rpx;
  font-weight: 600;
  border-radius: 16rpx;
}

.modal-btn::after {
  border: none;
}

.modal-btn.cancel {
  color: #475569;
  background-color: #f1f5f9;
  border: none;
}

.modal-btn.confirm {
  color: #ffffff;
  background-color: #dc2626;
  border: none;
}
</style>
