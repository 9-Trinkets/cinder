use super::super::panels::{item_group, item_group_order, title_case};
use super::super::{PanelOptionData, PartyMember};
use cinder_core::content::types::ContentPack;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn build_member_equipment_and_items_panels(
    content: &ContentPack,
    member: &PartyMember,
    all_members: &[PartyMember],
    panels: &mut BTreeMap<String, Vec<PanelOptionData>>,
) -> (Vec<PanelOptionData>, Vec<PanelOptionData>) {
    if !member.in_room {
        return (Vec::new(), Vec::new());
    }
    let other_companions: Vec<&PartyMember> = all_members
        .iter()
        .filter(|other| other.id != member.id && other.in_room)
        .collect();
    let mut equipment = Vec::new();
    let mut items = Vec::new();
    let mut seen_ids = BTreeSet::new();

    for item in &member.equipped_items {
        let item_ref = item.id.as_deref().unwrap_or(&item.label);
        if !seen_ids.insert(format!("equip:{item_ref}")) {
            continue;
        }
        let item_panel =
            build_member_item_actions_panel(content, member, item_ref, &other_companions, panels);
        equipment.push(PanelOptionData {
            id: format!("equip:{item_ref}"),
            title: title_case(&item.label),
            subtitle: Some(title_case(&item.slot)),
            command: None,
            disabled: false,
            selected: true,
            group: Some("equipped".to_string()),
            panel: Some(item_panel),
            prefill: None,
            count: None,
        });
    }

    for item in &member.inventory {
        let item_ref = item.id.as_deref().unwrap_or(&item.label);
        if !seen_ids.insert(format!("inv:{item_ref}")) {
            continue;
        }
        let item_panel =
            build_member_item_actions_panel(content, member, item_ref, &other_companions, panels);
        let group_name = item_group(content.item(item_ref));
        if group_name == "equipment" {
            let slot_subtitle = content
                .item(item_ref)
                .map(|def| def.occupied_slots().join(" + "))
                .filter(|slots| !slots.is_empty())
                .map(|slots| title_case(&slots));
            equipment.push(PanelOptionData {
                id: format!("inv:{item_ref}"),
                title: title_case(&item.label),
                subtitle: slot_subtitle,
                command: None,
                disabled: false,
                selected: false,
                group: Some("carried".to_string()),
                panel: Some(item_panel),
                prefill: None,
                count: (item.count > 1).then_some(item.count),
            });
        } else {
            items.push(PanelOptionData {
                id: format!("inv:{item_ref}"),
                title: title_case(&item.label),
                subtitle: None,
                command: None,
                disabled: false,
                selected: false,
                group: Some(group_name.to_string()),
                panel: Some(item_panel),
                prefill: None,
                count: (item.count > 1).then_some(item.count),
            });
        }
    }

    equipment.sort_by_key(|option| (!option.selected, option.title.to_ascii_lowercase()));
    items.sort_by_key(|option| {
        (
            item_group_order(option.group.as_deref()),
            option.title.to_ascii_lowercase(),
        )
    });
    (equipment, items)
}

fn build_member_item_actions_panel(
    content: &ContentPack,
    member: &PartyMember,
    item_ref: &str,
    other_companions: &[&PartyMember],
    panels: &mut BTreeMap<String, Vec<PanelOptionData>>,
) -> String {
    let panel_id = format!("party-item:{}:{item_ref}", member.id);
    let mut actions = vec![PanelOptionData {
        id: format!("take:{item_ref}"),
        title: super::super::msg(content, "ui.party_item_take", "Take"),
        subtitle: None,
        command: Some(format!("take {item_ref} from {}", member.id)),
        disabled: false,
        selected: false,
        group: None,
        panel: None,
        prefill: None,
        count: None,
    }];

    if other_companions.len() == 1 {
        let target = other_companions[0];
        actions.push(PanelOptionData {
            id: format!("give:{item_ref}"),
            title: super::super::msg(content, "ui.party_item_give", "Give"),
            subtitle: Some(target.label.clone()),
            command: Some(format!(
                "give {item_ref} from {} to {}",
                member.id, target.id
            )),
            disabled: false,
            selected: false,
            group: None,
            panel: None,
            prefill: None,
            count: None,
        });
    } else if other_companions.len() > 1 {
        let give_panel_id = format!("party-item-give:{}:{item_ref}", member.id);
        let recipients: Vec<PanelOptionData> = other_companions
            .iter()
            .map(|target| PanelOptionData {
                id: target.id.clone(),
                title: target.label.clone(),
                subtitle: None,
                command: Some(format!(
                    "give {item_ref} from {} to {}",
                    member.id, target.id
                )),
                disabled: false,
                selected: false,
                group: None,
                panel: None,
                prefill: None,
                count: None,
            })
            .collect();
        panels.insert(give_panel_id.clone(), recipients);
        actions.push(PanelOptionData {
            id: format!("give:{item_ref}"),
            title: super::super::msg(content, "ui.party_item_give", "Give"),
            subtitle: None,
            command: None,
            disabled: false,
            selected: false,
            group: None,
            panel: Some(give_panel_id),
            prefill: None,
            count: None,
        });
    }

    panels.insert(panel_id.clone(), actions);
    panel_id
}
