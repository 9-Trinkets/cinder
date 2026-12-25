mod sanitize;

pub use sanitize::{normalize_utterance, strip_outer_quotes};

use serde::{Deserialize, Serialize};

/// How a narrative line should be presented. Styling is decided here, in the
/// engine, rather than inferred by the client from text formatting, so the
/// transcript never has to parse room headings or error prefixes out of prose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NarrativeLineKind {
    /// Default prose.
    #[default]
    Narration,
    /// A scene/room heading (e.g. `== Lounge ==`).
    Heading,
    /// The player's own echoed command (`> place marker`).
    Player,
    /// A system/error feedback line.
    Error,
    /// A cold, system-voice teaching line (e.g. sigil instructions at the
    /// start of a level). Distinct from prose and from error feedback.
    System,
    /// A remote comms message (e.g. the handler's radio check-ins over the
    /// handler-comms channel). Distinct from spoken-in-room dialogue.
    Channel,
    /// In-room spoken dialogue with structured speaker and optional target.
    Speech,
    /// A written artifact, handwritten note, letter, or diary excerpt.
    Note,
}

/// A single line of narrative output, tagged with how it should be styled.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NarrativeLine {
    pub kind: NarrativeLineKind,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// Declared by a pack through the `narrate_message` hook effect's optional
    /// `generate_commentary` flag. Marks the line for a post-reduce upgrade:
    /// the fallback text is replaced with generated commentary drawn from a
    /// pack-authored prompt template. Never serialized: it is a transient
    /// in-process signal between the reducer and the turn runner.
    #[serde(default, skip_serializing)]
    pub pending_commentary_upgrade: Option<PendingCommentaryUpgrade>,
    /// Pending upgrade for autonomous offscreen combat dispatches. Replaced
    /// with an in-character LLM voice message during turn runner execution.
    #[serde(default, skip_serializing)]
    pub pending_comms_upgrade: Option<PendingCommsUpgrade>,
}

/// Context a flagged `narrate_message` line carries into the transition
/// commentary upgrade pass. Rooms come from the hook input (movement events),
/// so the engine never hardcodes which areas the pack considers milestones.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingCommentaryUpgrade {
    pub from_room_id: String,
    pub to_room_id: String,
    /// The rendered pack message that becomes the fallback when generation is
    /// unavailable or the pack's template asks for it.
    pub fallback_text: String,
}

/// High-level combat milestone reported over tactical comms by an offscreen party member.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommsMilestone {
    Contact,
    LowHealth,
    AllyDown,
    AreaCleared,
    PeriodicStatus,
}

/// Context an offscreen comms dispatch line carries into the character voice generation pass.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingCommsUpgrade {
    pub reporter_id: String,
    pub reporter_name: String,
    pub room_id: String,
    pub room_name: String,
    pub milestone: CommsMilestone,
    pub fallback_text: String,
    pub enemies_remaining: usize,
    pub ally_names: Vec<String>,
}

impl NarrativeLine {
    pub fn narration(text: impl Into<String>) -> Self {
        Self {
            kind: NarrativeLineKind::Narration,
            text: text.into(),
            speaker: None,
            target: None,
            pending_commentary_upgrade: None,
            pending_comms_upgrade: None,
        }
    }

    pub fn heading(text: impl Into<String>) -> Self {
        Self {
            kind: NarrativeLineKind::Heading,
            text: text.into(),
            speaker: None,
            target: None,
            pending_commentary_upgrade: None,
            pending_comms_upgrade: None,
        }
    }

    pub fn player(text: impl Into<String>) -> Self {
        Self {
            kind: NarrativeLineKind::Player,
            text: text.into(),
            speaker: None,
            target: None,
            pending_commentary_upgrade: None,
            pending_comms_upgrade: None,
        }
    }

    pub fn error(text: impl Into<String>) -> Self {
        Self {
            kind: NarrativeLineKind::Error,
            text: text.into(),
            speaker: None,
            target: None,
            pending_commentary_upgrade: None,
            pending_comms_upgrade: None,
        }
    }

    pub fn system(text: impl Into<String>) -> Self {
        Self {
            kind: NarrativeLineKind::System,
            text: text.into(),
            speaker: None,
            target: None,
            pending_commentary_upgrade: None,
            pending_comms_upgrade: None,
        }
    }

    pub fn channel(text: impl Into<String>) -> Self {
        Self {
            kind: NarrativeLineKind::Channel,
            text: text.into(),
            speaker: None,
            target: None,
            pending_commentary_upgrade: None,
            pending_comms_upgrade: None,
        }
    }

    pub fn channel_with_speaker(
        speaker: impl Into<String>,
        target: Option<String>,
        text: impl Into<String>,
    ) -> Self {
        Self {
            kind: NarrativeLineKind::Channel,
            text: text.into(),
            speaker: Some(speaker.into()),
            target,
            pending_commentary_upgrade: None,
            pending_comms_upgrade: None,
        }
    }

    pub fn speech(
        speaker: impl Into<String>,
        target: Option<String>,
        text: impl Into<String>,
    ) -> Self {
        Self {
            kind: NarrativeLineKind::Speech,
            text: text.into(),
            speaker: Some(speaker.into()),
            target,
            pending_commentary_upgrade: None,
            pending_comms_upgrade: None,
        }
    }

    pub fn comms_dispatch(
        speaker: impl Into<String>,
        text: impl Into<String>,
        upgrade: PendingCommsUpgrade,
    ) -> Self {
        Self {
            kind: NarrativeLineKind::Channel,
            text: text.into(),
            speaker: Some(speaker.into()),
            target: None,
            pending_commentary_upgrade: None,
            pending_comms_upgrade: Some(upgrade),
        }
    }

    pub fn note(header: Option<String>, text: impl Into<String>) -> Self {
        Self {
            kind: NarrativeLineKind::Note,
            text: text.into(),
            speaker: header,
            target: None,
            pending_commentary_upgrade: None,
            pending_comms_upgrade: None,
        }
    }
}

impl From<String> for NarrativeLine {
    fn from(text: String) -> Self {
        Self::narration(text)
    }
}

/// Convenience collection with typed push helpers, so handlers can say
/// `lines.narration(...)` / `lines.heading(...)` without wrapping each line.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NarrativeLines(pub Vec<NarrativeLine>);

impl NarrativeLines {
    pub fn narration(&mut self, text: impl Into<String>) {
        let text = text.into();
        if text.contains("\n\n") {
            for paragraph in text.split("\n\n") {
                let trimmed = paragraph.trim();
                if !trimmed.is_empty() {
                    self.0.push(NarrativeLine::narration(trimmed));
                }
            }
        } else {
            self.0.push(NarrativeLine::narration(text));
        }
    }

    pub fn note(&mut self, header: Option<String>, text: impl Into<String>) {
        self.0.push(NarrativeLine::note(header, text));
    }

    pub fn heading(&mut self, text: impl Into<String>) {
        self.0.push(NarrativeLine::heading(text));
    }

    pub fn player(&mut self, text: impl Into<String>) {
        self.0.push(NarrativeLine::player(text));
    }

    pub fn error(&mut self, text: impl Into<String>) {
        self.0.push(NarrativeLine::error(text));
    }

    pub fn system(&mut self, text: impl Into<String>) {
        self.0.push(NarrativeLine::system(text));
    }

    pub fn channel(&mut self, text: impl Into<String>) {
        self.0.push(NarrativeLine::channel(text));
    }

    pub fn channel_with_speaker(
        &mut self,
        speaker: impl Into<String>,
        target: Option<String>,
        text: impl Into<String>,
    ) {
        self.0
            .push(NarrativeLine::channel_with_speaker(speaker, target, text));
    }

    pub fn speech(
        &mut self,
        speaker: impl Into<String>,
        target: Option<String>,
        text: impl Into<String>,
    ) {
        self.0.push(NarrativeLine::speech(speaker, target, text));
    }

    pub fn comms_dispatch(
        &mut self,
        speaker: impl Into<String>,
        text: impl Into<String>,
        upgrade: PendingCommsUpgrade,
    ) {
        self.0
            .push(NarrativeLine::comms_dispatch(speaker, text, upgrade));
    }

    /// Extends from a stream of plain strings, each becoming structured narration or speech.
    pub fn extend_narration<I: IntoIterator<Item = String>>(&mut self, iter: I) {
        for text in iter {
            self.narration(text);
        }
    }

    /// Extends from already-typed lines, preserving each line's kind. Used by
    /// producers that decide styling themselves (the beat reducer, which emits
    /// a stage's completion message at whatever voice the pack gave it).
    pub fn extend_lines<I: IntoIterator<Item = NarrativeLine>>(&mut self, iter: I) {
        self.0.extend(iter);
    }

    /// Joins the line texts the way the turn text has historically been built.
    pub fn to_text(&self) -> String {
        self.0
            .iter()
            .map(|line| match line.kind {
                NarrativeLineKind::Heading => format!("== {} ==", line.text),
                NarrativeLineKind::Speech | NarrativeLineKind::Channel => {
                    if let Some(speaker) = &line.speaker {
                        if let Some(target) = &line.target {
                            format!("{speaker} (to {target}): {}", line.text)
                        } else {
                            format!("{speaker}: {}", line.text)
                        }
                    } else {
                        line.text.clone()
                    }
                }
                _ => line.text.clone(),
            })
            .collect::<Vec<_>>()
            .join("\n\n")
    }
}

impl std::ops::Deref for NarrativeLines {
    type Target = Vec<NarrativeLine>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for NarrativeLines {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl From<Vec<NarrativeLine>> for NarrativeLines {
    fn from(lines: Vec<NarrativeLine>) -> Self {
        Self(lines)
    }
}
