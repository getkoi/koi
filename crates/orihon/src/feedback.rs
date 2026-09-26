//! Append-only feedback event contracts.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use thiserror::Error;
use uuid::Uuid;

use crate::artifact::{ArtifactId, SourceRevision};

/// Byte and source-coordinate evidence for a feedback target.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SourceSpan {
    /// Zero-based start byte, inclusive.
    pub start: usize,
    /// Zero-based end byte, exclusive.
    pub end: usize,
    /// One-based line.
    pub line: usize,
    /// One-based column.
    pub column: usize,
}

/// Text quote selector used to re-anchor a selected range.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct TextQuote {
    /// Exact selected text.
    pub exact: String,
    /// Nearby text before the selection.
    pub prefix: String,
    /// Nearby text after the selection.
    pub suffix: String,
}

/// How the reviewer pointed at the target.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CommentOrigin {
    /// A text range inside a component.
    Selection,
    /// The component or rendered block itself.
    Element,
}

/// Historical source identity for a comment.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Target {
    /// Primary semantic component target.
    pub component_id: String,
    /// Original source location hint.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_span: Option<SourceSpan>,
    /// Quote evidence for text selections, or a display excerpt for element comments.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_quote: Option<TextQuote>,
    /// Whether the reviewer selected text or marked a block. Missing means selection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<CommentOrigin>,
    /// Source revision when the comment was authored.
    pub revision: SourceRevision,
}

/// One submitted comment or structured answer.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FeedbackItem {
    /// A comment on a component or selected text.
    Comment {
        /// Stable item identity.
        feedback_id: Uuid,
        /// Reader-authored comment.
        body: String,
        /// Historical source target.
        target: Target,
    },
    /// An answer to a structured question.
    Response {
        /// Stable item identity.
        feedback_id: Uuid,
        /// Catalog question identifier.
        question_id: String,
        /// Literal answer value.
        value: serde_json::Value,
    },
}

/// One browser draft accepted only when its complete batch is submitted.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DraftFeedbackItem {
    /// A draft comment on source.
    Comment {
        /// Reader-authored comment.
        body: String,
        /// Historical source target.
        target: Target,
    },
    /// A draft structured response.
    Response {
        /// Catalog question identifier.
        question_id: String,
        /// Literal answer value.
        value: serde_json::Value,
    },
}

/// One atomic reader submission.
#[derive(Clone, Debug, PartialEq)]
pub struct BatchSubmitted {
    /// Monotonic sequence within the artifact log.
    pub seq: u64,
    /// Submission time in UTC.
    pub at: DateTime<Utc>,
    /// Artifact receiving the feedback.
    pub artifact_id: ArtifactId,
    /// Stable batch identity.
    pub batch_id: Uuid,
    /// Complete set of submitted drafts.
    pub items: Vec<FeedbackItem>,
}

/// A later acknowledgement that an agent consumed a batch.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentAcknowledged {
    /// Monotonic sequence within the artifact log.
    pub seq: u64,
    /// Acknowledgement time in UTC.
    pub at: DateTime<Utc>,
    /// Artifact owning the log.
    pub artifact_id: ArtifactId,
    /// Acknowledged batch.
    pub batch_id: Uuid,
}

/// A reply written into an existing comment thread.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentReplied {
    /// Monotonic sequence within the artifact log.
    pub seq: u64,
    /// Reply time in UTC.
    pub at: DateTime<Utc>,
    /// Artifact owning the log.
    pub artifact_id: ArtifactId,
    /// Human comment being answered.
    pub comment_id: Uuid,
    /// Stable reply identity.
    pub reply_id: Uuid,
    /// Agent-authored reply body.
    pub body: String,
}

/// A later resolution of a submitted comment.
#[derive(Clone, Debug, PartialEq)]
pub struct CommentResolved {
    /// Monotonic sequence within the artifact log.
    pub seq: u64,
    /// Resolution time in UTC.
    pub at: DateTime<Utc>,
    /// Artifact owning the log.
    pub artifact_id: ArtifactId,
    /// Resolved feedback item.
    pub feedback_id: Uuid,
}

/// A complete append-only feedback log event.
#[derive(Clone, Debug, PartialEq)]
pub enum FeedbackEvent {
    /// A reader deliberately sent one batch.
    BatchSubmitted(BatchSubmitted),
    /// An agent consumed a submitted batch.
    AgentAcknowledged(AgentAcknowledged),
    /// An agent answered a submitted comment in-thread.
    AgentReplied(AgentReplied),
    /// A submitted comment was addressed.
    CommentResolved(CommentResolved),
}

impl Serialize for FeedbackEvent {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        FeedbackEventWire::from(self).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for FeedbackEvent {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let wire = FeedbackEventWire::deserialize(deserializer)?;
        if wire.format() != "orihon.feedback/v1" {
            return Err(serde::de::Error::custom(format!(
                "unsupported feedback format: {}",
                wire.format()
            )));
        }
        Ok(wire.into())
    }
}

impl FeedbackEvent {
    /// Serializes one event as exactly one newline-terminated JSONL record.
    ///
    /// # Errors
    ///
    /// Returns [`FeedbackError::Serialize`] if event data cannot be encoded.
    pub fn to_json_line(&self) -> Result<String, FeedbackError> {
        let mut line = serde_json::to_string(&FeedbackEventWire::from(self))?;
        line.push('\n');
        Ok(line)
    }

    /// Parses one JSONL record and verifies its v1 format discriminator.
    ///
    /// # Errors
    ///
    /// Returns a structured error for malformed JSON or an unsupported format.
    pub fn from_json_line(line: &str) -> Result<Self, FeedbackError> {
        let wire: FeedbackEventWire = serde_json::from_str(line)?;
        if wire.format() != "orihon.feedback/v1" {
            return Err(FeedbackError::UnsupportedFormat(wire.format().to_owned()));
        }
        Ok(wire.into())
    }

    /// Returns the monotonic event sequence.
    #[must_use]
    pub fn seq(&self) -> u64 {
        match self {
            Self::BatchSubmitted(event) => event.seq,
            Self::AgentAcknowledged(event) => event.seq,
            Self::AgentReplied(event) => event.seq,
            Self::CommentResolved(event) => event.seq,
        }
    }
}

/// Sole-writer append-only feedback log state.
#[derive(Debug)]
pub struct FeedbackStore {
    path: PathBuf,
    events: Vec<FeedbackEvent>,
    next_seq: u64,
}

impl FeedbackStore {
    /// Opens and validates an existing JSONL event log.
    ///
    /// # Errors
    ///
    /// Returns [`FeedbackError`] for unreadable, malformed, or non-monotonic events.
    pub fn open(path: &Path) -> Result<Self, FeedbackError> {
        let content = match fs::read_to_string(path) {
            Ok(content) => content,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(error.into()),
        };
        let mut events = Vec::new();
        let mut previous = 0;
        for line in content.lines().filter(|line| !line.trim().is_empty()) {
            let event = FeedbackEvent::from_json_line(line)?;
            if event.seq() <= previous {
                return Err(FeedbackError::NonMonotonic {
                    previous,
                    current: event.seq(),
                });
            }
            previous = event.seq();
            events.push(event);
        }
        Ok(Self {
            path: path.to_path_buf(),
            events,
            next_seq: previous + 1,
        })
    }

    /// Converts all current drafts into one durable batch event and syncs it.
    ///
    /// # Errors
    ///
    /// Returns [`FeedbackError`] when the batch is empty or the one-line append fails.
    pub fn submit_batch(
        &mut self,
        artifact_id: ArtifactId,
        drafts: Vec<DraftFeedbackItem>,
    ) -> Result<FeedbackEvent, FeedbackError> {
        if drafts.is_empty() {
            return Err(FeedbackError::EmptyBatch);
        }
        let items = drafts
            .into_iter()
            .map(|draft| match draft {
                DraftFeedbackItem::Comment { body, target } => FeedbackItem::Comment {
                    feedback_id: Uuid::now_v7(),
                    body,
                    target,
                },
                DraftFeedbackItem::Response { question_id, value } => FeedbackItem::Response {
                    feedback_id: Uuid::now_v7(),
                    question_id,
                    value,
                },
            })
            .collect();
        self.append(FeedbackEvent::BatchSubmitted(BatchSubmitted {
            seq: self.next_seq,
            at: Utc::now(),
            artifact_id,
            batch_id: Uuid::now_v7(),
            items,
        }))
    }

    /// Appends an in-thread agent reply to a submitted comment.
    ///
    /// # Errors
    ///
    /// Returns [`FeedbackError`] when the comment is missing, the body is empty,
    /// or the one-line append fails.
    pub fn reply_to_comment(
        &mut self,
        artifact_id: ArtifactId,
        comment_id: Uuid,
        body: String,
    ) -> Result<FeedbackEvent, FeedbackError> {
        if body.trim().is_empty() {
            return Err(FeedbackError::EmptyReply);
        }
        let known = self.events.iter().any(|event| match event {
            FeedbackEvent::BatchSubmitted(batch) => batch.items.iter().any(|item| {
                matches!(
                    item,
                    FeedbackItem::Comment { feedback_id, .. } if *feedback_id == comment_id
                )
            }),
            _ => false,
        });
        if !known {
            return Err(FeedbackError::UnknownComment(comment_id));
        }
        self.append(FeedbackEvent::AgentReplied(AgentReplied {
            seq: self.next_seq,
            at: Utc::now(),
            artifact_id,
            comment_id,
            reply_id: Uuid::now_v7(),
            body,
        }))
    }

    /// Appends a reader resolution that hides a submitted comment from the artifact.
    ///
    /// # Errors
    ///
    /// Returns [`FeedbackError`] when the comment is missing or the one-line append fails.
    /// A second resolve of the same comment is idempotent and returns the existing event.
    pub fn resolve_comment(
        &mut self,
        artifact_id: ArtifactId,
        feedback_id: Uuid,
    ) -> Result<FeedbackEvent, FeedbackError> {
        if let Some(existing) = self.events.iter().find_map(|event| match event {
            FeedbackEvent::CommentResolved(resolved) if resolved.feedback_id == feedback_id => {
                Some(event.clone())
            }
            _ => None,
        }) {
            return Ok(existing);
        }
        let known = self.events.iter().any(|event| match event {
            FeedbackEvent::BatchSubmitted(batch) => batch.items.iter().any(|item| {
                matches!(
                    item,
                    FeedbackItem::Comment { feedback_id: id, .. } if *id == feedback_id
                )
            }),
            _ => false,
        });
        if !known {
            return Err(FeedbackError::UnknownComment(feedback_id));
        }
        self.append(FeedbackEvent::CommentResolved(CommentResolved {
            seq: self.next_seq,
            at: Utc::now(),
            artifact_id,
            feedback_id,
        }))
    }

    fn append(&mut self, event: FeedbackEvent) -> Result<FeedbackEvent, FeedbackError> {
        let line = event.to_json_line()?;
        let mut file = OpenOptions::new()
            .append(true)
            .create(true)
            .open(&self.path)?;
        file.write_all(line.as_bytes())?;
        file.sync_all()?;
        self.next_seq += 1;
        self.events.push(event.clone());
        Ok(event)
    }

    /// Returns submitted events strictly after a sequence cursor.
    #[must_use]
    pub fn events_since(&self, sequence: u64) -> Vec<FeedbackEvent> {
        self.events
            .iter()
            .filter(|event| event.seq() > sequence)
            .cloned()
            .collect()
    }
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum FeedbackEventWire {
    BatchSubmitted {
        format: String,
        seq: u64,
        at: DateTime<Utc>,
        artifact_id: ArtifactId,
        batch_id: Uuid,
        items: Vec<FeedbackItem>,
    },
    AgentAcknowledged {
        format: String,
        seq: u64,
        at: DateTime<Utc>,
        artifact_id: ArtifactId,
        batch_id: Uuid,
    },
    AgentReplied {
        format: String,
        seq: u64,
        at: DateTime<Utc>,
        artifact_id: ArtifactId,
        comment_id: Uuid,
        reply_id: Uuid,
        body: String,
    },
    CommentResolved {
        format: String,
        seq: u64,
        at: DateTime<Utc>,
        artifact_id: ArtifactId,
        feedback_id: Uuid,
    },
}

impl FeedbackEventWire {
    fn format(&self) -> &str {
        match self {
            Self::BatchSubmitted { format, .. }
            | Self::AgentAcknowledged { format, .. }
            | Self::AgentReplied { format, .. }
            | Self::CommentResolved { format, .. } => format,
        }
    }
}

impl From<&FeedbackEvent> for FeedbackEventWire {
    fn from(event: &FeedbackEvent) -> Self {
        let format = "orihon.feedback/v1".to_owned();
        match event {
            FeedbackEvent::BatchSubmitted(event) => Self::BatchSubmitted {
                format,
                seq: event.seq,
                at: event.at,
                artifact_id: event.artifact_id.clone(),
                batch_id: event.batch_id,
                items: event.items.clone(),
            },
            FeedbackEvent::AgentAcknowledged(event) => Self::AgentAcknowledged {
                format,
                seq: event.seq,
                at: event.at,
                artifact_id: event.artifact_id.clone(),
                batch_id: event.batch_id,
            },
            FeedbackEvent::AgentReplied(event) => Self::AgentReplied {
                format,
                seq: event.seq,
                at: event.at,
                artifact_id: event.artifact_id.clone(),
                comment_id: event.comment_id,
                reply_id: event.reply_id,
                body: event.body.clone(),
            },
            FeedbackEvent::CommentResolved(event) => Self::CommentResolved {
                format,
                seq: event.seq,
                at: event.at,
                artifact_id: event.artifact_id.clone(),
                feedback_id: event.feedback_id,
            },
        }
    }
}

impl From<FeedbackEventWire> for FeedbackEvent {
    fn from(event: FeedbackEventWire) -> Self {
        match event {
            FeedbackEventWire::BatchSubmitted {
                seq,
                at,
                artifact_id,
                batch_id,
                items,
                ..
            } => Self::BatchSubmitted(BatchSubmitted {
                seq,
                at,
                artifact_id,
                batch_id,
                items,
            }),
            FeedbackEventWire::AgentAcknowledged {
                seq,
                at,
                artifact_id,
                batch_id,
                ..
            } => Self::AgentAcknowledged(AgentAcknowledged {
                seq,
                at,
                artifact_id,
                batch_id,
            }),
            FeedbackEventWire::AgentReplied {
                seq,
                at,
                artifact_id,
                comment_id,
                reply_id,
                body,
                ..
            } => Self::AgentReplied(AgentReplied {
                seq,
                at,
                artifact_id,
                comment_id,
                reply_id,
                body,
            }),
            FeedbackEventWire::CommentResolved {
                seq,
                at,
                artifact_id,
                feedback_id,
                ..
            } => Self::CommentResolved(CommentResolved {
                seq,
                at,
                artifact_id,
                feedback_id,
            }),
        }
    }
}

/// Feedback encoding and contract failures.
#[derive(Debug, Error)]
pub enum FeedbackError {
    /// JSON serialization or parsing failed.
    #[error("feedback JSON is invalid: {0}")]
    Serialize(#[from] serde_json::Error),
    /// The event belongs to an unsupported format version.
    #[error("unsupported feedback format: {0}")]
    UnsupportedFormat(String),
    /// The feedback log could not be read or appended.
    #[error("feedback log I/O failed: {0}")]
    Io(#[from] std::io::Error),
    /// A submitted batch had no drafts.
    #[error("feedback batch must contain at least one item")]
    EmptyBatch,
    /// An agent reply had no body.
    #[error("agent replies require a body")]
    EmptyReply,
    /// The referenced comment is not in the log.
    #[error("comment {0} is not in the feedback log")]
    UnknownComment(Uuid),
    /// Existing event sequences do not strictly increase.
    #[error("feedback sequence is not monotonic: {current} follows {previous}")]
    NonMonotonic {
        /// Previous sequence.
        previous: u64,
        /// Invalid current sequence.
        current: u64,
    },
}
