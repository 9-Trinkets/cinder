use super::{ActiveArc, ArcFinale, ArcPlan, ArcPlanningRequest, ArcQuestType};

impl ArcPlanningRequest {
    pub(super) fn accept(&self, mut plan: ArcPlan) -> Result<ActiveArc, String> {
        validate_text("title", &plan.title, 100)?;
        validate_text("central_question", &plan.central_question, 350)?;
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
        if matches!(plan.finale, ArcFinale::UnlockLocation { .. })
            && plan.beats.last().map(|beat| beat.quest_type) != Some(ArcQuestType::InvestigateSite)
        {
            return Err("the last beat must use investigate_site".into());
        }
        if let Some(story) = &plan.story {
            story.validate(&plan.beats, &plan.finale)?;
        } else if matches!(plan.finale, ArcFinale::Aftermath { .. }) {
            return Err("an aftermath finale requires a story outline".into());
        }
        self.validate_beats(&mut plan)?;
        if let Some((last, earlier)) = plan.beats.split_last()
            && let Some(delver) = &last.rescue
            && !mentions_earlier_subject(&delver.revival_speech, earlier)
        {
            return Err("the final revival_speech must mention an earlier quest's exact subject name so it can explain that evidence".into());
        }
        plan.finale
            .validate(self, &plan.beats[..plan.beats.len() - 1])?;
        self.validate_novelty(&plan)?;
        Ok(ActiveArc {
            ordinal: self.ordinal,
            plan,
            quest_ids: Vec::new(),
            resolved: false,
            history: self.history.clone(),
        })
    }

    fn validate_beats(&self, plan: &mut ArcPlan) -> Result<(), String> {
        let mut rescue_seen = false;
        for (index, beat) in plan.beats.iter_mut().enumerate() {
            for (field, text, max) in [
                ("title", &beat.title, 100),
                ("target", &beat.target, 100),
                ("objective", &beat.objective, 350),
                ("discovery", &beat.discovery, 350),
            ] {
                validate_text(field, text, max)
                    .map_err(|problem| format!("beat {}: {problem}", index + 1))?;
            }
            if let Some(briefing) = &beat.briefing {
                validate_text("briefing", briefing, 500)
                    .map_err(|problem| format!("beat {}: {problem}", index + 1))?;
            }
            beat.bind_delivery_recipient(&self.surface_residents)
                .map_err(|problem| format!("beat {}: {problem}", index + 1))?;
            beat.validate_warning()
                .map_err(|problem| format!("beat {}: {problem}", index + 1))?;
            if beat.quest_type == ArcQuestType::ReviveDelver {
                if rescue_seen {
                    return Err("use at most one revive_delver beat per arc".into());
                }
                self.validate_rescue_target(beat)
                    .map_err(|problem| format!("beat {}: {problem}", index + 1))?;
                rescue_seen = true;
            }
        }
        Ok(())
    }

    fn validate_rescue_target(&self, beat: &super::ArcBeat) -> Result<(), String> {
        if !self.can_revive_delvers {
            return Err(
                "revive_delver requires an available surface reviver and delver profile".into(),
            );
        }
        let normalize = super::super::quests_delivery::normalized_name;
        let target = normalize(&beat.target);
        if self
            .cast
            .iter()
            .map(|actor| actor.name.as_str())
            .chain(
                self.surface_residents
                    .iter()
                    .map(|actor| actor.name.as_str()),
            )
            .any(|name| normalize(name) == target)
        {
            return Err("delver_name must name a new delver, not a listed character".into());
        }
        if let Some(delver) = &beat.rescue {
            validate_text("appearance", &delver.appearance, 350)?;
            validate_text("background", &delver.background, 500)?;
            validate_text("persona", &delver.persona, 350)?;
            validate_text("recruitment_line", &delver.recruitment_line, 350)?;
            validate_text("revival_speech", &delver.revival_speech, 850)?;
            if !self.rescue_profiles.contains(&delver.profile_id) {
                return Err("profile_id must be an exact ID from rescue_profiles".into());
            }
        }
        Ok(())
    }

    fn validate_lore(&self, ids: &[String]) -> Result<(), String> {
        if !(1..=4).contains(&ids.len()) {
            return Err("lore_ids must contain 1 to 4 IDs".into());
        }
        if ids.iter().any(|id| {
            !self.lore.iter().any(|lore| lore.id == *id)
                && !self.facts.iter().any(|fact| fact.id == *id)
                && !self.history.has_discovery(id)
        }) {
            return Err(
                "lore_ids includes an unknown ID; copy IDs verbatim from the context".into(),
            );
        }
        if !self.available_primary_lore_ids.contains(&ids[0]) {
            return Err(format!(
                "lore_ids[0] must use an eligible primary source: {}",
                self.available_primary_lore_ids.join(", ")
            ));
        }
        if ids
            .iter()
            .enumerate()
            .any(|(index, id)| ids[..index].contains(id))
        {
            return Err("lore_ids must not contain duplicates".into());
        }
        Ok(())
    }
}

fn mentions_earlier_subject(speech: &str, earlier: &[super::ArcBeat]) -> bool {
    let speech = speech.to_lowercase();
    earlier
        .iter()
        .any(|beat| speech.contains(&beat.target.trim().to_lowercase()))
}

impl ArcFinale {
    fn validate(
        &self,
        request: &ArcPlanningRequest,
        earlier_beats: &[super::ArcBeat],
    ) -> Result<(), String> {
        let Self::UnlockLocation {
            room_title,
            room_description,
            anticipation,
            revelation,
            artifact,
        } = self
        else {
            let Self::Aftermath { scene } = self else {
                unreachable!()
            };
            return validate_text("finale.scene", scene, 500);
        };
        validate_text("finale.room_title", room_title, 100)?;
        validate_text("finale.room_description", room_description, 500)?;
        validate_text("finale.anticipation", anticipation, 350)?;
        validate_text("finale.revelation", revelation, 500)?;
        let artifact = artifact.as_ref().ok_or("finale.artifact is required")?;
        validate_text("finale.artifact.name", &artifact.name, 100)?;
        validate_text("finale.artifact.description", &artifact.description, 350)?;
        if !request.artifact_templates.contains(&artifact.template) {
            return Err("finale.artifact.template must use a listed artifact template".into());
        }
        let name = artifact.name.trim().to_lowercase();
        if !earlier_beats
            .iter()
            .any(|beat| beat.discovery.to_lowercase().contains(&name))
        {
            return Err(
                "mention finale.artifact.name verbatim in an earlier beat's discovery".into(),
            );
        }
        Ok(())
    }
}

pub(super) fn validate_text(field: &str, text: &str, max: usize) -> Result<(), String> {
    let count = text.trim().chars().count();
    if (1..=max).contains(&count) {
        Ok(())
    } else {
        Err(format!(
            "{field} must be 1 to {max} characters (received {count})"
        ))
    }
}
