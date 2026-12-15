<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import {
  BookOpen,
  Pencil,
  X,
  MoreHorizontal,
  ChevronLeft,
  ChevronRight,
  Plus,
  GitFork,
  Layers,
} from 'lucide-vue-next'
import OverlayShell from '@/components/ui/OverlayShell.vue'
import NoteTypePageRenderer from '@/components/node/NoteTypePageRenderer.vue'
import AnkiCardPageRenderer from '@/components/node/AnkiCardPageRenderer.vue'
import NodeLearningPage from '@/components/node/NodeLearningPage.vue'
import NodeHistoryPage from '@/components/node/NodeHistoryPage.vue'
import DocumentPages from '@/features/reader/DocumentPages.vue'
import { parseLayout, inferFallbackContentPages, type LayoutPage } from '@/components/node/layout'
import { useGraphStore } from '@/stores/graph'
import { useSurfaces } from '@/app/shell/surfaces'

const graph = useGraphStore()
const surfaces = useSurfaces()
const node = computed(() => graph.selectedNode)
const noteType = computed(() => graph.noteTypes.find(type => type.id === node.value?.note_type_id) ?? null)
const pageIndex = ref(0)
const toolsOpen = ref(false)
const tool = ref<'learning' | 'reviews' | 'connections' | null>(null)
const pageMemory = new Map<string, number>()

// Inline authoring state inside the non-blocking spatial drawer
const addingChild = ref(false)
const childTitle = ref('')
const addingConnection = ref(false)
const connectTargetId = ref('')
const connectPerspectiveId = ref('')
const connectEdgeType = ref('Explains')
const connectRationale = ref('')
const drawerError = ref('')

const levelDepth = computed(() => (node.value ? (graph.hierarchy.depthById.get(node.value.id) ?? node.value.depth ?? 0) : 0))
const parentNodes = computed(() =>
  node.value
    ? node.value.parent_node_ids
        .map(id => graph.hierarchy.byId.get(id))
        .filter((item): item is NonNullable<typeof item> => Boolean(item))
    : []
)
const childNodes = computed(() => (node.value ? (graph.hierarchy.childrenById.get(node.value.id) ?? []) : []))
const perspectiveGroups = computed(() => (node.value ? graph.hierarchy.groupedConnections(node.value) : []))
const connectCandidates = computed(() =>
  node.value ? graph.nodes.filter(candidate => candidate.id !== node.value!.id) : []
)

const legacyPages = computed<LayoutPage[]>(() => {
  if (!node.value) return []
  const authored =
    parseLayout(noteType.value).pages?.filter(page => !page.kind || page.kind === 'content' || page.kind === 'card') ??
    []
  return authored.length ? authored : inferFallbackContentPages(node.value, new Map())
})
const pageCount = computed(() => node.value?.pages.length || legacyPages.value.length || 1)
const authoredPage = computed(() => node.value?.pages[pageIndex.value])
const legacyPage = computed(() => legacyPages.value[pageIndex.value])
const excerpt = computed(
  () =>
    Object.values(node.value?.note_fields ?? {})
      .find(value => value?.trim())
      ?.slice(0, 220) ||
    node.value?.content_data?.slice(0, 220) ||
    ''
)
const reviewEvents = computed(() => graph.reviewEvents.filter(event => event.node_id === node.value?.id))

watch(
  () => node.value?.id,
  (id, previous) => {
    if (previous) pageMemory.set(previous, pageIndex.value)
    pageIndex.value = Math.min(id ? (pageMemory.get(id) ?? 0) : 0, pageCount.value - 1)
    tool.value = null
    toolsOpen.value = false
    addingChild.value = false
    addingConnection.value = false
    drawerError.value = ''
    if (!connectPerspectiveId.value && graph.connectionLayers[0]) {
      connectPerspectiveId.value = graph.connectionLayers[0].id
    }
  }
)

function selectTool(value: 'connections' | 'learning' | 'reviews') {
  tool.value = value
  toolsOpen.value = false
}
function step(delta: number) {
  pageIndex.value = Math.max(0, Math.min(pageCount.value - 1, pageIndex.value + delta))
  tool.value = null
}
function navigate(id: string) {
  graph.focusNote(id)
  tool.value = null
}
function schedule(value: string | null) {
  return value ? new Date(Number(value) * 1000).toLocaleString() : 'Not scheduled'
}

async function createChildNote() {
  if (!node.value || !childTitle.value.trim()) return
  const layerId = graph.activeLayerId || graph.layers[0]?.id
  if (!layerId) return
  drawerError.value = ''
  try {
    await graph.createNode({
      title: childTitle.value.trim(),
      layer_id: layerId,
      parent_node_id: node.value.id,
      node_type: 'concept',
      note_type_id: graph.noteTypes.find(type => type.is_default)?.id || graph.noteTypes[0]?.id || null,
      note_fields: {},
      content_data: null,
      tags: [],
      weight: 1,
    })
    childTitle.value = ''
    addingChild.value = false
    await graph.loadNodes(layerId)
    graph.focusNote(node.value.id)
  } catch (cause) {
    drawerError.value = String(cause)
  }
}

async function createPerspectiveConnection() {
  if (!node.value || !connectTargetId.value) return
  drawerError.value = ''
  try {
    await graph.connectNotes({
      source_id: node.value.id,
      target_id: connectTargetId.value,
      edge_type: connectEdgeType.value.trim() || 'Explains',
      relation_id: null,
      perspective_id: connectPerspectiveId.value || graph.activeConnectionLayerIds[0] || null,
      rationale: connectRationale.value.trim() || null,
      weight: 1.0,
    })
    connectTargetId.value = ''
    connectRationale.value = ''
    addingConnection.value = false
  } catch (cause) {
    drawerError.value = String(cause)
  }
}
</script>

<template>
  <template v-if="node">
    <aside v-if="surfaces.current.value.kind === 'scene'" class="note-summary" aria-label="Selected note">
      <div class="summary-heading">
        <span class="eyebrow">
          <Layers :size="12" /> Level {{ levelDepth }} · {{ noteType?.name || 'Note' }}
        </span>
        <div class="heading-controls">
          <button
            v-if="graph.focusViewActive"
            class="up-pill"
            @click="graph.goWorldOverview()"
            title="Return to top-level overview (Esc / Backspace)"
          >
            All top levels
          </button>
          <button @click="graph.clearSelection()" aria-label="Deselect note"><X :size="15" /></button>
        </div>
      </div>

      <h2>{{ node.title }}</h2>
      <p v-if="excerpt" class="summary-excerpt">{{ excerpt }}</p>

      <div class="summary-actions">
        <button class="primary-btn" @click="graph.toggleCenteredNodePanel()"><BookOpen :size="14" />Read</button>
        <button @click="graph.openNodeEditor()" aria-label="Edit"><Pencil :size="14" /> Edit</button>
        <button @click="addingChild = !addingChild" title="Add a deeper child note inside this level">
          <Plus :size="14" /> Child
        </button>
        <button @click="addingConnection = !addingConnection" title="Connect to another note under a perspective">
          <GitFork :size="14" /> Connect
        </button>
      </div>

      <form v-if="addingChild" class="inline-form" @submit.prevent="createChildNote">
        <input v-model="childTitle" type="text" placeholder="New child concept title…" aria-label="New child title" />
        <button :disabled="!childTitle.trim()">Add to Level {{ levelDepth + 1 }}</button>
      </form>

      <form v-if="addingConnection" class="inline-form" @submit.prevent="createPerspectiveConnection">
        <select v-model="connectTargetId" aria-label="Target note">
          <option value="" disabled>Connect to note…</option>
          <option v-for="candidate in connectCandidates" :key="candidate.id" :value="candidate.id">
            {{ candidate.title }}
          </option>
        </select>
        <select v-model="connectPerspectiveId" aria-label="Perspective">
          <option v-for="p in graph.connectionLayers" :key="p.id" :value="p.id">{{ p.name }}</option>
        </select>
        <input v-model="connectEdgeType" type="text" placeholder="Relation (e.g. Explains, Contrasts)" />
        <textarea v-model="connectRationale" rows="2" placeholder="Why do they connect from this perspective?" />
        <button :disabled="!connectTargetId">Create connection</button>
      </form>

      <p v-if="drawerError" class="drawer-error" role="alert">{{ drawerError }}</p>

      <div v-if="parentNodes.length || childNodes.length" class="drawer-section">
        <div v-if="parentNodes.length" class="chip-row">
          <span class="section-label">Part of:</span>
          <button v-for="parent in parentNodes" :key="parent.id" class="level-chip" @click="navigate(parent.id)">
            {{ parent.title }}
          </button>
        </div>
        <div v-if="childNodes.length" class="chip-row">
          <span class="section-label">Level {{ levelDepth + 1 }} ({{ childNodes.length }}):</span>
          <button v-for="child in childNodes" :key="child.id" class="level-chip" @click="navigate(child.id)">
            {{ child.title }}
          </button>
        </div>
      </div>

      <div v-if="perspectiveGroups.length" class="drawer-section">
        <span class="section-label">Perspectives</span>
        <div v-for="group in perspectiveGroups" :key="group.perspectiveId" class="perspective-group">
          <div class="perspective-header">
            <span
              class="perspective-dot"
              :style="{ background: group.perspective?.style?.color || '#5DE8F5' }"
            />
            <strong>{{ group.perspective?.name || 'General' }}</strong>
          </div>
          <button
            v-for="item in group.edges"
            :key="item.edge.id"
            class="edge-card"
            @click="navigate(item.edge.target_id)"
          >
            <div class="edge-card-top">
              <span class="edge-kind">
                {{ item.edge.directed ? (item.edge.outgoing ? '→' : '←') : '↔' }} {{ item.edge.edge_type }}
              </span>
              <strong>{{ item.neighbor?.title || 'Related note' }}</strong>
            </div>
            <p v-if="item.edge.rationale" class="edge-rationale">{{ item.edge.rationale }}</p>
          </button>
        </div>
      </div>
    </aside>

    <OverlayShell
      :open="graph.centeredNodePanel"
      :title="node.title"
      width-class="reader-window"
      @close="graph.toggleCenteredNodePanel()"
    >
      <template #actions>
        <div class="reader-tools">
          <button @click="graph.openNodeEditor()" aria-label="Edit this note"><Pencil :size="16" /></button>
          <button @click="toolsOpen = !toolsOpen" :aria-expanded="toolsOpen" aria-label="Note tools">
            <MoreHorizontal :size="18" />
          </button>
          <div v-if="toolsOpen" class="tools-menu">
            <button @click="selectTool('connections')">Connections</button>
            <button @click="selectTool('learning')">Learning</button>
            <button @click="selectTool('reviews')">Review history</button>
          </div>
        </div>
      </template>
      <div class="reader-layout">
        <div class="reader-content" :key="node.id + ':' + pageIndex + ':' + tool">
          <DocumentPages v-if="!tool && authoredPage" :node="node" :page="authoredPage" @navigate="navigate" />
          <AnkiCardPageRenderer
            v-else-if="!tool && legacyPage?.kind === 'card'"
            :node="node"
            :note-type="noteType"
            :card-slot="legacyPage.card_slot || 'split'"
          />
          <NoteTypePageRenderer v-else-if="!tool" :node="node" :note-type="noteType" :active-page-id="legacyPage?.id" />
          <NodeLearningPage
            v-else-if="tool === 'learning'"
            :status-label="node.progress_status"
            :status-class="'status-' + node.progress_status"
            :review-count="node.progress_review_count"
            :streak="node.progress_streak"
            :next-review-label="schedule(node.progress_next_review_at)"
            :scheduler-key="node.progress_scheduler_key"
            :last-reviewed-label="schedule(node.progress_last_reviewed_at)"
            :learned="node.learned"
            @review="graph.reviewNode(node.id, $event)"
            @set-status="graph.setNodeProgressStatus(node.id, $event)"
            @toggle-learned="graph.markLearned(node.id, !node.learned)"
          />
          <NodeHistoryPage v-else-if="tool === 'reviews'" :events="reviewEvents" :format-schedule="schedule" />
          <div v-else class="connection-list">
            <h2>Connections by perspective</h2>
            <p v-if="!perspectiveGroups.length">No connections yet.</p>
            <div v-for="group in perspectiveGroups" :key="group.perspectiveId" class="reader-perspective-group">
              <h3>{{ group.perspective?.name || 'General' }}</h3>
              <p v-if="group.perspective?.description" class="reader-perspective-desc">
                {{ group.perspective.description }}
              </p>
              <button v-for="item in group.edges" :key="item.edge.id" @click="navigate(item.edge.target_id)">
                <span>{{ item.edge.directed ? (item.edge.outgoing ? '→' : '←') : '↔' }} {{ item.edge.edge_type }}</span>
                <strong>{{ item.neighbor?.title || 'Related note' }}</strong>
                <small v-if="item.edge.rationale">{{ item.edge.rationale }}</small>
              </button>
            </div>
          </div>
        </div>
        <footer class="reader-footer">
          <button
            :disabled="!tool && pageIndex === 0"
            @click="tool ? (tool = null) : step(-1)"
            aria-label="Previous page"
          >
            <ChevronLeft :size="18" />
          </button>
          <label>
            <select
              v-if="!tool"
              :value="pageIndex"
              @change="pageIndex = Number(($event.target as HTMLSelectElement).value)"
            >
              <option v-for="(_, index) in Array(pageCount)" :key="index" :value="index">
                {{ node.pages[index]?.title || legacyPages[index]?.label || 'Overview' }}
              </option>
            </select>
            <button v-else @click="tool = null">Return to reading</button>
            <span>{{ tool ? tool : pageIndex + 1 + ' / ' + pageCount }}</span>
          </label>
          <button :disabled="Boolean(tool) || pageIndex >= pageCount - 1" @click="step(1)" aria-label="Next page">
            <ChevronRight :size="18" />
          </button>
        </footer>
      </div>
    </OverlayShell>
  </template>
</template>

<style scoped>
.note-summary {
  position: fixed;
  right: 14px;
  top: 58px;
  width: min(332px, calc(100vw - 290px));
  max-width: calc(100vw - 28px);
  max-height: calc(100vh - 156px);
  overflow: auto;
  padding: 16px;
  background: var(--app-overlay-bg);
  border: 1px solid var(--app-overlay-border);
  border-radius: 12px;
  z-index: 12;
  box-shadow: 0 12px 36px rgba(0, 0, 0, 0.5);
  color: var(--app-text-primary);
}
.summary-heading {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 8px;
}
.heading-controls {
  display: flex;
  align-items: center;
  gap: 6px;
}
.up-pill {
  padding: 3px 8px;
  border-radius: 999px;
  font-size: 11px;
  border: 1px solid var(--app-overlay-border);
  color: var(--app-accent);
  background: var(--app-surface-raised);
}
.eyebrow {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: 11px;
  color: var(--app-accent);
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.note-summary h2 {
  margin: 10px 0 6px;
  font-size: 19px;
}
.summary-excerpt {
  color: var(--app-text-secondary);
  line-height: 1.55;
  font-size: 13px;
  overflow-wrap: anywhere;
}
.summary-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 12px;
}
.summary-actions button {
  display: inline-flex;
  gap: 5px;
  align-items: center;
  padding: 5px 9px;
  border: 1px solid var(--app-overlay-border);
  border-radius: 6px;
  color: var(--app-text-secondary);
  font-size: 12px;
}
.summary-actions button:hover,
.summary-actions .primary-btn {
  color: var(--app-accent);
  border-color: color-mix(in srgb, var(--app-accent) 45%, transparent);
}
.inline-form {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin-top: 12px;
  padding: 10px;
  background: rgba(11, 15, 23, 0.55);
  border: 1px solid var(--app-overlay-border);
  border-radius: 8px;
}
.inline-form input,
.inline-form select,
.inline-form textarea {
  width: 100%;
  font-size: 12px;
}
.inline-form button {
  align-self: flex-end;
  color: var(--app-accent);
  font-size: 12px;
}
.drawer-error {
  margin-top: 8px;
  font-size: 12px;
  color: #ff7b86;
}
.drawer-section {
  margin-top: 14px;
  padding-top: 12px;
  border-top: 1px solid var(--app-overlay-border);
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.section-label {
  font-size: 11px;
  text-transform: uppercase;
  letter-spacing: 0.06em;
  color: var(--app-text-secondary);
}
.chip-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
}
.level-chip {
  padding: 3px 8px;
  border-radius: 999px;
  font-size: 11px;
  background: color-mix(in srgb, var(--app-accent) 10%, transparent);
  color: var(--app-accent);
}
.perspective-group {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.perspective-header {
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: 12px;
}
.perspective-dot {
  width: 8px;
  height: 8px;
  border-radius: 999px;
}
.edge-card {
  text-align: left;
  padding: 8px 10px;
  border-radius: 7px;
  border: 1px solid var(--app-overlay-border);
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.edge-card:hover {
  border-color: var(--app-accent);
}
.edge-card-top {
  display: flex;
  justify-content: space-between;
  gap: 8px;
  font-size: 12px;
}
.edge-kind {
  color: var(--app-accent);
  font-size: 11px;
}
.edge-rationale {
  font-size: 11px;
  color: var(--app-text-secondary);
  line-height: 1.45;
}
.reader-layout {
  height: 100%;
  display: flex;
  flex-direction: column;
  min-height: 0;
}
.reader-content {
  flex: 1;
  overflow: auto;
  padding: 32px 40px;
  min-height: 0;
}
.reader-footer {
  padding: 12px 24px;
  border-top: 1px solid var(--app-overlay-border);
  display: flex;
  justify-content: space-between;
  align-items: center;
}
.reader-footer label {
  display: flex;
  align-items: center;
  gap: 12px;
  font-size: 12px;
}
.reader-footer span {
  color: var(--app-text-secondary);
}
.reader-footer button:disabled {
  opacity: 0.25;
}
.reader-tools {
  position: relative;
  display: flex;
  gap: 18px;
}
.tools-menu {
  position: absolute;
  right: 0;
  top: 32px;
  width: 180px;
  padding: 8px;
  display: flex;
  flex-direction: column;
  gap: 4px;
  background: var(--app-overlay-bg);
  border: 1px solid var(--app-overlay-border);
  border-radius: 6px;
}
.tools-menu button {
  text-align: left;
  padding: 10px;
}
.connection-list {
  display: flex;
  flex-direction: column;
  gap: 14px;
  max-width: 720px;
  margin: auto;
}
.reader-perspective-group {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.reader-perspective-desc {
  font-size: 12px;
  color: var(--app-text-secondary);
}
.connection-list button {
  display: flex;
  flex-wrap: wrap;
  justify-content: space-between;
  gap: 8px;
  padding: 12px 0;
  border-bottom: 1px solid var(--app-overlay-border);
  text-align: left;
}
.connection-list small {
  width: 100%;
  color: var(--app-text-secondary);
}
.connection-list span {
  color: var(--app-accent);
  font-size: 12px;
}
</style>
