<script setup lang="ts">
import { computed, ref } from 'vue';
import { onLoad, onShow } from '@dcloudio/uni-app';
import {
  createDailyRecord,
  fetchDailyDetail,
  fetchStores,
  submitDailyRecord,
  updateDailyRecord,
  type StoreDto,
} from '@/api/business';
import { LOGIN_PAGE_PATH } from '@/router/pageRegistry';
import { useAuthStore } from '@/stores/auth';
import { useBusinessContextStore } from '@/stores/business';
import {
  RAW_INPUT_GROUPS,
  buildRawInputPayload,
  createEmptyRawInputForm,
  formatApiError,
  formatMoney,
  getStatusMeta,
  getTodayDate,
  isNegativeDecimal,
  rawInputDtoToForm,
  type RawInputFormState,
} from '@/utils/business';

const authStore = useAuthStore();
const businessCtx = useBusinessContextStore();

const stores = ref<StoreDto[]>([]);
const selectedStoreIndex = ref(0);
const businessDate = ref(getTodayDate());
const remark = ref('');
const form = ref<RawInputFormState>(createEmptyRawInputForm());

const editingId = ref<string | null>(null);
const editingVersion = ref<number>(1);
const editingStatus = ref<string | null>(null);
const routeQueryId = ref<string | null>(null);
const routeQueryDate = ref<string | null>(null);

const loading = ref(false);
const saving = ref(false);
const savingMode = ref<'draft' | 'submit' | null>(null);
const errorText = ref<string | null>(null);

const isEditMode = computed(() => Boolean(editingId.value));
const currentStore = computed(() => stores.value[selectedStoreIndex.value] ?? null);
const storeNames = computed(() => stores.value.map((s) => `${s.storeName}（${s.seatCount}台）`));
const editingStatusMeta = computed(() => getStatusMeta(editingStatus.value));
const cashIsNegative = computed(() => isNegativeDecimal(form.value.netFeeCash));

const editingUserId = ref<string | null>(null);
const isEditingOwnRecord = computed(() => {
  if (!isEditMode.value) {
    return true;
  }
  return Boolean(editingUserId.value && authStore.user?.id && editingUserId.value === authStore.user.id);
});
const canSubmitForm = computed(() => {
  if (authStore.isReadOnlyAdmin) {
    return false;
  }
  if (isEditMode.value) {
    return authStore.canUpdateDaily && isEditingOwnRecord.value && canEditCurrent.value;
  }
  return authStore.canCreateDaily;
});
const canEditCurrent = computed(() => {
  if (!editingStatus.value) {
    return true;
  }
  const upper = editingStatus.value.toUpperCase();
  return upper === 'DRAFT' || upper === 'REJECTED';
});

function parsePreviewNumber(raw: string): number {
  const n = Number(String(raw ?? '').trim());
  return Number.isFinite(n) ? n : 0;
}

const previewTotals = computed(() => {
  const f = form.value;
  const netFeeOffline = parsePreviewNumber(f.netFeeThirdParty) + parsePreviewNumber(f.netFeeCash);
  const onlineGroupTotal = parsePreviewNumber(f.meituanAmount) + parsePreviewNumber(f.douyinAmount);
  const netFeeTotal = netFeeOffline + onlineGroupTotal;

  const normalGoodsTotal =
    parsePreviewNumber(f.noodleSausageTissue) +
    parsePreviewNumber(f.snacks) +
    parsePreviewNumber(f.fridgeDrinks) +
    parsePreviewNumber(f.homemadeGoods) +
    parsePreviewNumber(f.friedRiceBowls) +
    parsePreviewNumber(f.iceCream) +
    parsePreviewNumber(f.errandCigaretteBetelnut) +
    parsePreviewNumber(f.waterBarTea) +
    parsePreviewNumber(f.goodsPrize) +
    parsePreviewNumber(f.goodsVoucherDeduction);
  const goodsTotal = normalGoodsTotal + parsePreviewNumber(f.customPeripherals);

  const totalRevenue = netFeeTotal + goodsTotal;
  const cashShouldDeposit = totalRevenue - onlineGroupTotal - parsePreviewNumber(f.thirdPartyTotal);
  const reconcileSum =
    parsePreviewNumber(f.thirdPartyTotal) +
    parsePreviewNumber(f.bossReward) +
    parsePreviewNumber(f.rechargeGift);

  return {
    netFeeTotal,
    goodsTotal,
    totalRevenue,
    cashShouldDeposit,
    reconcileSum,
  };
});

function formatPreviewMoney(value: number): string {
  return formatMoney(value.toFixed(2));
}

function getGroupSummary(groupId: string): string | null {
  const p = previewTotals.value;
  if (groupId === 'netFee') {
    return `小计 ${formatPreviewMoney(p.netFeeTotal)}`;
  }
  if (groupId === 'goods') {
    return `小计 ${formatPreviewMoney(p.goodsTotal)}`;
  }
  if (groupId === 'reconcile') {
    return `应存 ${formatPreviewMoney(p.cashShouldDeposit)}`;
  }
  return null;
}

function getShortLabel(label: string): string {
  return label.replace('（选填）', '');
}

function handleFieldFocus(key: keyof RawInputFormState): void {
  const current = String(form.value[key] ?? '').trim();
  if (current === '0' || current === '0.00' || current === '0.0') {
    form.value[key] = '';
  }
}

function handleFieldBlur(key: keyof RawInputFormState, kind: string): void {
  const current = String(form.value[key] ?? '').trim();
  if (!current) {
    if (kind === 'electricity') {
      form.value[key] = '';
    } else if (kind === 'int') {
      form.value[key] = '0';
    } else {
      form.value[key] = '0.00';
    }
  }
}

onLoad((options) => {
  const opts = options as Record<string, string | undefined> | undefined;
  routeQueryId.value = opts?.id ? String(opts.id) : null;
  routeQueryDate.value = opts?.date ? String(opts.date) : null;
});

onShow(() => {
  authStore.hydrateFromStorage();
  if (!authStore.isAuthenticated) {
    return;
  }
  void initPage();
});

async function initPage(): Promise<void> {
  const pending = businessCtx.consumeEditRequest();
  const targetId = pending.id ?? routeQueryId.value;
  const targetDate = pending.businessDate ?? routeQueryDate.value;
  routeQueryId.value = null;
  routeQueryDate.value = null;

  await loadStores();

  if (targetId) {
    await loadEditingRecord(targetId);
  } else if (!isEditMode.value) {
    // 小程序默认且仅允许填报当日
    businessDate.value = getTodayDate();
    void targetDate;
  }
}

async function loadStores(): Promise<void> {
  if (!authStore.accessToken) {
    return;
  }
  try {
    const resp = await fetchStores({ accessToken: authStore.accessToken });
    stores.value = resp.items ?? [];
    if (stores.value.length > 0 && selectedStoreIndex.value >= stores.value.length) {
      selectedStoreIndex.value = 0;
    }
    if (authStore.user?.storeId) {
      const idx = stores.value.findIndex((s) => s.id === authStore.user?.storeId);
      if (idx >= 0) {
        selectedStoreIndex.value = idx;
      }
    }
  } catch (err) {
    errorText.value = formatApiError(err, '获取门店列表失败');
  }
}

async function loadEditingRecord(id: string): Promise<void> {
  if (!authStore.accessToken) {
    return;
  }
  loading.value = true;
  errorText.value = null;
  try {
    const detail = await fetchDailyDetail(id, { accessToken: authStore.accessToken });
    editingId.value = detail.id;
    editingVersion.value = detail.version;
    editingStatus.value = detail.status;
    editingUserId.value = detail.createdBy ?? null;
    businessDate.value = detail.businessDate;
    remark.value = detail.remark ?? '';
    form.value = rawInputDtoToForm(detail.input);
    const storeIdx = stores.value.findIndex((s) => s.id === detail.storeId);
    if (storeIdx >= 0) {
      selectedStoreIndex.value = storeIdx;
    }
  } catch (err) {
    errorText.value = formatApiError(err, '加载日报详情失败');
  } finally {
    loading.value = false;
  }
}

function handleStoreChange(e: { detail: { value: string | number } }): void {
  selectedStoreIndex.value = Number(e.detail.value) || 0;
}

function handleResetNew(): void {
  editingId.value = null;
  editingVersion.value = 1;
  editingStatus.value = null;
  editingUserId.value = null;
  businessDate.value = getTodayDate();
  remark.value = '';
  form.value = createEmptyRawInputForm();
  errorText.value = null;
}

function getInputType(kind: string, allowNegative?: boolean): string {
  if (kind === 'int') {
    return 'number';
  }
  if (allowNegative) {
    // 部分机型 digit 键盘不含负号，使用 text 保证可输入 -59.00
    return 'text';
  }
  return 'digit';
}

async function handleSave(submitAfterSave: boolean): Promise<void> {
  if (!authStore.isAuthenticated || !authStore.accessToken) {
    openLogin();
    return;
  }
  if (!currentStore.value) {
    errorText.value = '请先选择门店';
    uni.showToast({ title: '请先选择门店', icon: 'none' });
    return;
  }
  if (!isEditMode.value && businessDate.value !== getTodayDate()) {
    businessDate.value = getTodayDate();
  }
  if (!/^\d{4}-\d{2}-\d{2}$/.test(businessDate.value)) {
    errorText.value = '请选择正确的营业日期（YYYY-MM-DD）';
    uni.showToast({ title: '请选择营业日期', icon: 'none' });
    return;
  }

  const parsed = buildRawInputPayload(form.value);
  if (!parsed.ok) {
    errorText.value = parsed.error;
    uni.showToast({ title: parsed.error, icon: 'none', duration: 2800 });
    return;
  }

  saving.value = true;
  savingMode.value = submitAfterSave ? 'submit' : 'draft';
  errorText.value = null;

  try {
    const tokenOpts = { accessToken: authStore.accessToken };
    const saved = editingId.value
      ? await updateDailyRecord(
          editingId.value,
          {
            version: editingVersion.value,
            remark: remark.value.trim() || null,
            input: parsed.input,
          },
          tokenOpts,
        )
      : await createDailyRecord(
          {
            storeId: currentStore.value.id,
            businessDate: businessDate.value,
            sourceType: 'MINI_PROGRAM',
            remark: remark.value.trim() || null,
            input: parsed.input,
          },
          tokenOpts,
        );

    let finalRecord = saved;
    if (submitAfterSave) {
      finalRecord = await submitDailyRecord(
        saved.id,
        { version: saved.version, comment: remark.value.trim() || '小程序提交审核' },
        tokenOpts,
      );
    }

    editingId.value = null;
    editingStatus.value = null;
    editingVersion.value = 1;
    businessCtx.setMonth(finalRecord.businessDate.slice(0, 7));

    uni.showToast({
      title: submitAfterSave ? '已保存并提交审核' : '草稿已保存',
      icon: 'success',
    });

    uni.navigateTo({
      url: `/pages/business/detail?id=${encodeURIComponent(finalRecord.id)}`,
    });
  } catch (err) {
    const msg = formatApiError(err, submitAfterSave ? '保存并提交失败' : '保存草稿失败');
    errorText.value = msg;
    uni.showModal({
      title: submitAfterSave ? '提交失败' : '保存失败',
      content: msg,
      showCancel: false,
    });
  } finally {
    saving.value = false;
    savingMode.value = null;
  }
}

function openLogin(): void {
  uni.navigateTo({ url: LOGIN_PAGE_PATH });
}
</script>

<template>
  <view class="edit-page">
    <!-- 未登录引导 -->
    <view
      v-if="!authStore.isAuthenticated"
      class="guest-card"
    >
      <text class="guest-title">请先登录后录入日报</text>
      <text class="guest-desc">登录后即可快速填报每日经营数据并提交审核。</text>
      <button
        class="primary-btn"
        @tap="openLogin"
      >
        前往登录
      </button>
    </view>

    <template v-else-if="!isEditMode && !authStore.canCreateDaily && !authStore.isReadOnlyAdmin">
      <view class="guest-card">
        <text class="guest-title">当前角色无录入权限</text>
        <text class="guest-desc">仅员工与门店经营管理员可录入或修改日报数据。</text>
      </view>
    </template>

    <template v-else>
      <view
        v-if="authStore.isReadOnlyAdmin"
        class="warn-banner"
      >
        <text class="warn-text">系统超级管理员仅限查看界面，禁止新增或改动任何业务数据。</text>
      </view>
      <view
        v-else-if="isEditMode && !isEditingOwnRecord"
        class="warn-banner"
      >
        <text class="warn-text">仅可修改本人录入的日报数据。</text>
      </view>

      <!-- 顶部单行：门店 + 日期 -->
      <view class="top-meta-bar">
        <picker
          class="meta-picker-wrap store-col"
          mode="selector"
          :range="storeNames"
          :value="selectedStoreIndex"
          :disabled="isEditMode || storeNames.length === 0"
          @change="handleStoreChange"
        >
          <view
            class="meta-pill"
            :class="{ disabled: isEditMode }"
          >
            <text class="meta-pill-label">门店</text>
            <text class="meta-pill-val">
              {{ currentStore ? currentStore.storeName : '加载中...' }}
            </text>
            <text
              v-if="!isEditMode"
              class="meta-pill-arrow"
            >
              ▾
            </text>
          </view>
        </picker>

        <view class="meta-picker-wrap date-col">
          <view class="meta-pill disabled">
            <text class="meta-pill-label">{{ isEditMode ? '日期' : '今日' }}</text>
            <text class="meta-pill-val mono">{{ businessDate }}</text>
          </view>
        </view>
      </view>

      <view
        v-if="!isEditMode"
        class="today-only-tip"
      >
        <text class="today-only-text">小程序仅支持填报当日数据，历史日期补填请在管理平台操作</text>
      </view>

      <!-- 编辑态条 -->
      <view
        v-if="isEditMode"
        class="edit-state-bar"
      >
        <text
          class="status-badge"
          :style="{
            color: editingStatusMeta.color,
            backgroundColor: editingStatusMeta.bg,
            borderColor: editingStatusMeta.border,
          }"
        >
          {{ editingStatusMeta.label }}
        </text>
        <view
          class="new-chip"
          @tap="handleResetNew"
        >
          <text class="new-chip-text">切换新建</text>
        </view>
      </view>

      <!-- 实时汇总预览卡 -->
      <view class="summary-card">
        <view class="summary-main">
          <view>
            <text class="summary-label">营业总收入（实时试算）</text>
            <text class="summary-total mono">{{ formatPreviewMoney(previewTotals.totalRevenue) }}</text>
          </view>
          <view class="summary-hint-pill">
            <text class="summary-hint-text">提交后自动核准</text>
          </view>
        </view>
        <view class="summary-metrics">
          <view class="summary-metric-item">
            <text class="metric-label">网费合计</text>
            <text class="metric-val mono">{{ formatPreviewMoney(previewTotals.netFeeTotal) }}</text>
          </view>
          <view class="metric-divider" />
          <view class="summary-metric-item">
            <text class="metric-label">商品合计</text>
            <text class="metric-val mono">{{ formatPreviewMoney(previewTotals.goodsTotal) }}</text>
          </view>
          <view class="metric-divider" />
          <view class="summary-metric-item">
            <text class="metric-label">应存现金</text>
            <text
              class="metric-val mono"
              :class="{ negative: previewTotals.cashShouldDeposit < 0 }"
            >
              {{ formatPreviewMoney(previewTotals.cashShouldDeposit) }}
            </text>
          </view>
        </view>
      </view>

      <!-- 提示条 -->
      <view
        v-if="!canEditCurrent"
        class="warn-banner"
      >
        <text class="warn-text">
          当前日报为「{{ editingStatusMeta.label }}」状态，请先撤回或切换新建。
        </text>
      </view>

      <view
        v-if="errorText"
        class="error-banner"
      >
        <text class="error-text">{{ errorText }}</text>
      </view>

      <view
        v-if="loading"
        class="loading-box"
      >
        <text class="loading-text">正在加载日报数据...</text>
      </view>

      <!-- 紧凑双列分组录入卡片 -->
      <view
        v-for="group in RAW_INPUT_GROUPS"
        :key="group.id"
        class="card group-card"
      >
        <view class="group-head">
          <view class="group-title-left">
            <view
              class="group-dot"
              :style="{ backgroundColor: group.accent }"
            />
            <text class="group-title">{{ group.title }}</text>
          </view>
          <text
            v-if="getGroupSummary(group.id)"
            class="group-subtotal mono"
            :style="{ color: group.accent }"
          >
            {{ getGroupSummary(group.id) }}
          </text>
        </view>

        <view class="fields-grid">
          <view
            v-for="field in group.fields"
            :key="field.key"
            class="grid-cell"
            :class="{ negative: field.key === 'netFeeCash' && cashIsNegative }"
          >
            <view class="cell-label-row">
              <text class="cell-label">{{ getShortLabel(field.label) }}</text>
              <text
                v-if="field.allowNegative"
                class="neg-tag"
                :class="{ active: cashIsNegative }"
              >
                可负
              </text>
              <text
                v-else-if="field.kind === 'electricity'"
                class="opt-tag"
              >
                选填
              </text>
            </view>

            <view
              class="cell-input-box"
              :class="{ negative: field.key === 'netFeeCash' && cashIsNegative }"
            >
              <input
                v-model="form[field.key]"
                class="cell-input mono"
                :class="{ negative: field.key === 'netFeeCash' && cashIsNegative }"
                :type="getInputType(field.kind, field.allowNegative)"
                :placeholder="field.kind === 'int' ? '0' : field.kind === 'electricity' ? '未抄表' : '0.00'"
                placeholder-class="cell-placeholder"
                :disabled="saving"
                @focus="handleFieldFocus(field.key)"
                @blur="handleFieldBlur(field.key, field.kind)"
              >
              <text
                v-if="field.unit"
                class="cell-unit"
              >
                {{ field.unit }}
              </text>
            </view>
          </view>
        </view>
      </view>

      <!-- 备注卡片 -->
      <view class="card group-card">
        <view class="group-head">
          <view class="group-title-left">
            <view
              class="group-dot"
              style="background-color: #64748b"
            />
            <text class="group-title">备注说明</text>
          </view>
          <text class="opt-tag">选填</text>
        </view>
        <textarea
          v-model="remark"
          class="remark-input"
          placeholder="如现金退款、冲正或交班异常可在此补充说明"
          placeholder-class="cell-placeholder"
          :maxlength="500"
          :disabled="saving"
        />
      </view>

      <!-- 固定底部操作栏 -->
      <view
        v-if="canSubmitForm"
        class="bottom-action-bar"
      >
        <button
          class="action-btn secondary"
          :loading="saving && savingMode === 'draft'"
          :disabled="saving || !currentStore"
          @tap="handleSave(false)"
        >
          保存草稿
        </button>
        <button
          class="action-btn primary"
          :loading="saving && savingMode === 'submit'"
          :disabled="saving || !currentStore"
          @tap="handleSave(true)"
        >
          提交审核
        </button>
      </view>
    </template>
  </view>
</template>

<style scoped>
.edit-page {
  box-sizing: border-box;
  min-height: 100vh;
  padding: 16rpx 20rpx calc(156rpx + env(safe-area-inset-bottom));
  background-color: #f1f5f9;
}

.mono {
  font-variant-numeric: tabular-nums;
}

.guest-card {
  margin-top: 40rpx;
  padding: 48rpx 32rpx;
  text-align: center;
  background-color: #ffffff;
  border-radius: 24rpx;
  box-shadow: 0 6rpx 24rpx rgba(15, 23, 42, 0.05);
}

.guest-title {
  display: block;
  font-size: 32rpx;
  font-weight: 700;
  color: #0f172a;
}

.guest-desc {
  display: block;
  margin: 12rpx 0 28rpx;
  font-size: 24rpx;
  color: #64748b;
}

.primary-btn {
  width: 100%;
  height: 80rpx;
  line-height: 80rpx;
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

/* 顶部单行门店 + 日期选择 */
.top-meta-bar {
  display: flex;
  gap: 12rpx;
  margin-bottom: 14rpx;
}

.meta-picker-wrap.store-col {
  flex: 1.35;
  min-width: 0;
}

.meta-picker-wrap.date-col {
  flex: 1;
  min-width: 0;
}

.meta-pill {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8rpx;
  height: 68rpx;
  padding: 0 18rpx;
  background-color: #ffffff;
  border: 1rpx solid #e2e8f0;
  border-radius: 16rpx;
  box-shadow: 0 2rpx 8rpx rgba(15, 23, 42, 0.03);
}

.meta-pill.disabled {
  background-color: #f8fafc;
  opacity: 0.82;
}

.meta-pill-label {
  flex-shrink: 0;
  font-size: 21rpx;
  color: #64748b;
}

.meta-pill-val {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 24rpx;
  font-weight: 600;
  color: #0f172a;
}

.meta-pill-arrow {
  flex-shrink: 0;
  font-size: 20rpx;
  color: #94a3b8;
}

.today-only-tip {
  margin-bottom: 12rpx;
  padding: 0 6rpx;
}

.today-only-text {
  font-size: 20rpx;
  color: #64748b;
}

.edit-state-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 12rpx;
}

.status-badge {
  padding: 4rpx 14rpx;
  font-size: 20rpx;
  font-weight: 600;
  border: 1rpx solid transparent;
  border-radius: 999rpx;
}

.new-chip {
  padding: 6rpx 16rpx;
  background-color: #eff6ff;
  border: 1rpx solid #bfdbfe;
  border-radius: 999rpx;
}

.new-chip-text {
  font-size: 21rpx;
  font-weight: 600;
  color: #1d4ed8;
}

/* 实时汇总预览卡 */
.summary-card {
  padding: 22rpx 24rpx;
  margin-bottom: 16rpx;
  color: #ffffff;
  background: linear-gradient(135deg, #1677ff 0%, #3b8eff 55%, #69b1ff 100%);
  border-radius: 22rpx;
  box-shadow: 0 10rpx 24rpx rgba(22, 119, 255, 0.2);
}

.summary-main {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12rpx;
  padding-bottom: 16rpx;
  border-bottom: 1rpx solid rgba(255, 255, 255, 0.16);
}

.summary-label {
  display: block;
  font-size: 21rpx;
  color: rgba(255, 255, 255, 0.8);
}

.summary-total {
  display: block;
  margin-top: 4rpx;
  font-size: 42rpx;
  font-weight: 700;
  letter-spacing: 0.5rpx;
  color: #ffffff;
}

.summary-hint-pill {
  padding: 4rpx 14rpx;
  background-color: rgba(255, 255, 255, 0.16);
  border-radius: 999rpx;
}

.summary-hint-text {
  font-size: 19rpx;
  color: rgba(255, 255, 255, 0.92);
}

.summary-metrics {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding-top: 14rpx;
}

.summary-metric-item {
  flex: 1;
  text-align: center;
}

.metric-divider {
  width: 1rpx;
  height: 36rpx;
  background-color: rgba(255, 255, 255, 0.18);
}

.metric-label {
  display: block;
  font-size: 20rpx;
  color: rgba(255, 255, 255, 0.78);
}

.metric-val {
  display: block;
  margin-top: 4rpx;
  font-size: 24rpx;
  font-weight: 600;
  color: #ffffff;
}

.metric-val.negative {
  color: #fecaca;
}

/* 提示条 */
.warn-banner,
.error-banner {
  padding: 14rpx 18rpx;
  margin-bottom: 14rpx;
  border-radius: 14rpx;
}

.warn-banner {
  background-color: #fffbeb;
  border: 1rpx solid #fde68a;
}

.warn-text {
  font-size: 22rpx;
  color: #b45309;
}

.error-banner {
  background-color: #fef2f2;
  border: 1rpx solid #fecaca;
}

.error-text {
  font-size: 22rpx;
  color: #dc2626;
}

.loading-box {
  padding: 24rpx;
  margin-bottom: 14rpx;
  text-align: center;
  background-color: #ffffff;
  border-radius: 18rpx;
}

.loading-text {
  font-size: 24rpx;
  color: #64748b;
}

/* 紧凑双列卡片 */
.card {
  padding: 20rpx 20rpx 18rpx;
  margin-bottom: 14rpx;
  background-color: #ffffff;
  border: 1rpx solid #e2e8f0;
  border-radius: 20rpx;
  box-shadow: 0 4rpx 14rpx rgba(15, 23, 42, 0.03);
}

.group-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12rpx;
  padding-bottom: 14rpx;
  margin-bottom: 14rpx;
  border-bottom: 1rpx solid #f1f5f9;
}

.group-title-left {
  display: flex;
  align-items: center;
  gap: 10rpx;
}

.group-dot {
  width: 8rpx;
  height: 26rpx;
  border-radius: 999rpx;
}

.group-title {
  font-size: 26rpx;
  font-weight: 700;
  color: #0f172a;
}

.group-subtotal {
  font-size: 22rpx;
  font-weight: 600;
}

.fields-grid {
  display: flex;
  flex-wrap: wrap;
  justify-content: space-between;
  row-gap: 16rpx;
}

.grid-cell {
  box-sizing: border-box;
  width: calc(50% - 8rpx);
}

.cell-label-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6rpx;
  margin-bottom: 6rpx;
}

.cell-label {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 22rpx;
  font-weight: 500;
  color: #475569;
}

.neg-tag {
  flex-shrink: 0;
  padding: 1rpx 8rpx;
  font-size: 18rpx;
  color: #d97706;
  background-color: #fef3c7;
  border-radius: 6rpx;
}

.neg-tag.active {
  color: #dc2626;
  background-color: #fee2e2;
}

.opt-tag {
  flex-shrink: 0;
  padding: 1rpx 8rpx;
  font-size: 18rpx;
  color: #64748b;
  background-color: #f1f5f9;
  border-radius: 6rpx;
}

.cell-input-box {
  display: flex;
  align-items: center;
  box-sizing: border-box;
  height: 68rpx;
  padding: 0 14rpx;
  background-color: #f8fafc;
  border: 1rpx solid #dbe3ee;
  border-radius: 12rpx;
}

.cell-input-box.negative {
  background-color: #fef2f2;
  border-color: #f87171;
}

.cell-input {
  flex: 1;
  min-width: 0;
  height: 100%;
  font-size: 26rpx;
  font-weight: 600;
  color: #0f172a;
}

.cell-input.negative {
  color: #dc2626;
}

.cell-placeholder {
  font-weight: 400;
  color: #94a3b8;
}

.cell-unit {
  flex-shrink: 0;
  margin-left: 8rpx;
  font-size: 20rpx;
  color: #94a3b8;
}

.remark-input {
  box-sizing: border-box;
  width: 100%;
  height: 112rpx;
  padding: 14rpx 16rpx;
  font-size: 24rpx;
  line-height: 1.5;
  color: #0f172a;
  background-color: #f8fafc;
  border: 1rpx solid #dbe3ee;
  border-radius: 12rpx;
}

/* 真正贴底的操作栏（修复原 bottom: 144rpx 遮挡表单的 Bug） */
.bottom-action-bar {
  position: fixed;
  right: 0;
  bottom: 0;
  left: 0;
  z-index: 100;
  display: flex;
  gap: 16rpx;
  padding: 16rpx 24rpx calc(18rpx + env(safe-area-inset-bottom));
  background-color: rgba(255, 255, 255, 0.98);
  border-top: 1rpx solid #e2e8f0;
  box-shadow: 0 -6rpx 24rpx rgba(15, 23, 42, 0.06);
}

/* #ifdef H5 */
.bottom-action-bar {
  max-width: 480px;
  margin: 0 auto;
}
/* #endif */

.action-btn {
  flex: 1;
  height: 78rpx;
  line-height: 78rpx;
  font-size: 27rpx;
  font-weight: 600;
  border-radius: 16rpx;
}

.action-btn::after {
  border: none;
}

.action-btn.secondary {
  flex: 0.9;
  color: #1d4ed8;
  background-color: #eff6ff;
  border: 1rpx solid #bfdbfe;
}

.action-btn.primary {
  flex: 1.3;
  color: #ffffff;
  background: linear-gradient(135deg, #1677ff 0%, #2563eb 100%);
  border: none;
  box-shadow: 0 6rpx 16rpx rgba(22, 119, 255, 0.25);
}
</style>
