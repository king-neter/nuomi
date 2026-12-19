import { defineStore } from 'pinia';
import { computed, ref } from 'vue';
import { ApiError, fetchDashboardSummary } from '@/api/client';
import type { DashboardSummaryResponseDto } from '@/api/types';
import { useAuthStore } from '@/stores/auth';
import { formatStoreDisplayName } from '@/utils/display';

export const useDashboardStore = defineStore('miniapp-dashboard', () => {
  const summary = ref<DashboardSummaryResponseDto | null>(null);
  const loading = ref(false);
  const error = ref<string | null>(null);
  const lastUpdatedAt = ref<string | null>(null);

  const primaryStoreName = computed(() => {
    const authStore = useAuthStore();
    return formatStoreDisplayName(summary.value?.stores, authStore.user?.storeName);
  });

  async function refreshSummary(): Promise<boolean> {
    const authStore = useAuthStore();
    authStore.hydrateFromStorage();
    if (!authStore.accessToken) {
      reset();
      return false;
    }

    loading.value = true;
    error.value = null;
    try {
      const data = await fetchDashboardSummary({ accessToken: authStore.accessToken });
      summary.value = data;
      lastUpdatedAt.value = new Date().toISOString();
      return true;
    } catch (err) {
      if (err instanceof ApiError) {
        if (err.status === 401) {
          authStore.clearSession();
          reset();
          error.value = '登录已过期，请重新登录';
          return false;
        }
        error.value = `${err.message}（${err.code}${err.requestId ? ` / ${err.requestId}` : ''}）`;
      } else {
        error.value = err instanceof Error ? err.message : '获取系统状态失败';
      }
      return false;
    } finally {
      loading.value = false;
    }
  }

  function reset(): void {
    summary.value = null;
    loading.value = false;
    error.value = null;
    lastUpdatedAt.value = null;
  }

  return {
    summary,
    loading,
    error,
    lastUpdatedAt,
    primaryStoreName,
    refreshSummary,
    reset,
  };
});
