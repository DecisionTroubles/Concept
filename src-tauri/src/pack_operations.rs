use crate::{error::AppError, graph, workspace};
use base64::Engine;
use concept_domain::{runtime::*, scoped_id};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

fn local(pack: &str, kind: &str, id: &str) -> String {
    id.strip_prefix(&scoped_id(pack, kind, ""))
        .unwrap_or(id)
        .to_string()
}
fn parse(raw: &str) -> Result<Value, AppError> {
    serde_json::from_str(raw).map_err(|e| AppError::Other(e.to_string()))
}
pub fn runtime_pack(conn: &Connection) -> Result<DomainPackV2, AppError> {
    let world = graph::query_world_config(conn)?
        .ok_or_else(|| AppError::Other("Open a pack first".into()))?;
    let config = parse(&world.config_json)?;
    let pack = &world.id;
    let nodes = graph::query_nodes(conn, "*")?;
    let note_types = graph::query_note_types(conn)?
        .into_iter()
        .map(|t| {
            Ok(PackNoteTypeV2 {
                id: local(pack, "note-type", &t.id),
                name: t.name,
                base_note_type_id: t.base_note_type_id.map(|id| local(pack, "note-type", &id)),
                fields: t.fields,
                schema_json: parse(&t.schema_json)?,
                layout_json: parse(&t.layout_json)?,
                metadata: parse(&t.metadata)?,
                is_default: t.is_default,
            })
        })
        .collect::<Result<Vec<_>, AppError>>()?;
    let layers = graph::query_layers(conn)?
        .into_iter()
        .map(|l| {
            Ok(PackLayerV2 {
                id: local(pack, "layer", &l.id),
                name: l.name,
                display_order: l.display_order,
                node_filter: parse(&l.filter_json)?["node_filter"].clone(),
                edge_filter: parse(&l.filter_json)?["edge_filter"].clone(),
                metadata: parse(&l.metadata)?,
            })
        })
        .collect::<Result<Vec<_>, AppError>>()?;
    let connection_layers = graph::query_connection_layers(conn)?
        .into_iter()
        .map(|l| {
            Ok(PackConnectionLayerV2 {
                id: local(pack, "relation-layer", &l.id),
                name: l.name,
                display_order: l.display_order,
                metadata: parse(&l.metadata)?,
            })
        })
        .collect::<Result<Vec<_>, AppError>>()?;
    let relation_kinds = graph::query_relation_kinds(conn)?
        .into_iter()
        .map(|r| {
            Ok(PackRelationKindV2 {
                id: local(pack, "relation-kind", &r.id),
                label: r.label,
                directed: r.directed,
                default_weight: r.default_weight,
                metadata: parse(&r.metadata)?,
            })
        })
        .collect::<Result<Vec<_>, AppError>>()?;
    let mut edges = BTreeMap::new();
    for node in &nodes {
        for edge in &node.connections {
            if !edge.outgoing {
                continue;
            }
            edges.insert(
                edge.id.clone(),
                PackEdgeV2 {
                    id: local(pack, "relation", &edge.id),
                    source_id: local(pack, "note", &edge.source_id),
                    target_id: local(pack, "note", &edge.canonical_target_id),
                    relation_id: edge
                        .relation_id
                        .as_ref()
                        .map(|id| local(pack, "relation-kind", id))
                        .unwrap_or_else(|| "user-link".into()),
                    edge_type: Some(edge.edge_type.clone()),
                    weight: Some(edge.weight),
                    connection_layer_membership: edge
                        .connection_layer_ids
                        .iter()
                        .map(|id| local(pack, "relation-layer", id))
                        .collect(),
                    metadata: parse(&edge.metadata)?,
                },
            );
        }
    }
    let mut stmt =
        conn.prepare("SELECT id,anchor_node_id FROM subsets WHERE world_id=?1 ORDER BY id")?;
    let subsets=stmt.query_map([pack],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?)))?.collect::<Result<Vec<_>,_>>()?.into_iter().map(|(id,anchor)|{
        let mut members=conn.prepare("SELECT node_id FROM subset_members WHERE subset_id=?1 ORDER BY display_order,node_id")?;
        let members=members.query_map([&id],|r|r.get::<_,String>(0))?.collect::<Result<Vec<_>,_>>()?.into_iter().map(|id|local(pack,"note",&id)).collect();
        Ok(PackSubset{id:local(pack,"subset",&id),anchor_note_id:local(pack,"note",&anchor),members})
    }).collect::<Result<Vec<_>,AppError>>()?;
    let mut stmt =
        conn.prepare("SELECT id,name FROM relation_groups WHERE world_id=?1 ORDER BY id")?;
    let relation_groups=stmt.query_map([pack],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?)))?.collect::<Result<Vec<_>,_>>()?.into_iter().map(|(id,name)|{
        let mut members=conn.prepare("SELECT edge_id FROM relation_group_members WHERE group_id=?1 ORDER BY display_order")?;
        let relations=members.query_map([&id],|r|r.get::<_,String>(0))?.collect::<Result<Vec<_>,_>>()?.into_iter().map(|id|local(pack,"relation",&id)).collect();Ok(PackRelationGroup{id:local(pack,"relation-group",&id),name,relations})
    }).collect::<Result<Vec<_>,AppError>>()?;
    let nodes = nodes
        .into_iter()
        .map(|node| {
            Ok(PackNodeV2 {
                id: local(pack, "note", &node.id),
                title: node.title,
                parent_node_id: None,
                node_type: node.node_type,
                note_type_id: node.note_type_id.map(|id| local(pack, "note-type", &id)),
                note_fields: json!(node.note_fields),
                content_data: node.content_data,
                tags: node.tags,
                weight: node.weight,
                position: match (node.pos_x, node.pos_y, node.pos_z) {
                    (Some(x), Some(y), Some(z)) => Some(PackNodePositionV2 { x, y, z }),
                    _ => None,
                },
                layer_membership: node
                    .layer_ids
                    .into_iter()
                    .map(|id| local(pack, "layer", &id))
                    .collect(),
                sublayer_nodes: vec![],
                metadata: {
                    let mut md = parse(&node.metadata)?;
                    concept_domain::runtime::map_page_references(
                        &mut md,
                        |id| local(pack, "note", id),
                        |id| local(pack, "relation-kind", id),
                    );
                    md
                },
            })
        })
        .collect::<Result<Vec<_>, AppError>>()?;
    let mut stmt=conn.prepare("SELECT p.id,b.mime,b.data FROM pack_assets p JOIN asset_blobs b ON b.hash=p.hash WHERE p.world_id=?1 ORDER BY p.id")?;
    let assets = stmt
        .query_map([pack], |r| {
            Ok(PackAsset {
                id: r.get(0)?,
                mime: r.get(1)?,
                data_base64: base64::engine::general_purpose::STANDARD
                    .encode(r.get::<_, Vec<u8>>(2)?),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut result = DomainPackV2 {
        version: "3".into(),
        world: PackWorldV2 {
            id: world.id,
            name: world.name,
            layout: config["layout"].clone(),
            metadata: config["metadata"].clone(),
        },
        note_types,
        relation_kinds,
        layers,
        connection_layers,
        nodes,
        edges: edges.into_values().collect(),
        subsets,
        relation_groups,
        assets,
    };
    if result
        .edges
        .iter()
        .any(|edge| edge.relation_id == "user-link")
        && !result.relation_kinds.iter().any(|r| r.id == "user-link")
    {
        result.relation_kinds.push(PackRelationKindV2 {
            id: "user-link".into(),
            label: "Related".into(),
            directed: false,
            default_weight: 1.0,
            metadata: json!({}),
        });
    }
    Ok(result)
}

pub fn export_runtime(conn: &Connection, path: &Path) -> Result<(), AppError> {
    let pack = runtime_pack(conn)?;
    let bytes = serde_json::to_vec_pretty(&pack).map_err(|e| AppError::Other(e.to_string()))?;
    concept_pack::writer::atomic_write(path, &bytes).map_err(|e| AppError::Other(e.to_string()))
}

pub fn export_source(conn: &Connection, folder: &Path) -> Result<(), AppError> {
    if folder.exists()
        && std::fs::read_dir(folder)
            .map_err(|e| AppError::Other(e.to_string()))?
            .next()
            .is_some()
    {
        return Err(AppError::Other(
            "Choose an empty folder for the source export".into(),
        ));
    }
    let pack = runtime_pack(conn)?;
    let documents = concept_pack::source_documents::source_documents(&pack)?;
    for (relative, bytes) in documents {
        concept_pack::writer::atomic_write(&folder.join(relative), bytes.as_bytes())
            .map_err(|e| AppError::Other(e.to_string()))?;
    }
    for asset in &pack.assets {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(&asset.data_base64)
            .map_err(|e| AppError::Other(e.to_string()))?;
        if asset.id.is_empty() || asset.id.contains(['/', '\\', ':']) || asset.id == ".." {
            return Err(AppError::Other("Invalid asset filename".into()));
        }
        concept_pack::writer::atomic_write(&folder.join("assets").join(&asset.id), &bytes)
            .map_err(|e| AppError::Other(e.to_string()))?;
    }
    Ok(())
}

#[taurpc::ipc_type]
pub struct CopyNotesInput {
    pub note_id: String,
    pub destination_pack_id: String,
    pub include_descendants: bool,
}
#[taurpc::ipc_type]
pub struct CopyNotesReceipt {
    pub note_count: u32,
    pub omitted_links: u32,
    pub destination_pack_id: String,
}

#[taurpc::ipc_type]
pub struct PackUpdatePreview {
    pub id: String,
    pub pack_id: String,
    pub node_count: u32,
    pub conflicts: Vec<PackUpdateConflict>,
}
#[taurpc::ipc_type]
pub struct PackUpdateConflict {
    pub path: String,
    pub local: String,
    pub incoming: String,
}
#[taurpc::ipc_type]
pub struct ConflictResolution {
    pub path: String,
    pub use_incoming: bool,
}

pub(crate) fn keyed(pack: &DomainPackV2) -> Result<Value, AppError> {
    let mut value = serde_json::to_value(concept_domain::runtime::normalize(pack.clone()))
        .map_err(|e| AppError::Other(e.to_string()))?;
    value["version"] = json!("3");
    for field in [
        "nodes",
        "note_types",
        "layers",
        "connection_layers",
        "relation_kinds",
        "edges",
        "subsets",
        "relation_groups",
        "assets",
    ] {
        let mut map = serde_json::Map::new();
        for mut entity in value[field].as_array().cloned().unwrap_or_default() {
            if field == "nodes" {
                if let Some(metadata) = entity.get_mut("metadata").and_then(Value::as_object_mut) {
                    metadata.remove("source_id");
                }
            }
            let id = entity["id"]
                .as_str()
                .ok_or_else(|| AppError::Other("Missing entity ID".into()))?
                .to_string();
            map.insert(id, entity);
        }
        value[field] = Value::Object(map);
    }
    Ok(value)
}
pub(crate) fn unkey(mut value: Value) -> Result<DomainPackV2, AppError> {
    for field in [
        "nodes",
        "note_types",
        "layers",
        "connection_layers",
        "relation_kinds",
        "edges",
        "subsets",
        "relation_groups",
        "assets",
    ] {
        value[field] = Value::Array(
            value[field]
                .as_object()
                .map(|m| m.values().cloned().collect())
                .unwrap_or_default(),
        );
    }
    serde_json::from_value(value).map_err(|e| AppError::Other(e.to_string()))
}
pub fn remember_baseline(conn: &Connection) -> Result<(), AppError> {
    let pack = runtime_pack(conn)?;
    conn.execute(
        "INSERT OR IGNORE INTO pack_baselines VALUES(?1,?2)",
        params![pack.world.id, keyed(&pack)?.to_string()],
    )?;
    Ok(())
}
pub fn preview_update(conn: &Connection, pack_path: &str) -> Result<PackUpdatePreview, AppError> {
    let local = runtime_pack(conn)?;
    let incoming = concept_pack::validation::parse_runtime(
        &std::fs::read_to_string(pack_path).map_err(|e| AppError::Other(e.to_string()))?,
    )?;
    if incoming.world.id != local.world.id {
        return Err(AppError::Other("Update belongs to another pack".into()));
    }
    let base: String = conn.query_row(
        "SELECT document FROM pack_baselines WHERE pack_id=?1",
        [&local.world.id],
        |r| r.get(0),
    )?;
    let baseline: Value =
        serde_json::from_str(&base).map_err(|e| AppError::Other(e.to_string()))?;
    store_preview(conn, &baseline, incoming, None)
}

pub fn store_preview(
    conn: &Connection,
    baseline: &Value,
    incoming: DomainPackV2,
    files: Option<&crate::source_sync::SourceFiles>,
) -> Result<PackUpdatePreview, AppError> {
    let local = runtime_pack(conn)?;
    if incoming.world.id != local.world.id {
        return Err(AppError::Other("Update belongs to another pack".into()));
    }
    let merged = concept_pack::merge::preview(baseline, &keyed(&local)?, &keyed(&incoming)?);
    let id = uuid::Uuid::new_v4().to_string();
    let revision = workspace::state(conn)?.revision_id;
    let source_files = files
        .map(serde_json::to_string)
        .transpose()
        .map_err(|e| AppError::Other(e.to_string()))?;
    if files.is_some() {
        conn.execute(
            "DELETE FROM pack_update_previews WHERE pack_id=?1 AND origin='source'",
            [&local.world.id],
        )?;
    }
    conn.execute("INSERT INTO pack_update_previews(id,pack_id,expected_revision,candidate,upstream,conflicts,source_files,origin) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",params![id,local.world.id,revision,merged.value.to_string(),serde_json::to_string(&incoming).map_err(|e|AppError::Other(e.to_string()))?,serde_json::to_string(&merged.conflicts).map_err(|e|AppError::Other(e.to_string()))?,source_files,if files.is_some(){"source"}else{"remote"}])?;
    Ok(PackUpdatePreview {
        id,
        pack_id: local.world.id,
        node_count: incoming.nodes.len() as u32,
        conflicts: merged
            .conflicts
            .into_iter()
            .map(|c| PackUpdateConflict {
                path: c.path,
                local: c.local.to_string(),
                incoming: c.incoming.to_string(),
            })
            .collect(),
    })
}

pub fn source_preview(
    conn: &Connection,
    pack: &str,
) -> Result<Option<PackUpdatePreview>, AppError> {
    use rusqlite::OptionalExtension;
    let row:Option<(String,String,String)>=conn.query_row("SELECT id,upstream,conflicts FROM pack_update_previews WHERE pack_id=?1 AND origin='source' ORDER BY rowid DESC LIMIT 1",[pack],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?;
    row.map(|(id, upstream, conflicts)| {
        let incoming: DomainPackV2 =
            serde_json::from_str(&upstream).map_err(|e| AppError::Other(e.to_string()))?;
        let conflicts: Vec<concept_pack::merge::Conflict> =
            serde_json::from_str(&conflicts).map_err(|e| AppError::Other(e.to_string()))?;
        Ok(PackUpdatePreview {
            id,
            pack_id: pack.into(),
            node_count: incoming.nodes.len() as u32,
            conflicts: conflicts
                .into_iter()
                .map(|c| PackUpdateConflict {
                    path: c.path,
                    local: c.local.to_string(),
                    incoming: c.incoming.to_string(),
                })
                .collect(),
        })
    })
    .transpose()
}

pub fn apply_update(
    conn: &Connection,
    preview_id: &str,
    resolutions: Vec<ConflictResolution>,
) -> Result<workspace::WorkspaceState, AppError> {
    let (candidate,upstream,expected_revision,conflicts,source_files):(String,String,String,String,Option<String>)=conn.query_row("SELECT candidate,upstream,expected_revision,conflicts,source_files FROM pack_update_previews WHERE id=?1 AND pack_id=(SELECT value FROM app_state WHERE key='active_world_id')",[preview_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)))?;
    let mut value: Value =
        serde_json::from_str(&candidate).map_err(|e| AppError::Other(e.to_string()))?;
    let conflicts: Vec<concept_pack::merge::Conflict> =
        serde_json::from_str(&conflicts).map_err(|e| AppError::Other(e.to_string()))?;
    if resolutions.len() != conflicts.len() {
        return Err(AppError::Other(
            "Resolve every update conflict before applying".into(),
        ));
    }
    for conflict in conflicts {
        let choices: Vec<_> = resolutions
            .iter()
            .filter(|r| r.path == conflict.path)
            .collect();
        if choices.len() != 1 {
            return Err(AppError::Other(
                "Each conflict needs exactly one choice".into(),
            ));
        }
        let incoming = choices[0].use_incoming;
        let selected = if incoming {
            conflict.incoming
        } else {
            conflict.local
        };
        let missing = if incoming {
            conflict.incoming_missing
        } else {
            conflict.local_missing
        };
        let (parent, key) = conflict
            .path
            .rsplit_once('/')
            .ok_or_else(|| AppError::Other("Invalid conflict path".into()))?;
        let key = key.replace("~1", "/").replace("~0", "~");
        let object = value
            .pointer_mut(parent)
            .and_then(Value::as_object_mut)
            .ok_or_else(|| AppError::Other("Conflict parent no longer exists".into()))?;
        if missing {
            object.remove(&key);
        } else {
            object.insert(key, selected);
        }
    }
    let pack = unkey(value)?;
    let diagnostics = concept_pack::validation::validate_runtime(&pack);
    if diagnostics.has_errors() {
        return Err(AppError::Other(
            "Resolved update has invalid references; review the conflicting choices".into(),
        ));
    }
    let upstream = concept_pack::validation::parse_runtime(&upstream)?;
    let state = workspace::state(conn)?;
    if pack.world.id != state.pack_id || expected_revision != state.revision_id {
        return Err(AppError::Other(
            "Workspace changed; preview the update again".into(),
        ));
    }
    let source_files: Option<crate::source_sync::SourceFiles> = source_files
        .map(|raw| serde_json::from_str(&raw))
        .transpose()
        .map_err(|e| AppError::Other(e.to_string()))?;
    if let Some(files) = &source_files {
        let root = crate::source_sync::root(conn, &state.pack_id)?
            .ok_or_else(|| AppError::Other("Source folder is unavailable".into()))?;
        let current = crate::source_sync::scan(&root, &state.pack_id)?;
        if serde_json::to_value(files).ok() != serde_json::to_value(current).ok() {
            return Err(AppError::Other(
                "Source changed after this preview; refresh before resolving".into(),
            ));
        }
    }
    let tx = conn.unchecked_transaction()?;
    let id = &state.pack_id;
    for table in [
        "layers",
        "note_types",
        "relation_kinds",
        "connection_layers",
    ] {
        tx.execute(
            &format!("UPDATE {table} SET active=0 WHERE world_id=?1"),
            [id],
        )?;
    }
    tx.execute(
        "UPDATE nodes SET deleted_at=strftime('%s','now') WHERE world_id=?1",
        [id],
    )?;
    tx.execute("DELETE FROM relation_group_members WHERE group_id IN(SELECT id FROM relation_groups WHERE world_id=?1)",[id])?;
    tx.execute("DELETE FROM relation_groups WHERE world_id=?1", [id])?;
    tx.execute("DELETE FROM subsets WHERE world_id=?1", [id])?;
    tx.execute("DELETE FROM edges WHERE world_id=?1", [id])?;
    tx.execute(
        "DELETE FROM node_layers WHERE node_id IN(SELECT id FROM nodes WHERE world_id=?1)",
        [id],
    )?;
    tx.execute("DELETE FROM pack_assets WHERE world_id=?1", [id])?;
    crate::domain::apply_snapshot(&tx, pack.clone())?;
    if let Some(files) = &source_files {
        crate::source_sync::bind(&tx, id, files)?;
        tx.execute(
            "DELETE FROM pending_file_writes WHERE pack_id=?1 AND binary=0",
            [id],
        )?;
        tx.execute("INSERT INTO app_state(key,value,updated_at) VALUES(?1,?2,strftime('%s','now')) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![format!("source-baseline:{id}"),keyed(&upstream)?.to_string()])?;
    } else {
        tx.execute("INSERT INTO pack_baselines VALUES(?1,?2) ON CONFLICT(pack_id) DO UPDATE SET document=excluded.document",params![id,keyed(&upstream)?.to_string()])?;
    }
    crate::source_sync::queue_documents(&tx)?;
    concept_storage::history::checkpoint(
        &tx,
        id,
        &uuid::Uuid::new_v4().to_string(),
        "Apply pack update",
    )?;
    tx.execute("DELETE FROM pack_update_previews WHERE id=?1", [preview_id])?;
    tx.commit()?;
    let _ = workspace::flush_files(conn);
    workspace::state(conn)
}

pub fn copy_notes(conn: &Connection, input: CopyNotesInput) -> Result<CopyNotesReceipt, AppError> {
    let source = concept_storage::workspace::active_pack(conn)?
        .ok_or_else(|| AppError::Other("Open a pack".into()))?;
    if source == input.destination_pack_id {
        return Err(AppError::Other("Choose another pack".into()));
    }
    let root = local(&source, "note", &input.note_id);
    let mut pack = runtime_pack(conn)?;
    if !pack.nodes.iter().any(|node| node.id == root) {
        return Err(AppError::NotFound(root));
    }
    let mut included = BTreeSet::from([root]);
    if input.include_descendants {
        loop {
            let before = included.len();
            for subset in &pack.subsets {
                if included.contains(&subset.anchor_note_id) {
                    included.extend(subset.members.clone());
                }
            }
            if before == included.len() {
                break;
            }
        }
    }
    pack.nodes.retain(|node| included.contains(&node.id));
    let omitted_links = pack
        .edges
        .iter()
        .filter(|edge| included.contains(&edge.source_id) != included.contains(&edge.target_id))
        .count() as u32;
    pack.edges
        .retain(|edge| included.contains(&edge.source_id) && included.contains(&edge.target_id));
    // Import an unopened destination without changing the source session.
    let selected = crate::world_registry::select_world(conn, &input.destination_pack_id);
    concept_storage::workspace::select_pack(conn, &source)?;
    selected?;
    let tx = conn.unchecked_transaction()?;
    concept_storage::workspace::select_pack(&tx, &input.destination_pack_id)?;
    let destination = &input.destination_pack_id;
    let new_id = |kind: &str| scoped_id(destination, kind, &uuid::Uuid::new_v4().to_string());
    let node_ids: BTreeMap<_, _> = pack
        .nodes
        .iter()
        .map(|node| (node.id.clone(), new_id("note")))
        .collect();
    let type_ids: BTreeMap<_, _> = pack
        .note_types
        .iter()
        .map(|t| (t.id.clone(), new_id("note-type")))
        .collect();
    for t in &pack.note_types {
        graph::insert_note_type_with_id(
            &tx,
            &type_ids[&t.id],
            graph::NoteTypeInput {
                name: t.name.clone(),
                world_id: Some(destination.clone()),
                base_note_type_id: None,
                fields: t.fields.clone(),
                schema_json: t.schema_json.to_string(),
                layout_json: t.layout_json.to_string(),
                metadata: t.metadata.to_string(),
                is_default: false,
            },
        )?;
    }
    for t in &pack.note_types {
        if let Some(base) = &t.base_note_type_id {
            if let Some(base_id) = type_ids.get(base) {
                tx.execute(
                    "UPDATE note_types SET base_note_type_id=?1 WHERE id=?2",
                    params![base_id, type_ids[&t.id]],
                )?;
            }
        }
    }
    let mut layers = BTreeMap::new();
    for layer in &pack.layers {
        let id = new_id("layer");
        graph::insert_layer_with_id(&tx, &id, &layer.name, layer.display_order)?;
        tx.execute(
            "UPDATE layers SET metadata=?1 WHERE id=?2",
            params![layer.metadata.to_string(), id],
        )?;
        layers.insert(layer.id.clone(), id);
    }
    let mut overlays = BTreeMap::new();
    for layer in &pack.connection_layers {
        let id = new_id("relation-layer");
        graph::insert_connection_layer(
            &tx,
            Some(&id),
            &layer.name,
            layer.display_order,
            Some(&layer.metadata.to_string()),
        )?;
        overlays.insert(layer.id.clone(), id);
    }
    let mut kinds = BTreeMap::new();
    for kind in &pack.relation_kinds {
        let id = new_id("relation-kind");
        tx.execute("INSERT INTO relation_kinds(id,world_id,label,directed,default_weight,metadata,created_at) VALUES(?1,?2,?3,?4,?5,?6,strftime('%s','now'))",params![id,destination,kind.label,kind.directed,kind.default_weight,kind.metadata.to_string()])?;
        kinds.insert(kind.id.clone(), id);
    }
    let mut asset_ids = BTreeMap::new();
    for asset in &pack.assets {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(&asset.data_base64)
            .map_err(|e| AppError::Other(e.to_string()))?;
        let hash = concept_pack::assets::fingerprint(&bytes);
        let (_, extension) = concept_pack::assets::media_type(&bytes)
            .ok_or_else(|| AppError::Other("Unsupported copied media".into()))?;
        let asset_id = format!("{hash}.{extension}");
        asset_ids.insert(asset.id.clone(), asset_id.clone());
        tx.execute(
            "INSERT OR IGNORE INTO asset_blobs VALUES(?1,?2,?3)",
            params![hash, asset.mime, bytes],
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO pack_assets VALUES(?1,?2,?3)",
            params![destination, asset_id, hash],
        )?;
    }
    for node in &pack.nodes {
        let layer = node
            .layer_membership
            .first()
            .and_then(|id| layers.get(id))
            .or_else(|| layers.values().next())
            .ok_or_else(|| AppError::Other("Pack has no layer".into()))?;
        graph::insert_node_with_id(
            &tx,
            &node_ids[&node.id],
            graph::CreateNodeInput {
                title: node.title.clone(),
                layer_id: layer.clone(),
                parent_node_id: None,
                node_type: node.node_type.clone(),
                note_type_id: node
                    .note_type_id
                    .as_ref()
                    .and_then(|id| type_ids.get(id).cloned()),
                note_fields: Some(
                    serde_json::from_value(node.note_fields.clone())
                        .map_err(|e| AppError::Other(e.to_string()))?,
                ),
                content_data: node.content_data.clone(),
                tags: node.tags.clone(),
                weight: node.weight,
            },
        )?;
        let mut metadata = node.metadata.clone();
        if let Some(pages) = metadata.get_mut("pages").and_then(Value::as_array_mut) {
            for page in pages {
                if let Some(blocks) = page.get_mut("blocks").and_then(Value::as_array_mut) {
                    for block in blocks {
                        if let Some(id) = block.get("asset_id").and_then(Value::as_str) {
                            if let Some(mapped) = asset_ids.get(id) {
                                block["asset_id"] = json!(mapped);
                            }
                        }
                    }
                }
            }
        }
        metadata["source_id"] = json!(local(destination, "note", &node_ids[&node.id]));
        if let Some(pages) = metadata.get_mut("pages").and_then(Value::as_array_mut) {
            for page in pages {
                if let Some(blocks) = page.get_mut("blocks").and_then(Value::as_array_mut) {
                    blocks.retain_mut(|block| {
                        if block["kind"] == "noteLink" {
                            let old = block["note_id"].as_str().unwrap_or_default();
                            let original = local(&source, "note", old);
                            if let Some(id) = node_ids.get(&original) {
                                block["note_id"] = json!(id);
                                true
                            } else {
                                false
                            }
                        } else if block["kind"] == "relations" {
                            if let Some(ids) = block["kind_ids"].as_array_mut() {
                                for id in ids {
                                    let old = local(
                                        &source,
                                        "relation-kind",
                                        id.as_str().unwrap_or_default(),
                                    );
                                    if let Some(mapped) = kinds.get(&old) {
                                        *id = json!(mapped);
                                    }
                                }
                            }
                            true
                        } else {
                            true
                        }
                    });
                }
            }
        }
        tx.execute(
            "UPDATE nodes SET metadata=?1 WHERE id=?2",
            params![metadata.to_string(), node_ids[&node.id]],
        )?;
        for membership in &node.layer_membership {
            if let Some(layer) = layers.get(membership) {
                tx.execute(
                    "INSERT OR IGNORE INTO node_layers VALUES(?1,?2,strftime('%s','now'))",
                    params![node_ids[&node.id], layer],
                )?;
            }
        }
    }
    for subset in &pack.subsets {
        if let Some(anchor) = node_ids.get(&subset.anchor_note_id) {
            let id = new_id("subset");
            tx.execute(
                "INSERT INTO subsets VALUES(?1,?2,?3,'Copied system')",
                params![id, destination, anchor],
            )?;
            for (order, member) in subset.members.iter().enumerate() {
                if let Some(node) = node_ids.get(member) {
                    tx.execute(
                        "INSERT INTO subset_members VALUES(?1,?2,?3)",
                        params![id, node, order as i32],
                    )?;
                }
            }
        }
    }
    let mut edge_ids = BTreeMap::new();
    for edge in &pack.edges {
        let id = new_id("relation");
        graph::insert_edge_with_id(
            &tx,
            &id,
            &node_ids[&edge.source_id],
            &node_ids[&edge.target_id],
            edge.edge_type.as_deref().unwrap_or("Related"),
            kinds.get(&edge.relation_id).map(String::as_str),
            None,
        )?;
        tx.execute(
            "UPDATE edges SET metadata=?1,weight=?2 WHERE id=?3",
            params![edge.metadata.to_string(), edge.weight.unwrap_or(1.0), id],
        )?;
        tx.execute("DELETE FROM edge_connection_layers WHERE edge_id=?1", [&id])?;
        for layer in &edge.connection_layer_membership {
            if let Some(layer) = overlays.get(layer) {
                tx.execute(
                    "INSERT INTO edge_connection_layers VALUES(?1,?2,strftime('%s','now'))",
                    params![id, layer],
                )?;
            }
        }
        edge_ids.insert(edge.id.clone(), id);
    }
    for group in &pack.relation_groups {
        let id = new_id("relation-group");
        tx.execute(
            "INSERT INTO relation_groups VALUES(?1,?2,?3)",
            params![id, destination, group.name],
        )?;
        for (order, edge) in group.relations.iter().enumerate() {
            if let Some(edge) = edge_ids.get(edge) {
                tx.execute(
                    "INSERT INTO relation_group_members VALUES(?1,?2,?3)",
                    params![id, edge, order as i32],
                )?;
            }
        }
    }
    crate::source_sync::queue_documents(&tx)?;
    concept_storage::history::checkpoint(
        &tx,
        destination,
        &uuid::Uuid::new_v4().to_string(),
        "Copy notes from another pack",
    )?;
    concept_storage::workspace::select_pack(&tx, &source)?;
    tx.commit()?;
    workspace::state(conn)?;
    Ok(CopyNotesReceipt {
        note_count: node_ids.len() as u32,
        omitted_links,
        destination_pack_id: destination.clone(),
    })
}
