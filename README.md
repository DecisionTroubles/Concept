# Concept

A local-first 3D knowledge workspace where ideas are organized by **nested levels** and connected through **perspectives** — with a shared Rust core and a local **MCP server** for AI editing.

## What Makes It Different

* **Levels:** Organize notes into nested parent/child hierarchies (`L0 -> L1 -> L2...`) without duplicating content across systems.
* **Perspectives:** Connect notes through named lenses (e.g. *Concept Connections*, *Causal & Progression*) with typed directionality, layout influence, and rationales explaining why links matter.
* **AI-Ready (MCP):** `concept-mcp` exposes the workspace over stdio JSON-RPC so AI tools can inspect level trees, edit notes, organize levels, connect perspectives, and roll back revisions safely.
* **Local Packs:** Each pack owns its SQLite state, revision history, and optional `pack.toml` + Markdown source files.

## Stack

* **Frontend:** Vue 3, TypeScript, Effect-TS, Pinia, Three.js / TresJS
* **Backend:** Rust, Tauri v2, TauRPC, SQLite (`rusqlite`)
* **Crates:** `concept-domain`, `concept-pack`, `concept-application`, `concept-storage`, `concept-workspace`, `concept-mcp`

## Quick Start

Install frontend dependencies safely (without running package lifecycle hooks):

```sh
pnpm install --frozen-lockfile --ignore-scripts
```

Run the desktop app:

```sh
pnpm tauri dev
```

Run the MCP server (for AI clients):

```sh
cargo run -p concept-mcp
```

## Validation

```sh
cargo test --workspace
pnpm lint
pnpm type-check
pnpm test
pnpm build
pnpm check:versions
pnpm check:dependencies
```

## Documentation

* [Architecture](docs/DESIGN.md)
* [UI & Controls](docs/UI.md)
* [MCP Server](docs/MCP.md)
* [Pack Format](docs/PACK_FORMAT.md)
* [Plugins & Themes](docs/PLUGINS.md)
* [Dependency Policy](docs/DEPENDENCIES.md)
