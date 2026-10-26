import { parentIds, isChildOf } from '@/app/navigation/history'
import type { PositionedNode } from '@/composables/useForceLayout'
import type { GraphFocusState } from '@/scene/model/focusState'
import { systemPosition } from '@/scene/layout/forceLayout'

export interface FocusViewConfig {
  rings: number
  ringRadius: number
  maxNeighbors: number
  rootNoteIds?: string[]
}

export function isSublayerNode(node: { parent_node_id: string | null }): boolean {
  return parentIds(node).length > 0
}

export function focusParentId(node: { parent_node_id: string | null } | null | undefined): string | null {
  return node?.parent_node_id ?? null
}

function snapshotConnections(node: PositionedNode): PositionedNode['connections'] {
  return node.connections.map(conn => ({
    ...conn,
    connection_layer_ids: [...conn.connection_layer_ids],
  }))
}

export function snapshotNode(node: PositionedNode, position?: Pick<PositionedNode, 'x' | 'y' | 'z'>): PositionedNode {
  return {
    ...node,
    note_fields: { ...node.note_fields },
    tags: [...node.tags],
    connections: snapshotConnections(node),
    x: position?.x ?? node.x,
    y: position?.y ?? node.y,
    z: position?.z ?? node.z,
  }
}

export function projectFocusNodes(
  positionedNodes: PositionedNode[],
  focusState: GraphFocusState,
  config: FocusViewConfig
) {
  const knownIds = new Set(positionedNodes.map(node => node.id))
  const declared = config.rootNoteIds?.filter(id => knownIds.has(id)) ?? []
  const roots = new Set(
    declared.length
      ? declared
      : positionedNodes.filter(node => !parentIds(node).some(id => knownIds.has(id))).map(node => node.id)
  )
  const worldNodes = positionedNodes.filter(
    node => roots.has(node.id) || parentIds(node).some(parent => roots.has(parent))
  )
  if (focusState.mode !== 'solar') {
    return {
      mode: 'world' as const,
      nodes: worldNodes.map(node => snapshotNode(node)),
    }
  }

  const root = positionedNodes.find(node => node.id === focusState.rootNodeId)
  if (!root) {
    return {
      mode: 'world' as const,
      nodes: worldNodes.map(node => snapshotNode(node)),
    }
  }

  const focusChildren = positionedNodes.filter(node => isChildOf(node, root.id))

  const result: PositionedNode[] = [snapshotNode(root)]
  for (const [index, node] of focusChildren.slice(0, config.maxNeighbors).entries()) {
    result.push(snapshotNode(node, systemPosition(root, index, config.ringRadius)))
  }

  return {
    mode: 'solar' as const,
    nodes: result,
  }
}

export function isFocusVisibleEdge(
  _focusState: GraphFocusState,
  _nodeId: string,
  _conn: { target_id: string }
): boolean {
  return true
}
