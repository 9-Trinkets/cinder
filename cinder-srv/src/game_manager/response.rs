use cinder_core::engine::runtime::CinderRuntime;
use serde::Serialize;

use super::ui::UiSnapshot;

#[derive(Clone, Serialize)]
pub struct MovieFrameData {
    pub text: String,
    pub duration_ms: u64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub heading: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tint: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text_color: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub ambient: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub wait_for_click: bool,
}

/// Look of a card movie, as the pack set it. Empty settings use the theme.
#[derive(Clone, Serialize)]
pub struct MovieCardData {
    pub background: String,
    pub text_color: String,
    pub font: String,
    pub align: String,
    pub ambient: String,
    pub reveal: String,
    pub fade_ms: u64,
}

#[derive(Clone, Serialize)]
pub struct MovieData {
    pub title: String,
    /// `frames` or `card`.
    pub style: String,
    pub card: MovieCardData,
    pub frames: Vec<MovieFrameData>,
    pub narrative_lines: Vec<cinder_core::engine::narrative::NarrativeLine>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub paced: bool,
}

#[derive(Clone, Serialize, Default)]
pub struct CommandResponse {
    /// The narrative lines produced by the command or tick, each tagged with its styling kind.
    #[serde(default)]
    pub lines: Vec<cinder_core::engine::narrative::NarrativeLine>,
    pub game_over: bool,
    pub movie: Option<MovieData>,
    pub ui_snapshot: Option<UiSnapshot>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub paced: bool,
}

impl CommandResponse {
    pub fn new(
        lines: Vec<cinder_core::engine::narrative::NarrativeLine>,
        game_over: bool,
        ui_snapshot: Option<UiSnapshot>,
    ) -> Self {
        CommandResponse {
            lines,
            game_over,
            ui_snapshot,
            ..Default::default()
        }
    }
}

pub fn consume_projector_sequence(runtime: &CinderRuntime, paced: bool) -> Option<MovieData> {
    let sequence = runtime.consume_pending_projector_sequence().ok()??;
    let narrative_lines = runtime
        .consume_pending_projector_narrative_lines()
        .ok()
        .unwrap_or_default()
        .into_iter()
        .map(|line| {
            cinder_core::engine::narrative::NarrativeLine::from_authored_text_for_pack(
                runtime.content(),
                line,
            )
        })
        .collect();
    let frames = sequence
        .frames
        .into_iter()
        .map(|frame| MovieFrameData {
            text: frame.text,
            duration_ms: frame.duration_ms,
            heading: frame.heading,
            tint: frame.tint,
            text_color: frame.text_color,
            ambient: frame.ambient,
            wait_for_click: frame.wait_for_click,
        })
        .collect();
    let style = match sequence.style {
        cinder_core::content::types::MovieStyle::Card => "card",
    };
    Some(MovieData {
        title: sequence.title,
        style: style.to_string(),
        card: MovieCardData {
            background: sequence.card.background,
            text_color: sequence.card.text_color,
            font: sequence.card.font,
            align: sequence.card.align,
            ambient: sequence.card.ambient,
            reveal: sequence.card.reveal,
            fade_ms: sequence.card.fade_ms,
        },
        frames,
        narrative_lines,
        paced,
    })
}
