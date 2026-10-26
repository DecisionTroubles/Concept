import { describe, it, expect } from 'vitest'
import * as THREE from 'three'
import { useEditorMode } from '@/composables/useEditorMode'
import { useSettings } from '@/composables/useSettings'
import { lookFlyCamera, moveCamera, clearOrbitInertia } from '@/scene/controller/cameraMovement'
import { projectStructure } from '@/scene/projection/structureProjection'
import { projectHud } from '@/scene/projection/hudProjection'
import { projectVisualState } from '@/scene/projection/visualProjection'
import { note } from './fixtures'

describe('fly mode and legacy system rendering', () => {
  it('switches controls during pending orbit inertia without jumping the view', () => {
    const camera = new THREE.PerspectiveCamera()
    camera.position.set(8, 6, 12)
    camera.lookAt(0, 0, 0)
    const position = camera.position.clone(),
      rotation = camera.quaternion.clone()
    const controls = {
      target: new THREE.Vector3(),
      enableDamping: true,
      update: () => {
        camera.position.x += 10
        camera.rotation.y += 1
        controls.target.x += 5
      },
    }
    clearOrbitInertia(camera, controls)
    expect(camera.position.distanceTo(position)).toBe(0)
    expect(camera.quaternion.angleTo(rotation)).toBeLessThan(1e-7)
    expect(controls.target.length()).toBe(0)
    expect(controls.enableDamping).toBe(true)
  })
  it('toggles repeatedly, restores the previous mode and survives selection updates', () => {
    const mode = useEditorMode()
    mode.enterNormal()
    mode.onNodeSelected('a')
    for (let i = 0; i < 3; i++) {
      mode.toggleFly()
      expect(mode.mode.value).toBe('fly')
      mode.onNodeSelected('b')
      expect(mode.mode.value).toBe('fly')
      mode.toggleFly()
      expect(mode.mode.value).toBe('graph')
    }
    mode.enterNormal()
  })
  it('looks around from a fixed position and moves in the direction of view', () => {
    const camera = new THREE.PerspectiveCamera()
    camera.position.set(8, 6, 12)
    camera.lookAt(0, 0, 0)
    const target = new THREE.Vector3(),
      before = camera.position.clone()
    const orientation = camera.quaternion.clone()
    lookFlyCamera(camera, target, 120, -80)
    expect(camera.position.distanceTo(before)).toBe(0)
    expect(camera.quaternion.angleTo(orientation)).toBeGreaterThan(0.1)
    const forward = camera.getWorldDirection(new THREE.Vector3())
    moveCamera(camera, target, new Set(['w']), useSettings().keys, 'fly', 0.05)
    expect(camera.position.clone().sub(before).normalize().dot(forward)).toBeCloseTo(1)
    lookFlyCamera(camera, target, 0, -100000)
    expect(camera.quaternion.toArray().every(Number.isFinite)).toBe(true)
  })
  it('draws membership links for the old starter without inventing semantic relations', () => {
    const nodes = [
      { ...note('welcome'), x: 0, y: 0, z: 0 },
      { ...note('explore', ['welcome']), parent_node_id: null, x: 7, y: 0, z: 0 },
      { ...note('author', ['welcome']), parent_node_id: null, x: -7, y: 0, z: 0 },
    ]
    expect(projectStructure(nodes).map(edge => [edge.sourceId, edge.targetId])).toEqual([
      ['welcome', 'explore'],
      ['welcome', 'author'],
    ])
    expect(nodes.every(node => node.connections.length === 0)).toBe(true)
    expect(projectStructure(nodes.slice(1))).toEqual([])
  })
  it('projects the HUD using the current camera matrix after a pan or restoration', () => {
    const camera = new THREE.PerspectiveCamera(60, 1.5)
    camera.position.set(8, 6, 12)
    camera.lookAt(0, 0, 0)
    camera.updateMatrixWorld()
    camera.position.x += 6 // A frame has changed the camera; the renderer has not updated matrices yet.
    const nodes = [
      { ...note('root'), x: 0, y: 0, z: 0 },
      { ...note('child', ['root']), x: 5, y: 0, z: 0 },
    ]
    const visuals = projectVisualState({
      nodes,
      activeNodeId: 'root',
      hoveredNodeId: null,
      pinnedNodeIds: [],
      themeVars: {},
    })
    const snapshotNodes = visuals.map(v => ({ ...v.node, ...v }))
    const hud = projectHud(
      {
        mode: 'solar',
        nodes: snapshotNodes,
        edges: [],
        activeNodeId: 'root',
        focusRootNodeId: 'root',
        hoveredNodeId: null,
        activeConnectionLayerIds: [],
        hasConnectionLayers: true,
      },
      camera,
      { width: 1200, height: 800, x: 30, y: 20 }
    )
    const clip = new THREE.Vector3().project(camera)
    expect(hud.center?.x).toBeCloseTo(30 + (clip.x + 1) * 600)
    expect(hud.center?.y).toBeCloseTo(20 + (1 - clip.y) * 400)
  })
})
