<script setup lang="ts">
import { computed } from 'vue'
import type { Node, NotePage } from '@/bindings'
import { renderMarkdown } from '@/shared/content/markdown'
import MediaBlock from './MediaBlock.vue'
const props = defineProps<{ node: Node; page: NotePage }>()
const content = computed(() => (props.page.kind === 'content' ? props.page : null))
const emit = defineEmits<{ navigate: [id: string] }>()
</script>
<template>
  <article v-if="content" class="document-page" :class="`layout-${content.layout}`">
    <template v-for="block in content.blocks" :key="block.id">
      <div v-if="block.kind === 'markdown'" class="prose-content" v-html="renderMarkdown(block.text)" />
      <div
        v-else-if="block.kind === 'field'"
        class="prose-content"
        v-html="renderMarkdown(node.note_fields[block.key] || '')"
      />
      <pre v-else-if="block.kind === 'code'"><code>{{ block.text }}</code></pre>
      <aside
        v-else-if="block.kind === 'callout'"
        :class="`callout ${block.tone}`"
        v-html="renderMarkdown(block.text)"
      />
      <MediaBlock
        v-else-if="block.kind === 'image' || block.kind === 'audio' || block.kind === 'video'"
        :asset-id="block.asset_id"
        :kind="block.kind"
        :alt="block.kind === 'image' ? block.alt : undefined"
      />
      <button v-else-if="block.kind === 'noteLink'" class="note-link" @click="emit('navigate', block.note_id)">
        {{ block.label || 'Read related note' }} →
      </button>
      <div v-else-if="block.kind === 'relations'" class="related-links">
        <button
          v-for="edge in node.connections.filter(
            edge => !block.kind_ids.length || (edge.relation_id && block.kind_ids.includes(edge.relation_id))
          )"
          :key="edge.id"
          @click="emit('navigate', edge.target_id)"
        >
          {{ edge.edge_type }} →
        </button>
      </div>
    </template>
  </article>
  <article
    v-else-if="page.kind === 'extension'"
    class="document-page prose-content"
    v-html="renderMarkdown(page.fallback_markdown)"
  />
</template>
<style scoped>
.document-page {
  max-width: 72ch;
  margin: 0 auto;
  font-size: 16px;
  line-height: 1.65;
  display: grid;
  gap: 20px;
  align-content: start;
}
.layout-split,
.layout-gallery {
  max-width: none;
  grid-template-columns: repeat(2, minmax(0, 1fr));
}
pre {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  padding: 18px;
  border: 1px solid var(--app-overlay-border);
  border-radius: 6px;
  background: #070a12;
}
.callout {
  padding: 16px;
  border-left: 2px solid var(--app-accent);
  background: color-mix(in srgb, var(--app-accent) 5%, transparent);
}
.note-link,
.related-links button {
  color: var(--app-accent);
  text-align: left;
  padding: 8px 0;
}
.related-links {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
}
.asset-fallback {
  color: var(--app-text-secondary);
}
@media (max-width: 760px) {
  .layout-split,
  .layout-gallery {
    grid-template-columns: 1fr;
  }
}
</style>
