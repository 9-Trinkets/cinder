use super::ContentPack;
use crate::content::types::PackMessage;
use crate::engine::narrative::NarrativeLineKind;

impl ContentPack {
    /// Raw pack-authored message definition, if the pack defines it.
    pub fn pack_message(&self, key: &str) -> Option<&PackMessage> {
        self.messages.get(key)
    }

    /// Template for a pack-authored engine message, if the pack defines it.
    pub fn message(&self, key: &str) -> Option<&str> {
        self.messages.get(key).map(|message| message.text())
    }

    /// Line kind of a pack-authored engine message. Unknown keys default to
    /// world narration.
    pub fn message_kind(&self, key: &str) -> NarrativeLineKind {
        self.messages
            .get(key)
            .map(PackMessage::kind)
            .unwrap_or_default()
    }

    /// Optional speaker actor ID for a speaker-voiced pack message.
    pub fn message_speaker(&self, key: &str) -> Option<&str> {
        self.messages.get(key).and_then(PackMessage::speaker)
    }

    /// Optional target actor ID for a speaker-voiced pack message.
    pub fn message_target(&self, key: &str) -> Option<&str> {
        self.messages.get(key).and_then(PackMessage::target)
    }

    /// Render a pack-authored engine message, if the pack defines it.
    pub fn render_message(&self, key: &str, replacements: &[(&str, &str)]) -> Option<String> {
        self.render_template(self.message(key)?, replacements)
            .into()
    }

    /// Renders a pack message key if defined, otherwise treats the input itself
    /// as a `{placeholder}` template.
    pub fn render_message_or_template(
        &self,
        key_or_template: &str,
        replacements: &[(&str, &str)],
    ) -> String {
        self.render_message(key_or_template, replacements)
            .unwrap_or_else(|| self.render_template(key_or_template, replacements))
    }

    /// Player-facing name of a stat (`stat.<id>` message), falling back to the
    /// raw id for packs that do not define one.
    pub fn stat_label(&self, stat_id: &str) -> String {
        self.message(&format!("stat.{stat_id}"))
            .unwrap_or(stat_id)
            .to_string()
    }

    /// Joins display labels with the locale's list separator (`, ` in English,
    /// `、` in Chinese).
    pub fn join_list<S: AsRef<str>>(&self, items: &[S]) -> String {
        let separator = self.message("list.separator").unwrap_or(", ");
        items
            .iter()
            .map(AsRef::as_ref)
            .collect::<Vec<_>>()
            .join(separator)
    }

    /// Joins labels as natural prose ("a and b", "a, b, and c"), using the
    /// locale's `list.*` messages for the conjunctions.
    pub fn join_list_natural(&self, mut items: Vec<String>) -> Option<String> {
        match items.len() {
            0 => None,
            1 => items.pop(),
            2 => {
                let template = self.message("list.pair").unwrap_or("{a} and {b}");
                Some(self.render_template(template, &[("a", &items[0]), ("b", &items[1])]))
            }
            _ => {
                let last = items.pop().expect("non-empty list");
                let template = self.message("list.last").unwrap_or("{rest}, and {last}");
                let rest = self.join_list(&items);
                Some(self.render_template(template, &[("rest", &rest), ("last", &last)]))
            }
        }
    }

    pub fn render_template(&self, template: &str, replacements: &[(&str, &str)]) -> String {
        let mut rendered = template.to_string();
        for (key, value) in replacements {
            rendered = rendered.replace(&format!("{{{key}}}"), value);
        }
        clean_double_determiners(&rendered)
    }
}

fn clean_double_determiners(text: &str) -> String {
    let mut result = text.to_string();
    let patterns = [
        (" from the The ", " from the "),
        (" to the The ", " to the "),
        (" in the The ", " in the "),
        (" into the The ", " into the "),
        (" toward the The ", " toward the "),
        (" the The ", " the "),
        (" the the ", " the "),
        (" The The ", " The "),
        (" a A ", " a "),
        (" a a ", " a "),
        (" an An ", " an "),
        (" an an ", " an "),
    ];
    for (from, to) in patterns {
        while result.contains(from) {
            result = result.replace(from, to);
        }
    }
    result
}
