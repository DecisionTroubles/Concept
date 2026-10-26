use concept_domain::AppFailure;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandEnvelope<C> {
    pub request_id: String,
    pub pack_id: String,
    pub expected_revision: String,
    pub command: C,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandReceipt {
    pub revision_id: String,
    pub changed_entity_ids: Vec<String>,
    pub file_sync: FileSync,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FileSync {
    Complete,
    Pending,
    Conflict,
}

/// Storage commits the document, revision and pending writes in one transaction.
pub trait RevisionRepository {
    fn execute(
        &mut self,
        envelope: CommandEnvelope<serde_json::Value>,
    ) -> Result<CommandReceipt, AppFailure>;
}

pub fn execute_content_command(
    repository: &mut impl RevisionRepository,
    envelope: CommandEnvelope<serde_json::Value>,
) -> Result<CommandReceipt, AppFailure> {
    if envelope.request_id.is_empty() || envelope.pack_id.is_empty() {
        return Err(AppFailure::Io {
            operation: "Command identity is required".into(),
            retryable: false,
        });
    }
    repository.execute(envelope)
}

pub fn require_revision(
    request_id: &str,
    expected: &str,
    current: &str,
    conflict_id: &str,
) -> Result<(), AppFailure> {
    if request_id.trim().is_empty() {
        return Err(AppFailure::Io {
            operation: "Command identity is required".into(),
            retryable: false,
        });
    }
    if expected != current {
        return Err(AppFailure::Conflict {
            current_revision: current.into(),
            conflict_id: conflict_id.into(),
        });
    }
    Ok(())
}
