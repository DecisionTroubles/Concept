# Concept

A local knowledge workspace you can explore as nested topic systems. Each pack owns an independent world, notes, organization, typed links, source files, and content history. Copying between packs creates independent notes.

## Stack and boundaries

Vue 3, TypeScript, Pinia, Three/Tres, Tauri 2, Rust, and SQLite remain the stack. The root Cargo workspace contains:

- concept-domain: portable models, IDs, page/block unions, containment and reference validation.
- concept-pack: source/runtime readers, validation, editable export, merge previews, safe file replacement, media, and scaffolds.
- concept-application: command/revision contracts and repository ports; extraction of the remaining use cases is ongoing.
- concept-storage: schema, numbered workspace migrations, revisions, and restoration.
- src-tauri: desktop IPC and current provider/application adapters.

See [architecture](docs/DESIGN.md), [pack format](WORLD_PACK.md), [UI](docs/UI.md), and [implementation status](docs/IMPLEMENTATION.md). The nine-stage redesign is in progress; the status document records remaining gates.

## Dependency setup

Use the exact pnpm version in package.json. The current headless validation environment uses Node 26.12.1 and Rust 1.99.1. These are recorded reference versions, not a request to replace an existing working runtime manager.

Install without executing dependency lifecycle hooks:

```sh
pnpm install --frozen-lockfile --ignore-scripts
pnpm check:dependencies
```

The lockfile is checked against a seven-day release-age policy, trust downgrade protection, restricted sources, and exact build-script allowances. The review script queries locked npm and Cargo versions for known malicious-package reports and verifies direct npm registry integrity. See [dependency policy and limitations](docs/DEPENDENCIES.md).

## Validation without launching the app

```sh
cargo test --workspace
pnpm type-check
pnpm lint
pnpm test
pnpm build
pnpm check:versions
```

The Rust binding-export test regenerates src/bindings.ts without opening a window. Browser fixture tests mount the real reader and editor against a fixture RPC adapter, using a headless browser and an isolated test origin:

```sh
pnpm build:ui-fixture
pnpm test:ui
pnpm build:scene-fixture
pnpm test:scene
```

The fixture runner accepts CONCEPT_PLAYWRIGHT_MODULE for an existing Playwright runtime and CONCEPT_BROWSER_CHANNEL for an installed browser channel such as msedge. It does not use a personal browser profile or connect to the desktop app.

## Application development

When an interactive app run is wanted, pnpm tauri dev starts the frontend through Tauri's beforeDevCommand. The frontend must remain available at localhost:1420. Vite excludes Cargo target directories from watching to avoid Windows DLL locks killing the dev server. A successful build is not a packaged Windows smoke test.

## Data and recovery

Opening an existing pack changes the session; it never resets or reseeds its accepted contents. The database is backed up before the workspace migration. Notes use stable pack-scoped identities. Accepted edits, recovery drafts, learning events, and navigation are distinct concerns.

Source jobs compare expected bytes before writing, retain failed/conflicted jobs, and preserve replaced files as .previous siblings. Removed managed documents move into pack-local .concept-trash. Invalid external content stays untouched while the app retains the last accepted revision. Multi-file replacement is journaled recovery, not an atomic filesystem transaction.

Keep migration backups until migrated content has been checked. Do not delete a database or source directory to fix a reload problem.

The native release executable is target/release/concept.exe. Its Cargo binary name is explicit, so a new build does not overwrite a previously running tauri-app.exe.
