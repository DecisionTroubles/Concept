use crate::{error::AppError, workspace};
use base64::Engine;
use rusqlite::{params, Connection, OptionalExtension};
use std::{fs, path::Path};

#[taurpc::ipc_type]
pub struct AssetReceipt {
    pub id: String,
    pub mime: String,
}

pub fn import(conn: &Connection, path: &str) -> Result<AssetReceipt, AppError> {
    let pack = concept_storage::workspace::active_pack(conn)?
        .ok_or_else(|| AppError::Other("Open a pack first".into()))?;
    let metadata = fs::metadata(path).map_err(|e| AppError::Other(e.to_string()))?;
    if !metadata.is_file() || metadata.len() > 32 * 1024 * 1024 {
        return Err(AppError::Other("Choose a media file up to 32 MiB".into()));
    }
    let bytes = fs::read(path).map_err(|e| AppError::Other(e.to_string()))?;
    let (mime, extension) = concept_pack::assets::media_type(&bytes).ok_or_else(|| {
        AppError::Other("Supported media: PNG, JPEG, GIF, WebP, MP3, WAV, Ogg and MP4".into())
    })?;
    let hash = concept_pack::assets::fingerprint(&bytes);
    let id = format!("{hash}.{extension}");
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT OR IGNORE INTO asset_blobs VALUES(?1,?2,?3)",
        params![hash, mime, bytes],
    )?;
    tx.execute(
        "INSERT OR IGNORE INTO pack_assets VALUES(?1,?2,?3)",
        params![pack, id, hash],
    )?;
    let root: Option<String> = tx
        .query_row(
            "SELECT value FROM app_state WHERE key=?1",
            [format!("source-root:{pack}")],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(root) = root {
        let folder = Path::new(&root).join("assets");
        fs::create_dir_all(&folder).map_err(|e| AppError::Other(e.to_string()))?;
        let canonical = fs::canonicalize(&folder).map_err(|e| AppError::Other(e.to_string()))?;
        if !canonical.starts_with(Path::new(&root)) {
            return Err(AppError::Other("Asset directory escapes its pack".into()));
        }
        tx.execute("INSERT INTO pending_file_writes(id,pack_id,path,bytes,status,binary) VALUES(?1,?2,?3,?4,'pending',1)",params![uuid::Uuid::new_v4().to_string(),pack,canonical.join(&id).to_string_lossy(),base64::engine::general_purpose::STANDARD.encode(&bytes)])?;
    }
    concept_storage::history::checkpoint(
        &tx,
        &pack,
        &uuid::Uuid::new_v4().to_string(),
        "Add media",
    )?;
    tx.commit()?;
    let _ = workspace::flush_files(conn);
    Ok(AssetReceipt {
        id,
        mime: mime.into(),
    })
}

pub fn data_uri(conn: &Connection, id: &str) -> Result<String, AppError> {
    let pack = concept_storage::workspace::active_pack(conn)?
        .ok_or_else(|| AppError::Other("Open a pack first".into()))?;
    let (mime,bytes):(String,Vec<u8>)=conn.query_row("SELECT b.mime,b.data FROM pack_assets p JOIN asset_blobs b ON b.hash=p.hash WHERE p.world_id=?1 AND p.id=?2",params![pack,id],|r|Ok((r.get(0)?,r.get(1)?)))?;
    Ok(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}
