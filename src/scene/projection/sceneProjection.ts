import { computed, type ComputedRef } from 'vue'
import type { PositionedNode } from '@/composables/useForceLayout'
import type { ConnectionLayer } from '@/bindings'
import type { GraphFocusState } from '@/scene/model/focusState'
import type { SceneSnapshot } from '@/scene/model/sceneSnapshot'
import { projectFocusNodes, type FocusViewConfig } from '@/scene/projection/focusProjection'
import { projectVisualState } from '@/scene/projection/visualProjection'
import { projectStructure } from '@/scene/projection/structureProjection'
import { projectEdges } from '@/scene/projection/edgeProjection'

interface SceneProjectionInput {
  positionedNodes: ComputedRef<PositionedNode[]>
  showStructure?: ComputedRef<boolean>
  activeLayerIds?: ComputedRef<string[]>
  focusState: ComputedRef<GraphFocusState>
  selectedNodeId: ComputedRef<string | null>
  hoveredNodeId: ComputedRef<string | null>
  pinnedNodeIds: ComputedRef<string[]>
  activeConnectionLayerIds: ComputedRef<string[]>
  connectionLayers: ComputedRef<ConnectionLayer[]>
  hasConnectionLayers: ComputedRef<boolean>
  themeVars: ComputedRef<Record<string, string>>
  focusViewConfig: ComputedRef<FocusViewConfig>
}

export function useSceneProjection(input: SceneProjectionInput) {
  const focusProjection = computed(() =>
    projectFocusNodes(input.positionedNodes.value, input.focusState.value, input.focusViewConfig.value)
  )
  const visibleNodes = computed(() =>
    focusProjection.value.nodes.filter(
      node =>
        !input.activeLayerIds ||
        (input.focusState.value.mode === 'solar' && node.id === input.focusState.value.rootNodeId) ||
        node.layer_ids.some(id => input.activeLayerIds!.value.includes(id))
    )
  )
  const edges = computed(() =>
    projectEdges(
      visibleNodes.value,
      input.focusState.value,
      input.activeConnectionLayerIds.value,
      input.connectionLayers.value,
      input.hasConnectionLayers.value
    )
  )
  return computed<SceneSnapshot>(() => {
    const activeNodeId =
      input.focusState.value.mode === 'solar' ? input.focusState.value.cursorNodeId : input.selectedNodeId.value
    const isFilteredPerspective =
      input.hasConnectionLayers.value &&
      input.activeConnectionLayerIds.value.length > 0 &&
      input.activeConnectionLayerIds.value.length < input.connectionLayers.value.length
    const visuals = projectVisualState({
      nodes: visibleNodes.value,
      activeNodeId,
      hoveredNodeId: input.hoveredNodeId.value,
      pinnedNodeIds: input.pinnedNodeIds.value,
      activePerspectiveIds: isFilteredPerspective ? input.activeConnectionLayerIds.value : undefined,
      themeVars: input.themeVars.value,
    })
    const nodes = visuals.map(visual => ({
      ...visual.node,
      parentNodeId: visual.parentNodeId,
      radius: visual.radius,
      scale: visual.scale,
      color: visual.color,
      emissive: visual.emissive,
      emissiveIntensity: visual.emissiveIntensity,
      neighbor: visual.neighbor,
      hovered: visual.hovered,
      selected: visual.selected,
      pinned: visual.pinned,
      progressStatus: visual.progressStatus,
      labelPriority: visual.labelPriority,
    }))

    return {
      mode: focusProjection.value.mode,
      nodes,
      edges: [...(input.showStructure?.value === false ? [] : projectStructure(visibleNodes.value)), ...edges.value],
      activeNodeId,
      focusRootNodeId: input.focusState.value.mode === 'solar' ? input.focusState.value.rootNodeId : null,
      hoveredNodeId: input.hoveredNodeId.value,
      activeConnectionLayerIds: [...input.activeConnectionLayerIds.value],
      hasConnectionLayers: input.hasConnectionLayers.value,
    }
  })
}
