import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import tailwind from '@tailwindcss/vite'
import { fileURLToPath, URL } from 'node:url'
export default defineConfig({
  envDir: false,
  define: { 'process.env.NODE_ENV': JSON.stringify('production') },
  plugins: [vue(), tailwind()],
  resolve: {
    alias: [
      { find: '@/composables/useTauRPC', replacement: fileURLToPath(new URL('./mockRpc.ts', import.meta.url)) },
      { find: '@', replacement: fileURLToPath(new URL('../../src', import.meta.url)) },
    ],
  },
  build: {
    outDir: '.cache/ui-harness',
    emptyOutDir: true,
    cssCodeSplit: false,
    target: 'chrome111',
    lib: {
      entry: fileURLToPath(new URL('./harness.ts', import.meta.url)),
      name: 'ConceptFixture',
      formats: ['iife'],
      fileName: () => 'fixture.js',
    },
    rollupOptions: { output: { inlineDynamicImports: true } },
  },
})
