<script setup lang="ts">
import { ref, watch } from 'vue'
import OverlayShell from '@/components/ui/OverlayShell.vue'
import { useSurfaces } from '@/app/shell/surfaces'
import { useTauRPC } from '@/composables/useTauRPC'
import { useGraphStore } from '@/stores/graph'
import type { RevisionSummary, RevisionDiff } from '@/bindings'
const surfaces = useSurfaces()
const graph = useGraphStore()
const open = surfaces.flag('history')
const revisions = ref<RevisionSummary[]>([])
const label = ref('')
const error = ref('')
const restoring = ref<string | null>(null)
const busy = ref(false)
const diff = ref<RevisionDiff | null>(null)
async function compare(id: string) {
  busy.value = true
  error.value = ''
  try {
    diff.value = await useTauRPC().get_revision_diff(id)
    restoring.value = id
  } catch (cause) {
    error.value = String(cause)
  } finally {
    busy.value = false
  }
}
async function load() {
  try {
    revisions.value = await useTauRPC().get_content_history()
  } catch (cause) {
    error.value = String(cause)
  }
}
watch(open, value => {
  if (value) {
    restoring.value = null
    void load()
  }
})
async function checkpoint() {
  busy.value = true
  try {
    await useTauRPC().create_checkpoint(label.value)
    label.value = ''
    await load()
  } catch (cause) {
    error.value = String(cause)
  } finally {
    busy.value = false
  }
}
async function restore() {
  if (!restoring.value || !diff.value) return
  busy.value = true
  try {
    await useTauRPC().restore_revision(restoring.value, diff.value.current_revision)
    await graph.reloadActiveWorld()
    restoring.value = null
    await load()
  } catch (cause) {
    error.value = String(cause)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <OverlayShell
    :open="open"
    title="Content history"
    subtitle="Restore notes and organization. Your study progress stays with you."
    @close="surfaces.close()"
  >
    <div class="history-content">
      <form class="checkpoint" @submit.prevent="checkpoint">
        <input v-model="label" placeholder="Name a checkpoint" aria-label="Checkpoint name" /><button
          :disabled="!label.trim() || busy"
        >
          Create checkpoint
        </button>
      </form>
      <p v-if="error" role="alert">{{ error }}</p>
      <section v-if="restoring && diff" class="restore-confirm">
        <p>
          {{ diff.total }} entities differ from this revision. Restoring creates a new change; your current content
          remains in history.
        </p>
        <details v-for="change in diff.changes" :key="change.table + change.entity_id">
          <summary>{{ change.table }} · {{ change.entity_id }}</summary>
          <h4>Revision content</h4>
          <pre>{{ change.before }}</pre>
          <h4>Current content</h4>
          <pre>{{ change.after }}</pre>
        </details>
        <p v-if="diff.total > diff.changes.length">Showing the first {{ diff.changes.length }} changes.</p>
        <button :disabled="busy || !diff.total" @click="restore">Restore content</button
        ><button @click="restoring = null">Cancel</button>
      </section>
      <ol>
        <li v-for="revision in revisions" :key="revision.id">
          <div>
            <strong>{{ revision.label }}</strong
            ><time>{{ new Date(Number(revision.created_at) * 1000).toLocaleString() }}</time>
          </div>
          <button :disabled="busy" @click="compare(revision.id)">Compare / restore…</button>
        </li>
      </ol>
      <p v-if="!revisions.length">Your changes will appear here as you author this pack.</p>
    </div>
  </OverlayShell>
</template>

<style scoped>
.history-content {
  max-width: 760px;
  margin: auto;
  padding: 24px;
}
.checkpoint {
  display: flex;
  gap: 12px;
  margin-bottom: 24px;
}
.checkpoint input {
  flex: 1;
  min-width: 0;
}
button {
  padding: 8px 12px;
  border: 1px solid var(--app-overlay-border);
  border-radius: 6px;
  color: var(--app-accent);
}
button:disabled {
  opacity: 0.4;
}
ol {
  list-style: none;
  padding: 0;
}
li {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 16px 0;
  border-bottom: 1px solid var(--app-overlay-border);
}
li strong,
li time {
  display: block;
}
time {
  font-size: 12px;
  color: var(--app-text-secondary);
  margin-top: 6px;
}
.restore-confirm {
  border: 1px solid var(--app-accent);
  padding: 16px;
  margin-bottom: 20px;
}
.restore-confirm button {
  margin-right: 10px;
}
</style>
<style scoped>
details {
  margin: 14px 0;
  font-size: 12px;
}
pre {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  max-height: 240px;
  overflow: auto;
  background: #070a12;
  padding: 12px;
}
h4 {
  margin: 10px 0;
  color: var(--app-accent);
}
</style>
