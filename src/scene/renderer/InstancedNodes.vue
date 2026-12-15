<script setup lang="ts">
import { shallowRef, watch, onBeforeUnmount } from 'vue'
import * as THREE from 'three'
import type { SceneSnapshotNode } from '@/scene/model/sceneSnapshot'
const props = defineProps<{ nodes: SceneSnapshotNode[] }>()
const emit = defineEmits<{ select: [id: string]; hover: [id: string | null] }>()
interface Batch {
  mesh: THREE.InstancedMesh
  nodes: SceneSnapshotNode[]
  capacity: number
  type: string
}
interface Hit {
  instanceId?: number
  stopPropagation?: () => void
}
const batches = shallowRef<Batch[]>([])
const matrix = new THREE.Object3D()
const color = new THREE.Color()
function dispose(batch: Batch) {
  batch.mesh.geometry.dispose()
  ;(batch.mesh.material as THREE.Material).dispose()
}
watch(
  () => props.nodes,
  nodes => {
    const groups = new Map<string, SceneSnapshotNode[]>()
    for (const node of nodes) {
      const type = ['grammar', 'kanji', 'vocab', 'particle'].includes(node.node_type) ? node.node_type : 'concept'
      const group = groups.get(type) ?? []
      group.push(node)
      groups.set(type, group)
    }
    const previous = new Map(batches.value.map(batch => [batch.type, batch]))
    const next: Batch[] = []
    for (const [type, nodes] of groups) {
      const capacity = 2 ** Math.ceil(Math.log2(Math.max(1, nodes.length)))
      let batch = previous.get(type)
      previous.delete(type)
      if (!batch || batch.capacity < nodes.length) {
        if (batch) dispose(batch)
        batch = {
          mesh: new THREE.InstancedMesh(
            type === 'grammar'
              ? new THREE.OctahedronGeometry(1, 0)
              : type === 'kanji'
                ? new THREE.BoxGeometry(1.5, 1.5, 1.5)
                : type === 'vocab'
                  ? new THREE.SphereGeometry(1, 16, 12)
                  : type === 'particle'
                    ? new THREE.TorusGeometry(0.75, 0.28, 8, 20)
                    : new THREE.IcosahedronGeometry(1, 1),
            new THREE.MeshStandardMaterial({
              color: '#ffffff',
              roughness: 0.45,
              metalness: 0.25,
              emissive: '#182238',
              emissiveIntensity: 0.5,
            }),
            capacity
          ),
          nodes: [],
          capacity,
          type,
        }
        batch.mesh.instanceMatrix.setUsage(THREE.DynamicDrawUsage)
      }
      nodes.forEach((node, index) => {
        matrix.position.set(node.x, node.y, node.z)
        matrix.scale.setScalar(node.radius * node.scale)
        matrix.updateMatrix()
        batch!.mesh.setMatrixAt(index, matrix.matrix)
        batch!.mesh.setColorAt(index, color.set(node.color))
      })
      batch.nodes = nodes
      batch.mesh.count = nodes.length
      batch.mesh.instanceMatrix.needsUpdate = true
      if (batch.mesh.instanceColor) batch.mesh.instanceColor.needsUpdate = true
      batch.mesh.computeBoundingSphere()
      next.push(batch)
    }
    previous.forEach(dispose)
    batches.value = next
  },
  { immediate: true }
)
function hit(batch: Batch, event: Hit, select: boolean) {
  const node = event.instanceId === undefined ? undefined : batch.nodes[event.instanceId]
  if (!node) return
  event.stopPropagation?.()
  if (select) emit('select', node.id)
  else emit('hover', node.id)
}
onBeforeUnmount(() => batches.value.forEach(dispose))
</script>
<template>
  <primitive
    v-for="batch in batches"
    :key="batch.mesh.uuid"
    :object="batch.mesh"
    @click="hit(batch, $event, true)"
    @pointer-move="hit(batch, $event, false)"
    @pointer-leave="emit('hover', null)"
  />
</template>
