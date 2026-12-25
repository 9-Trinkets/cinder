//! Unified authoring type for pack-authored transcript lines (`messages.json`,
//! `opening.json`, `beats.json`, `menus.json`, `sequences.json`, interactions,
//! and item inspection notes).
//!
//! Plain strings deserialize as ordinary world narration. Structured objects
//! explicitly declare `kind` (`narration`, `speech`, `channel`, `note`,
//! `system`, `heading`, `error`), `text`, and optional `speaker` (or `title`
//! alias for written notes) and `target`.

use crate::engine::narrative::NarrativeLineKind;
use serde::{Deserialize, Serialize};

/// A single pack-authored transcript entry.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum PackMessage {
    /// World narration: `"Warmth spreads from the {item}."`
    Narration(String),
    /// Explicitly styled transcript entry:
    /// `{ "kind": "speech", "speaker": "dad", "text": "Go get some rest." }`
    /// `{ "kind": "channel", "text": "Keep that close." }`
    /// `{ "kind": "note", "title": "Folded Note", "text": "..." }`
    /// `{ "kind": "system", "text": "INVENTORY UPDATED: {label}." }`
    Styled {
        kind: NarrativeLineKind,
        text: String,
        #[serde(default, alias = "title", skip_serializing_if = "Option::is_none")]
        speaker: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<String>,
    },
}

impl PackMessage {
    pub fn styled(kind: NarrativeLineKind, text: impl Into<String>) -> Self {
        PackMessage::Styled {
            kind,
            text: text.into(),
            speaker: None,
            target: None,
        }
    }

    pub fn text(&self) -> &str {
        match self {
            PackMessage::Narration(text) | PackMessage::Styled { text, .. } => text,
        }
    }

    pub fn kind(&self) -> NarrativeLineKind {
        match self {
            PackMessage::Narration(_) => NarrativeLineKind::Narration,
            PackMessage::Styled { kind, .. } => *kind,
        }
    }

    pub fn speaker(&self) -> Option<&str> {
        match self {
            PackMessage::Styled { speaker, .. } => speaker.as_deref(),
            PackMessage::Narration(_) => None,
        }
    }

    pub fn target(&self) -> Option<&str> {
        match self {
            PackMessage::Styled { target, .. } => target.as_deref(),
            PackMessage::Narration(_) => None,
        }
    }
}

impl From<String> for PackMessage {
    fn from(text: String) -> Self {
        PackMessage::Narration(text)
    }
}

impl From<&str> for PackMessage {
    fn from(text: &str) -> Self {
        PackMessage::Narration(text.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_strings_deserialize_as_world_narration() {
        let message: PackMessage = serde_json::from_str(r#""Warmth spreads from the {item}.""#)
            .expect("plain string message");
        assert_eq!(message.text(), "Warmth spreads from the {item}.");
        assert_eq!(message.kind(), NarrativeLineKind::Narration);
    }

    #[test]
    fn styled_objects_deserialize_channel_speech_note_and_system() {
        let channel: PackMessage =
            serde_json::from_str(r#"{"kind": "channel", "text": "Got it. {label} is ready."}"#)
                .expect("channel message");
        assert_eq!(channel.kind(), NarrativeLineKind::Channel);

        let system: PackMessage =
            serde_json::from_str(r#"{"kind": "system", "text": "INVENTORY UPDATED: {label}."}"#)
                .expect("system message");
        assert_eq!(system.kind(), NarrativeLineKind::System);

        let note: PackMessage = serde_json::from_str(
            r#"{"kind": "note", "title": "Folded Note", "text": "Run east."}"#,
        )
        .expect("note message");
        assert_eq!(note.kind(), NarrativeLineKind::Note);
        assert_eq!(note.speaker(), Some("Folded Note"));

        let speech: PackMessage = serde_json::from_str(
            r#"{"kind": "speech", "speaker": "dad", "target": "ella", "text": "Goodnight."}"#,
        )
        .expect("speech message");
        assert_eq!(speech.kind(), NarrativeLineKind::Speech);
        assert_eq!(speech.speaker(), Some("dad"));
        assert_eq!(speech.target(), Some("ella"));
    }

    #[test]
    fn malformed_styled_entries_are_rejected() {
        let error = serde_json::from_str::<PackMessage>(r#"{"kind": "channel"}"#).unwrap_err();
        assert!(error.is_data(), "{error}");

        let error =
            serde_json::from_str::<PackMessage>(r#"{"kind": "robot", "text": "No."}"#).unwrap_err();
        assert!(error.is_data(), "{error}");

        let error =
            serde_json::from_str::<PackMessage>(r#"{"text": "Missing kind."}"#).unwrap_err();
        assert!(error.is_data(), "{error}");
    }
}
