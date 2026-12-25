import { defineStore } from 'pinia';
import { ref } from 'vue';

export const useTabBarStore = defineStore('miniapp-tabbar', () => {
  const activePath = ref<string>('/pages/index/index');

  function setActivePath(path: string): void {
    const normalized = path.startsWith('/') ? path : `/${path}`;
    activePath.value = normalized;
  }

  return {
    activePath,
    setActivePath,
  };
});
