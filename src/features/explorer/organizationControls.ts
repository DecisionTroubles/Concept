import { ref } from 'vue'
import { useGraphStore } from '@/stores/graph'

const panelOpen = ref(false)
const showStructure = ref(true)
export function cycleId(ids: string[], selected: string[], direction: number): string[] {
  if (!ids.length) return []
  const current = ids.indexOf(selected[0] ?? '')
  return [ids[(current + direction + ids.length) % ids.length]!]
}
export function useOrganizationControls() {
  const graph = useGraphStore()
  function cycleLayer(direction: number) {
    graph.activeLayerIds = cycleId(
      graph.layers.map(layer => layer.id),
      graph.activeLayerIds,
      direction
    )
    graph.activeLayerId = graph.activeLayerIds[0] ?? null
  }
  function cycleRelations(direction: number) {
    graph.setConnectionLayerSelection(
      cycleId(
        graph.connectionLayers.map(layer => layer.id),
        graph.activeConnectionLayerIds,
        direction
      )
    )
  }
  function indexed(index: number, relations: boolean) {
    const layers = relations ? graph.connectionLayers : graph.layers
    const layer =
      layers.find(layer => {
        try {
          return JSON.parse(layer.metadata).index === index
        } catch {
          return false
        }
      }) ?? layers[index - 1]
    if (!layer) return
    if (relations) graph.setConnectionLayerSelection([layer.id])
    else {
      graph.activeLayerIds = [layer.id]
      graph.activeLayerId = layer.id
    }
  }
  return { panelOpen, showStructure, cycleLayer, cycleRelations, indexed }
}
