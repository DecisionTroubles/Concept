<script setup lang="ts">
import { ref, watch } from 'vue'
import { useTauRPC } from '@/composables/useTauRPC'
import { useGraphStore } from '@/stores/graph'
const props = defineProps<{ assetId: string; kind: 'image' | 'audio' | 'video'; alt?: string }>()
const graph = useGraphStore()
const source = ref(''),
  error = ref('')
let generation = 0
watch(
  [() => props.assetId, () => graph.worldConfig?.id],
  async () => {
    const version = ++generation
    source.value = ''
    error.value = ''
    try {
      const result = await useTauRPC().get_media_data(props.assetId)
      if (version === generation) source.value = result
    } catch {
      if (version === generation) error.value = 'This media is unavailable in the current pack.'
    }
  },
  { immediate: true }
)
</script>
<template>
  <figure class="media-block">
    <img v-if="source && kind === 'image'" :src="source" :alt="alt || ''" loading="lazy" /><audio
      v-else-if="source && kind === 'audio'"
      :src="source"
      controls
      preload="metadata"
    /><video v-else-if="source && kind === 'video'" :src="source" controls preload="metadata" />
    <p v-else>{{ error || 'Loading media…' }}</p>
    <figcaption v-if="alt && kind !== 'image'">{{ alt }}</figcaption>
  </figure>
</template>
<style scoped>
.media-block {
  margin: 0;
  min-width: 0;
}
.media-block img,
.media-block video {
  max-width: 100%;
  max-height: 65vh;
  object-fit: contain;
  display: block;
  border-radius: 6px;
}
.media-block audio {
  width: 100%;
}
.media-block p,
figcaption {
  color: var(--app-text-secondary);
  font-size: 12px;
}
</style>
