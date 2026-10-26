/// Domain pack loader (v2 only).
///
/// A domain pack is a JSON file that defines a domain-agnostic world with
/// configurable layers, nodes, relations, and edges.
use rusqlite::{params, Connection};
use serde_json::Value;

use crate::error::AppError;
use crate::graph::{
    insert_edge_with_id, insert_layer_with_id, insert_node_with_id, insert_note_type_with_id,
    CreateNodeInput, NoteTypeInput,
};
use concept_domain::scoped_id;

fn now_ts() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or_else(|_| "0".to_string())
}

pub use concept_domain::runtime::*;

#[derive(Clone)]
struct FlatPackNodeV2 {
    id: String,
    title: String,
    parent_node_id: Option<String>,
    node_type: String,
    note_type_id: Option<String>,
    note_fields: Value,
    content_data: Option<String>,
    tags: Vec<String>,
    weight: f64,
    position: Option<PackNodePositionV2>,
    layer_membership: Vec<String>,
    metadata: Value,
}

fn flatten_pack_nodes(
    nodes: &[PackNodeV2],
    inherited_parent_id: Option<&str>,
    out: &mut Vec<FlatPackNodeV2>,
) {
    for node in nodes {
        let parent_node_id = node
            .parent_node_id
            .clone()
            .or_else(|| inherited_parent_id.map(str::to_string));

        out.push(FlatPackNodeV2 {
            id: node.id.clone(),
            title: node.title.clone(),
            parent_node_id: parent_node_id.clone(),
            node_type: node.node_type.clone(),
            note_type_id: node.note_type_id.clone(),
            note_fields: node.note_fields.clone(),
            content_data: node.content_data.clone(),
            tags: node.tags.clone(),
            weight: node.weight,
            position: node.position.clone(),
            layer_membership: node.layer_membership.clone(),
            metadata: node.metadata.clone(),
        });

        flatten_pack_nodes(&node.sublayer_nodes, Some(&node.id), out);
    }
}

fn json_text(v: &Value) -> String {
    if v.is_null() {
        "{}".to_string()
    } else {
        serde_json::to_string(v).unwrap_or_else(|_| "{}".to_string())
    }
}

fn ensure_world(
    conn: &Connection,
    world_id: &str,
    name: &str,
    config_json: &str,
) -> Result<(), AppError> {
    let created_at = now_ts();
    conn.execute(
        "INSERT INTO worlds (id, name, config_json, created_at) VALUES (?1, ?2, ?3, ?4) ON CONFLICT(id) DO UPDATE SET name=excluded.name,config_json=excluded.config_json",
        params![world_id, name, config_json, created_at],
    )?;
    Ok(())
}

fn ensure_relation_kind(
    conn: &Connection,
    id: &str,
    world_id: &str,
    label: &str,
    directed: bool,
    default_weight: f64,
    metadata: &str,
) -> Result<(), AppError> {
    let created_at = now_ts();
    conn.execute(
        "INSERT OR IGNORE INTO relation_kinds
             (id, world_id, label, directed, default_weight, metadata, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) ON CONFLICT(id) DO UPDATE SET label=excluded.label,directed=excluded.directed,default_weight=excluded.default_weight,metadata=excluded.metadata,active=1",
        params![
            id,
            world_id,
            label,
            if directed { 1 } else { 0 },
            default_weight,
            metadata,
            created_at
        ],
    )?;
    Ok(())
}

fn seed_v2(conn: &Connection, pack: DomainPackV2, replace: bool) -> Result<(), AppError> {
    let pack = concept_domain::runtime::normalize(pack);
    if pack.layers.is_empty() {
        return Err(AppError::Other("Domain pack has no layers".into()));
    }
    if pack.connection_layers.is_empty() {
        return Err(AppError::Other(
            "Domain pack has no connection_layers".into(),
        ));
    }

    let world_exists: i64 = conn.query_row(
        "SELECT COUNT(*) FROM worlds WHERE id = ?1",
        [&pack.world.id],
        |row| row.get(0),
    )?;
    if world_exists > 0 && !replace {
        return Ok(());
    }

    let world_config_json = serde_json::to_string(&serde_json::json!({
        "layout": pack.world.layout.clone(),
        "metadata": pack.world.metadata.clone(),
    }))
    .unwrap_or_else(|_| "{}".to_string());
    ensure_world(conn, &pack.world.id, &pack.world.name, &world_config_json)?;

    let mut note_type_id_map = std::collections::BTreeMap::<String, String>::new();
    for note_type in &pack.note_types {
        let inserted = insert_note_type_with_id(
            conn,
            &scoped_id(&pack.world.id, "note-type", &note_type.id),
            NoteTypeInput {
                name: note_type.name.clone(),
                world_id: Some(pack.world.id.clone()),
                base_note_type_id: None,
                fields: note_type.fields.clone(),
                schema_json: json_text(&note_type.schema_json),
                layout_json: json_text(&note_type.layout_json),
                metadata: json_text(&note_type.metadata),
                is_default: note_type.is_default,
            },
        )?;
        note_type_id_map.insert(note_type.id.clone(), inserted.id);
    }

    for note_type in &pack.note_types {
        if let Some(base) = &note_type.base_note_type_id {
            let mapped = note_type_id_map
                .get(base)
                .ok_or_else(|| AppError::Other(format!("Missing base note type: {base}")))?;
            conn.execute(
                "UPDATE note_types SET base_note_type_id=?1 WHERE id=?2",
                params![mapped, note_type_id_map[&note_type.id]],
            )?;
        }
    }
    for asset in &pack.assets {
        use base64::Engine;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(&asset.data_base64)
            .map_err(|e| AppError::Other(e.to_string()))?;
        let hash = concept_pack::assets::fingerprint(&bytes);
        conn.execute(
            "INSERT OR IGNORE INTO asset_blobs VALUES(?1,?2,?3)",
            params![hash, asset.mime, bytes],
        )?;
        conn.execute("INSERT INTO pack_assets VALUES(?1,?2,?3) ON CONFLICT(world_id,id) DO UPDATE SET hash=excluded.hash",params![pack.world.id,asset.id,hash])?;
    }
    for relation in &pack.relation_kinds {
        ensure_relation_kind(
            conn,
            &scoped_id(&pack.world.id, "relation-kind", &relation.id),
            &pack.world.id,
            &relation.label,
            relation.directed,
            relation.default_weight,
            &json_text(&relation.metadata),
        )?;
    }

    let relation_label_by_id: std::collections::BTreeMap<String, String> = pack
        .relation_kinds
        .iter()
        .map(|r| (r.id.clone(), r.label.clone()))
        .collect();
    let relation_default_weight: std::collections::BTreeMap<String, f64> = pack
        .relation_kinds
        .iter()
        .map(|r| (r.id.clone(), r.default_weight))
        .collect();

    let mut layer_id_map = std::collections::BTreeMap::<String, String>::new();
    for layer in &pack.layers {
        let inserted = insert_layer_with_id(
            conn,
            &scoped_id(&pack.world.id, "layer", &layer.id),
            &layer.name,
            layer.display_order,
        )?;
        let filter = serde_json::json!({
            "node_filter": layer.node_filter.clone(),
            "edge_filter": layer.edge_filter.clone(),
        });
        conn.execute(
            "UPDATE layers SET filter_json = ?1, metadata = ?2 WHERE id = ?3",
            params![json_text(&filter), json_text(&layer.metadata), inserted.id],
        )?;
        layer_id_map.insert(layer.id.clone(), inserted.id);
    }

    let mut connection_layer_id_map = std::collections::BTreeMap::<String, String>::new();
    for connection_layer in &pack.connection_layers {
        let id = scoped_id(&pack.world.id, "relation-layer", &connection_layer.id);
        conn.execute(
            "INSERT INTO connection_layers (id, name, display_order, metadata, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT(id) DO UPDATE SET name=excluded.name,display_order=excluded.display_order,metadata=excluded.metadata,active=1",
            params![
                id,
                connection_layer.name,
                connection_layer.display_order,
                json_text(&connection_layer.metadata),
                now_ts(),
            ],
        )?;
        connection_layer_id_map.insert(connection_layer.id.clone(), id);
    }

    let fallback_layer_id = layer_id_map
        .values()
        .next()
        .ok_or_else(|| AppError::Other("No layers available for node placement".into()))?
        .clone();

    let mut flat_nodes = Vec::new();
    flatten_pack_nodes(&pack.nodes, None, &mut flat_nodes);

    let mut node_id_map = std::collections::BTreeMap::<String, String>::new();
    for node in &flat_nodes {
        let primary_layer_cfg = node.layer_membership.first().cloned();
        let primary_layer = primary_layer_cfg
            .as_ref()
            .and_then(|cfg| layer_id_map.get(cfg))
            .cloned()
            .unwrap_or_else(|| fallback_layer_id.clone());

        let inserted = insert_node_with_id(
            conn,
            &scoped_id(&pack.world.id, "note", &node.id),
            CreateNodeInput {
                title: node.title.clone(),
                layer_id: primary_layer.clone(),
                parent_node_id: None,
                node_type: node.node_type.clone(),
                note_type_id: node
                    .note_type_id
                    .as_ref()
                    .and_then(|id| note_type_id_map.get(id).cloned())
                    .or_else(|| node.note_type_id.clone()),
                note_fields: serde_json::from_value(node.note_fields.clone()).ok(),
                content_data: node.content_data.clone(),
                tags: node.tags.clone(),
                weight: node.weight,
            },
        )?;

        if let Some(pos) = &node.position {
            conn.execute(
                "UPDATE nodes SET pos_x = ?1, pos_y = ?2, pos_z = ?3 WHERE id = ?4",
                params![pos.x, pos.y, pos.z, inserted.id],
            )?;
        }
        conn.execute(
            "UPDATE nodes SET metadata = ?1 WHERE id = ?2",
            params![
                json_text(&{
                    let mut md = node.metadata.as_object().cloned().unwrap_or_default();
                    md.insert("source_id".into(), Value::String(node.id.clone()));
                    let mut value = Value::Object(md);
                    concept_domain::runtime::map_page_references(
                        &mut value,
                        |id| {
                            scoped_id(
                                &pack.world.id,
                                "note",
                                &concept_domain::local_id(&pack.world.id, "note", id),
                            )
                        },
                        |id| {
                            scoped_id(
                                &pack.world.id,
                                "relation-kind",
                                &concept_domain::local_id(&pack.world.id, "relation-kind", id),
                            )
                        },
                    );
                    value
                }),
                inserted.id
            ],
        )?;

        if node.layer_membership.is_empty() {
            conn.execute(
                "INSERT OR IGNORE INTO node_layers (node_id, layer_id, created_at) VALUES (?1, ?2, ?3)",
                params![inserted.id, primary_layer, now_ts()],
            )?;
        } else {
            for layer_cfg_id in &node.layer_membership {
                let layer_db_id = layer_id_map.get(layer_cfg_id).ok_or_else(|| {
                    AppError::Other(format!(
                        "Node '{}' references missing layer '{}'",
                        node.title, layer_cfg_id
                    ))
                })?;
                conn.execute(
                    "INSERT OR IGNORE INTO node_layers (node_id, layer_id, created_at) VALUES (?1, ?2, ?3)",
                    params![inserted.id, layer_db_id, now_ts()],
                )?;
            }
        }

        node_id_map.insert(node.id.clone(), inserted.id);
    }

    for node in &flat_nodes {
        if let Some(parent_cfg_id) = &node.parent_node_id {
            let node_db_id = node_id_map.get(&node.id).ok_or_else(|| {
                AppError::Other(format!("Flattened node '{}' missing db id", node.id))
            })?;
            let parent_db_id = node_id_map.get(parent_cfg_id).ok_or_else(|| {
                AppError::Other(format!(
                    "Node '{}' references missing parent node '{}'",
                    node.id, parent_cfg_id
                ))
            })?;
            conn.execute(
                "UPDATE nodes SET parent_node_id = ?1 WHERE id = ?2",
                params![parent_db_id, node_db_id],
            )?;
        }
    }

    for node in &flat_nodes {
        if let Some(parent) = &node.parent_node_id {
            let parent_id = &node_id_map[parent];
            let subset_id = scoped_id(&pack.world.id, "subset", parent);
            conn.execute("INSERT OR IGNORE INTO subsets(id,world_id,anchor_node_id,name) VALUES(?1,?2,?3,?4)", params![subset_id,pack.world.id,parent_id,parent])?;
            conn.execute("INSERT OR IGNORE INTO subset_members(subset_id,node_id,display_order) VALUES(?1,?2,?3)", params![subset_id,node_id_map[&node.id],0])?;
        }
    }
    for subset in &pack.subsets {
        let id = scoped_id(&pack.world.id, "subset", &subset.id);
        let anchor = node_id_map
            .get(&subset.anchor_note_id)
            .ok_or_else(|| AppError::Other("Subset anchor is missing".into()))?;
        conn.execute(
            "INSERT INTO subsets(id,world_id,anchor_node_id,name) VALUES(?1,?2,?3,?4)",
            params![id, pack.world.id, anchor, subset.id],
        )?;
        for (order, member) in subset.members.iter().enumerate() {
            let node = node_id_map
                .get(member)
                .ok_or_else(|| AppError::Other("Subset member is missing".into()))?;
            conn.execute(
                "INSERT INTO subset_members VALUES(?1,?2,?3)",
                params![id, node, order as i32],
            )?;
        }
    }
    for edge in &pack.edges {
        if !relation_label_by_id.contains_key(&edge.relation_id) {
            return Err(AppError::Other(format!(
                "Edge '{}' references unknown relation '{}'",
                edge.id, edge.relation_id
            )));
        }

        let source_id = node_id_map.get(&edge.source_id).ok_or_else(|| {
            AppError::Other(format!(
                "Edge '{}' references missing source node '{}'",
                edge.id, edge.source_id
            ))
        })?;
        let target_id = node_id_map.get(&edge.target_id).ok_or_else(|| {
            AppError::Other(format!(
                "Edge '{}' references missing target node '{}'",
                edge.id, edge.target_id
            ))
        })?;

        let edge_type = edge
            .edge_type
            .clone()
            .or_else(|| relation_label_by_id.get(&edge.relation_id).cloned())
            .unwrap_or_else(|| edge.relation_id.clone());

        let inserted = insert_edge_with_id(
            conn,
            &scoped_id(&pack.world.id, "relation", &edge.id),
            source_id,
            target_id,
            &edge_type,
            Some(&scoped_id(
                &pack.world.id,
                "relation-kind",
                &edge.relation_id,
            )),
            None,
        )?;

        let final_weight = edge
            .weight
            .or_else(|| relation_default_weight.get(&edge.relation_id).copied())
            .unwrap_or(1.0);

        conn.execute(
            "UPDATE edges SET weight = ?1 WHERE id = ?2",
            params![final_weight, inserted.id],
        )?;
        conn.execute(
            "UPDATE edges SET edge_type = ?1 WHERE id = ?2",
            params![edge_type, inserted.id],
        )?;

        if edge.connection_layer_membership.is_empty() {
            let first_connection_layer =
                connection_layer_id_map.values().next().ok_or_else(|| {
                    AppError::Other("No connection layers available for edge membership".into())
                })?;
            conn.execute(
                "INSERT OR IGNORE INTO edge_connection_layers (edge_id, connection_layer_id, created_at)
                 VALUES (?1, ?2, ?3)",
                params![inserted.id, first_connection_layer, now_ts()],
            )?;
        } else {
            // `insert_edge_with_relation` assigns the default first connection layer.
            // For domain-pack edges with explicit memberships, that default must be
            // replaced; otherwise edges leak into layer 1 and filtering appears broken.
            conn.execute(
                "DELETE FROM edge_connection_layers WHERE edge_id = ?1",
                [&inserted.id],
            )?;
            for connection_layer_cfg_id in &edge.connection_layer_membership {
                let connection_layer_db_id = connection_layer_id_map
                    .get(connection_layer_cfg_id)
                    .ok_or_else(|| {
                    AppError::Other(format!(
                        "Edge '{}' references missing connection layer '{}'",
                        edge.id, connection_layer_cfg_id
                    ))
                })?;
                conn.execute(
                    "INSERT OR IGNORE INTO edge_connection_layers (edge_id, connection_layer_id, created_at)
                     VALUES (?1, ?2, ?3)",
                    params![inserted.id, connection_layer_db_id, now_ts()],
                )?;
            }
        }

        conn.execute(
            "UPDATE edges SET metadata=?1 WHERE id=?2",
            params![json_text(&edge.metadata), inserted.id],
        )?;
    }

    for group in &pack.relation_groups {
        let id = scoped_id(&pack.world.id, "relation-group", &group.id);
        conn.execute(
            "INSERT INTO relation_groups VALUES(?1,?2,?3)",
            params![id, pack.world.id, group.name],
        )?;
        for (order, relation) in group.relations.iter().enumerate() {
            conn.execute(
                "INSERT INTO relation_group_members VALUES(?1,?2,?3)",
                params![
                    id,
                    scoped_id(&pack.world.id, "relation", relation),
                    order as i32
                ],
            )?;
        }
    }

    Ok(())
}

/// Parse `json` as a v2 domain pack and write it into `conn`.
///
/// Idempotent by `world.id`.
pub fn seed_pack(conn: &Connection, json: &str) -> Result<(), AppError> {
    let raw: Value = serde_json::from_str(json)
        .map_err(|e| AppError::Other(format!("Invalid domain pack JSON: {e}")))?;

    let version = raw
        .get("version")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::Other("Domain pack is missing required field 'version'".into()))?;

    if !matches!(version, "2" | "3") {
        return Err(AppError::Other(format!(
            "Unsupported domain pack version '{}'. Versions '2' and '3' are supported.",
            version
        )));
    }

    let pack: DomainPackV2 = serde_json::from_value(raw)
        .map_err(|e| AppError::Other(format!("Invalid v2 domain pack: {e}")))?;
    if !matches!(pack.version.as_str(), "2" | "3") {
        return Err(AppError::Other(format!(
            "Unsupported pack version '{}'. Versions '2' and '3' are supported.",
            pack.version
        )));
    }

    seed_v2(conn, pack, false)
}

pub fn apply_snapshot(conn: &Connection, pack: DomainPackV2) -> Result<(), AppError> {
    seed_v2(conn, pack, true)
}
