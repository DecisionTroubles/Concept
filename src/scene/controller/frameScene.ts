import * as THREE from 'three'
import type { CameraFocusRequest } from './useCameraController'

export interface FramePoint {
  x: number
  y: number
  z: number
  radius?: number
}

/** Fit actual visible coordinates, including authored/far-away pack placements. */
export function frameScene(
  points: FramePoint[],
  aspect: number,
  fov = 60,
  options: { direction?: THREE.Vector3; target?: THREE.Vector3; padding?: number } = {}
): CameraFocusRequest | null {
  const box = new THREE.Box3()
  for (const point of points) {
    if (![point.x, point.y, point.z].every(Number.isFinite)) continue
    const radius = Math.max(1, point.radius ?? 1)
    box.expandByPoint(new THREE.Vector3(point.x - radius, point.y - radius, point.z - radius))
    box.expandByPoint(new THREE.Vector3(point.x + radius, point.y + radius, point.z + radius))
  }
  if (box.isEmpty()) return null
  const sphere = box.getBoundingSphere(new THREE.Sphere())
  const vertical = THREE.MathUtils.degToRad(fov) / 2
  const horizontal = Math.atan(Math.tan(vertical) * Math.max(0.2, aspect))
  const target = options.target ?? sphere.center
  const direction = options.direction?.clone() ?? new THREE.Vector3(8, 6, 12)
  if (direction.lengthSq() < 0.001) direction.set(8, 6, 12)
  direction.normalize()
  const right = new THREE.Vector3().crossVectors(new THREE.Vector3(0, 1, 0), direction)
  if (right.lengthSq() < 0.001) right.set(1, 0, 0)
  right.normalize()
  const up = new THREE.Vector3().crossVectors(direction, right).normalize()
  let distance = 16
  const padding = options.padding ?? 1.25
  for (const point of points) {
    if (![point.x, point.y, point.z].every(Number.isFinite)) continue
    const relative = new THREE.Vector3(point.x, point.y, point.z).sub(target)
    const margin = Math.max(1.5, point.radius ?? 1)
    distance = Math.max(
      distance,
      relative.dot(direction) + ((Math.abs(relative.dot(right)) + margin) * padding) / Math.tan(horizontal),
      relative.dot(direction) + ((Math.abs(relative.dot(up)) + margin) * padding) / Math.tan(vertical)
    )
  }
  const position = target.clone().addScaledVector(direction, distance)
  return { target, position }
}
