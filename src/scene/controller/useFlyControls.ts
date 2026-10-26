import { watch, onScopeDispose, type ComputedRef } from 'vue'
import { useEventListener } from '@vueuse/core'
import type { PerspectiveCamera, Vector3 } from 'three'
import { lookFlyCamera } from './cameraMovement'

interface FlyView {
  camera: PerspectiveCamera
  target: Vector3
}
export function useFlyControls(active: ComputedRef<boolean>, view: () => FlyView | null, interrupt: () => void) {
  let drag: { pointerId: number; target: Element; x: number; y: number } | null = null
  function release() {
    if (drag?.target.hasPointerCapture(drag.pointerId)) drag.target.releasePointerCapture(drag.pointerId)
    drag = null
  }
  onScopeDispose(release)
  const sceneTarget = (target: EventTarget | null) =>
    target instanceof Element && (target instanceof HTMLCanvasElement || Boolean(target.closest('.node-label')))
  watch(active, () => release(), { flush: 'sync' })
  useEventListener(
    window,
    'pointerdown',
    event => {
      if (!active.value || !sceneTarget(event.target) || ![0, 2].includes(event.button)) return
      release()
      const target = event.target as Element
      drag = { pointerId: event.pointerId, target, x: event.clientX, y: event.clientY }
      target.setPointerCapture(event.pointerId)
      interrupt()
      event.preventDefault()
    },
    { capture: true }
  )
  useEventListener(window, 'pointermove', event => {
    if (!active.value || !drag || drag.pointerId !== event.pointerId) return
    const current = view()
    if (current) lookFlyCamera(current.camera, current.target, event.clientX - drag.x, event.clientY - drag.y)
    drag.x = event.clientX
    drag.y = event.clientY
  })
  useEventListener(window, 'pointerup', release)
  useEventListener(window, 'pointercancel', release)
  useEventListener(window, 'blur', release)
  useEventListener(document, 'visibilitychange', release)
  useEventListener(window, 'contextmenu', event => {
    if (active.value && sceneTarget(event.target)) event.preventDefault()
  })
  useEventListener(
    window,
    'wheel',
    event => {
      if (!active.value || !sceneTarget(event.target)) return
      const current = view()
      if (!current) return
      interrupt()
      const move = current.camera
        .getWorldDirection(current.target.clone())
        .multiplyScalar(-Math.max(-200, Math.min(200, event.deltaY)) * 0.02)
      current.camera.position.add(move)
      current.target.add(move)
      current.camera.updateMatrixWorld(true)
      event.preventDefault()
    },
    { passive: false }
  )
}
