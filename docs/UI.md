# User interface

The base surface is a persistent knowledge space. The pack is already a topic: its overview shows its main aspects and their children together. Focusing a topic immediately reveals its children; a note remains one content identity even when it belongs to multiple systems. A compact summary offers reading and editing.

## Interaction

- Click focuses a note and immediately enters its children when it has any; Enter reads it.
- C/Space refocuses the selected note. Up, Escape, or Back leaves the system; no second action is required to reveal children.
- Breadcrumbs expose the route; Alt+Left/Right traverse saved frames.
- Ctrl+K opens pack-wide note search.
- E opens the selected note's editor in scene context.
- Ctrl+S accepts an editor revision.
- Escape closes the active surface before scene navigation.
- Tab/Shift+Tab cycle neighbors when the scene owns focus; dialogs and interactive controls keep ordinary focus traversal. With no selection, scene Tab opens the layer/relation panel.
- [ / ] cycle note layers. Q/E without a selection, or comma/period with a selection, cycle relation layers. Alt+1–9 chooses a note layer; Alt+Shift+1–9 chooses a relation layer.
- The relation panel combines overlays, isolates one on double-click, and exposes All/None with visual style samples. System links have a separate visibility control: they depict subset membership even when a legacy pack has no semantic edges. They never create stored relations.
- Explore uses mouse drag to orbit and the wheel to zoom. F or the mode button toggles Fly on and off, including when a scene button has focus. Fly drag rotates in place; WASD follows the viewing direction, R/V moves vertically and the wheel moves forward/back. F or Escape returns to the previous mode without jumping the view. Opening a major surface or losing window focus exits Fly and releases held input. Clicking a note while flying does not change modes. Graph H/L orbit, J/K tilt and I/U zoom.

All major surfaces, including pinned/map collections and Settings, use one surface controller and the shared Reka dialog shell. Global window shortcuts run through one capture-phase router: pressing the active shortcut closes it; another shortcut replaces it with one visible window. Text entry and key-rebinding capture retain their keys. Dirty editors guard transitions with Save/Keep/Discard choices. Scene movement is gated beneath an open surface and clears held keys on blur/visibility changes.

Camera movement runs on Three's render loop. Camera state and the compass publish after rendering, using current matrices and the canvas's CSS viewport. The HUD stays beneath UI panels and clears when returning to an unselected overview.

Explicit system navigation and Recenter exit Fly before restoring or fitting the camera. This does not prevent subsequently entering Fly again; the F toggle itself preserves the current context and view.

## Reader

A compact title/action header, one authored page, and a page footer form the reader. Learning, review history and connections are secondary actions. It is at most 920px wide and 88% of viewport height; prose is around 70 characters with 16px body text and 1.6 line height. Split content collapses on narrow windows. Authored extension pages have readable fallback Markdown.

## Editor

Content edits title, fields, Markdown and tags. Pages composes ordered reading pages and content blocks, including scoped media. Organization controls anchored membership and independent cross-pack copies. CodeMirror loads on demand. Preview uses the reader renderer.

A draft owns its note ID and base revision. Resource refreshes do not replace it. Recovery autosaves after 750ms. Close offers Save, Keep draft, Discard or Continue. A stale save retains the draft for explicit resolution. Full template migration previews and comprehensive relationship/group editing remain work.

## Visual tokens

| Role | Color |
| --- | --- |
| Space | #070A12 |
| Surface | #101622 |
| Raised surface | #182233 |
| Text | #E7EDF5 |
| Secondary text | #A5B2C6 |
| Focus/navigation | #5DE8F5 |
| Secondary accent | #E879F9 |
| Topic/checkpoint | #F5D76E |
| Error | #FF7B86 |

Neon Night is the default. Glow belongs on selections and small indicators; prose stays crisp. Reduced-motion CSS disables unnecessary animation. Full contrast/zoom and packaged WebView accessibility audits remain release gates.

The mode badge lives inside the navigation dock, so there are no competing fixed bottom bars. Pack entry and topic focus frame visible coordinates, including authored positions far from the origin. Recenter preserves the current heading; resizing does not reset manual orbit or zoom. Small systems keep their labels legible. Fresh startup applies the selected theme variables even when the default ID was already selected. See [the regression trace](EXPLORATION-REGRESSIONS.md).

## Headless visual verification

The isolated fixture runner exercises the actual reader/editor at 1366x768 and 800x600. It verifies page navigation, Escape/focus flow, draft recovery across data refresh, Ctrl+S, and horizontal overflow. Screenshots are in reports/ui. The full-scene fixture also mounts the real App and Three/Tres renderer against an isolated RPC adapter, with software WebGL. It checks starter mesh pixels, visible root/children, N/B/M/Settings/library switching, one focused dialog, draft-preserving transitions, discard recovery, authored coordinates and compact HUD bounds. These fixtures do not verify native Tauri IPC or hardware GPU performance.
