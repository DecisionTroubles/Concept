import { describe, expect, it } from 'vitest'
import { projectFocusNodes, isFocusVisibleEdge } from '@/scene/projection/focusProjection'
import { cloneFrame, parentIds } from '@/app/navigation/history'
import { createSolarFocusState } from '@/scene/model/focusState'
import { note } from './fixtures'
import { instantLayout } from '@/scene/layout/forceLayout'
const config = { rings: 3, ringRadius: 8, maxNeighbors: 24 }
const positioned = (id: string, parents: string[] = []) => ({ ...note(id, parents), x: 0, y: 0, z: 0 })
describe('nested knowledge systems', () => {
  it('opens the pack with all main aspects and their children, without a gateway note', () => {
    const nodes = [
      positioned('a'),
      positioned('b'),
      positioned('a-child', ['a']),
      positioned('b-child', ['b']),
      positioned('deep', ['a-child']),
    ]
    const overview = projectFocusNodes(nodes, { mode: 'world' }, { ...config, rootNoteIds: ['a', 'b'] })
    expect(overview.nodes.map(node => node.id)).toEqual(['a', 'b', 'a-child', 'b-child'])
  })
  it('keeps overview placement stable when unrelated notes are added', () => {
    const a = { ...note('a'), pos_x: null, pos_y: null, pos_z: null }
    const before = instantLayout([a], { mode: 'solar' })[0]
    expect(instantLayout([a, note('unrelated')], { mode: 'solar' })[0]).toEqual(before)
  })
  it('can enter a topic five levels deep', () => {
    const nodes = Array.from({ length: 7 }, (_, index) => positioned(String(index), index ? [String(index - 1)] : []))
    for (let depth = 0; depth < 6; depth++) {
      const projection = projectFocusNodes(nodes, createSolarFocusState(String(depth)), config)
      expect(projection.mode).toBe('solar')
      expect(projection.nodes.map(node => node.id)).toEqual([String(depth), String(depth + 1)])
    }
  })
  it('keeps identity and placement stable in overlapping systems and on append', () => {
    const nodes = [positioned('a'), positioned('b'), positioned('shared', ['a', 'b'])]
    expect(parentIds(nodes[2]!)).toEqual(['a', 'b'])
    const before = projectFocusNodes(nodes, createSolarFocusState('a'), config).nodes[1]
    const after = projectFocusNodes([...nodes, positioned('new', ['a'])], createSolarFocusState('a'), config).nodes[1]
    expect(after).toEqual(before)
    expect(projectFocusNodes(nodes, createSolarFocusState('b'), config).nodes[1]?.id).toBe('shared')
  })
  it('retains child-to-child relations', () => {
    expect(isFocusVisibleEdge(createSolarFocusState('root'), 'child-a', { target_id: 'child-b' })).toBe(true)
  })
  it('copies return frames independently from mutable camera and filters', () => {
    const original = {
      focus: createSolarFocusState('a'),
      selectedNodeId: 'b',
      connectionLayerIds: ['links'],
      camera: { position: [1, 2, 3] as [number, number, number], target: [0, 0, 0] as [number, number, number] },
    }
    const saved = cloneFrame(original)
    original.camera.position[0] = 99
    original.connectionLayerIds.push('other')
    expect(saved.camera.position).toEqual([1, 2, 3])
    expect(saved.connectionLayerIds).toEqual(['links'])
  })
})
