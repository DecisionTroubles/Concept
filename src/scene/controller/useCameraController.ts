import * as THREE from 'three'

export interface CameraFocusRequest {
  target: THREE.Vector3
  position: THREE.Vector3
  immediate?: boolean
}

export interface OrbitControlsLike {
  target: THREE.Vector3
  object: THREE.PerspectiveCamera
  update: () => void
}

export function useCameraController() {
  let focusRequest: CameraFocusRequest | null = null
  let interactions = 0
  function userInteracted() {
    interactions++
    clearFocusRequest()
  }

  function requestFocus(request: CameraFocusRequest | null) {
    focusRequest = request
  }

  function clearFocusRequest() {
    focusRequest = null
  }

  function consumeFrame(camera: THREE.PerspectiveCamera, controls: OrbitControlsLike, seconds = 1 / 60) {
    if (!focusRequest) return
    if (focusRequest.immediate) {
      camera.position.copy(focusRequest.position)
      controls.target.copy(focusRequest.target)
      controls.update()
      focusRequest = null
      return
    }
    const alpha = 1 - Math.pow(0.94, Math.min(seconds, 0.1) * 60)
    camera.position.lerp(focusRequest.position, alpha)
    controls.target.lerp(focusRequest.target, alpha)
    controls.update()
    if (
      camera.position.distanceTo(focusRequest.position) < 0.08 &&
      controls.target.distanceTo(focusRequest.target) < 0.08
    ) {
      camera.position.copy(focusRequest.position)
      controls.target.copy(focusRequest.target)
      controls.update()
      focusRequest = null
    }
  }

  return {
    requestFocus,
    clearFocusRequest,
    consumeFrame,
    hasFocusRequest: () => focusRequest !== null,
    userInteracted,
    interactionVersion: () => interactions,
  }
}
