import type { GraphResourceState, GraphSessionState } from '@/stores/graph/shared'
import type { ReturnTypeUseSettings } from '@/stores/graph/types'
import { createSolarFocusState, createWorldFocusState } from '@/scene/model/focusState'
import { isChildOf, parentIds, cloneFrame, type NavigationFrame } from '@/app/navigation/history'
interface Options {
  state: GraphResourceState
  session: GraphSessionState
  settings: ReturnTypeUseSettings
  setConnectionLayerSelection: (ids: string[]) => void
}
export function createGraphFocusActions({ state, session, settings, setConnectionLayerSelection }: Options) {
  function frame(): NavigationFrame {
    return cloneFrame({
      focus: session.focusState.value,
      selectedNodeId: session.selectedNodeId.value,
      connectionLayerIds: state.activeConnectionLayerIds.value,
      layerIds: state.activeLayerIds.value,
      camera: session.navigationCamera.value,
    })
  }
  function apply(next: NavigationFrame) {
    session.focusState.value = { ...next.focus }
    session.selectedNodeId.value = next.selectedNodeId
    session.navigationCamera.value = cloneFrame(next).camera
    setConnectionLayerSelection(next.connectionLayerIds)
    if (next.layerIds) state.activeLayerIds.value = [...next.layerIds]
    session.focusViewVersion.value++
    session.cameraRestoreVersion.value++
  }
  function openFocusView(rootId?: string | null) {
    const id = rootId ?? session.selectedNodeId.value
    if (!id || !state.nodes.value.some(node => node.id === id)) return
    if (session.focusState.value.mode === 'solar' && session.focusState.value.rootNodeId === id) return
    session.navigationBack.value.push(frame())
    session.navigationForward.value = []
    session.focusState.value = createSolarFocusState(id)
    session.selectedNodeId.value = id
    session.focusViewVersion.value++
    const mode = settings.getWorldSettings(state.worldConfig.value?.id ?? null).focusOverlayEntryMode
    if (mode === 'all') setConnectionLayerSelection(state.connectionLayers.value.map(layer => layer.id))
    else if (mode === 'none') setConnectionLayerSelection([])
  }
  function focusNote(id: string) {
    if (!state.nodes.value.some(node => node.id === id)) return
    const hasChildren = state.nodes.value.some(node => node.parent_node_ids.includes(id) || node.parent_node_id === id)
    if (hasChildren) openFocusView(id)
    else {
      const node = state.nodes.value.find(node => node.id === id)!
      const current = session.focusState.value
      const parent = parentIds(node).find(parent => state.nodes.value.some(note => note.id === parent))
      const deepFromOverview =
        current.mode === 'world' &&
        parent &&
        state.nodes.value.some(note => note.id === parent && parentIds(note).length > 0)
      if (
        deepFromOverview ||
        (current.mode === 'solar' && !isChildOf(node, current.rootNodeId) && id !== current.rootNodeId)
      ) {
        if (parent) openFocusView(parent)
        else goWorldOverview()
      }
      if (session.focusState.value.mode === 'solar') setFocusCursorNode(id)
    }
    session.selectedNodeId.value = id
    session.focusVersion.value++
  }
  function goNavigationBack() {
    const previous = session.navigationBack.value.pop()
    if (!previous) return
    session.navigationForward.value.push(frame())
    apply(previous)
  }
  function goNavigationForward() {
    const next = session.navigationForward.value.pop()
    if (!next) return
    session.navigationBack.value.push(frame())
    apply(next)
  }
  function closeFocusView() {
    if (session.navigationBack.value.length) {
      const preserve = !settings.getWorldSettings(state.worldConfig.value?.id ?? null).restoreOverlaySelectionOnExit
      const overlays = [...state.activeConnectionLayerIds.value]
      goNavigationBack()
      if (preserve) setConnectionLayerSelection(overlays)
      return
    }
    session.focusState.value = createWorldFocusState()
    session.focusViewVersion.value++
  }
  function toggleFocusView(rootId?: string | null) {
    const id = rootId ?? session.selectedNodeId.value
    if (session.focusState.value.mode === 'solar' && session.focusState.value.rootNodeId === id) closeFocusView()
    else openFocusView(id)
  }
  function setFocusCursorNode(id: string | null) {
    if (id && session.focusState.value.mode === 'solar')
      session.focusState.value = createSolarFocusState(session.focusState.value.rootNodeId, id)
  }
  function selectFocusNode(id: string) {
    setFocusCursorNode(id)
    session.selectedNodeId.value = id
  }
  function goWorldOverview() {
    if (session.focusState.value.mode === 'world') return
    session.navigationBack.value.push(frame())
    session.navigationForward.value = []
    session.focusState.value = createWorldFocusState()
    if (session.selectedNodeId.value) {
      let cursor = state.nodes.value.find(n => n.id === session.selectedNodeId.value) ?? null
      const seen = new Set<string>()
      while (cursor && !seen.has(cursor.id)) {
        seen.add(cursor.id)
        const pid = parentIds(cursor).find(id => state.nodes.value.some(n => n.id === id))
        if (!pid) break
        cursor = state.nodes.value.find(n => n.id === pid) ?? null
      }
      if (cursor) session.selectedNodeId.value = cursor.id
    }
    session.focusViewVersion.value++
  }
  return {
    openFocusView,
    closeFocusView,
    toggleFocusView,
    setFocusCursorNode,
    selectFocusNode,
    goNavigationBack,
    goNavigationForward,
    goWorldOverview,
    focusNote,
  }
}
