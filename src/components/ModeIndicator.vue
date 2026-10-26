<script setup lang="ts">
import { Navigation, Wind, GitBranch } from 'lucide-vue-next'

const { mode, toggleFly } = useEditorMode()
</script>

<template>
  <div class="mode-indicator">
    <button
      :class="['mode-pill', `mode-${mode}`]"
      @click="toggleFly"
      :aria-pressed="mode === 'fly'"
      aria-label="Toggle fly mode"
      :title="
        mode === 'fly'
          ? 'Fly: drag to look, WASD to move; F returns to Explore'
          : 'Explore: drag to orbit, wheel to zoom; F enters Fly'
      "
    >
      <Navigation v-if="mode === 'normal'" :size="12" />
      <Wind v-else-if="mode === 'fly'" :size="12" />
      <GitBranch v-else-if="mode === 'graph'" :size="12" />
      <span class="mode-label">{{ mode === 'fly' ? 'Fly' : mode === 'author' ? 'Arrange' : 'Explore' }}</span>
    </button>
    <div v-if="mode === 'fly'" class="mode-hint">
      <span>Drag to look · WASD move · R/V vertical · F/Esc exit</span>
    </div>
  </div>
</template>

<style scoped>
.mode-indicator {
  display: flex;
  align-items: center;
  gap: 6px;
}

.mode-pill {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 5px 14px;
  border-radius: 20px;
  font-size: 11px;
  font-weight: 700;
  letter-spacing: 0.1em;
  font-family: system-ui, sans-serif;
}

.mode-normal {
  background: rgba(120, 130, 170, 0.18);
  color: #8090b0;
  border: 1px solid rgba(120, 130, 170, 0.3);
}

.mode-fly {
  background: rgba(96, 165, 250, 0.18);
  color: #60a5fa;
  border: 1px solid rgba(96, 165, 250, 0.4);
}

.mode-graph {
  background: rgba(52, 211, 153, 0.18);
  color: #34d399;
  border: 1px solid rgba(52, 211, 153, 0.4);
}

.mode-hint {
  font-size: 10px;
  color: rgba(120, 130, 170, 0.6);
  font-family: system-ui, sans-serif;
  white-space: normal;
  max-width: 220px;
}
</style>
