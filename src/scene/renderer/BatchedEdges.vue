<script setup lang="ts">
import { shallowRef, watch, onBeforeUnmount } from 'vue'
import { Color } from 'three'
import { LineSegments2 } from 'three/addons/lines/LineSegments2.js'
import { LineSegmentsGeometry } from 'three/addons/lines/LineSegmentsGeometry.js'
import { LineMaterial } from 'three/addons/lines/LineMaterial.js'
import type { SceneSnapshotEdge } from '@/scene/model/sceneSnapshot'
const props = defineProps<{ edges: SceneSnapshotEdge[] }>()
const lines = shallowRef<LineSegments2[]>([])
function dispose() {
  for (const line of lines.value) {
    line.geometry.dispose()
    line.material.dispose()
  }
}
function resize() {
  lines.value.forEach(line => line.material.resolution.set(window.innerWidth, window.innerHeight))
}
watch(
  () => props.edges,
  edges => {
    dispose()
    const groups = new Map<string, SceneSnapshotEdge[]>()
    for (const edge of edges) {
      const key = [edge.width, edge.opacity, edge.dashed, edge.dashSize, edge.gapSize].join(':')
      const group = groups.get(key) ?? []
      group.push(edge)
      groups.set(key, group)
    }
    lines.value = [...groups.values()].flatMap(edges => {
      const first = edges[0]
      if (!first) return []
      const positions: number[] = []
      const colors: number[] = []
      for (const edge of edges)
        for (let index = 1; index < edge.points.length; index++) {
          const from = edge.points[index - 1],
            to = edge.points[index]
          if (!from || !to) continue
          positions.push(...from, ...to)
          const color = new Color(edge.color)
          colors.push(color.r, color.g, color.b, color.r, color.g, color.b)
        }
      const geometry = new LineSegmentsGeometry()
      geometry.setPositions(positions)
      geometry.setColors(colors)
      const material = new LineMaterial({
        vertexColors: true,
        linewidth: first.width,
        opacity: first.opacity,
        transparent: first.opacity < 1,
        dashed: first.dashed,
        dashSize: first.dashSize,
        gapSize: first.gapSize,
      })
      const line = new LineSegments2(geometry, material)
      line.computeLineDistances()
      return [line]
    })
    resize()
  },
  { immediate: true }
)
window.addEventListener('resize', resize)
onBeforeUnmount(() => {
  window.removeEventListener('resize', resize)
  dispose()
})
</script>
<template><primitive v-for="line in lines" :key="line.uuid" :object="line" /></template>
