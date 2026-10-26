<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { open, save } from '@tauri-apps/plugin-dialog'
import OverlayShell from '@/components/ui/OverlayShell.vue'
import { useGraphStore } from '@/stores/graph'
import { useTauRPC } from '@/composables/useTauRPC'
import { useSurfaces } from '@/app/shell/surfaces'
import type { PackUpdatePreview, PackRegistryEntry } from '@/bindings'
const graph = useGraphStore()
const surfaces = useSurfaces()
const mode = ref<'library' | 'create' | 'local' | 'github' | 'anki'>('library')
const name = ref(''),
  path = ref(''),
  repo = ref(''),
  branch = ref('main'),
  deck = ref('')
const error = ref(''),
  message = ref(''),
  busy = ref(false)
const preview = ref<PackUpdatePreview | null>(null)
const choices = ref<Record<string, boolean>>({})
const worlds = computed(() => [
  ...new Map(graph.worldPacks.filter(info => info.world_id).map(info => [info.world_id, info])).values(),
])
watch(
  () => graph.packLibraryOpen,
  value => {
    if (value) {
      mode.value = 'library'
      error.value = ''
      preview.value = null
      void Promise.all([graph.loadWorldPacks(), graph.loadPackRegistry()])
    }
  }
)
async function action(task: () => Promise<unknown>) {
  busy.value = true
  error.value = ''
  try {
    await task()
  } catch (cause) {
    error.value = typeof cause === 'string' ? cause : JSON.stringify(cause)
  } finally {
    busy.value = false
  }
}
async function chooseFolder() {
  const result = await open({ directory: true, multiple: false })
  if (typeof result === 'string') path.value = result
}
async function submit() {
  await action(async () => {
    if (mode.value === 'create') {
      await graph.createLocalWorld({ id: null, name: name.value, description: null, template: 'blank' })
      return
    }
    const id = 'source-' + crypto.randomUUID()
    let entry: PackRegistryEntry
    if (mode.value === 'local')
      entry = await graph.addLocalPackSource({ id, name: name.value || 'Local pack', path: path.value, enabled: true })
    else if (mode.value === 'github')
      entry = await graph.addGitHubPackSource({
        id,
        name: name.value || repo.value,
        repo: repo.value,
        path: path.value || '.',
        branch: branch.value,
        pinned_ref: null,
        enabled: true,
      })
    else
      entry = await graph.addAnkiPackSource({
        id,
        name: name.value || deck.value,
        deck_name: deck.value,
        enabled: true,
        anki_base_url: null,
        grouping_tag_prefix: 'group:',
        include_media: true,
        enforce_own_styles: true,
        note_model_mappings: null,
      })
    entry = await graph.installPackSource(entry.source.id)
    if (entry.last_error) throw entry.last_error
    if (entry.pack_info?.world_id) await graph.selectWorld(entry.pack_info.world_id)
  })
}
async function exportPack(source: boolean) {
  await action(async () => {
    if (source) {
      const folder = await open({ directory: true, multiple: false, title: 'Choose an empty export folder' })
      if (typeof folder === 'string') await useTauRPC().export_source_workspace(folder)
    } else {
      const file = await save({
        defaultPath: (graph.worldConfig?.id || 'concept') + '.json',
        filters: [{ name: 'Concept pack', extensions: ['json'] }],
      })
      if (file) await useTauRPC().export_workspace(file)
    }
    message.value = 'Export complete.'
  })
}
async function fetchUpdate(entry: PackRegistryEntry) {
  await action(async () => {
    const result = await graph.refreshPackSource(entry.source.id)
    if (result.last_error) throw result.last_error
    const info = result.pack_info
    if (!info?.world_id || !info.pack_path) throw 'The source has no usable pack.'
    if (graph.worldConfig?.id !== info.world_id) {
      await graph.selectWorld(info.world_id)
      surfaces.open('library')
    }
    preview.value = await useTauRPC().preview_workspace_update(info.pack_path)
    choices.value = {}
  })
}
async function applyUpdate() {
  if (!preview.value) return
  await action(async () => {
    const current = preview.value!
    await useTauRPC().apply_workspace_update(
      current.id,
      current.conflicts.map(conflict => ({ path: conflict.path, use_incoming: choices.value[conflict.path] ?? false }))
    )
    graph.nodes = await useTauRPC().get_nodes('*')
    await graph.loadLayers()
    await graph.loadNoteTypes()
    await graph.loadRelationKinds()
    await graph.loadConnectionLayers()
    preview.value = null
    message.value = 'Update applied. Your previous content remains in history.'
  })
}
</script>
<template>
  <OverlayShell
    :open="graph.packLibraryOpen"
    title="Your knowledge spaces"
    subtitle="Each pack is an independent world. Open, author, and carry it with you."
    @close="graph.closePackLibrary()"
  >
    <div class="library-content">
      <nav class="library-nav">
        <button
          v-for="item in ['library', 'create', 'local', 'github', 'anki'] as const"
          :key="item"
          :class="{ active: mode === item }"
          @click="mode = item"
        >
          {{ { library: 'Your packs', create: 'Create', local: 'Open folder', github: 'GitHub', anki: 'Anki' }[item] }}
        </button>
      </nav>
      <p v-if="error" role="alert" class="error">{{ error }}</p>
      <p v-if="message" role="status">{{ message }}</p>
      <section v-if="preview" class="update-preview">
        <h3>Review pack update</h3>
        <p>{{ preview.node_count }} notes in the incoming pack. Local changes are merged where possible.</p>
        <div v-for="conflict in preview.conflicts" :key="conflict.path" class="update-conflict">
          <strong>{{ conflict.path }}</strong>
          <div class="conflict-values">
            <pre>{{ conflict.local }}</pre>
            <pre>{{ conflict.incoming }}</pre>
          </div>
          <label
            ><input
              type="radio"
              :name="conflict.path"
              :checked="choices[conflict.path] === false"
              @change="choices[conflict.path] = false"
            />Keep my edit</label
          ><label
            ><input
              type="radio"
              :name="conflict.path"
              :checked="choices[conflict.path] === true"
              @change="choices[conflict.path] = true"
            />Use update</label
          >
        </div>
        <button
          :disabled="busy || preview.conflicts.some(item => choices[item.path] === undefined)"
          @click="applyUpdate"
        >
          Apply update</button
        ><button @click="preview = null">Cancel</button>
      </section>
      <template v-if="mode === 'library'"
        ><div class="world-list">
          <article v-for="world in worlds" :key="world.world_id || world.pack_path">
            <div>
              <h3>{{ world.world_name || 'Untitled pack' }}</h3>
              <span>{{
                world.is_active
                  ? 'Current space'
                  : world.source_kind === 'workspace'
                    ? 'Saved workspace'
                    : 'Available locally'
              }}</span>
            </div>
            <button
              :disabled="busy || !world.valid || !world.world_id"
              @click="action(() => graph.selectWorld(world.world_id!))"
            >
              {{ world.is_active ? 'Return' : 'Open' }}
            </button>
          </article>
        </div>
        <div v-if="!worlds.length" class="empty">Create your first pack to start building a knowledge space.</div>
        <section v-if="graph.worldConfig" class="export-actions">
          <h3>Take your current pack with you</h3>
          <button :disabled="busy" @click="exportPack(true)">Export editable source</button
          ><button :disabled="busy" @click="exportPack(false)">Export runtime pack</button
          ><button @click="surfaces.open('history')">Content history</button>
        </section>
        <section v-if="graph.packRegistry.length" class="sources">
          <h3>Connected sources</h3>
          <article v-for="entry in graph.packRegistry" :key="entry.source.id">
            <div>
              <strong>{{ entry.source.name }}</strong
              ><span>{{ entry.source.provider }} · {{ entry.install_status }}</span>
              <p v-if="entry.last_error" class="error">{{ entry.last_error }}</p>
            </div>
            <button :disabled="busy" @click="action(() => graph.checkPackSourceUpdates(entry.source.id))">Check</button
            ><button :disabled="busy" @click="fetchUpdate(entry)">Fetch and preview</button
            ><button :disabled="busy" @click="action(() => graph.removePackSource(entry.source.id))">Disconnect</button>
          </article>
        </section></template
      >
      <form v-else @submit.prevent="submit">
        <label
          >Name<input v-model="name" :required="mode === 'create'" placeholder="A topic you want to explore" /></label
        ><template v-if="mode === 'local'"
          ><label
            >Pack folder
            <div class="folder-input">
              <input v-model="path" required /><button type="button" @click="chooseFolder">Browse</button>
            </div></label
          ></template
        ><template v-if="mode === 'github'"
          ><label>Repository<input v-model="repo" placeholder="owner/repository" required /></label
          ><label>Pack path<input v-model="path" placeholder="." /></label
          ><label>Branch or commit<input v-model="branch" required /></label></template
        ><label v-if="mode === 'anki'"
          >Deck name<input v-model="deck" required placeholder="AnkiConnect must be running locally"
        /></label>
        <p class="muted">
          {{
            mode === 'create'
              ? 'Start with a topic, then add its children and connections.'
              : 'Imported content stays in this workspace. Source updates are previewed before applying.'
          }}
        </p>
        <button :disabled="busy">{{ busy ? 'Working…' : mode === 'create' ? 'Create space' : 'Open pack' }}</button>
      </form>
    </div>
  </OverlayShell>
</template>
<style scoped>
.library-content {
  padding: 24px;
  max-width: 920px;
  margin: auto;
}
.library-nav {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
  margin-bottom: 24px;
}
button {
  padding: 9px 13px;
  border: 1px solid var(--app-overlay-border);
  border-radius: 5px;
  font-size: 12px;
  color: var(--app-accent);
}
button:disabled {
  opacity: 0.35;
}
.library-nav button {
  color: var(--app-text-secondary);
}
.library-nav .active {
  color: var(--app-accent);
  background: color-mix(in srgb, var(--app-accent) 7%, transparent);
}
.world-list article,
.sources article {
  display: flex;
  gap: 12px;
  align-items: center;
  padding: 18px 0;
  border-bottom: 1px solid var(--app-overlay-border);
}
article > div {
  flex: 1;
  min-width: 0;
}
h3 {
  font-size: 15px;
  font-weight: 500;
}
article span {
  font-size: 12px;
  color: var(--app-text-secondary);
  display: block;
  margin-top: 6px;
}
.export-actions,
.sources {
  margin-top: 28px;
}
.export-actions button {
  margin: 12px 12px 0 0;
}
.error {
  color: var(--app-danger, #ff7b86);
  font-size: 13px;
  margin: 12px 0;
}
.empty,
.muted {
  color: var(--app-text-secondary);
  font-size: 13px;
  line-height: 1.6;
}
form {
  display: flex;
  flex-direction: column;
  gap: 18px;
  max-width: 600px;
}
label {
  display: flex;
  flex-direction: column;
  gap: 8px;
  color: var(--app-text-secondary);
  font-size: 12px;
}
input {
  padding: 10px;
  border: 1px solid var(--app-overlay-border);
  border-radius: 5px;
  color: var(--app-text-primary);
}
.folder-input {
  display: flex;
  gap: 10px;
}
.folder-input input {
  flex: 1;
  min-width: 0;
}
.update-preview {
  padding: 18px;
  border: 1px solid var(--app-accent);
  margin-bottom: 24px;
}
.update-preview > p {
  font-size: 13px;
  margin: 12px 0;
  color: var(--app-text-secondary);
}
.update-preview > button {
  margin: 16px 12px 0 0;
}
.update-conflict {
  padding: 16px 0;
  border-top: 1px solid var(--app-overlay-border);
}
.update-conflict > strong {
  font-size: 12px;
  overflow-wrap: anywhere;
}
.conflict-values {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 16px;
}
pre {
  white-space: pre-wrap;
  overflow: auto;
  max-height: 220px;
  font-size: 12px;
  background: #070a12;
  padding: 12px;
}
.update-conflict label {
  display: inline-flex;
  flex-direction: row;
  gap: 8px;
  margin-right: 20px;
  margin-top: 10px;
}
@media (max-width: 760px) {
  .sources article {
    flex-wrap: wrap;
  }
  .conflict-values {
    grid-template-columns: 1fr;
  }
}
</style>
