<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import OverlayShell from '@/components/ui/OverlayShell.vue'
import { useSurfaces } from '@/app/shell/surfaces'
import { useGraphStore } from '@/stores/graph'
const surfaces = useSurfaces()
const graph = useGraphStore()
const open = surfaces.flag('search')
const query = ref('')
const input = ref<HTMLInputElement | null>(null)
const results = computed(() =>
  graph.nodes
    .filter(node => [node.title, ...node.tags].join(' ').toLocaleLowerCase().includes(query.value.toLocaleLowerCase()))
    .slice(0, 80)
)
watch(open, async value => {
  if (value) {
    query.value = ''
    await nextTick()
    input.value?.focus()
  }
})
function select(id: string) {
  surfaces.close()
  graph.focusNote(id)
  graph.toggleCenteredNodePanel()
}
</script>
<template>
  <button v-if="surfaces.current.value.kind === 'scene'" class="search-launch" @click="surfaces.open('search')">
    Search notes <kbd>Ctrl K</kbd></button
  ><OverlayShell
    :open="open"
    title="Find a note"
    subtitle="Search across every layer and system in this pack."
    @close="surfaces.close()"
    ><div class="search-content">
      <input ref="input" type="search" v-model="query" placeholder="Title or tag…" aria-label="Search notes" />
      <p v-if="!results.length">No notes found.</p>
      <ol>
        <li v-for="node in results" :key="node.id">
          <button @click="select(node.id)">
            <strong>{{ node.title }}</strong
            ><span>{{ node.tags.join(' · ') }}</span>
          </button>
        </li>
      </ol>
      <p v-if="results.length === 80">Showing the first 80 results. Refine your search.</p>
    </div></OverlayShell
  >
</template>
<style scoped>
.search-launch {
  position: fixed;
  top: 14px;
  left: 50%;
  transform: translateX(-50%);
  z-index: 15;
  background: var(--app-overlay-bg);
  border: 1px solid var(--app-overlay-border);
  border-radius: 8px;
  padding: 7px 14px;
  font-size: 12px;
  color: var(--app-text-primary);
  box-shadow: 0 6px 20px rgba(0, 0, 0, 0.4);
  white-space: nowrap;
}
kbd {
  margin-left: 24px;
  opacity: 0.6;
}
.search-content {
  max-width: 720px;
  margin: auto;
  padding: 24px;
}
.search-content > input {
  width: 100%;
  padding: 12px;
  font-size: 17px;
  border-bottom: 1px solid var(--app-accent);
}
ol {
  list-style: none;
  padding: 0;
}
li button {
  display: flex;
  flex-direction: column;
  width: 100%;
  text-align: left;
  padding: 16px 4px;
  gap: 6px;
  border-bottom: 1px solid var(--app-overlay-border);
}
li button:hover {
  color: var(--app-accent);
}
li span,
p {
  font-size: 12px;
  color: var(--app-text-secondary);
}
</style>
