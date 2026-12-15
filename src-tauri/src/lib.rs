mod anki;
mod db;
mod domain;
mod error;
mod extensions;
mod graph;
mod media;
mod pack_operations;
mod pack_registry;
mod scheduler;
mod source_pack;
mod source_sync;
mod workspace;
mod world_registry;
use media::AssetReceipt;
use pack_operations::{ConflictResolution, CopyNotesInput, CopyNotesReceipt, PackUpdatePreview};
use workspace::{
    NodeDocumentInput, NodeDocumentReceipt, RevisionSummary, SourceConflict, SubsetInput,
    WorkspaceState,
};

use std::path::Path;
use std::sync::{Arc, OnceLock};

use rusqlite::Connection;
use tauri::Manager;
use tokio::sync::Mutex;

use anki::{AnkiConnectPackSourceInput, AnkiDeckInspectInput, AnkiDeckProbe};
use extensions::NodeExtensionData;
use graph::{
    ConnectNotesInput, ConnectionLayer, CreateNodeInput, Edge, Layer, Node, NodeProgress, NoteType,
    NoteTypeInput, PerspectiveInput, RelationKind, WorldConfig,
};
use pack_registry::{
    GitHubPackSourceInput, LocalPackPathProbe, LocalPackSourceInput, PackRegistryEntry,
};
use scheduler::{ReviewEvent, SchedulerDescriptor};
use source_pack::{SourcePackCompileResult, SourcePackDiagnostics, SourcePackProbeResult};
use world_registry::{CreateLocalWorldInput, ScanRoot, WorldPackInfo};

// ---------------------------------------------------------------------------
// DB state — initialized once in setup, shared across all resolver calls.
// OnceLock is safe as a static because Arc<Mutex<Connection>> is Send + Sync.
// ---------------------------------------------------------------------------

type DbState = Arc<Mutex<Connection>>;

#[cfg(test)]
mod binding_tests {
    use super::*;
    #[test]
    fn export_bindings() {
        let _ = taurpc::create_ipc_handler::<_, tauri::Wry>(ApiImpl.into_handler());
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/bindings.ts");
        let source = std::fs::read_to_string(&path).unwrap();
        let normalized = source
            .lines()
            .map(str::trim_end)
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        std::fs::write(path, normalized).unwrap();
    }
}

static DB: OnceLock<DbState> = OnceLock::new();

fn db() -> &'static DbState {
    DB.get()
        .expect("DB not initialized — setup() has not run yet")
}

async fn with_db<T: Send + 'static>(
    operation: impl FnOnce(&Connection) -> T + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(move || {
        let connection = db().blocking_lock();
        operation(&connection)
    })
    .await
    .map_err(|error| format!("Database worker failed: {error}"))
}

fn ensure_starter_pack(local_worlds_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let starter = local_worlds_dir.join("starter-example");
    if starter.join("pack.toml").exists() {
        return Ok(());
    }
    concept_pack::scaffold::create(
        &starter,
        "starter-example",
        "Start exploring",
        Some("A small space to make your own."),
        true,
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// TauRPC API definition — generates src/bindings.ts
// ---------------------------------------------------------------------------

#[taurpc::procedures(export_to = "../src/bindings.ts")]
trait GraphApi {
    async fn import_media(path: String) -> Result<AssetReceipt, String>;
    async fn get_media_data(asset_id: String) -> Result<String, String>;
    async fn preview_workspace_update(path: String) -> Result<PackUpdatePreview, String>;
    async fn apply_workspace_update(
        preview_id: String,
        resolutions: Vec<ConflictResolution>,
    ) -> Result<WorkspaceState, String>;
    async fn export_source_workspace(path: String) -> Result<(), String>;
    async fn export_workspace(path: String) -> Result<(), String>;
    async fn copy_notes(input: CopyNotesInput) -> Result<CopyNotesReceipt, String>;
    async fn get_source_conflicts() -> Result<Vec<SourceConflict>, String>;
    async fn resolve_source_conflict(id: String, use_file: bool) -> Result<WorkspaceState, String>;
    async fn get_workspace_state() -> Result<WorkspaceState, String>;
    async fn get_content_history() -> Result<Vec<RevisionSummary>, String>;
    async fn get_revision_diff(revision_id: String) -> Result<workspace::RevisionDiff, String>;
    async fn create_checkpoint(label: String) -> Result<WorkspaceState, String>;
    async fn restore_revision(
        revision_id: String,
        expected_revision: String,
    ) -> Result<WorkspaceState, String>;
    async fn save_node_document(
        input: NodeDocumentInput,
    ) -> Result<NodeDocumentReceipt, concept_domain::AppFailure>;
    async fn save_recovery_draft(node_id: String, document: String) -> Result<(), String>;
    async fn get_recovery_draft(node_id: String) -> Result<Option<String>, String>;
    async fn set_subset(input: SubsetInput) -> Result<(), String>;
    async fn refresh_workspace_sources() -> Result<WorkspaceState, String>;
    // Layers
    async fn get_layers() -> Result<Vec<Layer>, String>;
    async fn get_world_config() -> Result<Option<WorldConfig>, String>;
    async fn get_world_packs() -> Result<Vec<WorldPackInfo>, String>;
    async fn get_pack_registry() -> Result<Vec<PackRegistryEntry>, String>;
    async fn get_relation_kinds() -> Result<Vec<RelationKind>, String>;
    async fn get_connection_layers() -> Result<Vec<ConnectionLayer>, String>;
    async fn create_layer(name: String, display_order: i32) -> Result<Layer, String>;
    async fn create_connection_layer(
        id: Option<String>,
        name: String,
        display_order: i32,
        metadata: Option<String>,
    ) -> Result<ConnectionLayer, String>;
    async fn upsert_perspective(input: PerspectiveInput) -> Result<ConnectionLayer, String>;

    // Nodes — edges embedded, no second IPC round-trip
    async fn get_nodes(layer_id: String) -> Result<Vec<Node>, String>;
    async fn create_node(input: CreateNodeInput) -> Result<Node, String>;
    async fn delete_node(id: String) -> Result<WorkspaceState, String>;
    async fn mark_learned(id: String, learned: bool) -> Result<Node, String>;
    async fn update_node_position(id: String, x: f64, y: f64, z: f64) -> Result<(), String>;
    async fn get_note_types() -> Result<Vec<NoteType>, String>;
    async fn get_note_type(id: String) -> Result<NoteType, String>;
    async fn get_node_progress() -> Result<Vec<NodeProgress>, String>;
    async fn get_scheduler_algorithms() -> Result<Vec<SchedulerDescriptor>, String>;
    async fn get_review_events() -> Result<Vec<ReviewEvent>, String>;
    async fn get_node_extension_data(
        node_id: String,
        extension_key: Option<String>,
    ) -> Result<Vec<NodeExtensionData>, String>;
    async fn set_node_extension_data(
        node_id: String,
        extension_key: String,
        data_json: String,
    ) -> Result<NodeExtensionData, String>;
    async fn create_note_type(input: NoteTypeInput) -> Result<NoteType, String>;
    async fn update_note_type(id: String, input: NoteTypeInput) -> Result<NoteType, String>;
    async fn duplicate_note_type(
        source_id: String,
        name: String,
        world_id: Option<String>,
    ) -> Result<NoteType, String>;
    async fn set_node_note_type(
        node_id: String,
        note_type_id: Option<String>,
    ) -> Result<Node, String>;
    async fn set_node_progress_status(node_id: String, status: String) -> Result<Node, String>;
    async fn review_node(
        node_id: String,
        grade: String,
        scheduler_key: Option<String>,
    ) -> Result<Node, String>;

    // Edges & Perspectives
    async fn create_edge(
        source_id: String,
        target_id: String,
        edge_type: String,
        connection_layer_id: Option<String>,
    ) -> Result<Edge, String>;
    async fn connect_notes(input: ConnectNotesInput) -> Result<Edge, String>;
    async fn delete_edge(id: String) -> Result<(), String>;

    // World & pack management
    async fn create_local_world(input: CreateLocalWorldInput) -> Result<WorldPackInfo, String>;
    async fn select_world(world_id: String) -> Result<(), String>;
    async fn reload_active_world() -> Result<(), String>;
    async fn add_github_pack_source(
        input: GitHubPackSourceInput,
    ) -> Result<PackRegistryEntry, String>;
    async fn add_local_pack_source(
        input: LocalPackSourceInput,
    ) -> Result<PackRegistryEntry, String>;
    async fn list_anki_decks(base_url: Option<String>) -> Result<Vec<String>, String>;
    async fn inspect_anki_deck(input: AnkiDeckInspectInput) -> Result<AnkiDeckProbe, String>;
    async fn add_anki_pack_source(
        input: AnkiConnectPackSourceInput,
    ) -> Result<PackRegistryEntry, String>;
    async fn inspect_local_pack_path(path: String) -> Result<LocalPackPathProbe, String>;
    async fn probe_source_pack(path: String) -> Result<SourcePackProbeResult, String>;
    async fn compile_source_pack(path: String) -> Result<SourcePackCompileResult, String>;
    async fn validate_source_pack(path: String) -> Result<SourcePackDiagnostics, String>;
    async fn export_runtime_pack_from_source(path: String, out_path: String) -> Result<(), String>;
    async fn update_pack_source(
        id: String,
        input: GitHubPackSourceInput,
    ) -> Result<PackRegistryEntry, String>;
    async fn update_local_pack_source(
        id: String,
        input: LocalPackSourceInput,
    ) -> Result<PackRegistryEntry, String>;
    async fn update_anki_pack_source(
        id: String,
        input: AnkiConnectPackSourceInput,
    ) -> Result<PackRegistryEntry, String>;
    async fn remove_pack_source(id: String) -> Result<(), String>;
    async fn delete_local_world(pack_path: String) -> Result<(), String>;
    async fn install_pack_source(id: String) -> Result<PackRegistryEntry, String>;
    async fn refresh_pack_source(id: String) -> Result<PackRegistryEntry, String>;
    async fn check_pack_source_updates(id: String) -> Result<PackRegistryEntry, String>;
}

// ---------------------------------------------------------------------------
// Resolver implementation
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct ApiImpl;

#[taurpc::resolvers]
impl GraphApi for ApiImpl {
    async fn get_revision_diff(
        self,
        revision_id: String,
    ) -> Result<workspace::RevisionDiff, String> {
        with_db(move |conn| workspace::revision_diff(conn, &revision_id).map_err(|e| e.to_string()))
            .await?
    }
    async fn import_media(self, path: String) -> Result<AssetReceipt, String> {
        with_db(move |conn| media::import(conn, &path).map_err(|e| e.to_string())).await?
    }

    async fn get_media_data(self, asset_id: String) -> Result<String, String> {
        with_db(move |conn| media::data_uri(conn, &asset_id).map_err(|e| e.to_string())).await?
    }

    async fn export_source_workspace(self, path: String) -> Result<(), String> {
        with_db(move |conn| {
            pack_operations::export_source(conn, std::path::Path::new(&path))
                .map_err(|e| e.to_string())
        })
        .await?
    }

    async fn preview_workspace_update(self, path: String) -> Result<PackUpdatePreview, String> {
        with_db(move |conn| pack_operations::preview_update(conn, &path).map_err(|e| e.to_string()))
            .await?
    }

    async fn apply_workspace_update(
        self,
        preview_id: String,
        resolutions: Vec<ConflictResolution>,
    ) -> Result<WorkspaceState, String> {
        with_db(move |conn| {
            pack_operations::apply_update(conn, &preview_id, resolutions).map_err(|e| e.to_string())
        })
        .await?
    }

    async fn export_workspace(self, path: String) -> Result<(), String> {
        with_db(move |conn| {
            pack_operations::export_runtime(conn, std::path::Path::new(&path))
                .map_err(|e| e.to_string())
        })
        .await?
    }

    async fn copy_notes(self, input: CopyNotesInput) -> Result<CopyNotesReceipt, String> {
        with_db(move |conn| pack_operations::copy_notes(conn, input).map_err(|e| e.to_string()))
            .await?
    }

    async fn get_source_conflicts(self) -> Result<Vec<SourceConflict>, String> {
        with_db(move |conn| workspace::source_conflicts(conn).map_err(|e| e.to_string())).await?
    }

    async fn resolve_source_conflict(
        self,
        id: String,
        use_file: bool,
    ) -> Result<WorkspaceState, String> {
        with_db(move |conn| {
            workspace::resolve_source(conn, &id, use_file).map_err(|e| e.to_string())
        })
        .await?
    }

    async fn get_workspace_state(self) -> Result<WorkspaceState, String> {
        with_db(move |conn| workspace::state(conn).map_err(|e| e.to_string())).await?
    }

    async fn get_content_history(self) -> Result<Vec<RevisionSummary>, String> {
        with_db(move |conn| workspace::revisions(conn).map_err(|e| e.to_string())).await?
    }

    async fn create_checkpoint(self, label: String) -> Result<WorkspaceState, String> {
        with_db(move |conn| workspace::checkpoint(conn, &label).map_err(|e| e.to_string())).await?
    }

    async fn restore_revision(
        self,
        revision_id: String,
        expected_revision: String,
    ) -> Result<WorkspaceState, String> {
        with_db(move |conn| {
            workspace::restore(conn, &revision_id, &expected_revision).map_err(|e| e.to_string())
        })
        .await?
    }

    async fn save_node_document(
        self,
        input: NodeDocumentInput,
    ) -> Result<NodeDocumentReceipt, concept_domain::AppFailure> {
        with_db(move |conn| workspace::save_document(conn, input))
            .await
            .map_err(|e| concept_domain::AppFailure::Io {
                operation: e,
                retryable: true,
            })?
    }

    async fn save_recovery_draft(self, node_id: String, document: String) -> Result<(), String> {
        with_db(move |conn| {
            workspace::save_recovery_draft(conn, &node_id, &document).map_err(|e| e.to_string())
        })
        .await?
    }

    async fn get_recovery_draft(self, node_id: String) -> Result<Option<String>, String> {
        with_db(move |conn| workspace::recovery_draft(conn, &node_id).map_err(|e| e.to_string()))
            .await?
    }

    async fn set_subset(self, input: SubsetInput) -> Result<(), String> {
        with_db(move |conn| workspace::set_subset(conn, input).map_err(|e| e.to_string())).await?
    }

    async fn refresh_workspace_sources(self) -> Result<WorkspaceState, String> {
        with_db(move |conn| workspace::refresh_sources(conn).map_err(|e| e.to_string())).await?
    }

    async fn get_layers(self) -> Result<Vec<Layer>, String> {
        with_db(move |conn| graph::query_layers(conn).map_err(|e| e.to_string())).await?
    }

    async fn get_world_config(self) -> Result<Option<WorldConfig>, String> {
        with_db(move |conn| graph::query_world_config(conn).map_err(|e| e.to_string())).await?
    }

    async fn get_world_packs(self) -> Result<Vec<WorldPackInfo>, String> {
        with_db(move |conn| world_registry::list_world_packs(conn).map_err(|e| e.to_string()))
            .await?
    }

    async fn get_pack_registry(self) -> Result<Vec<PackRegistryEntry>, String> {
        pack_registry::get_pack_registry().map_err(|e| e.to_string())
    }

    async fn get_relation_kinds(self) -> Result<Vec<RelationKind>, String> {
        with_db(move |conn| graph::query_relation_kinds(conn).map_err(|e| e.to_string())).await?
    }

    async fn get_connection_layers(self) -> Result<Vec<ConnectionLayer>, String> {
        with_db(move |conn| graph::query_connection_layers(conn).map_err(|e| e.to_string())).await?
    }

    async fn create_layer(self, name: String, display_order: i32) -> Result<Layer, String> {
        with_db(move |conn| {
            workspace::mutate_content(conn, "Create layer", |conn| {
                graph::insert_layer(conn, &name, display_order)
            })
            .map_err(|e| e.to_string())
        })
        .await?
    }

    async fn create_connection_layer(
        self,
        id: Option<String>,
        name: String,
        display_order: i32,
        metadata: Option<String>,
    ) -> Result<ConnectionLayer, String> {
        with_db(move |conn| {
            workspace::mutate_content(conn, "Create relation layer", |conn| {
                graph::insert_connection_layer(
                    conn,
                    id.as_deref(),
                    &name,
                    display_order,
                    metadata.as_deref(),
                )
            })
            .map_err(|e| e.to_string())
        })
        .await?
    }

    async fn upsert_perspective(self, input: PerspectiveInput) -> Result<ConnectionLayer, String> {
        with_db(move |conn| {
            workspace::mutate_content(conn, "Update perspective", |conn| {
                graph::upsert_perspective(conn, input)
            })
            .map_err(|e| e.to_string())
        })
        .await?
    }

    async fn get_nodes(self, layer_id: String) -> Result<Vec<Node>, String> {
        with_db(move |conn| graph::query_nodes(conn, &layer_id).map_err(|e| e.to_string())).await?
    }

    async fn create_node(self, input: CreateNodeInput) -> Result<Node, String> {
        with_db(move |conn| {
            workspace::mutate_content(conn, "Create note", |conn| graph::insert_node(conn, input))
                .map_err(|e| e.to_string())
        })
        .await?
    }

    async fn delete_node(self, id: String) -> Result<WorkspaceState, String> {
        with_db(move |conn| {
            workspace::mutate_content(conn, "Delete note", |conn| {
                graph::soft_delete_node(conn, &id)
            })
            .map_err(|e| e.to_string())?;
            workspace::state(conn).map_err(|e| e.to_string())
        })
        .await?
    }

    async fn mark_learned(self, id: String, learned: bool) -> Result<Node, String> {
        with_db(move |conn| graph::set_learned(conn, &id, learned).map_err(|e| e.to_string()))
            .await?
    }

    async fn update_node_position(self, id: String, x: f64, y: f64, z: f64) -> Result<(), String> {
        with_db(move |conn| graph::set_node_position(conn, &id, x, y, z).map_err(|e| e.to_string()))
            .await?
    }

    async fn get_note_types(self) -> Result<Vec<NoteType>, String> {
        with_db(move |conn| graph::query_note_types(conn).map_err(|e| e.to_string())).await?
    }

    async fn get_note_type(self, id: String) -> Result<NoteType, String> {
        with_db(move |conn| graph::query_note_type(conn, &id).map_err(|e| e.to_string())).await?
    }

    async fn get_node_progress(self) -> Result<Vec<NodeProgress>, String> {
        with_db(move |conn| graph::query_node_progress(conn).map_err(|e| e.to_string())).await?
    }

    async fn get_scheduler_algorithms(self) -> Result<Vec<SchedulerDescriptor>, String> {
        Ok(scheduler::query_scheduler_descriptors())
    }

    async fn get_review_events(self) -> Result<Vec<ReviewEvent>, String> {
        with_db(move |conn| scheduler::query_review_events(conn).map_err(|e| e.to_string())).await?
    }

    async fn get_node_extension_data(
        self,
        node_id: String,
        extension_key: Option<String>,
    ) -> Result<Vec<NodeExtensionData>, String> {
        with_db(move |conn| {
            extensions::query_node_extension_data(conn, &node_id, extension_key.as_deref())
                .map_err(|e| e.to_string())
        })
        .await?
    }

    async fn set_node_extension_data(
        self,
        node_id: String,
        extension_key: String,
        data_json: String,
    ) -> Result<NodeExtensionData, String> {
        with_db(move |conn| {
            extensions::upsert_node_extension_data(conn, &node_id, &extension_key, &data_json)
                .map_err(|e| e.to_string())
        })
        .await?
    }

    async fn create_note_type(self, input: NoteTypeInput) -> Result<NoteType, String> {
        with_db(move |conn| {
            workspace::mutate_content(conn, "Create note type", |conn| {
                graph::insert_note_type(conn, input)
            })
            .map_err(|e| e.to_string())
        })
        .await?
    }

    async fn update_note_type(self, id: String, input: NoteTypeInput) -> Result<NoteType, String> {
        with_db(move |conn| {
            workspace::mutate_content(conn, "Edit note type", |conn| {
                graph::update_note_type(conn, &id, input)
            })
            .map_err(|e| e.to_string())
        })
        .await?
    }

    async fn duplicate_note_type(
        self,
        source_id: String,
        name: String,
        world_id: Option<String>,
    ) -> Result<NoteType, String> {
        with_db(move |conn| {
            workspace::mutate_content(conn, "Duplicate note type", |conn| {
                graph::duplicate_note_type(conn, &source_id, &name, world_id)
            })
            .map_err(|e| e.to_string())
        })
        .await?
    }

    async fn set_node_note_type(
        self,
        node_id: String,
        note_type_id: Option<String>,
    ) -> Result<Node, String> {
        with_db(move |conn| {
            workspace::mutate_content(conn, "Change note type", |conn| {
                graph::set_node_note_type(conn, &node_id, note_type_id)
            })
            .map_err(|e| e.to_string())
        })
        .await?
    }

    async fn set_node_progress_status(
        self,
        node_id: String,
        status: String,
    ) -> Result<Node, String> {
        with_db(move |conn| {
            graph::set_node_progress_status(conn, &node_id, &status).map_err(|e| e.to_string())
        })
        .await?
    }

    async fn review_node(
        self,
        node_id: String,
        grade: String,
        scheduler_key: Option<String>,
    ) -> Result<Node, String> {
        with_db(move |conn| {
            let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
            let node = scheduler::review_node(&tx, &node_id, &grade, scheduler_key.as_deref())
                .map_err(|e| e.to_string())?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(node)
        })
        .await?
    }

    async fn create_edge(
        self,
        source_id: String,
        target_id: String,
        edge_type: String,
        connection_layer_id: Option<String>,
    ) -> Result<Edge, String> {
        with_db(move |conn| {
            workspace::mutate_content(conn, "Create relation", |conn| {
                graph::insert_edge_with_relation(
                    conn,
                    &source_id,
                    &target_id,
                    &edge_type,
                    None,
                    connection_layer_id.as_deref(),
                )
            })
            .map_err(|e| e.to_string())
        })
        .await?
    }

    async fn connect_notes(self, input: ConnectNotesInput) -> Result<Edge, String> {
        with_db(move |conn| {
            workspace::mutate_content(conn, "Connect notes", |conn| {
                graph::connect_notes(conn, input)
            })
            .map_err(|e| e.to_string())
        })
        .await?
    }

    async fn delete_edge(self, id: String) -> Result<(), String> {
        with_db(move |conn| {
            workspace::mutate_content(conn, "Delete relation", |conn| {
                graph::remove_edge(conn, &id)
            })
            .map_err(|e| e.to_string())
        })
        .await?
    }

    async fn create_local_world(
        self,
        input: CreateLocalWorldInput,
    ) -> Result<WorldPackInfo, String> {
        with_db(move |conn| {
            world_registry::create_local_world(conn, input).map_err(|e| e.to_string())
        })
        .await?
    }

    async fn select_world(self, world_id: String) -> Result<(), String> {
        with_db(move |conn| {
            world_registry::select_world(conn, &world_id).map_err(|e| e.to_string())
        })
        .await?
    }

    async fn reload_active_world(self) -> Result<(), String> {
        with_db(move |conn| world_registry::reload_active_world(conn).map_err(|e| e.to_string()))
            .await?
    }

    async fn add_github_pack_source(
        self,
        input: GitHubPackSourceInput,
    ) -> Result<PackRegistryEntry, String> {
        pack_registry::add_github_pack_source(input).map_err(|e| e.to_string())
    }

    async fn add_local_pack_source(
        self,
        input: LocalPackSourceInput,
    ) -> Result<PackRegistryEntry, String> {
        pack_registry::add_local_pack_source(input).map_err(|e| e.to_string())
    }

    async fn list_anki_decks(self, base_url: Option<String>) -> Result<Vec<String>, String> {
        pack_registry::list_anki_decks(base_url.as_deref())
            .await
            .map_err(|e| e.to_string())
    }

    async fn inspect_anki_deck(self, input: AnkiDeckInspectInput) -> Result<AnkiDeckProbe, String> {
        pack_registry::inspect_anki_deck(input)
            .await
            .map_err(|e| e.to_string())
    }

    async fn add_anki_pack_source(
        self,
        input: AnkiConnectPackSourceInput,
    ) -> Result<PackRegistryEntry, String> {
        pack_registry::add_anki_pack_source(input).map_err(|e| e.to_string())
    }

    async fn inspect_local_pack_path(self, path: String) -> Result<LocalPackPathProbe, String> {
        pack_registry::inspect_local_pack_path(&path).map_err(|e| e.to_string())
    }

    async fn probe_source_pack(self, path: String) -> Result<SourcePackProbeResult, String> {
        source_pack::probe_source_pack_path(std::path::Path::new(&path)).map_err(|e| e.to_string())
    }

    async fn compile_source_pack(self, path: String) -> Result<SourcePackCompileResult, String> {
        let result = source_pack::compile_source_pack_json_from_path(std::path::Path::new(&path))
            .map_err(|e| e.to_string())?;
        if result
            .diagnostics
            .iter()
            .any(|item| item.severity == "error")
        {
            return Err("Source pack validation failed".into());
        }
        Ok(result)
    }

    async fn validate_source_pack(self, path: String) -> Result<SourcePackDiagnostics, String> {
        source_pack::validate_source_pack_from_path(std::path::Path::new(&path))
            .map_err(|e| e.to_string())
    }

    async fn export_runtime_pack_from_source(
        self,
        path: String,
        out_path: String,
    ) -> Result<(), String> {
        let result = source_pack::compile_source_pack_json_from_path(std::path::Path::new(&path))
            .map_err(|e| e.to_string())?;
        if result
            .diagnostics
            .iter()
            .any(|item| item.severity == "error")
        {
            return Err("Source pack validation failed".into());
        }
        std::fs::write(&out_path, result.pack_json).map_err(|e| e.to_string())
    }

    async fn update_pack_source(
        self,
        id: String,
        input: GitHubPackSourceInput,
    ) -> Result<PackRegistryEntry, String> {
        pack_registry::update_pack_source(&id, input).map_err(|e| e.to_string())
    }

    async fn update_local_pack_source(
        self,
        id: String,
        input: LocalPackSourceInput,
    ) -> Result<PackRegistryEntry, String> {
        pack_registry::update_local_pack_source(&id, input).map_err(|e| e.to_string())
    }

    async fn update_anki_pack_source(
        self,
        id: String,
        input: AnkiConnectPackSourceInput,
    ) -> Result<PackRegistryEntry, String> {
        pack_registry::update_anki_pack_source(&id, input).map_err(|e| e.to_string())
    }

    async fn remove_pack_source(self, id: String) -> Result<(), String> {
        pack_registry::remove_pack_source(&id).map_err(|e| e.to_string())
    }

    async fn delete_local_world(self, pack_path: String) -> Result<(), String> {
        with_db(move |conn| {
            world_registry::delete_local_world(conn, &pack_path).map_err(|e| e.to_string())
        })
        .await?
    }

    async fn install_pack_source(self, id: String) -> Result<PackRegistryEntry, String> {
        pack_registry::install_pack_source(&id)
            .await
            .map_err(|e| e.to_string())
    }

    async fn refresh_pack_source(self, id: String) -> Result<PackRegistryEntry, String> {
        pack_registry::refresh_pack_source(&id)
            .await
            .map_err(|e| e.to_string())
    }

    async fn check_pack_source_updates(self, id: String) -> Result<PackRegistryEntry, String> {
        pack_registry::check_pack_source_updates(&id)
            .await
            .map_err(|e| e.to_string())
    }
}

// ---------------------------------------------------------------------------
// App entry point
// ---------------------------------------------------------------------------

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub async fn run() {
    tauri::Builder::default()
        .setup(|app| {
            // Open / create the SQLite database in the app data directory.
            let data_dir = app.path().app_data_dir()?;
            #[cfg(debug_assertions)]
            let data_dir = std::env::var_os("CONCEPT_DATA_DIR")
                .map(std::path::PathBuf::from)
                .unwrap_or(data_dir);
            std::fs::create_dir_all(&data_dir)?;
            let user_worlds_dir = data_dir.join("worlds");
            std::fs::create_dir_all(&user_worlds_dir)?;
            let installed_worlds_dir = user_worlds_dir.join("installed");
            let local_worlds_dir = user_worlds_dir.join("local");
            std::fs::create_dir_all(&installed_worlds_dir)?;
            std::fs::create_dir_all(&local_worlds_dir)?;
            ensure_starter_pack(&local_worlds_dir)?;
            let conn = Connection::open(data_dir.join("graph.db"))?;
            let backup = data_dir.join("graph.before-workspaces.db");
            if !backup.exists() {
                conn.backup(rusqlite::DatabaseName::Main, &backup, None)?;
            }
            db::init_schema(&conn)?;
            let mut scan_roots = Vec::new();

            scan_roots.push(ScanRoot {
                kind: "installed".into(),
                path: installed_worlds_dir.clone(),
            });

            scan_roots.push(ScanRoot {
                kind: "local".into(),
                path: local_worlds_dir.clone(),
            });

            pack_registry::configure(user_worlds_dir.clone())?;
            world_registry::configure_scan_roots(scan_roots)?;
            world_registry::ensure_active_world_loaded(&conn)?;
            // Store in the global OnceLock — safe because setup() runs exactly once
            // before any IPC invocations can arrive.
            DB.set(Arc::new(Mutex::new(conn)))
                .map_err(|_| "DB already initialized")?;

            Ok(())
        })
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_prevent_default::init())
        .invoke_handler(taurpc::create_ipc_handler(ApiImpl.into_handler()))
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
