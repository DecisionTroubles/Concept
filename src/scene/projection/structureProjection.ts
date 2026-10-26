import { parentIds } from '@/app/navigation/history'
import type { PositionedNode } from '@/composables/useForceLayout'
import type { SceneSnapshotEdge } from '@/scene/model/sceneSnapshot'

/** Membership is organization, not a fabricated semantic relation or persisted edge. */
export function projectStructure(nodes: PositionedNode[]): SceneSnapshotEdge[] {
  const byId = new Map(nodes.map(node => [node.id, node]))
  return nodes.flatMap(child =>
    parentIds(child).flatMap(id => {
      const parent = byId.get(id)
      if (!parent) return []
      return [
        {
          id: `structure:${JSON.stringify([id, child.id])}`,
          sourceId: id,
          targetId: child.id,
          points: [
            [parent.x, parent.y, parent.z],
            [child.x, child.y, child.z],
          ] as [number, number, number][],
          color: '#7FA3E6',
          width: 2.4,
          opacity: 0.95,
          dashed: false,
          dashSize: 0,
          gapSize: 0.1,
          dashScale: 1,
        },
      ]
    })
  )
}
