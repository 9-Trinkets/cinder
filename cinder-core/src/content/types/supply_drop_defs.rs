use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SupplyDropItem {
    pub item_id: String,
    #[serde(default = "default_count_one")]
    pub count: u32,
}

fn default_count_one() -> u32 {
    1
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SupplyDropAnnouncement {
    #[serde(default)]
    pub speaker: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SupplyDropDefinition {
    pub id: String,
    #[serde(default)]
    pub min_rank: u32,
    #[serde(default)]
    pub min_wave: Option<usize>,
    #[serde(default)]
    pub room_id: String,
    #[serde(default)]
    pub crate_feature_id: String,
    #[serde(default)]
    pub announcement: Option<SupplyDropAnnouncement>,
    #[serde(default)]
    pub items: Vec<SupplyDropItem>,
}
