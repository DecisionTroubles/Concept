//! The source directory is an editing interface, never a reseeding instruction.
use crate::{error::AppError, pack_operations, workspace};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SourceFile {
    pub path: String,
    pub bytes: String,
}
pub type SourceFiles = BTreeMap<String, SourceFile>;
fn io(error: impl std::fmt::Display) -> AppError {
    AppError::Other(error.to_string())
}
fn key(relative: &str, bytes: &str) -> Result<String, AppError> {
    if relative == "pack.toml" || relative == "theme.toml" {
        return Ok(format!("config:{relative}"));
    }
    let folder = relative.split('/').next().unwrap_or("");
    let folder = if folder == "connection-layers" {
        "relation-layers"
    } else {
        folder
    };
    let value: toml::Value = toml::from_str(bytes).map_err(io)?;
    let id = value
        .get("id")
        .and_then(toml::Value::as_str)
        .ok_or_else(|| io("Config file has no ID"))?;
    Ok(format!("config:{folder}:{id}"))
}
pub fn root(conn: &Connection, pack: &str) -> Result<Option<PathBuf>, AppError> {
    Ok(conn
        .query_row(
            "SELECT value FROM app_state WHERE key=?1",
            [format!("source-root:{pack}")],
            |r| r.get::<_, String>(0),
        )
        .optional()?
        .map(PathBuf::from))
}
/// Resolve existing ancestors too: a replaced directory junction must not
/// redirect a recovery job outside the explicitly opened pack.
pub fn checked_path(root: &Path, path: &Path) -> Result<PathBuf, AppError> {
    let canonical = fs::canonicalize(root).map_err(io)?;
    if !path.is_absolute() || !path.starts_with(root) {
        return Err(io("Source path escapes its pack"));
    }
    let mut ancestor = path;
    while !ancestor.exists() {
        ancestor = ancestor.parent().ok_or_else(|| io("Invalid source path"))?;
    }
    if !fs::canonicalize(ancestor)
        .map_err(io)?
        .starts_with(&canonical)
    {
        return Err(io("Source path escapes its pack"));
    }
    Ok(path.to_owned())
}
pub fn scan(root: &Path, pack: &str) -> Result<SourceFiles, AppError> {
    let canonical = fs::canonicalize(root).map_err(io)?;
    let source = concept_pack::load_source_pack_from_path(&canonical)?;
    let mut files = SourceFiles::new();
    for note in source.nodes {
        let path = checked_path(&canonical, &note.file_path)?;
        files.insert(
            concept_domain::scoped_id(pack, "note", &note.frontmatter.id),
            SourceFile {
                bytes: fs::read_to_string(&path).map_err(io)?,
                path: path.to_string_lossy().into(),
            },
        );
    }
    let mut configs = vec![canonical.join("pack.toml")];
    if canonical.join("theme.toml").is_file() {
        configs.push(canonical.join("theme.toml"));
    }
    for folder in [
        "note-types",
        "layers",
        "connection-layers",
        "relation-layers",
        "relation-kinds",
        "relations",
        "subsets",
        "relation-groups",
        "groups",
    ] {
        let directory = canonical.join(folder);
        if !directory.is_dir() {
            continue;
        }
        for entry in fs::read_dir(directory).map_err(io)? {
            let path = entry.map_err(io)?.path();
            if path.extension().is_some_and(|e| e == "toml") {
                configs.push(path);
            }
        }
    }
    for path in configs {
        let path = checked_path(&canonical, &path)?;
        let bytes = fs::read_to_string(&path).map_err(io)?;
        let relative = path
            .strip_prefix(&canonical)
            .map_err(io)?
            .to_string_lossy()
            .replace('\\', "/");
        if files
            .insert(
                key(&relative, &bytes)?,
                SourceFile {
                    path: path.to_string_lossy().into(),
                    bytes,
                },
            )
            .is_some()
        {
            return Err(io("Duplicate source identity"));
        }
    }
    Ok(files)
}
pub fn bind(conn: &Connection, pack: &str, files: &SourceFiles) -> Result<(), AppError> {
    conn.execute("DELETE FROM source_files WHERE pack_id=?1", [pack])?;
    for (id, file) in files {
        conn.execute(
            "INSERT INTO source_files VALUES(?1,?2,?3,?4)",
            params![pack, id, file.path, file.bytes],
        )?;
    }
    Ok(())
}
pub fn register(conn: &Connection, pack: &str, root: &Path) -> Result<(), AppError> {
    let (source, diagnostics) = concept_pack::compile_source_pack_from_path(root)?;
    if diagnostics.has_errors() {
        return Err(io("Source pack has validation errors"));
    }
    let files = scan(root, pack)?;
    // Never match recovered legacy database notes by title.
    for id in files.keys().filter(|id| !id.starts_with("config:")) {
        let exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM nodes WHERE id=?1 AND world_id=?2)",
            params![id, pack],
            |r| r.get(0),
        )?;
        if !exists {
            return Err(io("Source identity differs from recovered workspace; export a recovery copy before rebinding"));
        }
    }
    bind(conn, pack, &files)?;
    conn.execute(
        "INSERT OR IGNORE INTO app_state(key,value,updated_at) VALUES(?1,?2,strftime('%s','now'))",
        params![
            format!("source-baseline:{pack}"),
            pack_operations::keyed(&source)?.to_string()
        ],
    )?;
    Ok(())
}
pub fn queue_documents(conn: &Connection) -> Result<(), AppError> {
    let pack = pack_operations::runtime_pack(conn)?;
    let Some(root) = root(conn, &pack.world.id)? else {
        return Ok(());
    };
    for asset in &pack.assets {
        use base64::Engine;
        if asset.id.is_empty() || asset.id.contains(['/', '\\', ':']) || asset.id == ".." {
            return Err(io("Invalid asset filename"));
        }
        let path = root.join("assets").join(&asset.id);
        checked_path(&root, &path)?;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(&asset.data_base64)
            .map_err(io)?;
        if fs::read(&path).ok().as_ref() == Some(&bytes) {
            continue;
        }
        let exists:bool=conn.query_row("SELECT EXISTS(SELECT 1 FROM pending_file_writes WHERE pack_id=?1 AND path=?2 AND binary=1)",params![pack.world.id,path.to_string_lossy()],|r|r.get(0))?;
        if !exists {
            conn.execute("INSERT INTO pending_file_writes(id,pack_id,path,bytes,status,binary) VALUES(?1,?2,?3,?4,'pending',1)",params![uuid::Uuid::new_v4().to_string(),pack.world.id,path.to_string_lossy(),asset.data_base64])?;
        }
    }
    let mut active = BTreeSet::new();
    for (relative, desired) in concept_pack::source_documents::source_documents(&pack)? {
        let id = if relative.starts_with("notes/") {
            let (frontmatter, _) = concept_pack::markdown::split_frontmatter(&desired)?;
            let source: toml::Value = toml::from_str(&frontmatter).map_err(io)?;
            concept_domain::scoped_id(
                &pack.world.id,
                "note",
                source["id"].as_str().unwrap_or_default(),
            )
        } else {
            key(&relative, &desired)?
        };
        active.insert(id.clone());
        let binding: Option<(String, String)> = conn
            .query_row(
                "SELECT path,base_bytes FROM source_files WHERE pack_id=?1 AND entity_id=?2",
                params![pack.world.id, id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let is_new = binding.is_none();
        let (path, base) = binding
            .unwrap_or_else(|| (root.join(&relative).to_string_lossy().into(), String::new()));
        checked_path(&root, Path::new(&path))?;
        let bytes = if !is_new && !base.is_empty() && relative.ends_with(".toml") {
            concept_pack::writer::merge_toml(&base, &desired)?
        } else if !is_new && !base.is_empty() && relative.starts_with("notes/") {
            concept_pack::writer::patch_document_note(&base, &desired)?
        } else {
            desired
        };
        conn.execute("DELETE FROM pending_file_writes WHERE pack_id=?1 AND path=?2 AND status='pending' AND binary=0",params![pack.world.id,path])?;
        conn.execute("UPDATE pending_file_writes SET bytes=?1,operation='write' WHERE pack_id=?2 AND path=?3 AND status='conflict' AND binary=0",params![bytes,pack.world.id,path])?;
        if !is_new && bytes == base {
            continue;
        }
        if is_new {
            conn.execute(
                "INSERT INTO source_files VALUES(?1,?2,?3,'')",
                params![pack.world.id, id, path],
            )?;
        }
        // A conflict remains blocked; its proposed bytes track accepted content.
        conn.execute("INSERT INTO pending_file_writes(id,pack_id,path,expected_bytes,bytes,status) VALUES(?1,?2,?3,?4,?5,'pending')",params![uuid::Uuid::new_v4().to_string(),pack.world.id,path,if is_new||base.is_empty(){None}else{Some(base)},bytes])?;
    }
    let mut stmt =
        conn.prepare("SELECT entity_id,path,base_bytes FROM source_files WHERE pack_id=?1")?;
    let files = stmt
        .query_map([&pack.world.id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    for (id, path, base) in files {
        if active.contains(&id) || id == "config:theme.toml" || id.starts_with("config:groups:") {
            continue;
        }
        checked_path(&root, Path::new(&path))?;
        conn.execute("DELETE FROM pending_file_writes WHERE pack_id=?1 AND path=?2 AND status='pending' AND binary=0",params![pack.world.id,path])?;
        conn.execute("INSERT INTO pending_file_writes(id,pack_id,path,expected_bytes,bytes,status,operation) VALUES(?1,?2,?3,?4,'','pending','delete')",params![uuid::Uuid::new_v4().to_string(),pack.world.id,path,base])?;
    }
    conn.execute("INSERT INTO app_state(key,value,updated_at) VALUES(?1,?2,strftime('%s','now')) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![format!("source-target:{}",pack.world.id),pack_operations::keyed(&pack)?.to_string()])?;
    Ok(())
}
pub fn finish_journal(conn: &Connection, pack: &str) -> Result<(), AppError> {
    let remaining: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pending_file_writes WHERE pack_id=?1)",
        [pack],
        |r| r.get(0),
    )?;
    if !remaining {
        conn.execute("INSERT INTO app_state(key,value,updated_at) SELECT ?1,value,strftime('%s','now') FROM app_state WHERE key=?2 ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![format!("source-baseline:{pack}"),format!("source-target:{pack}")])?;
        conn.execute(
            "DELETE FROM app_state WHERE key=?1",
            [format!("source-target:{pack}")],
        )?;
    }
    Ok(())
}
pub fn refresh(conn: &Connection) -> Result<workspace::WorkspaceState, AppError> {
    workspace::flush_files(conn)?;
    let state = workspace::state(conn)?;
    let Some(root) = root(conn, &state.pack_id)? else {
        return Ok(state);
    };
    if state.pending_files > 0 {
        return Ok(state);
    }
    let result = (|| {
        let (incoming, diagnostics) = concept_pack::compile_source_pack_from_path(&root)?;
        if diagnostics.has_errors() {
            return Err(io(diagnostics
                .diagnostics
                .iter()
                .filter(|d| d.severity == "error")
                .map(|d| format!("{}: {}", d.file.as_deref().unwrap_or("pack"), d.message))
                .collect::<Vec<_>>()
                .join("\n")));
        }
        let validation = concept_pack::validation::validate_runtime(&incoming);
        if validation.has_errors() {
            return Err(io(validation
                .diagnostics
                .iter()
                .map(|d| d.message.clone())
                .collect::<Vec<_>>()
                .join("\n")));
        }
        let base: Option<String> = conn
            .query_row(
                "SELECT value FROM app_state WHERE key=?1",
                [format!("source-baseline:{}", state.pack_id)],
                |r| r.get(0),
            )
            .optional()?;
        let Some(base) = base else {
            return Err(io(
                "Source baseline unavailable; export a recovery copy before binding this folder",
            ));
        };
        let base: Value = serde_json::from_str(&base).map_err(io)?;
        let files = scan(&root, &state.pack_id)?;
        // Path-only renames are meaningful for subsequent writes even when the
        // parsed content did not change. Bind by embedded identity.
        if pack_operations::keyed(&incoming)? == base && state.conflicts.is_empty() {
            bind(conn, &state.pack_id, &files)?;
            return Ok(());
        }
        if let Some(preview) = &state.source_update {
            let unchanged:bool=conn.query_row("SELECT source_files=?1 AND expected_revision=?2 FROM pack_update_previews WHERE id=?3",params![serde_json::to_string(&files).map_err(io)?,state.revision_id,preview.id],|r|r.get(0))?;
            if unchanged {
                return Ok(());
            }
        }
        let preview = pack_operations::store_preview(conn, &base, incoming, Some(&files))?;
        conn.execute("INSERT INTO app_state(key,value,updated_at) VALUES(?1,?2,strftime('%s','now')) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![format!("source-preview:{}",state.pack_id),preview.id])?;
        if preview.conflicts.is_empty() {
            pack_operations::apply_update(conn, &preview.id, vec![])?;
        }
        Ok(())
    })();
    let diagnostic = match result {
        Ok(()) => String::new(),
        Err(error) => error.to_string(),
    };
    conn.execute("INSERT INTO app_state(key,value,updated_at) VALUES(?1,?2,strftime('%s','now')) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![format!("source-error:{}",state.pack_id),diagnostic])?;
    workspace::state(conn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{graph, pack_operations, workspace};
    struct Fixture {
        root: PathBuf,
        conn: Connection,
    }
    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("concept-sync-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(&root).unwrap();
            let root = fs::canonicalize(root).unwrap();
            let conn = Connection::open_in_memory().unwrap();
            crate::db::init_schema(&conn).unwrap();
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/space");
            let (pack, diagnostics) = concept_pack::compile_source_pack_from_path(&path).unwrap();
            assert!(!diagnostics.has_errors());
            concept_storage::workspace::select_pack(&conn, &pack.world.id).unwrap();
            crate::domain::seed_pack(&conn, &serde_json::to_string(&pack).unwrap()).unwrap();
            pack_operations::export_source(&conn, &root).unwrap();
            workspace::register_sources(&conn, &pack.world.id, &root).unwrap();
            workspace::state(&conn).unwrap();
            Self { root, conn }
        }
        fn node(&self) -> graph::Node {
            let pack = concept_storage::workspace::active_pack(&self.conn)
                .unwrap()
                .unwrap();
            graph::query_single_node(
                &self.conn,
                &concept_domain::scoped_id(&pack, "note", "systems"),
            )
            .unwrap()
        }
        fn edit(&self, title: &str) {
            let node = self.node();
            workspace::save_document(
                &self.conn,
                workspace::NodeDocumentInput {
                    request_id: uuid::Uuid::new_v4().to_string(),
                    expected_revision: workspace::state(&self.conn).unwrap().revision_id,
                    node_id: node.id,
                    title: title.into(),
                    note_type_id: node.note_type_id,
                    fields: node.note_fields,
                    content: Some("Unicode ∞\n\n```markdown\n# Not a field\n```".into()),
                    tags: node.tags,
                    pages: node.pages,
                },
            )
            .unwrap();
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            assert!(self
                .root
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("concept-sync-"));
            let _ = fs::remove_dir_all(&self.root);
        }
    }
    #[test]
    fn app_file_roundtrip_preserves_identity_markdown_and_organization() {
        let fixture = Fixture::new();
        let id = fixture.node().id;
        fixture.edit("App title");
        let raw = fs::read_to_string(fixture.root.join("notes/systems.md")).unwrap();
        assert!(raw.contains("App title"));
        assert!(raw.contains("# Not a field"));
        let state = refresh(&fixture.conn).unwrap();
        assert!(state.source_error.is_none(), "{:?}", state.source_error);
        assert!(state.source_update.is_none());
        assert_eq!(fixture.node().title, "App title");
        let path = fixture.root.join("notes/systems.md");
        fs::rename(&path, fixture.root.join("notes/renamed.md")).unwrap();
        let path = fixture.root.join("notes/renamed.md");
        fs::write(&path, raw.replace("App title", "File title")).unwrap();
        let state = refresh(&fixture.conn).unwrap();
        assert!(state.source_error.is_none(), "{:?}", state.source_error);
        assert!(state.source_update.is_none(), "Unexpected merge conflicts");
        assert_eq!(fixture.node().id, id);
        assert_eq!(fixture.node().title, "File title");
        let before = state.revision_id;
        let after = refresh(&fixture.conn).unwrap();
        assert_eq!(
            before, after.revision_id,
            "An unchanged source must not create revisions"
        );
    }
    #[test]
    fn plain_note_body_and_removed_memberships_survive_source_refresh() {
        let fixture = Fixture::new();
        let node = fixture.node();
        let state = workspace::state(&fixture.conn).unwrap();
        workspace::save_document(
            &fixture.conn,
            workspace::NodeDocumentInput {
                request_id: uuid::Uuid::new_v4().to_string(),
                expected_revision: state.revision_id,
                node_id: node.id.clone(),
                title: node.title,
                note_type_id: None,
                fields: BTreeMap::new(),
                content: Some("# Простая заметка\n\nNo schema required.".into()),
                tags: vec![],
                pages: vec![],
            },
        )
        .unwrap();
        workspace::set_subset(
            &fixture.conn,
            workspace::SubsetInput {
                anchor_id: node.id.clone(),
                member_ids: vec![],
            },
        )
        .unwrap();
        let state = refresh(&fixture.conn).unwrap();
        assert!(state.source_error.is_none(), "{:?}", state.source_error);
        assert!(state.source_update.is_none());
        let note = fixture.node();
        assert!(note.note_type_id.is_none());
        assert!(note.content_data.unwrap().contains("Простая заметка"));
        assert!(!graph::query_nodes(&fixture.conn, "*")
            .unwrap()
            .iter()
            .any(|n| n.parent_node_ids.contains(&node.id)));
    }
    #[test]
    fn invalid_source_is_preserved_and_last_valid_content_remains() {
        let fixture = Fixture::new();
        let path = fixture.root.join("subsets/systems.toml");
        fs::write(&path, "this is invalid TOML").unwrap();
        let before = workspace::state(&fixture.conn).unwrap().revision_id;
        let state = refresh(&fixture.conn).unwrap();
        assert!(state.source_error.is_some());
        assert_eq!(state.revision_id, before);
        assert_eq!(fs::read_to_string(path).unwrap(), "this is invalid TOML");
    }
    #[test]
    fn simultaneous_title_edits_require_a_fresh_explicit_resolution() {
        let fixture = Fixture::new();
        let path = fixture.root.join("notes/systems.md");
        let raw = fs::read_to_string(&path).unwrap();
        fs::write(&path, raw.replace("Systems thinking", "External title")).unwrap();
        fixture.edit("Local title");
        assert_eq!(fixture.node().title, "Local title");
        let state = refresh(&fixture.conn).unwrap();
        assert!(state.source_error.is_none(), "{:?}", state.source_error);
        let preview = state.source_update.expect("Expected merge preview");
        assert!(preview.conflicts.iter().any(|c| c.path.ends_with("/title")));
        fs::write(
            &path,
            raw.replace("Systems thinking", "A newer external title"),
        )
        .unwrap();
        let choices = preview
            .conflicts
            .iter()
            .map(|c| pack_operations::ConflictResolution {
                path: c.path.clone(),
                use_incoming: true,
            })
            .collect();
        assert!(pack_operations::apply_update(&fixture.conn, &preview.id, choices).is_err());
        let preview = refresh(&fixture.conn).unwrap().source_update.unwrap();
        let choices = preview
            .conflicts
            .iter()
            .map(|c| pack_operations::ConflictResolution {
                path: c.path.clone(),
                use_incoming: true,
            })
            .collect();
        let state = pack_operations::apply_update(&fixture.conn, &preview.id, choices).unwrap();
        assert!(state.conflicts.is_empty());
        assert_eq!(fixture.node().title, "A newer external title");
    }
    #[test]
    fn copy_remaps_conflicting_asset_names_without_replacing_destination_bytes() {
        let fixture = Fixture::new();
        let node = fixture.node();
        let source = node.pack_id.clone();
        let mut destination = pack_operations::runtime_pack(&fixture.conn).unwrap();
        destination.world.id = "media-destination".into();
        concept_storage::workspace::select_pack(&fixture.conn, "media-destination").unwrap();
        crate::domain::seed_pack(&fixture.conn, &serde_json::to_string(&destination).unwrap())
            .unwrap();
        let original = b"\x89PNG\r\n\x1a\nsource";
        let other = b"\x89PNG\r\n\x1a\ndestination";
        for (pack, bytes) in [
            (source.as_str(), original.as_slice()),
            ("media-destination", other.as_slice()),
        ] {
            let hash = concept_pack::assets::fingerprint(bytes);
            fixture
                .conn
                .execute(
                    "INSERT INTO asset_blobs VALUES(?1,'image/png',?2)",
                    params![hash, bytes],
                )
                .unwrap();
            fixture
                .conn
                .execute(
                    "INSERT INTO pack_assets VALUES(?1,'shared.png',?2)",
                    params![pack, hash],
                )
                .unwrap();
        }
        concept_storage::workspace::select_pack(&fixture.conn, &source).unwrap();
        let pages = serde_json::json!({"pages":[{"kind":"content","id":"page","title":"Media","layout":"article","blocks":[{"kind":"image","id":"image","asset_id":"shared.png","alt":"Source image"}]}]});
        fixture
            .conn
            .execute(
                "UPDATE nodes SET metadata=?1 WHERE id=?2",
                params![pages.to_string(), node.id],
            )
            .unwrap();
        pack_operations::copy_notes(
            &fixture.conn,
            pack_operations::CopyNotesInput {
                note_id: node.id,
                destination_pack_id: "media-destination".into(),
                include_descendants: false,
            },
        )
        .unwrap();
        concept_storage::workspace::select_pack(&fixture.conn, "media-destination").unwrap();
        let new_asset = format!("{}.png", concept_pack::assets::fingerprint(original));
        let output = pack_operations::runtime_pack(&fixture.conn).unwrap();
        assert!(output
            .nodes
            .iter()
            .any(|node| node.metadata["pages"][0]["blocks"][0]["asset_id"] == new_asset));
        use base64::Engine;
        for (id, bytes) in [
            ("shared.png", other.as_slice()),
            (new_asset.as_str(), original.as_slice()),
        ] {
            let asset = output.assets.iter().find(|a| a.id == id).unwrap();
            assert_eq!(
                base64::engine::general_purpose::STANDARD
                    .decode(&asset.data_base64)
                    .unwrap(),
                bytes
            );
        }
    }
    #[test]
    fn structural_source_edits_and_copy_keep_pack_ownership() {
        let fixture = Fixture::new();
        let original = fixture.node();
        let pack = pack_operations::runtime_pack(&fixture.conn).unwrap();
        let mut new_note = pack
            .nodes
            .iter()
            .find(|n| n.id == "systems")
            .unwrap()
            .clone();
        new_note.id = "new-note".into();
        new_note.title = "New note".into();
        new_note.metadata = serde_json::json!({});
        let mut added = pack.clone();
        added.nodes = vec![new_note];
        let docs = concept_pack::source_documents::source_documents(&added).unwrap();
        fs::write(
            fixture.root.join("notes/new-note.md"),
            &docs["notes/new-note.md"],
        )
        .unwrap();
        let state = refresh(&fixture.conn).unwrap();
        assert!(state.source_error.is_none(), "{:?}", state.source_error);
        assert!(state.source_update.is_none());
        let id = concept_domain::scoped_id(&state.pack_id, "note", "new-note");
        assert_eq!(
            graph::query_single_node(&fixture.conn, &id).unwrap().title,
            "New note"
        );
        workspace::set_subset(
            &fixture.conn,
            workspace::SubsetInput {
                anchor_id: original.id.clone(),
                member_ids: vec![id.clone()],
            },
        )
        .unwrap();
        let state = refresh(&fixture.conn).unwrap();
        assert!(state.source_error.is_none(), "{:?}", state.source_error);
        assert!(state.source_update.is_none());
        assert!(graph::query_single_node(&fixture.conn, &id)
            .unwrap()
            .parent_node_ids
            .contains(&original.id));
        let mut destination = pack.clone();
        destination.world.id = "destination".into();
        destination.world.name = "Destination".into();
        concept_storage::workspace::select_pack(&fixture.conn, "destination").unwrap();
        crate::domain::seed_pack(&fixture.conn, &serde_json::to_string(&destination).unwrap())
            .unwrap();
        concept_storage::workspace::select_pack(&fixture.conn, &state.pack_id).unwrap();
        let result = pack_operations::copy_notes(
            &fixture.conn,
            pack_operations::CopyNotesInput {
                note_id: original.id.clone(),
                destination_pack_id: "destination".into(),
                include_descendants: true,
            },
        )
        .unwrap();
        assert_eq!(result.note_count, 2);
        assert_eq!(
            concept_storage::workspace::active_pack(&fixture.conn)
                .unwrap()
                .unwrap(),
            state.pack_id
        );
        concept_storage::workspace::select_pack(&fixture.conn, "destination").unwrap();
        let copies = graph::query_nodes(&fixture.conn, "*").unwrap();
        assert_eq!(copies.len(), pack.nodes.len() + 2);
        assert!(!copies.iter().any(|n| n.id == original.id || n.id == id));
        for note in copies {
            for edge in note.connections {
                assert!(edge.source_id.starts_with("11:destination:"));
                assert!(edge.canonical_target_id.starts_with("11:destination:"));
            }
        }
    }
}
