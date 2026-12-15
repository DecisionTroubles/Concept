# Architecture

## Core Model

Concept organizes local knowledge inside independent **packs**. Each pack owns its notes, level hierarchy, visibility layers, **perspectives**, typed semantic relations, note types, assets, and revision history.

* **Levels (Containment DAG):** A note can anchor child notes (`subsets` / `subset_members`), forming an acyclic hierarchy (`depth = 0, 1, 2, ...`). A note can belong to multiple parent levels without duplicating its content.
* **Perspectives (Interpretive Lenses):** Perspectives (`connection_layers` + typed `PerspectiveStyle` & `PerspectiveLayoutMode`) group relations by viewpoint (for example *Causal Flow* or *Structural Connections*). Relations carry canonical endpoints, directionality, weight, and an optional **rationale** explaining why two concepts connect under that perspective.
* **Cross-Pack Copies:** Copying notes or subtrees between packs allocates new scoped IDs, remaps internal links, and excludes personal study progress.

## Workspace Layout

```text
crates/
  concept-domain/       Typed IDs, NotePage/ContentBlock unions, PerspectiveStyle, DAG validation
  concept-pack/         Source reader/compiler (pack.toml + Markdown/TOML), merge, assets, scaffold
  concept-application/  CommandEnvelope / RevisionRepository contracts
  concept-storage/      SQLite schema, migrations, full-snapshot revision capture/restore
  concept-workspace/    Headless SQLite + revision workspace engine (shared by Tauri & MCP)
  concept-mcp/          Local stdio MCP server exposing workspace tools & resources to AI agents
src-tauri/              Desktop Tauri v2 shell and typed TauRPC IPC (generates src/bindings.ts)
src/
  core/effect/          Effect-TS Schemas and typed RPC error handling
  stores/graph/         State, hierarchy/perspective indexing, and focus navigation
  scene/                Pure 3D projection (levels, edges, compass HUD), force worker, Three/Tres renderer
  features/             Explorer rail, reader, history diff/restore, source sync
  components/           Non-blocking spatial drawer, layer/perspective panel, editor, search, settings
```

## Responsibilities

* **Rust** owns content validation, DAG cycle checks, style/rationale parsing, revisions, SQLite persistence, spaced-repetition scheduling, source sync, and the MCP server.
* **TypeScript / Vue** owns 3D layout, spatial projection, camera/keyboard routing, rendering, and the UI. Boundary JSON payloads are decoded through `effect` `Schema` in [schemas.ts](../src/core/effect/schemas.ts).

## Persistence & Source Sync

* SQLite entities are pack-scoped using length-prefixed IDs (`concept_domain::scoped_id`).
* Edits record atomic snapshots in `pack_revisions` while keeping learning progress separate.
* Source synchronization compares synchronized baselines, accepted local state, and directory candidates before applying writes, moving deleted managed documents into `.concept-trash`.
