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
import CustomTabBar from '@/custom-tab-bar/index.vue';
import { LOGIN_PAGE_PATH } from '@/router/pageRegistry';
import { useAuthStore } from '@/stores/auth';
import { useBusinessContextStore } from '@/stores/business';
import {
  RAW_INPUT_GROUPS,
  buildRawInputPayload,
  createEmptyRawInputForm,
  formatApiError,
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

const canEditCurrent = computed(() => {
  if (!editingStatus.value) {
    return true;
  }
  const upper = editingStatus.value.toUpperCase();
  return upper === 'DRAFT' || upper === 'REJECTED';
});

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
  } else if (targetDate && !isEditMode.value) {
    businessDate.value = targetDate;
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

function handleDateChange(e: { detail: { value: string } }): void {
  businessDate.value = e.detail.value;
}

function handleResetNew(): void {
  editingId.value = null;
  editingVersion.value = 1;
  editingStatus.value = null;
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
      <text class="guest-desc">录入后的网费总收入、商品总收入、现金应存、上座率与机效将由 Rust 后端 Decimal 引擎统一计算。</text>
      <button
        class="primary-btn"
        @tap="openLogin"
      >
        前往登录
      </button>
    </view>

    <template v-else>
      <!-- 顶部基础信息卡 -->
      <view class="card hero-meta-card">
        <view class="header-row">
          <view class="header-title-wrap">
            <text class="page-title">{{ isEditMode ? '编辑经营日报' : '每日经营数据录入' }}</text>
            <text
              v-if="editingStatus"
              class="status-badge"
              :style="{
                color: editingStatusMeta.color,
                backgroundColor: editingStatusMeta.bg,
                borderColor: editingStatusMeta.border,
              }"
            >
              {{ editingStatusMeta.label }} · v{{ editingVersion }}
            </text>
          </view>
          <view
            v-if="isEditMode"
            class="new-chip"
            @tap="handleResetNew"
          >
            <text class="new-chip-text">切换新建</text>
          </view>
        </view>

        <text class="page-sub">只需录入原始账目，合计与衍生经营指标由后端权威计算。</text>

        <view class="meta-grid">
          <view class="meta-field">
            <text class="meta-label">所属门店</text>
            <picker
              mode="selector"
              :range="storeNames"
              :value="selectedStoreIndex"
              :disabled="isEditMode || storeNames.length === 0"
              @change="handleStoreChange"
            >
              <view
                class="picker-box"
                :class="{ disabled: isEditMode }"
              >
                <text class="picker-text">
                  {{ currentStore ? `${currentStore.storeName}（${currentStore.seatCount}台）` : '正在加载门店...' }}
                </text>
                <text
                  v-if="!isEditMode"
                  class="picker-arrow"
                >
                  ▾
                </text>
              </view>
            </picker>
          </view>

          <view class="meta-field">
            <text class="meta-label">营业日期</text>
            <picker
              mode="date"
              :value="businessDate"
              :disabled="isEditMode"
              @change="handleDateChange"
            >
              <view
                class="picker-box"
                :class="{ disabled: isEditMode }"
              >
                <text class="picker-text mono">{{ businessDate }}</text>
                <text
                  v-if="!isEditMode"
                  class="picker-arrow"
                >
                  ▾
                </text>
              </view>
            </picker>
          </view>
        </view>
      </view>

      <!-- 状态限制提示 -->
      <view
        v-if="!canEditCurrent"
        class="warn-banner"
      >
        <text class="warn-text">
          当前日报处于「{{ editingStatusMeta.label }}」状态，通常不可直接修改；如需调整请先撤回或切换新建。
        </text>
      </view>

      <!-- 错误提示 -->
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
        <text class="loading-text">正在加载日报原始数据...</text>
      </view>

      <!-- 4 个分组录入卡片 -->
      <view
        v-for="group in RAW_INPUT_GROUPS"
        :key="group.id"
        class="card group-card"
      >
        <view class="group-head">
          <view
            class="group-bar"
            :style="{ backgroundColor: group.accent }"
          />
          <view class="group-head-text">
            <text class="group-title">{{ group.title }}</text>
            <text class="group-sub">{{ group.subtitle }}</text>
          </view>
        </view>

        <view
          v-for="field in group.fields"
          :key="field.key"
          class="field-row"
          :class="{ highlighted: field.key === 'netFeeCash' && cashIsNegative }"
        >
          <view class="field-top">
            <text class="field-label">
              {{ field.label }}
              <text
                v-if="field.unit"
                class="field-unit"
              >
                （{{ field.unit }}）
              </text>
            </text>
            <text
              v-if="field.key === 'netFeeCash' && cashIsNegative"
              class="neg-pill"
            >
              负值将原样保存
            </text>
          </view>

          <view
            class="input-wrap"
            :class="{ negative: field.key === 'netFeeCash' && cashIsNegative }"
          >
            <input
              v-model="form[field.key]"
              class="field-input"
              :class="{ negative: field.key === 'netFeeCash' && cashIsNegative }"
              :type="getInputType(field.kind, field.allowNegative)"
              :placeholder="field.placeholder"
              :disabled="saving"
            >
            <text
              v-if="field.unit"
              class="input-suffix"
            >
              {{ field.unit }}
            </text>
          </view>

          <text
            v-if="field.hint"
            class="field-hint"
            :class="{ accent: field.key === 'netFeeCash' }"
          >
            {{ field.hint }}
          </text>
        </view>
      </view>

      <!-- 备注卡片 -->
      <view class="card group-card">
        <view class="group-head">
          <view
            class="group-bar"
            style="background-color: #475569"
          />
          <view class="group-head-text">
            <text class="group-title">备注说明（选填）</text>
            <text class="group-sub">如有负数现金、冲正或交班异常建议在此说明</text>
          </view>
        </view>
        <textarea
          v-model="remark"
          class="remark-input"
          placeholder="例如：本日有网费现金退款 -59.00，已核对交班单"
          :maxlength="500"
          :disabled="saving"
        />
      </view>

      <!-- 底部双按钮操作栏 -->
      <view class="bottom-bar-spacer" />
      <view class="bottom-action-bar">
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
          保存并提交审核
        </button>
      </view>
    </template>

    <!-- #ifdef H5 -->
    <CustomTabBar active-path="/pages/business/edit" />
    <!-- #endif -->
  </view>
</template>

<style scoped>
.edit-page {
  min-height: 100vh;
  padding: 20rpx 22rpx calc(290rpx + env(safe-area-inset-bottom));
  background-color: #f3f6fb;
}

.guest-card {
  margin-top: 40rpx;
  padding: 52rpx 34rpx;
  text-align: center;
  background-color: #ffffff;
  border: 1rpx solid #e2e8f0;
  border-radius: 26rpx;
}

.guest-title {
  display: block;
  font-size: 34rpx;
  font-weight: 700;
  color: #0f172a;
}

.guest-desc {
  display: block;
  margin: 14rpx 0 30rpx;
  font-size: 24rpx;
  line-height: 1.6;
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

.card {
  padding: 24rpx;
  margin-bottom: 18rpx;
  background-color: #ffffff;
  border: 1rpx solid #e2e8f0;
  border-radius: 22rpx;
  box-shadow: 0 6rpx 20rpx rgba(15, 23, 42, 0.04);
}

.hero-meta-card {
  border-top: 6rpx solid #1677ff;
}

.header-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12rpx;
}

.header-title-wrap {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 10rpx;
}

.page-title {
  font-size: 32rpx;
  font-weight: 700;
  color: #0f172a;
}

.status-badge {
  padding: 4rpx 14rpx;
  font-size: 20rpx;
  font-weight: 600;
  border: 1rpx solid transparent;
  border-radius: 999rpx;
}

.new-chip {
  padding: 8rpx 18rpx;
  background-color: #eff6ff;
  border: 1rpx solid #bfdbfe;
  border-radius: 999rpx;
}

.new-chip-text {
  font-size: 21rpx;
  font-weight: 600;
  color: #1d4ed8;
}

.page-sub {
  display: block;
  margin: 10rpx 0 20rpx;
  font-size: 23rpx;
  color: #64748b;
  line-height: 1.45;
}

.meta-grid {
  display: flex;
  flex-direction: column;
  gap: 14rpx;
}

.meta-field {
  display: flex;
  flex-direction: column;
  gap: 8rpx;
}

.meta-label {
  font-size: 23rpx;
  font-weight: 600;
  color: #334155;
}

.picker-box {
  display: flex;
  align-items: center;
  justify-content: space-between;
  height: 78rpx;
  padding: 0 20rpx;
  background-color: #f8fafc;
  border: 1rpx solid #cbd5e1;
  border-radius: 14rpx;
}

.picker-box.disabled {
  background-color: #f1f5f9;
  opacity: 0.85;
}

.picker-text {
  font-size: 26rpx;
  font-weight: 500;
  color: #0f172a;
}

.picker-text.mono {
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
}

.picker-arrow {
  font-size: 24rpx;
  color: #64748b;
}

.warn-banner {
  padding: 16rpx 20rpx;
  margin-bottom: 18rpx;
  background-color: #fffbeb;
  border: 1rpx solid #fde68a;
  border-radius: 16rpx;
}

.warn-text {
  font-size: 23rpx;
  line-height: 1.5;
  color: #b45309;
}

.error-banner {
  padding: 16rpx 20rpx;
  margin-bottom: 18rpx;
  background-color: #fef2f2;
  border: 1rpx solid #fecaca;
  border-radius: 16rpx;
}

.error-text {
  font-size: 23rpx;
  line-height: 1.5;
  color: #dc2626;
}

.loading-box {
  padding: 28rpx;
  margin-bottom: 18rpx;
  text-align: center;
  background-color: #ffffff;
  border-radius: 20rpx;
}

.loading-text {
  font-size: 24rpx;
  color: #64748b;
}

.group-head {
  display: flex;
  align-items: center;
  gap: 12rpx;
  padding-bottom: 16rpx;
  margin-bottom: 10rpx;
  border-bottom: 1rpx solid #f1f5f9;
}

.group-bar {
  width: 8rpx;
  height: 40rpx;
  border-radius: 999rpx;
}

.group-head-text {
  flex: 1;
  min-width: 0;
}

.group-title {
  display: block;
  font-size: 28rpx;
  font-weight: 700;
  color: #0f172a;
}

.group-sub {
  display: block;
  margin-top: 2rpx;
  font-size: 21rpx;
  color: #64748b;
}

.field-row {
  padding: 14rpx 0;
  border-bottom: 1rpx solid #f8fafc;
}

.field-row:last-child {
  border-bottom: none;
  padding-bottom: 4rpx;
}

.field-row.highlighted {
  padding: 14rpx 14rpx;
  margin: 4rpx -14rpx;
  background-color: #fef2f2;
  border-radius: 14rpx;
}

.field-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10rpx;
  margin-bottom: 8rpx;
}

.field-label {
  font-size: 25rpx;
  font-weight: 600;
  color: #334155;
}

.field-unit {
  font-size: 22rpx;
  font-weight: 400;
  color: #94a3b8;
}

.neg-pill {
  padding: 2rpx 12rpx;
  font-size: 19rpx;
  font-weight: 600;
  color: #dc2626;
  background-color: #fee2e2;
  border-radius: 999rpx;
}

.input-wrap {
  display: flex;
  align-items: center;
  height: 76rpx;
  padding: 0 20rpx;
  background-color: #f8fafc;
  border: 1rpx solid #cbd5e1;
  border-radius: 12rpx;
}

.input-wrap.negative {
  background-color: #ffffff;
  border-color: #f87171;
}

.field-input {
  flex: 1;
  height: 100%;
  font-size: 28rpx;
  font-weight: 600;
  color: #0f172a;
}

.field-input.negative {
  color: #dc2626;
}

.input-suffix {
  flex-shrink: 0;
  margin-left: 12rpx;
  font-size: 23rpx;
  color: #64748b;
}

.field-hint {
  display: block;
  margin-top: 6rpx;
  font-size: 20rpx;
  color: #94a3b8;
}

.field-hint.accent {
  color: #d97706;
  font-weight: 500;
}

.remark-input {
  width: 100%;
  height: 150rpx;
  padding: 16rpx 18rpx;
  margin-top: 8rpx;
  font-size: 25rpx;
  line-height: 1.5;
  color: #0f172a;
  background-color: #f8fafc;
  border: 1rpx solid #cbd5e1;
  border-radius: 14rpx;
}

.bottom-bar-spacer {
  height: 20rpx;
}

.bottom-action-bar {
  position: fixed;
  right: 0;
  bottom: calc(144rpx + env(safe-area-inset-bottom));
  left: 0;
  z-index: 90;
  display: flex;
  gap: 16rpx;
  padding: 16rpx 24rpx;
  background-color: rgba(255, 255, 255, 0.96);
  backdrop-filter: blur(10px);
  border-top: 1rpx solid #e2e8f0;
}

/* #ifdef H5 */
.bottom-action-bar {
  max-width: 480px;
  margin: 0 auto;
}
/* #endif */

.action-btn {
  flex: 1;
  height: 82rpx;
  line-height: 82rpx;
  font-size: 27rpx;
  font-weight: 600;
  border-radius: 16rpx;
}

.action-btn::after {
  border: none;
}

.action-btn.secondary {
  color: #1d4ed8;
  background-color: #eff6ff;
  border: 1rpx solid #bfdbfe;
}

.action-btn.primary {
  color: #ffffff;
  background: linear-gradient(135deg, #1677ff 0%, #2563eb 100%);
  border: none;
  box-shadow: 0 8rpx 20rpx rgba(22, 119, 255, 0.25);
}
</style>
