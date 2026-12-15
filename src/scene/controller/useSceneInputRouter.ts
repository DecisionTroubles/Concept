import { isTextEntry } from '@/app/commands/useWorkspaceShortcuts'
import { useSurfaces } from '@/app/shell/surfaces'
import { useEventListener } from '@vueuse/core'
import { watch } from 'vue'
import { useOrganizationControls } from '@/features/explorer/organizationControls'
import type { useSceneController } from '@/scene/controller/useSceneController'

interface SceneInputRouterOptions {
  controller: ReturnType<typeof useSceneController>
}

export function useSceneInputRouter(options: SceneInputRouterOptions) {
  const graphStore = useGraphStore()
  const surfaces = useSurfaces()
  const editorMode = useEditorMode()
  const settings = useSettings()

  const organization = useOrganizationControls()
  const activeKeys = new Set<string>()

  function isInteractiveUiTarget(target: EventTarget | null): boolean {
    const element = target instanceof HTMLElement ? target : null
    if (!element) return false
    if (element.isContentEditable) return true
    return Boolean(
      element.closest(
        [
          'input',
          'textarea',
          'select',
          'button',
          'a[href]',
          '[role="button"]',
          '[role="textbox"]',
          '[contenteditable="true"]',
          '[data-hotkey-input="true"]',
        ].join(', ')
      )
    )
  }

  watch(
    () => surfaces.current.value.kind,
    () => {
      activeKeys.clear()
      editorMode.leaveFly()
    }
  )
  watch(
    () => editorMode.mode.value,
    () => activeKeys.clear(),
    { flush: 'sync' }
  )
  useEventListener(window, 'keydown', event => {
    if (event.defaultPrevented || event.repeat) return
    if (surfaces.current.value.kind !== 'scene') {
      activeKeys.clear()
      return
    }
    if (surfaces.shortcutCapture.value || event.isComposing || isTextEntry(event.target)) return
    const key = event.key.toLowerCase()
    if (!event.ctrlKey && !event.metaKey && !event.altKey && key === settings.keys.flyMode) {
      event.preventDefault()
      activeKeys.clear()
      editorMode.toggleFly()
      return
    }
    if (event.key === 'Escape') {
      event.preventDefault()
      options.controller.handleEscape()
      return
    }
    const isInteractiveTarget = isInteractiveUiTarget(event.target)
    if (event.altKey && (event.key === 'ArrowLeft' || event.key === 'ArrowRight')) {
      event.preventDefault()
      if (event.key === 'ArrowLeft') graphStore.goNavigationBack()
      else graphStore.goNavigationForward()
      return
    }
    if ((event.key === 'Backspace' || (event.altKey && event.key === 'ArrowUp')) && !isInteractiveTarget) {
      event.preventDefault()
      options.controller.goUpLevel()
      return
    }
    if (event.ctrlKey || event.metaKey) return
    const isSpaceFocusKey = event.key === ' '

    // Allow Enter/Space to activate focused buttons, but don't let button focus block scene number/layer shortcuts.
    if (isInteractiveTarget && (event.key === 'Enter' || isSpaceFocusKey) && editorMode.mode.value !== 'fly') return
    if (
      isInteractiveTarget &&
      editorMode.mode.value !== 'fly' &&
      !/^[0-9]$/.test(event.key) &&
      event.key !== 'Backspace'
    )
      return

    if (graphStore.activeBuffer !== 'none') return
    if (event.altKey && /^Digit[1-9]$/.test(event.code)) {
      event.preventDefault()
      organization.indexed(Number(event.code.slice(-1)), event.shiftKey)
      return
    }
    if (key === '[' || key === ']') {
      event.preventDefault()
      organization.cycleLayer(key === '[' ? -1 : 1)
      return
    }
    if (editorMode.mode.value !== 'fly' && editorMode.mode.value !== 'author') {
      if (key === ',' || key === '.' || (!graphStore.selectedNodeId && (key === 'q' || key === 'e'))) {
        event.preventDefault()
        organization.cycleRelations(key === ',' || key === 'q' ? -1 : 1)
        return
      }
      if (event.key === 'Tab' && (event.target === document.body || event.target instanceof HTMLCanvasElement)) {
        event.preventDefault()
        if (graphStore.selectedNodeId) options.controller.cycleNeighbor(!event.shiftKey)
        else organization.panelOpen.value = !organization.panelOpen.value
        return
      }
    }
    if (
      editorMode.mode.value === 'graph' &&
      [
        settings.keys.graphOrbitLeft,
        settings.keys.graphOrbitRight,
        settings.keys.graphTiltUp,
        settings.keys.graphTiltDown,
        settings.keys.graphZoomIn,
        settings.keys.graphZoomOut,
      ].includes(key)
    ) {
      activeKeys.add(key)
      event.preventDefault()
      return
    }

    if (editorMode.mode.value === 'author') {
      const scale = event.shiftKey ? 2.5 : event.altKey ? 0.35 : 1
      if (key === 'w' || event.key === 'ArrowUp') {
        event.preventDefault()
        options.controller.nudgeSelected(0, 0, -1, scale)
        return
      }
      if (key === 's' || event.key === 'ArrowDown') {
        event.preventDefault()
        options.controller.nudgeSelected(0, 0, 1, scale)
        return
      }
      if (key === 'a' || event.key === 'ArrowLeft') {
        event.preventDefault()
        options.controller.nudgeSelected(-1, 0, 0, scale)
        return
      }
      if (key === 'd' || event.key === 'ArrowRight') {
        event.preventDefault()
        options.controller.nudgeSelected(1, 0, 0, scale)
        return
      }
      if (key === 'q') {
        event.preventDefault()
        options.controller.nudgeSelected(0, -1, 0, scale)
        return
      }
      if (key === 'e') {
        event.preventDefault()
        options.controller.nudgeSelected(0, 1, 0, scale)
        return
      }
      if (key === 'c' && graphStore.selectedNodeId) {
        event.preventDefault()
        options.controller.startConnectFromSelected()
        return
      }
      if (key === 'x' && graphStore.selectedNodeId) {
        event.preventDefault()
        options.controller.expandNeighborSpacing()
        return
      }
      if (key === 'g' && graphStore.selectedNodeId) {
        event.preventDefault()
        options.controller.spreadSelected()
        return
      }
    }

    if (editorMode.mode.value === 'fly') {
      const flyMoveKeys = [
        settings.keys.flyForward,
        settings.keys.flyBack,
        settings.keys.flyLeft,
        settings.keys.flyRight,
        settings.keys.flyUp,
        settings.keys.flyDown,
      ]
      if (flyMoveKeys.includes(key)) {
        activeKeys.add(key)
        event.preventDefault()
      }
      return
    }

    if (key === settings.keys.graphMode && graphStore.selectedNodeId) {
      editorMode.enterGraph()
      return
    }
    if (graphStore.selectedNodeId && (key === settings.keys.openNode || event.key === 'Enter')) {
      event.preventDefault()
      options.controller.toggleCenteredDetail()
      return
    }
    if (graphStore.selectedNodeId && key === settings.keys.pinNode) {
      event.preventDefault()
      options.controller.togglePin(graphStore.selectedNodeId)
      return
    }
    if (graphStore.selectedNodeId && (key === settings.keys.focusView || isSpaceFocusKey)) {
      event.preventDefault()
      graphStore.focusNote(graphStore.selectedNodeId)
      return
    }

    if (
      graphStore.focusViewActive &&
      (event.key === 'ArrowLeft' || event.key === 'ArrowRight' || event.key === 'ArrowUp' || event.key === 'ArrowDown')
    ) {
      event.preventDefault()
      options.controller.moveSolarCursor(
        event.key === 'ArrowLeft'
          ? 'left'
          : event.key === 'ArrowRight'
            ? 'right'
            : event.key === 'ArrowUp'
              ? 'up'
              : 'down'
      )
      return
    }

    if (graphStore.selectedNodeId && !graphStore.centeredNodePanel) {
      if (event.key === '0') {
        event.preventDefault()
        options.controller.goUpLevel()
        return
      }
      const num = parseInt(event.key, 10)
      if (num >= 1 && num <= 9) {
        event.preventDefault()
        options.controller.jumpToNeighbor(num)
        return
      }
    }
    if (event.key === 'Backspace' && !graphStore.centeredNodePanel) {
      event.preventDefault()
      options.controller.goUpLevel()
      return
    }

    if (key === settings.keys.jumpBack) {
      event.preventDefault()
      options.controller.jumpBack()
    }
  })

  useEventListener(window, 'blur', () => {
    activeKeys.clear()
    editorMode.leaveFly()
  })
  useEventListener(document, 'visibilitychange', () => activeKeys.clear())
  useEventListener(window, 'keyup', event => {
    activeKeys.delete(event.key.toLowerCase())
  })

  return {
    activeKeys,
  }
}
