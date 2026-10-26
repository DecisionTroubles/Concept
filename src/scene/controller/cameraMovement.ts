import * as THREE from 'three'
import type { Keybindings } from '@/composables/useSettings'

/** Drain OrbitControls' residual damping without applying its pending orbit to the view. */
export function clearOrbitInertia(
  camera: THREE.PerspectiveCamera,
  controls: { target: THREE.Vector3; enableDamping: boolean; update: () => void }
) {
  const position = camera.position.clone(),
    rotation = camera.quaternion.clone(),
    target = controls.target.clone()
  const damping = controls.enableDamping
  controls.enableDamping = false
  controls.update()
  controls.enableDamping = damping
  camera.position.copy(position)
  camera.quaternion.copy(rotation)
  controls.target.copy(target)
  camera.updateMatrixWorld(true)
}
export function moveCamera(
  camera: THREE.PerspectiveCamera,
  target: THREE.Vector3,
  keys: Set<string>,
  bindings: Keybindings,
  mode: string,
  seconds: number
): boolean {
  const dt = Math.min(seconds, 0.1)
  if (mode === 'fly') {
    const forward = camera.getWorldDirection(new THREE.Vector3())
    forward.normalize()
    const right = new THREE.Vector3().crossVectors(forward, new THREE.Vector3(0, 1, 0)).normalize()
    const move = new THREE.Vector3()
    if (keys.has(bindings.flyForward)) move.add(forward)
    if (keys.has(bindings.flyBack)) move.sub(forward)
    if (keys.has(bindings.flyRight)) move.add(right)
    if (keys.has(bindings.flyLeft)) move.sub(right)
    if (keys.has(bindings.flyUp)) move.y++
    if (keys.has(bindings.flyDown)) move.y--
    if (move.lengthSq() > 1) move.normalize()
    move.multiplyScalar(14 * dt)
    camera.position.add(move)
    target.add(move)
    return move.lengthSq() > 0
  }
  if (mode !== 'graph') return false
  const spherical = new THREE.Spherical().setFromVector3(camera.position.clone().sub(target))
  let changed = false
  const held = (key: string) => {
    if (!keys.has(key)) return 0
    changed = true
    return dt
  }
  spherical.theta += held(bindings.graphOrbitLeft) - held(bindings.graphOrbitRight)
  spherical.phi += held(bindings.graphTiltDown) - held(bindings.graphTiltUp)
  spherical.radius *= Math.exp(held(bindings.graphZoomOut) - held(bindings.graphZoomIn))
  spherical.radius = Math.max(2, Math.min(1000, spherical.radius))
  spherical.makeSafe()
  if (changed) camera.position.copy(target).add(new THREE.Vector3().setFromSpherical(spherical))
  return changed
}

/** Look rotates about the camera itself; it never orbits the selected note. */
export function lookFlyCamera(camera: THREE.PerspectiveCamera, target: THREE.Vector3, dx: number, dy: number) {
  const distance = Math.max(1, camera.position.distanceTo(target))
  const rotation = new THREE.Euler().setFromQuaternion(camera.quaternion, 'YXZ')
  rotation.y -= dx * 0.0025
  rotation.x = THREE.MathUtils.clamp(rotation.x - dy * 0.0025, -Math.PI / 2 + 0.01, Math.PI / 2 - 0.01)
  camera.quaternion.setFromEuler(rotation)
  camera.updateMatrixWorld(true)
  target.copy(camera.position).addScaledVector(camera.getWorldDirection(new THREE.Vector3()), distance)
}
