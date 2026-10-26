# Architecture

## Ownership and meaning

One pack owns one world. A note may be a member of multiple anchored subsets in that pack. An anchor owns at most one subset, and containment forms a DAG. Semantic relations retain canonical source and target endpoints and can contain cycles. Visibility layers, relation overlays, containment, and learning state have separate meanings.

Copies into another pack allocate new identities and remap internal references. They create no live sharing relationship. Learning history is not copied.

## Current structure

```text
crates/
  concept-domain/src/       IDs, models, runtime compatibility, invariants
  concept-pack/src/         source parser/compiler, validation, writer, merge, assets, scaffold
  concept-application/src/  command/revision contracts and ports
  concept-storage/src/      schema, numbered migrations, revision capture/restore
src-tauri/src/
  lib.rs                   startup and typed IPC transport
  graph.rs                 scoped persistence adapter and batched graph reads
  workspace.rs             authoring, drafts, history and source journal application functions
  source_sync.rs           directory inspection, whole-pack merge, expected-byte journal
  pack_operations.rs       snapshots, update previews, export and cross-pack copies
  media.rs                 scoped managed assets
  pack_registry.rs         provider registry and candidate installation
  world_registry.rs        pack session selection and library inspection
src/
  app/shell/               active surface state
  app/navigation/          route-frame contracts
  features/reader/          authored document renderer and media
  features/history/        comparison and recovery UI
  features/packs/          source synchronization UI
  shared/content/          sanitized Markdown/HTML pipeline
  shared/ui/               lazy CodeMirror editor
  scene/                   pure projection, layout workers, renderer and controllers
```

The frontend is responsible for camera math, layout, visual projection, keyboard routing, and rendering. Rust owns accepted content validation, ownership, revisions, persistence, and source reconciliation. Prevent duplicated domain rules; do not prohibit pure visual calculations.

The extraction is incomplete. Legacy graph DTOs and application functions still live in the desktop adapter. Components must not introduce new direct filesystem/database access or infer semantic meaning from display labels. Move remaining behavior behind concept-application ports incrementally, with regression tests before replacement.

## Persistence and revisions

SQLite entities are pack-scoped. Opening a pack selects a session without deleting any graph or personal state. Length-prefixed scoped IDs prevent delimiter collisions. Numbered migrations preserve legacy rows rather than matching notes by title.

The writer uses one serialized connection on Tokio's blocking pool. Content saves atomically accept the document, create a revision and source-write jobs, and remove the recovery draft. Request IDs make editor saves idempotent; expected revisions reject stale drafts. Legacy commands do not yet all use the complete command envelope.

Content snapshots exclude personal review/progress data. Restoring upserts content with the same identities and tombstones absent notes. Restore compares the expected revision, records a new revision, and journals source changes in the same database transaction. Snapshots are currently complete per revision; semantic deltas and periodic compaction remain work.

## Equal editing channels

Source files and app edits enter the same accepted workspace. Source synchronization compiles and validates the entire directory before applying changes. Three-way comparison uses the synchronized baseline, accepted local state, and external candidate. Object changes merge independently; ordered arrays remain atomic conflicts rather than being silently reordered.

A preview stores its expected accepted revision and observed source bytes. Applying a stale preview is rejected. Remote baselines retain the original upstream candidate, preserving local changes across future updates. Source bindings follow embedded note IDs, including renames.

File jobs store expected and desired bytes, operation and state. They compare before replacement and verify after writing. Failed writes remain pending; changed files become conflicts. Deletion moves managed documents into local trash. Directory junction checks prevent recovery paths from escaping the source root. These checks do not eliminate races from arbitrary concurrent filesystem mutation; an exclusive workspace writer lease is still required.

## Content and extensions

Rust NotePage and ContentBlock enums generate TypeScript unions through the IPC export test. Page/block identities and note/media/relation references are validated. The reader and preview use the same renderer. Markdown disables raw HTML and sanitizes output; imported card HTML is sanitized inside a script-disabled, resource-restricted iframe.

Pack data never executes extension code. Bundled code plugins are trusted application code. Registration follows successful setup, failed setup triggers disposal, dependencies are checked, and disposal is available. Explicit override ownership and compatibility ranges beyond API v1 remain unfinished.

See [implementation status](IMPLEMENTATION.md) for release gates and known limits.
