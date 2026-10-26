import { fileURLToPath, URL } from 'node:url'
import { defineConfig } from 'vitest/config'
import vue from '@vitejs/plugin-vue'
// Tests never load devtools, generate declarations, or load environment files.
export default defineConfig({
  envDir: false,
  plugins: [vue()],
  resolve: { alias: { '@': fileURLToPath(new URL('./src', import.meta.url)) } },
  test: {
    globals: true,
    include: ['tests/unit/**/*.test.ts', 'src/**/*.spec.ts'],
    setupFiles: ['./tests/setup/testglobals.ts'],
  },
})
