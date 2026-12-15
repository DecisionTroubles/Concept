use concept_workspace::models::{ConnectNotesInput, UpsertNoteInput, UpsertPerspectiveInput};
use concept_workspace::{Workspace, WorkspaceError};
use serde_json::{json, Value};

pub struct McpServer {
    workspace: Workspace,
}

impl McpServer {
    pub fn new(workspace: Workspace) -> Self {
        Self { workspace }
    }

    /// Process a single JSON-RPC 2.0 request line. Returns `None` for notifications.
    pub fn handle_line(&self, line: &str) -> Option<Value> {
        let parsed: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(err) => {
                return Some(json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": { "code": -32700, "message": format!("Parse error: {err}") }
                }));
            }
        };

        let id = parsed.get("id").cloned();
        let method = parsed.get("method").and_then(Value::as_str).unwrap_or("");
        let params = parsed.get("params").cloned().unwrap_or_else(|| json!({}));

        // JSON-RPC notifications have no `id` and expect no response.
        if id.is_none() || method.starts_with("notifications/") {
            return None;
        }
        let id = id.unwrap_or(Value::Null);

        let result = match method {
            "initialize" => Ok(json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {
                    "tools": { "listChanged": false },
                    "resources": { "subscribe": false, "listChanged": false }
                },
                "serverInfo": {
                    "name": "concept-mcp",
                    "version": env!("CARGO_PKG_VERSION")
                },
                "instructions": "Concept knowledge workspace MCP. Organize notes into nested levels (parent/child DAGs) and connect them through named perspectives with explicit rationales. Every mutation creates an atomic revision."
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tool_definitions() })),
            "tools/call" => self.call_tool(params),
            "resources/list" => Ok(json!({ "resources": resource_definitions() })),
            "resources/read" => self.read_resource(params),
            _ => Err((-32601, format!("Method not found: {method}"))),
        };

        Some(match result {
            Ok(res) => json!({ "jsonrpc": "2.0", "id": id, "result": res }),
            Err((code, message)) => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": code, "message": message }
            }),
        })
    }

    fn call_tool(&self, params: Value) -> Result<Value, (i32, String)> {
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .ok_or((-32602, "Missing tool name".to_string()))?;
        let args = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));

        let outcome = self.dispatch_tool(name, args);
        match outcome {
            Ok(data) => {
                let pretty = serde_json::to_string_pretty(&data).unwrap_or_default();
                Ok(json!({
                    "content": [{ "type": "text", "text": pretty }],
                    "structuredContent": data,
                    "isError": false
                }))
            }
            Err(err) => Ok(json!({
                "content": [{ "type": "text", "text": err.to_string() }],
                "isError": true
            })),
        }
    }

    fn dispatch_tool(&self, name: &str, args: Value) -> Result<Value, WorkspaceError> {
        match name {
            "workspace_status" => Ok(json!(self.workspace.status()?)),
            "list_packs" => Ok(json!(self.workspace.list_packs()?)),
            "select_pack" => {
                let pack_id = req_str(&args, "packId")?;
                Ok(json!(self.workspace.select_pack(pack_id)?))
            }
            "create_pack" => {
                let id = args.get("id").and_then(Value::as_str);
                let name = req_str(&args, "name")?;
                let description = args.get("description").and_then(Value::as_str);
                let starter = args
                    .get("starter")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                let created_id = self.workspace.create_pack(id, name, description, starter)?;
                Ok(json!({ "packId": created_id, "status": self.workspace.status()? }))
            }
            "get_level_tree" => {
                let root_id = args.get("rootId").and_then(Value::as_str);
                let max_depth = args
                    .get("maxDepth")
                    .and_then(Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok());
                Ok(json!(self.workspace.get_level_tree(root_id, max_depth)?))
            }
            "search_notes" => {
                let query = args.get("query").and_then(Value::as_str).unwrap_or("");
                let perspective_id = args.get("perspectiveId").and_then(Value::as_str);
                let depth = args
                    .get("depth")
                    .and_then(Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok());
                let limit = args
                    .get("limit")
                    .and_then(Value::as_u64)
                    .and_then(|v| usize::try_from(v).ok())
                    .unwrap_or(50)
                    .clamp(1, 200);
                Ok(json!(self.workspace.search_notes(
                    query,
                    perspective_id,
                    depth,
                    limit
                )?))
            }
            "get_note" => {
                let id = req_str(&args, "id")?;
                Ok(json!(self.workspace.get_note(id)?))
            }
            "upsert_note" => {
                let input: UpsertNoteInput = serde_json::from_value(args)
                    .map_err(|e| WorkspaceError::Validation(e.to_string()))?;
                Ok(json!(self.workspace.upsert_note(input)?))
            }
            "set_level_children" => {
                let anchor_id = req_str(&args, "anchorId")?;
                let child_ids: Vec<String> = args
                    .get("childIds")
                    .cloned()
                    .ok_or_else(|| WorkspaceError::Validation("Missing childIds".into()))
                    .and_then(|v| {
                        serde_json::from_value(v)
                            .map_err(|e| WorkspaceError::Validation(e.to_string()))
                    })?;
                Ok(json!(self
                    .workspace
                    .set_level_children(anchor_id, child_ids)?))
            }
            "delete_note" => {
                let id = req_str(&args, "id")?;
                Ok(json!(self.workspace.delete_note(id)?))
            }
            "list_perspectives" => Ok(json!(self.workspace.list_perspectives()?)),
            "upsert_perspective" => {
                let input: UpsertPerspectiveInput = serde_json::from_value(args)
                    .map_err(|e| WorkspaceError::Validation(e.to_string()))?;
                Ok(json!(self.workspace.upsert_perspective(input)?))
            }
            "connect_notes" => {
                let input: ConnectNotesInput = serde_json::from_value(args)
                    .map_err(|e| WorkspaceError::Validation(e.to_string()))?;
                Ok(json!(self.workspace.connect_notes(input)?))
            }
            "disconnect_notes" => {
                let edge_id = req_str(&args, "edgeId")?;
                Ok(json!(self.workspace.disconnect_notes(edge_id)?))
            }
            "query_perspective" => {
                let perspective_id = req_str(&args, "perspectiveId")?;
                let focus_note_id = args.get("focusNoteId").and_then(Value::as_str);
                Ok(json!(self
                    .workspace
                    .query_perspective(perspective_id, focus_note_id)?))
            }
            "history_list" => Ok(json!(self.workspace.history_list()?)),
            "create_checkpoint" => {
                let label = req_str(&args, "label")?;
                Ok(json!(self.workspace.create_checkpoint(label)?))
            }
            "restore_revision" => {
                let revision_id = req_str(&args, "revisionId")?;
                let expected_revision = req_str(&args, "expectedRevision")?;
                Ok(json!(self
                    .workspace
                    .restore_revision(revision_id, expected_revision)?))
            }
            other => Err(WorkspaceError::NotFound(format!("Unknown tool '{other}'"))),
        }
    }

    fn read_resource(&self, params: Value) -> Result<Value, (i32, String)> {
        let uri = params
            .get("uri")
            .and_then(Value::as_str)
            .ok_or((-32602, "Missing resource uri".to_string()))?;
        let text = match uri {
            "concept://workspace/status" => {
                serde_json::to_string_pretty(&self.workspace.status().map_err(to_rpc_err)?)
            }
            "concept://workspace/levels" => serde_json::to_string_pretty(
                &self.workspace.get_level_tree(None, None).map_err(to_rpc_err)?,
            ),
            "concept://workspace/perspectives" => {
                serde_json::to_string_pretty(&self.workspace.list_perspectives().map_err(to_rpc_err)?)
            }
            _ => return Err((-32602, format!("Unknown resource URI: {uri}"))),
        }
        .map_err(|e| (-32603, e.to_string()))?;

        Ok(json!({
            "contents": [{
                "uri": uri,
                "mimeType": "application/json",
                "text": text
            }]
        }))
    }
}

fn req_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, WorkspaceError> {
    args.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| WorkspaceError::Validation(format!("Missing required string '{key}'")))
}

fn to_rpc_err(err: WorkspaceError) -> (i32, String) {
    (-32000, err.to_string())
}

fn resource_definitions() -> Vec<Value> {
    vec![
        json!({
            "uri": "concept://workspace/status",
            "name": "Active workspace status",
            "description": "Active pack, revision head, level roots, and perspectives.",
            "mimeType": "application/json"
        }),
        json!({
            "uri": "concept://workspace/levels",
            "name": "Knowledge level hierarchy",
            "description": "Nested level tree of notes in the active pack.",
            "mimeType": "application/json"
        }),
        json!({
            "uri": "concept://workspace/perspectives",
            "name": "Configured perspectives",
            "description": "Named relational lenses with layout mode and visual style.",
            "mimeType": "application/json"
        }),
    ]
}

fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "name": "workspace_status",
            "description": "Inspect the active knowledge pack, revision ID, depth summary, root levels, and perspectives.",
            "inputSchema": { "type": "object", "properties": {} }
        }),
        json!({
            "name": "list_packs",
            "description": "List all knowledge packs stored in the workspace.",
            "inputSchema": { "type": "object", "properties": {} }
        }),
        json!({
            "name": "select_pack",
            "description": "Switch the active knowledge pack without modifying any data.",
            "inputSchema": {
                "type": "object",
                "required": ["packId"],
                "properties": { "packId": { "type": "string" } }
            }
        }),
        json!({
            "name": "create_pack",
            "description": "Create a new independent knowledge pack and select it.",
            "inputSchema": {
                "type": "object",
                "required": ["name"],
                "properties": {
                    "id": { "type": "string" },
                    "name": { "type": "string" },
                    "description": { "type": "string" },
                    "starter": { "type": "boolean" }
                }
            }
        }),
        json!({
            "name": "get_level_tree",
            "description": "Read the hierarchical knowledge tree organized by depth levels.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "rootId": { "type": "string", "description": "Optional root note ID to scope subtree." },
                    "maxDepth": { "type": "integer", "minimum": 0 }
                }
            }
        }),
        json!({
            "name": "search_notes",
            "description": "Search notes by keyword, optional perspective filter, or optional level depth.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "perspectiveId": { "type": "string" },
                    "depth": { "type": "integer", "minimum": 0 },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200 }
                }
            }
        }),
        json!({
            "name": "get_note",
            "description": "Read full note content, pages, parent/child levels, and perspective-annotated connections.",
            "inputSchema": {
                "type": "object",
                "required": ["id"],
                "properties": { "id": { "type": "string" } }
            }
        }),
        json!({
            "name": "upsert_note",
            "description": "Create or update a knowledge note in an atomic revision. Supports placing it under parentIds levels.",
            "inputSchema": {
                "type": "object",
                "required": ["title"],
                "properties": {
                    "id": { "type": "string", "description": "Optional stable ID; omit to generate one." },
                    "title": { "type": "string" },
                    "summary": { "type": "string" },
                    "markdown": { "type": "string" },
                    "tags": { "type": "array", "items": { "type": "string" } },
                    "parentIds": { "type": "array", "items": { "type": "string" }, "description": "Parent level note IDs (DAG)." },
                    "fields": { "type": "object", "additionalProperties": { "type": "string" } }
                }
            }
        }),
        json!({
            "name": "set_level_children",
            "description": "Set ordered child notes under an anchor note (validates DAG acyclicity).",
            "inputSchema": {
                "type": "object",
                "required": ["anchorId", "childIds"],
                "properties": {
                    "anchorId": { "type": "string" },
                    "childIds": { "type": "array", "items": { "type": "string" } }
                }
            }
        }),
        json!({
            "name": "delete_note",
            "description": "Soft-delete a note and record a recoverable revision.",
            "inputSchema": {
                "type": "object",
                "required": ["id"],
                "properties": { "id": { "type": "string" } }
            }
        }),
        json!({
            "name": "list_perspectives",
            "description": "List all configured perspectives (relational lenses) in the active pack.",
            "inputSchema": { "type": "object", "properties": {} }
        }),
        json!({
            "name": "upsert_perspective",
            "description": "Create or update a named perspective with description, layoutMode (force|flow|cluster|radial), and edge style.",
            "inputSchema": {
                "type": "object",
                "required": ["name"],
                "properties": {
                    "id": { "type": "string" },
                    "name": { "type": "string" },
                    "description": { "type": "string" },
                    "displayOrder": { "type": "integer" },
                    "layoutMode": { "type": "string", "enum": ["force", "flow", "cluster", "radial"] },
                    "style": {
                        "type": "object",
                        "properties": {
                            "color": { "type": "string" },
                            "shape": { "type": "string", "enum": ["straight", "arc", "wave"] },
                            "width": { "type": "number" },
                            "arcHeight": { "type": "number" },
                            "dashSize": { "type": "number" },
                            "gapSize": { "type": "number" },
                            "opacity": { "type": "number" }
                        }
                    }
                }
            }
        }),
        json!({
            "name": "connect_notes",
            "description": "Connect two notes under a specific perspective with relation type and rationale explaining why the link matters.",
            "inputSchema": {
                "type": "object",
                "required": ["sourceId", "targetId"],
                "properties": {
                    "sourceId": { "type": "string" },
                    "targetId": { "type": "string" },
                    "perspectiveId": { "type": "string" },
                    "edgeType": { "type": "string" },
                    "directed": { "type": "boolean" },
                    "weight": { "type": "number" },
                    "rationale": { "type": "string", "description": "Why these nodes connect from this perspective." }
                }
            }
        }),
        json!({
            "name": "disconnect_notes",
            "description": "Remove a connection by edge ID in an atomic revision.",
            "inputSchema": {
                "type": "object",
                "required": ["edgeId"],
                "properties": { "edgeId": { "type": "string" } }
            }
        }),
        json!({
            "name": "query_perspective",
            "description": "Inspect all notes and rationale-annotated relations belonging to a given perspective.",
            "inputSchema": {
                "type": "object",
                "required": ["perspectiveId"],
                "properties": {
                    "perspectiveId": { "type": "string" },
                    "focusNoteId": { "type": "string" }
                }
            }
        }),
        json!({
            "name": "history_list",
            "description": "List recent content revisions for the active pack.",
            "inputSchema": { "type": "object", "properties": {} }
        }),
        json!({
            "name": "create_checkpoint",
            "description": "Create a named revision checkpoint before making bulk edits.",
            "inputSchema": {
                "type": "object",
                "required": ["label"],
                "properties": { "label": { "type": "string" } }
            }
        }),
        json!({
            "name": "restore_revision",
            "description": "Restore the active pack to an earlier revision ID (requires matching expectedRevision).",
            "inputSchema": {
                "type": "object",
                "required": ["revisionId", "expectedRevision"],
                "properties": {
                    "revisionId": { "type": "string" },
                    "expectedRevision": { "type": "string" }
                }
            }
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_lifecycle_and_level_perspective_tools_work_end_to_end() {
        let ws = Workspace::open_in_memory().unwrap();
        ws.ensure_default_pack().unwrap();
        let server = McpServer::new(ws);

        let init = server
            .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#)
            .unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "concept-mcp");

        let tools = server
            .handle_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#)
            .unwrap();
        assert!(tools["result"]["tools"].as_array().unwrap().len() >= 15);

        // Notification returns None.
        assert!(server
            .handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#)
            .is_none());

        let created = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"upsert_note","arguments":{"id":"biology","title":"Biology","summary":"Study of living systems"}}}"#,
            )
            .unwrap();
        assert_eq!(created["result"]["isError"], false);

        let child = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"upsert_note","arguments":{"id":"cell","title":"Cell","parentIds":["biology"],"summary":"Basic unit of life"}}}"#,
            )
            .unwrap();
        assert_eq!(child["result"]["structuredContent"]["depth"], 1);

        let connected = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"connect_notes","arguments":{"sourceId":"biology","targetId":"cell","perspectiveId":"links","edgeType":"Foundation","rationale":"Cells are the structural foundation of every biological organism."}}}"#,
            )
            .unwrap();
        assert_eq!(
            connected["result"]["structuredContent"]["rationale"],
            "Cells are the structural foundation of every biological organism."
        );

        let tree_res = server
            .handle_line(
                r#"{"jsonrpc":"2.0","id":6,"method":"resources/read","params":{"uri":"concept://workspace/levels"}}"#,
            )
            .unwrap();
        let text = tree_res["result"]["contents"][0]["text"].as_str().unwrap();
        assert!(text.contains("Biology"));
        assert!(text.contains("Cell"));
    }
}
