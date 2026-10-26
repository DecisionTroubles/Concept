use rusqlite::{params, Connection, OptionalExtension, Result};

pub fn active_pack(conn: &Connection) -> Result<Option<String>> {
    conn.query_row(
        "SELECT value FROM app_state WHERE key = 'active_world_id'",
        [],
        |r| r.get(0),
    )
    .optional()
}

fn has_column(conn: &Connection, table: &str, column: &str) -> Result<bool> {
    let mut statement = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let names = statement
        .query_map([], |r| r.get::<_, String>(1))?
        .collect::<Result<Vec<_>>>()?;
    Ok(names.iter().any(|name| name == column))
}

/// Preserve the loaded legacy graph; never infer identity from its labels.
pub fn migrate(conn: &Connection) -> Result<()> {
    conn.execute_batch("CREATE TABLE IF NOT EXISTS schema_migrations(version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL);")?;
    let applied: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = 1)",
        [],
        |r| r.get(0),
    )?;
    if applied {
        return Ok(());
    }
    // Rebuilding this table removes the old global UNIQUE(name) constraint.
    conn.execute_batch("PRAGMA foreign_keys = OFF;")?;
    let result = (|| {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch("CREATE TABLE note_types_scoped (
          id TEXT PRIMARY KEY, name TEXT NOT NULL, world_id TEXT REFERENCES worlds(id) ON DELETE CASCADE,
          base_note_type_id TEXT REFERENCES note_types(id) ON DELETE SET NULL,
          fields TEXT NOT NULL DEFAULT '[]', schema_json TEXT NOT NULL DEFAULT '{}', layout_json TEXT NOT NULL DEFAULT '{}',
          metadata TEXT NOT NULL DEFAULT '{}', is_default INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL, updated_at TEXT NOT NULL
        );
        INSERT INTO note_types_scoped SELECT id,name,world_id,base_note_type_id,fields,schema_json,layout_json,metadata,is_default,created_at,updated_at FROM note_types;
        DROP TABLE note_types;
        ALTER TABLE note_types_scoped RENAME TO note_types;")?;
        let legacy: Option<String> = tx
            .query_row(
                "SELECT id FROM worlds ORDER BY created_at DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(id) = legacy.as_ref() {
            tx.execute("INSERT OR IGNORE INTO app_state(key,value,updated_at) VALUES('active_world_id',?1,strftime('%s','now'))", [id])?;
        }
        for table in ["layers", "nodes", "edges", "connection_layers"] {
            if !has_column(&tx, table, "world_id")? {
                tx.execute_batch(&format!(
                    "ALTER TABLE {table} ADD COLUMN world_id TEXT REFERENCES worlds(id);"
                ))?;
            }
            tx.execute(
                &format!("UPDATE {table} SET world_id = ?1 WHERE world_id IS NULL"),
                [&legacy],
            )?;
            tx.execute_batch(&format!("CREATE INDEX IF NOT EXISTS idx_{table}_world ON {table}(world_id);
                CREATE TRIGGER IF NOT EXISTS own_{table} AFTER INSERT ON {table}
                WHEN NEW.world_id IS NULL BEGIN UPDATE {table} SET world_id = (SELECT value FROM app_state WHERE key='active_world_id') WHERE id=NEW.id; END;"))?;
        }
        if !has_column(&tx, "edges", "metadata")? {
            tx.execute_batch("ALTER TABLE edges ADD COLUMN metadata TEXT NOT NULL DEFAULT '{}';")?;
        }
        if !has_column(&tx, "nodes", "deleted_at")? {
            tx.execute_batch("ALTER TABLE nodes ADD COLUMN deleted_at TEXT;")?;
        }
        tx.execute_batch("CREATE TABLE IF NOT EXISTS pack_revisions (
            id TEXT PRIMARY KEY, pack_id TEXT NOT NULL REFERENCES worlds(id), parent_id TEXT,
            request_id TEXT NOT NULL, label TEXT NOT NULL, document TEXT NOT NULL, created_at TEXT NOT NULL,
            UNIQUE(pack_id,request_id));
          CREATE INDEX idx_pack_revisions_pack ON pack_revisions(pack_id,created_at);
          CREATE TABLE IF NOT EXISTS pack_baselines(pack_id TEXT PRIMARY KEY REFERENCES worlds(id), document TEXT NOT NULL);
          CREATE TABLE IF NOT EXISTS source_files(pack_id TEXT NOT NULL, entity_id TEXT NOT NULL, path TEXT NOT NULL, base_bytes TEXT NOT NULL, PRIMARY KEY(pack_id,entity_id));
          CREATE TABLE IF NOT EXISTS pending_file_writes(id TEXT PRIMARY KEY, pack_id TEXT NOT NULL, path TEXT NOT NULL, expected_bytes TEXT, bytes TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'pending', error TEXT);
          CREATE TABLE IF NOT EXISTS editor_drafts(pack_id TEXT NOT NULL, note_id TEXT NOT NULL, document TEXT NOT NULL, updated_at TEXT NOT NULL, PRIMARY KEY(pack_id,note_id));
          CREATE TABLE IF NOT EXISTS subsets(id TEXT PRIMARY KEY, world_id TEXT NOT NULL REFERENCES worlds(id), anchor_node_id TEXT NOT NULL UNIQUE REFERENCES nodes(id), name TEXT NOT NULL);
          CREATE TABLE IF NOT EXISTS subset_members(subset_id TEXT NOT NULL REFERENCES subsets(id) ON DELETE CASCADE, node_id TEXT NOT NULL REFERENCES nodes(id), display_order INTEGER NOT NULL, PRIMARY KEY(subset_id,node_id));
          CREATE TABLE IF NOT EXISTS context_positions(world_id TEXT NOT NULL, context_id TEXT NOT NULL, node_id TEXT NOT NULL REFERENCES nodes(id), x REAL NOT NULL, y REAL NOT NULL, z REAL NOT NULL, PRIMARY KEY(world_id,context_id,node_id));
          CREATE TABLE IF NOT EXISTS relation_groups(id TEXT PRIMARY KEY, world_id TEXT NOT NULL REFERENCES worlds(id), name TEXT NOT NULL);
          CREATE TABLE IF NOT EXISTS relation_group_members(group_id TEXT NOT NULL REFERENCES relation_groups(id), edge_id TEXT NOT NULL REFERENCES edges(id), display_order INTEGER NOT NULL, PRIMARY KEY(group_id,edge_id));
          INSERT OR IGNORE INTO subsets SELECT 'legacy-subset:'||p.id,p.world_id,p.id,p.title FROM nodes p WHERE p.world_id IS NOT NULL AND EXISTS(SELECT 1 FROM nodes c WHERE c.parent_node_id=p.id);
          INSERT OR IGNORE INTO subset_members SELECT 'legacy-subset:'||parent_node_id,id,rowid FROM nodes WHERE parent_node_id IS NOT NULL;
          CREATE TRIGGER edge_pack_guard BEFORE INSERT ON edges BEGIN
            SELECT CASE WHEN (SELECT world_id FROM nodes WHERE id=NEW.source_id) IS NOT (SELECT world_id FROM nodes WHERE id=NEW.target_id)
            THEN RAISE(ABORT,'Cross-pack relationships are not allowed') END;
          END;
          CREATE TRIGGER node_layer_pack_guard BEFORE INSERT ON node_layers BEGIN
            SELECT CASE WHEN (SELECT world_id FROM nodes WHERE id=NEW.node_id) IS NOT (SELECT world_id FROM layers WHERE id=NEW.layer_id)
            THEN RAISE(ABORT,'Cross-pack memberships are not allowed') END;
          END;
          INSERT INTO schema_migrations VALUES(1,strftime('%s','now'));")?;
        tx.commit()
    })();
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    result
}

pub fn select_pack(conn: &Connection, id: &str) -> Result<()> {
    conn.execute("INSERT INTO app_state(key,value,updated_at) VALUES('active_world_id',?1,strftime('%s','now')) ON CONFLICT(key) DO UPDATE SET value=excluded.value,updated_at=excluded.updated_at", [id])?;
    Ok(())
}

pub fn migrate_active_entities(conn: &Connection) -> Result<()> {
    let applied: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version=2)",
        [],
        |r| r.get(0),
    )?;
    if applied {
        return Ok(());
    }
    let tx = conn.unchecked_transaction()?;
    for table in [
        "layers",
        "note_types",
        "relation_kinds",
        "connection_layers",
    ] {
        if !has_column(&tx, table, "active")? {
            tx.execute_batch(&format!(
                "ALTER TABLE {table} ADD COLUMN active INTEGER NOT NULL DEFAULT 1;"
            ))?;
        }
    }
    tx.execute(
        "INSERT INTO schema_migrations VALUES(2,strftime('%s','now'))",
        [],
    )?;
    tx.commit()
}

pub fn migrate_documents(conn: &Connection) -> Result<()> {
    let applied: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version=3)",
        [],
        |r| r.get(0),
    )?;
    if applied {
        return Ok(());
    }
    let tx = conn.unchecked_transaction()?;
    tx.execute_batch("CREATE TABLE IF NOT EXISTS pack_update_previews(id TEXT PRIMARY KEY,pack_id TEXT NOT NULL,expected_revision TEXT NOT NULL,candidate TEXT NOT NULL,upstream TEXT NOT NULL,conflicts TEXT NOT NULL);
      CREATE TABLE IF NOT EXISTS asset_blobs(hash TEXT PRIMARY KEY,mime TEXT NOT NULL,data BLOB NOT NULL);
      CREATE TABLE IF NOT EXISTS pack_assets(world_id TEXT NOT NULL REFERENCES worlds(id),id TEXT NOT NULL,hash TEXT NOT NULL REFERENCES asset_blobs(hash),PRIMARY KEY(world_id,id));")?;
    if !has_column(&tx, "pending_file_writes", "binary")? {
        tx.execute_batch(
            "ALTER TABLE pending_file_writes ADD COLUMN binary INTEGER NOT NULL DEFAULT 0;",
        )?;
    }
    tx.execute(
        "INSERT INTO schema_migrations VALUES(3,strftime('%s','now'))",
        [],
    )?;
    tx.commit()
}

pub fn migrate_source_journal(conn: &Connection) -> Result<()> {
    let applied: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version=4)",
        [],
        |r| r.get(0),
    )?;
    if applied {
        return Ok(());
    }
    let tx = conn.unchecked_transaction()?;
    tx.execute_batch(
        "ALTER TABLE pending_file_writes ADD COLUMN operation TEXT NOT NULL DEFAULT 'write';
      ALTER TABLE pack_update_previews ADD COLUMN source_files TEXT;
      ALTER TABLE pack_update_previews ADD COLUMN origin TEXT NOT NULL DEFAULT 'remote';
      INSERT INTO schema_migrations VALUES(4,strftime('%s','now'));",
    )?;
    tx.commit()
}

pub fn assert_same_pack(conn: &Connection, table: &str, id: &str) -> Result<()> {
    // Table names are internal constants, never IPC input.
    let valid: bool = conn.query_row(&format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE id=?1 AND world_id=(SELECT value FROM app_state WHERE key='active_world_id'))"), [id], |r| r.get(0))?;
    if valid {
        Ok(())
    } else {
        Err(rusqlite::Error::QueryReturnedNoRows)
    }
}

pub fn record_revision(
    conn: &Connection,
    pack: &str,
    request: &str,
    label: &str,
    document: &str,
) -> Result<String> {
    if let Some(id) = conn
        .query_row(
            "SELECT id FROM pack_revisions WHERE pack_id=?1 AND request_id=?2",
            params![pack, request],
            |r| r.get(0),
        )
        .optional()?
    {
        return Ok(id);
    }
    let id = uuid::Uuid::new_v4().to_string();
    conn.execute("INSERT INTO pack_revisions(id,pack_id,parent_id,request_id,label,document,created_at)
      VALUES(?1,?2,(SELECT id FROM pack_revisions WHERE pack_id=?2 ORDER BY rowid DESC LIMIT 1),?3,?4,?5,strftime('%s','now'))", params![id,pack,request,label,document])?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migration_is_idempotent_and_pack_selection_preserves_rows() {
        let conn = Connection::open_in_memory().unwrap();
        crate::schema::init_schema(&conn).unwrap();
        conn.execute("INSERT INTO worlds VALUES('a','A','{}','0')", [])
            .unwrap();
        conn.execute("INSERT INTO worlds VALUES('b','B','{}','0')", [])
            .unwrap();
        select_pack(&conn, "a").unwrap();
        conn.execute(
            "INSERT INTO layers(id,name,created_at) VALUES('la','Same name','0')",
            [],
        )
        .unwrap();
        select_pack(&conn, "b").unwrap();
        conn.execute(
            "INSERT INTO layers(id,name,created_at) VALUES('lb','Same name','0')",
            [],
        )
        .unwrap();
        crate::schema::init_schema(&conn).unwrap();
        assert_eq!(
            conn.query_row("SELECT COUNT(*) FROM layers", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            2
        );
        assert_eq!(
            conn.query_row("SELECT world_id FROM layers WHERE id='la'", [], |r| r
                .get::<_, String>(0))
                .unwrap(),
            "a"
        );
    }
}
