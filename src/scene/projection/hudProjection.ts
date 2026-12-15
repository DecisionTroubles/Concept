import * as THREE from 'three'
import { isChildOf } from '@/app/navigation/history'
import { COMPASS_RING_R } from '@/scene/controller/useSceneHudState'
import type { SceneSnapshot } from '@/scene/model/sceneSnapshot'
import type { CompassHudModel } from '@/scene/model/hudModel'

function toScreenPosition(
  position: Pick<THREE.Vector3, 'x' | 'y' | 'z'>,
  camera: THREE.PerspectiveCamera,
  viewport: { width: number; height: number; x?: number; y?: number }
) {
  const projected = new THREE.Vector3(position.x, position.y, position.z).project(camera)
  return {
    x: (viewport.x ?? 0) + ((projected.x + 1) / 2) * viewport.width,
    y: (viewport.y ?? 0) + ((-projected.y + 1) / 2) * viewport.height,
  }
}

function relationEdgeType(snapshot: SceneSnapshot, sourceId: string, targetId: string): string {
  const source = snapshot.nodes.find(node => node.id === sourceId)
  const forward = source?.connections.find(conn => conn.target_id === targetId)
  if (forward) return forward.edge_type
  const target = snapshot.nodes.find(node => node.id === targetId)
  const reverse = target?.connections.find(conn => conn.target_id === sourceId)
  if (reverse) return reverse.edge_type
  return 'Context'
}

function isConnectionVisible(snapshot: SceneSnapshot, connectionLayerIds: string[]): boolean {
  if (!snapshot.hasConnectionLayers) return true
  if (snapshot.activeConnectionLayerIds.length === 0) return false
  if (connectionLayerIds.length === 0) return false
  return connectionLayerIds.some(id => snapshot.activeConnectionLayerIds.includes(id))
}

export function projectHud(
  snapshot: SceneSnapshot,
  camera: THREE.PerspectiveCamera,
  viewport: { width: number; height: number; x?: number; y?: number } = {
    width: window.innerWidth,
    height: window.innerHeight,
  }
): CompassHudModel {
  camera.updateMatrixWorld(true)
  if (!snapshot.activeNodeId) {
    return { dots: [], center: null, neighborOrder: [], activeIndex: 0 }
  }

  if (snapshot.mode === 'solar' && snapshot.focusRootNodeId) {
    const root = snapshot.nodes.find(node => node.id === snapshot.focusRootNodeId)
    if (!root) {
      return { dots: [], center: null, neighborOrder: [], activeIndex: 0 }
    }

    const active = snapshot.nodes.find(node => node.id === snapshot.activeNodeId) ?? root
    const nodeMap = new Map(snapshot.nodes.map(node => [node.id, node]))
    const center = toScreenPosition(active, camera, viewport)
    const seen = new Set<string>([active.id])
    const candidates: Array<{ id: string; title: string; edgeType: string }> = []

    if (active.id === root.id) {
      for (const node of snapshot.nodes) {
        if (node.id !== root.id && isChildOf(node, root.id) && !seen.has(node.id)) {
          seen.add(node.id)
          candidates.push({ id: node.id, title: node.title, edgeType: relationEdgeType(snapshot, root.id, node.id) })
        }
      }
    } else {
      // When positioned on a child node, include visible connections, children, and the level root so you can step anywhere or back.
      for (const conn of active.connections) {
        if (!isConnectionVisible(snapshot, conn.connection_layer_ids)) continue
        const target = nodeMap.get(conn.target_id)
        if (!target || seen.has(target.id)) continue
        seen.add(target.id)
        candidates.push({ id: target.id, title: target.title, edgeType: conn.edge_type })
      }
      for (const node of snapshot.nodes) {
        if (!seen.has(node.id) && isChildOf(node, active.id)) {
          seen.add(node.id)
          candidates.push({ id: node.id, title: node.title, edgeType: 'Context' })
        }
      }
      if (!seen.has(root.id)) {
        seen.add(root.id)
        candidates.push({ id: root.id, title: `↑ ${root.title}`, edgeType: 'Context' })
      }
    }

    const neighbors = candidates
      .slice(0, 9)
      .map(item => {
        const node = nodeMap.get(item.id)!
        const screen = toScreenPosition(node, camera, viewport)
        return {
          id: item.id,
          title: item.title,
          edgeType: item.edgeType,
          angle: Math.atan2(screen.y - center.y, screen.x - center.x),
          screenX: screen.x,
          screenY: screen.y,
        }
      })
      .sort((a, b) => a.angle - b.angle)

    if (neighbors.length === 0) {
      const worldLikeSnapshot: SceneSnapshot = {
        ...snapshot,
        mode: 'world',
        activeNodeId: root.id,
      }
      return projectHud(worldLikeSnapshot, camera, viewport)
    }

    const dots = neighbors.map((item, idx) => {
      let ring = COMPASS_RING_R
      if (idx > 0) {
        const previous = neighbors[idx - 1]
        if (previous) {
          const gap = Math.abs(item.angle - previous.angle)
          if (gap < 0.23) ring += 16 + (0.23 - gap) * 55
        }
      }
      return {
        id: item.id,
        title: item.title,
        screenX: center.x + Math.cos(item.angle) * ring,
        screenY: center.y + Math.sin(item.angle) * ring,
        edgeType: item.edgeType,
        index: idx + 1,
      }
    })

    const activeIndex = Math.max(
      0,
      neighbors.findIndex(node => node.id === snapshot.activeNodeId)
    )
    return {
      dots,
      center,
      neighborOrder: neighbors.map(node => node.id),
      activeIndex,
    }
  }

  const selected = snapshot.nodes.find(node => node.id === snapshot.activeNodeId)
  if (!selected) {
    return { dots: [], center: null, neighborOrder: [], activeIndex: 0 }
  }
  const nodeMap = new Map(snapshot.nodes.map(node => [node.id, node]))
  const center = toScreenPosition(selected, camera, viewport)
  const seen = new Set<string>()
  const targets: Array<{ id: string; title: string; edgeType: string }> = []

  for (const conn of selected.connections) {
    if (!isConnectionVisible(snapshot, conn.connection_layer_ids)) continue
    const target = nodeMap.get(conn.target_id)
    if (!target || seen.has(target.id)) continue
    seen.add(target.id)
    targets.push({ id: target.id, title: target.title, edgeType: conn.edge_type })
  }

  // Include visible child nodes in world mode so 1-9 quick navigation works on level nodes too.
  for (const candidate of snapshot.nodes) {
    if (candidate.id === selected.id || seen.has(candidate.id)) continue
    if (!isChildOf(candidate, selected.id)) continue
    seen.add(candidate.id)
    targets.push({ id: candidate.id, title: candidate.title, edgeType: 'Context' })
  }

  const provisional = targets
    .slice(0, 9)
    .map((item, index) => {
      const node = nodeMap.get(item.id)!
      const screen = toScreenPosition(node, camera, viewport)
      return {
        item,
        index,
        title: item.title,
        angle: Math.atan2(screen.y - center.y, screen.x - center.x),
      }
    })
    .sort((a, b) => a.angle - b.angle)

  const dots = provisional.map((entry, idx) => {
    let ring = COMPASS_RING_R
    if (idx > 0) {
      const previous = provisional[idx - 1]
      if (previous) {
        const gap = Math.abs(entry.angle - previous.angle)
        if (gap < 0.23) ring += 16 + (0.23 - gap) * 55
      }
    }
    return {
      id: entry.item.id,
      title: entry.title,
      screenX: center.x + Math.cos(entry.angle) * ring,
      screenY: center.y + Math.sin(entry.angle) * ring,
      edgeType: entry.item.edgeType,
      index: idx + 1,
    }
  })

  return {
    dots,
    center,
    neighborOrder: provisional.map(entry => entry.item.id),
    activeIndex: 0,
  }
}
