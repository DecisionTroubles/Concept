# MCP Server (`concept-mcp`)

`concept-mcp` exposes your local Concept workspace over **Model Context Protocol (JSON-RPC 2.0 on stdio)** using the shared `concept-workspace` crate. Every mutation validates DAG acyclicity and writes an atomic revision to `pack_revisions`.

## Running

```sh
cargo run -p concept-mcp
```

Optional flags and environment variables:
* `--data-dir <path>` or `CONCEPT_DATA_DIR`: Directory containing `graph.db` (defaults to the Tauri app data directory, e.g. `%APPDATA%\com.tauri-app.my` on Windows).
* `--pack <pack_id>`: Select a specific pack on startup.

## Available Tools

* **Workspace & Packs:** `workspace_status`, `list_packs`, `select_pack`, `create_pack`
* **Levels & Notes:** `get_level_tree`, `search_notes`, `get_note`, `upsert_note`, `set_level_children`, `delete_note`
* **Perspectives & Relations:** `list_perspectives`, `upsert_perspective`, `connect_notes`, `disconnect_notes`, `query_perspective`
* **History:** `history_list`, `create_checkpoint`, `restore_revision`

## Available Resources

* `concept://workspace/status`
* `concept://workspace/levels`
* `concept://workspace/perspectives`
