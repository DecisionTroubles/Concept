import type { Node } from '@/bindings'
import { parentIds } from '@/app/navigation/history'
import type { PositionedNode } from '@/composables/useForceLayout'
interface SimNode {
  id: string
  x: number
  y: number
  z: number
  vx?: number
  vy?: number
  vz?: number
}

interface Vec3 {
  x: number
  y: number
  z: number
}

export interface ClusterLayoutOptions {
  membershipsByNodeId: Record<string, string[]>
  groupCohesionById?: Record<string, number>
  groupIntraSpacingById?: Record<string, number>
  interGroupSpacing?: number
}

export interface ForceLayoutOptions {
  mode?: 'solar' | 'force'
  activePerspectiveIds?: string[]
  cluster?: ClusterLayoutOptions
}

function randSeeded(seed: number): () => number {
  let s = seed >>> 0
  return () => {
    s = (1664525 * s + 1013904223) >>> 0
    return s / 4294967296
  }
}

function jitter3(seed: number, amount: number): Vec3 {
  const rnd = randSeeded(seed)
  return {
    x: (rnd() * 2 - 1) * amount,
    y: (rnd() * 2 - 1) * amount,
    z: (rnd() * 2 - 1) * amount,
  }
}

function buildGroupCenters(groupIds: string[], interGroupSpacing: number): Map<string, Vec3> {
  const centers = new Map<string, Vec3>()
  if (groupIds.length === 0) return centers
  const n = groupIds.length
  const ringRadius = Math.max(12, interGroupSpacing * (1.4 + Math.sqrt(n) * 0.55))
  for (let i = 0; i < n; i++) {
    const theta = (2 * Math.PI * i) / n
    const yWave = Math.sin(theta * 2.1) * Math.max(1.6, interGroupSpacing * 0.14)
    const groupId = groupIds[i]
    if (!groupId) continue
    centers.set(groupId, {
      x: ringRadius * Math.cos(theta),
      y: yWave,
      z: ringRadius * Math.sin(theta),
    })
  }
  return centers
}

function getNodeGroups(node: Node, cluster?: ClusterLayoutOptions): string[] {
  if (!cluster) return []
  return cluster.membershipsByNodeId[node.id] ?? []
}

function buildAnchorForNode(node: Node, centers: Map<string, Vec3>, cluster?: ClusterLayoutOptions): Vec3 | null {
  if (!cluster) return null
  const groups = getNodeGroups(node, cluster)
  if (groups.length === 0) return null

  let sumW = 0
  let x = 0
  let y = 0
  let z = 0
  for (const gid of groups) {
    const c = centers.get(gid)
    if (!c) continue
    const w = Math.max(0.2, cluster.groupCohesionById?.[gid] ?? 1)
    x += c.x * w
    y += c.y * w
    z += c.z * w
    sumW += w
  }
  if (sumW <= 0) return null
  return { x: x / sumW, y: y / sumW, z: z / sumW }
}

function sameGroup(nodeA: Node, nodeB: Node, cluster?: ClusterLayoutOptions): boolean {
  if (!cluster) return false
  const a = getNodeGroups(nodeA, cluster)
  const b = getNodeGroups(nodeB, cluster)
  if (a.length === 0 || b.length === 0) return false
  const set = new Set(a)
  return b.some(id => set.has(id))
}

export function systemPosition(anchor: Vec3, index: number, ringRadius: number): Vec3 {
  const ring = Math.floor(index / 8),
    angle = index * Math.PI * (3 - Math.sqrt(5))
  const radius = ringRadius * (ring + 1)
  return {
    x: anchor.x + Math.cos(angle) * radius,
    y: anchor.y - 1.8 - ring * 0.9 + Math.sin(angle * 2) * 0.75,
    z: anchor.z + Math.sin(angle) * radius,
  }
}

// ---------------------------------------------------------------------------
// Instant layout — shown on the first render tick so nodes are always visible
// even while the force simulation is computing in the background.
// ---------------------------------------------------------------------------
export function instantLayout(nodes: Node[], options?: ForceLayoutOptions): PositionedNode[] {
  const n = nodes.length
  if (n === 0) return []
  const cluster = options?.cluster
  const inter = cluster?.interGroupSpacing ?? 22
  const allGroupIds = cluster ? Array.from(new Set(Object.values(cluster.membershipsByNodeId).flat())).sort() : []
  const groupCenters = buildGroupCenters(allGroupIds, inter)
  const byId = new Map(nodes.map(node => [node.id, node]))
  const roots = nodes.filter(node => !parentIds(node).some(id => byId.has(id)))
  const children = new Map<string, Node[]>()
  for (const node of nodes)
    for (const parent of parentIds(node)) {
      const members = children.get(parent) ?? []
      members.push(node)
      children.set(parent, members)
    }
  const cache = new Map<string, PositionedNode>(),
    visiting = new Set<string>()
  function place(node: Node): PositionedNode {
    const cached = cache.get(node.id)
    if (cached) return cached
    const authored = [node.pos_x, node.pos_y, node.pos_z].every(value => value !== null && Number.isFinite(value))
    let position: Vec3
    if (authored) position = { x: node.pos_x!, y: node.pos_y!, z: node.pos_z! }
    else {
      const parents = parentIds(node)
        .map(id => byId.get(id))
        .filter((value): value is Node => Boolean(value))
      if (parents.length && !visiting.has(node.id)) {
        visiting.add(node.id)
        const first = parents[0]!
        const index = Math.max(
          0,
          (children.get(first.id) ?? []).findIndex(child => child.id === node.id)
        )
        position = systemPosition(place(first), index, 7.5)
        visiting.delete(node.id)
      } else {
        const index = Math.max(
          0,
          roots.findIndex(root => root.id === node.id)
        )
        const radius = index === 0 ? 0 : 18 * (1 + Math.floor((index - 1) / 8))
        const angle = (index - 1) * Math.PI * (3 - Math.sqrt(5))
        position = buildAnchorForNode(node, groupCenters, cluster) ?? {
          x: Math.cos(angle) * radius,
          y: index === 0 ? 0 : Math.cos(angle) * 4,
          z: Math.sin(angle) * radius,
        }
      }
    }
    const placed = { ...node, ...position }
    cache.set(node.id, placed)
    return placed
  }
  return nodes.map(place)
}

export async function calculateForceLayout(nodes: Node[], options?: ForceLayoutOptions): Promise<PositionedNode[]> {
  const d3 = await import('d3-force-3d')
  const count = nodes.length
  const cluster = options?.cluster
  const interGroupSpacing = Math.max(10, cluster?.interGroupSpacing ?? 24)
  const allGroupIds = cluster ? Array.from(new Set(Object.values(cluster.membershipsByNodeId).flat())).sort() : []
  const groupCenters = buildGroupCenters(allGroupIds, interGroupSpacing)

  // Golden-angle sphere distribution for diverse initial positions.
  const simNodes: SimNode[] = nodes.map((node, i) => {
    const phi = Math.acos(1 - (2 * (i + 0.5)) / count)
    const theta = Math.PI * (1 + Math.sqrt(5)) * i
    const r = 12
    const anchor = buildAnchorForNode(node, groupCenters, cluster)
    const j = jitter3(i * 2654435761, 2.2)
    return {
      id: node.id,
      x: node.pos_x ?? (anchor?.x ?? 0) + r * Math.sin(phi) * Math.cos(theta) * 0.35 + j.x,
      y: node.pos_y ?? (anchor?.y ?? 0) + r * Math.cos(phi) * 0.2 + j.y * 0.5,
      z: node.pos_z ?? (anchor?.z ?? 0) + r * Math.sin(phi) * Math.sin(theta) * 0.35 + j.z,
    }
  })

  const nodeIdSet = new Set(nodes.map(n => n.id))
  const nodeById = new Map<string, Node>(nodes.map(n => [n.id, n]))
  const activePerspectiveSet = options?.activePerspectiveIds?.length ? new Set(options.activePerspectiveIds) : null
  const simLinks: { source: string; target: string; inActivePerspective: boolean; weight: number }[] = []
  const seenPairs = new Map<string, number>()
  for (const node of nodes) {
    for (const conn of node.connections) {
      if (nodeIdSet.has(conn.target_id)) {
        const a = node.id < conn.target_id ? node.id : conn.target_id
        const b = node.id < conn.target_id ? conn.target_id : node.id
        const pairKey = `${a}::${b}`
        const inActive =
          !activePerspectiveSet ||
          conn.connection_layer_ids.some(id => activePerspectiveSet.has(id))
        const existingIndex = seenPairs.get(pairKey)
        if (existingIndex !== undefined) {
          const existing = simLinks[existingIndex]!
          if (inActive) existing.inActivePerspective = true
          existing.weight = Math.max(existing.weight, conn.weight)
          continue
        }
        seenPairs.set(pairKey, simLinks.length)
        simLinks.push({
          source: node.id,
          target: conn.target_id,
          inActivePerspective: inActive,
          weight: conn.weight,
        })
      }
    }
  }

  const intraDistanceByGroup = cluster?.groupIntraSpacingById ?? {}
  const linkDistance = (link: {
    source: SimNode | string
    target: SimNode | string
    inActivePerspective?: boolean
    weight?: number
  }) => {
    const sourceId = typeof link.source === 'string' ? link.source : link.source.id
    const targetId = typeof link.target === 'string' ? link.target : link.target.id
    const sourceNode = nodeById.get(sourceId)
    const targetNode = nodeById.get(targetId)
    if (!sourceNode || !targetNode) return 8
    const perspectiveFactor = link.inActivePerspective === false ? 1.45 : 0.85
    if (sameGroup(sourceNode, targetNode, cluster)) {
      const sourceGroups = getNodeGroups(sourceNode, cluster)
      const targetGroups = getNodeGroups(targetNode, cluster)
      const shared = sourceGroups.find(g => targetGroups.includes(g))
      const base = shared ? intraDistanceByGroup[shared] : undefined
      return Math.max(4.2, (base ?? 6.2) * 0.92 * perspectiveFactor)
    }
    return Math.max(6.0, interGroupSpacing * 0.55 * perspectiveFactor)
  }

  const clusterForce = (alpha: number) => {
    if (!cluster) return
    for (const simNode of simNodes) {
      const src = nodeById.get(simNode.id)
      if (!src) continue
      const groups = getNodeGroups(src, cluster)
      if (groups.length === 0) continue
      const anchor = buildAnchorForNode(src, groupCenters, cluster)
      if (!anchor) continue
      let localCohesion = 1
      for (const gid of groups) {
        localCohesion = Math.max(localCohesion, cluster.groupCohesionById?.[gid] ?? 1)
      }
      const k = 0.06 * localCohesion * alpha
      simNode.vx = (simNode.vx ?? 0) + (anchor.x - simNode.x) * k
      simNode.vy = (simNode.vy ?? 0) + (anchor.y - simNode.y) * (k * 0.75)
      simNode.vz = (simNode.vz ?? 0) + (anchor.z - simNode.z) * k
    }
  }

  // numDimensions = 3 activates z-axis forces.
  const simulation = d3
    .forceSimulation(simNodes, 3)
    .force('charge', d3.forceManyBody().strength(-145))
    .force(
      'link',
      d3
        .forceLink(simLinks)
        .id(d => d.id)
        .distance(linkDistance)
        .strength(0.38)
    )
    .force('cluster', clusterForce)
    .force('center', d3.forceCenter(0, 0, 0))
    .stop()

  for (let i = 0; i < 300; i++) simulation.tick()

  const posMap = new Map<string, SimNode>(simNodes.map(s => [s.id, s]))
  const result: PositionedNode[] = nodes.map(node => {
    const pos = posMap.get(node.id)!
    return { ...node, x: pos.x, y: pos.y, z: pos.z }
  })

  return result
}
