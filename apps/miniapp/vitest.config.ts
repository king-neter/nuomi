import { resolve } from 'node:path';
import { defineConfig } from 'vitest/config';

/**
 * 独立的 Vitest 配置：避免加载 @dcloudio/vite-plugin-uni（该插件仅面向 uni CLI 构建上下文）。
 */
export default defineConfig({
  resolve: {
    alias: {
      '@': resolve(__dirname, 'src'),
    },
  },
  test: {
    environment: 'node',
    include: ['src/**/*.test.ts'],
  },
});
