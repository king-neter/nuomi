import { defineStore } from 'pinia';
import { ref } from 'vue';
import { DEFAULT_BUSINESS_MONTH } from '@/utils/business';

/**
 * 经营页面间的轻量导航上下文：
 * 解决微信小程序/uni-app switchTab 无法携带 query 参数（如从详情页跳到录入 Tab 编辑草稿）的限制。
 */
export const useBusinessContextStore = defineStore('miniapp-business-context', () => {
  const selectedMonth = ref<string>(DEFAULT_BUSINESS_MONTH);
  const pendingEditId = ref<string | null>(null);
  const pendingEditDate = ref<string | null>(null);

  function setMonth(month: string): void {
    if (/^\d{4}-\d{2}$/.test(month)) {
      selectedMonth.value = month;
    }
  }

  function requestEditDaily(id: string): void {
    pendingEditId.value = id;
    pendingEditDate.value = null;
  }

  function requestCreateDaily(businessDate?: string): void {
    pendingEditId.value = null;
    pendingEditDate.value = businessDate ?? null;
  }

  function consumeEditRequest(): { id: string | null; businessDate: string | null } {
    const res = {
      id: pendingEditId.value,
      businessDate: pendingEditDate.value,
    };
    pendingEditId.value = null;
    pendingEditDate.value = null;
    return res;
  }

  return {
    selectedMonth,
    pendingEditId,
    pendingEditDate,
    setMonth,
    requestEditDaily,
    requestCreateDaily,
    consumeEditRequest,
  };
});
