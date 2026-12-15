<script setup lang="ts">
import { computed, ref } from 'vue'
import { Plus, Sparkles } from 'lucide-vue-next'
import { useOrganizationControls } from '@/features/explorer/organizationControls'
import { relationStyle } from '@/scene/projection/relationStyle'
import { useGraphStore } from '@/stores/graph'
import { useSurfaces } from '@/app/shell/surfaces'

const graph = useGraphStore()
const organization = useOrganizationControls()
const surfaces = useSurfaces()

const title = ref('')
const adding = ref(false)
const addingPerspective = ref(false)
const perspectiveName = ref('')
const perspectiveDescription = ref('')
const perspectiveColor = ref('#5DE8F5')
const error = ref('')

const rootNodes = computed(() => graph.hierarchy.roots)

function toggleLayer(id: string) {
  graph.activeLayerIds = graph.activeLayerIds.includes(id)
    ? graph.activeLayerIds.filter(value => value !== id)
    : [...graph.activeLayerIds, id]
}

async function createNote() {
  const layerId = graph.activeLayerId || graph.layers[0]?.id
  if (!layerId || !title.value.trim()) return
  error.value = ''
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

async function createPerspective() {
  if (!perspectiveName.value.trim()) return
  error.value = ''
  try {
    await graph.upsertPerspective({
      id: null,
      name: perspectiveName.value.trim(),
      description: perspectiveDescription.value.trim(),
      display_order: graph.connectionLayers.length,
      layout_mode: 'cluster',
      style: {
        color: perspectiveColor.value,
        shape: 'arc',
        width: 2.3,
        arcHeight: 1.3,
        dashSize: 0,
        gapSize: 0.18,
        opacity: 0.96,
      },
    })
    perspectiveName.value = ''
    perspectiveDescription.value = ''
    addingPerspective.value = false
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
      <div class="quick-actions">
        <button class="new-note" @click="adding = !adding"><Plus :size="13" /> Add note</button>
        <button class="new-note" @click="addingPerspective = !addingPerspective">
          <Sparkles :size="13" /> Perspective
        </button>
      </div>

      <form v-if="adding" @submit.prevent="createNote">
        <input v-model="title" type="text" autofocus placeholder="What is this note about?" aria-label="New note title" />
        <button :disabled="!title.trim()">Create{{ graph.focusRootNodeId ? ' inside level' : '' }}</button>
      </form>

      <form v-if="addingPerspective" @submit.prevent="createPerspective">
        <input v-model="perspectiveName" type="text" placeholder="Perspective name (e.g. Causal Flow)" />
        <input v-model="perspectiveDescription" type="text" placeholder="What does this lens highlight?" />
        <div class="color-row">
          <label>Color <input v-model="perspectiveColor" type="color" /></label>
          <button :disabled="!perspectiveName.trim()">Save lens</button>
        </div>
      </form>

      <details v-if="rootNodes.length" open>
        <summary>
          Levels (L0) <span>{{ rootNodes.length }}</span>
        </summary>
        <div class="root-list">
          <button
            v-for="root in rootNodes"
            :key="root.id"
            :class="['root-item', { active: graph.focusRootNodeId === root.id }]"
            @click="graph.focusNote(root.id)"
          >
            <span>{{ root.title }}</span>
            <small>{{ graph.hierarchy.childrenById.get(root.id)?.length ?? 0 }}</small>
          </button>
        </div>
      </details>

      <details open>
        <summary>
          Layers <span>{{ graph.activeLayerIds.length }} / {{ graph.layers.length }}</span>
        </summary>
        <div class="layer-list">
          <label v-for="layer in graph.layers" :key="layer.id">
            <input
              type="checkbox"
              :checked="graph.activeLayerIds.includes(layer.id)"
              @change="toggleLayer(layer.id)"
            />{{ layer.name }}
          </label>
          <button @click="graph.activeLayerIds = graph.layers.map(layer => layer.id)">Show all layers</button>
        </div>
      </details>

      <label class="structure-control">
        <input type="checkbox" v-model="organization.showStructure.value" />System links
      </label>

      <details open>
        <summary>
          Perspectives <span>{{ graph.activeConnectionLayerIds.length }}</span>
        </summary>
        <div class="layer-list">
          <div
            v-for="layer in graph.connectionLayers"
            :key="layer.id"
            class="perspective-row"
            @dblclick.prevent="graph.setConnectionLayerSelection([layer.id])"
            title="Double-click to isolate this perspective"
          >
            <label>
              <input
                type="checkbox"
                :checked="graph.activeConnectionLayerIds.includes(layer.id)"
                @change="graph.toggleConnectionLayer(layer.id)"
              />
              <svg width="32" height="14" aria-hidden="true">
                <path
                  :d="relationStyle(layer).shape === 'straight' ? 'M1 7 L31 7' : 'M1 11 Q16 -4 31 11'"
                  fill="none"
                  :stroke="relationStyle(layer).color"
                  :stroke-width="relationStyle(layer).width"
                  :stroke-dasharray="relationStyle(layer).dashSize ? '4 3' : undefined"
                />
              </svg>
              <span>{{ layer.name }}</span>
            </label>
            <p v-if="layer.description" class="perspective-desc">{{ layer.description }}</p>
          </div>
          <div class="layer-buttons">
            <button @click="graph.setConnectionLayerSelection(graph.connectionLayers.map(layer => layer.id))">
              All relations
            </button>
            <button @click="graph.setConnectionLayerSelection([])">Hide relations</button>
          </div>
          <small>Click to combine · double-click to isolate<br />[ / ] layers · , / . perspectives</small>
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
  top: 14px;
  left: 14px;
  width: 248px;
  max-height: calc(100vh - 140px);
  overflow: auto;
  z-index: 15;
  background: var(--app-overlay-bg);
  border: 1px solid var(--app-overlay-border);
  border-radius: 10px;
  padding: 10px 12px;
  color: var(--app-text-primary);
  font-size: 12px;
  box-shadow: 0 10px 28px rgba(0, 0, 0, 0.45);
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
.quick-actions {
  display: flex;
  gap: 6px;
  margin-top: 6px;
}
.new-note {
  flex: 1;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 7px 8px;
  border: 1px solid var(--app-overlay-border);
  border-radius: 6px;
  color: var(--app-accent);
  text-align: left;
}
.root-list {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding: 4px 0 8px;
}
.root-item {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 5px 8px;
  border-radius: 5px;
  text-align: left;
  color: var(--app-text-primary);
}
.root-item:hover,
.root-item.active {
  background: color-mix(in srgb, var(--app-accent) 12%, transparent);
  color: var(--app-accent);
}
.root-item small {
  color: var(--app-text-secondary);
  font-size: 11px;
}
small {
  line-height: 1.6;
}
details {
  border-top: 1px solid var(--app-overlay-border);
  margin-top: 8px;
}
summary {
  padding: 10px 4px;
  cursor: pointer;
}
summary span {
  float: right;
  color: var(--app-text-secondary);
}
.layer-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 6px 4px 10px;
}
.perspective-row {
  display: flex;
  flex-direction: column;
  gap: 3px;
}
.perspective-desc {
  font-size: 11px;
  color: var(--app-text-secondary);
  opacity: 0.8;
  padding-left: 22px;
  line-height: 1.4;
}
.layer-list label {
  display: flex;
  align-items: center;
  gap: 8px;
}
.layer-buttons {
  display: flex;
  justify-content: space-between;
  gap: 8px;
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
  margin: 10px 0;
  padding: 10px;
  background: rgba(11, 15, 23, 0.55);
  border: 1px solid var(--app-overlay-border);
  border-radius: 8px;
}
form input:not([type='color']) {
  width: 100%;
  font-size: 12px;
}
.color-row {
  display: flex;
  justify-content: space-between;
  align-items: center;
}
.color-row input[type='color'] {
  width: 32px;
  height: 22px;
  padding: 0;
  border: none;
}
form button {
  color: var(--app-accent);
  text-align: right;
}
</style>
