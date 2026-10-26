use crate::error::AppError;
use serde::Serialize;
use std::{fs, io, path::Path};

#[derive(Serialize)]
pub struct NoteSourcePatch<'a> {
    pub title: &'a str,
    pub note_type: &'a str,
    pub tags: &'a [String],
    pub fields: &'a std::collections::BTreeMap<String, String>,
    pub pages: &'a [concept_domain::NotePage],
}

pub fn body_bytes(raw: &str) -> Result<&str, super::error::AppError> {
    let first = raw
        .find('\n')
        .ok_or_else(|| super::error::AppError::Other("Missing frontmatter".into()))?;
    let mut offset = first + 1;
    for line in raw[first + 1..].split_inclusive('\n') {
        if line.trim() == "+++" {
            return Ok(&raw[offset + line.len()..]);
        }
        offset += line.len();
    }
    Err(super::error::AppError::Other("Unclosed frontmatter".into()))
}

/// Patch known frontmatter keys without rewriting unrelated fields or the body.
pub fn patch_note(
    raw: &str,
    patch: &NoteSourcePatch<'_>,
) -> Result<String, super::error::AppError> {
    let raw = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let first = raw
        .find('\n')
        .ok_or_else(|| super::error::AppError::Other("Missing frontmatter".into()))?;
    if raw[..first].trim() != "+++" {
        return Err(super::error::AppError::Other("Missing frontmatter".into()));
    }
    let mut offset = first + 1;
    let mut closing = None;
    for line in raw[first + 1..].split_inclusive('\n') {
        if line.trim() == "+++" {
            closing = Some((offset, offset + line.len()));
            break;
        }
        offset += line.len();
    }
    let (end, body_start) =
        closing.ok_or_else(|| super::error::AppError::Other("Unclosed frontmatter".into()))?;
    let mut document = raw[first + 1..end]
        .parse::<toml_edit::Document>()
        .map_err(|e| super::error::AppError::Other(e.to_string()))?;
    let values = toml_edit::ser::to_document(patch)
        .map_err(|e| super::error::AppError::Other(e.to_string()))?;
    for (key, value) in values.iter() {
        document[key] = value.clone();
    }
    Ok(format!("+++\n{}+++\n{}", document, &raw[body_start..]))
}

/// A same-directory replacement. The previous bytes remain recoverable on Windows
/// if the process exits between rename operations.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("Destination has no parent"))?;
    fs::create_dir_all(parent)?;
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::other("Missing filename"))?
        .to_string_lossy();
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let sequence = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let staging = parent.join(format!(".{name}.{}.{sequence}.pending", std::process::id()));
    let backup = parent.join(format!(".{name}.previous"));
    {
        use std::io::Write;
        // create_new refuses pre-existing files and symlinks; imported data
        // must not be able to redirect a predictable temporary filename.
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&staging)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    if path.exists() {
        if backup.exists() {
            fs::remove_file(&backup)?;
        }
        fs::rename(path, &backup)?;
    }
    if let Err(error) = fs::rename(&staging, path) {
        if backup.exists() && !path.exists() {
            let _ = fs::rename(&backup, path);
        }
        return Err(error);
    }
    Ok(())
}

pub fn merge_toml(base: &str, desired: &str) -> Result<String, AppError> {
    let mut current = base
        .parse::<toml_edit::Document>()
        .map_err(|e| AppError::Other(e.to_string()))?;
    let desired = desired
        .parse::<toml_edit::Document>()
        .map_err(|e| AppError::Other(e.to_string()))?;
    fn merge(target: &mut toml_edit::Table, incoming: &toml_edit::Table) {
        for (key, value) in incoming.iter() {
            if let (Some(old), Some(next)) = (
                target.get_mut(key).and_then(toml_edit::Item::as_table_mut),
                value.as_table(),
            ) {
                merge(old, next);
            } else {
                target[key] = value.clone();
            }
        }
    }
    for optional in ["base_note_type_id", "position"] {
        if !desired.contains_key(optional) {
            current.remove(optional);
        }
    }
    merge(current.as_table_mut(), desired.as_table());
    Ok(current.to_string())
}
pub fn patch_document_note(base: &str, desired: &str) -> Result<String, AppError> {
    let (frontmatter, desired_body) = crate::markdown::split_frontmatter(desired)?;
    let source: crate::types::SourceNodeFrontmatter =
        toml::from_str(&frontmatter).map_err(|e| AppError::Other(e.to_string()))?;
    let bytes = crate::writer::patch_note(
        base,
        &crate::writer::NoteSourcePatch {
            title: &source.title,
            note_type: &source.note_type,
            tags: &source.tags,
            fields: &source.fields,
            pages: &source.pages,
        },
    )?;
    let (frontmatter, _) = crate::markdown::split_frontmatter(&bytes)?;
    let mut doc = frontmatter
        .parse::<toml_edit::Document>()
        .map_err(|e| AppError::Other(e.to_string()))?;
    for old in ["parent", "layer", "links"] {
        doc.remove(old);
    }
    let (desired_frontmatter, _) = crate::markdown::split_frontmatter(desired)?;
    let wanted = desired_frontmatter
        .parse::<toml_edit::Document>()
        .map_err(|e| AppError::Other(e.to_string()))?;
    for key in ["node_type", "layers", "placement", "runtime_metadata"] {
        if let Some(value) = wanted.get(key) {
            doc[key] = value.clone();
        } else {
            doc.remove(key);
        }
    }
    let (_, base_body) = crate::markdown::split_frontmatter(base)?;
    let body = if base_body == desired_body {
        crate::writer::body_bytes(base)?
    } else {
        &desired_body
    };
    Ok(format!("+++\n{doc}+++\n{body}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn targeted_patch_preserves_unknown_keys_comments_and_body_bytes() {
        let raw="+++\r\n# authored comment\r\nid = \"note\"\r\ntitle = \"Before\"\r\nnote_type = \"plain\"\r\ncustom_extension = \"retain ∞\"\r\n+++\r\n\r\n# Unicode 日本語\r\n\r\n````\r\n```\r\n# literal\r\n````\r\n\r\n";
        let output = patch_note(
            raw,
            &NoteSourcePatch {
                title: "After",
                note_type: "plain",
                tags: &[],
                fields: &Default::default(),
                pages: &[],
            },
        )
        .unwrap();
        assert!(output.contains("# authored comment"));
        assert!(output.contains("retain ∞"));
        assert_eq!(body_bytes(&output).unwrap(), body_bytes(raw).unwrap());
    }
}
