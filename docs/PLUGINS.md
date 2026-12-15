# Plugins & Overrides

Drop `.ts`, `.js`, or `.mjs` modules into `user-plugins/` to extend or override UI slots, themes, and node extension pages. Core plugins load first; user plugins load after them.

See [user-plugins/README.md](../user-plugins/README.md) and [user-plugins/example.plugin.ts](../user-plugins/example.plugin.ts) for minimal examples.

## Module Slot Overrides

Module slots are defined in [src/core/modules.ts](../src/core/modules.ts) (`GraphScene`, `LayerPanel`, `NodeDetailPanel`, `NodeEditorOverlay`, `ProgressOverlay`, `ModeIndicator`, `SettingsPanel`, `PackLibraryOverlay`, `NodeSearch`, `CompassHUD`, `BufferOverlay`).

```ts
import { definePlugin } from '@/core/plugin'
import CustomPanel from '@/overrides/CustomPanel.vue'

export default definePlugin({
  id: 'user.custom-panel',
  name: 'Custom Panel',
  modules: {
    NodeDetailPanel: CustomPanel,
  },
})
```

## Custom Themes

Plugins can register `ThemePreset` entries using the app CSS variables (`--app-canvas-bg`, `--app-overlay-bg`, `--app-overlay-border`, `--app-surface-raised`, `--app-text-primary`, `--app-text-secondary`, `--app-accent`). See [src/core/themes.ts](../src/core/themes.ts) for built-in presets.
