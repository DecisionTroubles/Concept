use concept_domain::{NotePage, PerspectiveLayoutMode, PerspectiveStyle};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceStatus {
    pub pack_id: String,
    pub pack_name: String,
    pub revision_id: String,
    pub note_count: usize,
    pub edge_count: usize,
    pub perspective_count: usize,
    pub max_depth: u32,
    pub roots: Vec<LevelSummary>,
    pub perspectives: Vec<PerspectiveInfo>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackSummary {
    pub id: String,
    pub name: String,
    pub is_active: bool,
    pub note_count: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LevelSummary {
    pub id: String,
    pub title: String,
    pub depth: u32,
    pub child_count: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LevelTreeNode {
    pub id: String,
    pub title: String,
    pub depth: u32,
    pub summary: String,
    pub tags: Vec<String>,
    pub parent_ids: Vec<String>,
    pub connection_count: usize,
    pub children: Vec<LevelTreeNode>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerspectiveInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub display_order: i32,
    pub layout_mode: PerspectiveLayoutMode,
    pub style: PerspectiveStyle,
    pub edge_count: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteConnectionDetail {
    pub edge_id: String,
    pub target_id: String,
    pub target_title: String,
    pub outgoing: bool,
    pub directed: bool,
    pub edge_type: String,
    pub relation_id: Option<String>,
    pub perspective_ids: Vec<String>,
    pub rationale: Option<String>,
    pub weight: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteDetail {
    pub id: String,
    pub pack_id: String,
    pub title: String,
    pub depth: u32,
    pub parent_ids: Vec<String>,
    pub child_ids: Vec<String>,
    pub tags: Vec<String>,
    pub fields: BTreeMap<String, String>,
    pub content: Option<String>,
    pub pages: Vec<NotePage>,
    pub connections: Vec<NoteConnectionDetail>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteSearchHit {
    pub id: String,
    pub title: String,
    pub depth: u32,
    pub summary: String,
    pub tags: Vec<String>,
    pub parent_ids: Vec<String>,
    pub child_count: usize,
    pub connection_count: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerspectiveQueryResult {
    pub perspective: PerspectiveInfo,
    pub nodes: Vec<NoteSearchHit>,
    pub relations: Vec<PerspectiveRelationItem>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerspectiveRelationItem {
    pub edge_id: String,
    pub source_id: String,
    pub source_title: String,
    pub target_id: String,
    pub target_title: String,
    pub directed: bool,
    pub edge_type: String,
    pub weight: f64,
    pub rationale: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RevisionInfo {
    pub id: String,
    pub label: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertNoteInput {
    pub id: Option<String>,
    pub title: String,
    pub summary: Option<String>,
    pub markdown: Option<String>,
    pub tags: Option<Vec<String>>,
    pub parent_ids: Option<Vec<String>>,
    pub fields: Option<BTreeMap<String, String>>,
    pub pages: Option<Vec<NotePage>>,
    pub layer_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertPerspectiveInput {
    pub id: Option<String>,
    pub name: String,
    pub description: Option<String>,
    pub display_order: Option<i32>,
    pub layout_mode: Option<PerspectiveLayoutMode>,
    pub style: Option<PerspectiveStyle>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectNotesInput {
    pub source_id: String,
    pub target_id: String,
    pub perspective_id: Option<String>,
    pub edge_type: Option<String>,
    pub relation_id: Option<String>,
    pub directed: Option<bool>,
    pub weight: Option<f64>,
    pub rationale: Option<String>,
}
