import { describe, it, expect } from 'vitest'
import { createSurfaceController } from '@/app/shell/surfaces'

describe('exclusive workspace surfaces', () => {
  it('toggles every window and replaces the previous visible window', () => {
    const surfaces = createSurfaceController()
    for (const kind of ['progress', 'settings', 'library', 'search'] as const) {
      surfaces.toggle(kind)
      expect(surfaces.current.value.kind).toBe(kind)
      surfaces.toggle(kind)
      expect(surfaces.current.value.kind).toBe('scene')
    }
    surfaces.open('progress')
    surfaces.toggleBuffer('pinned')
    expect(surfaces.flag('progress').value).toBe(false)
    expect(surfaces.current.value).toEqual({ kind: 'buffer', buffer: 'pinned' })
    surfaces.toggle('progress')
    expect(surfaces.current.value.kind).toBe('progress')
    surfaces.toggleBuffer('map')
    surfaces.toggleBuffer('map')
    expect(surfaces.current.value.kind).toBe('scene')
  })
  it('preserves a dirty editor until its pending transition is resolved', () => {
    const surfaces = createSurfaceController()
    surfaces.open('editor')
    const cleanup = surfaces.beforeLeave('editor', () => false)
    surfaces.open('search')
    expect(surfaces.current.value.kind).toBe('editor')
    surfaces.cancelTransition()
    surfaces.close()
    expect(surfaces.current.value.kind).toBe('editor')
    surfaces.open('library')
    surfaces.continueTransition()
    expect(surfaces.current.value.kind).toBe('library')
    cleanup()
  })
  it('ignores a stale close from the replaced window', () => {
    const surfaces = createSurfaceController()
    const progress = surfaces.flag('progress')
    progress.value = true
    surfaces.open('settings')
    progress.value = false
    expect(surfaces.current.value.kind).toBe('settings')
  })
})
