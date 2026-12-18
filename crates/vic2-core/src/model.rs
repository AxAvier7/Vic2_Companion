//! Shared save game model. War-related types are a faithful port of
//! VickyWarAnalyzer; economy types live alongside them in future modules.

use serde::{Deserialize, Serialize};

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SaveMetadata {
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub player: String,
    #[serde(default)]
    pub start_date: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Attacker,
    Defender,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BattleResult {
    Yes,
    No,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BattleType {
    Land,
    Naval,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Unit {
    pub unit_type: String,
    pub count: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BattleSide {
    pub country: String,
    pub leader: String,
    pub units: Vec<Unit>,
    pub losses: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Battle {
    pub date: String,
    pub name: String,
    pub location: i64,
    pub result: Option<BattleResult>,
    pub battle_type: BattleType,
    pub attacker: BattleSide,
    pub defender: BattleSide,
    pub total_losses: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JoinedCountry {
    pub tag: String,
    pub side: Side,
    pub start_date: String,
    pub end_date: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WarGoal {
    pub state_province_id: i64,
    pub casus_belli: String,
    pub country: String,
    pub actor: String,
    pub receiver: String,
    pub date: String,
    pub score: f64,
    pub change: f64,
    pub fulfilled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct War {
    pub name: String,
    #[serde(default)]
    pub active: bool,
    pub original_attacker: String,
    pub original_defender: String,
    pub attacker: String,
    pub defender: String,
    pub action: String,
    pub start_date: String,
    pub end_date: String,
    pub casus_belli: String,
    pub original_wargoal: WarGoal,
    pub joined_countries: Vec<JoinedCountry>,
    pub battles: Vec<Battle>,
    pub war_goals: Vec<WarGoal>,
}

/// Full result of a war-only pass over a save game.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WarReport {
    pub metadata: SaveMetadata,
    pub wars: Vec<War>,
}

/// A country reference shared by every analysis module.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CountryRef {
    pub tag: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NamedFlag {
    pub tag: String,
    #[serde(skip_serializing_if = "is_false")]
    pub known: bool,
}
