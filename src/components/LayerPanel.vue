<script setup lang="ts">
import { ref } from 'vue'
import { useOrganizationControls } from '@/features/explorer/organizationControls'
import { relationStyle } from '@/scene/projection/relationStyle'
import { useGraphStore } from '@/stores/graph'
import { useSurfaces } from '@/app/shell/surfaces'
const graph = useGraphStore()
const organization = useOrganizationControls()
const surfaces = useSurfaces()
const title = ref('')
const adding = ref(false)
const error = ref('')
function toggleLayer(id: string) {
  graph.activeLayerIds = graph.activeLayerIds.includes(id)
    ? graph.activeLayerIds.filter(value => value !== id)
    : [...graph.activeLayerIds, id]
}
async function createNote() {
  const layerId = graph.activeLayerId || graph.layers[0]?.id
  if (!layerId || !title.value.trim()) return
  try {
    const node = await graph.createNode({
      title: title.value.trim(),
      layer_id: layerId,
      parent_node_id: graph.focusRootNodeId,
      node_type: 'concept',
      note_type_id: graph.noteTypes.find(type => type.is_default)?.id || graph.noteTypes[0]?.id || null,
      note_fields: {},
      content_data: null,
      tags: [],
      weight: 1,
    })
    graph.selectNode(node.id)
    title.value = ''
    adding.value = false
    graph.openNodeEditor()
  } catch (cause) {
    error.value = String(cause)
  }
}
</script>
<template>
  <aside v-if="surfaces.current.value.kind === 'scene'" class="layer-panel" aria-label="World organization">
    <button
      class="organization-toggle"
      :aria-expanded="organization.panelOpen.value"
      @click="organization.panelOpen.value = !organization.panelOpen.value"
    >
      Layers & relations <span>{{ graph.activeConnectionLayerIds.length }} / {{ graph.connectionLayers.length }}</span>
    </button>
    <section v-if="organization.panelOpen.value">
      <button class="new-note" @click="adding = !adding">＋ Add note</button>
      <form v-if="adding" @submit.prevent="createNote">
        <input v-model="title" autofocus placeholder="What is this note about?" aria-label="New note title" /><button
          :disabled="!title.trim()"
        >
          Create
        </button>
      </form>
      <details open>
        <summary>
          Layers <span>{{ graph.activeLayerIds.length }} / {{ graph.layers.length }}</span>
        </summary>
        <div class="layer-list">
          <label v-for="layer in graph.layers" :key="layer.id"
            ><input
              type="checkbox"
              :checked="graph.activeLayerIds.includes(layer.id)"
              @change="toggleLayer(layer.id)"
            />{{ layer.name }}</label
          ><button @click="graph.activeLayerIds = graph.layers.map(layer => layer.id)">Show all layers</button>
        </div>
      </details>
      <label class="structure-control"
        ><input type="checkbox" v-model="organization.showStructure.value" />System links</label
      >
      <details open>
        <summary>
          Relations <span>{{ graph.activeConnectionLayerIds.length }}</span>
        </summary>
        <div class="layer-list">
          <label
            v-for="layer in graph.connectionLayers"
            :key="layer.id"
            @dblclick.prevent="graph.setConnectionLayerSelection([layer.id])"
            title="Double-click to isolate this relation layer"
            ><input
              type="checkbox"
              :checked="graph.activeConnectionLayerIds.includes(layer.id)"
              @change="graph.toggleConnectionLayer(layer.id)"
            /><svg width="38" height="14" aria-hidden="true">
              <path
                :d="relationStyle(layer).shape === 'straight' ? 'M1 7 L37 7' : 'M1 11 Q19 -5 37 11'"
                fill="none"
                :stroke="relationStyle(layer).color"
                :stroke-width="relationStyle(layer).width"
                :stroke-dasharray="relationStyle(layer).dashSize ? '4 3' : undefined"
              /></svg
            >{{ layer.name }}</label
          ><button @click="graph.setConnectionLayerSelection(graph.connectionLayers.map(layer => layer.id))">
            All relations
          </button>
          <button @click="graph.setConnectionLayerSelection([])">Hide relations</button>
          <small>Click to combine · double-click to isolate<br />[ / ] layers · , / . relations</small>
        </div>
      </details>
      <p v-if="!graph.activeLayerIds.length" class="empty">
        All layers hidden.
        <button @click="graph.activeLayerIds = graph.layers.map(layer => layer.id)">Show notes</button>
      </p>
      <p v-if="error" role="alert">{{ error }}</p>
    </section>
  </aside>
</template>
<style scoped>
.structure-control {
  display: flex;
  gap: 10px;
  align-items: center;
  padding: 10px 4px;
}
.layer-panel {
  position: fixed;
  top: 24px;
  left: 24px;
  width: 250px;
  max-height: 60vh;
  overflow: auto;
  z-index: 15;
  background: var(--app-overlay-bg);
  border: 1px solid var(--app-overlay-border);
  border-radius: 10px;
  padding: 12px;
  color: var(--app-text-secondary);
  font-size: 12px;
}
.organization-toggle {
  width: 100%;
  text-align: left;
  color: var(--app-accent);
  padding: 6px 2px;
}
.organization-toggle span {
  float: right;
  color: var(--app-text-secondary);
}
small {
  line-height: 1.7;
}
.new-note {
  width: 100%;
  padding: 10px;
  color: var(--app-accent);
  text-align: left;
}
details {
  border-top: 1px solid var(--app-overlay-border);
  margin-top: 8px;
}
summary {
  padding: 12px 4px;
  cursor: pointer;
}
summary span {
  float: right;
  color: var(--app-text-secondary);
}
.layer-list {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 8px 4px 12px;
}
.layer-list label {
  display: flex;
  align-items: center;
  gap: 10px;
}
.layer-list button,
.empty button {
  color: var(--app-accent);
  text-align: left;
}
.empty {
  padding: 12px 4px;
  line-height: 1.6;
}
form {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin-bottom: 12px;
}
form input {
  padding: 8px;
  width: 100%;
  border: 1px solid var(--app-overlay-border);
  border-radius: 4px;
}
form button {
  color: var(--app-accent);
  text-align: right;
}
</style>
