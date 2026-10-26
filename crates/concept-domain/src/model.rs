use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::{BTreeMap, BTreeSet};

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
}
