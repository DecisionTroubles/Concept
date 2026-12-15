use crate::error::AppError;
use concept_domain::runtime::DomainPackV2;
use serde_json::json;
use std::path::Path;

pub fn create(
    root: &Path,
    id: &str,
    name: &str,
    description: Option<&str>,
    starter: bool,
) -> Result<(), AppError> {
    if root.exists()
        && std::fs::read_dir(root)
            .map_err(|e| AppError::Other(e.to_string()))?
            .next()
            .is_some()
    {
        return Err(AppError::Other(
            "A new pack needs an empty directory".into(),
        ));
    }
    let page = |id: &str, title: &str, text: &str| json!({"kind":"content","id":id,"title":title,"layout":"article","blocks":[{"kind":"markdown","id":format!("{id}-text"),"text":text}]});
    let note = |id: &str, title: &str, pages: serde_json::Value| json!({"id":id,"title":title,"node_type":"concept","note_type_id":"concept-basic","note_fields":{},"content_data":null,"tags":[],"layer_membership":["main"],"metadata":{"pages":pages}});
    let mut nodes=vec![note("welcome",if starter{"Explore ideas"}else{name},json!([page("welcome","Start here","# Explore ideas\n\nThe pack is your world. Its main topics and their children are visible together. Focus a topic to reveal its children immediately.\n\nUse **Enter** to read, **E** to edit, and Back to return along your route." )]))];
    if starter {
        nodes.push(note("explore","Follow connections",json!([page("explore","Follow an idea","# Follow an idea\n\nFocus a topic to see its children. Use the relation panel to combine or isolate different kinds of links. Breadcrumbs and Back preserve your route.")])));
        nodes.push(note("author","Author your notes",json!([page("author","Make it yours","# Make it yours\n\nUse Content to write, Pages to compose a reading experience, and Organization to add children. Save with **Ctrl+S**. Recovery drafts preserve unfinished edits.")])));
        for (id,title,text) in [
            ("topics","Build a topic","A topic is a note with children. Focus it to travel deeper."),
            ("relations","Connect ideas","Relations describe meaning; they never determine containment. Toggle their layers independently."),
            ("pages","Compose pages","A note can have several authored pages, shown one at a time."),
            ("source","Edit source files","Your Markdown and TOML files are an equally supported editing interface."),
            ("nested","Explore deeper","Each child may contain another system. Back restores the path you took."),
        ] { nodes.push(note(id,title,json!([page(id,title,text)]))); }
    }
    let pack:DomainPackV2=serde_json::from_value(json!({
        "version":"3","world":{"id":id,"name":name,"layout":{"mode":"solar"},"metadata":{"description":description.unwrap_or(""),"root_notes":if starter{json!(["welcome","author","explore"])}else{json!(["welcome"])}}},
        "note_types":[{"id":"concept-basic","name":"Note","fields":[],"schema_json":{"version":1,"fields":[]},"layout_json":{"version":1,"pages":[]},"metadata":{},"is_default":true}],
        "layers":[{"id":"main","name":"Main","display_order":0}],"connection_layers":[
            {"id":"links","name":"Concept Connections","display_order":0,"metadata":{"description":"How ideas reinforce or clarify each other across levels.","layout_mode":"cluster","edge_style":{"shape":"arc","arc_height":1.05,"color":"#5DE8F5"}}},
            {"id":"paths","name":"Learning Paths","display_order":1,"metadata":{"description":"Recommended progression from foundations into authoring.","layout_mode":"flow","edge_style":{"shape":"arc","arc_height":1.9,"color":"#E879F9","dash_size":0.52,"gap_size":0.18}}}
        ],
        "relation_kinds":[{"id":"related","label":"Related","directed":false}],"nodes":nodes,"edges":if starter{json!([
            {"id":"topics-relations","source_id":"topics","target_id":"relations","edge_type":"Semantic","relation_id":"related","connection_layer_membership":["links"],"metadata":{"rationale":"Topics organize containment levels, while relations explain cross-cutting meaning."}},
            {"id":"pages-source","source_id":"pages","target_id":"source","edge_type":"Semantic","relation_id":"related","connection_layer_membership":["links"],"metadata":{"rationale":"Authored pages compile cleanly to and from Markdown/TOML source files."}},
            {"id":"explore-author","source_id":"welcome","target_id":"author","edge_type":"Semantic","relation_id":"related","connection_layer_membership":["paths"],"metadata":{"rationale":"Once you grasp the space, author new notes and connect them from any perspective."}}
        ])}else{json!([])},
        "subsets":if starter{json!([
            {"id":"welcome-system","anchor_note_id":"welcome","members":["topics","relations"]},
            {"id":"author-system","anchor_note_id":"author","members":["pages","source"]},
            {"id":"explore-system","anchor_note_id":"explore","members":["relations"]},
            {"id":"topics-system","anchor_note_id":"topics","members":["nested"]}
        ])}else{json!([])}
    })).map_err(|e|AppError::Other(e.to_string()))?;
    for (path, bytes) in crate::source_documents::source_documents(&pack)? {
        crate::writer::atomic_write(&root.join(path), bytes.as_bytes())
            .map_err(|e| AppError::Other(e.to_string()))?;
    }
    let bytes = serde_json::to_vec_pretty(&pack).map_err(|e| AppError::Other(e.to_string()))?;
    crate::writer::atomic_write(&root.join("pack.json"), &bytes)
        .map_err(|e| AppError::Other(e.to_string()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn starter_has_aspects_children_and_styled_relations() {
        let root = std::env::temp_dir().join(format!(
            "concept-starter-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        super::create(&root, "starter", "Starter", None, true).unwrap();
        let (pack, diagnostics) = crate::compile_source_pack_from_path(&root).unwrap();
        assert!(!diagnostics.has_errors());
        assert_eq!(
            pack.world.metadata["root_notes"].as_array().unwrap().len(),
            3
        );
        assert_eq!(pack.nodes.len(), 8);
        assert_eq!(pack.subsets.len(), 4);
        assert_eq!(pack.edges.len(), 3);
        assert_eq!(pack.edges[0].connection_layer_membership.len(), 1);
        assert_eq!(pack.connection_layers.len(), 2);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
