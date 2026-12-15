import * as THREE from 'three'
import type { PositionedNode } from '@/composables/useForceLayout'
import { extractGroupTags } from '@/core/effect/schemas'

export interface VisualProjectionInput {
  nodes: PositionedNode[]
  activeNodeId: string | null
  hoveredNodeId: string | null
  pinnedNodeIds: string[]
  activePerspectiveIds?: string[]
  themeVars: Record<string, string>
}

function nodeRadius(node: PositionedNode): number {
  const depthScale = node.depth === 0 ? 0.16 : 0
  const childBoost = Math.min(0.24, (node.child_ids?.length ?? 0) * 0.04)
  return Math.min(1.5, Math.max(0.55, 0.65 + (node.weight ?? 1) * 0.18 + depthScale + childBoost))
}

function isPriorityLabelNode(node: PositionedNode, pinned: boolean): boolean {
  if (pinned) return true
  if (node.depth === 0) return true
  if ((node.child_ids?.length ?? 0) >= 2) return true
  if ((node.weight ?? 1) >= 1.35) return true
  return node.connections.length >= 3
}

export function projectVisualState(input: VisualProjectionInput) {
  const typeColors: Record<string, string> = {
    grammar: input.themeVars['--app-node-grammar'] ?? '#6aa8ff',
    kanji: input.themeVars['--app-node-kanji'] ?? '#ffb347',
    vocab: input.themeVars['--app-node-vocab'] ?? '#39e58f',
    particle: input.themeVars['--app-node-particle'] ?? '#ff7096',
    concept: input.themeVars['--app-node-concept'] ?? '#9f83ff',
    root: input.themeVars['--app-node-root'] ?? '#8fd8ff',
  }

  const emissiveByType: Record<string, string> = {
    grammar: new THREE.Color(typeColors.grammar).multiplyScalar(0.42).getStyle(),
    kanji: new THREE.Color(typeColors.kanji).multiplyScalar(0.38).getStyle(),
    vocab: new THREE.Color(typeColors.vocab).multiplyScalar(0.38).getStyle(),
    particle: new THREE.Color(typeColors.particle).multiplyScalar(0.38).getStyle(),
    concept: new THREE.Color(typeColors.concept).multiplyScalar(0.38).getStyle(),
    root: new THREE.Color(typeColors.root).multiplyScalar(0.36).getStyle(),
  }

  const nodeMap = new Map(input.nodes.map(node => [node.id, node]))
  const activeNode = input.activeNodeId ? (nodeMap.get(input.activeNodeId) ?? null) : null
  const neighborIds = new Set(
    activeNode ? activeNode.connections.map(conn => conn.target_id).filter(id => nodeMap.has(id)) : []
  )
  const pinnedSet = new Set(input.pinnedNodeIds)
  const hoveredGroups = new Set(
    extractGroupTags((input.hoveredNodeId ? nodeMap.get(input.hoveredNodeId) : activeNode)?.tags ?? [])
  )

  return input.nodes.map(node => {
    const pinned = pinnedSet.has(node.id)
    const selected = input.activeNodeId === node.id
    const hovered = input.hoveredNodeId === node.id
    const neighbor = neighborIds.has(node.id)
    const groupIds = extractGroupTags(node.tags)
    const inFocusedGroup = hoveredGroups.size === 0 || groupIds.some(groupId => hoveredGroups.has(groupId))
    const activePerspectiveSet = input.activePerspectiveIds?.length ? new Set(input.activePerspectiveIds) : null
    const participatesInPerspective =
      !activePerspectiveSet ||
      selected ||
      neighbor ||
      node.connections.some(
        conn =>
          conn.connection_layer_ids.length === 0 ||
          conn.connection_layer_ids.some(pid => activePerspectiveSet.has(pid))
      )
    const baseColor = typeColors[node.node_type] ?? '#6aa8ff'
    const baseEmissive = emissiveByType[node.node_type] ?? '#2b5ec9'

    let color = baseColor
    let emissive = baseEmissive
    let emissiveIntensity = 1.05
    if (selected && pinned) {
      color = '#ffcf66'
      emissive = '#7a4a00'
      emissiveIntensity = 2.15
    } else if (selected) {
      color = '#ffffff'
      emissive = '#7f8fff'
      emissiveIntensity = 2.15
    } else if (pinned) {
      color = '#ff9f1a'
      emissive = '#6a3f00'
      emissiveIntensity = 1
    } else if (neighbor) {
      color = new THREE.Color(baseColor).lerp(new THREE.Color('#8fd4ff'), 0.55).getStyle()
      emissive = '#1a4aee'
      emissiveIntensity = 1.1
    } else if (node.learned) {
      color = '#3dd68c'
      emissive = '#1a6644'
      emissiveIntensity = 0.8
    } else if (!inFocusedGroup || !participatesInPerspective) {
      color = new THREE.Color(baseColor).multiplyScalar(0.55).getStyle()
      emissiveIntensity = 0.45
    }

    return {
      node,
      parentNodeId: node.parent_node_id ?? null,
      radius: nodeRadius(node),
      scale: hovered ? 1.25 : hoveredGroups.size > 0 && inFocusedGroup ? 1.09 : 1,
      color,
      emissive,
      emissiveIntensity,
      neighbor,
      hovered,
      selected,
      pinned,
      progressStatus:
        node.progress_status === 'learning' || node.progress_status === 'review' || node.progress_status === 'mastered'
          ? (node.progress_status as 'learning' | 'review' | 'mastered')
          : ('new' as const),
      labelPriority: isPriorityLabelNode(node, pinned) ? ('high' as const) : ('normal' as const),
    }
  })
}
