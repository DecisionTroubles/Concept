use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use rusqlite::Connection;
use serde_json::Value;

use crate::domain;
use crate::error::AppError;

#[taurpc::ipc_type]
pub struct CreateLocalWorldInput {
    pub id: Option<String>,
    pub name: String,
    pub description: Option<String>,
    pub template: String,
}

#[derive(Clone)]
pub struct ScanRoot {
    pub kind: String,
    pub path: PathBuf,
}

static SCAN_ROOTS: OnceLock<Vec<ScanRoot>> = OnceLock::new();

#[taurpc::ipc_type]
pub struct WorldPackInfo {
    pub world_id: Option<String>,
    pub world_name: Option<String>,
    pub pack_path: String,
    pub source_kind: String,
    pub valid: bool,
    pub is_active: bool,
    pub is_loaded: bool,
    pub error: Option<String>,
}

fn slugify(input: &str) -> String {
    let mut slug = String::new();
    let mut last_was_dash = false;
    for ch in input.chars() {
        let lowered = ch.to_ascii_lowercase();
        if lowered.is_ascii_alphanumeric() {
            slug.push(lowered);
            last_was_dash = false;
        } else if !last_was_dash {
            slug.push('-');
            last_was_dash = true;
        }
    }
    slug.trim_matches('-').to_string()
}

fn local_root() -> Result<PathBuf, AppError> {
    scan_roots()
        .iter()
        .find(|root| root.kind == "local")
        .map(|root| root.path.clone())
        .ok_or_else(|| AppError::Other("Local world root is not configured".into()))
}

pub fn configure_scan_roots(roots: Vec<ScanRoot>) -> Result<(), AppError> {
    SCAN_ROOTS
        .set(roots)
        .map_err(|_| AppError::Other("World scan roots already configured".into()))
}

fn scan_roots() -> &'static [ScanRoot] {
    SCAN_ROOTS.get().map(Vec::as_slice).unwrap_or(&[])
}

fn get_app_state(conn: &Connection, key: &str) -> Result<Option<String>, AppError> {
    let value = conn.query_row("SELECT value FROM app_state WHERE key = ?1", [key], |row| {
        row.get::<_, String>(0)
    });
    match value {
        Ok(value) => Ok(Some(value)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(err) => Err(AppError::Database(err)),
    }
}

fn clear_app_state(conn: &Connection, key: &str) -> Result<(), AppError> {
    conn.execute("DELETE FROM app_state WHERE key = ?1", [key])?;
    Ok(())
}

fn current_loaded_world_id(conn: &Connection) -> Result<Option<String>, AppError> {
    let value = conn.query_row(
        "SELECT id FROM worlds WHERE id=(SELECT value FROM app_state WHERE key='active_world_id') LIMIT 1",
        [],
        |row| row.get::<_, String>(0),
    );
    match value {
        Ok(value) => Ok(Some(value)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(err) => Err(AppError::Database(err)),
    }
}

fn collect_pack_files(root: &Path, out: &mut Vec<PathBuf>) -> Result<(), AppError> {
    if !root.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(root).map_err(|e| AppError::Other(e.to_string()))? {
        let entry = entry.map_err(|e| AppError::Other(e.to_string()))?;
        let path = entry.path();
        if path.is_dir() {
            collect_pack_files(&path, out)?;
            continue;
        }
        if path
            .file_name()
            .and_then(|name| name.to_str())
            .map(|name| name.eq_ignore_ascii_case("pack.json"))
            .unwrap_or(false)
        {
            out.push(path);
        }
    }
    Ok(())
}

pub fn inspect_pack_file(path: &Path, source_kind: &str) -> WorldPackInfo {
    let pack_path = path.to_string_lossy().to_string();
    let raw = match fs::read_to_string(path) {
        Ok(raw) => raw,
        Err(err) => {
            return WorldPackInfo {
                world_id: None,
                world_name: None,
                pack_path,
                source_kind: source_kind.to_string(),
                valid: false,
                is_active: false,
                is_loaded: false,
                error: Some(format!("Failed to read pack: {err}")),
            }
        }
    };

    let value: Value = match serde_json::from_str(&raw) {
        Ok(value) => value,
        Err(err) => {
            return WorldPackInfo {
                world_id: None,
                world_name: None,
                pack_path,
                source_kind: source_kind.to_string(),
                valid: false,
                is_active: false,
                is_loaded: false,
                error: Some(format!("Invalid JSON: {err}")),
            }
        }
    };

    let version = value.get("version").and_then(Value::as_str);
    let world_id = value
        .get("world")
        .and_then(|world| world.get("id"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let world_name = value
        .get("world")
        .and_then(|world| world.get("name"))
        .and_then(Value::as_str)
        .map(str::to_string);

    let error = if !matches!(version, Some("2" | "3")) {
        Some("Unsupported pack version. Versions 2 and 3 are supported.".to_string())
    } else if world_id.is_none() || world_name.is_none() {
        Some("Pack is missing world.id or world.name.".to_string())
    } else {
        None
    };

    WorldPackInfo {
        world_id,
        world_name,
        pack_path,
        source_kind: source_kind.to_string(),
        valid: error.is_none(),
        is_active: false,
        is_loaded: false,
        error,
    }
}

pub fn list_world_packs(conn: &Connection) -> Result<Vec<WorldPackInfo>, AppError> {
    let active_world_id = get_app_state(conn, "active_world_id")?;
    let loaded_world_id = current_loaded_world_id(conn)?;

    let mut infos = Vec::new();
    for root in scan_roots() {
        let mut files = Vec::new();
        collect_pack_files(&root.path, &mut files)?;
        files.sort();
        for file in files {
            let mut info = inspect_pack_file(&file, &root.kind);
            if let Some(world_id) = &info.world_id {
                info.is_active = active_world_id.as_ref() == Some(world_id);
                info.is_loaded = loaded_world_id.as_ref() == Some(world_id);
            }
            infos.push(info);
        }
    }

    let tracked_local_infos = crate::pack_registry::tracked_local_source_pack_infos()?;
    let tracked_local_world_ids: Vec<String> = tracked_local_infos
        .iter()
        .filter_map(|info| info.world_id.clone())
        .collect();

    infos.retain(|info| {
        if info.source_kind != "local" {
            return true;
        }
        match &info.world_id {
            Some(world_id) => !tracked_local_world_ids
                .iter()
                .any(|tracked_id| tracked_id == world_id),
            None => true,
        }
    });

    infos.extend(tracked_local_infos);
    let mut stmt = conn.prepare("SELECT id,name FROM worlds")?;
    for row in stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (id, name) = row?;
        if !infos
            .iter()
            .any(|info| info.world_id.as_deref() == Some(id.as_str()))
        {
            infos.push(WorldPackInfo {
                world_id: Some(id.clone()),
                world_name: Some(name),
                pack_path: String::new(),
                source_kind: "workspace".into(),
                valid: true,
                is_active: active_world_id.as_ref() == Some(&id),
                is_loaded: true,
                error: None,
            });
        }
    }

    infos.sort_by(|a, b| {
        let a_name = a.world_name.as_deref().unwrap_or(&a.pack_path);
        let b_name = b.world_name.as_deref().unwrap_or(&b.pack_path);
        a_name.cmp(b_name).then(a.pack_path.cmp(&b.pack_path))
    });

    Ok(infos)
}

fn find_pack_by_world_id(conn: &Connection, world_id: &str) -> Result<WorldPackInfo, AppError> {
    let mut matches: Vec<WorldPackInfo> = list_world_packs(conn)?
        .into_iter()
        .filter(|info| info.valid && info.world_id.as_deref() == Some(world_id))
        .collect();

    matches.sort_by_key(|info| match info.source_kind.as_str() {
        "local" => 0,
        "installed" => 1,
        _ => 2,
    });

    matches
        .into_iter()
        .next()
        .ok_or_else(|| AppError::NotFound(format!("World pack '{world_id}' not found")))
}

fn load_pack_file(conn: &Connection, world_id: &str) -> Result<(), AppError> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM worlds WHERE id=?1)",
        [world_id],
        |r| r.get(0),
    )?;
    if exists {
        concept_storage::workspace::select_pack(conn, world_id)?;
        return Ok(());
    }
    let selected = find_pack_by_world_id(conn, world_id)?;
    let json =
        fs::read_to_string(&selected.pack_path).map_err(|e| AppError::Other(e.to_string()))?;
    // Validate before starting an import. A failed import rolls back active selection too.
    let _ = concept_pack::validation::parse_runtime(&json)?;
    let tx = conn.unchecked_transaction()?;
    concept_storage::workspace::select_pack(&tx, world_id)?;
    domain::seed_pack(&tx, &json)?;
    tx.commit()?;
    if let Some(root) = Path::new(&selected.pack_path).parent() {
        crate::workspace::register_sources(conn, world_id, root)?;
    }
    crate::workspace::state(conn)?;
    crate::pack_operations::remember_baseline(conn)?;
    Ok(())
}

pub fn ensure_active_world_loaded(conn: &Connection) -> Result<(), AppError> {
    if current_loaded_world_id(conn)?.is_some() {
        return Ok(());
    }

    let packs = list_world_packs(conn)?;
    let selected_world_id = get_app_state(conn, "active_world_id")?;
    let selected = selected_world_id
        .and_then(|world_id| {
            packs
                .iter()
                .find(|info| info.valid && info.world_id.as_deref() == Some(world_id.as_str()))
                .and_then(|info| info.world_id.clone())
        })
        .or_else(|| {
            packs
                .iter()
                .find(|info| info.valid)
                .and_then(|info| info.world_id.clone())
        });

    let Some(world_id) = selected else {
        return Ok(());
    };

    load_pack_file(conn, &world_id)
}

pub fn select_world(conn: &Connection, world_id: &str) -> Result<(), AppError> {
    load_pack_file(conn, world_id)
}

pub fn reload_active_world(conn: &Connection) -> Result<(), AppError> {
    let active_world_id = get_app_state(conn, "active_world_id")?
        .or_else(|| current_loaded_world_id(conn).ok().flatten())
        .ok_or_else(|| AppError::Other("No active world selected".into()))?;
    load_pack_file(conn, &active_world_id)
}

pub fn delete_local_world(conn: &Connection, pack_path: &str) -> Result<(), AppError> {
    let target = PathBuf::from(pack_path);
    let local_root = scan_roots()
        .iter()
        .find(|root| root.kind == "local")
        .map(|root| root.path.clone())
        .ok_or_else(|| AppError::Other("Local world root is not configured".into()))?;

    if !target.exists() {
        return Err(AppError::NotFound(format!(
            "Local pack '{pack_path}' not found"
        )));
    }

    let canonical_target = fs::canonicalize(&target).map_err(|e| AppError::Other(e.to_string()))?;
    let canonical_local_root =
        fs::canonicalize(&local_root).map_err(|e| AppError::Other(e.to_string()))?;
    if !canonical_target.starts_with(&canonical_local_root) {
        return Err(AppError::Other(
            "Only managed local world copies can be deleted".into(),
        ));
    }

    let info = inspect_pack_file(&canonical_target, "local");
    let active_world_id = get_app_state(conn, "active_world_id")?;
    let loaded_world_id = current_loaded_world_id(conn)?;
    let deleted_world_id = info.world_id.clone();

    let delete_root = canonical_target
        .parent()
        .filter(|parent| {
            *parent != canonical_local_root && parent.starts_with(&canonical_local_root)
        })
        .map(Path::to_path_buf)
        .unwrap_or(canonical_target.clone());

    let trash = canonical_local_root
        .parent()
        .unwrap_or(&canonical_local_root)
        .join("trash");
    fs::create_dir_all(&trash).map_err(|e| AppError::Other(e.to_string()))?;
    fs::rename(&delete_root, trash.join(uuid::Uuid::new_v4().to_string()))
        .map_err(|e| AppError::Other(e.to_string()))?;

    if deleted_world_id.as_ref() == active_world_id.as_ref()
        || deleted_world_id.as_ref() == loaded_world_id.as_ref()
    {
        // Deleting source files never destroys the accepted database workspace.
        clear_app_state(conn, "active_world_id")?;
        ensure_active_world_loaded(conn)?;
    }

    Ok(())
}

pub fn create_local_world(
    conn: &Connection,
    input: CreateLocalWorldInput,
) -> Result<WorldPackInfo, AppError> {
    let world_name = input.name.trim();
    if world_name.is_empty() {
        return Err(AppError::Other("World name is required".into()));
    }

    let world_id = input
        .id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(slugify)
        .unwrap_or_else(|| slugify(world_name));
    if world_id.is_empty() {
        return Err(AppError::Other(
            "World id could not be derived from the name".into(),
        ));
    }

    if list_world_packs(conn)?
        .iter()
        .any(|info| info.world_id.as_deref() == Some(world_id.as_str()))
    {
        return Err(AppError::Other(format!(
            "World id '{world_id}' already exists"
        )));
    }

    let local_root = local_root()?;
    let world_dir = local_root.join(&world_id);
    if world_dir.exists() {
        return Err(AppError::Other(format!(
            "Local world directory already exists for '{world_id}'"
        )));
    }

    concept_pack::scaffold::create(
        &world_dir,
        &world_id,
        world_name,
        input.description.as_deref(),
        input.template.eq_ignore_ascii_case("starter"),
    )
    .inspect_err(|_| {
        let _ = fs::remove_dir_all(&world_dir);
    })?;

    let pack_path = world_dir.join("pack.json");
    Ok(inspect_pack_file(&pack_path, "local"))
}
