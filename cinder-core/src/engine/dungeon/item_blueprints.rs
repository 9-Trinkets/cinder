use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeneratedItemTemplate {
    #[default]
    TradeGood,
    Weapon,
    Armor,
    Accessory,
}

impl GeneratedItemTemplate {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TradeGood => "trade_good",
            Self::Weapon => "weapon",
            Self::Armor => "armor",
            Self::Accessory => "accessory",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratedItemBlueprint {
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub template: GeneratedItemTemplate,
}
