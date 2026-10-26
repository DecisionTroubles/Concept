# Redesign implementation status

This document records the working tree after the persistent knowledge-space implementation pass. It is a continuation record, not a claim that all nine planned stages are complete. Keep every acceptance gate in the approved product plan until it has been demonstrated.

## Implemented and covered

| Area | Current implementation | Evidence |
| --- | --- | --- |
| Baseline | Strict type check, working ESLint, standalone Vitest, production build, dependency policy | pnpm checks and build |
| Ownership | Stable scoped import IDs, pack-owned rows, transactional imports, no destructive switch/reset | Rust pack-switch and rollback tests |
| Content writes | Revision-checked/idempotent editor saves, recovery drafts, same-transaction history/source jobs | Rust stale/retry tests, headless editor fixture |
| History | Full content snapshots, checkpoints, comparison, expected-revision restore as a new revision, personal progress retained | storage restore test and history UI |
| Source editing | source-v2/runtime-3 readers/export, complete-directory validation and merge, rename identity, stale-preview rejection, pending writes/trash | source_sync regression tests |
| Organization | Anchored DAG subsets, overlapping membership, independent layers, preserved canonical relation endpoints/metadata | domain and backend tests |
| Copies | Independent destination IDs, internal relation/subset/page-reference remap, asset dedup, omitted-link count | structural/copy regression test |
| Reader/editor | Authored pages/blocks, minimal reader, shared preview, three editor modes, lazy CodeMirror, secondary learning tools | headless reader/editor fixture |
| Navigation | Nested systems, route frame Back/Forward, filters, child counts/show-more | pure projection/navigation tests |
| Rendering | Worker force layout, instanced node mesh, batched relation lines, resource disposal | production build; no GPU benchmark claim |
| Security | Sanitized Markdown, isolated imported HTML, checked asset formats, registry/path checks, version-specific script policy | dependency report and validation code |

## Remaining release gates, in order

1. Finish persistence isolation: replace remaining legacy writes with explicit pack/revision command envelopes; add composite foreign-key coverage/update guards; add a cross-process workspace writer lease and read-only second-instance behavior. Startup now preserves legacy data, but a complete ambiguity report and user-assisted legacy-ID resolution are still needed.
2. Finish source recovery: native debounced watcher, durable operation grouping, journal recovery fixtures for permissions/process interruption, asset deletion/rename synchronization, source-folder migration backups and full preservation fixtures. Polling currently handles source refresh. File-array ordering conflicts are atomic; block-level ordered merges are not complete.
3. Complete the authoring domain: typed field values in persisted notes instead of the legacy string-field adapter; relation-kind schemas, inverse labels, endpoint/cycle/parallel rules and group editing; tombstone delete previews, recoverable moves, template instantiation/migration previews, committed-command undo/redo and history retention/pruning.
4. Complete exploration persistence: an Unorganized route, per-context authored placements, ordered solar membership placement, persisted per-pack route/camera/filter restoration and invalid-context recovery. Configured roots and their children now appear at entry; focusing a topic immediately enters its system. Current Back/Forward frames restore camera and note/relation filters in session state. Pinned/map/settings routing uses the shared surface controller and global shortcut router; remaining scene command bindings still need full registry consolidation. The relation panel and restored scene controls share organization commands; see EXPLORATION-REGRESSIONS.md.
5. Finish bounded data access: compact scene DTOs and reader-on-demand queries, server-side bounded search, delta updates/cancellation and revision-tagged background jobs. Node/edge membership reads are batched, but the frontend still loads full pack nodes and some export queries remain per collection.
6. Finish extension contracts: explicit override ownership/priority independent of discovery order, supported-version ranges, isolated failure presentation and fallback tests. Pack data must never load executable code.
7. Measure performance and accessibility: 1k/10k/50k fixtures, p95 reader/search, 500-node/2k-link frame budget, draw calls, repeated-switch memory plateau, 200% zoom/contrast, keyboard-only flow, missing extension/media fixtures and low-effects behavior. No numeric performance target has been demonstrated yet.
8. Complete release validation: generated-contract drift in CI, reproducible dependency setup, migrated/fresh Windows packaged smoke suites, failed migration recovery and release version checks. The desktop app was intentionally not launched during the headless continuation at the user's request.

## Contracts to preserve

- Pack ownership is local and independent. Copying never makes shared mutable content.
- One anchor owns at most one child subset; membership may overlap, containment may not cycle.
- Display labels and filenames never reconcile identity.
- Accepted content, source baseline, remote upstream baseline, draft, review event, camera and revision are distinct state.
- Invalid source content stays untouched; failed writes stay pending; conflicted files are not overwritten.
- Source previews verify both the accepted head and observed source bytes before activation.
- Restore preserves learning state and creates a new revision. Never implement restore by deleting/reseeding the database.
- Content command, revision and source-write intent share a database transaction.
- All ordinary Markdown uses the shared sanitized renderer; imported HTML remains isolated from app commands.

## Validation commands

```sh
pnpm install --frozen-lockfile --ignore-scripts
cargo test --workspace
pnpm type-check
pnpm lint
pnpm test
pnpm build
pnpm check:versions
pnpm check:dependencies
pnpm build:ui-fixture
pnpm test:ui
```

Binding export is a Rust library test and opens no UI. The headless fixture runner needs an existing Playwright module/browser as described in README. It verifies reader/editor interaction against a mock RPC, not live Tauri IPC or hardware GPU performance. The separate full-App scene fixture verifies software WebGL geometry, camera framing, window focus/toggles and compact HUD bounds. Record native smoke results separately when explicitly authorized to launch the app.
