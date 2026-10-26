use serde::{Deserialize, Serialize};
use serde_json::Value;
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DomainPackV2 {
    pub version: String,
    pub world: PackWorldV2,
    #[serde(default)]
    pub note_types: Vec<PackNoteTypeV2>,
    #[serde(default)]
    pub relation_kinds: Vec<PackRelationKindV2>,
    pub layers: Vec<PackLayerV2>,
    #[serde(default)]
    pub connection_layers: Vec<PackConnectionLayerV2>,
    pub nodes: Vec<PackNodeV2>,
    #[serde(default)]
    pub edges: Vec<PackEdgeV2>,
    #[serde(default)]
    pub subsets: Vec<PackSubset>,
    #[serde(default)]
    pub relation_groups: Vec<PackRelationGroup>,
    #[serde(default)]
    pub assets: Vec<PackAsset>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PackAsset {
    pub id: String,
    pub mime: String,
    pub data_base64: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PackSubset {
    pub id: String,
    pub anchor_note_id: String,
    pub members: Vec<String>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PackRelationGroup {
    pub id: String,
    pub name: String,
    pub relations: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PackNoteTypeV2 {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub base_note_type_id: Option<String>,
    #[serde(default)]
    pub fields: Vec<String>,
    #[serde(default)]
    pub schema_json: Value,
    #[serde(default)]
    pub layout_json: Value,
    #[serde(default)]
    pub metadata: Value,
    #[serde(default)]
    pub is_default: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PackWorldV2 {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub layout: Value,
    #[serde(default)]
    pub metadata: Value,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PackRelationKindV2 {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub directed: bool,
    #[serde(default = "default_weight")]
    pub default_weight: f64,
    #[serde(default)]
    pub metadata: Value,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PackLayerV2 {
    pub id: String,
    pub name: String,
    pub display_order: i32,
    #[serde(default)]
    pub node_filter: Value,
    #[serde(default)]
    pub edge_filter: Value,
    #[serde(default)]
    pub metadata: Value,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PackConnectionLayerV2 {
    pub id: String,
    pub name: String,
    pub display_order: i32,
    #[serde(default)]
    pub metadata: Value,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PackNodeV2 {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub parent_node_id: Option<String>,
    pub node_type: String,
    #[serde(default)]
    pub note_type_id: Option<String>,
    #[serde(default)]
    pub note_fields: Value,
    pub content_data: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_weight")]
    pub weight: f64,
    pub position: Option<PackNodePositionV2>,
    #[serde(default)]
    pub layer_membership: Vec<String>,
    #[serde(default)]
    pub sublayer_nodes: Vec<PackNodeV2>,
    #[serde(default)]
    pub metadata: Value,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PackNodePositionV2 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PackEdgeV2 {
    pub id: String,
    pub source_id: String,
    pub target_id: String,
    pub relation_id: String,
    pub edge_type: Option<String>,
    pub weight: Option<f64>,
    #[serde(default)]
    pub connection_layer_membership: Vec<String>,
    #[serde(default)]
    pub metadata: Value,
}

fn default_weight() -> f64 {
    1.0
}

/// Canonicalize legacy nesting before persistence or revision comparison.
/// Explicit anchored subsets take precedence, while legacy children are added
/// once. Labels never participate in identity reconciliation.
pub fn normalize(mut pack: DomainPackV2) -> DomainPackV2 {
    fn flatten(nodes: Vec<PackNodeV2>, parent: Option<&str>, out: &mut Vec<PackNodeV2>) {
        for mut node in nodes {
            if node.parent_node_id.is_none() {
                node.parent_node_id = parent.map(str::to_owned);
            }
            let children = std::mem::take(&mut node.sublayer_nodes);
            let id = node.id.clone();
            out.push(node);
            flatten(children, Some(&id), out);
        }
    }
    let mut nodes = Vec::new();
    flatten(std::mem::take(&mut pack.nodes), None, &mut nodes);
    for node in &mut nodes {
        if let Some(parent) = node.parent_node_id.take() {
            if !pack.subsets.iter().any(|s| s.anchor_note_id == parent) {
                pack.subsets.push(PackSubset {
                    id: parent.clone(),
                    anchor_note_id: parent.clone(),
                    members: vec![],
                });
            }
            let subset = pack
                .subsets
                .iter_mut()
                .find(|s| s.anchor_note_id == parent)
                .unwrap();
            if !subset.members.contains(&node.id) {
                subset.members.push(node.id.clone());
            }
        }
        if node.layer_membership.is_empty() {
            if let Some(layer) = pack.layers.first() {
                node.layer_membership.push(layer.id.clone());
            }
        }
        if node.note_fields.is_null() {
            node.note_fields = serde_json::json!({});
        }
        if node.metadata.is_null() {
            node.metadata = serde_json::json!({});
        }
    }
    pack.nodes = nodes;
    pack.version = "3".into();
    pack
}

pub fn map_page_references(
    metadata: &mut Value,
    mut note: impl FnMut(&str) -> String,
    mut kind: impl FnMut(&str) -> String,
) {
    if let Some(pages) = metadata.get_mut("pages").and_then(Value::as_array_mut) {
        for page in pages {
            if let Some(blocks) = page.get_mut("blocks").and_then(Value::as_array_mut) {
                for block in blocks {
                    if block["kind"] == "noteLink" {
                        if let Some(id) = block["note_id"].as_str() {
                            block["note_id"] = Value::String(note(id));
                        }
                    }
                    if block["kind"] == "relations" {
                        if let Some(ids) = block["kind_ids"].as_array_mut() {
                            for id in ids {
                                if let Some(old) = id.as_str() {
                                    *id = Value::String(kind(old));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
