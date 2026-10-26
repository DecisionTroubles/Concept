import type { GraphFocusState } from '@/scene/model/focusState'

export interface CameraState {
  position: [number, number, number]
  target: [number, number, number]
}
export interface NavigationFrame {
  focus: GraphFocusState
  selectedNodeId: string | null
  layerIds?: string[]
  connectionLayerIds: string[]
  camera: CameraState
}
export function cloneFrame(frame: NavigationFrame): NavigationFrame {
  return {
    focus: { ...frame.focus },
    selectedNodeId: frame.selectedNodeId,
    connectionLayerIds: [...frame.connectionLayerIds],
    layerIds: frame.layerIds ? [...frame.layerIds] : undefined,
    camera: { position: [...frame.camera.position], target: [...frame.camera.target] },
  }
}

export function parentIds(node: { parent_node_id: string | null; parent_node_ids?: string[] }): string[] {
  return node.parent_node_ids?.length ? node.parent_node_ids : node.parent_node_id ? [node.parent_node_id] : []
}

export function isChildOf(node: Parameters<typeof parentIds>[0], id: string): boolean {
  return parentIds(node).includes(id)
}
