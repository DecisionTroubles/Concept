<script setup lang="ts">
import { moveCamera, clearOrbitInertia } from '@/scene/controller/cameraMovement'
import InstancedNodes from './InstancedNodes.vue'
import BatchedEdges from './BatchedEdges.vue'
import { useFlyControls } from '@/scene/controller/useFlyControls'
import { Html, OrbitControls } from '@tresjs/cientos'
import { useTres, useLoop } from '@tresjs/core'
import * as THREE from 'three'
import { useSurfaces } from '@/app/shell/surfaces'
import { computed, shallowRef, watch } from 'vue'
import type { SceneSnapshot, SceneSnapshotNode } from '@/scene/model/sceneSnapshot'
import type { useCameraController } from '@/scene/controller/useCameraController'
import { useSceneHudState } from '@/scene/controller/useSceneHudState'
import { projectHud } from '@/scene/projection/hudProjection'
import { frameScene } from '@/scene/controller/frameScene'

const props = defineProps<{
  snapshot: SceneSnapshot
  cameraController: ReturnType<typeof useCameraController>
  activeKeys: Set<string>
  authorMode: boolean
  placementPreview: { x: number; y: number; z: number } | null
}>()

const emit = defineEmits<{
  'node-clicked': [nodeId: string]
  'node-hovered': [nodeId: string | null]
  'background-hovered': [position: { x: number; y: number; z: number } | null]
  'background-clicked': [position: { x: number; y: number; z: number }]
}>()

const initialCameraPosition: [number, number, number] = [0, 8, 28]
const controlsRef = shallowRef()
const coreLightRef = shallowRef<THREE.PointLight | null>(null)
const settings = useSettings()
const editorMode = useEditorMode()
const graphStore = useGraphStore()
const surfaces = useSurfaces()
const hudState = useSceneHudState()

const tres = useTres()
const { onBeforeRender, onRender } = useLoop()
const flyActive = computed(() => surfaces.current.value.kind === 'scene' && editorMode.mode.value === 'fly')
function getControls() {
  const raw = controlsRef.value
  return raw?.instance ?? raw?.value ?? raw
}
useFlyControls(
  flyActive,
  () => {
    const controls = getControls()
    return controls?.object
      ? { camera: controls.object as THREE.PerspectiveCamera, target: controls.target as THREE.Vector3 }
      : null
  },
  cameraControllerInterrupt
)
function cameraControllerInterrupt() {
  props.cameraController.userInteracted()
}
watch(
  flyActive,
  active => {
    const controls = getControls()
    if (!controls) return
    if (active) props.cameraController.userInteracted()
    controls.enabled = surfaces.current.value.kind === 'scene' && !active
    clearOrbitInertia(controls.object, controls)
    controls.enableDamping = !active
  },
  { flush: 'post' }
)
watch(
  () => [graphStore.focusViewVersion, graphStore.cameraFrameVersion],
  () => editorMode.leaveFly(),
  { flush: 'sync' }
)
let framedContext: string | null = null
let restoreVersion = graphStore.cameraRestoreVersion
let frameVersion = graphStore.cameraFrameVersion

const cameraPos = shallowRef(new THREE.Vector3())
let pulseT = 0
const placementY = computed(() => {
  const activeNode = props.snapshot.nodes.find(node => node.id === props.snapshot.activeNodeId)
  return activeNode?.y ?? 0
})

const visibleLabels = computed(() => {
  const out: Array<{ node: SceneSnapshotNode; opacity: number; progressLabel: string }> = []
  const cx = cameraPos.value.x
  const cy = cameraPos.value.y
  const cz = cameraPos.value.z
  const total = props.snapshot.nodes.length
  const sorted = [...props.snapshot.nodes].sort(
    (a, b) => Number(b.selected || b.hovered) - Number(a.selected || a.hovered)
  )
  for (const node of sorted) {
    let opacity = 0.9
    if (node.hovered || node.selected) opacity = 1
    else if (total > 24) {
      const dx = cx - node.x
      const dy = cy - node.y
      const dz = cz - node.z
      const dist = Math.sqrt(dx * dx + dy * dy + dz * dz)
      if (node.labelPriority === 'high') {
        opacity = dist <= 20 ? 1 : dist >= 78 ? 0 : 1 - (dist - 20) / 58
      } else {
        opacity = dist <= 14 ? 1 : dist >= 42 ? 0 : 1 - (dist - 14) / 28
      }
    }
    if (opacity > 0.01) {
      out.push({ node, opacity, progressLabel: nodeProgressLabel(node) })
      if (out.length >= 80) break
    }
  }
  return out
})

function selectNode(id: string) {
  if (editorMode.mode.value === 'fly') return
  if (document.activeElement instanceof HTMLElement) document.activeElement.blur()
  emit('node-clicked', id)
}

function nodeGeometryDetail(): number {
  return settings.graphics.nodeDetail
}

function haloSegments(): [number, number] {
  const detail = nodeGeometryDetail()
  if (detail <= 0) return [10, 8]
  if (detail === 1) return [14, 10]
  return [18, 14]
}

function nodeProgressLabel(node: SceneSnapshotNode): string {
  switch (node.progressStatus) {
    case 'learning':
      return 'Learning'
    case 'review':
      return 'Review'
    case 'mastered':
      return 'Mastered'
    default:
      return 'New'
  }
}

function emitPlacement(event: { point?: THREE.Vector3 }, click: boolean) {
  if (!props.authorMode || !event.point) return
  const position = {
    x: event.point.x,
    y: placementY.value,
    z: event.point.z,
  }
  if (click) emit('background-clicked', position)
  else emit('background-hovered', position)
}

watch(
  () => settings.graphics.fogDensity,
  density => {
    try {
      const scene = tres.scene.value
      if (scene?.fog instanceof THREE.FogExp2) scene.fog.density = density
    } catch {
      // ignore early setup races
    }
  },
  { immediate: true }
)

watch(
  () => graphStore.cameraRestoreVersion,
  () => {
    props.cameraController.requestFocus({
      position: new THREE.Vector3(...graphStore.navigationCamera.position),
      target: new THREE.Vector3(...graphStore.navigationCamera.target),
    })
  }
)
onBeforeRender(({ delta }) => {
  const controls = getControls()
  if (!controls?.object) return
  const camera = controls.object as THREE.PerspectiveCamera
  const context = JSON.stringify([graphStore.worldConfig?.id, props.snapshot.mode, props.snapshot.focusRootNodeId])
  if (props.snapshot.nodes.length && (framedContext !== context || frameVersion !== graphStore.cameraFrameVersion)) {
    const restoring = restoreVersion !== graphStore.cameraRestoreVersion
    if (!restoring && (!props.cameraController.hasFocusRequest() || frameVersion !== graphStore.cameraFrameVersion)) {
      const frame = frameScene(props.snapshot.nodes, camera.aspect, camera.fov, {
        direction: framedContext === null ? undefined : camera.position.clone().sub(controls.target),
      })
      if (frame)
        props.cameraController.requestFocus({
          ...frame,
          immediate: framedContext === null,
        })
    }
    framedContext = context
    frameVersion = graphStore.cameraFrameVersion
  }
  restoreVersion = graphStore.cameraRestoreVersion

  if (
    surfaces.current.value.kind === 'scene' &&
    moveCamera(camera, controls.target, props.activeKeys, settings.keys, editorMode.mode.value, delta)
  ) {
    props.cameraController.userInteracted()
    if (!flyActive.value) controls.update()
    else camera.updateMatrixWorld(true)
  }

  props.cameraController.consumeFrame(camera, controls, delta)

  if (coreLightRef.value) {
    pulseT += delta
    coreLightRef.value.intensity = 55 + 22 * Math.sin(pulseT * 0.4)
  }
})
let lastHudSignature = ''
let lastCamSignature = ''
let snapshotRevision = 0
watch(
  () => props.snapshot,
  () => {
    snapshotRevision++
  }
)

onRender(() => {
  const controls = getControls()
  if (!controls?.object) return
  const camera = controls.object as THREE.PerspectiveCamera
  camera.updateMatrixWorld(true)

  const camSig = `${camera.position.x.toFixed(3)},${camera.position.y.toFixed(3)},${camera.position.z.toFixed(3)}|${controls.target.x.toFixed(3)},${controls.target.y.toFixed(3)},${controls.target.z.toFixed(3)}`
  if (camSig !== lastCamSignature) {
    lastCamSignature = camSig
    graphStore.navigationCamera.position = camera.position.toArray()
    graphStore.navigationCamera.target = controls.target.toArray()
    if (cameraPos.value.distanceToSquared(camera.position) > 0.25) cameraPos.value = camera.position.clone()
  }

  const hudSig = `${camSig}|${editorMode.mode.value}|${props.snapshot.activeNodeId ?? ''}|${snapshotRevision}`
  if (hudSig === lastHudSignature) return
  lastHudSignature = hudSig

  if (editorMode.mode.value !== 'fly' && props.snapshot.activeNodeId) {
    const viewport = tres.renderer.domElement.getBoundingClientRect()
    hudState.updateHud(
      projectHud(props.snapshot, camera, {
        width: viewport.width,
        height: viewport.height,
        x: viewport.x,
        y: viewport.y,
      })
    )
  } else {
    hudState.clearHud()
  }
})
</script>

<template>
  <TresPerspectiveCamera :position="initialCameraPosition" :fov="60" />
  <OrbitControls
    ref="controlsRef"
    :enabled="surfaces.current.value.kind === 'scene' && editorMode.mode.value !== 'fly'"
    @start="cameraController.userInteracted()"
    :enable-damping="editorMode.mode.value !== 'fly'"
    :damping-factor="0.05"
  />

  <TresHemisphereLight sky-color="#3a4c70" ground-color="#0b0f17" :intensity="0.85" />
  <TresDirectionalLight :position="[12, 20, 8]" color="#dce6f7" :intensity="1.5" />
  <TresPointLight
    ref="coreLightRef"
    :position="[0, 0, 0]"
    color="#5b78b8"
    :intensity="28"
    :distance="42"
    :decay="1.8"
  />
  <TresPointLight :position="[0, 16, 0]" color="#6e86c2" :intensity="24" :distance="50" :decay="1.5" />
  <TresPointLight :position="[-14, -7, 12]" color="#7d6aa8" :intensity="14" :distance="40" :decay="2" />
  <TresPointLight :position="[14, -5, -10]" color="#5393bd" :intensity="12" :distance="35" :decay="2" />

  <BatchedEdges :edges="snapshot.edges" />

  <TresMesh
    v-if="authorMode"
    :position="[0, placementY, 0]"
    :rotation="[-Math.PI / 2, 0, 0]"
    @pointer-move="($event: any) => emitPlacement($event, false)"
    @pointer-leave="emit('background-hovered', null)"
    @click="($event: any) => emitPlacement($event, true)"
  >
    <TresPlaneGeometry :args="[1500, 1500]" />
    <TresMeshBasicMaterial :opacity="0.001" transparent :depth-write="false" />
  </TresMesh>

  <TresGroup>
    <InstancedNodes :nodes="snapshot.nodes" @select="selectNode" @hover="emit('node-hovered', $event)" />

    <TresMesh
      v-for="node in settings.graphics.nodeGlowEnabled
        ? snapshot.nodes.filter(node => node.selected || node.hovered || node.pinned)
        : []"
      :key="`halo-${node.id}`"
      :position="[node.x, node.y, node.z]"
      :scale="node.scale * 1.05"
    >
      <TresSphereGeometry :args="[node.radius * 1.8, haloSegments()[0], haloSegments()[1]]" />
      <TresMeshBasicMaterial
        :color="node.color"
        :opacity="node.neighbor || node.selected ? 0.16 : 0.1"
        transparent
        :depth-write="false"
      />
    </TresMesh>
  </TresGroup>

  <TresMesh
    v-if="authorMode && placementPreview"
    :position="[placementPreview.x, placementPreview.y, placementPreview.z]"
    :scale="0.9"
  >
    <TresIcosahedronGeometry :args="[0.7, 1]" />
    <TresMeshBasicMaterial color="#7cc8ff" :opacity="0.35" transparent />
  </TresMesh>

  <Html
    v-for="item in visibleLabels"
    :key="`label-${item.node.id}`"
    :position="[item.node.x, item.node.y + item.node.radius + 0.7, item.node.z]"
    center
    :sprite="true"
    :z-index-range="[5, 0]"
  >
    <div
      :class="[
        'node-label',
        {
          'is-selected': item.node.selected,
          'is-hovered': item.node.hovered && !item.node.selected,
          'is-root': snapshot.focusRootNodeId === item.node.id,
        },
      ]"
      :style="{ opacity: item.opacity }"
      @click.stop="selectNode(item.node.id)"
      @pointerdown.stop
    >
      <span v-if="item.node.selected" class="node-active-dot" aria-hidden="true" />
      <span>{{ item.node.title }}</span>
      <span class="node-level-tag">L{{ item.node.depth }}</span>
      <span
        v-if="item.node.selected || item.node.hovered"
        class="node-progress-chip"
        :class="`is-${item.node.progressStatus}`"
        :title="`Progress: ${item.progressLabel}`"
      >
        {{ item.progressLabel }}
      </span>
    </div>
  </Html>

  <Html
    v-for="node in snapshot.nodes.filter(item => item.pinned)"
    :key="`pin-tag-${node.id}`"
    :position="[node.x, node.y + node.radius + 1.3, node.z]"
    center
    :sprite="true"
    :z-index-range="[4, 0]"
  >
    <div class="pin-tag">Pinned</div>
  </Html>
</template>

<style scoped>
.node-label {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: #e2e8f0;
  font-family: 'Inter', 'Segoe UI Variable', 'Noto Sans JP', 'Segoe UI', sans-serif;
  font-size: clamp(12px, 0.72vw, 15px);
  font-weight: 600;
  letter-spacing: 0.02em;
  white-space: nowrap;
  pointer-events: auto;
  cursor: pointer;
  user-select: none;
  background: rgba(16, 22, 34, 0.9);
  border: 1px solid rgba(148, 163, 184, 0.22);
  box-shadow: 0 3px 12px rgba(0, 0, 0, 0.45);
  padding: 3px 9px;
  border-radius: 7px;
  transition:
    border-color 0.12s,
    background 0.12s;
}

.node-label.is-hovered {
  border-color: rgba(124, 196, 250, 0.55);
  background: rgba(22, 31, 48, 0.96);
}

.node-label.is-selected {
  color: #ffffff;
  background: #1b263b;
  border: 1.5px solid var(--app-accent, #7cc4fa);
  box-shadow: 0 0 0 2px rgba(124, 196, 250, 0.2), 0 6px 18px rgba(0, 0, 0, 0.55);
}

.node-active-dot {
  width: 7px;
  height: 7px;
  border-radius: 999px;
  background: var(--app-accent, #7cc4fa);
}

.node-level-tag {
  font-size: 10px;
  font-weight: 600;
  color: #94a3b8;
  opacity: 0.85;
}

.node-progress-chip {
  display: inline-flex;
  align-items: center;
  border-radius: 999px;
  padding: 2px 7px;
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.04em;
  border: 1px solid transparent;
}

.node-progress-chip.is-new {
  color: #7dd3fc;
  background: rgba(14, 165, 233, 0.14);
  border-color: rgba(14, 165, 233, 0.24);
}

.node-progress-chip.is-learning {
  color: #fbbf24;
  background: rgba(245, 158, 11, 0.14);
  border-color: rgba(245, 158, 11, 0.24);
}

.node-progress-chip.is-review {
  color: #c084fc;
  background: rgba(168, 85, 247, 0.14);
  border-color: rgba(168, 85, 247, 0.24);
}

.node-progress-chip.is-mastered {
  color: #4ade80;
  background: rgba(34, 197, 94, 0.14);
  border-color: rgba(34, 197, 94, 0.24);
}

.pin-tag {
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.04em;
  text-transform: uppercase;
  color: #16a34a;
  background: rgba(10, 16, 12, 0.92);
  border: 1px solid rgba(22, 163, 74, 0.5);
  border-radius: 999px;
  padding: 2px 8px;
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.35);
  pointer-events: none;
}
</style>
