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
    <view class="brand-banner">
      <view class="brand-logo brand-logo-img-wrap">
        <image
          class="brand-logo-img"
          src="/static/logo.png"
          mode="aspectFit"
        />
      </view>
      <text class="brand-title">糯米电竞门店系统</text>
      <text class="brand-subtitle">统一身份认证 · 真实后端 API 直连</text>
    </view>

    <view class="form-card">
      <text class="form-title">账号登录</text>
      <text class="form-desc">请使用管理员分配的内部账号登录，登录后将自动同步角色权限与动态菜单。</text>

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
            confirm-type="done"
            :disabled="authStore.loading"
            @confirm="handleSubmit"
          >
          <text
            class="toggle-pwd"
            @tap="showPassword = !showPassword"
          >
            {{ showPassword ? '隐藏' : '显示' }}
          </text>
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
        {{ authStore.loading ? '正在验证身份...' : '立即登录' }}
      </button>

      <view
        class="back-link"
        @tap="handleBackHome"
      >
        <text class="back-link-text">返回首页</text>
      </view>
    </view>

    <view class="security-tip">
      <text class="security-tip-text">
        安全说明：本页面直连 POST /api/v1/auth/login，不内置任何演示弱密码或离线假登录；微信一键绑定将在后续迭代接入。
      </text>
    </view>
  </view>
</template>

<style scoped>
.login-page {
  min-height: 100vh;
  padding: 40rpx 28rpx 60rpx;
  background: linear-gradient(180deg, #0f4c81 0%, #1d4ed8 32%, #f3f6fb 32%, #f3f6fb 100%);
}

.brand-banner {
  display: flex;
  flex-direction: column;
  align-items: center;
  padding: 36rpx 0 44rpx;
  text-align: center;
}

.brand-logo {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 112rpx;
  height: 112rpx;
  margin-bottom: 20rpx;
  background: rgba(255, 255, 255, 0.18);
  border: 2rpx solid rgba(255, 255, 255, 0.4);
  border-radius: 32rpx;
  box-shadow: 0 12rpx 30rpx rgba(15, 23, 42, 0.22);
}

.brand-logo-img-wrap {
  padding: 12rpx 18rpx;
  width: 148rpx;
  height: 124rpx;
  background-color: #ffffff;
  border: none;
  border-radius: 28rpx;
  box-shadow: 0 12rpx 28rpx rgba(11, 59, 102, 0.28);
}

.brand-logo-img {
  width: 100%;
  height: 100%;
}

.brand-logo-text {
  font-size: 36rpx;
  font-weight: 800;
  letter-spacing: 2rpx;
  color: #ffffff;
}

.brand-title {
  font-size: 40rpx;
  font-weight: 700;
  color: #ffffff;
  letter-spacing: 1rpx;
}

.brand-subtitle {
  margin-top: 10rpx;
  font-size: 24rpx;
  color: rgba(239, 246, 255, 0.88);
}

.form-card {
  padding: 38rpx 32rpx 32rpx;
  background-color: #ffffff;
  border: 1rpx solid #e2e8f0;
  border-radius: 28rpx;
  box-shadow: 0 16rpx 40rpx rgba(15, 23, 42, 0.08);
}

.form-title {
  display: block;
  font-size: 34rpx;
  font-weight: 700;
  color: #0f172a;
}

.form-desc {
  display: block;
  margin-top: 10rpx;
  margin-bottom: 28rpx;
  font-size: 24rpx;
  line-height: 1.5;
  color: #64748b;
}

.already-box {
  padding: 16rpx 20rpx;
  margin-bottom: 24rpx;
  background-color: #eff6ff;
  border: 1rpx solid #bfdbfe;
  border-radius: 14rpx;
}

.already-text {
  font-size: 23rpx;
  color: #1d4ed8;
}

.field {
  margin-bottom: 24rpx;
}

.field-label {
  display: block;
  margin-bottom: 10rpx;
  font-size: 25rpx;
  font-weight: 600;
  color: #334155;
}

.input-wrap {
  display: flex;
  align-items: center;
  height: 92rpx;
  padding: 0 24rpx;
  background-color: #f8fafc;
  border: 1rpx solid #cbd5e1;
  border-radius: 16rpx;
}

.field-input {
  flex: 1;
  height: 100%;
  font-size: 28rpx;
  color: #0f172a;
}

.toggle-pwd {
  flex-shrink: 0;
  margin-left: 16rpx;
  font-size: 24rpx;
  font-weight: 500;
  color: #1677ff;
}

.error-banner {
  padding: 18rpx 20rpx;
  margin-bottom: 22rpx;
  background-color: #fef2f2;
  border: 1rpx solid #fecaca;
  border-radius: 14rpx;
}

.error-text {
  font-size: 24rpx;
  line-height: 1.5;
  color: #dc2626;
}

.submit-btn {
  width: 100%;
  height: 92rpx;
  line-height: 92rpx;
  margin-top: 8rpx;
  font-size: 30rpx;
  font-weight: 600;
  color: #ffffff;
  background: linear-gradient(135deg, #1677ff 0%, #2563eb 100%);
  border: none;
  border-radius: 18rpx;
  box-shadow: 0 10rpx 24rpx rgba(22, 119, 255, 0.28);
}

.submit-btn.disabled {
  background: #cbd5e1;
  box-shadow: none;
}

.submit-btn::after {
  border: none;
}

.back-link {
  padding-top: 24rpx;
  text-align: center;
}

.back-link-text {
  font-size: 26rpx;
  color: #64748b;
}

.security-tip {
  padding: 24rpx 16rpx 0;
  text-align: center;
}

.security-tip-text {
  font-size: 22rpx;
  line-height: 1.6;
  color: #64748b;
}
</style>
