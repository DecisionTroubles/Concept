<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { EditorState } from '@codemirror/state'
import { EditorView, keymap, lineNumbers } from '@codemirror/view'
import { defaultKeymap, history, historyKeymap } from '@codemirror/commands'
import { markdown } from '@codemirror/lang-markdown'
const model = defineModel<string>({ required: true })
const host = ref<HTMLElement | null>(null)
let editor: EditorView | undefined
onMounted(() => {
  if (!host.value) return
  editor = new EditorView({
    parent: host.value,
    state: EditorState.create({
      doc: model.value,
      extensions: [
        lineNumbers(),
        history(),
        markdown(),
        EditorView.lineWrapping,
        keymap.of([...defaultKeymap, ...historyKeymap]),
        EditorView.theme(
          {
            '&': { color: '#E7EDF5', backgroundColor: '#101622', minHeight: '180px' },
            '.cm-content': { padding: '12px', caretColor: '#5DE8F5' },
            '.cm-gutters': { color: '#A5B2C6', backgroundColor: '#101622', border: 'none' },
            '&.cm-focused': { outline: '1px solid #5DE8F5' },
          },
          { dark: true }
        ),
        EditorView.updateListener.of(update => {
          if (update.docChanged) model.value = update.state.doc.toString()
        }),
      ],
    }),
  })
})
watch(model, value => {
  if (editor && editor.state.doc.toString() !== value)
    editor.dispatch({ changes: { from: 0, to: editor.state.doc.length, insert: value } })
})
onBeforeUnmount(() => editor?.destroy())
</script>
<template><div ref="host" class="markdown-editor" /></template>
<style scoped>
.markdown-editor {
  border: 1px solid var(--app-overlay-border);
  border-radius: 6px;
  overflow: hidden;
  font-size: 14px;
}
</style>
