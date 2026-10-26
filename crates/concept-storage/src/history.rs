use rusqlite::{
    params,
    types::{Value as SqlValue, ValueRef},
    Connection, OptionalExtension,
};
use serde_json::{Map, Value};

const TABLES: &[(&str, &str)] = &[
    ("worlds", "id=?1"),
    ("note_types", "world_id=?1"),
    ("relation_kinds", "world_id=?1"),
    ("layers", "world_id=?1"),
    ("connection_layers", "world_id=?1"),
    ("nodes", "world_id=?1"),
    ("edges", "world_id=?1"),
    ("subsets", "world_id=?1"),
    (
        "node_layers",
        "node_id IN (SELECT id FROM nodes WHERE world_id=?1)",
    ),
    (
        "edge_connection_layers",
        "edge_id IN (SELECT id FROM edges WHERE world_id=?1)",
    ),
    (
        "subset_members",
        "subset_id IN (SELECT id FROM subsets WHERE world_id=?1)",
    ),
    ("context_positions", "world_id=?1"),
    ("relation_groups", "world_id=?1"),
    (
        "relation_group_members",
        "group_id IN (SELECT id FROM relation_groups WHERE world_id=?1)",
    ),
    ("pack_assets", "world_id=?1"),
];

pub fn capture(conn: &Connection, pack: &str) -> rusqlite::Result<String> {
    let mut result = Map::new();
    for (table, filter) in TABLES {
        let mut stmt = conn.prepare(&format!(
            "SELECT * FROM {table} WHERE {filter} ORDER BY rowid"
        ))?;
        let columns: Vec<String> = stmt
            .column_names()
            .iter()
            .map(|s| (*s).to_string())
            .collect();
        let rows = stmt
            .query_map([pack], |row| {
                let mut object = Map::new();
                for (index, name) in columns.iter().enumerate() {
                    // Personal learning state never belongs in content revisions.
                    if *table == "nodes" && name == "learned" {
                        continue;
                    }
                    let value = match row.get_ref(index)? {
                        ValueRef::Null => Value::Null,
                        ValueRef::Integer(v) => Value::from(v),
                        ValueRef::Real(v) => Value::from(v),
                        ValueRef::Text(v) => Value::String(String::from_utf8_lossy(v).into_owned()),
                        ValueRef::Blob(_) => return Err(rusqlite::Error::InvalidQuery),
                    };
                    object.insert(name.clone(), value);
                }
                Ok(Value::Object(object))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        result.insert((*table).into(), Value::Array(rows));
    }
    Ok(Value::Object(result).to_string())
}

pub fn head(conn: &Connection, pack: &str) -> rusqlite::Result<String> {
    Ok(conn
        .query_row(
            "SELECT id FROM pack_revisions WHERE pack_id=?1 ORDER BY rowid DESC LIMIT 1",
            [pack],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or_default())
}

pub fn checkpoint(
    conn: &Connection,
    pack: &str,
    request: &str,
    label: &str,
) -> rusqlite::Result<String> {
    let document = capture(conn, pack)?;
    crate::workspace::record_revision(conn, pack, request, label, &document)
}

/// Restore content by upsert, retaining node IDs and personal state. Absent notes
/// become tombstones; no history or review table is deleted.
pub fn restore(conn: &Connection, pack: &str, revision: &str) -> rusqlite::Result<String> {
    let tx = conn.unchecked_transaction()?;
    let id = restore_within(&tx, pack, revision)?;
    tx.commit()?;
    Ok(id)
}

pub fn restore_within(conn: &Connection, pack: &str, revision: &str) -> rusqlite::Result<String> {
    let document: String = conn.query_row(
        "SELECT document FROM pack_revisions WHERE id=?1 AND pack_id=?2",
        params![revision, pack],
        |r| r.get(0),
    )?;
    let value: Value =
        serde_json::from_str(&document).map_err(|_| rusqlite::Error::InvalidQuery)?;
    conn.execute_batch("PRAGMA defer_foreign_keys=ON;")?;
    for table in [
        "layers",
        "note_types",
        "relation_kinds",
        "connection_layers",
    ] {
        conn.execute(
            &format!("UPDATE {table} SET active=0 WHERE world_id=?1"),
            [pack],
        )?;
    }
    conn.execute(
        "UPDATE nodes SET deleted_at=strftime('%s','now') WHERE world_id=?1",
        [pack],
    )?;
    // Memberships are replaced; removing a collection never deletes its notes.
    for (table, filter) in TABLES.iter().rev().take(TABLES.len() - 7) {
        conn.execute(&format!("DELETE FROM {table} WHERE {filter}"), [pack])?;
    }
    conn.execute("DELETE FROM edges WHERE world_id=?1", [pack])?;
    for (table, _) in TABLES {
        let Some(rows) = value.get(*table).and_then(Value::as_array) else {
            return Err(rusqlite::Error::InvalidQuery);
        };
        for row in rows {
            let object = row.as_object().ok_or(rusqlite::Error::InvalidQuery)?;
            let columns: Vec<_> = object.keys().collect();
            // All table/column identifiers originate from our own snapshot schema.
            let allowed = {
                let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
                let names = stmt
                    .query_map([], |r| r.get::<_, String>(1))?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                names
            };
            if columns.iter().any(|key| !allowed.contains(key)) {
                return Err(rusqlite::Error::InvalidQuery);
            }
            let placeholders = (0..columns.len())
                .map(|_| "?")
                .collect::<Vec<_>>()
                .join(",");
            let update = columns
                .iter()
                .filter(|c| c.as_str() != "id")
                .map(|c| format!("\"{c}\"=excluded.\"{c}\""))
                .collect::<Vec<_>>()
                .join(",");
            let names = columns
                .iter()
                .map(|c| format!("\"{c}\""))
                .collect::<Vec<_>>()
                .join(",");
            let values: Vec<SqlValue> = columns
                .iter()
                .map(|c| match &object[*c] {
                    Value::Null => SqlValue::Null,
                    Value::String(s) => SqlValue::Text(s.clone()),
                    Value::Number(n) if n.is_i64() => SqlValue::Integer(n.as_i64().unwrap()),
                    Value::Number(n) => SqlValue::Real(n.as_f64().unwrap_or(0.0)),
                    v => SqlValue::Text(v.to_string()),
                })
                .collect();
            conn.execute(&format!("INSERT INTO {table}({names}) VALUES({placeholders}) ON CONFLICT DO UPDATE SET {update}"),rusqlite::params_from_iter(values))?;
        }
    }
    let id = checkpoint(
        conn,
        pack,
        &uuid::Uuid::new_v4().to_string(),
        &format!("Restore {revision}"),
    )?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restore_retains_personal_progress() {
        let conn = Connection::open_in_memory().unwrap();
        crate::schema::init_schema(&conn).unwrap();
        conn.execute("INSERT INTO worlds VALUES('p','Pack','{}','0')", [])
            .unwrap();
        crate::workspace::select_pack(&conn, "p").unwrap();
        conn.execute(
            "INSERT INTO layers(id,name,created_at) VALUES('l','Layer','0')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO nodes(id,title,layer_id,created_at) VALUES('n','Before','l','0')",
            [],
        )
        .unwrap();
        let revision = checkpoint(&conn, "p", "first", "Initial").unwrap();
        conn.execute("UPDATE nodes SET title='After',learned=1 WHERE id='n'", [])
            .unwrap();
        restore(&conn, "p", &revision).unwrap();
        let row = conn
            .query_row("SELECT title,learned FROM nodes WHERE id='n'", [], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i32>(1)?))
            })
            .unwrap();
        assert_eq!(row, ("Before".into(), 1));
        assert!(!head(&conn, "p").unwrap().is_empty());
    }
}
