<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { BookOpen, Pencil, X, MoreHorizontal, ChevronLeft, ChevronRight } from 'lucide-vue-next'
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
      ?.slice(0, 190) ||
    node.value?.content_data?.slice(0, 190) ||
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
</script>

<template>
  <template v-if="node">
    <aside v-if="surfaces.current.value.kind === 'scene'" class="note-summary" aria-label="Selected note">
      <div class="summary-heading">
        <span class="eyebrow">{{ noteType?.name || 'Note' }}</span
        ><button @click="graph.clearSelection()" aria-label="Deselect note"><X :size="15" /></button>
      </div>
      <h2>{{ node.title }}</h2>
      <p>{{ excerpt }}</p>
      <div class="summary-actions">
        <button @click="graph.toggleCenteredNodePanel()"><BookOpen :size="14" />Read</button
        ><button @click="graph.openNodeEditor()" aria-label="Edit"><Pencil :size="14" /></button>
      </div>
    </aside>
    <OverlayShell
      :open="graph.centeredNodePanel"
      :title="node.title"
      width-class="reader-window"
      @close="graph.toggleCenteredNodePanel()"
    >
      <template #actions
        ><div class="reader-tools">
          <button @click="graph.openNodeEditor()" aria-label="Edit this note"><Pencil :size="16" /></button>
          <button @click="toolsOpen = !toolsOpen" :aria-expanded="toolsOpen" aria-label="Note tools">
            <MoreHorizontal :size="18" />
          </button>
          <div v-if="toolsOpen" class="tools-menu">
            <button @click="selectTool('connections')">Connections</button
            ><button @click="selectTool('learning')">Learning</button
            ><button @click="selectTool('reviews')">Review history</button>
          </div>
        </div></template
      >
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
            <h2>Connections</h2>
            <p v-if="!node.connections.length">No connections yet.</p>
            <button v-for="edge in node.connections" :key="edge.id" @click="navigate(edge.target_id)">
              <span>{{ edge.directed ? (edge.outgoing ? '→' : '←') : '↔' }} {{ edge.edge_type }}</span
              ><strong>{{ graph.nodes.find(item => item.id === edge.target_id)?.title || 'Related note' }}</strong>
            </button>
          </div>
        </div>
        <footer class="reader-footer">
          <button
            :disabled="!tool && pageIndex === 0"
            @click="tool ? (tool = null) : step(-1)"
            aria-label="Previous page"
          >
            <ChevronLeft :size="18" /></button
          ><label
            ><select
              v-if="!tool"
              :value="pageIndex"
              @change="pageIndex = Number(($event.target as HTMLSelectElement).value)"
            >
              <option v-for="(_, index) in Array(pageCount)" :key="index" :value="index">
                {{ node.pages[index]?.title || legacyPages[index]?.label || 'Overview' }}
              </option></select
            ><button v-else @click="tool = null">Return to reading</button
            ><span>{{ tool ? tool : pageIndex + 1 + ' / ' + pageCount }}</span></label
          ><button :disabled="Boolean(tool) || pageIndex >= pageCount - 1" @click="step(1)" aria-label="Next page">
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
  right: 24px;
  top: 68px;
  width: 280px;
  max-width: calc(100vw - 32px);
  padding: 20px;
  background: var(--app-overlay-bg);
  border: 1px solid var(--app-overlay-border);
  border-radius: 10px;
  z-index: 12;
  box-shadow: 0 10px 32px #0005;
}
.summary-heading {
  display: flex;
  justify-content: space-between;
  align-items: center;
}
.eyebrow {
  font-size: 11px;
  color: var(--app-text-secondary);
  letter-spacing: 0.08em;
  text-transform: uppercase;
}
.note-summary h2 {
  margin: 14px 0 8px;
  font-size: 19px;
}
.note-summary p {
  color: var(--app-text-secondary);
  line-height: 1.6;
  font-size: 13px;
  overflow-wrap: anywhere;
  max-height: 100px;
  overflow: hidden;
}
.summary-actions {
  display: flex;
  gap: 14px;
  margin-top: 16px;
}
.summary-actions button {
  display: flex;
  gap: 6px;
  align-items: center;
  color: var(--app-accent);
  font-size: 12px;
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
  background: var(--app-overlay-bg);
  border: 1px solid var(--app-overlay-border);
  z-index: 4;
  border-radius: 6px;
}
.tools-menu button {
  text-align: left;
  padding: 10px;
  font-size: 12px;
}
.tools-menu button:hover {
  color: var(--app-accent);
}
.connection-list {
  max-width: 680px;
  margin: auto;
}
.connection-list button {
  display: flex;
  flex-direction: column;
  gap: 8px;
  text-align: left;
  padding: 14px 0;
  width: 100%;
  border-bottom: 1px solid var(--app-overlay-border);
}
.connection-list span {
  font-size: 12px;
  color: var(--app-text-secondary);
}
:global(.reader-window) {
  width: min(920px, calc(100vw - 32px)) !important;
  height: min(88dvh, 900px) !important;
}
:global(.reader-window .overlay-body) {
  overflow: hidden;
}
@media (max-width: 800px) {
  .note-summary {
    top: 68px;
    transform: none;
    right: 16px;
    width: 260px;
  }
  .reader-content {
    padding: 22px;
  }
}
</style>
