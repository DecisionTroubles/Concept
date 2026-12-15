import { describe, it, expect } from 'vitest'
import * as THREE from 'three'
import { useSettings } from '@/composables/useSettings'
import { createGraphResourceState, createGraphSessionState } from '@/stores/graph/shared'
import { createGraphFocusActions } from '@/stores/graph/focus'
import { projectEdges } from '@/scene/projection/edgeProjection'
import { projectHud } from '@/scene/projection/hudProjection'
import { projectVisualState } from '@/scene/projection/visualProjection'
import { moveCamera } from '@/scene/controller/cameraMovement'
import { relationStyle } from '@/scene/projection/relationStyle'
import { useCameraController } from '@/scene/controller/useCameraController'
import { note } from './fixtures'

describe('restored spatial interaction', () => {
  it('focuses directly into children and restores the exact route, camera and filters', () => {
    const state = createGraphResourceState(),
      session = createGraphSessionState()
    state.nodes.value = [note('a'), note('b'), note('child', ['a']), note('deep', ['child'])]
    state.activeLayerIds.value = ['first']
    session.navigationCamera.value = { position: [4, 7, 12], target: [2, 0, 0] }
    const actions = createGraphFocusActions({
      state,
      session,
      settings: useSettings(),
      setConnectionLayerSelection: ids => {
        state.activeConnectionLayerIds.value = ids
      },
    })
    actions.focusNote('a')
    expect(session.focusRootNodeId.value).toBe('a')
    actions.focusNote('child')
    expect(session.focusRootNodeId.value).toBe('child')
    state.activeLayerIds.value = ['other']
    actions.goNavigationBack()
    expect(session.focusRootNodeId.value).toBe('a')
    actions.goNavigationBack()
    expect(session.focusState.value.mode).toBe('world')
    expect(state.activeLayerIds.value).toEqual(['first'])
    expect(session.navigationCamera.value).toEqual({ position: [4, 7, 12], target: [2, 0, 0] })
    actions.goNavigationForward()
    expect(session.focusRootNodeId.value).toBe('a')
  })
  it('keeps the original fly speed and moves the orbit target with the camera', () => {
    const camera = new THREE.PerspectiveCamera()
    camera.position.set(8, 6, 12)
    camera.lookAt(0, 0, 0)
    camera.updateMatrixWorld()
    const target = new THREE.Vector3(),
      before = camera.position.clone()
    expect(moveCamera(camera, target, new Set(['w']), useSettings().keys, 'fly', 0.05)).toBe(true)
    expect(camera.position.distanceTo(before)).toBeCloseTo(0.7)
    expect(target.distanceTo(camera.position.clone().sub(before))).toBeLessThan(1e-8)
    expect(camera.position.y).toBeLessThan(6)
  })
  it('lets manual navigation interrupt focus smoothing', () => {
    const controller = useCameraController(),
      camera = new THREE.PerspectiveCamera()
    const controls = { object: camera, target: new THREE.Vector3(), update: () => {} }
    controller.requestFocus({ position: new THREE.Vector3(10, 6, 12), target: new THREE.Vector3() })
    controller.userInteracted()
    controller.consumeFrame(camera, controls)
    expect(camera.position.length()).toBe(0)
  })
  it('preserves canonical relation endpoints, styles and child-to-child curves', () => {
    const a = { ...note('a'), x: 0, y: 0, z: 0 },
      b = { ...note('b'), x: 5, y: 0, z: 0 }
    b.connections = [
      {
        id: 'edge',
        source_id: 'a',
        canonical_target_id: 'b',
        outgoing: false,
        directed: true,
        metadata: '{}',
        rationale: null,
        style: null,
        target_id: 'a',
        edge_type: 'Semantic',
        relation_id: null,
        connection_layer_ids: ['pack:register'],
        weight: 1,
      },
    ]
    const layers = [
      {
        id: 'pack:register',
        name: 'Any translated label',
        description: '',
        display_order: 0,
        layout_mode: 'force' as const,
        style: {
          color: '#94a3b8',
          shape: 'arc' as const,
          width: 2.2,
          arcHeight: 1.9,
          dashSize: 0.52,
          gapSize: 0.18,
          opacity: 0.98,
        },
        metadata: '{}',
        created_at: '0',
      },
    ]
    const edges = projectEdges([b, a], { mode: 'world' }, ['pack:register'], layers, true)
    expect(edges[0]?.sourceId).toBe('a')
    expect(edges[0]?.targetId).toBe('b')
    expect(edges[0]?.dashed).toBe(true)
    expect(edges[0]?.points.length).toBe(25)
    expect(projectEdges([b, a], { mode: 'world' }, [], layers, true)).toEqual([])
    expect(
      relationStyle({
        id: 'unknown',
        metadata: JSON.stringify({
          style: { shape: 'wave', color: '#5DE8F5', width: 3, dash_size: 0.5, gap_size: 0.4 },
        }),
      })
    ).toMatchObject({ shape: 'wave', color: '#5DE8F5', width: 3, dashSize: 0.5, gapSize: 0.4 })
  })
  it('keeps subset navigation visible when all semantic relation layers are hidden', () => {
    const nodes = [
      { ...note('root'), x: 0, y: 0, z: 0 },
      { ...note('child', ['root']), parent_node_id: null, x: 5, y: 0, z: 0 },
    ]
    const visuals = projectVisualState({
      nodes,
      activeNodeId: 'root',
      hoveredNodeId: null,
      pinnedNodeIds: [],
      themeVars: {},
    })
    const snapshotNodes = visuals.map(v => ({ ...v.node, ...v }))
    const camera = new THREE.PerspectiveCamera()
    camera.position.set(8, 6, 12)
    camera.lookAt(0, 0, 0)
    camera.updateMatrixWorld()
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
      { width: 1366, height: 768 }
    )
    expect(hud.neighborOrder).toEqual(['child'])
  })
})
