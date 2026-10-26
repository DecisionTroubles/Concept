import { describe, it, expect } from 'vitest'
import * as THREE from 'three'
import { frameScene } from '@/scene/controller/frameScene'
import { instantLayout } from '@/scene/layout/forceLayout'
import { note } from './fixtures'

describe('initial camera framing', () => {
  it('shows the hashed starter topic on first load at desktop and compact sizes', () => {
    const root = { ...note('15:starter-example:4:note:welcome'), pos_x: null, pos_y: null, pos_z: null }
    const points = instantLayout([root], { mode: 'solar' })
    for (const aspect of [1366 / 768, 800 / 600]) {
      const frame = frameScene(points, aspect)!
      const camera = new THREE.PerspectiveCamera(60, aspect, 0.1, 2000)
      camera.position.copy(frame.position)
      camera.lookAt(frame.target)
      camera.updateMatrixWorld()
      const point = new THREE.Vector3(points[0]!.x, points[0]!.y, points[0]!.z).project(camera)
      expect(Math.abs(point.x)).toBeLessThan(0.8)
      expect(Math.abs(point.y)).toBeLessThan(0.8)
      expect(point.z).toBeLessThan(1)
    }
  })
  it('frames an authored system far from the origin and rejects invalid positions', () => {
    const points = [
      { x: 1000, y: 100, z: -1000 },
      { x: 1025, y: 100, z: -1000 },
      { x: 1000, y: 100, z: -1025 },
    ]
    const frame = frameScene(points, 800 / 600)!
    const camera = new THREE.PerspectiveCamera(60, 800 / 600, 0.1, 2000)
    camera.position.copy(frame.position)
    camera.lookAt(frame.target)
    camera.updateMatrixWorld()
    for (const point of points) {
      const clip = new THREE.Vector3(point.x, point.y, point.z).project(camera)
      expect(Math.abs(clip.x)).toBeLessThan(0.8)
      expect(Math.abs(clip.y)).toBeLessThan(0.8)
    }
    expect(frameScene([{ x: NaN, y: 0, z: 0 }], 1)).toBeNull()
  })
})
