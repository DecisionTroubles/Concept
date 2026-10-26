import { computed, readonly, ref } from 'vue'

export type SurfaceKind =
  | 'reader'
  | 'editor'
  | 'library'
  | 'settings'
  | 'search'
  | 'history'
  | 'progress'
  | 'worlds'
  | 'buffer'
  | 'conflicts'
export type BufferSurface = 'pinned' | 'map'
export type Surface =
  | { kind: 'scene' }
  | { kind: 'buffer'; buffer: BufferSurface }
  | { kind: Exclude<SurfaceKind, 'buffer'> }

/** Exactly one visible workspace. Switching never leaves a hidden modal active. */
export function createSurfaceController() {
  const current = ref<Surface>({ kind: 'scene' })
  const shortcutCapture = ref(false)
  const guards = new Map<SurfaceKind, () => boolean>()
  let pending: Surface | null = null
  function change(next: Surface, bypass = false) {
    if (JSON.stringify(current.value) === JSON.stringify(next)) return
    const previous = current.value.kind
    if (!bypass && previous !== 'scene' && guards.get(previous)?.() === false) {
      pending = next
      return
    }
    pending = null
    shortcutCapture.value = false
    current.value = next
  }
  function close() {
    change({ kind: 'scene' })
  }
  function open(kind: SurfaceKind) {
    change(kind === 'buffer' ? { kind, buffer: 'pinned' } : { kind })
  }
  function toggle(kind: SurfaceKind) {
    if (current.value.kind === kind) close()
    else open(kind)
  }
  function openBuffer(buffer: BufferSurface) {
    change({ kind: 'buffer', buffer })
  }
  function toggleBuffer(buffer: BufferSurface) {
    if (current.value.kind === 'buffer' && current.value.buffer === buffer) close()
    else openBuffer(buffer)
  }
  function beforeLeave(kind: SurfaceKind, guard: () => boolean) {
    guards.set(kind, guard)
    return () => {
      if (guards.get(kind) === guard) guards.delete(kind)
    }
  }
  function continueTransition() {
    change(pending ?? { kind: 'scene' }, true)
  }
  function cancelTransition() {
    pending = null
  }
  function flag(kind: SurfaceKind) {
    return computed({
      get: () => current.value.kind === kind,
      set: (value: boolean) => {
        if (value) open(kind)
        else if (current.value.kind === kind) close()
      },
    })
  }
  return {
    current: readonly(current),
    shortcutCapture,
    open,
    close,
    toggle,
    openBuffer,
    toggleBuffer,
    beforeLeave,
    continueTransition,
    cancelTransition,
    flag,
  }
}
const surfaces = createSurfaceController()
export function useSurfaces() {
  return surfaces
}
