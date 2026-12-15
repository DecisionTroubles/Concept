import * as THREE from 'three'
import { relationStyle } from './relationStyle'
import type { PositionedNode } from '@/composables/useForceLayout'
import type { ConnectionLayer } from '@/bindings'
import type { GraphFocusState } from '@/scene/model/focusState'
import { isFocusVisibleEdge } from '@/scene/projection/focusProjection'
import type { SceneSnapshotEdge } from '@/scene/model/sceneSnapshot'

export function projectEdges(
  nodes: PositionedNode[],
  focusState: GraphFocusState,
  activeConnectionLayerIds: string[],
  connectionLayers: ConnectionLayer[],
  hasConnectionLayers: boolean
): SceneSnapshotEdge[] {
  const nodeMap = new Map<string, PositionedNode>(nodes.map(node => [node.id, node]))
  const selectedLayerSet = new Set(activeConnectionLayerIds)
  const layersById = new Map(connectionLayers.map(layer => [layer.id, layer]))
  const result: SceneSnapshotEdge[] = []
  const seenEdgeIds = new Set<string>()
  const bundles = new Map<
    string,
    Array<
      SceneSnapshotEdge & {
        source: PositionedNode
        target: PositionedNode
        shape: 'straight' | 'arc' | 'wave'
        arcHeight: number
      }
    >
  >()

  for (const node of nodes) {
    for (const conn of node.connections) {
      if (seenEdgeIds.has(conn.id)) continue
      seenEdgeIds.add(conn.id)
      if (!isFocusVisibleEdge(focusState, node.id, conn)) continue
      if (
        hasConnectionLayers &&
        (selectedLayerSet.size === 0 ||
          (conn.connection_layer_ids.length > 0 && !conn.connection_layer_ids.some(id => selectedLayerSet.has(id))))
      ) {
        continue
      }

      const source = nodeMap.get(conn.source_id)
      const target = nodeMap.get(conn.canonical_target_id)
      if (!source || !target) continue
      const style = relationStyle(
        conn.connection_layer_ids
          .filter(id => !hasConnectionLayers || selectedLayerSet.has(id))
          .map(id => layersById.get(id))
          .find(Boolean),
        conn.edge_type,
        conn.metadata,
        conn.style
      )
      const a = node.id < conn.target_id ? node.id : conn.target_id
      const b = node.id < conn.target_id ? conn.target_id : node.id
      const pairKey = `${a}::${b}`
      const row = {
        id: conn.id,
        sourceId: source.id,
        targetId: target.id,
        points: [] as [number, number, number][],
        color: style.color,
        width: style.width,
        opacity: style.opacity,
        dashed: style.dashSize > 0,
        dashSize: style.dashSize,
        gapSize: style.gapSize,
        dashScale: 1,
        source,
        target,
        shape: style.shape,
        arcHeight: style.shape === 'straight' ? 0 : style.arcHeight || 0.9,
      }
      const bucket = bundles.get(pairKey)
      if (bucket) bucket.push(row)
      else bundles.set(pairKey, [row])
    }
  }

  const up = new THREE.Vector3(0, 1, 0)
  const xAxis = new THREE.Vector3(1, 0, 0)
  const dir = new THREE.Vector3()
  const normal = new THREE.Vector3()

  for (const bundle of bundles.values()) {
    const count = bundle.length
    for (let i = 0; i < count; i += 1) {
      const row = bundle[i]
      if (!row) continue
      const lane = i - (count - 1) / 2
      const offsetStrength = 0.38
      const src = row.source
      const tgt = row.target
      dir.set(tgt.x - src.x, tgt.y - src.y, tgt.z - src.z)
      if (dir.lengthSq() < 1e-6) continue
      dir.normalize()
      normal.crossVectors(dir, up)
      if (normal.lengthSq() < 1e-6) normal.crossVectors(dir, xAxis)
      normal.normalize()
      const totalOffset = row.arcHeight + (count > 1 && lane !== 0 ? offsetStrength * lane : 0)

      if (totalOffset !== 0 || row.shape === 'wave') {
        const from = new THREE.Vector3(src.x, src.y, src.z),
          to = new THREE.Vector3(tgt.x, tgt.y, tgt.z)
        row.points = Array.from({ length: 25 }, (_, index) => {
          const t = index / 24
          const offset =
            row.shape === 'wave'
              ? Math.sin(t * Math.PI * 6) * Math.sin(t * Math.PI) * totalOffset
              : 4 * t * (1 - t) * totalOffset
          return from.clone().lerp(to, t).addScaledVector(normal, offset).toArray() as [number, number, number]
        })
      } else {
        row.points = [
          [src.x, src.y, src.z],
          [tgt.x, tgt.y, tgt.z],
        ]
      }
      result.push({
        id: row.id,
        sourceId: row.sourceId,
        targetId: row.targetId,
        points: row.points,
        color: row.color,
        width: row.width,
        opacity: row.opacity,
        dashed: row.dashed,
        dashSize: row.dashSize,
        gapSize: row.gapSize,
        dashScale: row.dashScale,
      })
    }
  }

  return result
}
