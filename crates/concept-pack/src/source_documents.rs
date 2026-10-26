use crate::error::AppError;
use concept_domain::runtime::DomainPackV2;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

fn without_null(value: Value) -> Value {
    match value {
        Value::Object(object) => Value::Object(
            object
                .into_iter()
                .filter(|(_, v)| !v.is_null())
                .map(|(k, v)| (k, without_null(v)))
                .collect(),
        ),
        Value::Array(values) => Value::Array(
            values
                .into_iter()
                .filter(|v| !v.is_null())
                .map(without_null)
                .collect(),
        ),
        value => value,
    }
}
fn toml(value: Value) -> Result<String, AppError> {
    toml::to_string_pretty(&without_null(value)).map_err(|e| AppError::Other(e.to_string()))
}
fn filename(id: &str) -> String {
    if !id.is_empty()
        && id.len() <= 80
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return id.into();
    }
    // Encode rather than interpreting arbitrary IDs as filesystem paths.
    format!("entity-{:x}", Sha256::digest(id.as_bytes()))
}

/// Produce deterministic editable documents. Callers journal writes and preserve
/// unknown existing source keys before replacing any file.
pub fn source_documents(pack: &DomainPackV2) -> Result<BTreeMap<String, String>, AppError> {
    let mut docs = BTreeMap::new();
    let root_notes = pack
        .world
        .metadata
        .get("root_notes")
        .cloned()
        .filter(|v| v.as_array().is_some_and(|a| !a.is_empty()))
        .unwrap_or_else(|| {
            json!(pack
                .nodes
                .iter()
                .filter(|n| !pack.subsets.iter().any(|s| s.members.contains(&n.id)))
                .map(|n| n.id.clone())
                .collect::<Vec<_>>())
        });
    docs.insert("pack.toml".into(),toml(json!({"version":"source-v2","world":{"id":pack.world.id,"name":pack.world.name,"root_notes":root_notes,"default_note_type":pack.note_types.first().map(|t|&t.id),"runtime_metadata":pack.world.metadata},"authoring":{"default_layer":pack.layers.first().map(|l|&l.id)},"layout":pack.world.layout}))?);
    for note_type in &pack.note_types {
        let fields = note_type
            .fields
            .iter()
            .map(|key| json!({"key":key,"label":key,"type":"string","widget":"markdown"}))
            .collect::<Vec<_>>();
        docs.insert(format!("note-types/{}.toml",filename(&note_type.id)),toml(json!({"id":note_type.id,"name":note_type.name,"fields":fields,"schema":note_type.schema_json,"layout":note_type.layout_json,"metadata":note_type.metadata,"is_default":note_type.is_default,"base_note_type_id":note_type.base_note_type_id}))?);
    }
    for layer in &pack.layers {
        docs.insert(format!("layers/{}.toml",filename(&layer.id)),toml(json!({"id":layer.id,"label":layer.name,"display_order":layer.display_order,"runtime_metadata":layer.metadata,"node_filter":layer.node_filter,"edge_filter":layer.edge_filter}))?);
    }
    for layer in &pack.connection_layers {
        docs.insert(format!("relation-layers/{}.toml",filename(&layer.id)),toml(json!({"id":layer.id,"label":layer.name,"display_order":layer.display_order,"runtime_metadata":layer.metadata}))?);
    }
    for relation in &pack.relation_kinds {
        docs.insert(format!("relation-kinds/{}.toml",filename(&relation.id)),toml(json!({"id":relation.id,"label":relation.label,"directed":relation.directed,"default_weight":relation.default_weight,"runtime_metadata":relation.metadata}))?);
    }
    for subset in &pack.subsets {
        docs.insert(
            format!("subsets/{}.toml", filename(&subset.id)),
            toml(json!(subset))?,
        );
    }
    for relation in &pack.edges {
        docs.insert(
            format!("relations/{}.toml", filename(&relation.id)),
            toml(json!(relation))?,
        );
    }
    for group in &pack.relation_groups {
        docs.insert(
            format!("relation-groups/{}.toml", filename(&group.id)),
            toml(json!(group))?,
        );
    }
    for node in &pack.nodes {
        let frontmatter = toml(
            json!({"id":node.id,"title":node.title,"node_type":node.node_type,"note_type":node.note_type_id,"fields":node.note_fields,"tags":node.tags,"layers":node.layer_membership,"pages":node.metadata.get("pages"),"placement":node.position,"weight":node.weight,"runtime_metadata":node.metadata}),
        )?;
        docs.insert(
            format!("notes/{}.md", filename(&node.id)),
            format!(
                "+++\n{frontmatter}+++\n{}",
                node.content_data.clone().unwrap_or_default()
            ),
        );
    }
    Ok(docs)
}
