<script setup lang="ts">
import { useOrganizationControls } from '@/features/explorer/organizationControls'
import { computed, ref, watch } from 'vue'
import { useForceLayout } from '@/composables/useForceLayout'
import { useTheme } from '@/composables/useTheme'
import GraphRenderer from '@/scene/renderer/GraphRenderer.vue'
import { useSceneProjection } from '@/scene/projection/sceneProjection'
import { useCameraController } from '@/scene/controller/useCameraController'
import { useSceneController } from '@/scene/controller/useSceneController'
import { useSceneInputRouter } from '@/scene/controller/useSceneInputRouter'
import { useSceneHudState } from '@/scene/controller/useSceneHudState'
import { graphTrace } from '@/stores/graph/debug'
import { decodeWorldConfig, extractGroupTags } from '@/core/effect/schemas'

const graphStore = useGraphStore()
const organization = useOrganizationControls()
const editorMode = useEditorMode()
const themeState = useTheme()
const hudState = useSceneHudState()

const hoveredNodeId = ref<string | null>(null)

const worldConfigPayload = computed(() => decodeWorldConfig(graphStore.worldConfig?.config_json))
const worldLayoutMode = computed(() => worldConfigPayload.value.layout?.mode ?? 'solar')
const worldMetadata = computed(() => worldConfigPayload.value.metadata ?? {})

const focusViewConfig = computed(() => {
  const focusView = worldMetadata.value.focus_view
  return {
    rings: Math.max(1, Math.min(3, Math.round(focusView?.rings ?? 3))),
    ringRadius: Math.max(4, focusView?.ring_radius ?? 7.5),
    maxNeighbors: graphStore.visibleChildLimit,
    depthHorizon: graphStore.levelHorizon,
    rootNoteIds: (worldMetadata.value.root_notes ?? []).flatMap(id => {
      const node = graphStore.nodes.find(
        node => node.id === id || node.id.endsWith(`:note:${id}`)
      )
      return node ? [node.id] : []
    }),
  }
})

const layoutClusterOptions = computed(() => {
  const membershipsByNodeId: Record<string, string[]> = {}
  for (const node of graphStore.nodes) {
    const groups = extractGroupTags(node.tags)
    if (groups.length) membershipsByNodeId[node.id] = groups
  }
  if (Object.keys(membershipsByNodeId).length === 0) return undefined
  return {
    cluster: {
      membershipsByNodeId,
      groupCohesionById: {},
      groupIntraSpacingById: {},
      interGroupSpacing: worldMetadata.value.inter_group_spacing ?? 24,
    },
  }
})

const { positionedNodes } = useForceLayout(
  computed(() => graphStore.nodes),
  computed(() => ({
    ...layoutClusterOptions.value,
    activePerspectiveIds: [...graphStore.activeConnectionLayerIds],
    mode: worldLayoutMode.value,
  })),
  undefined
)

const snapshot = useSceneProjection({
  showStructure: computed(() => organization.showStructure.value),
  positionedNodes: computed(() => positionedNodes.value),
  activeLayerIds: computed(() => graphStore.activeLayerIds),
  focusState: computed(() => graphStore.focusState),
  selectedNodeId: computed(() => graphStore.selectedNodeId),
  hoveredNodeId: computed(() => hoveredNodeId.value),
  pinnedNodeIds: computed(() => graphStore.pinnedNodeIds),
  activeConnectionLayerIds: computed(() => graphStore.activeConnectionLayerIds),
  connectionLayers: computed(() => graphStore.connectionLayers),
  hasConnectionLayers: computed(() => graphStore.connectionLayers.length > 0),
  themeVars: computed(() => themeState.activeTheme.value?.vars ?? {}),
  focusViewConfig,
})

const cameraController = useCameraController()
const sceneController = useSceneController({
  snapshot,
  cameraController,
})

const inputRouter = useSceneInputRouter({
  controller: sceneController,
})

watch(
  () => graphStore.focusVersion,
  () => {
    graphTrace('scene.watch.focusVersion', {
      focusVersion: graphStore.focusVersion,
      activeNodeId: snapshot.value.activeNodeId,
    })
    sceneController.requestNodeFocus(snapshot.value.activeNodeId)
  },
  { flush: 'post' }
)

watch(
  () => graphStore.selectedNodeId,
  selectedNodeId => {
    hudState.setActiveNode(selectedNodeId)
  },
  { flush: 'post' }
)

watch(
  () => editorMode.mode.value,
  mode => {
    if (mode !== 'graph' && mode !== 'author') hudState.clearHud()
  },
  { flush: 'post' }
)

function handleNodeClicked(nodeId: string) {
  sceneController.clickNode(nodeId)
}

function handleNodeHovered(nodeId: string | null) {
  hoveredNodeId.value = nodeId
  sceneController.hoverNode(nodeId)
}

function handleBackgroundHovered(position: { x: number; y: number; z: number } | null) {
  sceneController.setPlacementPreview(position)
}

function handleBackgroundClicked(position: { x: number; y: number; z: number }) {
  void sceneController.clickBackground(position)
}
</script>

<template>
  <GraphRenderer
    :snapshot="snapshot"
    :camera-controller="cameraController"
    :active-keys="inputRouter.activeKeys"
    :author-mode="sceneController.authorActive.value"
    :placement-preview="sceneController.placementPreview.value"
    @node-clicked="handleNodeClicked"
    @node-hovered="handleNodeHovered"
    @background-hovered="handleBackgroundHovered"
    @background-clicked="handleBackgroundClicked"
  />
</template>
