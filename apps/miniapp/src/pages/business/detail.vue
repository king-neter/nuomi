<script setup lang="ts">
import { computed, ref } from 'vue';
import { onLoad, onShow } from '@dcloudio/uni-app';
import {
  approveDailyRecord,
  fetchDailyDetail,
  rejectDailyRecord,
  submitDailyRecord,
  withdrawDailyRecord,
  type DailyRecordDto,
} from '@/api/business';
import { PERMISSIONS } from '@/permissions/registry';
import { LOGIN_PAGE_PATH } from '@/router/pageRegistry';
import { useAuthStore } from '@/stores/auth';
import { useBusinessContextStore } from '@/stores/business';
import {
  RAW_INPUT_GROUPS,
  formatApiError,
  formatMoney,
  formatPercent,
  getReviewActionLabel,
  getSourceTypeLabel,
  getStatusMeta,
  isNegativeDecimal,
  type RawInputFormState,
} from '@/utils/business';
import { formatDateTime } from '@/utils/display';

const authStore = useAuthStore();
const businessCtx = useBusinessContextStore();

const recordId = ref<string>('');
const detail = ref<DailyRecordDto | null>(null);
const loading = ref(false);
const acting = ref(false);
const errorText = ref<string | null>(null);

// 驳回弹层
const rejectModalVisible = ref(false);
const rejectComment = ref('');
const rejectError = ref<string | null>(null);

const statusUpper = computed(() => (detail.value?.status ?? '').toUpperCase());
const statusMeta = computed(() => getStatusMeta(detail.value?.status));

const isOwner = computed(() =>
  Boolean(detail.value?.createdBy && authStore.user?.id && detail.value.createdBy === authStore.user.id),
);
const isSelfSubmitted = computed(() =>
  Boolean(detail.value?.submittedBy && authStore.user?.id && detail.value.submittedBy === authStore.user.id),
);
const canEdit = computed(
  () =>
    !authStore.isReadOnlyAdmin &&
    isOwner.value &&
    authStore.hasPermission(PERMISSIONS.BUSINESS_DAILY_UPDATE) &&
    (statusUpper.value === 'DRAFT' || statusUpper.value === 'REJECTED'),
);
const canSubmit = computed(
  () =>
    !authStore.isReadOnlyAdmin &&
    isOwner.value &&
    authStore.hasPermission(PERMISSIONS.BUSINESS_DAILY_SUBMIT) &&
    (statusUpper.value === 'DRAFT' || statusUpper.value === 'REJECTED'),
);
const canWithdraw = computed(
  () =>
    !authStore.isReadOnlyAdmin &&
    isOwner.value &&
    authStore.hasPermission(PERMISSIONS.BUSINESS_DAILY_WITHDRAW) &&
    statusUpper.value === 'PENDING_REVIEW',
);
const canReview = computed(() => {
  if (statusUpper.value !== 'PENDING_REVIEW' || authStore.isReadOnlyAdmin || isSelfSubmitted.value) {
    return false;
  }
  return authStore.canReviewDaily;
});

const coreKpis = computed(() => {
  const c = detail.value?.calculated;
  if (!c) {
    return [];
  }
  return [
    { key: 'totalRevenue', label: '营业总收入', value: formatMoney(c.totalRevenue), accent: '#0b3b66' },
    {
      key: 'cashShouldDeposit',
      label: '现金应存',
      value: formatMoney(c.cashShouldDeposit),
      accent: isNegativeDecimal(c.cashShouldDeposit) ? '#dc2626' : '#16a34a',
    },
    { key: 'netFeeTotal', label: '网费总收入', value: formatMoney(c.netFeeTotal), accent: '#1677ff' },
    { key: 'goodsTotal', label: '商品总收入', value: formatMoney(c.goodsTotal), accent: '#0891b2' },
    { key: 'occupancyRate', label: '上座率', value: formatPercent(c.occupancyRate), accent: '#7c3aed' },
    { key: 'revenuePerSeat', label: '机效（元/台）', value: formatMoney(c.revenuePerSeat), accent: '#d97706' },
    { key: 'avgSpendPerPerson', label: '客单价', value: formatMoney(c.avgSpendPerPerson), accent: '#0f766e' },
    { key: 'orderRate', label: '点单率', value: formatPercent(c.orderRate), accent: '#e11d48' },
    { key: 'avgDuration', label: '人均时长', value: `${c.avgDuration ?? '--'} 小时`, accent: '#334155' },
  ];
});

const derivedBreakdown = computed(() => {
  const c = detail.value?.calculated;
  if (!c) {
    return [];
  }
  return [
    { label: '网费线下收入', value: formatMoney(c.netFeeOffline) },
    { label: '线上团购总额', value: formatMoney(c.onlineGroupTotal) },
    { label: '普通商品总额', value: formatMoney(c.normalGoodsTotal) },
    { label: '网费总额（含优惠/赠送）', value: formatMoney(c.netFeeGrandTotal) },
    {
      label: '单机用电 / 小时',
      value: c.electricityPerSeatHour !== null ? `${c.electricityPerSeatHour} 度` : '未录入',
    },
  ];
});

onLoad((options) => {
  const opts = options as Record<string, string | undefined> | undefined;
  recordId.value = opts?.id ? String(opts.id) : '';
});

onShow(() => {
  authStore.hydrateFromStorage();
  if (authStore.isAuthenticated && recordId.value) {
    void loadDetail();
  }
});

async function loadDetail(): Promise<void> {
  if (!authStore.accessToken || !recordId.value) {
    return;
  }
  loading.value = true;
  errorText.value = null;
  try {
    detail.value = await fetchDailyDetail(recordId.value, {
      accessToken: authStore.accessToken,
    });
  } catch (err) {
    errorText.value = formatApiError(err, '获取日报详情失败');
  } finally {
    loading.value = false;
  }
}

function getRawDisplayValue(key: keyof RawInputFormState, kind: string, unit?: string): string {
  const input = detail.value?.input;
  if (!input) {
    return '--';
  }
  const value = input[key];
  if (value === null || value === undefined || value === '') {
    return '未填写';
  }
  if (kind === 'money') {
    return formatMoney(String(value));
  }
  if (kind === 'duration' || kind === 'electricity') {
    return `${String(value)} ${unit ?? ''}`.trim();
  }
  return `${String(value)} ${unit ?? ''}`.trim();
}

function isRawNegative(key: keyof RawInputFormState): boolean {
  const value = detail.value?.input?.[key];
  return isNegativeDecimal(value);
}

function handleEdit(): void {
  if (!detail.value) {
    return;
  }
  businessCtx.requestEditDaily(detail.value.id);
  uni.navigateTo({ url: '/pages/business/edit' });
}

function handleSubmit(): void {
  if (!detail.value || !authStore.accessToken) {
    return;
  }
  uni.showModal({
    title: '提交审核',
    content: `确认将 ${detail.value.businessDate} 的日报提交给店长审核吗？`,
    confirmText: '提交审核',
    success: async (res) => {
      if (!res.confirm || !detail.value || !authStore.accessToken) {
        return;
      }
      acting.value = true;
      try {
        detail.value = await submitDailyRecord(
          detail.value.id,
          { version: detail.value.version, comment: '提交审核' },
          { accessToken: authStore.accessToken },
        );
        uni.showToast({ title: '已提交审核', icon: 'success' });
      } catch (err) {
        const msg = formatApiError(err, '提交审核失败');
        errorText.value = msg;
        uni.showModal({ title: '提交失败', content: msg, showCancel: false });
      } finally {
        acting.value = false;
      }
    },
  });
}

function handleWithdraw(): void {
  if (!detail.value || !authStore.accessToken) {
    return;
  }
  uni.showModal({
    title: '撤回申请',
    content: '撤回后日报将回到草稿状态，可重新编辑后再次提交。',
    confirmText: '确认撤回',
    success: async (res) => {
      if (!res.confirm || !detail.value || !authStore.accessToken) {
        return;
      }
      acting.value = true;
      try {
        detail.value = await withdrawDailyRecord(
          detail.value.id,
          { version: detail.value.version, comment: '撤回修改' },
          { accessToken: authStore.accessToken },
        );
        uni.showToast({ title: '已撤回为草稿', icon: 'none' });
      } catch (err) {
        const msg = formatApiError(err, '撤回失败');
        errorText.value = msg;
        uni.showModal({ title: '撤回失败', content: msg, showCancel: false });
      } finally {
        acting.value = false;
      }
    },
  });
}

function handleApprove(): void {
  if (!detail.value || !authStore.accessToken) {
    return;
  }
  uni.showModal({
    title: '审核通过',
    content: `确定通过 ${detail.value.businessDate} 的营业日报吗？`,
    confirmText: '确认通过',
    confirmColor: '#16a34a',
    success: async (res) => {
      if (!res.confirm || !detail.value || !authStore.accessToken) {
        return;
      }
      acting.value = true;
      try {
        detail.value = await approveDailyRecord(
          detail.value.id,
          { version: detail.value.version, comment: '审核通过' },
          { accessToken: authStore.accessToken },
        );
        uni.showToast({ title: '审核已通过', icon: 'success' });
      } catch (err) {
        const msg = formatApiError(err, '审核通过失败');
        errorText.value = msg;
        uni.showModal({ title: '审核被拒绝', content: msg, showCancel: false });
      } finally {
        acting.value = false;
      }
    },
  });
}

function openRejectModal(): void {
  rejectComment.value = '';
  rejectError.value = null;
  rejectModalVisible.value = true;
}

function closeRejectModal(): void {
  if (acting.value) {
    return;
  }
  rejectModalVisible.value = false;
}

async function confirmReject(): Promise<void> {
  if (!detail.value || !authStore.accessToken) {
    return;
  }
  const trimmed = rejectComment.value.trim();
  if (!trimmed) {
    rejectError.value = '请输入驳回原因（必填）';
    return;
  }
  acting.value = true;
  rejectError.value = null;
  try {
    detail.value = await rejectDailyRecord(
      detail.value.id,
      { version: detail.value.version, comment: trimmed },
      { accessToken: authStore.accessToken },
    );
    rejectModalVisible.value = false;
    uni.showToast({ title: '已驳回日报', icon: 'none' });
  } catch (err) {
    const msg = formatApiError(err, '驳回失败');
    rejectError.value = msg;
    uni.showModal({ title: '操作被拒绝', content: msg, showCancel: false });
  } finally {
    acting.value = false;
  }
}

function openLogin(): void {
  uni.navigateTo({ url: LOGIN_PAGE_PATH });
}
</script>

<template>
  <view class="detail-page">
    <view
      v-if="!authStore.isAuthenticated"
      class="state-card"
    >
      <text class="state-title">请先登录后查看详情</text>
      <button
        class="primary-btn"
        @tap="openLogin"
      >
        前往登录
      </button>
    </view>

    <view
      v-else-if="!recordId"
      class="state-card"
    >
      <text class="state-title">缺少日报 ID 参数</text>
      <text class="state-desc">请从「记录」「审核」或「报表」列表中点击具体日报进入详情页。</text>
    </view>

    <view
      v-else-if="loading && !detail"
      class="state-card"
    >
      <text class="state-desc">正在加载日报详情...</text>
    </view>

    <template v-else-if="detail">
      <!-- 顶部摘要英雄卡 -->
      <view class="hero-card">
        <view class="hero-top">
          <view class="hero-date-wrap">
            <text class="hero-date">{{ detail.businessDate }}</text>
            <text class="hero-store">
              {{ detail.storeName || '-' }} · {{ detail.seatCount ?? 0 }}台
            </text>
          </view>
          <text
            class="status-badge"
            :style="{
              color: statusMeta.color,
              backgroundColor: statusMeta.bg,
              borderColor: statusMeta.border,
            }"
          >
            {{ statusMeta.label }}
          </text>
        </view>

        <view class="hero-revenue">
          <text class="hero-rev-label">营业总收入（后端 Decimal 计算）</text>
          <text class="hero-rev-value">{{ formatMoney(detail.calculated?.totalRevenue) }}</text>
        </view>

        <view class="hero-meta-row">
          <text class="hero-meta-text">{{ getSourceTypeLabel(detail.sourceType) }}</text>
          <text class="hero-meta-dot">·</text>
          <text class="hero-meta-text">上机 {{ detail.input?.onlineCount ?? 0 }} 人次</text>
        </view>
      </view>

      <!-- 超级管理员只读提示 -->
      <view
        v-if="authStore.isReadOnlyAdmin"
        class="neg-banner"
      >
        <text class="neg-banner-text">系统超级管理员仅限查看数据，禁止修改、提交、撤回或审核操作。</text>
      </view>

      <!-- 错误提示 -->
      <view
        v-if="errorText"
        class="error-banner"
      >
        <text class="error-text">{{ errorText }}</text>
      </view>

      <!-- 负值提示 -->
      <view
        v-if="isNegativeDecimal(detail.input?.netFeeCash) || isNegativeDecimal(detail.calculated?.cashShouldDeposit)"
        class="neg-banner"
      >
        <text class="neg-banner-text">
          ⚠ 负值提醒：
          <text v-if="isNegativeDecimal(detail.input?.netFeeCash)">
            网费收入现金 {{ formatMoney(detail.input?.netFeeCash) }}
          </text>
          <text v-if="isNegativeDecimal(detail.calculated?.cashShouldDeposit)">
            现金应存 {{ formatMoney(detail.calculated?.cashShouldDeposit) }}
          </text>
          （按用户输入原样保存与计算）
        </text>
      </view>

      <!-- 核心计算指标 9 宫格 -->
      <view class="card">
        <text class="card-title">核心经营指标</text>
        <view class="kpi-grid">
          <view
            v-for="kpi in coreKpis"
            :key="kpi.key"
            class="kpi-cell"
          >
            <text
              class="kpi-value"
              :style="{ color: kpi.accent }"
            >
              {{ kpi.value }}
            </text>
            <text class="kpi-label">{{ kpi.label }}</text>
          </view>
        </view>

        <view class="derived-list">
          <view
            v-for="row in derivedBreakdown"
            :key="row.label"
            class="kv-row"
          >
            <text class="kv-label">{{ row.label }}</text>
            <text class="kv-value">{{ row.value }}</text>
          </view>
        </view>
      </view>

      <!-- 备注 -->
      <view
        v-if="detail.remark"
        class="card"
      >
        <text class="card-title">备注说明</text>
        <text class="remark-text">{{ detail.remark }}</text>
      </view>

      <!-- 原始输入明细（按 4 组完整展示） -->
      <view
        v-for="group in RAW_INPUT_GROUPS"
        :key="group.id"
        class="card"
      >
        <view class="group-title-row">
          <view
            class="group-dot"
            :style="{ backgroundColor: group.accent }"
          />
          <text class="card-title inline">{{ group.title }}</text>
        </view>
        <view
          v-for="field in group.fields"
          :key="field.key"
          class="kv-row"
        >
          <text class="kv-label">{{ field.label }}</text>
          <text
            class="kv-value"
            :class="{ negative: isRawNegative(field.key) }"
          >
            {{ getRawDisplayValue(field.key, field.kind, field.unit) }}
          </text>
        </view>
      </view>

      <!-- 审核历史 -->
      <view class="card">
        <text class="card-title">流转与审核历史</text>
        <view
          v-if="!detail.reviews || detail.reviews.length === 0"
          class="empty-history"
        >
          <text class="empty-history-text">暂无审核流转记录</text>
        </view>
        <view
          v-else
          class="timeline"
        >
          <view
            v-for="rev in detail.reviews"
            :key="rev.id"
            class="timeline-item"
          >
            <view class="timeline-dot" />
            <view class="timeline-content">
              <view class="tl-head">
                <text class="tl-action">{{ getReviewActionLabel(rev.action) }}</text>
                <text class="tl-time">{{ formatDateTime(rev.createdAt) }}</text>
              </view>
              <text class="tl-actor">
                操作人：{{ rev.reviewerName || rev.reviewerId || '系统' }}
                <text v-if="rev.fromStatus && rev.toStatus">
                  （{{ getStatusMeta(rev.fromStatus).label }} → {{ getStatusMeta(rev.toStatus).label }}）
                </text>
              </text>
              <text
                v-if="rev.reviewComment || rev.comment"
                class="tl-comment"
              >
                {{ rev.reviewComment || rev.comment }}
              </text>
            </view>
          </view>
        </view>
      </view>

      <!-- 底部操作栏 -->
      <view
        v-if="canEdit || canSubmit || canWithdraw || canReview"
        class="bottom-actions"
      >
        <button
          v-if="canEdit"
          class="act-btn secondary"
          :disabled="acting"
          @tap="handleEdit"
        >
          编辑
        </button>
        <button
          v-if="canSubmit"
          class="act-btn primary"
          :loading="acting"
          :disabled="acting"
          @tap="handleSubmit"
        >
          提交审核
        </button>
        <button
          v-if="canWithdraw"
          class="act-btn warn"
          :loading="acting"
          :disabled="acting"
          @tap="handleWithdraw"
        >
          撤回修改
        </button>
        <button
          v-if="canReview"
          class="act-btn reject"
          :disabled="acting"
          @tap="openRejectModal"
        >
          驳回
        </button>
        <button
          v-if="canReview"
          class="act-btn approve"
          :loading="acting"
          :disabled="acting"
          @tap="handleApprove"
        >
          通过
        </button>
      </view>
    </template>

    <view
      v-else-if="errorText"
      class="state-card"
    >
      <text class="state-title">加载失败</text>
      <text class="state-desc">{{ errorText }}</text>
      <button
        class="primary-btn"
        @tap="loadDetail"
      >
        重试
      </button>
    </view>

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
          {{ detail?.businessDate }} · 总营收 {{ formatMoney(detail?.calculated?.totalRevenue) }}
        </text>
        <textarea
          v-model="rejectComment"
          class="modal-textarea"
          placeholder="请输入驳回原因（必填）"
          :maxlength="300"
          :disabled="acting"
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
            :disabled="acting"
            @tap="closeRejectModal"
          >
            取消
          </button>
          <button
            class="modal-btn confirm"
            :loading="acting"
            :disabled="acting"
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
.detail-page {
  min-height: 100vh;
  padding: 20rpx 22rpx calc(170rpx + env(safe-area-inset-bottom));
  background-color: #f3f6fb;
}

.state-card {
  margin-top: 40rpx;
  padding: 48rpx 32rpx;
  text-align: center;
  background-color: #ffffff;
  border: 1rpx solid #e2e8f0;
  border-radius: 24rpx;
}

.state-title {
  display: block;
  font-size: 30rpx;
  font-weight: 700;
  color: #0f172a;
}

.state-desc {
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

.hero-card {
  padding: 28rpx 26rpx;
  margin-bottom: 18rpx;
  background: linear-gradient(135deg, #1677ff 0%, #3b8eff 55%, #69b1ff 100%);
  border-radius: 26rpx;
  box-shadow: 0 14rpx 34rpx rgba(22, 82, 168, 0.22);
}

.hero-top {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12rpx;
}

.hero-date {
  display: block;
  font-size: 36rpx;
  font-weight: 800;
  color: #ffffff;
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
}

.hero-store {
  display: block;
  margin-top: 6rpx;
  font-size: 22rpx;
  color: rgba(239, 246, 255, 0.85);
}

.status-badge {
  padding: 6rpx 16rpx;
  font-size: 21rpx;
  font-weight: 600;
  border: 1rpx solid transparent;
  border-radius: 999rpx;
}

.hero-revenue {
  margin-top: 24rpx;
}

.hero-rev-label {
  display: block;
  font-size: 22rpx;
  color: rgba(239, 246, 255, 0.85);
}

.hero-rev-value {
  display: block;
  margin-top: 6rpx;
  font-size: 52rpx;
  font-weight: 800;
  color: #ffffff;
  line-height: 1.15;
}

.hero-meta-row {
  display: flex;
  align-items: center;
  gap: 10rpx;
  margin-top: 18rpx;
  padding-top: 16rpx;
  border-top: 1rpx solid rgba(255, 255, 255, 0.16);
}

.hero-meta-text,
.hero-meta-dot {
  font-size: 22rpx;
  color: rgba(239, 246, 255, 0.88);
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

.neg-banner {
  padding: 14rpx 18rpx;
  margin-bottom: 16rpx;
  background-color: #fef2f2;
  border: 1rpx solid #fecaca;
  border-radius: 16rpx;
}

.neg-banner-text {
  font-size: 22rpx;
  font-weight: 600;
  color: #dc2626;
  line-height: 1.45;
}

.card {
  padding: 24rpx;
  margin-bottom: 18rpx;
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

.card-title.inline {
  margin-bottom: 0;
}

.group-title-row {
  display: flex;
  align-items: center;
  gap: 10rpx;
  margin-bottom: 12rpx;
  padding-bottom: 12rpx;
  border-bottom: 1rpx solid #f1f5f9;
}

.group-dot {
  width: 10rpx;
  height: 28rpx;
  border-radius: 999rpx;
}

.kpi-grid {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 12rpx;
  margin-bottom: 16rpx;
}

.kpi-cell {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 16rpx 8rpx;
  background-color: #f8fafc;
  border: 1rpx solid #f1f5f9;
  border-radius: 14rpx;
}

.kpi-value {
  font-size: 25rpx;
  font-weight: 800;
  text-align: center;
  line-height: 1.2;
}

.kpi-label {
  margin-top: 6rpx;
  font-size: 20rpx;
  color: #64748b;
  text-align: center;
}

.derived-list {
  padding-top: 10rpx;
  border-top: 1rpx dashed #e2e8f0;
}

.kv-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16rpx;
  padding: 14rpx 0;
  border-bottom: 1rpx solid #f8fafc;
}

.kv-row:last-child {
  border-bottom: none;
  padding-bottom: 4rpx;
}

.kv-label {
  font-size: 24rpx;
  color: #64748b;
}

.kv-value {
  font-size: 25rpx;
  font-weight: 600;
  color: #0f172a;
  text-align: right;
}

.kv-value.negative {
  color: #dc2626;
}

.remark-text {
  font-size: 25rpx;
  line-height: 1.55;
  color: #334155;
}

.empty-history {
  padding: 24rpx 0;
  text-align: center;
}

.empty-history-text {
  font-size: 23rpx;
  color: #94a3b8;
}

.timeline {
  display: flex;
  flex-direction: column;
  gap: 18rpx;
}

.timeline-item {
  display: flex;
  gap: 14rpx;
}

.timeline-dot {
  flex-shrink: 0;
  width: 14rpx;
  height: 14rpx;
  margin-top: 10rpx;
  background-color: #1677ff;
  border-radius: 999rpx;
}

.timeline-content {
  flex: 1;
  min-width: 0;
  padding-bottom: 16rpx;
  border-bottom: 1rpx solid #f1f5f9;
}

.timeline-item:last-child .timeline-content {
  border-bottom: none;
  padding-bottom: 0;
}

.tl-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10rpx;
}

.tl-action {
  font-size: 25rpx;
  font-weight: 700;
  color: #0f172a;
}

.tl-time {
  font-size: 20rpx;
  color: #94a3b8;
}

.tl-actor {
  display: block;
  margin-top: 4rpx;
  font-size: 22rpx;
  color: #64748b;
}

.tl-comment {
  display: block;
  margin-top: 8rpx;
  padding: 10rpx 14rpx;
  font-size: 23rpx;
  color: #334155;
  background-color: #f8fafc;
  border-radius: 10rpx;
}

.bottom-actions {
  position: fixed;
  right: 0;
  bottom: 0;
  left: 0;
  z-index: 90;
  display: flex;
  gap: 12rpx;
  padding: 16rpx 24rpx calc(20rpx + env(safe-area-inset-bottom));
  background-color: rgba(255, 255, 255, 0.96);
  backdrop-filter: blur(12px);
  border-top: 1rpx solid #e2e8f0;
}

/* #ifdef H5 */
.bottom-actions {
  max-width: 480px;
  margin: 0 auto;
}
/* #endif */

.act-btn {
  flex: 1;
  height: 80rpx;
  line-height: 80rpx;
  margin: 0;
  font-size: 26rpx;
  font-weight: 600;
  border-radius: 16rpx;
}

.act-btn::after {
  border: none;
}

.act-btn.secondary {
  color: #1d4ed8;
  background-color: #eff6ff;
  border: 1rpx solid #bfdbfe;
}

.act-btn.primary {
  color: #ffffff;
  background: linear-gradient(135deg, #1677ff 0%, #2563eb 100%);
  border: none;
}

.act-btn.warn {
  color: #b45309;
  background-color: #fffbeb;
  border: 1rpx solid #fde68a;
}

.act-btn.reject {
  color: #dc2626;
  background-color: #fef2f2;
  border: 1rpx solid #fecaca;
}

.act-btn.approve {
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
