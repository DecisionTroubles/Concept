import { parentIds, isChildOf } from '@/app/navigation/history'
import type { PositionedNode } from '@/composables/useForceLayout'
import type { GraphFocusState } from '@/scene/model/focusState'
import { systemPosition } from '@/scene/layout/forceLayout'

export interface FocusViewConfig {
  rings: number
  ringRadius: number
  maxNeighbors: number
  rootNoteIds?: string[]
  depthHorizon?: number | 'all'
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

function collectByHorizon(
  positionedNodes: PositionedNode[],
  seedIds: Set<string>,
  horizon: number | 'all'
): PositionedNode[] {
  const maxSteps = horizon === 'all' ? Number.POSITIVE_INFINITY : Math.max(0, horizon)
  if (maxSteps === 0) return positionedNodes.filter(node => seedIds.has(node.id))
  const included = new Set<string>(seedIds)
  let frontier = new Set<string>(seedIds)
  for (let step = 0; step < maxSteps && frontier.size > 0; step++) {
    const next = new Set<string>()
    for (const node of positionedNodes) {
      if (included.has(node.id)) continue
      if (parentIds(node).some(parent => frontier.has(parent))) {
        included.add(node.id)
        next.add(node.id)
      }
    }
    frontier = next
  }
  return positionedNodes.filter(node => included.has(node.id))
}

export function projectFocusNodes(
  positionedNodes: PositionedNode[],
  focusState: GraphFocusState,
  config: FocusViewConfig
) {
  const horizon = config.depthHorizon ?? 1
  const knownIds = new Set(positionedNodes.map(node => node.id))
  const declared = config.rootNoteIds?.filter(id => knownIds.has(id)) ?? []
  const roots = new Set(
    declared.length
      ? declared
      : positionedNodes.filter(node => !parentIds(node).some(id => knownIds.has(id))).map(node => node.id)
  )
  const worldNodes = collectByHorizon(positionedNodes, roots, horizon)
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
  const placedChildren: PositionedNode[] = []
  for (const [index, node] of focusChildren.slice(0, config.maxNeighbors).entries()) {
    const placed = snapshotNode(node, systemPosition(root, index, config.ringRadius))
    result.push(placed)
    placedChildren.push(placed)
  }

  if (horizon !== 1) {
    const included = new Set(result.map(n => n.id))
    let frontier = placedChildren
    const maxExtra = horizon === 'all' ? 8 : Math.max(0, horizon - 1)
    for (let step = 0; step < maxExtra && frontier.length > 0; step++) {
      const nextFrontier: PositionedNode[] = []
      for (const parent of frontier) {
        const grandchildren = positionedNodes.filter(
          candidate => !included.has(candidate.id) && isChildOf(candidate, parent.id)
        )
        for (const [idx, child] of grandchildren.slice(0, config.maxNeighbors).entries()) {
          const placed = snapshotNode(child, systemPosition(parent, idx, config.ringRadius * 0.72))
          included.add(placed.id)
          result.push(placed)
          nextFrontier.push(placed)
        }
      }
      frontier = nextFrontier
    }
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
