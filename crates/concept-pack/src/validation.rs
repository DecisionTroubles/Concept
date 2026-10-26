use crate::{
    diagnostics::{diagnostic, SourcePackDiagnostics},
    error::AppError,
};
use concept_domain::{runtime::*, NoteId, PackId, Subset, SubsetId, SubsetMember};
use std::collections::{BTreeMap, BTreeSet};

pub fn parse_runtime(raw: &str) -> Result<DomainPackV2, AppError> {
    if raw.len() > 128 * 1024 * 1024 {
        return Err(AppError::Other("Runtime pack exceeds 128 MiB".into()));
    }
    let pack: DomainPackV2 = serde_json::from_str(raw)
        .map_err(|e| AppError::Other(format!("Invalid runtime pack: {e}")))?;
    let diagnostics = validate_runtime(&pack);
    if diagnostics.has_errors() {
        return Err(AppError::Other(
            diagnostics
                .diagnostics
                .iter()
                .map(|d| d.message.clone())
                .collect::<Vec<_>>()
                .join("; "),
        ));
    }
    Ok(pack)
}

pub fn validate_runtime(pack: &DomainPackV2) -> SourcePackDiagnostics {
    use base64::Engine;
    let mut result = SourcePackDiagnostics::new();
    let mut error = |code: &str, message: String| {
        result.push(diagnostic("error", code, message, None, None, None, None))
    };
    if !matches!(pack.version.as_str(), "2" | "3") {
        error(
            "unsupported_runtime_version",
            format!("Unsupported runtime version {}", pack.version),
        );
    }
    if pack.world.id.trim().is_empty() || pack.world.name.trim().is_empty() {
        error(
            "invalid_world",
            "Pack identity and name are required".into(),
        );
    }
    fn flatten<'a>(
        nodes: &'a [PackNodeV2],
        parent: Option<&'a str>,
        out: &mut Vec<(&'a PackNodeV2, Option<&'a str>)>,
    ) {
        for node in nodes {
            out.push((node, node.parent_node_id.as_deref().or(parent)));
            flatten(&node.sublayer_nodes, Some(&node.id), out)
        }
    }
    let mut nodes = Vec::new();
    flatten(&pack.nodes, None, &mut nodes);
    if nodes.len() > 50000 || pack.edges.len() > 500000 {
        error(
            "pack_size_limit",
            "Pack exceeds 50,000 notes or 500,000 relations".into(),
        );
    }
    let node_ids: BTreeSet<_> = nodes.iter().map(|(n, _)| n.id.clone()).collect();
    if node_ids.len() != nodes.len() {
        error("duplicate_note_id", "Duplicate note identity".into());
    }
    let layer_ids: BTreeSet<_> = pack.layers.iter().map(|l| l.id.clone()).collect();
    let overlay_ids: BTreeSet<_> = pack
        .connection_layers
        .iter()
        .map(|l| l.id.clone())
        .collect();
    let type_ids: BTreeSet<_> = pack.note_types.iter().map(|t| t.id.clone()).collect();
    let kind_ids: BTreeSet<_> = pack.relation_kinds.iter().map(|r| r.id.clone()).collect();
    let edge_ids: BTreeSet<_> = pack.edges.iter().map(|e| e.id.clone()).collect();
    if layer_ids.is_empty() || overlay_ids.is_empty() {
        error(
            "missing_layers",
            "At least one note layer and relation layer are required".into(),
        );
    }
    if layer_ids.len() != pack.layers.len()
        || overlay_ids.len() != pack.connection_layers.len()
        || type_ids.len() != pack.note_types.len()
        || kind_ids.len() != pack.relation_kinds.len()
        || edge_ids.len() != pack.edges.len()
    {
        error(
            "duplicate_identity",
            "Duplicate schema, layer, relation kind or relation identity".into(),
        );
    }
    let mut parents: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut asset_ids = BTreeSet::new();
    let mut asset_bytes = 0usize;
    for asset in &pack.assets {
        if asset.id.is_empty()
            || asset.id.contains(['/', '\\', ':'])
            || asset.id == ".."
            || !asset_ids.insert(asset.id.clone())
        {
            error(
                "invalid_asset_id",
                format!("Invalid or duplicate asset {}", asset.id),
            );
        }
        match base64::engine::general_purpose::STANDARD.decode(&asset.data_base64) {
            Ok(bytes) => {
                asset_bytes += bytes.len();
                if bytes.len() > 32 * 1024 * 1024
                    || crate::assets::media_type(&bytes).is_none_or(|(mime, _)| mime != asset.mime)
                {
                    error(
                        "invalid_media",
                        format!("Unsupported or oversized media {}", asset.id),
                    );
                }
            }
            Err(_) => error(
                "invalid_media",
                format!("Invalid media encoding {}", asset.id),
            ),
        }
    }
    if asset_bytes > 64 * 1024 * 1024 {
        error("asset_budget", "Pack media exceeds 64 MiB".into());
    }
    for (node, parent) in &nodes {
        if node.id.is_empty() || node.title.trim().is_empty() || !node.weight.is_finite() {
            error("invalid_note", format!("Invalid note {}", node.id));
        }
        if let Some(position) = &node.position {
            if !position.x.is_finite() || !position.y.is_finite() || !position.z.is_finite() {
                error(
                    "invalid_position",
                    format!("Invalid position for {}", node.id),
                );
            }
        }
        if node
            .layer_membership
            .iter()
            .any(|id| !layer_ids.contains(id))
        {
            error(
                "missing_layer",
                format!("Note {} references a missing layer", node.id),
            );
        }
        if node
            .note_type_id
            .as_ref()
            .is_some_and(|id| !type_ids.contains(id))
        {
            error(
                "missing_note_type",
                format!("Note {} references a missing note type", node.id),
            );
        }
        if !node.note_fields.is_null()
            && node
                .note_fields
                .as_object()
                .is_none_or(|fields| fields.values().any(|v| !v.is_string()))
        {
            error(
                "invalid_fields",
                format!("Note {} has invalid legacy field values", node.id),
            );
        }
        if let Some(parent) = parent {
            parents
                .entry((*parent).into())
                .or_default()
                .push(node.id.clone());
        }
        if let Some(pages) = node.metadata.get("pages") {
            match serde_json::from_value::<Vec<concept_domain::NotePage>>(pages.clone()) {
                Ok(pages) => {
                    if let Err(cause) =
                        concept_domain::validate_pages(&pages, &node_ids, &asset_ids, &kind_ids)
                    {
                        error("invalid_pages", format!("Note {}: {cause}", node.id));
                    }
                }
                Err(cause) => error(
                    "invalid_pages",
                    format!("Note {} contains invalid pages: {cause}", node.id),
                ),
            }
        }
    }
    let mut subsets: Vec<_> = pack
        .subsets
        .iter()
        .map(|s| Subset {
            id: SubsetId(s.id.clone()),
            pack_id: PackId(pack.world.id.clone()),
            anchor_note_id: NoteId(s.anchor_note_id.clone()),
            members: s
                .members
                .iter()
                .enumerate()
                .map(|(i, id)| SubsetMember {
                    note_id: NoteId(id.clone()),
                    order: i as i32,
                })
                .collect(),
        })
        .collect();
    for (parent, members) in parents {
        if let Some(subset) = subsets.iter_mut().find(|s| s.anchor_note_id.0 == parent) {
            for member in members {
                if !subset.members.iter().any(|m| m.note_id.0 == member) {
                    subset.members.push(SubsetMember {
                        note_id: NoteId(member),
                        order: 0,
                    });
                }
            }
        } else {
            subsets.push(Subset {
                id: SubsetId(format!("legacy:{parent}")),
                pack_id: PackId(pack.world.id.clone()),
                anchor_note_id: NoteId(parent),
                members: members
                    .into_iter()
                    .enumerate()
                    .map(|(i, id)| SubsetMember {
                        note_id: NoteId(id),
                        order: i as i32,
                    })
                    .collect(),
            });
        }
    }
    if let Err(cause) = concept_domain::validate_subsets(
        &PackId(pack.world.id.clone()),
        &node_ids.iter().cloned().map(NoteId).collect(),
        &subsets,
    ) {
        error("invalid_containment", cause.to_string());
    }
    for edge in &pack.edges {
        if !node_ids.contains(&edge.source_id)
            || !node_ids.contains(&edge.target_id)
            || !kind_ids.contains(&edge.relation_id)
            || edge
                .connection_layer_membership
                .iter()
                .any(|id| !overlay_ids.contains(id))
            || edge.weight.is_some_and(|v| !v.is_finite())
        {
            error(
                "invalid_relation",
                format!("Relation {} contains invalid references or weight", edge.id),
            );
        }
    }
    for group in &pack.relation_groups {
        if group.relations.iter().any(|id| !edge_ids.contains(id)) {
            error(
                "invalid_relation_group",
                format!("Relation group {} references a missing relation", group.id),
            );
        }
    }
    for note_type in &pack.note_types {
        let mut seen = BTreeSet::new();
        let mut current = Some(&note_type.id);
        while let Some(id) = current {
            if !seen.insert(id) {
                error(
                    "note_type_cycle",
                    format!("Note type cycle at {}", note_type.id),
                );
                break;
            }
            let Some(next) = pack.note_types.iter().find(|t| &t.id == id) else {
                error(
                    "missing_base_note_type",
                    format!("Missing base note type {id}"),
                );
                break;
            };
            current = next.base_note_type_id.as_ref();
        }
    }
    result
}
