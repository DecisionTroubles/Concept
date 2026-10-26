<script setup lang="ts">
import { computed, defineAsyncComponent, onBeforeUnmount, ref, watch, toRaw } from 'vue'
import { useEventListener } from '@vueuse/core'
import OverlayShell from '@/components/ui/OverlayShell.vue'
import NoteTypePageRenderer from '@/components/node/NoteTypePageRenderer.vue'
import DocumentPages from '@/features/reader/DocumentPages.vue'
import { open } from '@tauri-apps/plugin-dialog'
import { useTauRPC } from '@/composables/useTauRPC'
import { useGraphStore } from '@/stores/graph'
import type { Node, NodeDocumentInput, NotePage, ContentBlock } from '@/bindings'
import { useSurfaces } from '@/app/shell/surfaces'
const surfaces = useSurfaces()
const MarkdownEditor = defineAsyncComponent(() => import('@/shared/ui/MarkdownEditor.vue'))
const graph = useGraphStore()
const draft = ref<NodeDocumentInput | null>(null)
const original = ref('')
const activeTab = ref<'content' | 'pages' | 'organization'>('content')
const preview = ref(false)
const status = ref('')
const busy = ref(false)
const closeChoice = ref(false)
const conflict = ref(false)
const members = ref<string[]>([])
const memberQuery = ref('')
const previewPage = ref(0)
const blockKind = ref<
  'markdown' | 'code' | 'callout' | 'field' | 'noteLink' | 'image' | 'audio' | 'video' | 'relations'
>('markdown')
const copyDestination = ref('')
const copyChildren = ref(true)
let timer: ReturnType<typeof setTimeout> | undefined
let generation = 0
const draftNode = ref<Node | null>(null)
function setTab(tab: 'content' | 'pages' | 'organization') {
  activeTab.value = tab
  preview.value = false
}
function contentFingerprint(value: NodeDocumentInput) {
  const { request_id: _request, expected_revision: _revision, ...content } = value
  return JSON.stringify(content)
}
const dirty = computed(() => draft.value !== null && contentFingerprint(draft.value) !== original.value)
const removeLeaveGuard = surfaces.beforeLeave('editor', () => {
  if (!dirty.value) return true
  closeChoice.value = true
  return false
})
onBeforeUnmount(removeLeaveGuard)
function continueEditing() {
  closeChoice.value = false
  surfaces.cancelTransition()
}
const noteType = computed(() => graph.noteTypes.find(type => type.id === draft.value?.note_type_id) ?? null)
const fieldKeys = computed(() => [
  ...new Set([...(noteType.value?.fields ?? []), ...Object.keys(draft.value?.fields ?? {})]),
])
const candidates = computed(() =>
  graph.nodes.filter(
    node =>
      node.id !== draft.value?.node_id && node.title.toLocaleLowerCase().includes(memberQuery.value.toLocaleLowerCase())
  )
)
const previewNode = computed<Node | null>(() =>
  draft.value && draftNode.value
    ? {
        ...draftNode.value,
        title: draft.value.title,
        note_fields: draft.value.fields,
        tags: draft.value.tags,
        note_type_id: draft.value.note_type_id,
        content_data: draft.value.content,
        pages: draft.value.pages,
      }
    : null
)
watch(
  () => graph.nodeEditorOpen,
  async open => {
    const version = ++generation
    if (!open) return
    const node = graph.selectedNode
    if (!node) return
    busy.value = true
    status.value = ''
    conflict.value = false
    closeChoice.value = false
    try {
      const workspace = await useTauRPC().get_workspace_state()
      const saved = await useTauRPC().get_recovery_draft(node.id)
      if (version !== generation) return
      const next: NodeDocumentInput = {
        request_id: crypto.randomUUID(),
        expected_revision: workspace.revision_id,
        node_id: node.id,
        title: node.title,
        note_type_id: node.note_type_id,
        fields: Object.fromEntries(Object.entries(node.note_fields).map(([key, value]) => [key, value ?? ''])),
        content: node.content_data,
        tags: [...node.tags],
        pages: structuredClone(toRaw(node.pages)),
      }
      original.value = contentFingerprint(next)
      if (saved) {
        try {
          const recovery: unknown = JSON.parse(saved)
          if (
            recovery &&
            typeof recovery === 'object' &&
            'node_id' in recovery &&
            recovery.node_id === node.id &&
            'fields' in recovery &&
            typeof recovery.fields === 'object' &&
            'title' in recovery &&
            typeof recovery.title === 'string' &&
            'pages' in recovery &&
            Array.isArray(recovery.pages)
          ) {
            Object.assign(next, recovery)
            status.value = 'Recovered your unsaved draft.'
          }
        } catch {
          status.value = 'The previous recovery draft could not be read.'
        }
      }
      draft.value = next
      draftNode.value = structuredClone(toRaw(node))
      members.value = graph.nodes.filter(item => item.parent_node_ids.includes(node.id)).map(item => item.id)
    } catch (cause) {
      status.value = String(cause)
    } finally {
      busy.value = false
    }
  },
  { immediate: true }
)
watch(
  draft,
  () => {
    if (timer) clearTimeout(timer)
    if (!draft.value || !dirty.value) return
    const nodeId = draft.value.node_id
    const document = JSON.stringify(draft.value)
    timer = setTimeout(() => {
      void useTauRPC()
        .save_recovery_draft(nodeId, document)
        .catch(cause => {
          status.value = 'Draft recovery unavailable: ' + String(cause)
        })
    }, 750)
  },
  { deep: true }
)
onBeforeUnmount(() => {
  if (timer) clearTimeout(timer)
})
async function save(resolve = false) {
  if (!draft.value) return
  busy.value = true
  status.value = 'Saving…'
  if (timer) clearTimeout(timer)
  try {
    if (resolve) draft.value.expected_revision = (await useTauRPC().get_workspace_state()).revision_id
    const result = await useTauRPC().save_node_document(draft.value)
    const index = graph.nodes.findIndex(node => node.id === result.node.id)
    if (index >= 0) graph.nodes[index] = result.node
    draft.value.expected_revision = result.workspace.revision_id
    draft.value.request_id = crypto.randomUUID()
    original.value = contentFingerprint(draft.value)
    draftNode.value = result.node
    conflict.value = false
    status.value = result.workspace.conflicts.length
      ? 'Saved locally. Source files need conflict resolution.'
      : result.workspace.pending_files
        ? 'Saved locally. File sync pending.'
        : 'Saved.'
    if (closeChoice.value) {
      closeChoice.value = false
      surfaces.continueTransition()
    }
  } catch (cause) {
    conflict.value = Boolean(cause && typeof cause === 'object' && 'code' in cause && cause.code === 'conflict')
    status.value = conflict.value
      ? 'The workspace changed after you opened this draft. Your draft is preserved. Review current content before replacing it.'
      : typeof cause === 'string'
        ? cause
        : JSON.stringify(cause)
  } finally {
    busy.value = false
  }
}
function requestClose() {
  surfaces.close()
}
async function keepDraft() {
  if (timer) clearTimeout(timer)
  if (draft.value) await useTauRPC().save_recovery_draft(draft.value.node_id, JSON.stringify(draft.value))
  surfaces.continueTransition()
}
async function discard() {
  if (timer) clearTimeout(timer)
  if (draft.value) await useTauRPC().save_recovery_draft(draft.value.node_id, '{}')
  surfaces.continueTransition()
}
function addPage() {
  if (!draft.value) return
  const page: NotePage = {
    kind: 'content',
    id: crypto.randomUUID(),
    title: 'New page',
    layout: 'article',
    blocks: [{ kind: 'markdown', id: crypto.randomUUID(), text: '' }],
  }
  draft.value.pages.push(page)
}
async function addBlock(page: NotePage) {
  if (page.kind !== 'content') return
  const id = crypto.randomUUID()
  const kind = blockKind.value
  if (kind === 'image' || kind === 'audio' || kind === 'video') {
    try {
      const path = await open({ multiple: false, title: 'Choose media' })
      if (typeof path !== 'string') return
      const asset = await useTauRPC().import_media(path)
      page.blocks.push(kind === 'image' ? { kind, id, asset_id: asset.id, alt: '' } : { kind, id, asset_id: asset.id })
      if (draft.value) draft.value.expected_revision = (await useTauRPC().get_workspace_state()).revision_id
    } catch (cause) {
      status.value = String(cause)
    }
  } else if (kind === 'code') page.blocks.push({ kind, id, text: '', language: 'text' })
  else if (kind === 'callout') page.blocks.push({ kind, id, text: '', tone: 'info' })
  else if (kind === 'field') page.blocks.push({ kind, id, key: fieldKeys.value[0] || '' })
  else if (kind === 'noteLink') page.blocks.push({ kind, id, note_id: '', label: '' })
  else if (kind === 'relations') page.blocks.push({ kind, id, kind_ids: [] })
  else page.blocks.push({ kind, id, text: '' })
}
async function copyToPack() {
  if (!draft.value || !copyDestination.value) return
  try {
    const result = await useTauRPC().copy_notes({
      note_id: draft.value.node_id,
      destination_pack_id: copyDestination.value,
      include_descendants: copyChildren.value,
    })
    status.value =
      'Copied ' +
      result.note_count +
      ' independent notes. ' +
      result.omitted_links +
      ' links outside the selection were omitted.'
  } catch (cause) {
    status.value = String(cause)
  }
}
function movePage(index: number, delta: number) {
  if (!draft.value) return
  const target = index + delta
  if (target < 0 || target >= draft.value.pages.length) return
  const [page] = draft.value.pages.splice(index, 1)
  if (page) draft.value.pages.splice(target, 0, page)
}
function textBlock(block: ContentBlock): block is Extract<ContentBlock, { kind: 'markdown' | 'code' | 'callout' }> {
  return 'text' in block
}
async function organize() {
  if (!draft.value) return
  try {
    await useTauRPC().set_subset({ anchor_id: draft.value.node_id, member_ids: members.value })
    graph.nodes = await useTauRPC().get_nodes('*')
    draft.value.expected_revision = (await useTauRPC().get_workspace_state()).revision_id
    status.value = 'System membership updated.'
  } catch (cause) {
    status.value = String(cause)
  }
}
useEventListener(document, 'keydown', event => {
  if (!graph.nodeEditorOpen) return
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's') {
    event.preventDefault()
    void save()
  }
})
</script>
<template>
  <OverlayShell
    :open="graph.nodeEditorOpen"
    :title="draft ? 'Edit · ' + draft.title : 'Note editor'"
    @close="requestClose"
  >
    <div v-if="draft" class="editor-layout">
      <header class="editor-tabs">
        <button
          v-for="tab in ['content', 'pages', 'organization'] as const"
          :key="tab"
          :class="{ active: activeTab === tab }"
          @click="setTab(tab)"
        >
          {{ tab }}</button
        ><button class="preview-toggle" :aria-pressed="preview" @click="preview = !preview">
          {{ preview ? 'Edit' : 'Preview' }}
        </button>
      </header>
      <section v-if="closeChoice" class="draft-choice">
        <p>Keep your changes before closing?</p>
        <button :disabled="busy" @click="save()">Save and close</button><button @click="keepDraft">Keep draft</button
        ><button @click="discard">Discard draft</button><button @click="continueEditing">Continue editing</button>
      </section>
      <section v-if="conflict" class="draft-choice">
        <p>{{ status }}</p>
        <details>
          <summary>Current saved fields</summary>
          <pre>{{ graph.nodes.find(node => node.id === draft?.node_id)?.note_fields }}</pre>
        </details>
        <button @click="save(true)">Use my draft as the resolved version</button>
      </section>
      <div v-if="preview && previewNode" class="editor-content">
        <select v-if="draft.pages.length" v-model="previewPage" aria-label="Preview page">
          <option v-for="(page, index) in draft.pages" :key="page.id" :value="index">{{ page.title }}</option></select
        ><DocumentPages
          v-if="draft.pages[previewPage]"
          :node="previewNode"
          :page="draft.pages[previewPage]!"
        /><NoteTypePageRenderer v-else :node="previewNode" :note-type="noteType" />
      </div>
      <div v-else-if="activeTab === 'content'" class="editor-content">
        <label>Title<input v-model="draft.title" /></label
        ><label
          >Note type<select v-model="draft.note_type_id">
            <option :value="null">Plain note</option>
            <option v-for="type in graph.noteTypes" :key="type.id" :value="type.id">{{ type.name }}</option>
          </select></label
        >
        <label
          >Tags<input
            :value="draft.tags.join(', ')"
            @change="
              draft.tags = ($event.target as HTMLInputElement).value
                .split(',')
                .map(tag => tag.trim())
                .filter(Boolean)
            "
        /></label>
        <label v-for="key in fieldKeys" :key="key">{{ key }}<MarkdownEditor v-model="draft.fields[key]!" /></label>
        <label v-if="!fieldKeys.length"
          >Content<MarkdownEditor :model-value="draft.content || ''" @update:model-value="draft.content = $event"
        /></label>
      </div>
      <div v-else-if="activeTab === 'pages'" class="editor-content">
        <p class="muted">
          Each page is one focused reading surface. Existing template pages stay available until you add custom pages.
        </p>
        <section v-for="(page, index) in draft.pages" :key="page.id" class="page-card">
          <header>
            <input v-model="page.title" aria-label="Page title" /><button
              @click="movePage(index, -1)"
              aria-label="Move page up"
            >
              ↑</button
            ><button @click="movePage(index, 1)" aria-label="Move page down">↓</button
            ><button @click="draft.pages.splice(index, 1)" aria-label="Remove page">×</button>
          </header>
          <template v-if="page.kind === 'content'"
            ><select v-model="page.layout" aria-label="Page layout">
              <option value="article">Article</option>
              <option value="split">Two columns</option>
              <option value="gallery">Gallery</option>
              <option value="sequence">Sequence</option>
            </select>
            <div v-for="(block, blockIndex) in page.blocks" :key="block.id" class="block-editor">
              <MarkdownEditor v-if="textBlock(block)" v-model="block.text" /><template
                v-else-if="block.kind === 'field'"
                ><label
                  >Field<select v-model="block.key">
                    <option v-for="key in fieldKeys" :key="key" :value="key">{{ key }}</option>
                  </select></label
                ></template
              ><template v-else-if="block.kind === 'noteLink'"
                ><label
                  >Related note<select v-model="block.note_id">
                    <option v-for="note in graph.nodes" :key="note.id" :value="note.id">{{ note.title }}</option>
                  </select></label
                ><label>Link label<input v-model="block.label" /></label></template
              ><label v-else-if="block.kind === 'image'">Alternative text<input v-model="block.alt" /></label>
              <p v-else>{{ block.kind }}</p>
              <button @click="page.blocks.splice(blockIndex, 1)">Remove block</button>
            </div>
            <div class="add-block">
              <select v-model="blockKind" aria-label="New block type">
                <option
                  v-for="kind in [
                    'markdown',
                    'code',
                    'callout',
                    'field',
                    'noteLink',
                    'image',
                    'audio',
                    'video',
                    'relations',
                  ]"
                  :key="kind"
                  :value="kind"
                >
                  {{ kind }}
                </option></select
              ><button @click="addBlock(page)">Add block</button>
            </div></template
          >
        </section>
        <button @click="addPage">Add page</button>
      </div>
      <div v-else class="editor-content">
        <h3>Children in this system</h3>
        <p class="muted">Notes can appear in several systems within this pack.</p>
        <input v-model="memberQuery" placeholder="Find notes in this pack" />
        <div class="member-list">
          <label v-for="note in candidates" :key="note.id"
            ><input v-model="members" type="checkbox" :value="note.id" />{{ note.title }}</label
          >
        </div>
        <button @click="organize">Apply system membership</button>
        <section class="page-card">
          <h3>Copy into another pack</h3>
          <p class="muted">The copied notes are independent. Changes stay in their own pack.</p>
          <select v-model="copyDestination" aria-label="Destination pack">
            <option value="">Choose a pack</option>
            <option
              v-for="pack in graph.worldPacks.filter(pack => pack.world_id && pack.world_id !== graph.worldConfig?.id)"
              :key="pack.world_id!"
              :value="pack.world_id!"
            >
              {{ pack.world_name }}
            </option></select
          ><label
            ><input v-model="copyChildren" type="checkbox" />Include this system's descendants and internal links</label
          ><button :disabled="!copyDestination" @click="copyToPack">Copy {{ copyChildren ? 'system' : 'note' }}</button>
        </section>
      </div>
      <footer class="editor-footer">
        <span role="status">{{ status || (dirty ? 'Unsaved draft · recovery enabled' : 'Saved content') }}</span
        ><button :disabled="busy || !draft.title.trim()" @click="save()">
          {{ busy ? 'Saving…' : 'Save · Ctrl+S' }}
        </button>
      </footer>
    </div>
    <p v-else class="editor-content">Select a note to start editing.</p>
  </OverlayShell>
</template>
<style scoped>
.editor-layout {
  height: 100%;
  display: flex;
  flex-direction: column;
  min-height: 0;
}
.editor-tabs {
  display: flex;
  gap: 8px;
  padding: 12px 24px;
  border-bottom: 1px solid var(--app-overlay-border);
}
button {
  padding: 8px 12px;
  border-radius: 5px;
  font-size: 12px;
  color: var(--app-accent);
  border: 1px solid var(--app-overlay-border);
}
button:disabled {
  opacity: 0.4;
}
.editor-tabs button {
  text-transform: capitalize;
  border: none;
  color: var(--app-text-secondary);
}
.editor-tabs button.active {
  color: var(--app-accent);
  background: color-mix(in srgb, var(--app-accent) 8%, transparent);
}
.preview-toggle {
  margin-left: auto;
}
.editor-content {
  padding: 24px;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 20px;
  flex: 1;
  min-height: 0;
}
.editor-content > label {
  display: flex;
  flex-direction: column;
  gap: 8px;
  font-size: 12px;
  color: var(--app-text-secondary);
}
input,
select {
  padding: 10px;
  color: var(--app-text-primary);
  border: 1px solid var(--app-overlay-border);
  border-radius: 5px;
  background: var(--app-overlay-bg);
}
.editor-footer {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 12px;
  padding: 14px 24px;
  border-top: 1px solid var(--app-overlay-border);
  font-size: 12px;
  color: var(--app-text-secondary);
}
.page-card {
  padding: 16px;
  border: 1px solid var(--app-overlay-border);
  border-radius: 8px;
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.page-card header {
  display: flex;
  gap: 8px;
}
.page-card header input {
  flex: 1;
  min-width: 0;
}
.block-editor {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.block-editor > button {
  align-self: flex-end;
}
.draft-choice {
  padding: 16px 24px;
  border-bottom: 1px solid var(--app-accent);
}
.draft-choice button {
  margin: 8px 8px 0 0;
}
.member-list {
  display: flex;
  flex-direction: column;
  gap: 12px;
  max-height: 340px;
  overflow: auto;
}
.member-list label {
  display: flex;
  gap: 10px;
}
.muted {
  color: var(--app-text-secondary);
  font-size: 13px;
  line-height: 1.6;
}
</style>
