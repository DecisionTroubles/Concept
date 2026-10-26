import { readonly, ref } from 'vue'

export type EditorMode = 'normal' | 'fly' | 'graph' | 'author'

const mode = ref<EditorMode>('normal')
let returnMode: EditorMode = 'normal'

const jumpList: string[] = []
let lastNodeId: string | null = null

export function useEditorMode() {
  function enterFly() {
    if (mode.value === 'fly') return
    returnMode = mode.value
    mode.value = 'fly'
  }
  function leaveFly() {
    if (mode.value === 'fly') mode.value = returnMode === 'graph' && !lastNodeId ? 'normal' : returnMode
  }
  function toggleFly() {
    if (mode.value === 'fly') leaveFly()
    else enterFly()
  }

  function enterNormal() {
    mode.value = 'normal'
  }

  function enterGraph() {
    const graphStore = useGraphStore()
    if (graphStore.selectedNodeId) mode.value = 'graph'
  }

  function enterAuthor() {
    mode.value = 'author'
  }

  function escapeFromCurrentMode() {
    if (mode.value === 'fly') {
      leaveFly()
      return
    }
    if (mode.value === 'graph') {
      const graphStore = useGraphStore()
      graphStore.clearSelection()
      mode.value = 'normal'
      return
    }
    if (mode.value === 'author') {
      mode.value = 'graph'
    }
  }

  function onNodeSelected(id: string | null) {
    if (id) {
      if (lastNodeId && lastNodeId !== id) {
        jumpList.push(lastNodeId)
        if (jumpList.length > 20) jumpList.shift()
      }
      lastNodeId = id
      if (mode.value !== 'author' && mode.value !== 'fly') mode.value = 'graph'
      return
    }
    lastNodeId = null
    if (mode.value === 'graph') mode.value = 'normal'
  }

  function jumpBack(): string | null {
    return jumpList.pop() ?? null
  }

  return {
    mode: readonly(mode),
    enterFly,
    leaveFly,
    toggleFly,
    enterNormal,
    enterGraph,
    enterAuthor,
    escapeFromCurrentMode,
    onNodeSelected,
    jumpBack,
  }
}
