import { computed, type Ref } from 'vue'
import type { ConnectionLayer, EdgeRef, Node } from '@/bindings'
import { parentIds } from '@/app/navigation/history'

export interface PerspectiveEdgeGroup {
  perspective: ConnectionLayer | null
  perspectiveId: string
  edges: Array<{ edge: EdgeRef; neighbor: Node | null }>
}

export interface KnowledgeHierarchy {
  byId: Map<string, Node>
  childrenById: Map<string, Node[]>
  depthById: Map<string, number>
  maxDepth: number
  roots: Node[]
  levelPath: (nodeId: string | null) => Node[]
  groupedConnections: (node: Node) => PerspectiveEdgeGroup[]
}

/** Build a pure, cycle-safe level & perspective index over loaded pack nodes. */
export function buildKnowledgeHierarchy(
  nodes: readonly Node[],
  perspectives: readonly ConnectionLayer[],
  declaredRootIds: readonly string[] = []
): KnowledgeHierarchy {
  const byId = new Map<string, Node>(nodes.map(n => [n.id, n]))
  const childrenById = new Map<string, Node[]>()
  for (const n of nodes) childrenById.set(n.id, [])

  for (const n of nodes) {
    for (const pid of parentIds(n)) {
      const list = childrenById.get(pid)
      if (list) list.push(n)
    }
  }

  const depthById = new Map<string, number>()
  const visiting = new Set<string>()
  function computeDepth(id: string): number {
    const cached = depthById.get(id)
    if (cached !== undefined) return cached
    if (visiting.has(id)) return 0
    visiting.add(id)
    const node = byId.get(id)
    const parents = node ? parentIds(node).filter(pid => byId.has(pid)) : []
    const depth = parents.length ? Math.min(...parents.map(pid => computeDepth(pid) + 1)) : 0
    visiting.delete(id)
    depthById.set(id, depth)
    return depth
  }

  let maxDepth = 0
  for (const n of nodes) {
    const d = computeDepth(n.id)
    if (d > maxDepth) maxDepth = d
  }

  const declared = declaredRootIds.filter(id => byId.has(id))
  const roots = declared.length
    ? declared.map(id => byId.get(id)!).filter(Boolean)
    : nodes.filter(n => !parentIds(n).some(pid => byId.has(pid)))

  function levelPath(nodeId: string | null): Node[] {
    if (!nodeId) return []
    const chain: Node[] = []
    const seen = new Set<string>()
    let cursor = byId.get(nodeId) ?? null
    while (cursor && !seen.has(cursor.id)) {
      seen.add(cursor.id)
      chain.unshift(cursor)
      const firstParent = parentIds(cursor).find(pid => byId.has(pid))
      cursor = firstParent ? (byId.get(firstParent) ?? null) : null
    }
    return chain
  }

  const perspectiveById = new Map<string, ConnectionLayer>(perspectives.map(p => [p.id, p]))

  function groupedConnections(node: Node): PerspectiveEdgeGroup[] {
    const groups = new Map<string, PerspectiveEdgeGroup>()
    for (const edge of node.connections) {
      const pids = edge.connection_layer_ids.length ? edge.connection_layer_ids : ['__general__']
      const neighbor = byId.get(edge.target_id) ?? null
      for (const pid of pids) {
        let bucket = groups.get(pid)
        if (!bucket) {
          bucket = {
            perspective: pid === '__general__' ? null : (perspectiveById.get(pid) ?? null),
            perspectiveId: pid,
            edges: [],
          }
          groups.set(pid, bucket)
        }
        bucket.edges.push({ edge, neighbor })
      }
    }
    return Array.from(groups.values()).sort(
      (a, b) => (a.perspective?.display_order ?? 999) - (b.perspective?.display_order ?? 999)
    )
  }

  return { byId, childrenById, depthById, maxDepth, roots, levelPath, groupedConnections }
}

export function useKnowledgeHierarchy(
  nodes: Ref<readonly Node[]>,
  perspectives: Ref<readonly ConnectionLayer[]>,
  declaredRootIds?: Ref<readonly string[]>
) {
  return computed(() => buildKnowledgeHierarchy(nodes.value, perspectives.value, declaredRootIds?.value ?? []))
}
