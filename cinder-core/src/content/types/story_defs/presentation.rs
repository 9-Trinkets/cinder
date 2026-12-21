use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MenuTriggerMode {
    Agreement,
    IntentClarified,
    #[default]
    AnySpeak,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OpeningMenuDefinition {
    pub id: String,
    #[serde(default)]
    pub actor_id: String,
    #[serde(default)]
    pub stage_id: String,
    #[serde(default)]
    pub trigger_mode: MenuTriggerMode,
    #[serde(default)]
    pub dynamic: bool,
    #[serde(default)]
    pub generation_role: String,
    #[serde(default)]
    pub proposal_line: String,
    #[serde(default)]
    pub intent_guidance: String,
    #[serde(default)]
    pub selection_prompt: String,
    #[serde(default)]
    pub invalid_choice_text: String,
    #[serde(default)]
    pub selection_confirmation: String,
    #[serde(default)]
    pub selection_var_key: String,
    #[serde(default)]
    pub selection_id_var_key: String,
    #[serde(default)]
    pub max_selections: usize,
    #[serde(default)]
    pub min_selections: usize,
    /// The choices are only offered, and only accepted, while the player is in
    /// the same room as `actor_id`. Away from that actor the menu waits.
    #[serde(default)]
    pub requires_actor_present: bool,
    #[serde(default)]
    pub multi_selection_var_keys: Vec<String>,
    #[serde(default)]
    pub multi_selection_room_var_keys: Vec<String>,
    #[serde(default)]
    pub multi_selection_host_var_keys: Vec<String>,
    #[serde(default)]
    pub opening_narrative_lines: Vec<String>,
    #[serde(default)]
    pub narrative_lines: Vec<String>,
    #[serde(default)]
    pub options: Vec<OpeningMenuOptionDefinition>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActorRelocationDefinition {
    pub actor_id: String,
    pub to_room_id: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OpeningMenuOptionDefinition {
    pub id: String,
    pub title: String,
    pub menu_text: String,
    #[serde(default)]
    pub narrative_lines: Vec<String>,
    #[serde(default)]
    pub room_id: String,
    #[serde(default)]
    pub host_actor_id: String,
}

/// How a movie is presented.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MovieStyle {
    /// A card in the pack's own look that covers the transcript: a page, a title
    /// card, a passing of time. Each frame fades into the next.
    #[default]
    Card,
}

/// Look of a `card` movie. Every setting is optional and falls back to the pack
/// theme, so a pack with no settings gets a plain dark card in its prose font.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MovieCardDefinition {
    /// Card background: a theme color name (`base`, `surface`, `overlay`, ...)
    /// or a CSS color. Empty uses the theme's base color.
    #[serde(default)]
    pub background: String,
    /// Text color, as for `background`. Empty uses the theme's text color.
    #[serde(default)]
    pub text_color: String,
    /// `prose`, `mono` or `hand`. `hand` uses the theme's handwriting font.
    #[serde(default)]
    pub font: String,
    /// `center` or `left`.
    #[serde(default)]
    pub align: String,
    /// A slow layer behind the text: `none`, `drift`, `snow`, `rain` or `leaves`.
    #[serde(default)]
    pub ambient: String,
    /// How text appears: `fade` or `type` (one letter at a time).
    #[serde(default)]
    pub reveal: String,
    /// How long a frame takes to fade into the next, in milliseconds.
    #[serde(default)]
    pub fade_ms: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OpeningMovieDefinition {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub match_value: String,
    #[serde(default)]
    pub style: MovieStyle,
    #[serde(default)]
    pub card: MovieCardDefinition,
    #[serde(default)]
    pub frames: Vec<OpeningMovieFrameDefinition>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OpeningMovieFrameDefinition {
    /// A short line set apart above the text, such as a date or a place.
    #[serde(default)]
    pub heading: String,
    /// Background tint for this frame (a theme color name or CSS color). Changing
    /// it from frame to frame shows a change of season or time of day.
    #[serde(default)]
    pub tint: String,
    /// Text color for this frame, as for the card's `text_color`. Empty keeps the
    /// card's, so a dark frame can carry light text.
    #[serde(default)]
    pub text_color: String,
    /// A slow layer for this frame, as for the card's `ambient`. Empty keeps the
    /// card's.
    #[serde(default)]
    pub ambient: String,
    #[serde(default)]
    pub text: String,
    /// Take the text from an item's description, so a card can show a page the
    /// player has already read without writing it twice.
    #[serde(default)]
    pub text_item: String,
    #[serde(default)]
    pub duration_ms: u64,
    /// Hold this frame until the player clicks or taps, however long it takes to
    /// read. Without it the frame moves on by itself after `duration_ms`.
    #[serde(default)]
    pub wait_for_click: bool,
}
