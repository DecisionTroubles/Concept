<script setup lang="ts">
import NavigationRail from '@/features/explorer/NavigationRail.vue'
import ContentHistory from '@/features/history/ContentHistory.vue'
import WorkspaceSync from '@/features/packs/WorkspaceSync.vue'
import { useSurfaces } from '@/app/shell/surfaces'
import { TresCanvas } from '@tresjs/core'
import { EffectComposerPmndrs, BloomPmndrs, VignettePmndrs } from '@tresjs/post-processing'
import { appKernel } from '@/core/kernel'
import { useGraphEditorSync } from '@/composables/useGraphEditorSync'
import { useTheme } from '@/composables/useTheme'
import { useSceneHudState } from '@/scene/controller/useSceneHudState'
import { useWorkspaceShortcuts } from '@/app/commands/useWorkspaceShortcuts'

const graphStore = useGraphStore()
const editorMode = useEditorMode()
const themeState = useTheme()
const settings = useSettings()
const hudState = useSceneHudState()
const surfaces = useSurfaces()
const workspaceReady = ref(false)

useGraphEditorSync()
useWorkspaceShortcuts()

const GraphSceneModule = appKernel.getModule('GraphScene')
const LayerPanelModule = appKernel.getModule('LayerPanel')
const NodeDetailPanelModule = appKernel.getModule('NodeDetailPanel')
const NodeEditorOverlayModule = appKernel.getModule('NodeEditorOverlay')
const ProgressOverlayModule = appKernel.getModule('ProgressOverlay')
const ModeIndicatorModule = appKernel.getModule('ModeIndicator')
const SettingsPanelModule = appKernel.getModule('SettingsPanel')
const PackLibraryOverlayModule = appKernel.getModule('PackLibraryOverlay')
const NodeSearchModule = appKernel.getModule('NodeSearch')
const CompassHUDModule = appKernel.getModule('CompassHUD')
const BufferOverlayModule = appKernel.getModule('BufferOverlay')

onMounted(async () => {
  try {
    await graphStore.initialize()
  } catch (error) {
    graphStore.error = String(error)
  } finally {
    workspaceReady.value = true
  }
})
function retryWorkspace() {
  graphStore.error = null
  void graphStore.reloadActiveWorld()
}
</script>

<template>
  <!-- Full-viewport 3D canvas -->
  <TresCanvas :clear-color="themeState.canvasColor.value" :dpr="[1, 1.5]" window-size>
    <component :is="GraphSceneModule" />

    <!-- Post-processing stack (only mounted when enabled) -->
    <EffectComposerPmndrs v-if="settings.graphics.bloomEnabled || settings.graphics.vignetteEnabled">
      <BloomPmndrs
        v-if="settings.graphics.bloomEnabled"
        :intensity="settings.graphics.bloomIntensity"
        :luminance-threshold="settings.graphics.bloomThreshold"
        :luminance-smoothing="settings.graphics.bloomSmoothing"
        :kernel-size="4"
      />
      <VignettePmndrs
        v-if="settings.graphics.vignetteEnabled"
        :offset="0.45"
        :darkness="settings.graphics.vignetteDarkness"
      />
    </EffectComposerPmndrs>
  </TresCanvas>

  <NavigationRail
    ><template #mode><component :is="ModeIndicatorModule" /></template
  ></NavigationRail>
  <section
    v-if="surfaces.current.value.kind === 'scene' && (graphStore.error || !graphStore.nodes.length)"
    class="scene-status"
    role="status"
  >
    <template v-if="graphStore.error"
      ><h2>The workspace needs attention</h2>
      <p>{{ graphStore.error }}</p>
      <button @click="retryWorkspace">Reload workspace</button></template
    >
    <template v-else-if="graphStore.isLoading || !workspaceReady"><p>Opening your knowledge space…</p></template>
    <template v-else
      ><h2>{{ graphStore.worldConfig ? 'Your space is ready for its first note' : 'Choose a knowledge space' }}</h2>
      <p>Open a pack to start exploring, or add a note from the panel.</p>
      <button @click="graphStore.openPackLibrary()">Open pack library</button></template
    >
  </section>
  <ContentHistory />
  <WorkspaceSync />
  <!-- 2D overlay panels (position: fixed inside each component) -->
  <component :is="LayerPanelModule" />
  <component :is="NodeDetailPanelModule" />
  <component :is="NodeEditorOverlayModule" />
  <component :is="ProgressOverlayModule" />
  <component :is="SettingsPanelModule" />
  <component :is="PackLibraryOverlayModule" />
  <component :is="NodeSearchModule" />
  <component
    :is="CompassHUDModule"
    v-if="
      surfaces.current.value.kind === 'scene' &&
      editorMode.mode.value !== 'fly' &&
      hudState.center.value &&
      hudState.dots.value.length > 0
    "
    :dots="hudState.dots.value"
    :center-x="hudState.center.value?.x ?? 0"
    :center-y="hudState.center.value?.y ?? 0"
    :active-index="hudState.activeIndex.value"
  />
  <component :is="BufferOverlayModule" />
</template>
<style scoped>
.scene-status {
  position: fixed;
  left: 50%;
  top: 45%;
  transform: translate(-50%, -50%);
  max-width: min(420px, calc(100vw - 40px));
  padding: 24px;
  text-align: center;
  border: 1px solid var(--app-overlay-border);
  border-radius: 12px;
  background: var(--app-overlay-bg);
  color: var(--app-text-primary);
  z-index: 10;
}
.scene-status h2 {
  font-size: 18px;
  margin-bottom: 12px;
}
.scene-status p {
  font-size: 14px;
  line-height: 1.6;
  color: var(--app-text-secondary);
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
.scene-status button {
  margin-top: 18px;
  color: var(--app-accent);
  padding: 8px 14px;
  border: 1px solid var(--app-overlay-border);
  border-radius: 6px;
}
</style>
