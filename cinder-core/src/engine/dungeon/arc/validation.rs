use super::{ActiveArc, ArcFinale, ArcPlan, ArcPlanningRequest, ArcQuestType};
use crate::engine::campaign::CampaignLoreKind;

impl ArcPlanningRequest {
    pub(super) fn accept(&self, plan: ArcPlan) -> Result<ActiveArc, String> {
        validate_text("title", &plan.title, 100)?;
        if self
            .recent_arcs
            .iter()
            .any(|title| title.trim().to_lowercase() == plan.title.trim().to_lowercase())
        {
            return Err("title repeats a recent arc".into());
        }
        self.validate_lore(&plan.lore_ids)?;
        if !(3..=5).contains(&plan.beats.len()) {
            return Err("beats must contain 3 to 5 quests".into());
        }
        if plan.beats.last().map(|beat| beat.quest_type) != Some(ArcQuestType::InvestigateSite) {
            return Err("the last beat must use investigate_site".into());
        }
        for (index, beat) in plan.beats.iter().enumerate() {
            for (field, text, max) in [
                ("title", &beat.title, 100),
                ("target", &beat.target, 100),
                ("objective", &beat.objective, 350),
                ("discovery", &beat.discovery, 350),
            ] {
                validate_text(field, text, max)
                    .map_err(|problem| format!("beat {}: {problem}", index + 1))?;
            }
            if beat.quest_type == ArcQuestType::DeliverParcel
                && !self.surface_residents.iter().any(|resident| {
                    resident.name.trim().to_lowercase() == beat.target.trim().to_lowercase()
                })
            {
                return Err(format!(
                    "beat {}: delivery target must match a listed surface resident",
                    index + 1
                ));
            }
        }
        plan.finale.validate()?;
        Ok(ActiveArc {
            ordinal: self.ordinal,
            plan,
            quest_ids: Vec::new(),
            resolved: false,
        })
    }

    fn validate_lore(&self, ids: &[String]) -> Result<(), String> {
        if !(1..=4).contains(&ids.len()) {
            return Err("lore_ids must contain 1 to 4 IDs".into());
        }
        if ids.iter().any(|id| {
            !self.lore.iter().any(|lore| lore.id == *id)
                && !self.facts.iter().any(|fact| fact.id == *id)
        }) {
            return Err(
                "lore_ids includes an unknown ID; copy IDs verbatim from the context".into(),
            );
        }
        if !self
            .lore
            .iter()
            .any(|lore| lore.kind == CampaignLoreKind::Dungeon && ids.contains(&lore.id))
        {
            return Err(
                "lore_ids must cite at least one charter lore entry of kind dungeon".into(),
            );
        }
        Ok(())
    }
}

impl ArcFinale {
    fn validate(&self) -> Result<(), String> {
        let Self::UnlockLocation {
            room_title,
            room_description,
            anticipation,
            revelation,
        } = self;
        validate_text("finale.room_title", room_title, 100)?;
        validate_text("finale.room_description", room_description, 500)?;
        validate_text("finale.anticipation", anticipation, 350)?;
        validate_text("finale.revelation", revelation, 500)
    }
}

fn validate_text(field: &str, text: &str, max: usize) -> Result<(), String> {
    let count = text.trim().chars().count();
    if (1..=max).contains(&count) {
        Ok(())
    } else {
        Err(format!(
            "{field} must be 1 to {max} characters (received {count})"
        ))
    }
}
