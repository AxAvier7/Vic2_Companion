//! War extraction: converts the raw war blocks of a save file into the
//! structured model used by VickyWarAnalyzer.

use crate::model::*;
use crate::value::{Block, Value};

/// Same list as `ee.tkasekamp.vickywaranalyzer.util.Reference.navalUnitsList`.
pub const NAVAL_UNITS: &[&str] = &[
    "clipper_transport",
    "commerce_raider",
    "cruiser",
    "dreadnougth",
    "frigate",
    "ironclad",
    "manowar",
    "monitor",
    "steam_transport",
    "battleship",
];

/// Converts a top-level `active_war` / `previous_war` block into a [`War`].
pub fn war_from_block(block: &Block, active: bool) -> War {
    let mut war = War {
        name: block.get_scalar_string("name"),
        active,
        original_attacker: String::new(),
        original_defender: String::new(),
        attacker: String::new(),
        defender: String::new(),
        action: block.get_scalar_string("action"),
        start_date: String::new(),
        end_date: String::new(),
        casus_belli: String::new(),
        original_wargoal: WarGoal::default(),
        joined_countries: Vec::new(),
        battles: Vec::new(),
        war_goals: Vec::new(),
    };

    if let Some(orig) = block.get_block("original_wargoal") {
        war.original_wargoal = parse_wargoal(orig);
    }

    if let Some(history) = block.get_block("history") {
        // Walk history in order. Older saves put `battle` / `war_goal` blocks
        // directly under `history`, while newer ones wrap them in dated blocks.
        let mut current_date = String::new();
        let mut last_defender_removal: Option<String> = None;
        for (key, value) in &history.fields {
            let Value::Block(sub) = value else {
                continue;
            };
            if looks_like_date(key) {
                current_date = key.clone();
                process_dated_block(
                    &mut war,
                    &current_date,
                    sub,
                    active,
                    &mut last_defender_removal,
                );
            } else if key.eq_ignore_ascii_case("battle") {
                war.battles.push(parse_battle(&current_date, sub));
            } else if key.eq_ignore_ascii_case("war_goal") {
                war.war_goals.push(parse_wargoal_at(&current_date, sub));
            }
        }
        if !active {
            if let Some(d) = last_defender_removal {
                war.end_date = d;
            }
        }
    }

    // Active wars keep their `war_goal` blocks at war level, after `history`.
    for (key, value) in &block.fields {
        if key.eq_ignore_ascii_case("war_goal") {
            if let Value::Block(goal) = value {
                war.war_goals.push(parse_wargoal_at("", goal));
            }
        }
    }

    // `attacker` / `defender` / `original_*` may be listed directly on the war.
    // A war can have repeated `defender` lines; the first one is the original.
    if let Some(v) = first_scalar(block, "attacker") {
        war.attacker = v.to_owned();
    }
    if let Some(v) = first_scalar(block, "defender") {
        war.defender = v.to_owned();
    }

    let original_attacker = block.get_scalar_string("original_attacker");
    war.original_attacker = if original_attacker == "---" {
        war.joined_countries
            .iter()
            .find(|c| c.side == Side::Attacker)
            .map(|c| c.tag.clone())
            .unwrap_or_default()
    } else {
        original_attacker
    };
    let original_defender = block.get_scalar_string("original_defender");
    war.original_defender = if original_defender == "---" {
        war.joined_countries
            .iter()
            .find(|c| c.side == Side::Defender)
            .map(|c| c.tag.clone())
            .unwrap_or_default()
    } else {
        original_defender
    };

    if war.attacker.is_empty() {
        war.attacker = war.original_attacker.clone();
    }
    if war.defender.is_empty() {
        war.defender = war.original_defender.clone();
    }

    war.start_date = war
        .joined_countries
        .first()
        .map(|c| c.start_date.clone())
        .unwrap_or_default();

    if !war.original_wargoal.casus_belli.is_empty() {
        war.casus_belli = war.original_wargoal.casus_belli.clone();
    } else if let Some(first) = war.war_goals.first() {
        war.casus_belli = first.casus_belli.clone();
    }

    war
}

fn first_scalar<'a>(block: &'a Block, key: &str) -> Option<&'a str> {
    block.fields.iter().find_map(|(k, v)| {
        if k.eq_ignore_ascii_case(key) {
            if let Value::Scalar(s) = v {
                return Some(s.as_str());
            }
        }
        None
    })
}

fn process_dated_block(
    war: &mut War,
    date: &str,
    dated: &Block,
    active: bool,
    last_defender_removal: &mut Option<String>,
) {
    for (field, fval) in &dated.fields {
        let Value::Scalar(scalar) = fval else {
            if let Value::Block(b) = fval {
                if field.eq_ignore_ascii_case("battle") {
                    war.battles.push(parse_battle(date, b));
                } else if field.eq_ignore_ascii_case("war_goal") {
                    war.war_goals.push(parse_wargoal_at(date, b));
                }
            }
            continue;
        };
        match field.as_str() {
            "add_attacker" => {
                war.joined_countries.push(JoinedCountry {
                    tag: scalar.clone(),
                    side: Side::Attacker,
                    start_date: date.to_owned(),
                    end_date: String::new(),
                });
            }
            "add_defender" => {
                war.joined_countries.push(JoinedCountry {
                    tag: scalar.clone(),
                    side: Side::Defender,
                    start_date: date.to_owned(),
                    end_date: String::new(),
                });
            }
            "rem_attacker" => {
                for c in war
                    .joined_countries
                    .iter_mut()
                    .filter(|c| c.side == Side::Attacker && c.tag == *scalar)
                {
                    c.end_date = date.to_owned();
                }
            }
            "rem_defender" => {
                for c in war
                    .joined_countries
                    .iter_mut()
                    .filter(|c| c.side == Side::Defender && c.tag == *scalar)
                {
                    c.end_date = date.to_owned();
                }
                if !active {
                    *last_defender_removal = Some(date.to_owned());
                }
            }
            _ => {}
        }
    }
}

fn looks_like_date(key: &str) -> bool {
    key.as_bytes()
        .first()
        .map(|b| b.is_ascii_digit())
        .unwrap_or(false)
        && key.contains('.')
}

fn parse_battle(date: &str, block: &Block) -> Battle {
    let attacker = parse_battle_side(block.get_block("attacker"));
    let defender = parse_battle_side(block.get_block("defender"));
    let result = match block.get_scalar("result") {
        Some("yes") => Some(BattleResult::Yes),
        Some("no") => Some(BattleResult::No),
        _ => None,
    };
    let battle_type = if attacker
        .units
        .first()
        .map(|u| NAVAL_UNITS.contains(&u.unit_type.as_str()))
        .unwrap_or(false)
    {
        BattleType::Naval
    } else {
        BattleType::Land
    };
    Battle {
        date: date.to_owned(),
        name: block.get_scalar_string("name"),
        location: block
            .get_scalar("location")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0),
        result,
        battle_type,
        total_losses: attacker.losses + defender.losses,
        attacker,
        defender,
    }
}

fn parse_battle_side(block: Option<&Block>) -> BattleSide {
    let Some(block) = block else {
        return BattleSide::default();
    };
    let mut side = BattleSide {
        country: block.get_scalar_string("country"),
        leader: block.get_scalar_string("leader"),
        units: Vec::new(),
        losses: block
            .get_scalar("losses")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0),
    };
    for (key, value) in &block.fields {
        if let Value::Scalar(raw) = value {
            if matches!(key.as_str(), "country" | "leader" | "losses") {
                continue;
            }
            if let Ok(count) = raw.parse::<i64>() {
                side.units.push(Unit {
                    unit_type: key.clone(),
                    count,
                });
            }
        }
    }
    side
}

fn parse_wargoal(block: &Block) -> WarGoal {
    WarGoal {
        state_province_id: block
            .get_scalar("state_province_id")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0),
        casus_belli: block.get_scalar_string("casus_belli"),
        country: block.get_scalar_string("country"),
        actor: block.get_scalar_string("actor"),
        receiver: block.get_scalar_string("receiver"),
        date: block.get_scalar_string("date"),
        score: block
            .get_scalar("score")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.0),
        change: block
            .get_scalar("change")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.0),
        fulfilled: block.get_scalar("is_fulfilled") == Some("yes"),
    }
}

fn parse_wargoal_at(date: &str, block: &Block) -> WarGoal {
    let mut goal = parse_wargoal(block);
    if goal.date.is_empty() {
        goal.date = date.to_owned();
    }
    goal
}
