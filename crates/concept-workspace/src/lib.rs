pub mod models;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use concept_domain::{
    compute_node_hierarchy, local_id, parse_edge_rationale, parse_perspective_description,
    parse_perspective_layout_mode, resolve_perspective_style, scoped_id, validate_subsets, NoteId,
    NotePage, PackId, PerspectiveLayoutMode, Subset, SubsetId, SubsetMember,
};
use concept_storage::{history, schema, workspace as storage};
use models::*;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum WorkspaceError {
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("Not found: {0}")]
    NotFound(String),
    #[error("Validation error: {0}")]
    Validation(String),
    #[error("Revision conflict (current revision: {0})")]
    Conflict(String),
    #[error("IO error: {0}")]
    Io(String),
}

pub struct Workspace {
    conn: Connection,
}

fn now_ts() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or_else(|_| "0".to_string())
}

fn init_connection(conn: &Connection) -> Result<(), WorkspaceError> {
    schema::init_schema(conn)?;
    storage::migrate(conn)?;
    storage::migrate_active_entities(conn)?;
    storage::migrate_documents(conn)?;
    storage::migrate_source_journal(conn)?;
    Ok(())
}

impl Workspace {
    /// Open or initialize a persistent workspace directory containing `graph.db`.
    pub fn open(data_dir: &Path) -> Result<Self, WorkspaceError> {
        std::fs::create_dir_all(data_dir).map_err(|e| WorkspaceError::Io(e.to_string()))?;
        let conn = Connection::open(data_dir.join("graph.db"))?;
        init_connection(&conn)?;
        Ok(Self { conn })
    }

    /// Open an isolated in-memory workspace (used for unit and MCP tests).
    pub fn open_in_memory() -> Result<Self, WorkspaceError> {
        let conn = Connection::open_in_memory()?;
        init_connection(&conn)?;
        Ok(Self { conn })
    }

    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    /// Ensure an active pack exists, creating a starter pack if the DB is empty.
    pub fn ensure_default_pack(&self) -> Result<String, WorkspaceError> {
        if let Some(pack_id) = storage::active_pack(&self.conn)? {
            let exists: bool = self.conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM worlds WHERE id=?1)",
                [&pack_id],
                |r| r.get(0),
            )?;
            if exists {
                return Ok(pack_id);
            }
        }
        if let Some(existing) = self
            .conn
            .query_row("SELECT id FROM worlds ORDER BY created_at LIMIT 1", [], |r| {
                r.get::<_, String>(0)
            })
            .optional()?
        {
            storage::select_pack(&self.conn, &existing)?;
            return Ok(existing);
        }
        self.create_pack(
            Some("starter-example"),
            "Knowledge Space",
            Some("A structured space organized by levels and perspectives."),
            true,
        )
    }

    pub fn create_pack(
        &self,
        id: Option<&str>,
        name: &str,
        description: Option<&str>,
        starter: bool,
    ) -> Result<String, WorkspaceError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(WorkspaceError::Validation("Pack name cannot be empty".into()));
        }
        let pack_id = id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| {
                let slug: String = trimmed
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
                    .collect();
                let slug = slug.trim_matches('-').to_string();
                if slug.is_empty() {
                    Uuid::new_v4().to_string()
                } else {
                    slug
                }
            });

        let exists: bool = self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM worlds WHERE id=?1)",
            [&pack_id],
            |r| r.get(0),
        )?;
        if exists {
            return Err(WorkspaceError::Validation(format!(
                "Pack '{pack_id}' already exists"
            )));
        }

        let ts = now_ts();
        let tx = self.conn.unchecked_transaction()?;
        let config = json!({
            "layout": { "mode": "solar" },
            "metadata": { "description": description.unwrap_or("") }
        });
        tx.execute(
            "INSERT INTO worlds(id, name, config_json, created_at) VALUES(?1, ?2, ?3, ?4)",
            params![pack_id, trimmed, config.to_string(), ts],
        )?;
        storage::select_pack(&tx, &pack_id)?;
        let layer_id = scoped_id(&pack_id, "layer", "main");
        tx.execute(
            "INSERT INTO layers(id, name, display_order, filter_json, metadata, created_at, world_id, active) VALUES(?1, 'Main', 0, '{}', '{}', ?2, ?3, 1)",
            params![layer_id, ts, pack_id],
        )?;
        let rel_kind_id = scoped_id(&pack_id, "relation-kind", "related");
        tx.execute(
            "INSERT INTO relation_kinds(id, world_id, label, directed, default_weight, metadata, created_at, active) VALUES(?1, ?2, 'Related', 0, 1.0, '{}', ?3, 1)",
            params![rel_kind_id, pack_id, ts],
        )?;

        if starter {
            let p_links = scoped_id(&pack_id, "relation-layer", "links");
            let p_causal = scoped_id(&pack_id, "relation-layer", "causal");
            tx.execute(
                "INSERT INTO connection_layers(id, name, display_order, metadata, created_at, world_id, active) VALUES(?1, 'Concept Connections', 0, ?2, ?3, ?4, 1)",
                params![
                    p_links,
                    json!({
                        "description": "Shared ideas and structural parallels across levels.",
                        "layout_mode": "cluster",
                        "edge_style": { "color": "#5DE8F5", "shape": "arc", "width": 2.2, "arc_height": 1.05 }
                    }).to_string(),
                    ts,
                    pack_id
                ],
            )?;
            tx.execute(
                "INSERT INTO connection_layers(id, name, display_order, metadata, created_at, world_id, active) VALUES(?1, 'Causal & Progression', 1, ?2, ?3, ?4, 1)",
                params![
                    p_causal,
                    json!({
                        "description": "How foundations enable or lead into deeper concepts.",
                        "layout_mode": "flow",
                        "edge_style": { "color": "#E879F9", "shape": "arc", "width": 2.4, "arc_height": 1.9, "dash_size": 0.45, "gap_size": 0.18 }
                    }).to_string(),
                    ts,
                    pack_id
                ],
            )?;
        }

        history::checkpoint(
            &tx,
            &pack_id,
            &Uuid::new_v4().to_string(),
            "Create pack",
        )?;
        tx.commit()?;
        Ok(pack_id)
    }

    pub fn list_packs(&self) -> Result<Vec<PackSummary>, WorkspaceError> {
        let active = storage::active_pack(&self.conn)?;
        let mut stmt = self.conn.prepare(
            "SELECT w.id, w.name, (SELECT COUNT(*) FROM nodes n WHERE n.world_id=w.id AND n.deleted_at IS NULL)
             FROM worlds w ORDER BY w.name ASC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                let id: String = r.get(0)?;
                let name: String = r.get(1)?;
                let note_count: i64 = r.get(2)?;
                Ok(PackSummary {
                    is_active: active.as_deref() == Some(id.as_str()),
                    id,
                    name,
                    note_count: usize::try_from(note_count).unwrap_or(0),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn select_pack(&self, pack_id: &str) -> Result<WorkspaceStatus, WorkspaceError> {
        let exists: bool = self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM worlds WHERE id=?1)",
            [pack_id],
            |r| r.get(0),
        )?;
        if !exists {
            return Err(WorkspaceError::NotFound(format!("Pack '{pack_id}' not found")));
        }
        storage::select_pack(&self.conn, pack_id)?;
        self.status()
    }

    fn active_pack_id(&self) -> Result<String, WorkspaceError> {
        storage::active_pack(&self.conn)?
            .ok_or_else(|| WorkspaceError::NotFound("No active pack selected".into()))
    }

    fn resolve_note_id(&self, pack_id: &str, id_or_local: &str) -> Result<String, WorkspaceError> {
        let direct: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM nodes WHERE world_id=?1 AND id=?2 AND deleted_at IS NULL",
                params![pack_id, id_or_local],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(id) = direct {
            return Ok(id);
        }
        let scoped = scoped_id(pack_id, "note", id_or_local);
        let by_scoped: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM nodes WHERE world_id=?1 AND id=?2 AND deleted_at IS NULL",
                params![pack_id, scoped],
                |r| r.get(0),
            )
            .optional()?;
        by_scoped.ok_or_else(|| WorkspaceError::NotFound(format!("Note '{id_or_local}' not found")))
    }

    fn resolve_perspective_id(&self, pack_id: &str, id_or_local: &str) -> Result<String, WorkspaceError> {
        let direct: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM connection_layers WHERE world_id=?1 AND id=?2 AND active=1",
                params![pack_id, id_or_local],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(id) = direct {
            return Ok(id);
        }
        let scoped = scoped_id(pack_id, "relation-layer", id_or_local);
        let by_scoped: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM connection_layers WHERE world_id=?1 AND id=?2 AND active=1",
                params![pack_id, scoped],
                |r| r.get(0),
            )
            .optional()?;
        by_scoped.ok_or_else(|| {
            WorkspaceError::NotFound(format!("Perspective '{id_or_local}' not found"))
        })
    }

    fn all_parents_map(&self, pack_id: &str) -> Result<(Vec<String>, BTreeMap<String, Vec<String>>), WorkspaceError> {
        let mut stmt = self.conn.prepare(
            "SELECT id FROM nodes WHERE world_id=?1 AND deleted_at IS NULL ORDER BY created_at, id",
        )?;
        let node_ids = stmt
            .query_map([pack_id], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;

        let mut parents_by_node: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut p_stmt = self.conn.prepare(
            "SELECT m.node_id, s.anchor_node_id
             FROM subset_members m
             JOIN subsets s ON s.id = m.subset_id
             JOIN nodes p ON p.id = s.anchor_node_id AND p.deleted_at IS NULL
             JOIN nodes c ON c.id = m.node_id AND c.deleted_at IS NULL
             WHERE s.world_id = ?1
             ORDER BY m.display_order ASC, s.id ASC",
        )?;
        for row in p_stmt.query_map([pack_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (child, parent) = row?;
            parents_by_node.entry(child).or_default().push(parent);
        }
        Ok((node_ids, parents_by_node))
    }

    pub fn status(&self) -> Result<WorkspaceStatus, WorkspaceError> {
        let pack_id = self.active_pack_id()?;
        let pack_name: String = self.conn.query_row(
            "SELECT name FROM worlds WHERE id=?1",
            [&pack_id],
            |r| r.get(0),
        )?;
        let revision_id = history::head(&self.conn, &pack_id)?;
        let (node_ids, parents_by_node) = self.all_parents_map(&pack_id)?;
        let (children_by_node, depths) = compute_node_hierarchy(&node_ids, &parents_by_node);
        let max_depth = depths.values().copied().max().unwrap_or(0);
        let edge_count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM edges WHERE world_id=?1
             AND EXISTS(SELECT 1 FROM nodes s WHERE s.id=source_id AND s.deleted_at IS NULL)
             AND EXISTS(SELECT 1 FROM nodes t WHERE t.id=target_id AND t.deleted_at IS NULL)",
            [&pack_id],
            |r| r.get(0),
        )?;
        let perspectives = self.list_perspectives()?;

        let mut title_stmt = self.conn.prepare(
            "SELECT id, title FROM nodes WHERE world_id=?1 AND deleted_at IS NULL",
        )?;
        let titles: BTreeMap<String, String> = title_stmt
            .query_map([&pack_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .collect::<Result<BTreeMap<_, _>, _>>()?;

        let roots = node_ids
            .iter()
            .filter(|id| depths.get(*id).copied().unwrap_or(0) == 0)
            .map(|id| LevelSummary {
                id: id.clone(),
                title: titles.get(id).cloned().unwrap_or_default(),
                depth: 0,
                child_count: children_by_node.get(id).map(Vec::len).unwrap_or(0),
            })
            .collect();

        Ok(WorkspaceStatus {
            pack_id,
            pack_name,
            revision_id,
            note_count: node_ids.len(),
            edge_count: usize::try_from(edge_count).unwrap_or(0),
            perspective_count: perspectives.len(),
            max_depth,
            roots,
            perspectives,
        })
    }

    pub fn list_perspectives(&self) -> Result<Vec<PerspectiveInfo>, WorkspaceError> {
        let pack_id = self.active_pack_id()?;
        let mut stmt = self.conn.prepare(
            "SELECT cl.id, cl.name, cl.display_order, cl.metadata,
                    (SELECT COUNT(*) FROM edge_connection_layers ecl
                     JOIN edges e ON e.id = ecl.edge_id
                     WHERE ecl.connection_layer_id = cl.id AND e.world_id = ?1)
             FROM connection_layers cl
             WHERE cl.active = 1 AND cl.world_id = ?1
             ORDER BY cl.display_order ASC, cl.name ASC",
        )?;
        let rows = stmt
            .query_map([&pack_id], |r| {
                let id: String = r.get(0)?;
                let name: String = r.get(1)?;
                let display_order: i32 = r.get(2)?;
                let metadata: String = r.get(3)?;
                let edge_count: i64 = r.get(4)?;
                Ok(PerspectiveInfo {
                    description: parse_perspective_description(&metadata),
                    layout_mode: parse_perspective_layout_mode(&metadata),
                    style: resolve_perspective_style(&id, &metadata, "Semantic", "{}"),
                    id,
                    name,
                    display_order,
                    edge_count: usize::try_from(edge_count).unwrap_or(0),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn upsert_perspective(
        &self,
        input: UpsertPerspectiveInput,
    ) -> Result<PerspectiveInfo, WorkspaceError> {
        let pack_id = self.active_pack_id()?;
        let name = input.name.trim();
        if name.is_empty() {
            return Err(WorkspaceError::Validation(
                "Perspective name cannot be empty".into(),
            ));
        }
        let local = input
            .id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|id| local_id(&pack_id, "relation-layer", id))
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let id = scoped_id(&pack_id, "relation-layer", &local);
        let style = input.style.unwrap_or_default();
        let layout_mode = input.layout_mode.unwrap_or(PerspectiveLayoutMode::Force);
        let description = input.description.unwrap_or_default();
        let display_order = input.display_order.unwrap_or(0);
        let metadata = json!({
            "description": description,
            "layout_mode": layout_mode,
            "edge_style": style,
        })
        .to_string();
        let ts = now_ts();
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO connection_layers(id, name, display_order, metadata, created_at, world_id, active)
             VALUES(?1, ?2, ?3, ?4, ?5, ?6, 1)
             ON CONFLICT(id) DO UPDATE SET name=excluded.name, display_order=excluded.display_order, metadata=excluded.metadata, active=1",
            params![id, name, display_order, metadata, ts, pack_id],
        )?;
        history::checkpoint(
            &tx,
            &pack_id,
            &Uuid::new_v4().to_string(),
            &format!("Perspective {name}"),
        )?;
        tx.commit()?;
        self.list_perspectives()?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| WorkspaceError::NotFound(id))
    }

    pub fn get_level_tree(
        &self,
        root_id: Option<&str>,
        max_depth: Option<u32>,
    ) -> Result<Vec<LevelTreeNode>, WorkspaceError> {
        let pack_id = self.active_pack_id()?;
        let (node_ids, parents_by_node) = self.all_parents_map(&pack_id)?;
        let (children_by_node, depths) = compute_node_hierarchy(&node_ids, &parents_by_node);

        let mut stmt = self.conn.prepare(
            "SELECT n.id, n.title, n.note_fields, n.content_data, n.tags,
                    (SELECT COUNT(*) FROM edges e WHERE (e.source_id=n.id OR e.target_id=n.id) AND e.world_id=?1)
             FROM nodes n
             WHERE n.world_id=?1 AND n.deleted_at IS NULL",
        )?;
        let mut meta_by_id: BTreeMap<String, (String, String, Vec<String>, usize)> = BTreeMap::new();
        for row in stmt.query_map([&pack_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, i64>(5)?,
            ))
        })? {
            let (id, title, fields_json, content, tags_json, conn_count) = row?;
            let fields: BTreeMap<String, String> =
                serde_json::from_str(&fields_json).unwrap_or_default();
            let summary = fields
                .values()
                .find(|v| !v.trim().is_empty())
                .cloned()
                .or(content)
                .unwrap_or_default();
            let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();
            meta_by_id.insert(
                id,
                (
                    title,
                    summary.chars().take(180).collect(),
                    tags,
                    usize::try_from(conn_count).unwrap_or(0),
                ),
            );
        }

        fn build_subtree(
            id: &str,
            current_depth: u32,
            max_depth: Option<u32>,
            children_by_node: &BTreeMap<String, Vec<String>>,
            parents_by_node: &BTreeMap<String, Vec<String>>,
            depths: &BTreeMap<String, u32>,
            meta_by_id: &BTreeMap<String, (String, String, Vec<String>, usize)>,
            visiting: &mut BTreeSet<String>,
        ) -> Option<LevelTreeNode> {
            let (title, summary, tags, connection_count) = meta_by_id.get(id)?.clone();
            if !visiting.insert(id.to_string()) {
                return None;
            }
            let children = if max_depth.is_some_and(|limit| current_depth >= limit) {
                Vec::new()
            } else {
                children_by_node
                    .get(id)
                    .into_iter()
                    .flatten()
                    .filter_map(|child_id| {
                        build_subtree(
                            child_id,
                            current_depth + 1,
                            max_depth,
                            children_by_node,
                            parents_by_node,
                            depths,
                            meta_by_id,
                            visiting,
                        )
                    })
                    .collect()
            };
            visiting.remove(id);
            Some(LevelTreeNode {
                id: id.to_string(),
                title,
                depth: depths.get(id).copied().unwrap_or(current_depth),
                summary,
                tags,
                parent_ids: parents_by_node.get(id).cloned().unwrap_or_default(),
                connection_count,
                children,
            })
        }

        let start_ids: Vec<String> = if let Some(root) = root_id {
            vec![self.resolve_note_id(&pack_id, root)?]
        } else {
            node_ids
                .into_iter()
                .filter(|id| depths.get(id).copied().unwrap_or(0) == 0)
                .collect()
        };

        let mut visiting = BTreeSet::new();
        Ok(start_ids
            .into_iter()
            .filter_map(|id| {
                let d = depths.get(&id).copied().unwrap_or(0);
                build_subtree(
                    &id,
                    d,
                    max_depth,
                    &children_by_node,
                    &parents_by_node,
                    &depths,
                    &meta_by_id,
                    &mut visiting,
                )
            })
            .collect())
    }

    pub fn get_note(&self, id: &str) -> Result<NoteDetail, WorkspaceError> {
        let pack_id = self.active_pack_id()?;
        let resolved_id = self.resolve_note_id(&pack_id, id)?;
        let (node_ids, parents_by_node) = self.all_parents_map(&pack_id)?;
        let (children_by_node, depths) = compute_node_hierarchy(&node_ids, &parents_by_node);

        let (title, fields_json, content, tags_json, metadata_json) = self.conn.query_row(
            "SELECT title, note_fields, content_data, tags, metadata
             FROM nodes WHERE id=?1 AND world_id=?2 AND deleted_at IS NULL",
            params![resolved_id, pack_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                ))
            },
        )?;

        let fields: BTreeMap<String, String> =
            serde_json::from_str(&fields_json).unwrap_or_default();
        let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();
        let pages: Vec<NotePage> = serde_json::from_str::<Value>(&metadata_json)
            .ok()
            .and_then(|v| v.get("pages").cloned())
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();

        let mut c_stmt = self.conn.prepare(
            "SELECT e.id, e.source_id, e.target_id, e.edge_type, e.relation_id, e.weight, e.metadata,
                    COALESCE(r.directed, 0),
                    COALESCE(json_group_array(cl.connection_layer_id) FILTER (WHERE cl.connection_layer_id IS NOT NULL), '[]'),
                    sn.title, tn.title
             FROM edges e
             LEFT JOIN relation_kinds r ON r.id = e.relation_id
             LEFT JOIN edge_connection_layers cl ON cl.edge_id = e.id
             JOIN nodes sn ON sn.id = e.source_id AND sn.deleted_at IS NULL
             JOIN nodes tn ON tn.id = e.target_id AND tn.deleted_at IS NULL
             WHERE e.world_id = ?1 AND (e.source_id = ?2 OR e.target_id = ?2)
             GROUP BY e.id
             ORDER BY e.id",
        )?;
        let connections = c_stmt
            .query_map(params![pack_id, resolved_id], |r| {
                let edge_id: String = r.get(0)?;
                let source_id: String = r.get(1)?;
                let target_id: String = r.get(2)?;
                let edge_type: String = r.get(3)?;
                let relation_id: Option<String> = r.get(4)?;
                let weight: f64 = r.get(5)?;
                let metadata: String = r.get(6)?;
                let directed: bool = r.get(7)?;
                let layers_json: String = r.get(8)?;
                let source_title: String = r.get(9)?;
                let target_title: String = r.get(10)?;
                let outgoing = source_id == resolved_id;
                let (other_id, other_title) = if outgoing {
                    (target_id, target_title)
                } else {
                    (source_id, source_title)
                };
                let perspective_ids: Vec<String> =
                    serde_json::from_str(&layers_json).unwrap_or_default();
                Ok(NoteConnectionDetail {
                    edge_id,
                    target_id: other_id,
                    target_title: other_title,
                    outgoing,
                    directed,
                    edge_type,
                    relation_id,
                    perspective_ids,
                    rationale: parse_edge_rationale(&metadata),
                    weight,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(NoteDetail {
            id: resolved_id.clone(),
            pack_id,
            title,
            depth: depths.get(&resolved_id).copied().unwrap_or(0),
            parent_ids: parents_by_node.get(&resolved_id).cloned().unwrap_or_default(),
            child_ids: children_by_node
                .get(&resolved_id)
                .cloned()
                .unwrap_or_default(),
            tags,
            fields,
            content,
            pages,
            connections,
        })
    }

    pub fn search_notes(
        &self,
        query: &str,
        perspective_id: Option<&str>,
        depth_filter: Option<u32>,
        limit: usize,
    ) -> Result<Vec<NoteSearchHit>, WorkspaceError> {
        let pack_id = self.active_pack_id()?;
        let (node_ids, parents_by_node) = self.all_parents_map(&pack_id)?;
        let (children_by_node, depths) = compute_node_hierarchy(&node_ids, &parents_by_node);
        let resolved_perspective = perspective_id
            .map(|p| self.resolve_perspective_id(&pack_id, p))
            .transpose()?;

        let needle = query.trim().to_lowercase();
        let mut stmt = self.conn.prepare(
            "SELECT n.id, n.title, n.note_fields, n.content_data, n.tags,
                    (SELECT COUNT(*) FROM edges e WHERE (e.source_id=n.id OR e.target_id=n.id) AND e.world_id=?1)
             FROM nodes n
             WHERE n.world_id=?1 AND n.deleted_at IS NULL
             ORDER BY n.title ASC",
        )?;

        let mut perspective_nodes: Option<BTreeSet<String>> = None;
        if let Some(pid) = &resolved_perspective {
            let mut p_stmt = self.conn.prepare(
                "SELECT DISTINCT e.source_id, e.target_id
                 FROM edges e
                 JOIN edge_connection_layers ecl ON ecl.edge_id = e.id
                 WHERE e.world_id = ?1 AND ecl.connection_layer_id = ?2",
            )?;
            let mut set = BTreeSet::new();
            for row in p_stmt.query_map(params![pack_id, pid], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })? {
                let (s, t) = row?;
                set.insert(s);
                set.insert(t);
            }
            perspective_nodes = Some(set);
        }

        let mut hits = Vec::new();
        for row in stmt.query_map([&pack_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, i64>(5)?,
            ))
        })? {
            let (id, title, fields_json, content, tags_json, conn_count) = row?;
            let depth = depths.get(&id).copied().unwrap_or(0);
            if let Some(target_depth) = depth_filter {
                if depth != target_depth {
                    continue;
                }
            }
            if let Some(ref allowed) = perspective_nodes {
                if !allowed.contains(&id) {
                    continue;
                }
            }
            let fields: BTreeMap<String, String> =
                serde_json::from_str(&fields_json).unwrap_or_default();
            let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();
            let summary = fields
                .values()
                .find(|v| !v.trim().is_empty())
                .cloned()
                .or(content.clone())
                .unwrap_or_default();

            if !needle.is_empty() {
                let hay = format!(
                    "{} {} {} {}",
                    title.to_lowercase(),
                    summary.to_lowercase(),
                    tags.join(" ").to_lowercase(),
                    content.as_deref().unwrap_or("").to_lowercase()
                );
                if !hay.contains(&needle) {
                    continue;
                }
            }

            hits.push(NoteSearchHit {
                id: id.clone(),
                title,
                depth,
                summary: summary.chars().take(180).collect(),
                tags,
                parent_ids: parents_by_node.get(&id).cloned().unwrap_or_default(),
                child_count: children_by_node.get(&id).map(Vec::len).unwrap_or(0),
                connection_count: usize::try_from(conn_count).unwrap_or(0),
            });
            if hits.len() >= limit {
                break;
            }
        }
        Ok(hits)
    }

    pub fn upsert_note(&self, input: UpsertNoteInput) -> Result<NoteDetail, WorkspaceError> {
        let pack_id = self.active_pack_id()?;
        let title = input.title.trim();
        if title.is_empty() {
            return Err(WorkspaceError::Validation("Note title cannot be empty".into()));
        }

        let existing_id = match input.id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(id) => match self.resolve_note_id(&pack_id, id) {
                Ok(found) => Some(found),
                Err(_) => None,
            },
            None => None,
        };

        let local = input
            .id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|id| local_id(&pack_id, "note", id))
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let note_id = existing_id.unwrap_or_else(|| scoped_id(&pack_id, "note", &local));

        let layer_id = if let Some(lid) = input.layer_id {
            lid
        } else {
            self.conn
                .query_row(
                    "SELECT id FROM layers WHERE world_id=?1 AND active=1 ORDER BY display_order, id LIMIT 1",
                    [&pack_id],
                    |r| r.get::<_, String>(0),
                )
                .optional()?
                .ok_or_else(|| WorkspaceError::Validation("Pack has no active layers".into()))?
        };

        let resolved_parents = input
            .parent_ids
            .as_ref()
            .map(|ids| {
                ids.iter()
                    .map(|p| self.resolve_note_id(&pack_id, p))
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()?;

        let mut fields = input.fields.unwrap_or_default();
        if let Some(summary) = input.summary {
            fields.insert("Summary".into(), summary);
        }
        let tags = input.tags.unwrap_or_default();
        let pages: Vec<NotePage> = match input.pages {
            Some(p) => p,
            None => {
                if let Some(md) = &input.markdown {
                    vec![NotePage::Content {
                        id: concept_domain::PageId("overview".into()),
                        title: title.to_string(),
                        layout: concept_domain::PageLayout::Article,
                        blocks: vec![concept_domain::ContentBlock::Markdown {
                            id: concept_domain::BlockId("body".into()),
                            text: md.clone(),
                        }],
                    }]
                } else {
                    Vec::new()
                }
            }
        };

        let ts = now_ts();
        let tx = self.conn.unchecked_transaction()?;
        let existing_meta: Option<String> = tx
            .query_row(
                "SELECT metadata FROM nodes WHERE id=?1 AND world_id=?2",
                params![note_id, pack_id],
                |r| r.get(0),
            )
            .optional()?;
        let mut meta: Value = existing_meta
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_else(|| json!({ "source_id": local }));
        if !pages.is_empty() {
            meta["pages"] = json!(pages);
        }

        let content_data = input.markdown.clone();
        tx.execute(
            "INSERT INTO nodes(id, title, layer_id, parent_node_id, node_type, note_type_id, note_fields, content_type, content_data, tags, learned, weight, metadata, created_at, world_id, deleted_at)
             VALUES(?1, ?2, ?3, NULL, 'concept', NULL, ?4, 'markdown', ?5, ?6, 0, 1.0, ?7, ?8, ?9, NULL)
             ON CONFLICT(id) DO UPDATE SET
               title = excluded.title,
               note_fields = excluded.note_fields,
               content_data = COALESCE(excluded.content_data, nodes.content_data),
               tags = excluded.tags,
               metadata = excluded.metadata,
               deleted_at = NULL",
            params![
                note_id,
                title,
                layer_id,
                serde_json::to_string(&fields).unwrap_or_else(|_| "{}".into()),
                content_data,
                serde_json::to_string(&tags).unwrap_or_else(|_| "[]".into()),
                meta.to_string(),
                ts,
                pack_id
            ],
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO node_layers(node_id, layer_id, created_at) VALUES(?1, ?2, ?3)",
            params![note_id, layer_id, ts],
        )?;

        if let Some(parents) = resolved_parents {
            tx.execute("DELETE FROM subset_members WHERE node_id = ?1", [&note_id])?;
            for parent_id in parents {
                if parent_id == note_id {
                    return Err(WorkspaceError::Validation(
                        "A note cannot be its own parent".into(),
                    ));
                }
                let subset_id = format!("subset:{parent_id}");
                tx.execute(
                    "INSERT OR IGNORE INTO subsets(id, world_id, anchor_node_id, name) VALUES(?1, ?2, ?3, 'Level')",
                    params![subset_id, pack_id, parent_id],
                )?;
                tx.execute(
                    "INSERT OR IGNORE INTO subset_members(subset_id, node_id, display_order)
                     SELECT id, ?1, COALESCE((SELECT MAX(display_order)+1 FROM subset_members WHERE subset_id=subsets.id), 0)
                     FROM subsets WHERE anchor_node_id = ?2",
                    params![note_id, parent_id],
                )?;
            }
            validate_tx_subsets(&tx, &pack_id)?;
        }

        history::checkpoint(
            &tx,
            &pack_id,
            &Uuid::new_v4().to_string(),
            &format!("Upsert {title}"),
        )?;
        tx.commit()?;
        self.get_note(&note_id)
    }

    pub fn set_level_children(
        &self,
        anchor_id: &str,
        child_ids: Vec<String>,
    ) -> Result<NoteDetail, WorkspaceError> {
        let pack_id = self.active_pack_id()?;
        let anchor = self.resolve_note_id(&pack_id, anchor_id)?;
        let resolved_children = child_ids
            .iter()
            .map(|c| self.resolve_note_id(&pack_id, c))
            .collect::<Result<Vec<_>, _>>()?;

        let tx = self.conn.unchecked_transaction()?;
        let subset_id = format!("subset:{anchor}");
        tx.execute(
            "INSERT OR IGNORE INTO subsets(id, world_id, anchor_node_id, name) VALUES(?1, ?2, ?3, 'Level')",
            params![subset_id, pack_id, anchor],
        )?;
        tx.execute("DELETE FROM subset_members WHERE subset_id = ?1", [&subset_id])?;
        for (order, member_id) in resolved_children.iter().enumerate() {
            tx.execute(
                "INSERT INTO subset_members(subset_id, node_id, display_order) VALUES(?1, ?2, ?3)",
                params![subset_id, member_id, i32::try_from(order).unwrap_or(i32::MAX)],
            )?;
        }
        validate_tx_subsets(&tx, &pack_id)?;
        history::checkpoint(
            &tx,
            &pack_id,
            &Uuid::new_v4().to_string(),
            "Organize level children",
        )?;
        tx.commit()?;
        self.get_note(&anchor)
    }

    pub fn delete_note(&self, id: &str) -> Result<WorkspaceStatus, WorkspaceError> {
        let pack_id = self.active_pack_id()?;
        let resolved_id = self.resolve_note_id(&pack_id, id)?;
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "UPDATE nodes SET deleted_at = ?1 WHERE id = ?2 AND world_id = ?3",
            params![now_ts(), resolved_id, pack_id],
        )?;
        tx.execute("DELETE FROM subset_members WHERE node_id = ?1", [&resolved_id])?;
        tx.execute("DELETE FROM subsets WHERE anchor_node_id = ?1", [&resolved_id])?;
        history::checkpoint(
            &tx,
            &pack_id,
            &Uuid::new_v4().to_string(),
            "Delete note",
        )?;
        tx.commit()?;
        self.status()
    }

    pub fn connect_notes(
        &self,
        input: ConnectNotesInput,
    ) -> Result<PerspectiveRelationItem, WorkspaceError> {
        let pack_id = self.active_pack_id()?;
        let source_id = self.resolve_note_id(&pack_id, &input.source_id)?;
        let target_id = self.resolve_note_id(&pack_id, &input.target_id)?;
        if source_id == target_id {
            return Err(WorkspaceError::Validation(
                "Cannot connect a note to itself".into(),
            ));
        }

        let perspective_id = if let Some(pid) = input.perspective_id.as_deref() {
            Some(self.resolve_perspective_id(&pack_id, pid)?)
        } else {
            self.conn
                .query_row(
                    "SELECT id FROM connection_layers WHERE world_id=?1 AND active=1 ORDER BY display_order, id LIMIT 1",
                    [&pack_id],
                    |r| r.get::<_, String>(0),
                )
                .optional()?
        };

        let edge_type = input.edge_type.unwrap_or_else(|| "Semantic".into());
        let weight = input.weight.unwrap_or(1.0);
        let ts = now_ts();
        let edge_id = scoped_id(&pack_id, "relation", &Uuid::new_v4().to_string());
        let metadata = match input
            .rationale
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(r) => json!({ "rationale": r }).to_string(),
            None => "{}".into(),
        };

        let tx = self.conn.unchecked_transaction()?;
        let mut relation_id = input.relation_id;
        if relation_id.is_none() {
            let kind_id = scoped_id(&pack_id, "relation-kind", &edge_type.to_lowercase());
            let directed = if input.directed.unwrap_or(true) { 1 } else { 0 };
            tx.execute(
                "INSERT OR IGNORE INTO relation_kinds(id, world_id, label, directed, default_weight, metadata, created_at, active)
                 VALUES(?1, ?2, ?3, ?4, 1.0, '{}', ?5, 1)",
                params![kind_id, pack_id, edge_type, directed, ts],
            )?;
            relation_id = Some(kind_id);
        }

        tx.execute(
            "INSERT INTO edges(id, source_id, target_id, edge_type, relation_id, weight, metadata, created_at, world_id)
             VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                edge_id,
                source_id,
                target_id,
                edge_type,
                relation_id,
                weight,
                metadata,
                ts,
                pack_id
            ],
        )?;
        if let Some(pid) = perspective_id {
            tx.execute(
                "INSERT OR IGNORE INTO edge_connection_layers(edge_id, connection_layer_id, created_at)
                 VALUES(?1, ?2, ?3)",
                params![edge_id, pid, ts],
            )?;
        }
        history::checkpoint(
            &tx,
            &pack_id,
            &Uuid::new_v4().to_string(),
            "Connect notes",
        )?;
        tx.commit()?;

        let (source_title, target_title, directed) = self.conn.query_row(
            "SELECT s.title, t.title, COALESCE(r.directed, 0)
             FROM edges e
             JOIN nodes s ON s.id = e.source_id
             JOIN nodes t ON t.id = e.target_id
             LEFT JOIN relation_kinds r ON r.id = e.relation_id
             WHERE e.id = ?1",
            [&edge_id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, bool>(2)?)),
        )?;

        Ok(PerspectiveRelationItem {
            edge_id,
            source_id,
            source_title,
            target_id,
            target_title,
            directed,
            edge_type,
            weight,
            rationale: input.rationale.filter(|s| !s.trim().is_empty()),
        })
    }

    pub fn disconnect_notes(&self, edge_id: &str) -> Result<WorkspaceStatus, WorkspaceError> {
        let pack_id = self.active_pack_id()?;
        let tx = self.conn.unchecked_transaction()?;
        let changed = tx.execute(
            "DELETE FROM edges WHERE id = ?1 AND world_id = ?2",
            params![edge_id, pack_id],
        )?;
        if changed == 0 {
            return Err(WorkspaceError::NotFound(format!("Edge '{edge_id}' not found")));
        }
        history::checkpoint(
            &tx,
            &pack_id,
            &Uuid::new_v4().to_string(),
            "Disconnect notes",
        )?;
        tx.commit()?;
        self.status()
    }

    pub fn query_perspective(
        &self,
        perspective_id: &str,
        focus_note_id: Option<&str>,
    ) -> Result<PerspectiveQueryResult, WorkspaceError> {
        let pack_id = self.active_pack_id()?;
        let pid = self.resolve_perspective_id(&pack_id, perspective_id)?;
        let focus = focus_note_id
            .map(|id| self.resolve_note_id(&pack_id, id))
            .transpose()?;
        let perspective = self
            .list_perspectives()?
            .into_iter()
            .find(|p| p.id == pid)
            .ok_or_else(|| WorkspaceError::NotFound(pid.clone()))?;

        let mut stmt = self.conn.prepare(
            "SELECT e.id, e.source_id, sn.title, e.target_id, tn.title,
                    COALESCE(r.directed, 0), e.edge_type, e.weight, e.metadata
             FROM edges e
             JOIN edge_connection_layers ecl ON ecl.edge_id = e.id
             JOIN nodes sn ON sn.id = e.source_id AND sn.deleted_at IS NULL
             JOIN nodes tn ON tn.id = e.target_id AND tn.deleted_at IS NULL
             LEFT JOIN relation_kinds r ON r.id = e.relation_id
             WHERE e.world_id = ?1 AND ecl.connection_layer_id = ?2
             ORDER BY e.id",
        )?;
        let mut relations = Vec::new();
        let mut related_node_ids = BTreeSet::new();
        for row in stmt.query_map(params![pack_id, pid], |r| {
            let edge_id: String = r.get(0)?;
            let source_id: String = r.get(1)?;
            let source_title: String = r.get(2)?;
            let target_id: String = r.get(3)?;
            let target_title: String = r.get(4)?;
            let directed: bool = r.get(5)?;
            let edge_type: String = r.get(6)?;
            let weight: f64 = r.get(7)?;
            let metadata: String = r.get(8)?;
            Ok(PerspectiveRelationItem {
                edge_id,
                source_id,
                source_title,
                target_id,
                target_title,
                directed,
                edge_type,
                weight,
                rationale: parse_edge_rationale(&metadata),
            })
        })? {
            let item = row?;
            if let Some(ref f) = focus {
                if &item.source_id != f && &item.target_id != f {
                    continue;
                }
            }
            related_node_ids.insert(item.source_id.clone());
            related_node_ids.insert(item.target_id.clone());
            relations.push(item);
        }

        let all_hits = self.search_notes("", Some(&pid), None, 200)?;
        let nodes = all_hits
            .into_iter()
            .filter(|n| related_node_ids.contains(&n.id))
            .collect();

        Ok(PerspectiveQueryResult {
            perspective,
            nodes,
            relations,
        })
    }

    pub fn history_list(&self) -> Result<Vec<RevisionInfo>, WorkspaceError> {
        let pack_id = self.active_pack_id()?;
        let mut stmt = self.conn.prepare(
            "SELECT id, label, created_at FROM pack_revisions WHERE pack_id=?1 ORDER BY rowid DESC LIMIT 50",
        )?;
        let rows = stmt
            .query_map([pack_id], |r| {
                Ok(RevisionInfo {
                    id: r.get(0)?,
                    label: r.get(1)?,
                    created_at: r.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn create_checkpoint(&self, label: &str) -> Result<WorkspaceStatus, WorkspaceError> {
        let pack_id = self.active_pack_id()?;
        let trimmed = label.trim();
        if trimmed.is_empty() {
            return Err(WorkspaceError::Validation(
                "Checkpoint label cannot be empty".into(),
            ));
        }
        history::checkpoint(
            &self.conn,
            &pack_id,
            &Uuid::new_v4().to_string(),
            trimmed,
        )?;
        self.status()
    }

    pub fn restore_revision(
        &self,
        revision_id: &str,
        expected_revision: &str,
    ) -> Result<WorkspaceStatus, WorkspaceError> {
        let pack_id = self.active_pack_id()?;
        let current = history::head(&self.conn, &pack_id)?;
        if current != expected_revision {
            return Err(WorkspaceError::Conflict(current));
        }
        let tx = self.conn.unchecked_transaction()?;
        history::restore_within(&tx, &pack_id, revision_id)?;
        history::checkpoint(
            &tx,
            &pack_id,
            &Uuid::new_v4().to_string(),
            "Restore revision",
        )?;
        tx.commit()?;
        self.status()
    }
}

fn validate_tx_subsets(conn: &Connection, pack_id: &str) -> Result<(), WorkspaceError> {
    let mut n_stmt = conn.prepare(
        "SELECT id FROM nodes WHERE world_id=?1 AND deleted_at IS NULL",
    )?;
    let notes = n_stmt
        .query_map([pack_id], |r| Ok(NoteId(r.get::<_, String>(0)?)))?
        .collect::<Result<BTreeSet<_>, _>>()?;

    let mut s_stmt = conn.prepare(
        "SELECT id, anchor_node_id FROM subsets WHERE world_id=?1",
    )?;
    let mut subsets = Vec::new();
    for row in s_stmt.query_map([pack_id], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })? {
        let (sid, anchor) = row?;
        let mut m_stmt = conn.prepare(
            "SELECT node_id, display_order FROM subset_members WHERE subset_id=?1 ORDER BY display_order",
        )?;
        let members = m_stmt
            .query_map([&sid], |r| {
                Ok(SubsetMember {
                    note_id: NoteId(r.get(0)?),
                    order: r.get(1)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        subsets.push(Subset {
            id: SubsetId(sid),
            pack_id: PackId(pack_id.into()),
            anchor_note_id: NoteId(anchor),
            members,
        });
    }

    validate_subsets(&PackId(pack_id.into()), &notes, &subsets)
        .map_err(|e| WorkspaceError::Validation(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_supports_levels_perspectives_and_revisions() {
        let ws = Workspace::open_in_memory().unwrap();
        let pack_id = ws.ensure_default_pack().unwrap();
        assert_eq!(pack_id, "starter-example");

        let root = ws
            .upsert_note(UpsertNoteInput {
                id: Some("systems".into()),
                title: "Systems".into(),
                summary: Some("How wholes emerge from parts".into()),
                markdown: Some("# Systems\n\nRoot concept.".into()),
                tags: Some(vec!["core".into()]),
                parent_ids: None,
                fields: None,
                pages: None,
                layer_id: None,
            })
            .unwrap();

        let child = ws
            .upsert_note(UpsertNoteInput {
                id: Some("feedback".into()),
                title: "Feedback".into(),
                summary: Some("Outputs influence future inputs".into()),
                markdown: None,
                tags: None,
                parent_ids: Some(vec![root.id.clone()]),
                fields: None,
                pages: None,
                layer_id: None,
            })
            .unwrap();
        assert_eq!(child.depth, 1);

        let grandchild = ws
            .upsert_note(UpsertNoteInput {
                id: Some("delay".into()),
                title: "Time Delay".into(),
                summary: Some("Lag between cause and effect".into()),
                markdown: None,
                tags: None,
                parent_ids: Some(vec![child.id.clone()]),
                fields: None,
                pages: None,
                layer_id: None,
            })
            .unwrap();
        assert_eq!(grandchild.depth, 2);

        // Cycle must be rejected.
        assert!(ws
            .set_level_children(&grandchild.id, vec![root.id.clone()])
            .is_err());

        let perspective = ws
            .upsert_perspective(UpsertPerspectiveInput {
                id: Some("stability".into()),
                name: "Stability Analysis".into(),
                description: Some("Oscillation and damping mechanisms".into()),
                display_order: Some(2),
                layout_mode: Some(PerspectiveLayoutMode::Flow),
                style: None,
            })
            .unwrap();

        let rel = ws
            .connect_notes(ConnectNotesInput {
                source_id: grandchild.id.clone(),
                target_id: child.id.clone(),
                perspective_id: Some(perspective.id.clone()),
                edge_type: Some("Destabilizes".into()),
                relation_id: None,
                directed: Some(true),
                weight: Some(1.5),
                rationale: Some("Longer delays cause feedback loops to overshoot.".into()),
            })
            .unwrap();
        assert_eq!(
            rel.rationale.as_deref(),
            Some("Longer delays cause feedback loops to overshoot.")
        );

        let tree = ws.get_level_tree(None, None).unwrap();
        assert_eq!(tree[0].children[0].children[0].id, grandchild.id);

        let view = ws.query_perspective(&perspective.id, None).unwrap();
        assert_eq!(view.relations.len(), 1);
        assert_eq!(view.nodes.len(), 2);

        let history = ws.history_list().unwrap();
        assert!(history.len() >= 4);
    }
}
