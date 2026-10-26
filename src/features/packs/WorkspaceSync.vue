<script setup lang="ts">
import { ref, watch, onBeforeUnmount } from 'vue'
import { useEventListener } from '@vueuse/core'
import { useGraphStore } from '@/stores/graph'
import { useTauRPC } from '@/composables/useTauRPC'
import { useSurfaces } from '@/app/shell/surfaces'
import OverlayShell from '@/components/ui/OverlayShell.vue'
import type { WorkspaceState, SourceConflict, ConflictResolution } from '@/bindings'
const graph = useGraphStore()
const surfaces = useSurfaces()
const state = ref<WorkspaceState | null>(null)
const conflicts = ref<SourceConflict[]>([])
const error = ref('')
const choices = ref<Record<string, boolean>>({})
const applying = ref(false)
let pending = false
async function refresh() {
  if (pending || !graph.worldConfig) return
  pending = true
  const packId = graph.worldConfig.id
  try {
    const next = await useTauRPC().refresh_workspace_sources()
    if (graph.worldConfig?.id !== packId) return
    if (state.value?.revision_id !== next.revision_id) await reload(packId)
    if (state.value?.source_update?.id !== next.source_update?.id) choices.value = {}
    state.value = next
    if (next.conflicts.length) conflicts.value = await useTauRPC().get_source_conflicts()
    else conflicts.value = []
    error.value = ''
  } catch (cause) {
    error.value = String(cause)
  } finally {
    pending = false
  }
}
async function reload(packId = graph.worldConfig?.id) {
  const rpc = useTauRPC()
  const [nodes, layers, noteTypes, connectionLayers, relationKinds, world] = await Promise.all([
    rpc.get_nodes('*'),
    rpc.get_layers(),
    rpc.get_note_types(),
    rpc.get_connection_layers(),
    rpc.get_relation_kinds(),
    rpc.get_world_config(),
  ])
  if (graph.worldConfig?.id !== packId) return
  graph.nodes = nodes
  graph.layers = layers
  graph.noteTypes = noteTypes
  graph.connectionLayers = connectionLayers
  graph.relationKinds = relationKinds
  graph.worldConfig = world
}
async function apply() {
  const preview = state.value?.source_update
  if (!preview) return
  applying.value = true
  try {
    const resolutions: ConflictResolution[] = preview.conflicts.map(conflict => ({
      path: conflict.path,
      use_incoming: choices.value[conflict.path] ?? false,
    }))
    state.value = await useTauRPC().apply_workspace_update(preview.id, resolutions)
    choices.value = {}
    await reload()
    await refresh()
  } catch (cause) {
    error.value = String(cause)
  } finally {
    applying.value = false
  }
}
watch(
  () => graph.worldConfig?.id,
  () => {
    state.value = null
    void refresh()
  }
)
const timer = setInterval(() => {
  void refresh()
}, 5000)
useEventListener(window, 'focus', () => {
  void refresh()
})
onBeforeUnmount(() => clearInterval(timer))
async function resolve(id: string, useFile: boolean) {
  try {
    state.value = await useTauRPC().resolve_source_conflict(id, useFile)
    conflicts.value = await useTauRPC().get_source_conflicts()
    graph.nodes = await useTauRPC().get_nodes('*')
    error.value = ''
  } catch (cause) {
    error.value = String(cause)
  }
}
</script>
<template>
  <button
    v-if="state?.source_update || state?.source_error || state?.conflicts.length || error"
    class="sync-warning"
    @click="surfaces.open('conflicts')"
  >
    Source changes need attention
  </button>
  <span v-else-if="state?.pending_files" class="sync-warning"
    >Saved locally · {{ state.pending_files }} file writes pending</span
  >
  <OverlayShell
    :open="surfaces.current.value.kind === 'conflicts'"
    title="Source file changes"
    subtitle="Your accepted app content is preserved while you resolve changes."
    @close="surfaces.close()"
    ><div class="conflict-list">
      <p v-if="error" role="alert">{{ error }}</p>
      <p v-if="state?.source_error" role="alert">{{ state.source_error }} Fix the source files, then refresh.</p>
      <template v-if="state?.source_update"
        ><section v-for="conflict in state.source_update.conflicts" :key="conflict.path">
          <h3>{{ conflict.path }}</h3>
          <div class="comparison">
            <div>
              <h4>App version</h4>
              <pre>{{ conflict.local }}</pre>
              <label><input v-model="choices[conflict.path]" type="radio" :value="false" /> Keep app version</label>
            </div>
            <div>
              <h4>Source version</h4>
              <pre>{{ conflict.incoming }}</pre>
              <label><input v-model="choices[conflict.path]" type="radio" :value="true" /> Use source version</label>
            </div>
          </div>
        </section>
        <button
          :disabled="applying || state.source_update.conflicts.some(c => choices[c.path] === undefined)"
          @click="apply"
        >
          Apply resolved changes
        </button></template
      ><template v-else
        ><section v-for="conflict in conflicts" :key="conflict.id">
          <h3>{{ conflict.path }}</h3>
          <p>{{ conflict.error }}</p>
          <div class="comparison">
            <div>
              <h4>App content</h4>
              <pre>{{ conflict.app_content }}</pre>
            </div>
            <div>
              <h4>Source file</h4>
              <pre>{{ conflict.file_content }}</pre>
            </div>
          </div>
          <div class="resolution">
            <button @click="resolve(conflict.id, false)">Keep app version</button
            ><button @click="resolve(conflict.id, true)">Review file changes</button>
          </div>
        </section></template
      ><button @click="refresh">Refresh source files</button>
      <p v-if="!conflicts.length && !state?.source_update && !state?.source_error">All source changes are resolved.</p>
    </div></OverlayShell
  >
</template>
<style scoped>
.sync-warning {
  position: fixed;
  bottom: 110px;
  left: 50%;
  transform: translateX(-50%);
  z-index: 25;
  background: var(--app-overlay-bg);
  color: var(--app-warning, #f5d76e);
  border: 1px solid currentColor;
  padding: 10px 16px;
  border-radius: 6px;
  font-size: 12px;
}
.conflict-list {
  padding: 24px;
}
.conflict-list section {
  margin-bottom: 28px;
}
.conflict-list h3 {
  overflow-wrap: anywhere;
}
.conflict-list p {
  font-size: 13px;
  color: var(--app-text-secondary);
  margin: 10px 0;
}
.comparison {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 20px;
}
.comparison > div {
  min-width: 0;
}
.comparison h4 {
  font-size: 12px;
  color: var(--app-accent);
  margin-bottom: 8px;
}
pre {
  max-height: 360px;
  overflow: auto;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  font-size: 12px;
  padding: 16px;
  background: #070a12;
  border-radius: 6px;
}
.resolution {
  display: flex;
  gap: 12px;
  margin-top: 16px;
}
button {
  padding: 10px 14px;
  border: 1px solid var(--app-overlay-border);
  color: var(--app-accent);
  border-radius: 5px;
}
@media (max-width: 760px) {
  .comparison {
    grid-template-columns: 1fr;
  }
}
</style>
