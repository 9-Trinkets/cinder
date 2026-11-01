use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShellMenuDefinition {
    #[serde(default)]
    pub items: Vec<ShellMenuItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShellMenuItem {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub children: Vec<ShellMenuItem>,
}
