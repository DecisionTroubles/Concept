import { createApp, defineComponent, h, ref } from 'vue'
import { createPinia } from 'pinia'
import Reader from '@/components/NodeDetailPanel.vue'
import Editor from '@/components/NodeEditorOverlay.vue'
import { fixture } from './mockRpc'
import { useGraphStore } from '@/stores/graph'
import '@/assets/main.css'
const Harness = defineComponent({
  setup() {
    const graph = useGraphStore()
    graph.nodes = [structuredClone(fixture)]
    graph.worldConfig = { id: 'pack', name: 'Systems Space', config_json: '{}', created_at: '0' }
    graph.selectedNodeId = fixture.id
    graph.noteTypes = [
      {
        id: 'concept',
        name: 'Concept',
        world_id: 'pack',
        base_note_type_id: null,
        fields: ['Summary'],
        schema_json: '{}',
        layout_json: '{}',
        metadata: '{}',
        is_default: true,
        created_at: '0',
        updated_at: '0',
      },
    ]
    const refreshed = ref(false)
    return () =>
      h('div', { class: 'fixture-space' }, [
        h('div', { class: 'test-controls' }, [
          h('button', { onClick: () => graph.toggleCenteredNodePanel() }, 'Read fixture'),
          h('button', { onClick: () => graph.openNodeEditor() }, 'Edit fixture'),
          h(
            'button',
            {
              onClick: () => {
                graph.nodes = graph.nodes.map(node => ({ ...node }))
                refreshed.value = true
              },
            },
            refreshed.value ? 'Resource refreshed' : 'Refresh fixture data'
          ),
        ]),
        h(Reader),
        h(Editor),
      ])
  },
})
document.documentElement.style.cssText =
  '--app-canvas-bg:#070A12;--app-overlay-bg:#101622;--app-overlay-border:#29364A;--app-text-primary:#E7EDF5;--app-text-secondary:#A5B2C6;--app-accent:#5DE8F5;--z-buffer-modal:100;--app-danger:#FF7B86'
createApp(Harness).use(createPinia()).mount('#app')
