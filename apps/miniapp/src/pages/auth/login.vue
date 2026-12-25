<script setup lang="ts">
import { computed, ref } from 'vue';
import { onShow } from '@dcloudio/uni-app';
import { useAuthStore } from '@/stores/auth';
import { useDashboardStore } from '@/stores/dashboard';
import { useMenuStore } from '@/stores/menu';

const authStore = useAuthStore();
const menuStore = useMenuStore();
const dashboardStore = useDashboardStore();

const username = ref('');
const password = ref('');
const showPassword = ref(false);
const localError = ref<string | null>(null);

const canSubmit = computed(() =>
  username.value.trim().length > 0 && password.value.length > 0 && !authStore.loading,
);

const errorMessage = computed(() => localError.value || authStore.error);

onShow(() => {
  authStore.hydrateFromStorage();
  localError.value = null;
});

async function handleSubmit(): Promise<void> {
  localError.value = null;
  if (!username.value.trim()) {
    localError.value = '请输入登录用户名';
    return;
  }
  if (!password.value) {
    localError.value = '请输入登录密码';
    return;
  }

  const ok = await authStore.login(username.value, password.value);
  if (!ok) {
    return;
  }

  await Promise.all([
    menuStore.refreshMenus(),
    dashboardStore.refreshSummary(),
  ]);

  uni.showToast({
    title: '登录成功',
    icon: 'success',
  });

  uni.switchTab({ url: '/pages/index/index' });
}

function handleBackHome(): void {
  uni.switchTab({ url: '/pages/index/index' });
}
</script>

<template>
  <view class="login-page">
    <view class="login-inner">
      <view class="brand-banner">
        <view class="brand-logo-img-wrap">
          <image
            class="brand-logo-img"
            src="/static/logo.png"
            mode="aspectFit"
          />
        </view>
      </view>

      <view class="form-card">
        <view
          v-if="authStore.isAuthenticated"
          class="already-box"
        >
          <text class="already-text">
            当前已登录：{{ authStore.displayName }}（重新登录将切换账号）
          </text>
        </view>

        <view class="field">
          <text class="field-label">用户名</text>
          <view class="input-wrap">
            <input
              v-model="username"
              class="field-input"
              type="text"
              placeholder="请输入用户名"
              placeholder-style="color: #94a3b8; font-size: 30rpx;"
              confirm-type="next"
              :disabled="authStore.loading"
            >
          </view>
        </view>

        <view class="field">
          <text class="field-label">密码</text>
          <view class="input-wrap">
            <input
              v-model="password"
              class="field-input"
              :password="!showPassword"
              placeholder="请输入密码"
              placeholder-style="color: #94a3b8; font-size: 30rpx;"
              confirm-type="done"
              :disabled="authStore.loading"
              @confirm="handleSubmit"
            >
            <view
              class="toggle-pwd"
              :aria-label="showPassword ? '隐藏密码' : '显示密码'"
              @tap="showPassword = !showPassword"
            >
              <image
                class="toggle-pwd-icon"
                :src="showPassword ? '/static/eye.png' : '/static/eye-off.png'"
                mode="aspectFit"
              />
            </view>
          </view>
        </view>

        <view
          v-if="errorMessage"
          class="error-banner"
        >
          <text class="error-text">{{ errorMessage }}</text>
        </view>

        <button
          class="submit-btn"
          :class="{ disabled: !canSubmit }"
          :loading="authStore.loading"
          :disabled="!canSubmit"
          @tap="handleSubmit"
        >
          {{ authStore.loading ? '登录中...' : '立即登录' }}
        </button>

        <view
          class="back-link"
          @tap="handleBackHome"
        >
          <text class="back-link-text">返回首页</text>
        </view>
      </view>
    </view>
  </view>
</template>

<style scoped>
.login-page {
  box-sizing: border-box;
  display: flex;
  flex-direction: column;
  justify-content: center;
  min-height: 100vh;
  padding: 40rpx 36rpx calc(80rpx + env(safe-area-inset-bottom));
  background: linear-gradient(155deg, #1677ff 0%, #3b8eff 52%, #69b1ff 100%);
}

.login-inner {
  width: 100%;
  padding-bottom: 60rpx;
}

.brand-banner {
  display: flex;
  flex-direction: column;
  align-items: center;
  margin-bottom: 52rpx;
  text-align: center;
}

.brand-logo-img-wrap {
  box-sizing: border-box;
  display: flex;
  align-items: center;
  justify-content: center;
  width: 156rpx;
  height: 132rpx;
  padding: 14rpx 18rpx;
  background-color: #ffffff;
  border-radius: 30rpx;
  box-shadow: 0 16rpx 36rpx rgba(11, 59, 102, 0.3);
}

.brand-logo-img {
  width: 100%;
  height: 100%;
}

.form-card {
  padding: 48rpx 36rpx 36rpx;
  background-color: #ffffff;
  border-radius: 32rpx;
  box-shadow: 0 24rpx 56rpx rgba(11, 59, 102, 0.24);
}

.already-box {
  padding: 16rpx 22rpx;
  margin-bottom: 28rpx;
  background-color: #eff6ff;
  border: 1rpx solid #bfdbfe;
  border-radius: 16rpx;
}

.already-text {
  font-size: 24rpx;
  line-height: 1.5;
  color: #1d4ed8;
}

.field {
  margin-bottom: 30rpx;
}

.field-label {
  display: block;
  margin-bottom: 12rpx;
  font-size: 30rpx;
  font-weight: 600;
  color: #1e293b;
}

.input-wrap {
  display: flex;
  align-items: center;
  height: 100rpx;
  padding: 0 28rpx;
  background-color: #f8fafc;
  border: 2rpx solid #e2e8f0;
  border-radius: 18rpx;
}

.field-input {
  flex: 1;
  height: 100%;
  font-size: 32rpx;
  color: #0f172a;
}

.toggle-pwd {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  justify-content: center;
  width: 64rpx;
  height: 64rpx;
  margin-left: 12rpx;
}

.toggle-pwd-icon {
  width: 40rpx;
  height: 40rpx;
}

.error-banner {
  padding: 18rpx 22rpx;
  margin-bottom: 26rpx;
  background-color: #fef2f2;
  border: 1rpx solid #fecaca;
  border-radius: 16rpx;
}

.error-text {
  font-size: 24rpx;
  line-height: 1.5;
  color: #dc2626;
}

.submit-btn {
  width: 100%;
  height: 96rpx;
  line-height: 96rpx;
  margin-top: 16rpx;
  font-size: 31rpx;
  font-weight: 600;
  color: #ffffff;
  background: linear-gradient(135deg, #1677ff 0%, #2563eb 100%);
  border: none;
  border-radius: 18rpx;
  box-shadow: 0 12rpx 28rpx rgba(22, 119, 255, 0.28);
}

.submit-btn.disabled {
  color: #94a3b8;
  background: #e2e8f0;
  box-shadow: none;
}

.submit-btn::after {
  border: none;
}

.back-link {
  margin-top: 24rpx;
  padding: 12rpx 0;
  text-align: center;
}

.back-link-text {
  font-size: 26rpx;
  color: #64748b;
}
</style>
