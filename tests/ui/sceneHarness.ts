import { createApp } from 'vue'
import { createPinia } from 'pinia'
import App from '@/App.vue'
import { appKernel } from '@/core/kernel'
import { defaultPlugin } from '@/plugins/defaultPlugin'
import { useTheme } from '@/composables/useTheme'
import * as THREE from 'three'
import { instantLayout } from '@/scene/layout/forceLayout'
import { useEditorMode } from '@/composables/useEditorMode'
import { useSceneHudState } from '@/scene/controller/useSceneHudState'
import { useGraphStore } from '@/stores/graph'
import '@/assets/main.css'

async function start() {
  await appKernel.install(defaultPlugin)
  const theme = useTheme()
  theme.syncThemesFromKernel()
  theme.initializeTheme()
  const app = createApp(App)
  app.use(createPinia())
  app.config.errorHandler = error => {
    console.error(error)
    throw error
  }
  app.mount('#app')
  const graph = useGraphStore()
  Object.assign(window, {
    conceptSceneFixture: {
      get mode() {
        return useEditorMode().mode.value
      },
      get hud() {
        return useSceneHudState().center.value
      },
      get rootScreen() {
        const rootId = graph.focusRootNodeId ?? graph.nodes.find(note => !note.parent_node_ids.length)?.id
        const node = instantLayout(graph.nodes, { mode: 'solar' }).find(note => note.id === rootId)
        if (!node) return null
        const camera = new THREE.PerspectiveCamera(60, innerWidth / innerHeight)
        camera.position.fromArray(graph.navigationCamera.position)
        camera.lookAt(new THREE.Vector3(...graph.navigationCamera.target))
        camera.updateMatrixWorld(true)
        const point = new THREE.Vector3(node.x, node.y, node.z).project(camera)
        return { x: ((point.x + 1) * innerWidth) / 2, y: ((1 - point.y) * innerHeight) / 2 }
      },
      get camera() {
        return graph.navigationCamera
      },
      get nodes() {
        return graph.nodes
      },
      get neighbors() {
        return [...useSceneHudState().neighborOrder.value]
      },
      get focus() {
        return graph.focusState
      },
      get selected() {
        return graph.selectedNodeId
      },
      get overlays() {
        return graph.activeConnectionLayerIds
      },
      get surface() {
        return document.querySelectorAll('[role="dialog"]').length
      },
      moveAuthored() {
        graph.nodes = graph.nodes.map((note, index) => ({ ...note, pos_x: 1000 + index * 8, pos_y: 100, pos_z: -1000 }))
        graph.cameraFrameVersion++
      },
    },
  })
}
void start()
