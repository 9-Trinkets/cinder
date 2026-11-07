use super::types::ItemDefinition;

/// Generates a list of first-class `ItemDefinition` husks for a given alien archetype,
/// each carrying a distinct, poignant personal keepsake from their previous life.
pub fn generate_dynamic_husks(
    archetype: &str,
    count: usize,
    start_index: usize,
) -> Vec<ItemDefinition> {
    let mut items = Vec::with_capacity(count);
    for i in 0..count {
        let index = start_index + i + 1;
        let item = generate_single_husk(archetype, index);
        items.push(item);
    }
    items
}

/// Parses an item ID or reference into its creature archetype and numeric index if it matches
/// the dynamic husk naming pattern (e.g. `slime_mite_husk_1`, `Slime_Mite_Husk_1`, `Slime Mite Husk #1`, `slime mite husk 1`).
pub fn parse_dynamic_husk_id(item_id: &str) -> Option<(String, usize)> {
    let lower = item_id.trim().to_ascii_lowercase();
    let (prefix, index_str) = lower
        .rsplit_once('_')
        .or_else(|| lower.rsplit_once(" #"))
        .or_else(|| lower.rsplit_once('#'))
        .or_else(|| lower.rsplit_once(' '))?;
    let index = index_str.trim().parse::<usize>().ok()?;
    let clean_prefix = prefix.replace(' ', "_");
    let archetype_raw = clean_prefix.strip_suffix("_husk")?;
    let archetype = match archetype_raw {
        "crawler" => "frost_crawler",
        "burrower" => "chitin_burrower",
        "hulk" => "spore_hulk",
        "strider" => "thorn_strider",
        other => other,
    };
    Some((archetype.to_string(), index))
}

pub fn generate_single_husk(archetype: &str, index: usize) -> ItemDefinition {
    match archetype {
        "slime_mite" => {
            let (desc, alias_item) = mite_keepsake(index);
            ItemDefinition {
                id: format!("slime_mite_husk_{index}"),
                label: format!("Slime Mite Husk #{index}"),
                description: desc,
                aliases: vec![
                    "slime_mite_husk".to_string(),
                    format!("slime_mite_husk_{index}"),
                    "husk".to_string(),
                    "mite husk".to_string(),
                    "slime mite husk".to_string(),
                    format!("mite husk {index}"),
                    format!("slime mite husk {index}"),
                    format!("husk {index}"),
                    alias_item.to_string(),
                    "corpse".to_string(),
                ],
                tags: vec![
                    "corpse".to_string(),
                    "husk".to_string(),
                    "bio_waste".to_string(),
                    "slime_mite_husk".to_string(),
                ],
                ..Default::default()
            }
        }
        "slime_stalker" => {
            let (desc, alias_item) = stalker_keepsake(index);
            ItemDefinition {
                id: format!("slime_stalker_husk_{index}"),
                label: format!("Slime Stalker Husk #{index}"),
                description: desc,
                aliases: vec![
                    "slime_stalker_husk".to_string(),
                    format!("slime_stalker_husk_{index}"),
                    "husk".to_string(),
                    "stalker husk".to_string(),
                    "slime stalker husk".to_string(),
                    format!("stalker husk {index}"),
                    format!("slime stalker husk {index}"),
                    format!("husk {index}"),
                    alias_item.to_string(),
                    "corpse".to_string(),
                ],
                tags: vec![
                    "corpse".to_string(),
                    "husk".to_string(),
                    "bio_waste".to_string(),
                    "slime_stalker_husk".to_string(),
                ],
                ..Default::default()
            }
        }
        "frost_crawler" => {
            let (desc, alias_item) = crawler_keepsake(index);
            ItemDefinition {
                id: format!("frost_crawler_husk_{index}"),
                label: format!("Frost Crawler Husk #{index}"),
                description: desc,
                aliases: vec![
                    "frost_crawler_husk".to_string(),
                    format!("frost_crawler_husk_{index}"),
                    "husk".to_string(),
                    "crawler husk".to_string(),
                    "frost crawler husk".to_string(),
                    format!("crawler husk {index}"),
                    format!("frost crawler husk {index}"),
                    format!("husk {index}"),
                    alias_item.to_string(),
                    "corpse".to_string(),
                ],
                tags: vec![
                    "corpse".to_string(),
                    "husk".to_string(),
                    "bio_waste".to_string(),
                    "frost_crawler_husk".to_string(),
                    "crawler_husk".to_string(),
                ],
                ..Default::default()
            }
        }
        "chitin_burrower" => {
            let (desc, alias_item) = burrower_keepsake(index);
            ItemDefinition {
                id: format!("chitin_burrower_husk_{index}"),
                label: format!("Chitin Burrower Husk #{index}"),
                description: desc,
                aliases: vec![
                    "chitin_burrower_husk".to_string(),
                    format!("chitin_burrower_husk_{index}"),
                    "husk".to_string(),
                    "burrower husk".to_string(),
                    "chitin burrower husk".to_string(),
                    format!("burrower husk {index}"),
                    format!("chitin burrower husk {index}"),
                    format!("husk {index}"),
                    alias_item.to_string(),
                    "corpse".to_string(),
                ],
                tags: vec![
                    "corpse".to_string(),
                    "husk".to_string(),
                    "bio_waste".to_string(),
                    "chitin_burrower_husk".to_string(),
                    "burrower_husk".to_string(),
                ],
                ..Default::default()
            }
        }
        "spore_hulk" => {
            let (desc, alias_item) = hulk_keepsake(index);
            ItemDefinition {
                id: format!("spore_hulk_husk_{index}"),
                label: format!("Spore Hulk Husk #{index}"),
                description: desc,
                aliases: vec![
                    "spore_hulk_husk".to_string(),
                    format!("spore_hulk_husk_{index}"),
                    "husk".to_string(),
                    "hulk husk".to_string(),
                    "spore hulk husk".to_string(),
                    format!("hulk husk {index}"),
                    format!("spore hulk husk {index}"),
                    format!("husk {index}"),
                    alias_item.to_string(),
                    "corpse".to_string(),
                ],
                tags: vec![
                    "corpse".to_string(),
                    "husk".to_string(),
                    "bio_waste".to_string(),
                    "spore_hulk_husk".to_string(),
                    "hulk_husk".to_string(),
                ],
                ..Default::default()
            }
        }
        "thorn_strider" => {
            let (desc, alias_item) = strider_keepsake(index);
            ItemDefinition {
                id: format!("thorn_strider_husk_{index}"),
                label: format!("Thorn Strider Husk #{index}"),
                description: desc,
                aliases: vec![
                    "thorn_strider_husk".to_string(),
                    format!("thorn_strider_husk_{index}"),
                    "husk".to_string(),
                    "strider husk".to_string(),
                    "thorn strider husk".to_string(),
                    format!("strider husk {index}"),
                    format!("thorn strider husk {index}"),
                    format!("husk {index}"),
                    alias_item.to_string(),
                    "corpse".to_string(),
                ],
                tags: vec![
                    "corpse".to_string(),
                    "husk".to_string(),
                    "bio_waste".to_string(),
                    "thorn_strider_husk".to_string(),
                    "strider_husk".to_string(),
                ],
                ..Default::default()
            }
        }
        _ => ItemDefinition {
            id: format!("{archetype}_husk_{index}"),
            label: format!("{archetype} Husk #{index}"),
            description: format!(
                "A deflated {archetype} husk. Frozen into the residue is a scorched human keepsake from the settlement."
            ),
            aliases: vec![format!("{archetype} husk"), format!("husk {index}")],
            tags: vec![
                "corpse".to_string(),
                "husk".to_string(),
                "bio_waste".to_string(),
            ],
            ..Default::default()
        },
    }
}

fn mite_keepsake(index: usize) -> (String, &'static str) {
    let pool = [
        (
            "A small, rubbery green slime sprout husk. Half-melted into the goo is a child's crudely carved wooden sparrow toy.",
            "sparrow toy",
        ),
        (
            "A small, rubbery green slime sprout husk. Half-melted into the goo is a hand-knitted woolen headscarf embroidered with yellow flowers.",
            "floral headscarf",
        ),
        (
            "A small, rubbery green slime sprout husk. Tangled in the frozen membrane is a dented tin whistle tied with a frayed red ribbon.",
            "tin whistle",
        ),
        (
            "A small, rubbery green slime sprout husk. Fused to the inner rim is a tarnished brass school attendance medal stamped with a child's name.",
            "attendance medal",
        ),
        (
            "A small, rubbery green slime sprout husk. Lodged deep in the gelatinous skin is a small drawstring pouch holding two polished blue glass marbles.",
            "glass marbles",
        ),
        (
            "A small, rubbery green slime sprout husk. Pressed into the frozen residue is a hand-folded foil star with creased edges.",
            "foil star",
        ),
        (
            "A small, rubbery green slime sprout husk. Trapped in the goo is a wooden spinning top painted with chipped red stripes.",
            "wooden spinning top",
        ),
        (
            "A small, rubbery green slime sprout husk. Fused into the underside is a small brass sleigh bell that rattles softly.",
            "brass bell",
        ),
    ];
    let (desc, alias) = pool[(index - 1) % pool.len()];
    (desc.to_string(), alias)
}

fn stalker_keepsake(index: usize) -> (String, &'static str) {
    let pool = [
        (
            "A deflated rubbery purple slime husk. Through the scorched residue, a tarnished brass wedding ring glints against the blackened ash, and a scorched photograph of two smiling children is stuck to a patch of coarse charred wool beneath.",
            "wedding ring",
        ),
        (
            "A deflated rubbery purple slime husk. Imbedded in the purple membrane is a folded ration voucher bearing a family signature and a hand-carved bone thimble.",
            "bone thimble",
        ),
        (
            "A deflated rubbery purple slime husk. Underneath the gelatinous skin is a silver locket containing a lock of braided brown hair.",
            "silver locket",
        ),
        (
            "A deflated rubbery purple slime husk. Pressed against the frozen flesh is a pair of wire-rimmed reading spectacles with one cracked lens.",
            "reading spectacles",
        ),
        (
            "A deflated rubbery purple slime husk. Embedded near the core is a fountain pen with a nib worn flat from years of letter-writing.",
            "fountain pen",
        ),
        (
            "A deflated rubbery purple slime husk. Fused to the inner tissue is a silver key labeled 'Apartment 4B' on a worn leather fob.",
            "apartment key",
        ),
    ];
    let (desc, alias) = pool[(index - 1) % pool.len()];
    (desc.to_string(), alias)
}

fn crawler_keepsake(index: usize) -> (String, &'static str) {
    let pool = [
        (
            "A frost-crusted crawler husk. Tattered strips of greasy animal hide and burlap bandages are fused into the scorched chitin beneath.",
            "leather straps",
        ),
        (
            "A frost-crusted crawler husk. A heavy iron miner's locker key on a twisted wire loop is caught between the frozen mandibles.",
            "locker key",
        ),
        (
            "A frost-crusted crawler husk. Fused into the belly plates is a dented tin tobacco case with the initials 'J.K.' scratched into the lid.",
            "tobacco case",
        ),
        (
            "A frost-crusted crawler husk. Tangled in the claw joints is a leather work glove missing two fingers.",
            "leather work glove",
        ),
        (
            "A frost-crusted crawler husk. Stuck to the underside is a stamped steel payroll token from the northern coal pit.",
            "payroll token",
        ),
    ];
    let (desc, alias) = pool[(index - 1) % pool.len()];
    (desc.to_string(), alias)
}

fn burrower_keepsake(index: usize) -> (String, &'static str) {
    let pool = [
        (
            "A heavy, shattered burrower carapace. Underneath the cracked armored plates are dented steel rivets from industrial mining gear and an engraved brass compass with a cracked glass face.",
            "brass compass",
        ),
        (
            "A heavy, shattered burrower carapace. Lodged beneath the dorsal ridge is a heavy bronze safety foreman's medallion.",
            "foreman medallion",
        ),
        (
            "A heavy, shattered burrower carapace. Welded to the underside by frost and pressure is a stamped steel worker ID tag: 'Sector 4 Tunnel Crew'.",
            "worker id tag",
        ),
        (
            "A heavy, shattered burrower carapace. Caught in the thick plating is an oil-stained handkerchief wrapped around three polished copper screws.",
            "oil handkerchief",
        ),
    ];
    let (desc, alias) = pool[(index - 1) % pool.len()];
    (desc.to_string(), alias)
}

fn hulk_keepsake(index: usize) -> (String, &'static str) {
    let pool = [
        (
            "A massive, steaming hulk husk. Beneath the rubbery spore sacs is a scorched canvas work coat bearing a faded Soviet factory stamp and a silver pocket watch stopped at 4:15.",
            "pocket watch",
        ),
        (
            "A massive, steaming hulk husk. Tangled deep in the muscle fibers is a heavy garrison officer's whistle and a tarnished brass service cross.",
            "service cross",
        ),
        (
            "A massive, steaming hulk husk. Fused into the chest cavity is a scorched leather notebook containing half-burnt engineering schematics of the Great Wall.",
            "leather notebook",
        ),
        (
            "A massive, steaming hulk husk. Embedded beneath the shoulder horn is a thick brass signet ring stamped with a blacksmith's anvil.",
            "signet ring",
        ),
    ];
    let (desc, alias) = pool[(index - 1) % pool.len()];
    (desc.to_string(), alias)
}

fn strider_keepsake(index: usize) -> (String, &'static str) {
    let pool = [
        (
            "A spindly, fractured strider husk. Broken wooden slats bound with wire and leather straps are tangled in the limbs, along with an embroidered woolen mitten with a rabbit motif.",
            "woolen mitten",
        ),
        (
            "A spindly, fractured strider husk. Caught in the barbed joints is a canvas mail satchel containing water-damaged letters that never reached the front.",
            "mail satchel",
        ),
        (
            "A spindly, fractured strider husk. Bound to the leg joint with dried sinew is a carved wooden flute with seven finger holes.",
            "wooden flute",
        ),
        (
            "A spindly, fractured strider husk. Caught in the frozen sinew is a silver charm bracelet with three tiny dangling bells.",
            "charm bracelet",
        ),
    ];
    let (desc, alias) = pool[(index - 1) % pool.len()];
    (desc.to_string(), alias)
}
