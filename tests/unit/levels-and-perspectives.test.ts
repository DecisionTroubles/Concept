import { describe, expect, it } from 'vitest'
import * as THREE from 'three'
import { projectFocusNodes } from '@/scene/projection/focusProjection'
import { projectHud } from '@/scene/projection/hudProjection'
import { projectVisualState } from '@/scene/projection/visualProjection'
import { buildKnowledgeHierarchy } from '@/stores/graph/hierarchy'
import { decodeWorldConfig, decodeRecoveryDraft, extractGroupTags } from '@/core/effect/schemas'
import { note } from './fixtures'

const config = { rings: 3, ringRadius: 8, maxNeighbors: 24 }
const positioned = (id: string, parents: string[] = []) => ({ ...note(id, parents), x: 0, y: 0, z: 0 })

describe('multi-level knowledge hierarchy and perspectives', () => {
  it('supports viewing multiple depth levels simultaneously when depthHorizon expands', () => {
    const nodes = [
      positioned('root'),
      positioned('level1', ['root']),
      positioned('level2', ['level1']),
      positioned('level3', ['level2']),
    ]

    const oneLevel = projectFocusNodes(nodes, { mode: 'world' }, { ...config, depthHorizon: 1 })
    expect(oneLevel.nodes.map(n => n.id)).toEqual(['root', 'level1'])

    const twoLevels = projectFocusNodes(nodes, { mode: 'world' }, { ...config, depthHorizon: 2 })
    expect(twoLevels.nodes.map(n => n.id)).toEqual(['root', 'level1', 'level2'])

    const allLevels = projectFocusNodes(nodes, { mode: 'world' }, { ...config, depthHorizon: 'all' })
    expect(allLevels.nodes.map(n => n.id)).toEqual(['root', 'level1', 'level2', 'level3'])
  })

  it('computes level breadcrumb paths and groups connections by perspective with rationales', () => {
    const root = note('root')
    const child = note('child', ['root'])
    const grand = note('grand', ['child'])
    grand.connections = [
      {
        id: 'e1',
        source_id: 'grand',
        canonical_target_id: 'root',
        outgoing: true,
        directed: true,
        metadata: '{}',
        rationale: 'Grandchild illustrates the root principle directly.',
        style: null,
        target_id: 'root',
        edge_type: 'Exemplifies',
        relation_id: null,
        connection_layer_ids: ['p-causal'],
        weight: 1.2,
      },
    ]

    const perspectives = [
      {
        id: 'p-causal',
        name: 'Causal Flow',
        description: 'Cause and effect mechanisms',
        display_order: 0,
        layout_mode: 'flow' as const,
        style: {
          color: '#E879F9',
          shape: 'arc' as const,
          width: 2.2,
          arcHeight: 1.5,
          dashSize: 0,
          gapSize: 0.18,
          opacity: 0.96,
        },
        metadata: '{}',
        created_at: '0',
      },
    ]

    const hierarchy = buildKnowledgeHierarchy([root, child, grand], perspectives)
    expect(hierarchy.depthById.get('grand')).toBe(2)
    expect(hierarchy.levelPath('grand').map(n => n.id)).toEqual(['root', 'child', 'grand'])

    const grouped = hierarchy.groupedConnections(grand)
    expect(grouped).toHaveLength(1)
    expect(grouped[0]?.perspective?.name).toBe('Causal Flow')
    expect(grouped[0]?.edges[0]?.edge.rationale).toBe('Grandchild illustrates the root principle directly.')
  })

  it('decodes world config, recovery drafts, and group tags safely with Effect Schema', () => {
    expect(decodeWorldConfig('{"layout":{"mode":"force"},"metadata":{"root_notes":["a"]}}')).toEqual({
      layout: { mode: 'force' },
      metadata: { root_notes: ['a'] },
    })
    expect(decodeWorldConfig('not-json')).toEqual({})
    expect(decodeRecoveryDraft('{"node_id":"other"}', 'target')).toBeNull()
    expect(extractGroupTags(['group:alpha', 'Cluster:Beta', 'group:alpha'])).toEqual(['alpha', 'Beta'])
  })

  it('exposes child level targets in world-mode compass HUD so 1-9 navigation works without edges', () => {
    const nodes = [
      { ...note('root'), x: 0, y: 0, z: 0 },
      { ...note('child-1', ['root']), x: 5, y: 0, z: 0 },
      { ...note('child-2', ['root']), x: -5, y: 0, z: 0 },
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
    camera.position.set(0, 8, 28)
    camera.lookAt(0, 0, 0)
    camera.updateMatrixWorld()

    const hud = projectHud(
      {
        mode: 'world',
        nodes: snapshotNodes,
        edges: [],
        activeNodeId: 'root',
        focusRootNodeId: null,
        hoveredNodeId: null,
        activeConnectionLayerIds: [],
        hasConnectionLayers: false,
      },
      camera,
      { width: 1366, height: 768 }
    )
    expect(hud.neighborOrder).toHaveLength(2)
    expect(new Set(hud.neighborOrder)).toEqual(new Set(['child-1', 'child-2']))
  })

  it('centers solar compass on the active child node with a path back to parent root', () => {
    const root = { ...note('root'), x: 0, y: 0, z: 0 }
    const childA = { ...note('child-a', ['root']), x: 6, y: -1, z: 0 }
    const childB = { ...note('child-b', ['root']), x: -6, y: -1, z: 0 }
    childA.connections = [
      {
        id: 'edge-ab',
        source_id: 'child-a',
        canonical_target_id: 'child-b',
        outgoing: true,
        directed: false,
        metadata: '{}',
        rationale: null,
        style: null,
        target_id: 'child-b',
        edge_type: 'Semantic',
        relation_id: null,
        connection_layer_ids: ['links'],
        weight: 1,
      },
    ]
    const visuals = projectVisualState({
      nodes: [root, childA, childB],
      activeNodeId: 'child-a',
      hoveredNodeId: null,
      pinnedNodeIds: [],
      themeVars: {},
    })
    const snapshotNodes = visuals.map(v => ({ ...v.node, ...v }))
    const camera = new THREE.PerspectiveCamera()
    camera.position.set(0, 8, 28)
    camera.lookAt(0, 0, 0)
    camera.updateMatrixWorld()

    const hud = projectHud(
      {
        mode: 'solar',
        nodes: snapshotNodes,
        edges: [],
        activeNodeId: 'child-a',
        focusRootNodeId: 'root',
        hoveredNodeId: null,
        activeConnectionLayerIds: ['links'],
        hasConnectionLayers: true,
      },
      camera,
      { width: 1366, height: 768 }
    )
    expect(new Set(hud.neighborOrder)).toEqual(new Set(['child-b', 'root']))
    expect(hud.dots.some(dot => dot.title === '↑ root')).toBe(true)
  })
})
