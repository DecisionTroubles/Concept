use crate::{error::AppError, graph};
use concept_domain::{AppFailure, NotePage};
use concept_storage::{history, workspace as storage};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, path::Path};

#[taurpc::ipc_type]
pub struct WorkspaceState {
    pub pack_id: String,
    pub revision_id: String,
    pub pending_files: u32,
    pub conflicts: Vec<String>,
    pub source_update: Option<crate::pack_operations::PackUpdatePreview>,
    pub source_error: Option<String>,
}
#[taurpc::ipc_type]
pub struct RevisionSummary {
    pub id: String,
    pub label: String,
    pub created_at: String,
}
#[taurpc::ipc_type]
pub struct ContentChange {
    pub table: String,
    pub entity_id: String,
    pub before: String,
    pub after: String,
}
#[taurpc::ipc_type]
pub struct RevisionDiff {
    pub revision_id: String,
    pub current_revision: String,
    pub changes: Vec<ContentChange>,
    pub total: u32,
}
#[taurpc::ipc_type]
pub struct NodeDocumentInput {
    pub request_id: String,
    pub expected_revision: String,
    pub node_id: String,
    pub title: String,
    pub note_type_id: Option<String>,
    pub fields: BTreeMap<String, String>,
    pub content: Option<String>,
    pub tags: Vec<String>,
    pub pages: Vec<NotePage>,
}
#[taurpc::ipc_type]
pub struct NodeDocumentReceipt {
    pub node: graph::Node,
    pub workspace: WorkspaceState,
}
#[taurpc::ipc_type]
pub struct SubsetInput {
    pub anchor_id: String,
    pub member_ids: Vec<String>,
}
#[taurpc::ipc_type]
pub struct SourceConflict {
    pub id: String,
    pub path: String,
    pub error: String,
    pub app_content: String,
    pub file_content: String,
}

fn failure(error: impl std::fmt::Display) -> AppFailure {
    AppFailure::Io {
        operation: error.to_string(),
        retryable: true,
    }
}
fn pack(conn: &Connection) -> Result<String, AppError> {
    storage::active_pack(conn)?.ok_or_else(|| AppError::Other("Open a pack first".into()))
}

pub fn state(conn: &Connection) -> Result<WorkspaceState, AppError> {
    let id = pack(conn)?;
    let mut revision = history::head(conn, &id)?;
    if revision.is_empty() {
        revision = history::checkpoint(
            conn,
            &id,
            &uuid::Uuid::new_v4().to_string(),
            "Recovered workspace",
        )?;
    }
    let pending_files = conn.query_row(
        "SELECT COUNT(*) FROM pending_file_writes WHERE pack_id=?1 AND status='pending'",
        [&id],
        |r| r.get::<_, u32>(0),
    )?;
    let mut stmt = conn
        .prepare("SELECT path FROM pending_file_writes WHERE pack_id=?1 AND status='conflict'")?;
    let conflicts = stmt
        .query_map([&id], |r| r.get(0))?
        .collect::<Result<Vec<String>, _>>()?;
    let source_update = crate::pack_operations::source_preview(conn, &id)?;
    let source_error: Option<String> = conn
        .query_row(
            "SELECT value FROM app_state WHERE key=?1",
            [format!("source-error:{id}")],
            |r| r.get(0),
        )
        .optional()?;
    Ok(WorkspaceState {
        source_update,
        source_error: source_error.filter(|s| !s.is_empty()),
        pack_id: id,
        revision_id: revision,
        pending_files,
        conflicts,
    })
}

pub fn revisions(conn: &Connection) -> Result<Vec<RevisionSummary>, AppError> {
    let mut stmt=conn.prepare("SELECT id,label,created_at FROM pack_revisions WHERE pack_id=?1 ORDER BY rowid DESC LIMIT 100")?;
    let rows = stmt
        .query_map([pack(conn)?], |r| {
            Ok(RevisionSummary {
                id: r.get(0)?,
                label: r.get(1)?,
                created_at: r.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn checkpoint(conn: &Connection, label: &str) -> Result<WorkspaceState, AppError> {
    if label.trim().is_empty() {
        return Err(AppError::Other("Name the checkpoint".into()));
    }
    history::checkpoint(
        conn,
        &pack(conn)?,
        &uuid::Uuid::new_v4().to_string(),
        label.trim(),
    )?;
    state(conn)
}

pub fn revision_diff(conn: &Connection, revision_id: &str) -> Result<RevisionDiff, AppError> {
    let state = state(conn)?;
    let before: String = conn.query_row(
        "SELECT document FROM pack_revisions WHERE id=?1 AND pack_id=?2",
        params![revision_id, state.pack_id],
        |r| r.get(0),
    )?;
    let before: Value =
        serde_json::from_str(&before).map_err(|e| AppError::Other(e.to_string()))?;
    let after: Value = serde_json::from_str(&history::capture(conn, &state.pack_id)?)
        .map_err(|e| AppError::Other(e.to_string()))?;
    let mut changes = Vec::new();
    let mut total = 0;
    fn rows(value: &Value) -> BTreeMap<String, Value> {
        value
            .as_array()
            .into_iter()
            .flatten()
            .map(|row| {
                let key = if let Some(id) = row["id"].as_str() {
                    id.to_string()
                } else {
                    row.as_object()
                        .into_iter()
                        .flat_map(|object| object.iter())
                        .filter(|(key, _)| key.ends_with("_id"))
                        .map(|(key, value)| format!("{key}={value}"))
                        .collect::<Vec<_>>()
                        .join(";")
                };
                (key, row.clone())
            })
            .collect()
    }
    for (table, old) in before
        .as_object()
        .ok_or_else(|| AppError::Other("Invalid revision snapshot".into()))?
    {
        let old = rows(old);
        let new = rows(&after[table]);
        for id in old
            .keys()
            .chain(new.keys())
            .collect::<std::collections::BTreeSet<_>>()
        {
            if old.get(id) == new.get(id) {
                continue;
            }
            total += 1;
            if changes.len() < 200 {
                changes.push(ContentChange {
                    table: table.clone(),
                    entity_id: id.clone(),
                    before: old
                        .get(id)
                        .map(|v| serde_json::to_string_pretty(v).unwrap_or_default())
                        .unwrap_or_else(|| "Absent".into()),
                    after: new
                        .get(id)
                        .map(|v| serde_json::to_string_pretty(v).unwrap_or_default())
                        .unwrap_or_else(|| "Absent".into()),
                });
            }
        }
    }
    Ok(RevisionDiff {
        revision_id: revision_id.into(),
        current_revision: state.revision_id,
        changes,
        total,
    })
}

pub fn restore(
    conn: &Connection,
    revision: &str,
    expected_revision: &str,
) -> Result<WorkspaceState, AppError> {
    if state(conn)?.revision_id != expected_revision {
        return Err(AppError::Other(
            "Content changed after the preview; compare the revision again before restoring".into(),
        ));
    }
    let tx = conn.unchecked_transaction()?;
    history::restore_within(&tx, &pack(&tx)?, revision)?;
    // A restoration updates accepted content; each bound source is journaled too.
    crate::source_sync::queue_documents(&tx)?;
    tx.commit()?;
    let _ = flush_files(conn);
    state(conn)
}

pub fn save_document(
    conn: &Connection,
    input: NodeDocumentInput,
) -> Result<NodeDocumentReceipt, AppFailure> {
    let current = state(conn).map_err(failure)?;
    let duplicate: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pack_revisions WHERE pack_id=?1 AND request_id=?2)",
            params![current.pack_id, input.request_id],
            |r| r.get(0),
        )
        .map_err(failure)?;
    if !duplicate {
        concept_application::require_revision(
            &input.request_id,
            &input.expected_revision,
            &current.revision_id,
            &input.node_id,
        )?;
    }
    if duplicate {
        return Ok(NodeDocumentReceipt {
            node: graph::query_single_node(conn, &input.node_id).map_err(failure)?,
            workspace: current,
        });
    }
    if input.title.trim().is_empty() {
        return Err(AppFailure::Validation {
            issues: vec![concept_domain::Diagnostic {
                code: "empty_title".into(),
                message: "Give this note a title".into(),
                entity_id: Some(input.node_id),
                file: None,
                line: None,
            }],
        });
    }
    let collect = |sql: &str| -> Result<std::collections::BTreeSet<String>, AppFailure> {
        let mut stmt = conn.prepare(sql).map_err(failure)?;
        let values = stmt
            .query_map([&current.pack_id], |r| r.get(0))
            .map_err(failure)?
            .collect::<Result<_, _>>()
            .map_err(failure)?;
        Ok(values)
    };
    concept_domain::validate_pages(
        &input.pages,
        &collect("SELECT id FROM nodes WHERE world_id=?1 AND deleted_at IS NULL")?,
        &collect("SELECT id FROM pack_assets WHERE world_id=?1")?,
        &collect("SELECT id FROM relation_kinds WHERE world_id=?1 AND active=1")?,
    )?;
    let tx = conn.unchecked_transaction().map_err(failure)?;
    graph::query_single_node(&tx, &input.node_id).map_err(failure)?;
    if let Some(id) = &input.note_type_id {
        let note_type = graph::query_note_type(&tx, id).map_err(failure)?;
        if note_type
            .world_id
            .as_ref()
            .is_some_and(|id| id != &current.pack_id)
        {
            return Err(failure("Note type belongs to another pack"));
        }
    }
    graph::update_node_content(
        &tx,
        &input.node_id,
        input.title.trim().into(),
        input.fields,
        input.content,
        input.tags,
    )
    .map_err(failure)?;
    graph::set_node_note_type(&tx, &input.node_id, input.note_type_id).map_err(failure)?;
    let old = graph::query_single_node(&tx, &input.node_id).map_err(failure)?;
    let mut metadata: Value = serde_json::from_str(&old.metadata).map_err(failure)?;
    metadata["pages"] = json!(input.pages);
    tx.execute(
        "UPDATE nodes SET metadata=?1 WHERE id=?2",
        params![metadata.to_string(), input.node_id],
    )
    .map_err(failure)?;
    let node = graph::query_single_node(&tx, &input.node_id).map_err(failure)?;
    crate::source_sync::queue_documents(&tx).map_err(failure)?;
    history::checkpoint(
        &tx,
        &current.pack_id,
        &input.request_id,
        &format!("Edit {}", node.title),
    )
    .map_err(failure)?;
    tx.execute(
        "DELETE FROM editor_drafts WHERE pack_id=?1 AND note_id=?2",
        params![current.pack_id, input.node_id],
    )
    .map_err(failure)?;
    tx.commit().map_err(failure)?;
    // A failed file sync must not turn an accepted save into an apparent failure.
    let _ = flush_files(conn);
    Ok(NodeDocumentReceipt {
        node,
        workspace: state(conn).map_err(failure)?,
    })
}

pub fn register_sources(conn: &Connection, pack_id: &str, root: &Path) -> Result<(), AppError> {
    if !root.join("pack.toml").is_file() {
        return Ok(());
    }
    let canonical = fs::canonicalize(root).map_err(|e| AppError::Other(e.to_string()))?;
    let tx = conn.unchecked_transaction()?;
    crate::source_sync::register(&tx, pack_id, &canonical)?;
    tx.execute("INSERT INTO app_state(key,value,updated_at) VALUES(?1,?2,strftime('%s','now')) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![format!("source-root:{pack_id}"),canonical.to_string_lossy()])?;
    tx.commit()?;
    Ok(())
}

pub fn flush_files(conn: &Connection) -> Result<(), AppError> {
    let mut stmt=conn.prepare("SELECT id,pack_id,path,expected_bytes,bytes,binary,operation FROM pending_file_writes WHERE status='pending' ORDER BY rowid")?;
    let jobs = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, bool>(5)?,
                r.get::<_, String>(6)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut touched = std::collections::BTreeSet::new();
    for (id, pack_id, path, expected, bytes, binary, operation) in jobs {
        touched.insert(pack_id.clone());
        let result = (|| -> Result<(), AppError> {
            let root = crate::source_sync::root(conn, &pack_id)?
                .ok_or_else(|| AppError::Other("Source folder unavailable".into()))?;
            let path = crate::source_sync::checked_path(&root, Path::new(&path))?;
            let conflict:bool=conn.query_row("SELECT EXISTS(SELECT 1 FROM pending_file_writes WHERE pack_id=?1 AND path=?2 AND status='conflict')",params![pack_id,path.to_string_lossy()],|r|r.get(0))?;
            if conflict {
                return Ok(());
            }
            let current = match fs::read(&path) {
                Ok(bytes) => Some(bytes),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                Err(error) => return Err(AppError::Other(error.to_string())),
            };
            let desired = if binary {
                use base64::Engine;
                base64::engine::general_purpose::STANDARD
                    .decode(&bytes)
                    .map_err(|e| AppError::Other(e.to_string()))?
            } else {
                bytes.as_bytes().to_vec()
            };
            let expected = expected.map(String::into_bytes);
            let safe = if operation == "delete" {
                current.is_none() || current == expected
            } else {
                current.as_ref() == Some(&desired) || current == expected
            };
            if !safe {
                conn.execute("UPDATE pending_file_writes SET status='conflict',error='Source changed outside the app' WHERE id=?1",[&id])?;
                return Ok(());
            }
            if operation == "delete" {
                if current.is_some() {
                    let trash = root.join(".concept-trash");
                    crate::source_sync::checked_path(&root, &trash)?;
                    fs::create_dir_all(&trash).map_err(|e| AppError::Other(e.to_string()))?;
                    let destination = trash.join(format!(
                        "{}-{}",
                        id,
                        path.file_name().unwrap_or_default().to_string_lossy()
                    ));
                    fs::rename(&path, destination).map_err(|e| AppError::Other(e.to_string()))?;
                }
            } else {
                concept_pack::writer::atomic_write(&path, &desired)
                    .map_err(|e| AppError::Other(e.to_string()))?;
                if fs::read(&path).map_err(|e| AppError::Other(e.to_string()))? != desired {
                    return Err(AppError::Other("File verification failed".into()));
                }
            }
            let tx = conn.unchecked_transaction()?;
            if operation == "delete" {
                tx.execute(
                    "DELETE FROM source_files WHERE pack_id=?1 AND path=?2",
                    params![pack_id, path.to_string_lossy()],
                )?;
            } else if !binary {
                tx.execute(
                    "UPDATE source_files SET base_bytes=?1 WHERE pack_id=?2 AND path=?3",
                    params![bytes, pack_id, path.to_string_lossy()],
                )?;
            }
            tx.execute("DELETE FROM pending_file_writes WHERE id=?1", [&id])?;
            tx.commit()?;
            Ok(())
        })();
        if let Err(error) = result {
            conn.execute(
                "UPDATE pending_file_writes SET error=?1 WHERE id=?2",
                params![error.to_string(), id],
            )?;
        }
    }
    for pack in touched {
        crate::source_sync::finish_journal(conn, &pack)?;
    }
    Ok(())
}

pub fn save_recovery_draft(
    conn: &Connection,
    node_id: &str,
    document: &str,
) -> Result<(), AppError> {
    graph::query_single_node(conn, node_id)?;
    let _: Value = serde_json::from_str(document).map_err(|e| AppError::Other(e.to_string()))?;
    conn.execute("INSERT INTO editor_drafts(pack_id,note_id,document,updated_at) VALUES(?1,?2,?3,strftime('%s','now')) ON CONFLICT(pack_id,note_id) DO UPDATE SET document=excluded.document,updated_at=excluded.updated_at",params![pack(conn)?,node_id,document])?;
    Ok(())
}
pub fn recovery_draft(conn: &Connection, node_id: &str) -> Result<Option<String>, AppError> {
    Ok(conn
        .query_row(
            "SELECT document FROM editor_drafts WHERE pack_id=?1 AND note_id=?2",
            params![pack(conn)?, node_id],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn set_subset(conn: &Connection, input: SubsetInput) -> Result<(), AppError> {
    let pack_id = pack(conn)?;
    graph::query_single_node(conn, &input.anchor_id)?;
    for id in &input.member_ids {
        graph::query_single_node(conn, id)?;
    }
    let tx = conn.unchecked_transaction()?;
    let subset_id = format!("subset:{}", input.anchor_id);
    let existing: Option<String> = tx
        .query_row(
            "SELECT id FROM subsets WHERE anchor_node_id=?1",
            [&input.anchor_id],
            |r| r.get(0),
        )
        .optional()?;
    let subset_id = existing.unwrap_or(subset_id);
    tx.execute(
        "INSERT OR IGNORE INTO subsets(id,world_id,anchor_node_id,name) VALUES(?1,?2,?3,'System')",
        params![subset_id, pack_id, input.anchor_id],
    )?;
    tx.execute(
        "DELETE FROM subset_members WHERE subset_id=?1",
        [&subset_id],
    )?;
    for (order, id) in input.member_ids.iter().enumerate() {
        tx.execute(
            "INSERT INTO subset_members VALUES(?1,?2,?3)",
            params![subset_id, id, order as i32],
        )?;
    }
    let cycle:bool=tx.query_row("WITH RECURSIVE walk(node,path,cycle) AS (SELECT ?1,','||?1||',',0 UNION ALL SELECT m.node_id,w.path||m.node_id||',',instr(w.path,','||m.node_id||',')>0 FROM walk w JOIN subsets s ON s.anchor_node_id=w.node JOIN subset_members m ON m.subset_id=s.id WHERE w.cycle=0) SELECT EXISTS(SELECT 1 FROM walk WHERE cycle=1)",[&input.anchor_id],|r|r.get(0))?;
    if cycle {
        return Err(AppError::Other(
            "A system cannot contain itself through its descendants".into(),
        ));
    }
    tx.execute(
        "UPDATE nodes SET parent_node_id=NULL WHERE parent_node_id=?1",
        [&input.anchor_id],
    )?;
    crate::source_sync::queue_documents(&tx)?;
    history::checkpoint(
        &tx,
        &pack_id,
        &uuid::Uuid::new_v4().to_string(),
        "Organize system",
    )?;
    tx.commit()?;
    let _ = flush_files(conn);
    Ok(())
}

pub fn refresh_sources(conn: &Connection) -> Result<WorkspaceState, AppError> {
    crate::source_sync::refresh(conn)
}

pub fn source_conflicts(conn: &Connection) -> Result<Vec<SourceConflict>, AppError> {
    let mut stmt=conn.prepare("SELECT id,path,COALESCE(error,'Source conflict'),bytes FROM pending_file_writes WHERE pack_id=?1 AND status='conflict' AND binary=0")?;
    let rows = stmt
        .query_map([pack(conn)?], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows
        .into_iter()
        .map(|(id, path, error, app_content)| SourceConflict {
            id,
            error,
            app_content,
            file_content: fs::read_to_string(&path)
                .unwrap_or_else(|_| "Source file unavailable".into()),
            path,
        })
        .collect())
}

pub fn resolve_source(
    conn: &Connection,
    id: &str,
    use_file: bool,
) -> Result<WorkspaceState, AppError> {
    if use_file {
        return refresh_sources(conn);
    }
    let pack_id = pack(conn)?;
    let path: String = conn.query_row(
        "SELECT path FROM pending_file_writes WHERE id=?1 AND pack_id=?2 AND status='conflict'",
        params![id, pack_id],
        |r| r.get(0),
    )?;
    let root = crate::source_sync::root(conn, &pack_id)?
        .ok_or_else(|| AppError::Other("Source folder unavailable".into()))?;
    crate::source_sync::checked_path(&root, Path::new(&path))?;
    let current = match fs::read_to_string(&path) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(AppError::Other(error.to_string())),
    };
    conn.execute(
        "UPDATE pending_file_writes SET expected_bytes=?1,status='pending',error=NULL WHERE id=?2",
        params![current, id],
    )?;
    flush_files(conn)?;
    state(conn)
}

pub fn mutate_content<T>(
    conn: &Connection,
    label: &str,
    change: impl FnOnce(&Connection) -> Result<T, AppError>,
) -> Result<T, AppError> {
    let tx = conn.unchecked_transaction()?;
    let result = change(&tx)?;
    crate::source_sync::queue_documents(&tx)?;
    history::checkpoint(&tx, &pack(&tx)?, &uuid::Uuid::new_v4().to_string(), label)?;
    tx.commit()?;
    let _ = flush_files(conn);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn database() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        crate::db::init_schema(&conn).unwrap();
        conn
    }
    fn fixture(id: &str) -> String {
        json!({"version":"2","world":{"id":id,"name":id},
          "note_types":[{"id":"concept","name":"Same label","fields":["Summary"]}],
          "relation_kinds":[{"id":"explains","label":"Explains","directed":true}],
          "layers":[{"id":"main","name":"Main","display_order":0}],
          "connection_layers":[{"id":"links","name":"Links","display_order":0}],
          "nodes":[{"id":"root","title":"Root","node_type":"concept","note_type_id":"concept","note_fields":{"Summary":"Before"},"content_data":null},
                   {"id":"child","title":"Child","node_type":"concept","note_type_id":"concept","parent_node_id":"root","note_fields":{},"content_data":null}],
          "edges":[{"id":"edge","source_id":"root","target_id":"child","relation_id":"explains","metadata":{"example":true}}]}).to_string()
    }
    fn open(conn: &Connection, id: &str) {
        let tx = conn.unchecked_transaction().unwrap();
        storage::select_pack(&tx, id).unwrap();
        crate::domain::seed_pack(&tx, &fixture(id)).unwrap();
        tx.commit().unwrap();
    }
    #[test]
    fn pack_switching_preserves_content_progress_ids_and_direction() {
        let conn = database();
        open(&conn, "a");
        let root = concept_domain::scoped_id("a", "note", "root");
        let child = concept_domain::scoped_id("a", "note", "child");
        graph::update_node_content(
            &conn,
            &root,
            "Local edit".into(),
            BTreeMap::new(),
            None,
            vec![],
        )
        .unwrap();
        crate::scheduler::review_node(&conn, &root, "good", None).unwrap();
        open(&conn, "b");
        assert_eq!(graph::query_nodes(&conn, "*").unwrap().len(), 2);
        assert!(graph::query_single_node(&conn, &root).is_err());
        storage::select_pack(&conn, "a").unwrap();
        let note = graph::query_single_node(&conn, &root).unwrap();
        assert_eq!(note.title, "Local edit");
        assert_eq!(note.progress_review_count, 1);
        let note = graph::query_single_node(&conn, &child).unwrap();
        let edge = &note.connections[0];
        assert!(!edge.outgoing);
        assert!(edge.directed);
        assert_eq!(edge.source_id, root);
        assert_eq!(edge.canonical_target_id, child);
        assert!(edge.metadata.contains("example"));
        assert_eq!(
            graph::query_note_types(&conn)
                .unwrap()
                .iter()
                .filter(|t| t.name == "Same label")
                .count(),
            1
        );
    }
    #[test]
    fn failed_import_rolls_back_the_active_pack_and_partial_rows() {
        let conn = database();
        open(&conn, "a");
        let bad = fixture("bad").replace("\"target_id\":\"child\"", "\"target_id\":\"missing\"");
        {
            let tx = conn.unchecked_transaction().unwrap();
            storage::select_pack(&tx, "bad").unwrap();
            assert!(crate::domain::seed_pack(&tx, &bad).is_err());
        }
        assert_eq!(pack(&conn).unwrap(), "a");
        assert_eq!(
            conn.query_row("SELECT COUNT(*) FROM worlds WHERE id='bad'", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert_eq!(graph::query_nodes(&conn, "*").unwrap().len(), 2);
    }
    #[test]
    fn optimistic_save_retries_are_idempotent_and_stale_writes_are_rejected() {
        let conn = database();
        open(&conn, "a");
        let node_id = concept_domain::scoped_id("a", "note", "root");
        let input = NodeDocumentInput {
            request_id: "request".into(),
            expected_revision: state(&conn).unwrap().revision_id,
            node_id: node_id.clone(),
            title: "Updated".into(),
            note_type_id: None,
            fields: BTreeMap::new(),
            content: None,
            tags: vec![],
            pages: vec![],
        };
        let result = save_document(&conn, input.clone()).unwrap();
        let retry = save_document(&conn, input.clone()).unwrap();
        assert_eq!(result.workspace.revision_id, retry.workspace.revision_id);
        let mut stale = input;
        stale.request_id = "other".into();
        assert!(matches!(
            save_document(&conn, stale),
            Err(AppFailure::Conflict { .. })
        ));
        assert_eq!(
            graph::query_single_node(&conn, &node_id).unwrap().title,
            "Updated"
        );
    }
    #[test]
    fn overlapping_memberships_are_allowed_but_cycles_roll_back() {
        let conn = database();
        open(&conn, "a");
        let root = concept_domain::scoped_id("a", "note", "root");
        let child = concept_domain::scoped_id("a", "note", "child");
        assert!(set_subset(
            &conn,
            SubsetInput {
                anchor_id: child.clone(),
                member_ids: vec![root.clone()]
            }
        )
        .is_err());
        assert!(graph::query_single_node(&conn, &root)
            .unwrap()
            .parent_node_ids
            .is_empty());
        assert_eq!(
            graph::query_single_node(&conn, &child)
                .unwrap()
                .parent_node_ids,
            vec![root]
        );
    }
}
