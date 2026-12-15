import { ref, watch, onScopeDispose, toRaw, type Ref } from 'vue'
import type { Node } from '@/bindings'
import { instantLayout, type ForceLayoutOptions } from '@/scene/layout/forceLayout'
export type { ForceLayoutOptions, ClusterLayoutOptions } from '@/scene/layout/forceLayout'
export interface PositionedNode extends Node {
  x: number
  y: number
  z: number
}

export function useForceLayout(
  nodes: Ref<Node[]>,
  options: Ref<ForceLayoutOptions | undefined>,
  onPositionsSettled?: (nodes: PositionedNode[]) => void
) {
  const positionedNodes = ref<PositionedNode[]>([])
  let worker: Worker | null = null
  let generation = 0
  watch(
    [nodes, options],
    ([items, config]) => {
      const version = ++generation
      worker?.terminate()
      worker = null
      if (!items.length) {
        positionedNodes.value = []
        return
      }
      positionedNodes.value = instantLayout(items, config)
      if (config?.mode !== 'force') return
      if (items.every(node => node.pos_x !== null && node.pos_y !== null && node.pos_z !== null)) return
      worker = new Worker(new URL('../scene/layout/force.worker.ts', import.meta.url), { type: 'module' })
      worker.onmessage = (event: MessageEvent<{ nodes?: PositionedNode[]; error?: string }>) => {
        if (version !== generation) return
        if (event.data.nodes) {
          positionedNodes.value = event.data.nodes
          onPositionsSettled?.(event.data.nodes)
        }
        worker?.terminate()
        worker = null
      }
      worker.onerror = () => {
        worker?.terminate()
        worker = null
      }
      worker.postMessage(JSON.parse(JSON.stringify({ nodes: toRaw(items), options: toRaw(config) })))
    },
    { immediate: true }
  )
  onScopeDispose(() => {
    generation++
    worker?.terminate()
  })
  return { positionedNodes }
}
