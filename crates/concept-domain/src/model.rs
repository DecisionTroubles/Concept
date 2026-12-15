use serde::{Deserialize, Serialize};
use serde_json::Value;
use specta::Type;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum EdgeShape {
    Straight,
    Arc,
    Wave,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum PerspectiveLayoutMode {
    Force,
    Flow,
    Cluster,
    Radial,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PerspectiveStyle {
    pub color: String,
    pub shape: EdgeShape,
    pub width: f64,
    pub arc_height: f64,
    pub dash_size: f64,
    pub gap_size: f64,
    pub opacity: f64,
}

impl Default for PerspectiveStyle {
    fn default() -> Self {
        Self {
            color: "#5DE8F5".into(),
            shape: EdgeShape::Arc,
            width: 2.2,
            arc_height: 0.9,
            dash_size: 0.0,
            gap_size: 0.18,
            opacity: 0.96,
        }
    }
}

fn is_hex_color(value: &str) -> bool {
    let bytes = value.as_bytes();
    matches!(bytes.len(), 4 | 5 | 7 | 9)
        && bytes[0] == b'#'
        && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

fn finite_or(value: Option<&Value>, fallback: f64) -> f64 {
    value
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite())
        .unwrap_or(fallback)
}

fn style_table(meta: &Value) -> Option<&serde_json::Map<String, Value>> {
    meta.get("edge_style")
        .or_else(|| meta.get("style"))
        .and_then(Value::as_object)
}

pub fn parse_perspective_description(metadata_json: &str) -> String {
    serde_json::from_str::<Value>(metadata_json)
        .ok()
        .and_then(|v| {
            v.get("description")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or_default()
}

pub fn parse_perspective_layout_mode(metadata_json: &str) -> PerspectiveLayoutMode {
    let parsed = serde_json::from_str::<Value>(metadata_json).ok();
    match parsed
        .as_ref()
        .and_then(|v| v.get("layout_mode").or_else(|| v.get("layoutMode")))
        .and_then(Value::as_str)
    {
        Some("flow") => PerspectiveLayoutMode::Flow,
        Some("cluster") => PerspectiveLayoutMode::Cluster,
        Some("radial") => PerspectiveLayoutMode::Radial,
        _ => PerspectiveLayoutMode::Force,
    }
}

pub fn resolve_perspective_style(
    layer_id: &str,
    layer_metadata_json: &str,
    edge_type: &str,
    edge_metadata_json: &str,
) -> PerspectiveStyle {
    let layer_meta: Value = serde_json::from_str(layer_metadata_json).unwrap_or(Value::Null);
    let edge_meta: Value = serde_json::from_str(edge_metadata_json).unwrap_or(Value::Null);
    let identity = layer_meta
        .get("source_id")
        .and_then(Value::as_str)
        .unwrap_or_else(|| layer_id.rsplit(':').next().unwrap_or(""));

    let legacy_arc = match identity {
        "composition" => Some(0.0),
        "usage" => Some(1.05),
        "register" => Some(1.9),
        "memory" => Some(2.8),
        _ => None,
    };

    let mut merged = serde_json::Map::new();
    if let Some(table) = style_table(&layer_meta) {
        for (k, v) in table {
            merged.insert(k.clone(), v.clone());
        }
    }
    if let Some(table) = style_table(&edge_meta) {
        for (k, v) in table {
            merged.insert(k.clone(), v.clone());
        }
    }

    let default_arc = legacy_arc.unwrap_or(if edge_type == "Semantic" { 0.9 } else { 0.0 });
    let arc_height = finite_or(
        merged.get("arc_height").or_else(|| merged.get("arcHeight")),
        default_arc,
    )
    .clamp(-20.0, 20.0);

    let shape = match merged.get("shape").and_then(Value::as_str) {
        Some("straight") => EdgeShape::Straight,
        Some("wave") => EdgeShape::Wave,
        Some("arc") => EdgeShape::Arc,
        _ if arc_height.abs() > f64::EPSILON => EdgeShape::Arc,
        _ => EdgeShape::Straight,
    };

    let color = merged
        .get("color")
        .and_then(Value::as_str)
        .filter(|s| is_hex_color(s))
        .map(str::to_string)
        .unwrap_or_else(|| match edge_type {
            "Prerequisite" => "#60a5fa".into(),
            "UserDefined" => "#f59e0b".into(),
            _ => "#94a3b8".into(),
        });

    let default_width = if edge_type == "Prerequisite" {
        3.2
    } else {
        2.2
    };
    let width = finite_or(merged.get("width"), default_width).clamp(0.5, 10.0);
    let default_dash = match identity {
        "register" => 0.52,
        "memory" => 0.14,
        _ => 0.0,
    };
    let dash_size = finite_or(
        merged.get("dash_size").or_else(|| merged.get("dashSize")),
        default_dash,
    )
    .max(0.0);
    let default_gap = if identity == "memory" { 0.38 } else { 0.18 };
    let gap_size = finite_or(
        merged.get("gap_size").or_else(|| merged.get("gapSize")),
        default_gap,
    )
    .max(0.01);
    let opacity = finite_or(merged.get("opacity"), 0.98).clamp(0.1, 1.0);

    PerspectiveStyle {
        color,
        shape,
        width,
        arc_height,
        dash_size,
        gap_size,
        opacity,
    }
}

pub fn parse_edge_rationale(edge_metadata_json: &str) -> Option<String> {
    let meta: Value = serde_json::from_str(edge_metadata_json).ok()?;
    meta.get("rationale")
        .or_else(|| meta.get("note"))
        .or_else(|| meta.get("description"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub fn parse_edge_style_override(edge_metadata_json: &str, edge_type: &str) -> Option<PerspectiveStyle> {
    let meta: Value = serde_json::from_str(edge_metadata_json).ok()?;
    style_table(&meta)?;
    Some(resolve_perspective_style("", "{}", edge_type, edge_metadata_json))
}

/// Compute ordered direct children and minimum DAG depth for every node.
pub fn compute_node_hierarchy(
    node_ids: &[String],
    parents_by_node: &BTreeMap<String, Vec<String>>,
) -> (BTreeMap<String, Vec<String>>, BTreeMap<String, u32>) {
    let known: BTreeSet<&str> = node_ids.iter().map(String::as_str).collect();
    let mut children: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for id in node_ids {
        children.insert(id.clone(), Vec::new());
    }
    for id in node_ids {
        if let Some(parents) = parents_by_node.get(id) {
            for parent in parents {
                if known.contains(parent.as_str()) {
                    children.entry(parent.clone()).or_default().push(id.clone());
                }
            }
        }
    }

    fn depth_of(
        id: &str,
        parents_by_node: &BTreeMap<String, Vec<String>>,
        known: &BTreeSet<&str>,
        memo: &mut BTreeMap<String, u32>,
        visiting: &mut BTreeSet<String>,
    ) -> u32 {
        if let Some(&d) = memo.get(id) {
            return d;
        }
        if !visiting.insert(id.to_string()) {
            return 0;
        }
        let parent_depths = parents_by_node
            .get(id)
            .into_iter()
            .flatten()
            .filter(|p| known.contains(p.as_str()))
            .map(|p| depth_of(p, parents_by_node, known, memo, visiting) + 1)
            .collect::<Vec<_>>();
        visiting.remove(id);
        let depth = parent_depths.into_iter().min().unwrap_or(0);
        memo.insert(id.to_string(), depth);
        depth
    }

    let mut depths = BTreeMap::new();
    let mut visiting = BTreeSet::new();
    for id in node_ids {
        depth_of(id, parents_by_node, &known, &mut depths, &mut visiting);
    }
    (children, depths)
}

macro_rules! ids {
    ($($name:ident),*) => {$(
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Type)]
        #[serde(transparent)]
        pub struct $name(pub String);
    )*};
}
ids!(
    PackId,
    NoteId,
    SubsetId,
    LayerId,
    RelationId,
    RelationKindId,
    RelationLayerId,
    RelationGroupId,
    NoteTypeId,
    PageId,
    BlockId,
    AssetId,
    RevisionId
);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum FieldValue {
    Text(String),
    Markdown(String),
    Number(f64),
    Boolean(bool),
    NoteRefs(Vec<NoteId>),
    Assets(Vec<AssetId>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ContentBlock {
    Markdown {
        id: BlockId,
        text: String,
    },
    Field {
        id: BlockId,
        key: String,
    },
    Code {
        id: BlockId,
        language: String,
        text: String,
    },
    Image {
        id: BlockId,
        asset_id: AssetId,
        alt: String,
    },
    Audio {
        id: BlockId,
        asset_id: AssetId,
    },
    Video {
        id: BlockId,
        asset_id: AssetId,
    },
    Callout {
        id: BlockId,
        tone: CalloutTone,
        text: String,
    },
    Relations {
        id: BlockId,
        kind_ids: Vec<RelationKindId>,
    },
    NoteLink {
        id: BlockId,
        note_id: NoteId,
        label: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum CalloutTone {
    Info,
    Tip,
    Warning,
    Danger,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum PageLayout {
    Article,
    Split,
    Gallery,
    Sequence,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum NotePage {
    Content {
        id: PageId,
        title: String,
        layout: PageLayout,
        blocks: Vec<ContentBlock>,
    },
    Extension {
        id: PageId,
        title: String,
        extension_id: String,
        fallback_markdown: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: NoteId,
    pub pack_id: PackId,
    pub title: String,
    pub note_type_id: NoteTypeId,
    pub fields: BTreeMap<String, FieldValue>,
    pub pages: Vec<NotePage>,
    pub tags: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SubsetMember {
    pub note_id: NoteId,
    pub order: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Subset {
    pub id: SubsetId,
    pub pack_id: PackId,
    pub anchor_note_id: NoteId,
    pub members: Vec<SubsetMember>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Relation {
    pub id: RelationId,
    pub pack_id: PackId,
    pub kind_id: RelationKindId,
    pub source_id: NoteId,
    pub target_id: NoteId,
    pub properties: BTreeMap<String, FieldValue>,
    pub relation_layer_ids: Vec<RelationLayerId>,
    pub group_ids: Vec<RelationGroupId>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    pub code: String,
    pub message: String,
    pub entity_id: Option<String>,
    pub file: Option<String>,
    pub line: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type, thiserror::Error)]
#[serde(tag = "code", rename_all = "camelCase")]
pub enum AppFailure {
    #[error("Validation failed")]
    Validation { issues: Vec<Diagnostic> },
    #[error("The document changed; merge before saving")]
    Conflict {
        current_revision: String,
        conflict_id: String,
    },
    #[error("Not found: {entity_id}")]
    NotFound { entity_id: String },
    #[error("{operation}")]
    Io { operation: String, retryable: bool },
    #[error("Unsupported format: {format_version}")]
    UnsupportedFormat { format_version: String },
}

/// Check a containment DAG while allowing several incoming memberships.
pub fn validate_subsets(
    pack: &PackId,
    notes: &BTreeSet<NoteId>,
    subsets: &[Subset],
) -> Result<(), AppFailure> {
    let mut anchors = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut graph: BTreeMap<&NoteId, Vec<&NoteId>> = BTreeMap::new();
    for subset in subsets {
        if &subset.pack_id != pack
            || !notes.contains(&subset.anchor_note_id)
            || !anchors.insert(&subset.anchor_note_id)
            || !ids.insert(&subset.id)
        {
            return Err(invalid("invalid_subset", &subset.id.0));
        }
        let mut members = BTreeSet::new();
        for member in &subset.members {
            if !notes.contains(&member.note_id) || !members.insert(&member.note_id) {
                return Err(invalid("invalid_subset_member", &member.note_id.0));
            }
            graph
                .entry(&subset.anchor_note_id)
                .or_default()
                .push(&member.note_id);
        }
    }
    fn visit<'a>(
        node: &'a NoteId,
        graph: &BTreeMap<&'a NoteId, Vec<&'a NoteId>>,
        active: &mut BTreeSet<&'a NoteId>,
        done: &mut BTreeSet<&'a NoteId>,
    ) -> bool {
        if done.contains(node) {
            return true;
        }
        if !active.insert(node) {
            return false;
        }
        if let Some(children) = graph.get(node) {
            for child in children {
                if !visit(child, graph, active, done) {
                    return false;
                }
            }
        }
        active.remove(node);
        done.insert(node);
        true
    }
    let mut active = BTreeSet::new();
    let mut done = BTreeSet::new();
    for node in graph.keys() {
        if !visit(node, &graph, &mut active, &mut done) {
            return Err(invalid("containment_cycle", &node.0));
        }
    }
    Ok(())
}

fn invalid(code: &str, id: &str) -> AppFailure {
    AppFailure::Validation {
        issues: vec![Diagnostic {
            code: code.into(),
            message: format!("{code}: {id}"),
            entity_id: Some(id.into()),
            file: None,
            line: None,
        }],
    }
}

pub fn validate_pages(
    pages: &[NotePage],
    notes: &BTreeSet<String>,
    assets: &BTreeSet<String>,
    kinds: &BTreeSet<String>,
) -> Result<(), AppFailure> {
    let mut page_ids = BTreeSet::new();
    let mut block_ids = BTreeSet::new();
    for page in pages {
        let (id, blocks) = match page {
            NotePage::Content { id, blocks, .. } => (id, blocks.as_slice()),
            NotePage::Extension { id, .. } => (id, &[][..]),
        };
        if id.0.is_empty() || !page_ids.insert(&id.0) {
            return Err(invalid("duplicate_page_id", &id.0));
        }
        for block in blocks {
            let id = match block {
                ContentBlock::Markdown { id, .. }
                | ContentBlock::Field { id, .. }
                | ContentBlock::Code { id, .. }
                | ContentBlock::Callout { id, .. } => id,
                ContentBlock::Image { id, asset_id, .. }
                | ContentBlock::Audio { id, asset_id }
                | ContentBlock::Video { id, asset_id } => {
                    if !assets.contains(&asset_id.0) {
                        return Err(invalid("missing_asset", &asset_id.0));
                    }
                    id
                }
                ContentBlock::NoteLink { id, note_id, .. } => {
                    if !notes.contains(&note_id.0) {
                        return Err(invalid("missing_note_link", &note_id.0));
                    }
                    id
                }
                ContentBlock::Relations { id, kind_ids } => {
                    if let Some(kind) = kind_ids.iter().find(|id| !kinds.contains(&id.0)) {
                        return Err(invalid("missing_relation_kind", &kind.0));
                    }
                    id
                }
            };
            if id.0.is_empty() || !block_ids.insert(&id.0) {
                return Err(invalid("duplicate_block_id", &id.0));
            }
        }
    }
    Ok(())
}

/// Length-prefixed namespaces prevent separator collisions between pack/local IDs.
pub fn scoped_id(pack: &str, kind: &str, local: &str) -> String {
    format!("{}:{}:{}:{}:{}", pack.len(), pack, kind.len(), kind, local)
}

pub fn local_id(pack: &str, kind: &str, id: &str) -> String {
    id.strip_prefix(&scoped_id(pack, kind, ""))
        .unwrap_or(id)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn subset(anchor: &str, children: &[&str]) -> Subset {
        Subset {
            id: SubsetId(anchor.into()),
            pack_id: PackId("p".into()),
            anchor_note_id: NoteId(anchor.into()),
            members: children
                .iter()
                .enumerate()
                .map(|(order, id)| SubsetMember {
                    note_id: NoteId((*id).into()),
                    order: order as i32,
                })
                .collect(),
        }
    }
    #[test]
    fn overlapping_dag_is_valid_but_cycle_is_not() {
        let notes = ["a", "b", "c"]
            .map(|s| NoteId(s.into()))
            .into_iter()
            .collect();
        assert!(validate_subsets(
            &PackId("p".into()),
            &notes,
            &[subset("a", &["c"]), subset("b", &["c"])]
        )
        .is_ok());
        assert!(validate_subsets(
            &PackId("p".into()),
            &notes,
            &[subset("a", &["b"]), subset("b", &["a"])]
        )
        .is_err());
    }
    #[test]
    fn pack_namespaces_do_not_collide() {
        assert_ne!(scoped_id("a:b", "note", "c"), scoped_id("a", "note", "b:c"));
    }

    #[test]
    fn hierarchy_computes_children_and_minimum_dag_depth() {
        let ids = vec!["root".into(), "a".into(), "b".into(), "shared".into()];
        let mut parents = BTreeMap::new();
        parents.insert("a".into(), vec!["root".into()]);
        parents.insert("shared".into(), vec!["a".into(), "b".into()]);
        let (children, depths) = compute_node_hierarchy(&ids, &parents);
        assert_eq!(depths["root"], 0);
        assert_eq!(depths["b"], 0);
        assert_eq!(depths["a"], 1);
        assert_eq!(depths["shared"], 1);
        assert_eq!(children["root"], vec!["a".to_string()]);
        assert_eq!(children["a"], vec!["shared".to_string()]);
        assert_eq!(children["b"], vec!["shared".to_string()]);
    }

    #[test]
    fn perspective_style_parses_typed_defaults_and_overrides() {
        let style = resolve_perspective_style(
            "pack:register",
            r##"{"edge_style":{"color":"#5DE8F5","shape":"wave","width":3}}"##,
            "Semantic",
            "{}",
        );
        assert_eq!(style.color, "#5DE8F5");
        assert_eq!(style.shape, EdgeShape::Wave);
        assert_eq!(style.width, 3.0);
        assert_eq!(style.dash_size, 0.52);
    }
}
