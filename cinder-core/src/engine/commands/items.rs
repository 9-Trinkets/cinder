use super::PlayerCommand;

pub(super) fn parse_item_command(trimmed: &str) -> Option<PlayerCommand> {
    let lower = trimmed.to_ascii_lowercase();

    // 1. Give to party member: `give <item> to <member>` or `hand <item> to <member>`
    parse_give_command(trimmed, &lower)
        // 2. Equipment must precede take so `take off X` is not interpreted as an
        // item named `off X`.
        .or_else(|| parse_equipment_command(trimmed))
        // 3. Take from member: `take <item> from <member>`
        .or_else(|| parse_take_from_member_command(trimmed, &lower))
        // 4. Take from room
        .or_else(|| {
            phrase_target(trimmed, &["take ", "pick up ", "get ", "pickup "])
                .map(|target| PlayerCommand::Take { target })
        })
        // 5. Drop
        .or_else(|| phrase_target(trimmed, &["drop "]).map(|target| PlayerCommand::Drop { target }))
        // 6. Use / Consume / Arm / Plant / Unlock
        .or_else(|| parse_use_or_unlock_command(trimmed))
}

fn parse_give_command(trimmed: &str, lower: &str) -> Option<PlayerCommand> {
    for prefix in &["give ", "hand "] {
        if let Some(rest) = lower.strip_prefix(prefix) {
            let actual_rest = trimmed[prefix.len()..].trim();
            if actual_rest.is_empty() {
                continue;
            }
            if let Some(to_idx) = rest.rfind(" to ") {
                let before_to = actual_rest[..to_idx].trim();
                let before_to_lower = rest[..to_idx].trim();
                let to_actor = actual_rest[to_idx + 4..].trim().to_string();
                if let Some(from_idx) = before_to_lower.rfind(" from ") {
                    let item_target = before_to[..from_idx].trim().to_string();
                    let from_actor = before_to[from_idx + 6..].trim().to_string();
                    if !item_target.is_empty() && !from_actor.is_empty() && !to_actor.is_empty() {
                        return Some(PlayerCommand::TransferBetweenPartyMembers {
                            item_target,
                            from_actor_reference: from_actor,
                            to_actor_reference: to_actor,
                        });
                    }
                }
                return Some(PlayerCommand::GiveToPartyMember {
                    item_target: before_to.to_string(),
                    actor_reference: to_actor,
                });
            }
            return Some(PlayerCommand::GiveToPartyMember {
                item_target: actual_rest.to_string(),
                actor_reference: String::new(),
            });
        }
    }
    None
}

fn parse_equipment_command(trimmed: &str) -> Option<PlayerCommand> {
    if let Some(target) = phrase_target(
        trimmed,
        &[
            "equip ",
            "wear ",
            "wield ",
            "ready ",
            "draw ",
            "slide ",
            "put on ",
            "take up ",
            "grip ",
            "arm with ",
        ],
    ) {
        return Some(PlayerCommand::Equip { target });
    }
    phrase_target(
        trimmed,
        &[
            "unequip ",
            "take off ",
            "stow ",
            "remove ",
            "sheathe ",
            "put away ",
            "set down ",
        ],
    )
    .map(|target| PlayerCommand::Unequip { target })
}

fn parse_take_from_member_command(trimmed: &str, lower: &str) -> Option<PlayerCommand> {
    for prefix in &["take ", "pick up ", "get ", "pickup "] {
        if let Some(rest) = lower.strip_prefix(prefix) {
            let actual_rest = trimmed[prefix.len()..].trim();
            if let Some(idx) = rest.find(" from ") {
                let item_target = actual_rest[..idx].trim().to_string();
                let actor_reference = actual_rest[idx + 6..].trim().to_string();
                if !item_target.is_empty() && !actor_reference.is_empty() {
                    return Some(PlayerCommand::TakeFromPartyMember {
                        item_target,
                        actor_reference,
                    });
                }
            }
        }
    }
    None
}

fn parse_use_or_unlock_command(trimmed: &str) -> Option<PlayerCommand> {
    if let Some(mut target) = phrase_target(
        trimmed,
        &[
            "use ", "eat ", "drink ", "consume ", "swallow ", "quaff ", "apply ", "read ",
            "plant ", "arm ", "set ", "lay ", "deploy ", "string ", "throw ",
        ],
    ) {
        if let Some((item_part, _)) = target
            .split_once(" on ")
            .or_else(|| target.split_once(" with "))
        {
            target = item_part.trim().to_string();
        }
        return Some(PlayerCommand::Use { target });
    }

    if let Some(target) = phrase_target(trimmed, &["unlock "])
        && let Some((_, key_part)) = target.split_once(" with ")
    {
        let key = key_part.trim();
        if !key.is_empty() {
            return Some(PlayerCommand::Use {
                target: key.to_string(),
            });
        }
    }
    None
}

fn phrase_target(trimmed: &str, prefixes: &[&str]) -> Option<String> {
    let lower = trimmed.to_ascii_lowercase();
    prefixes.iter().find_map(|prefix| {
        lower.strip_prefix(prefix).and_then(|_| {
            let target = trimmed[prefix.len()..].trim();
            (!target.is_empty()).then(|| target.to_string())
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn take_and_drop_phrases_resolve() {
        assert!(matches!(
            parse_item_command("take ring"),
            Some(PlayerCommand::Take { target }) if target == "ring"
        ));
        assert!(matches!(
            parse_item_command("pick up scroll"),
            Some(PlayerCommand::Take { target }) if target == "scroll"
        ));
        assert!(matches!(
            parse_item_command("get coffee"),
            Some(PlayerCommand::Take { target }) if target == "coffee"
        ));
        assert!(matches!(
            parse_item_command("pickup badge"),
            Some(PlayerCommand::Take { target }) if target == "badge"
        ));
        assert!(matches!(
            parse_item_command("drop the cracked scroll"),
            Some(PlayerCommand::Drop { target }) if target == "the cracked scroll"
        ));
    }

    #[test]
    fn equipment_phrases_resolve() {
        assert!(matches!(
            parse_item_command("equip iron chisel"),
            Some(PlayerCommand::Equip { target }) if target == "iron chisel"
        ));
        assert!(matches!(
            parse_item_command("wear leaf helm"),
            Some(PlayerCommand::Equip { target }) if target == "leaf helm"
        ));
        assert!(matches!(
            parse_item_command("wield leaf spear"),
            Some(PlayerCommand::Equip { target }) if target == "leaf spear"
        ));
        assert!(matches!(
            parse_item_command("unequip iron chisel"),
            Some(PlayerCommand::Unequip { target }) if target == "iron chisel"
        ));
        assert!(matches!(
            parse_item_command("take off leaf helm"),
            Some(PlayerCommand::Unequip { target }) if target == "leaf helm"
        ));
        assert!(matches!(
            parse_item_command("stow leaf spear"),
            Some(PlayerCommand::Unequip { target }) if target == "leaf spear"
        ));
        assert!(matches!(
            parse_item_command("take up the spear"),
            Some(PlayerCommand::Equip { target }) if target == "the spear"
        ));
        assert!(matches!(
            parse_item_command("set down the spear"),
            Some(PlayerCommand::Unequip { target }) if target == "the spear"
        ));
    }

    #[test]
    fn bare_item_verbs_do_not_resolve() {
        for input in [
            "take", "drop", "equip", "unequip", "give", "hand", "use", "eat", "drink", "consume",
        ] {
            assert!(parse_item_command(input).is_none());
        }
    }

    #[test]
    fn use_and_consume_phrases_resolve() {
        assert!(matches!(
            parse_item_command("use date flatbread"),
            Some(PlayerCommand::Use { target }) if target == "date flatbread"
        ));
        assert!(matches!(
            parse_item_command("eat date flatbread"),
            Some(PlayerCommand::Use { target }) if target == "date flatbread"
        ));
        assert!(matches!(
            parse_item_command("eat bread"),
            Some(PlayerCommand::Use { target }) if target == "bread"
        ));
        assert!(matches!(
            parse_item_command("drink healing potion"),
            Some(PlayerCommand::Use { target }) if target == "healing potion"
        ));
        assert!(matches!(
            parse_item_command("consume flatbread"),
            Some(PlayerCommand::Use { target }) if target == "flatbread"
        ));
        assert!(matches!(
            parse_item_command("read spawn scroll"),
            Some(PlayerCommand::Use { target }) if target == "spawn scroll"
        ));
        assert!(matches!(
            parse_item_command("use key on cage"),
            Some(PlayerCommand::Use { target }) if target == "key"
        ));
        assert!(matches!(
            parse_item_command("use leaf paste on wounds"),
            Some(PlayerCommand::Use { target }) if target == "leaf paste"
        ));
        assert!(matches!(
            parse_item_command("unlock gate with gate key"),
            Some(PlayerCommand::Use { target }) if target == "gate key"
        ));
        assert!(matches!(
            parse_item_command("arm mine"),
            Some(PlayerCommand::Use { target }) if target == "mine"
        ));
        assert!(matches!(
            parse_item_command("plant solar_spark_mine"),
            Some(PlayerCommand::Use { target }) if target == "solar_spark_mine"
        ));
        assert!(matches!(
            parse_item_command("set mine"),
            Some(PlayerCommand::Use { target }) if target == "mine"
        ));
        assert!(matches!(
            parse_item_command("lay spark mine"),
            Some(PlayerCommand::Use { target }) if target == "spark mine"
        ));
        assert!(matches!(
            parse_item_command("deploy solar spark mine"),
            Some(PlayerCommand::Use { target }) if target == "solar spark mine"
        ));
        assert!(matches!(
            parse_item_command("string wire"),
            Some(PlayerCommand::Use { target }) if target == "wire"
        ));
        assert!(matches!(
            parse_item_command("throw sun jar"),
            Some(PlayerCommand::Use { target }) if target == "sun jar"
        ));
    }

    #[test]
    fn party_item_transfer_phrases_resolve() {
        assert!(matches!(
            parse_item_command("give iron sword to blair"),
            Some(PlayerCommand::GiveToPartyMember { item_target, actor_reference })
                if item_target == "iron sword" && actor_reference == "blair"
        ));
        assert!(matches!(
            parse_item_command("hand healing potion to dark golem"),
            Some(PlayerCommand::GiveToPartyMember { item_target, actor_reference })
                if item_target == "healing potion" && actor_reference == "dark golem"
        ));
        assert!(matches!(
            parse_item_command("take iron sword from blair"),
            Some(PlayerCommand::TakeFromPartyMember { item_target, actor_reference })
                if item_target == "iron sword" && actor_reference == "blair"
        ));
        assert!(matches!(
            parse_item_command("get shield from companion-1"),
            Some(PlayerCommand::TakeFromPartyMember { item_target, actor_reference })
                if item_target == "shield" && actor_reference == "companion-1"
        ));
    }
}
