import { useEventListener } from '@vueuse/core'
import { useSurfaces } from '@/app/shell/surfaces'
import { useGraphStore } from '@/stores/graph'
import { useSettings } from '@/composables/useSettings'
import { useEditorMode } from '@/composables/useEditorMode'

export function isTextEntry(target: EventTarget | null) {
  return (
    target instanceof Element &&
    Boolean(
      target.closest(
        'input,textarea,select,[contenteditable]:not([contenteditable="false"]),[role="textbox"],.cm-editor'
      )
    )
  )
}

/** Global window commands run before contextual scene/dialog handlers. */
export function useWorkspaceShortcuts() {
  const surfaces = useSurfaces(),
    graph = useGraphStore(),
    settings = useSettings(),
    mode = useEditorMode()
  useEventListener(
    window,
    'keydown',
    event => {
      if (event.defaultPrevented || event.repeat || event.isComposing || surfaces.shortcutCapture.value) return
      const key = event.key.toLowerCase()
      let action: (() => void) | undefined
      if ((event.ctrlKey || event.metaKey) && !event.altKey && key === 'k') action = () => surfaces.toggle('search')
      else if (event.key === 'Escape' && surfaces.current.value.kind !== 'scene') action = () => surfaces.close()
      else if (!event.ctrlKey && !event.metaKey && !event.altKey && !isTextEntry(event.target)) {
        if (key === settings.keys.progressOverlay.toLowerCase()) action = () => surfaces.toggle('progress')
        else if (key === settings.keys.pinnedBuffer.toLowerCase()) action = () => surfaces.toggleBuffer('pinned')
        else if (key === settings.keys.mapBuffer.toLowerCase()) action = () => surfaces.toggleBuffer('map')
        else if (key === settings.keys.packsBuffer.toLowerCase() || key === settings.keys.worldPicker.toLowerCase())
          action = () => surfaces.toggle('library')
        else if (key === settings.keys.settings.toLowerCase()) action = () => surfaces.toggle('settings')
        else if (key === settings.keys.search.toLowerCase()) action = () => surfaces.toggle('search')
        else if (
          key === settings.keys.editNode.toLowerCase() &&
          mode.mode.value !== 'fly' &&
          mode.mode.value !== 'author' &&
          graph.selectedNodeId
        )
          action = () => surfaces.toggle('editor')
        else if (
          (event.key === 'Enter' || key === settings.keys.openNode.toLowerCase()) &&
          graph.selectedNodeId &&
          ['scene', 'reader'].includes(surfaces.current.value.kind) &&
          !(event.target instanceof Element && event.target.closest('button,a[href],[role=button]'))
        )
          action = () => surfaces.toggle('reader')
      }
      if (!action) return
      event.preventDefault()
      event.stopImmediatePropagation()
      action()
    },
    { capture: true }
  )
}
