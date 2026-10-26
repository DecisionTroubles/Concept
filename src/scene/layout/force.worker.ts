/// <reference lib="webworker" />
import { calculateForceLayout } from './forceLayout'
import type { ForceLayoutOptions } from './forceLayout'
import type { Node } from '@/bindings'
self.onmessage = async (event: MessageEvent<{ nodes: Node[]; options?: ForceLayoutOptions }>) => {
  try {
    self.postMessage({ nodes: await calculateForceLayout(event.data.nodes, event.data.options) })
  } catch (error) {
    self.postMessage({ error: String(error) })
  }
}
