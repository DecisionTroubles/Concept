# Changelog

## Unreleased — persistent knowledge workspace redesign

- Fixed the blank starter view by framing visible pack/context coordinates on entry and Recenter; made small-system labels readable. Resizing preserves manual camera position.
- Restored visible membership lines for older packs with no semantic edges, with a separate system-link control alongside relation overlays.
- Made F a repeatable Fly toggle with fixed-position mouse look, view-directed movement, mode-button access and cleanup beneath windows. Switching controls preserves the view while clearing orbit inertia.
- Synchronized camera and compass updates with the Three render loop and added legacy-pack/focus-return/Fly regression checks.
- Unified N/B/M/library/settings window shortcuts, focus and toggle behavior, including guarded dirty-editor transitions. Consolidated the bottom mode badge into the navigation dock.
- Added a full-App headless software-WebGL fixture for visible geometry, camera framing, window focus and compact-layout regression checks.

- Opening another pack preserves accepted notes, stable IDs, learning progress, extension data and revisions.
- Added domain, pack, application-contract and storage crates under one Cargo workspace.
- Added revision-checked editor saves, persistent recovery drafts, checkpoints, revision comparison and content restoration.
- Added source-v2/runtime-3 export, whole-directory source validation, three-way merge previews, rename tracking and an expected-byte recovery journal.
- Added anchored overlapping subsets, nested navigation, retained canonical relationship direction, independent cross-pack system copies and managed media.
- Replaced the dense reader/editor and pack library flows with focused surfaces; added shared sanitized rendering and a neon dark theme.
- Moved force layout into a worker and introduced instanced node/batched relation rendering.
- Restored type checking, lint, meaningful regression fixtures and headless reader/editor tests. Removed unnecessary dependencies and added a documented supply-chain review.
- Unified application version locations at 2.9.3. This entry describes working-tree changes, not a published release.

Migration backups must be retained. The redesign is not release-complete; see docs/IMPLEMENTATION.md for remaining gates and known limits.
