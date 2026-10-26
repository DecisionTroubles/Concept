# Exploration corrections

The original interaction was compared with `HEAD` in the scene controller, renderer, force layout, layer panel and input router. This correction preserves pack persistence, typed relation endpoints, the worker boundary, batched rendering and the unified surface controller.

| Area | Regression introduced during the redesign | Current behavior |
| --- | --- | --- |
| Pack entry | Overview projected only roots, and the starter put the whole world behind one welcome note. | Overview shows main aspects and their immediate children. New starters have three aspect roots, overlapping child membership and a deeper system. Existing content is never reseeded. |
| Focus | Selection and entering children became separate actions. | Focusing a topic immediately enters its children. Leaf notes stay in their context. Search can navigate into a deep note's parent system. Reading remains Enter/a Read action. |
| Layout | Widely spaced hash rings replaced the compact original layout. | Compact deterministic hierarchical placement, authored coordinates and optional worker force layout. Stable sibling order and a common system-placement function keep focus transitions coherent. |
| Camera | Context/aspect changes refitted to a new heading; reactive camera props could reapply the initial position. | One stable initial position, smooth topic focus, preserved heading on Recenter, no resize refit, manual interruption and frame-rate-independent smoothing equivalent to the original 0.06 at 60 FPS. |
| Movement | Scene neighbor navigation and layer/lens shortcuts were removed. | Mouse orbit/damping 0.05, wheel zoom, F/WASD/R/V fly at 14 units/sec, scene Tab/Shift+Tab, 1–9, layer and relation cycling. Graph H/L, J/K and I/U use the existing remappable bindings. Dialogs retain normal Tab traversal. |
| Relations | Generic thin/straight styles and reduced controls replaced the previous overlays. | Independent relation layers, multi-select, double-click isolate, All/None, swatches, smooth arcs/waves and dashes. Metadata takes precedence; legacy style defaults resolve by stable layer ID, never display name. Canonical source and target survive incoming queries. |
| Compass | Children required a visible semantic relation; singular parent pointers missed overlapping memberships. | Child navigation uses containment membership, independently of link visibility. Compass labels and numeric order use the same angular order. |
| Return route | Visibility layers were missing from saved frames. | Back/Forward restore the actual route, selection, camera, note layers and relation layers. Focus overlay entry/exit preferences remain supported. |

The relation panel and scene shortcuts dispatch the same organization commands. They do not install competing global listeners. Major windows still use the single surface controller, and fly/scene input is suspended beneath them.

Verification covers pure projection/navigation/camera behavior, a source-v2 starter round trip, and the real App/Three renderer in an isolated headless browser with software WebGL and fixture RPC. The desktop app is not launched. Native Tauri IPC and hardware GPU behavior remain outside that fixture's evidence.

## Follow-up: old starter, detached compass and Fly behavior

The original three-note starter contains child memberships and no semantic edges. The first fix tested the newer starter, which has actual semantic edges, and therefore missed its empty connection drawing. Membership now has its own projected system links and panel control, without mutating the pack or fabricating relation records. Unlayered semantic links also remain visible while relation overlays are enabled.

Fly previously reused OrbitControls, F only entered it, focused buttons suppressed it, and selection synchronization could change it back to graph mode. It now has a separate pointer-look controller, repeated F/mode-button toggles, input cleanup and a distinct movement contract. OrbitControls is disabled during Fly; leaving Fly preserves the current position and orientation. C/Space refocuses; Up/Escape/Back handle leaving systems.

The camera used a separate VueUse animation callback while labels/rendering used Three's loop. HUD projection could therefore use stale camera matrices. Camera updates now share the render loop, and saved camera/HUD state publishes after rendering with current matrices and the actual canvas viewport.

The full-scene fixture includes the legacy shape (three notes, array-based parent DTOs and zero semantic edges). It checks actual line pixels, the independent system-link toggle, compass projection after panning and returning, absence of a stale HUD in an unselected overview, repeated Fly entry/exit, fixed-position pointer look and window input isolation. Pure tests also cover membership projection, current-camera HUD matrices and preservation of camera pose when draining residual orbit inertia.
