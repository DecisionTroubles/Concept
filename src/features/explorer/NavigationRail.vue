<script setup lang="ts">
import { computed } from 'vue'
import { ArrowLeft, ArrowRight, ArrowUp, Orbit, BookOpen, Pencil, History, Scan, Layers } from 'lucide-vue-next'
import { useGraphStore } from '@/stores/graph'
import { isChildOf } from '@/app/navigation/history'
import { useSurfaces } from '@/app/shell/surfaces'

const graph = useGraphStore()
const surfaces = useSurfaces()
const root = computed(() => graph.nodes.find(node => node.id === graph.focusRootNodeId) ?? null)
const selected = computed(() => graph.selectedNode)
const levelPath = computed(() => graph.hierarchy.levelPath(root.value?.id ?? selected.value?.id ?? null))
const childCount = computed(() =>
  root.value ? graph.nodes.filter(node => isChildOf(node, root.value!.id)).length : graph.nodes.length
)

function cycleHorizon() {
  if (graph.levelHorizon === 1) graph.levelHorizon = 2
  else if (graph.levelHorizon === 2) graph.levelHorizon = 'all'
  else graph.levelHorizon = 1
}

const horizonLabel = computed(() =>
  graph.levelHorizon === 'all' ? 'All levels' : `${graph.levelHorizon} ${graph.levelHorizon === 1 ? 'level' : 'levels'}`
)
</script>

<template>
  <nav class="navigation-rail" aria-label="Knowledge space navigation" v-if="surfaces.current.value.kind === 'scene'">
    <div class="rail-location">
      <button class="pack-name" @click="graph.openPackLibrary()">
        <Orbit :size="15" />{{ graph.worldConfig?.name || 'Open a pack' }}
      </button>
      <span class="rail-divider">/</span>
      <button :class="{ active: !root }" @click="graph.goWorldOverview()">Overview</button>
      <template v-for="crumb in levelPath" :key="crumb.id">
        <span class="rail-divider">/</span>
        <button
          :class="{ active: root?.id === crumb.id }"
          @click="graph.focusNote(crumb.id)"
          :title="`Level ${graph.hierarchy.depthById.get(crumb.id) ?? 0}: ${crumb.title}`"
        >
          {{ crumb.title }}
        </button>
      </template>
      <button
        v-if="root && childCount > graph.visibleChildLimit"
        @click="graph.visibleChildLimit = Math.min(500, graph.visibleChildLimit + 24)"
      >
        Show more ({{ Math.min(childCount, graph.visibleChildLimit) }} / {{ childCount }})
      </button>
      <span class="rail-count">{{ childCount }} {{ root ? 'children' : 'notes' }}</span>
      <button
        class="horizon-pill"
        @click="cycleHorizon"
        title="Toggle how many child levels appear together in the 3D space"
      >
        <Layers :size="13" />{{ horizonLabel }}
      </button>
      <div class="rail-mode"><slot name="mode" /></div>
    </div>
    <div class="rail-actions">
      <button
        :disabled="!graph.navigationBack.length"
        @click="graph.goNavigationBack()"
        aria-label="Back"
        title="Return along your route (Alt+Left)"
      >
        <ArrowLeft :size="16" />
      </button>
      <button :disabled="!graph.navigationForward.length" @click="graph.goNavigationForward()" aria-label="Forward">
        <ArrowRight :size="16" />
      </button>
      <button
        :disabled="!graph.focusViewActive"
        @click="graph.closeFocusView()"
        aria-label="Up one system"
        title="Leave this system (Esc)"
      >
        <ArrowUp :size="16" />
      </button>
      <span class="rail-divider">│</span>
      <button @click="graph.cameraFrameVersion++" aria-label="Show current system" title="Fit the visible notes">
        <Scan :size="15" />Recenter
      </button>
      <button :disabled="!selected" @click="graph.toggleCenteredNodePanel()"><BookOpen :size="15" />Read</button>
      <button :disabled="!selected" @click="graph.openNodeEditor()" aria-label="Edit note">
        <Pencil :size="15" />
      </button>
      <button @click="surfaces.open('history')" aria-label="Content history"><History :size="15" /></button>
    </div>
  </nav>
</template>

<style scoped>
.navigation-rail {
  position: fixed;
  bottom: 24px;
  left: 50%;
  transform: translateX(-50%);
  z-index: 20;
  max-width: calc(100vw - 32px);
  width: max-content;
  padding: 10px 16px;
  border: 1px solid var(--app-overlay-border);
  background: var(--app-overlay-bg);
  border-radius: 12px;
  box-shadow: 0 12px 40px #0008;
  backdrop-filter: blur(12px);
}
.rail-location,
.rail-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.rail-mode {
  margin-left: auto;
  display: flex;
  align-items: center;
}
.rail-actions {
  margin-top: 6px;
}
.rail-location button.active {
  color: var(--app-text-primary);
  font-weight: 600;
}
.rail-count {
  font-size: 11px;
  color: var(--app-text-secondary);
}
.horizon-pill {
  border: 1px solid var(--app-overlay-border);
  padding: 3px 8px;
  border-radius: 999px;
  font-size: 11px;
}
.rail-divider {
  color: var(--app-text-secondary);
}
button {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 5px 8px;
  border-radius: 5px;
  color: var(--app-text-secondary);
  font-size: 12px;
}
button:hover:not(:disabled) {
  color: var(--app-accent);
  background: color-mix(in srgb, var(--app-accent) 8%, transparent);
}
button:disabled {
  opacity: 0.3;
}
.pack-name {
  color: var(--app-accent);
}
@media (max-width: 800px) {
  .navigation-rail {
    bottom: 8px;
    width: calc(100vw - 24px);
  }
  .rail-count {
    display: none;
  }
}
</style>
