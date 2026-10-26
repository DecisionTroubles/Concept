import { mergeConfig } from 'vite'
import config from '../../vite.config'
import { fileURLToPath, URL } from 'node:url'

export default mergeConfig(config, {
  define: { 'process.env.NODE_ENV': JSON.stringify('production') },
  resolve: {
    alias: [
      { find: '@/composables/useTauRPC', replacement: fileURLToPath(new URL('./mockRpc.ts', import.meta.url)) },
      { find: '@', replacement: fileURLToPath(new URL('../../src', import.meta.url)) },
    ],
  },
  build: {
    outDir: '.cache/scene-harness',
    emptyOutDir: true,
    cssCodeSplit: false,
    target: 'chrome111',
    lib: {
      entry: fileURLToPath(new URL('./sceneHarness.ts', import.meta.url)),
      name: 'ConceptSceneFixture',
      formats: ['iife'],
      fileName: () => 'scene.js',
    },
    rollupOptions: { output: { inlineDynamicImports: true } },
  },
})
