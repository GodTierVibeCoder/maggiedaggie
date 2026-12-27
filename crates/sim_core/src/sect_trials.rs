//! Playable Multi-Step Quest-Based Sect Entrance Trials (Orthodox 3-Gate, Demonic Blood-Pit,
//! Golden Bell Monastic Ordination, Nine-Knot Beggars' Broken-Bowl, and 35c Sweeper Chores).
//! Players register and turn in directly with badged Gate Examiners in `DialogueStudioUI`,
//! and Town Recruiters issue Trial Invitation Writs pointing to living sects on the World Atlas.

use crate::components::*;
use crate::furniture::FurnitureAction;
use crate::grid::{GridPos, TileMap};
use crate::quests::{QuestEntry, QuestLog, QuestObjectiveKind, QuestStatus, QuestStream};
use crate::rng::SimRng;
use crate::save::ReplayCommand;
use crate::sect::SectRank;
use crate::sect_politics::{SectPeak, SectPoliticsState, SectTrialStyle};
use crate::sim::Simulation;
use crate::social::add_reputation;
use crate::systems::{GameTime, push_log};
use crate::world_history::CustomSectTradition;
use crate::world_sim::{SiteKind, WorldState};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SectTrialTradition {
    Orthodox,
    Demonic,
    Monastic,
    Beggars,
    SweeperChores,
}

impl SectTrialTradition {
    pub fn label(self) -> &'static str {
        match self {
            Self::Orthodox => "3-Gate Orthodox Trial",
            Self::Demonic => "Blood-Pit Survival Trial",
            Self::Monastic => "Monastic Ordination Trial",
            Self::Beggars => "Broken-Bowl Street Trial",
            Self::SweeperChores => "Sweeper Gate-Step Chores",
        }
    }

    pub fn total_stages(self) -> u8 {
        match self {
            Self::Orthodox => 3,
            Self::Demonic => 2,
            Self::Monastic => 3,
            Self::Beggars => 3,
            Self::SweeperChores => 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TownRecruiterLead {
    pub faction_id: String,
    pub sect_name: String,
    pub site_id: u16,
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveSectTrial {
    pub faction_id: String,
    pub sect_name: String,
    pub tradition: SectTrialTradition,
    pub chosen_peak: SectPeak,
    pub conceal_evil_heart: bool,
    pub concealed_passed: bool,
    pub stage: u8,
    pub total_stages: u8,
    pub sub_progress: u8,
    pub spar_turns: u16,
    pub prodigy_pillar: bool,
    pub prodigy_spar: bool,
    pub ruthless_pit_finish: Option<bool>,
    pub examiner_sid: u64,
    pub quest_id: u32,
    #[serde(default)]
    pub combatant_sids: Vec<u64>,
    #[serde(default)]
    pub downed_rival_sid: Option<u64>,
    #[serde(default)]
    pub begged_npc_sids: Vec<u64>,
    #[serde(default)]
    pub brazier_anchor: Option<GridPos>,
    #[serde(default)]
    pub bout_awaiting_retry: bool,
}

impl ActiveSectTrial {
    pub fn ready_to_turn_in(&self) -> bool {
        self.stage >= self.total_stages
    }

    pub fn stage_instruction(&self) -> String {
        if self.ready_to_turn_in() {
            return format!(
                "Trial cleared! Return to the {} Examiner and click '★ Report Trial Victory & Swear Gate Oath'.",
                self.sect_name
            );
        }
        match (self.tradition, self.stage) {
            (SectTrialTradition::Orthodox, 0) => {
                "Stage 1/3: Touch the Jasper Heart-Mirror Stele in the courtyard.".to_string()
            }
            (SectTrialTradition::Orthodox, 1) => {
                "Stage 2/3: Channel Qi (or Body-Vitality) into the Five-Phase Resonance Pillar.".to_string()
            }
            (SectTrialTradition::Orthodox, _) => {
                if self.bout_awaiting_retry {
                    "Stage 3/3 (Knockdown): Recover past 40% HP and speak to the Proctor to re-challenge.".to_string()
                } else {
                    "Stage 3/3: Spar the Senior Trial Disciple to <25% HP (or endure 8 exchanges).".to_string()
                }
            }
            (SectTrialTradition::Demonic, 0) => {
                if self.bout_awaiting_retry {
                    "Stage 1/2 (Hauled Out): Recover past 40% HP and speak to the Overseer to re-enter the pit.".to_string()
                } else {
                    format!("Stage 1/2: Defeat both Blood-Pit Initiates ({}/2 downed).", self.sub_progress)
                }
            }
            (SectTrialTradition::Demonic, _) => {
                "Stage 2/2: Pick up the Blood-Pit Iron Tally (and optionally decide the downed rival's fate).".to_string()
            }
            (SectTrialTradition::Monastic, 0) => {
                "Stage 1/3: Cleanse at the Lotus Basin & strike the Bronze Temple Bell.".to_string()
            }
            (SectTrialTradition::Monastic, 1) => {
                if self.bout_awaiting_retry {
                    "Stage 2/3 (Knockdown): Recover past 40% HP and speak to the Abbot to retry the bout.".to_string()
                } else {
                    "Stage 2/3: Spar the Arhat Trial Monk to <25% HP (or endure 8 exchanges).".to_string()
                }
            }
            (SectTrialTradition::Monastic, _) => {
                format!(
                    "Stage 3/3: Kneel beside the Ordination Incense Brazier ({}/3 vows without moving away).",
                    self.sub_progress
                )
            }
            (SectTrialTradition::Beggars, 0) => {
                format!(
                    "Stage 1/3: Beg for Alms near 2 different passersby ({}/2 done).",
                    self.begged_npc_sids.len()
                )
            }
            (SectTrialTradition::Beggars, 1) => {
                "Stage 2/3: Use Crowd Eavesdropping to uncover 1 local secret.".to_string()
            }
            (SectTrialTradition::Beggars, _) => {
                if self.bout_awaiting_retry {
                    "Stage 3/3 (Knockdown): Recover past 40% HP and speak to the Nine-Knots Elder to retry.".to_string()
                } else {
                    "Stage 3/3: Clear the 1v1 Three-Stick Street Bout (<25% HP or 5 exchanges).".to_string()
                }
            }
            (SectTrialTradition::SweeperChores, _) => {
                format!("Sweep fallen leaves & dust on the courtyard steps ({}/3 swept).", self.sub_progress)
            }
        }
    }
}

pub fn tradition_for_faction(world: &World, faction_id: &str) -> SectTrialTradition {
    if faction_id == "golden_bell_monastery" {
        return SectTrialTradition::Monastic;
    }
    if faction_id == "beggars_sect" {
        return SectTrialTradition::Beggars;
    }
    if faction_id.contains("bandit")
        || faction_id.contains("crimson")
        || faction_id.contains("blood")
        || faction_id.contains("demonic")
    {
        return SectTrialTradition::Demonic;
    }
    if let Some(ws) = world.get_resource::<WorldState>() {
        if let Some(cs) = ws.history.custom_sects.iter().find(|c| c.faction_id == faction_id) {
            return match cs.spec.tradition {
                CustomSectTradition::Orthodox => SectTrialTradition::Orthodox,
                CustomSectTradition::Demonic => SectTrialTradition::Demonic,
                CustomSectTradition::Monastic => SectTrialTradition::Monastic,
                CustomSectTradition::Beggar => SectTrialTradition::Beggars,
            };
        }
        if ws
            .sites
            .iter()
            .any(|s| s.faction == faction_id && s.kind == SiteKind::BanditFortress)
        {
            return SectTrialTradition::Demonic;
        }
    }
    SectTrialTradition::Orthodox
}

pub fn is_active_trial_combatant(world: &World, ent: Entity) -> bool {
    let Some(sid) = world.get::<StableId>(ent).map(|s| s.0) else {
        return false;
    };
    world
        .get_resource::<SectPoliticsState>()
        .and_then(|p| p.active_trial.as_ref())
        .is_some_and(|t| t.combatant_sids.contains(&sid))
}

pub fn is_beggars_eavesdrop_trial(world: &World) -> bool {
    world
        .get_resource::<SectPoliticsState>()
        .and_then(|p| p.active_trial.as_ref())
        .is_some_and(|t| t.tradition == SectTrialTradition::Beggars && t.stage == 1)
}

fn find_entity_by_sid(world: &World, sid: u64) -> Option<Entity> {
    world
        .iter_entities()
        .find(|e| e.get::<StableId>().is_some_and(|s| s.0 == sid))
        .map(|e| e.id())
}

fn find_furn_pos(world: &World, def_id: &str) -> Option<GridPos> {
    world.iter_entities().find_map(|e| {
        e.get::<PlacedFurniture>()
            .is_some_and(|pf| pf.def_id == def_id)
            .then(|| e.get::<GridPos>().copied())
            .flatten()
    })
}

fn free_spot_near(sim: &Simulation, origin: GridPos, taken: &[GridPos], max_r: i32) -> GridPos {
    let map = sim.tile_map();
    for r in 1..=max_r {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs().max(dy.abs()) != r {
                    continue;
                }
                let gp = GridPos::new(origin.x + dx, origin.y + dy);
                if map.is_walkable(gp)
                    && !map.get(gp).is_water()
                    && !taken.contains(&gp)
                    && !sim.world().iter_entities().any(|e| {
                        e.get::<GridPos>() == Some(&gp)
                            && (e.contains::<BlocksMovement>() || e.contains::<PlacedFurniture>())
                    })
                {
                    return gp;
                }
            }
        }
    }
    origin
}

fn sync_trial_quest(world: &mut World, trial: &ActiveSectTrial) {
    let mut ql = world.resource_mut::<QuestLog>();
    if let Some(q) = ql.quests.iter_mut().find(|q| q.id == trial.quest_id) {
        q.progress = trial.stage.min(trial.total_stages) as u32;
        q.target_count = trial.total_stages.max(1) as u32;
        q.description = trial.stage_instruction();
        q.status = if trial.ready_to_turn_in() {
            QuestStatus::Completed
        } else {
            QuestStatus::Active
        };
    }
}

fn spawn_courtyard_npc(
    sim: &mut Simulation,
    creature_id: &str,
    name: &str,
    sprite: &str,
    faction: &str,
    pos: GridPos,
) -> Option<(Entity, u64)> {
    let cid = if sim.content().creatures.contains_key(creature_id) {
        creature_id
    } else if sim.content().creatures.contains_key("sect_disciple") {
        "sect_disciple"
    } else {
        "villager"
    };
    let e = sim.spawn_creature(cid, pos, false).ok()?;
    let sid = sim.world().get::<StableId>(e)?.0;
    let mut em = sim.world_mut().entity_mut(e);
    em.remove::<HostileAi>().insert((
        DisplayName(name.to_string()),
        ProperName,
        NeutralAi,
        Faction(faction.to_string()),
        Home(pos),
    ));
    if let Some(mut app) = em.get_mut::<Appearance>() {
        app.sprite = Some(sprite.to_string());
    }
    Some((e, sid))
}

fn ensure_courtyard_furniture(sim: &mut Simulation, def_id: &str, mat: &str, near: GridPos, taken: &mut Vec<GridPos>) {
    if find_furn_pos(sim.world(), def_id).is_some() || !sim.content().furniture.contains_key(def_id) {
        return;
    }
    let spot = free_spot_near(sim, near, taken, 6);
    taken.push(spot);
    let _ = crate::furniture::spawn_furniture(sim.world_mut(), def_id, Some(mat), spot, None, false, None);
}

/// Idempotently seed a living Sect / Stronghold / Monastery / Beggars' Den entrance courtyard
/// with its badged Examiner NPC and physical tradition-specific trial props.
pub fn ensure_sect_trial_courtyard(sim: &mut Simulation, faction_id: &str, sect_name: &str) {
    let already_seeded = sim
        .world()
        .resource::<SectPoliticsState>()
        .examiner_factions
        .iter()
        .any(|(sid, fac)| fac == faction_id && find_entity_by_sid(sim.world(), *sid).is_some());
    if already_seeded {
        return;
    }
    let tradition = tradition_for_faction(sim.world(), faction_id);
    let center = sim
        .player_pos()
        .unwrap_or_else(|| GridPos::new(sim.tile_map().width() / 2, sim.tile_map().height() / 2));
    let mut taken = vec![center];

    let (ex_cid, ex_name, ex_sprite) = match tradition {
        SectTrialTradition::Monastic => ("monastic_abbot", format!("Ordination Abbot ({sect_name})"), "monastic_monk"),
        SectTrialTradition::Beggars => ("vagrant_beggar_elder", format!("Nine-Knots Elder ({sect_name})"), "beggar_gaibang"),
        SectTrialTradition::Demonic => ("bandit_chief", format!("Blood-Pit Overseer ({sect_name})"), "bandit_chief"),
        _ => ("sect_elder", format!("Gate Proctor ({sect_name})"), "sect_elder"),
    };
    let ex_pos = free_spot_near(sim, center, &taken, 6);
    taken.push(ex_pos);
    if let Some((_ex_e, ex_sid)) = spawn_courtyard_npc(sim, ex_cid, &ex_name, ex_sprite, faction_id, ex_pos) {
        sim.world_mut()
            .resource_mut::<SectPoliticsState>()
            .examiner_factions
            .insert(ex_sid, faction_id.to_string());
    }

    match tradition {
        SectTrialTradition::Orthodox | SectTrialTradition::SweeperChores => {
            ensure_courtyard_furniture(sim, "jasper_heart_mirror", "spirit_jade", ex_pos, &mut taken);
            ensure_courtyard_furniture(sim, "elemental_spirit_pillar", "limestone", ex_pos, &mut taken);
            let sp = free_spot_near(sim, ex_pos, &taken, 7);
            taken.push(sp);
            let _ = spawn_courtyard_npc(sim, "sect_disciple", "Senior Trial Disciple", "sect_disciple", faction_id, sp);
        }
        SectTrialTradition::Demonic => {
            for idx in 1..=2 {
                let sp = free_spot_near(sim, ex_pos, &taken, 7);
                taken.push(sp);
                let _ = spawn_courtyard_npc(
                    sim,
                    "jackal_bandit",
                    &format!("Blood-Pit Initiate #{idx}"),
                    "jackal_bandit",
                    faction_id,
                    sp,
                );
            }
        }
        SectTrialTradition::Monastic => {
            ensure_courtyard_furniture(sim, "lotus_ablution_basin", "bronze", ex_pos, &mut taken);
            ensure_courtyard_furniture(sim, "ordination_incense_brazier", "bronze", ex_pos, &mut taken);
            let sp = free_spot_near(sim, ex_pos, &taken, 7);
            taken.push(sp);
            let _ = spawn_courtyard_npc(sim, "monastic_disciple", "Arhat Trial Monk", "monastic_disciple", faction_id, sp);
        }
        SectTrialTradition::Beggars => {
            for idx in 1..=2 {
                let sp = free_spot_near(sim, ex_pos, &taken, 7);
                taken.push(sp);
                let _ = spawn_courtyard_npc(
                    sim,
                    "villager",
                    &format!("Market Passerby #{idx}"),
                    "villager",
                    "villagers",
                    sp,
                );
            }
        }
    }
}

/// Idempotently spawn a Town Sect Envoy Recruiter pointing to the nearest living sect on the
/// continent (canon or custom), plus a Nine-Knots Recruiting Elder inside Market Towns.
pub fn ensure_town_sect_recruiter(sim: &mut Simulation, is_market_town: bool) {
    let lead_target = {
        let ws = sim.world_state();
        let (px, py) = ws.overworld_pos.unwrap_or((ws.grid.width() / 2, ws.grid.height() / 2));
        ws.sites
            .iter()
            .filter(|s| matches!(s.kind, SiteKind::Sect | SiteKind::BanditFortress) && s.faction != "undead")
            .min_by_key(|s| (s.x - px).abs() + (s.y - py).abs())
            .map(|s| TownRecruiterLead {
                faction_id: s.faction.clone(),
                sect_name: s.name.clone(),
                site_id: s.id,
                x: s.x,
                y: s.y,
            })
    };
    let anchor = sim
        .player_pos()
        .unwrap_or_else(|| GridPos::new(sim.tile_map().width() / 2, sim.tile_map().height() / 2));
    let mut taken = vec![anchor];

    if let Some(lead) = lead_target {
        let has_envoy = sim
            .world()
            .resource::<SectPoliticsState>()
            .recruiter_leads
            .iter()
            .any(|(sid, l)| l.site_id == lead.site_id && find_entity_by_sid(sim.world(), *sid).is_some());
        if !has_envoy {
            let sp = free_spot_near(sim, anchor, &taken, 8);
            taken.push(sp);
            if let Some((_e, sid)) = spawn_courtyard_npc(
                sim,
                "sect_recruiter",
                &format!("{} Envoy Recruiter", lead.sect_name),
                "sect_disciple",
                &lead.faction_id,
                sp,
            ) {
                sim.world_mut()
                    .resource_mut::<SectPoliticsState>()
                    .recruiter_leads
                    .insert(sid, lead);
            }
        }
    }

    if is_market_town {
        let has_beggar = sim
            .world()
            .resource::<SectPoliticsState>()
            .examiner_factions
            .iter()
            .any(|(sid, fac)| fac == "beggars_sect" && find_entity_by_sid(sim.world(), *sid).is_some());
        if !has_beggar {
            let sp = free_spot_near(sim, anchor, &taken, 9);
            if let Some((_e, sid)) = spawn_courtyard_npc(
                sim,
                "vagrant_beggar_elder",
                "Nine-Knots Recruiting Elder",
                "beggar_gaibang",
                "beggars_sect",
                sp,
            ) {
                sim.world_mut()
                    .resource_mut::<SectPoliticsState>()
                    .examiner_factions
                    .insert(sid, "beggars_sect".to_string());
            }
        }
    }
}

/// Accept a Gate Trial Invitation Writ from a Town Recruiter, pinpointing the sect on the World Atlas.
pub fn claim_recruiter_trial_writ(sim: &mut Simulation, recruiter_sid: u64) -> Result<String, String> {
    let lead = sim
        .world()
        .resource::<SectPoliticsState>()
        .recruiter_leads
        .get(&recruiter_sid)
        .cloned()
        .ok_or("That NPC does not carry a sect Trial Invitation Writ.")?;
    {
        let mut ws = sim.world_mut().resource_mut::<WorldState>();
        if let Some(site) = ws.sites.iter_mut().find(|s| s.id == lead.site_id) {
            site.discovered = true;
        }
    }
    let already_have = sim.world().resource::<QuestLog>().quests.iter().any(|q| {
        q.stream == QuestStream::SectEntranceTrial
            && q.issuer_faction == lead.faction_id
            && q.status == QuestStatus::Active
    });
    if !already_have {
        let mut ql = sim.world_mut().resource_mut::<QuestLog>();
        let qid = ql.next_id;
        ql.next_id = ql.next_id.saturating_add(1);
        ql.quests.push(QuestEntry {
            id: qid,
            stream: QuestStream::SectEntranceTrial,
            title: format!("{} Entrance Trial Writ", lead.sect_name),
            issuer_faction: lead.faction_id.clone(),
            description: format!(
                "Travel to {} [{},{}] (now revealed on your World Atlas) and speak to the Gate Examiner to begin your trial.",
                lead.sect_name, lead.x, lead.y
            ),
            objective: QuestObjectiveKind::CompleteSectTrialStage,
            target_count: 1,
            progress: 0,
            reward_copper: 0,
            reward_stones: 0,
            reward_merit: 15,
            reward_rep: 15,
            status: QuestStatus::Active,
            target_coords: Some((lead.x, lead.y)),
            target_site_name: Some(lead.sect_name.clone()),
            star_rating: 1,
            deadline_day: None,
            pinned_on_atlas: true,
            source_board: "sect_recruiter".to_string(),
            biaoju_dest_site: None,
        });
    }
    crate::tutorial::mark_milestone(sim.world_mut(), crate::tutorial::MS_TALKED_NPC | crate::tutorial::MS_SOCIAL_OR_QUEST_PANEL);
    let msg = format!(
        "Received Trial Invitation Writ for {} [{},{}], pinned on your World Atlas & Quests (J)!",
        lead.sect_name, lead.x, lead.y
    );
    push_log(sim.world_mut(), msg.clone());
    Ok(msg)
}

/// Resolve a live map gold pulse tile for the player's currently active Sect Entrance Trial.
pub fn active_trial_pulse_target(world: &World) -> Option<(GridPos, String)> {
    let t = world.get_resource::<SectPoliticsState>()?.active_trial.as_ref()?;
    if t.ready_to_turn_in() {
        let pos = find_entity_by_sid(world, t.examiner_sid)
            .and_then(|e| world.get::<GridPos>(e).copied())?;
        return Some((pos, format!("Report Victory: {}", t.sect_name)));
    }
    match (t.tradition, t.stage) {
        (SectTrialTradition::Orthodox, 0) => {
            find_furn_pos(world, "jasper_heart_mirror").map(|p| (p, "Touch Heart-Mirror".to_string()))
        }
        (SectTrialTradition::Orthodox, 1) => {
            find_furn_pos(world, "elemental_spirit_pillar").map(|p| (p, "Channel Spirit Pillar".to_string()))
        }
        (SectTrialTradition::Orthodox, _) | (SectTrialTradition::Demonic, 0) | (SectTrialTradition::Monastic, 1) | (SectTrialTradition::Beggars, 2) => {
            if t.bout_awaiting_retry {
                return find_entity_by_sid(world, t.examiner_sid)
                    .and_then(|e| world.get::<GridPos>(e).copied())
                    .map(|p| (p, "Re-Challenge Bout".to_string()));
            }
            t.combatant_sids
                .iter()
                .find_map(|&sid| {
                    let e = find_entity_by_sid(world, sid)?;
                    let hp = world.get::<Health>(e)?;
                    if hp.current * 100 <= hp.max * 25 {
                        return None;
                    }
                    world.get::<GridPos>(e).copied().map(|p| (p, "Trial Opponent".to_string()))
                })
        }
        (SectTrialTradition::Demonic, _) => {
            let tally = world.iter_entities().find_map(|e| {
                e.get::<ItemKind>()
                    .is_some_and(|k| k.0 == "blood_pit_iron_tally")
                    .then(|| e.get::<GridPos>().copied())
                    .flatten()
            });
            tally.map(|p| (p, "Pick Up Blood-Pit Tally".to_string())).or_else(|| {
                t.downed_rival_sid
                    .and_then(|sid| find_entity_by_sid(world, sid))
                    .and_then(|e| world.get::<GridPos>(e).copied())
                    .map(|p| (p, "Downed Rival (Fate)".to_string()))
            })
        }
        (SectTrialTradition::Monastic, 0) => {
            find_furn_pos(world, "lotus_ablution_basin").map(|p| (p, "Cleanse & Ring Bell".to_string()))
        }
        (SectTrialTradition::Monastic, _) => {
            find_furn_pos(world, "ordination_incense_brazier").map(|p| (p, format!("Incense Vow ({}/3)", t.sub_progress)))
        }
        (SectTrialTradition::SweeperChores, _) => {
            find_furn_pos(world, "courtyard_step_debris").map(|p| (p, format!("Sweep Steps ({}/3)", t.sub_progress)))
        }
        (SectTrialTradition::Beggars, _) => {
            world.iter_entities().find_map(|e| {
                let sid = e.get::<StableId>()?.0;
                (e.contains::<NeutralAi>()
                    && !e.contains::<Dead>()
                    && !t.begged_npc_sids.contains(&sid)
                    && sid != t.examiner_sid)
                    .then(|| e.get::<GridPos>().copied().map(|p| (p, "Beg / Eavesdrop".to_string())))
                    .flatten()
            })
        }
    }
}

/// Start a playable multi-step Sect Entrance Trial via dialogue with an Examiner NPC.
pub fn register_trial_via_dialogue(
    sim: &mut Simulation,
    examiner_sid: u64,
    style: SectTrialStyle,
    record_replay: bool,
) -> Result<String, String> {
    let player = sim.player().ok_or("No active cultivator.")?;
    let ppos = sim.player_pos().ok_or("No position.")?;
    let (ex_e, ex_pos, faction_id) = {
        let e = find_entity_by_sid(sim.world(), examiner_sid)
            .ok_or("The Gate Examiner is no longer nearby.")?;
        let ep = sim.world().get::<GridPos>(e).copied().ok_or("Examiner missing position.")?;
        let fac = sim
            .world()
            .resource::<SectPoliticsState>()
            .examiner_factions
            .get(&examiner_sid)
            .cloned()
            .ok_or("That person is not a Sect Gate Examiner.")?;
        (e, ep, fac)
    };
    let _ = ex_e;
    if ppos.chebyshev(ex_pos) > 7 {
        return Err("Move closer to the Gate Examiner to register for the trial.".to_string());
    }
    let sect_name = sim
        .content()
        .factions
        .get(&faction_id)
        .map(|f| f.name.clone())
        .or_else(|| {
            sim.world_state()
                .sites
                .iter()
                .find(|s| s.faction == faction_id)
                .map(|s| s.name.clone())
        })
        .unwrap_or_else(|| faction_id.replace('_', " "));
    {
        let pol = sim.world().resource::<SectPoliticsState>();
        if pol.expelled_from.contains(&faction_id) {
            return Err(format!("The Law-Enforcement Hall bars you from re-entering {sect_name}!"));
        }
        if pol.enrolled_faction.is_some() {
            return Err("You already belong to a sect. Leave or defect before swearing a new gate oath.".to_string());
        }
        if pol.active_trial.is_some() {
            return Err("You already have an active Entrance Trial! Finish or abandon it first.".to_string());
        }
    }

    let tradition = if style == SectTrialStyle::SweeperTribute {
        SectTrialTradition::SweeperChores
    } else {
        tradition_for_faction(sim.world(), &faction_id)
    };
    let chosen_peak = sim.world().resource::<SectPoliticsState>().preferred_trial_peak;

    let mut combatant_sids = Vec::new();
    match tradition {
        SectTrialTradition::SweeperChores => {
            let paid = sim
                .world_mut()
                .get_mut::<Wallet>(player)
                .is_some_and(|mut w| w.pay_copper_value(35));
            if !paid {
                return Err("Need 35c tribute to begin the Sweeper Gate-Step Chores.".to_string());
            }
            let mut taken = vec![ppos, ex_pos];
            for _ in 0..3 {
                let spot = free_spot_near(sim, ex_pos, &taken, 6);
                taken.push(spot);
                let _ = crate::furniture::spawn_furniture(
                    sim.world_mut(),
                    "courtyard_step_debris",
                    Some("wood"),
                    spot,
                    None,
                    false,
                    None,
                );
            }
        }
        SectTrialTradition::Orthodox => {
            let mut taken = vec![ppos, ex_pos];
            ensure_courtyard_furniture(sim, "jasper_heart_mirror", "spirit_jade", ex_pos, &mut taken);
            ensure_courtyard_furniture(sim, "elemental_spirit_pillar", "limestone", ex_pos, &mut taken);
            // Guarantee a courtyard sparring disciple exists (dormant until Pillar stage clears).
            let existing = find_or_spawn_trial_fighter(sim, &faction_id, "Senior Trial Disciple", "sect_disciple", "sect_disciple", ex_pos, &mut taken);
            if let Some(sid) = existing {
                combatant_sids.push(sid);
            }
        }
        SectTrialTradition::Demonic => {
            let (hp_cur, hp_max) = sim.world().get::<Health>(player).map_or((10, 10), |h| (h.current, h.max.max(1)));
            if hp_cur * 100 / hp_max < 45 {
                return Err("Recover past 45% HP before stepping into the Blood-Pit Survival Brawl.".to_string());
            }
            let mut taken = vec![ppos, ex_pos];
            for idx in 1..=2 {
                let nm = format!("Blood-Pit Initiate #{idx}");
                if let Some(sid) = find_or_spawn_trial_fighter(sim, &faction_id, &nm, "jackal_bandit", "jackal_bandit", ex_pos, &mut taken) {
                    combatant_sids.push(sid);
                    activate_combatant(sim.world_mut(), sid, true);
                }
            }
        }
        SectTrialTradition::Monastic => {
            let mut taken = vec![ppos, ex_pos];
            ensure_courtyard_furniture(sim, "lotus_ablution_basin", "bronze", ex_pos, &mut taken);
            ensure_courtyard_furniture(sim, "ordination_incense_brazier", "bronze", ex_pos, &mut taken);
            if let Some(sid) = find_or_spawn_trial_fighter(sim, &faction_id, "Arhat Trial Monk", "monastic_disciple", "monastic_disciple", ex_pos, &mut taken) {
                combatant_sids.push(sid);
            }
        }
        SectTrialTradition::Beggars => {
            if sim.content().items.contains_key("cracked_alms_bowl")
                && let Some(bowl) = crate::items::spawn_standard_item(sim.world_mut(), "cracked_alms_bowl")
                && let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(player)
            {
                inv.items.push(bowl);
            }
            combatant_sids.push(examiner_sid);
        }
    }

    let qid = {
        let mut ql = sim.world_mut().resource_mut::<QuestLog>();
        let id = ql.next_id;
        ql.next_id = ql.next_id.saturating_add(1);
        ql.quests.push(QuestEntry {
            id,
            stream: QuestStream::SectEntranceTrial,
            title: format!("{sect_name}, {}", tradition.label()),
            issuer_faction: faction_id.clone(),
            description: String::new(),
            objective: QuestObjectiveKind::CompleteSectTrialStage,
            target_count: tradition.total_stages() as u32,
            progress: 0,
            reward_copper: 0,
            reward_stones: 0,
            reward_merit: if style == SectTrialStyle::SweeperTribute { 0 } else { 15 },
            reward_rep: if style == SectTrialStyle::SweeperTribute { 8 } else { 15 },
            status: QuestStatus::Active,
            target_coords: None,
            target_site_name: Some(sect_name.clone()),
            star_rating: 1,
            deadline_day: None,
            pinned_on_atlas: false,
            source_board: "sect_examiner".to_string(),
            biaoju_dest_site: None,
        });
        id
    };

    let trial = ActiveSectTrial {
        faction_id,
        sect_name: sect_name.clone(),
        tradition,
        chosen_peak,
        conceal_evil_heart: style == SectTrialStyle::ConcealEvilHeart,
        concealed_passed: false,
        stage: 0,
        total_stages: tradition.total_stages(),
        sub_progress: 0,
        spar_turns: 0,
        prodigy_pillar: false,
        prodigy_spar: false,
        ruthless_pit_finish: None,
        examiner_sid,
        quest_id: qid,
        combatant_sids,
        downed_rival_sid: None,
        begged_npc_sids: Vec::new(),
        brazier_anchor: None,
        bout_awaiting_retry: false,
    };
    let inst = trial.stage_instruction();
    sync_trial_quest(sim.world_mut(), &trial);
    sim.world_mut().resource_mut::<SectPoliticsState>().active_trial = Some(trial);

    if record_replay {
        sim.push_replay(ReplayCommand::SectTrialDialogAct {
            npc_sid: examiner_sid,
            act: match style {
                SectTrialStyle::SweeperTribute => "trial_start_sweeper",
                SectTrialStyle::ConcealEvilHeart => "trial_start_conceal",
                SectTrialStyle::StandardGate => "trial_start",
            }
            .to_string(),
            arg: String::new(),
        });
    }
    let msg = format!("Began {sect_name} {}! {inst}", tradition.label());
    push_log(sim.world_mut(), msg.clone());
    Ok(msg)
}

fn find_or_spawn_trial_fighter(
    sim: &mut Simulation,
    faction_id: &str,
    name: &str,
    cid: &str,
    sprite: &str,
    origin: GridPos,
    taken: &mut Vec<GridPos>,
) -> Option<u64> {
    if let Some(sid) = sim.world().iter_entities().find_map(|e| {
        (e.get::<DisplayName>().is_some_and(|d| d.0 == name)
            && e.get::<Dead>().is_none()
            && e.get::<Faction>().is_some_and(|f| f.0 == faction_id))
        .then(|| e.get::<StableId>().map(|s| s.0))
        .flatten()
    }) {
        return Some(sid);
    }
    let sp = free_spot_near(sim, origin, taken, 7);
    taken.push(sp);
    spawn_courtyard_npc(sim, cid, name, sprite, faction_id, sp).map(|(_, sid)| sid)
}

fn activate_combatant(world: &mut World, sid: u64, hostile: bool) {
    let Some(e) = find_entity_by_sid(world, sid) else { return };
    if let Some(mut h) = world.get_mut::<Health>(e) {
        h.current = h.max;
    }
    let mut em = world.entity_mut(e);
    if hostile {
        em.remove::<NeutralAi>().insert(HostileAi);
    } else {
        em.remove::<HostileAi>().insert(NeutralAi);
    }
    if let Some(mut intent) = em.get_mut::<Intent>() {
        intent.0 = None;
    }
}

pub fn retry_trial_bout(sim: &mut Simulation, examiner_sid: u64, record_replay: bool) -> Result<String, String> {
    let player = sim.player().ok_or("No active cultivator.")?;
    let (hp_cur, hp_max) = sim.world().get::<Health>(player).map_or((10, 10), |h| (h.current, h.max.max(1)));
    if hp_cur * 100 / hp_max < 40 {
        return Err("Recover past 40% HP before re-entering the trial ring!".to_string());
    }
    let sids = {
        let mut pol = sim.world_mut().resource_mut::<SectPoliticsState>();
        let Some(ref mut t) = pol.active_trial else {
            return Err("No active Entrance Trial.".to_string());
        };
        if t.examiner_sid != examiner_sid {
            return Err("Speak to your own Gate Examiner to retry this trial bout.".to_string());
        }
        t.bout_awaiting_retry = false;
        t.spar_turns = 0;
        if t.tradition == SectTrialTradition::Demonic {
            t.sub_progress = 0;
        }
        t.combatant_sids.clone()
    };
    for sid in sids {
        activate_combatant(sim.world_mut(), sid, true);
    }
    if let Some(t) = sim.world().resource::<SectPoliticsState>().active_trial.clone() {
        sync_trial_quest(sim.world_mut(), &t);
    }
    if record_replay {
        sim.push_replay(ReplayCommand::SectTrialDialogAct {
            npc_sid: examiner_sid,
            act: "trial_retry_bout".to_string(),
            arg: String::new(),
        });
    }
    let msg = "The Gate Examiner strikes the bronze gong, step forward and resume your trial bout!".to_string();
    push_log(sim.world_mut(), msg.clone());
    Ok(msg)
}

pub fn abandon_trial(sim: &mut Simulation) -> Result<String, String> {
    let trial = sim
        .world_mut()
        .resource_mut::<SectPoliticsState>()
        .active_trial
        .take()
        .ok_or("No active Entrance Trial to abandon.")?;
    for sid in &trial.combatant_sids {
        activate_combatant(sim.world_mut(), *sid, false);
    }
    sim.world_mut()
        .resource_mut::<QuestLog>()
        .quests
        .retain(|q| q.id != trial.quest_id);
    if trial.tradition == SectTrialTradition::SweeperChores {
        let debris: Vec<Entity> = sim
            .world()
            .iter_entities()
            .filter(|e| e.get::<PlacedFurniture>().is_some_and(|pf| pf.def_id == "courtyard_step_debris"))
            .map(|e| e.id())
            .collect();
        for d in debris {
            let _ = sim.world_mut().despawn(d);
        }
    }
    let msg = format!("Abandoned the {} {}.", trial.sect_name, trial.tradition.label());
    push_log(sim.world_mut(), msg.clone());
    Ok(msg)
}

/// Complete a cleared playable trial by reporting back to the Examiner NPC, awarding
/// Inner Disciple / Outer Disciple / Sweeper rank, vestments, and the Split-Seal Ceremony popup!
pub fn turn_in_trial_via_dialogue(
    sim: &mut Simulation,
    examiner_sid: u64,
    record_replay: bool,
) -> Result<String, String> {
    let player = sim.player().ok_or("No active cultivator.")?;
    let ppos = sim.player_pos().ok_or("No position.")?;
    let trial = {
        let pol = sim.world().resource::<SectPoliticsState>();
        let t = pol.active_trial.clone().ok_or("You have no active Entrance Trial.")?;
        if t.examiner_sid != examiner_sid {
            return Err("Report back to the Examiner who registered your trial.".to_string());
        }
        if !t.ready_to_turn_in() {
            return Err(format!("Trial incomplete! {}", t.stage_instruction()));
        }
        t
    };

    for sid in &trial.combatant_sids {
        activate_combatant(sim.world_mut(), *sid, false);
    }

    let is_sweeper = trial.tradition == SectTrialTradition::SweeperChores;
    let is_monastic = trial.tradition == SectTrialTradition::Monastic;
    let is_beggar = trial.tradition == SectTrialTradition::Beggars;
    let is_demonic = trial.tradition == SectTrialTradition::Demonic;

    let prodigy_inner = !is_sweeper
        && match trial.tradition {
            SectTrialTradition::Orthodox => trial.prodigy_pillar && trial.prodigy_spar,
            SectTrialTradition::Demonic => trial.prodigy_spar,
            SectTrialTradition::Monastic => trial.prodigy_spar,
            SectTrialTradition::Beggars => trial.prodigy_spar,
            SectTrialTradition::SweeperChores => false,
        };

    let rank = if is_sweeper {
        SectRank::Sweeper
    } else if prodigy_inner {
        SectRank::InnerDisciple
    } else {
        SectRank::OuterDisciple
    };
    let bonus_merit = if is_sweeper {
        0
    } else if prodigy_inner {
        30
    } else {
        15
    } + if trial.ruthless_pit_finish == Some(true) { 12 } else { 0 };
    let bonus_favor = if is_sweeper { 6 } else if prodigy_inner { 25 } else { 15 };

    {
        let mut pol = sim.world_mut().resource_mut::<SectPoliticsState>();
        pol.active_trial = None;
        pol.enrolled_faction = Some(trial.faction_id.clone());
        pol.enrolled_name = trial.sect_name.clone();
        pol.rank = rank;
        pol.peak = trial.chosen_peak;
        if is_monastic {
            pol.precepts_active = true;
            pol.precept_violations = 0;
            pol.mad_monk_asura = false;
        }
        if is_beggar {
            pol.beggar_knots = pol.beggar_knots.max(if prodigy_inner { 2 } else { 1 });
        }
        if trial.concealed_passed {
            pol.infiltrated_evil_heart = true;
        }
        if !is_sweeper {
            pol.trial_passed = true;
            pol.merit += bonus_merit;
        }
        if let Some(ps) = pol.peaks.iter_mut().find(|p| p.peak == trial.chosen_peak) {
            ps.player_favor += bonus_favor;
        }
        pol.politics_log.push(format!(
            "Inducted into {} as {} under {} via playable {}.",
            trial.sect_name,
            rank.label(),
            trial.chosen_peak.label(),
            trial.tradition.label()
        ));
    }

    if let Some(q) = sim.world_mut().resource_mut::<QuestLog>().quests.iter_mut().find(|q| q.id == trial.quest_id) {
        q.progress = q.target_count;
        q.status = QuestStatus::Claimed;
        q.description = format!("Cleared and sworn in as {}.", rank.label());
    }
    add_reputation(sim.world_mut(), &trial.faction_id, if is_sweeper { 8 } else if prodigy_inner { 25 } else { 15 });

    // Remove temporary trial items (`blood_pit_iron_tally`, `cracked_alms_bowl`).
    let remove_ids: Vec<Entity> = sim
        .world()
        .get::<Inventory>(player)
        .map(|inv| {
            inv.items
                .iter()
                .copied()
                .filter(|&ie| {
                    sim.world().get::<ItemKind>(ie).is_some_and(|k| {
                        matches!(k.0.as_str(), "blood_pit_iron_tally" | "cracked_alms_bowl")
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    if !remove_ids.is_empty() {
        if let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(player) {
            inv.items.retain(|ie| !remove_ids.contains(ie));
        }
        for ie in remove_ids {
            let _ = sim.world_mut().despawn(ie);
        }
    }

    // Grant starter vestments & prodigy pill bonus.
    let mut gifts: Vec<&str> = if is_monastic {
        vec!["bodhi_prayer_beads", "padded_robe"]
    } else if is_beggar {
        vec!["knotted_beggar_gourd", "blank_jade_slip"]
    } else {
        vec!["padded_robe", "blank_jade_slip"]
    };
    if prodigy_inner {
        gifts.push("qi_gathering_pill");
    }
    let mut granted_names = Vec::new();
    for gid in gifts {
        if sim.content().items.contains_key(gid)
            && let Ok(item_e) = sim.spawn_item(gid, ppos)
        {
            sim.world_mut().entity_mut(item_e).remove::<GridPos>();
            if let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(player) {
                inv.items.push(item_e);
            }
            if let Some(def) = sim.content().items.get(gid) {
                granted_names.push(def.name.clone());
            }
        }
    }

    let mut badges = vec![rank.label().to_string(), trial.chosen_peak.label().to_string()];
    if prodigy_inner {
        badges.push("Prodigy: Direct Inner Disciple".to_string());
    }
    if trial.concealed_passed {
        badges.push("Covert Infiltrator".to_string());
    } else if is_monastic {
        badges.push("Monastic Precepts".to_string());
    } else if is_beggar {
        badges.push(if prodigy_inner { "2-Knot Pouch" } else { "1-Knot Pouch" }.to_string());
    } else if is_demonic {
        badges.push("Blood-Pit Survivor".to_string());
    }

    let extra_rule = match trial.tradition {
        SectTrialTradition::Monastic => "Monastic Vows: Keep meat, wine, marriage & murder precepts (+25% Arhat Armor, -50% Heart Demon).",
        SectTrialTradition::Beggars => "Gaibang Brotherhood: Beg for alms & Eavesdrop on crowds to uncover hidden NPC secrets.",
        SectTrialTradition::Demonic => "Stronghold Law: Strength rules all, plunder, extortion & dark karma earn Elder favor.",
        SectTrialTradition::SweeperChores => "Rule I: Complete sect chores and gather merit to earn outer disciple robes.",
        SectTrialTradition::Orthodox => "Rule I: Obey Law-Enforcement Hall summons and uphold peak standing.",
    };
    let gift_line = if granted_names.is_empty() {
        "Starter vestments issued.".to_string()
    } else {
        format!("Granted: {}", granted_names.join(", "))
    };
    let summary_line = if prodigy_inner {
        format!("Exceptional {} performance impressed a Peak Elder -> Direct Inner Disciple (+{bonus_merit} Merit, +{bonus_favor} Favor)!", trial.tradition.label())
    } else {
        format!("Cleared playable {} (+{bonus_merit} Merit, +{bonus_favor} Peak Favor).", trial.tradition.label())
    };
    sim.world_mut()
        .resource_mut::<crate::scene_popups::ScenePopupQueue>()
        .push_scene(crate::scene_popups::ScenePopupData {
            kind: "sect_induction".to_string(),
            icon: "sect".to_string(),
            title: format!("Inducted into {}", trial.sect_name),
            subtitle: format!("{} · {}", rank.label(), trial.chosen_peak.label()),
            flavor: if is_monastic {
                "Bronze temple bells echo nine times across the courtyard as incense scars sear your vow into memory.".to_string()
            } else if is_beggar {
                "Laughter rings over cracked earthenware bowls as a seasoned elder ties knots upon your hemp pouch.".to_string()
            } else if is_demonic {
                "Torches roar around the blood-stained iron pit as the stronghold raises its blades to claim you.".to_string()
            } else {
                "Incense curls beneath the mountain gate bell as your name is brushed into the sect ledger.".to_string()
            },
            lines: vec![
                summary_line,
                format!("Assigned Peak: {} ({} focus)", trial.chosen_peak.label(), trial.chosen_peak.dao_focus()),
                extra_rule.to_string(),
                gift_line,
            ],
            badges,
        });

    if record_replay {
        sim.push_replay(ReplayCommand::SectTrialDialogAct {
            npc_sid: examiner_sid,
            act: "trial_turn_in".to_string(),
            arg: String::new(),
        });
    }
    crate::tutorial::mark_milestone(sim.world_mut(), crate::tutorial::MS_SECT_TRIAL);
    let msg = format!(
        "Inducted into {} as {} under {}!{}",
        trial.sect_name,
        rank.label(),
        trial.chosen_peak.label(),
        if prodigy_inner { " (Prodigy direct Inner Disciple!)" } else { "" }
    );
    push_log(sim.world_mut(), msg.clone());
    Ok(msg)
}

/// Handle playable furniture props inside a Sect Trial courtyard.
pub fn handle_trial_furniture(
    sim: &mut Simulation,
    player: Entity,
    furn_entity: Entity,
    def_id: &str,
    action: FurnitureAction,
) -> Result<String, String> {
    match action {
        FurnitureAction::TouchHeartMirror => {
            if def_id != "jasper_heart_mirror" {
                return Err("That is not a Jasper Heart-Mirror Stele.".to_string());
            }
            let cur_day = sim.world().resource::<GameTime>().day() as u32;
            let no_shadow = sim
                .world()
                .get_resource::<crate::ecology_phenomena::EcologyPhenomenaState>()
                .is_some_and(|e| e.shadow_mortgaged_until_day >= cur_day && e.shadow_mortgaged_until_day > 0);
            if no_shadow {
                let skey = crate::crime_justice::current_settlement_key(sim.world());
                sim.world_mut()
                    .resource_mut::<crate::crime_justice::CrimeJusticeState>()
                    .ledgers
                    .entry(skey)
                    .or_default()
                    .unmasked_heat_copper += 20;
                return Ok(
                    "HORROR! The Jasper Heart-Mirror reveals NO SHADOW behind you! Orthodox proctors scream 'GHOST!' (+20 heat)"
                        .to_string(),
                );
            }
            let Some(t) = sim.world().resource::<SectPoliticsState>().active_trial.clone() else {
                return Err("Speak with the Gate Proctor first to begin the Orthodox 3-Gate Trial.".to_string());
            };
            if t.tradition != SectTrialTradition::Orthodox || t.stage != 0 {
                return Err("The Heart-Mirror only reflects candidates on Stage 1 of the Orthodox Trial.".to_string());
            }
            let karma = sim.world().get::<Cultivation>(player).map_or(0, |c| c.karma);
            let demon = sim.world().get::<Cultivation>(player).map_or(0, |c| c.heart_demon);
            let evil_heart = karma < -15 || demon >= 45;
            if evil_heart && !t.conceal_evil_heart {
                return Err(format!(
                    "The Jasper Heart-Mirror trembles before your dark Dao heart (Karma {karma}, Heart Demon {demon})! Abandon & re-register with 'Conceal Evil Heart' or seek an unorthodox stronghold."
                ));
            }
            let mut concealed_ok = false;
            let note = if evil_heart && t.conceal_evil_heart {
                let stance_b = if crate::weiya::aura_stance_of(sim.world(), player) == AuraStance::Concealed { 28 } else { 0 };
                let mask_b = if sim.world().resource::<crate::tianji_scrolls::TianjiState>().mask_active { 26 } else { 0 };
                let stealth = crate::skills::skill_level(sim.world(), player, crate::skills::SkillId::BreathStealth) as i32 * 3;
                let calm = crate::skills::skill_level(sim.world(), player, crate::skills::SkillId::HeartCalm) as i32 * 3;
                let tongue = crate::skills::skill_level(sim.world(), player, crate::skills::SkillId::SilverTongue) as i32 * 2;
                let mental = sim
                    .world()
                    .get::<crate::persona_stats::PersonaStats>(player)
                    .map_or(30, |p| (p.wit as i32 + p.willpower as i32) / 3);
                let d30 = sim.world_mut().resource_mut::<SimRng>().range_inclusive(1, 30);
                let score = stance_b + mask_b + stealth + calm + tongue + mental + d30;
                let dc = 72 + (-karma).max(0) * 3 / 4 + demon as i32 / 2;
                if score < dc {
                    let hp_max = sim.world().get::<Health>(player).map_or(20, |h| h.max.max(1));
                    let strike = (hp_max * 25 / 100).max(1);
                    if let Some(mut h) = sim.world_mut().get_mut::<Health>(player) {
                        h.current = (h.current - strike).max(1);
                    }
                    add_reputation(sim.world_mut(), &t.faction_id, -15);
                    sim.world_mut().resource_mut::<SectPoliticsState>().mole_suspicion =
                        sim.world().resource::<SectPoliticsState>().mole_suspicion.saturating_add(12);
                    return Err(format!(
                        "EXPOSED! The Heart-Mirror flashes crimson ({score} vs DC {dc})! The proctor palm-strikes you back (-{strike} HP, -15 rep). Equip a mask / conceal aura and touch the mirror again!"
                    ));
                }
                concealed_ok = true;
                crate::persona_stats::grow_persona_stat(sim.world_mut(), player, crate::persona_stats::PersonaAttr::Wit, 2, "deceiving the Orthodox Heart-Mirror");
                crate::persona_stats::grow_persona_stat(sim.world_mut(), player, crate::persona_stats::PersonaAttr::Presence, 1, "smiling past Orthodox examiners");
                format!("Fooled the Heart-Mirror ({score} vs DC {dc}), Covert Infiltrator!")
            } else {
                crate::persona_stats::grow_persona_stat(sim.world_mut(), player, crate::persona_stats::PersonaAttr::Willpower, 1, "clearing the Jasper Heart-Mirror");
                "Pure resonance gleams across the Jasper Heart-Mirror (+1 Willpower).".to_string()
            };
            {
                let mut pol = sim.world_mut().resource_mut::<SectPoliticsState>();
                if let Some(ref mut at) = pol.active_trial {
                    at.stage = 1;
                    at.concealed_passed |= concealed_ok;
                    let clone = at.clone();
                    sync_trial_quest(sim.world_mut(), &clone);
                }
            }
            Ok(format!("Stage 1/3 Passed! {note} Next: Channel the Five-Phase Resonance Pillar."))
        }
        FurnitureAction::ChannelSpiritPillar => {
            if def_id != "elemental_spirit_pillar" {
                return Err("That is not a Five-Phase Resonance Pillar.".to_string());
            }
            let Some(t) = sim.world().resource::<SectPoliticsState>().active_trial.clone() else {
                return Err("Speak with the Gate Proctor first to begin the Orthodox 3-Gate Trial.".to_string());
            };
            if t.tradition != SectTrialTradition::Orthodox || t.stage != 1 {
                return Err("Clear the Heart-Mirror first before channeling the Resonance Pillar.".to_string());
            }
            let root_id = sim.world().get::<SpiritRoot>(player).map(|r| r.0.clone()).unwrap_or_default();
            let root_speed = sim.content().spirit_roots.get(&root_id).map_or(100, |r| r.progress_percent);
            let ap = sim.world().resource::<crate::ascension_paths::AscensionPathsState>();
            let tixiu_crack = root_id == "no_root" || ap.tixiu.realm.tier() >= 1 || ap.tixiu.blood_vitality >= 55;
            let prodigy = root_speed >= 130 || tixiu_crack;
            let grade_txt = if tixiu_crack && root_speed < 130 {
                "Your sheer Blood-Vitality cracks the Five-Phase Pillar's jade gauge [Prodigy]!"
            } else if root_speed >= 130 {
                "Blinding five-phase light erupts to the pillar crown [Prodigy]!"
            } else {
                "Steady elemental light climbs halfway up the pillar."
            };
            let sids = {
                let mut pol = sim.world_mut().resource_mut::<SectPoliticsState>();
                let mut out = Vec::new();
                if let Some(ref mut at) = pol.active_trial {
                    at.prodigy_pillar = prodigy;
                    at.stage = 2;
                    at.spar_turns = 0;
                    out = at.combatant_sids.clone();
                    let clone = at.clone();
                    sync_trial_quest(sim.world_mut(), &clone);
                }
                out
            };
            for sid in sids {
                activate_combatant(sim.world_mut(), sid, true);
            }
            Ok(format!("Stage 2/3 Passed! {grade_txt} Step into the ring and spar the Senior Trial Disciple!"))
        }
        FurnitureAction::CleanseAndRingBell => {
            if def_id != "lotus_ablution_basin" {
                return Err("That is not a Lotus Basin & Bronze Bell.".to_string());
            }
            let Some(t) = sim.world().resource::<SectPoliticsState>().active_trial.clone() else {
                return Err("Speak with the Ordination Abbot first to begin the Monastic Trial.".to_string());
            };
            if t.tradition != SectTrialTradition::Monastic || t.stage != 0 {
                return Err("The basin has already cleansed you for this ordination.".to_string());
            }
            let sids = {
                let mut pol = sim.world_mut().resource_mut::<SectPoliticsState>();
                let mut out = Vec::new();
                if let Some(ref mut at) = pol.active_trial {
                    at.stage = 1;
                    at.spar_turns = 0;
                    out = at.combatant_sids.clone();
                    let clone = at.clone();
                    sync_trial_quest(sim.world_mut(), &clone);
                }
                out
            };
            for sid in sids {
                activate_combatant(sim.world_mut(), sid, true);
            }
            Ok("Stage 1/3 Passed! Clear water cools your palms as the Bronze Temple Bell tolls. Spar the Arhat Trial Monk!".to_string())
        }
        FurnitureAction::KneelIncenseBrazier => {
            if def_id != "ordination_incense_brazier" {
                return Err("That is not the Nine-Incense Ordination Brazier.".to_string());
            }
            let ppos = sim.player_pos().ok_or("No position.")?;
            let Some(t) = sim.world().resource::<SectPoliticsState>().active_trial.clone() else {
                return Err("Speak with the Ordination Abbot first to begin the Monastic Trial.".to_string());
            };
            if t.tradition != SectTrialTradition::Monastic || t.stage != 2 {
                return Err("Complete the Lotus Basin & Arhat Spar before taking the Nine-Incense vow.".to_string());
            }
            let (hp_cur, hp_max) = sim.world().get::<Health>(player).map_or((10, 10), |h| (h.current, h.max.max(1)));
            let burn = (hp_max * 5 / 100).max(1).min(hp_cur.saturating_sub(1));
            if let Some(mut h) = sim.world_mut().get_mut::<Health>(player) {
                h.current = (h.current - burn).max(1);
            }
            if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
                c.heart_demon = c.heart_demon.saturating_sub(10);
            }
            sim.world_mut().resource_mut::<GameTime>().ticks += 10;
            let next_sub = t.sub_progress.saturating_add(1);
            if next_sub >= 3 {
                crate::persona_stats::grow_persona_stat(
                    sim.world_mut(),
                    player,
                    crate::persona_stats::PersonaAttr::Willpower,
                    1,
                    "enduring the Nine-Incense Ring-Scar Ordination",
                );
                let mut pol = sim.world_mut().resource_mut::<SectPoliticsState>();
                if let Some(ref mut at) = pol.active_trial {
                    at.sub_progress = 3;
                    at.stage = 3;
                    at.brazier_anchor = None;
                    let clone = at.clone();
                    sync_trial_quest(sim.world_mut(), &clone);
                }
                Ok(format!("Incense Vow 3/3 COMPLETE! (-{burn} HP, -10 Heart Demon, +1 Willpower). Bow to the Ordination Abbot to receive your robes & Precepts!"))
            } else {
                let mut pol = sim.world_mut().resource_mut::<SectPoliticsState>();
                if let Some(ref mut at) = pol.active_trial {
                    at.sub_progress = next_sub;
                    at.brazier_anchor = Some(ppos);
                    let clone = at.clone();
                    sync_trial_quest(sim.world_mut(), &clone);
                }
                Ok(format!("Incense Vow {next_sub}/3 endured (-{burn} HP, -10 Heart Demon). Stay on this tile & kneel again!"))
            }
        }
        FurnitureAction::SweepStepDebris => {
            if def_id != "courtyard_step_debris" {
                return Err("There is no debris to sweep there.".to_string());
            }
            let _ = sim.world_mut().despawn(furn_entity);
            sim.world_mut().resource_mut::<GameTime>().ticks += 10;
            let mut pol = sim.world_mut().resource_mut::<SectPoliticsState>();
            let Some(ref mut at) = pol.active_trial else {
                return Ok("You sweep away the fallen leaves tidily.".to_string());
            };
            if at.tradition != SectTrialTradition::SweeperChores {
                return Ok("You sweep away the fallen leaves tidily.".to_string());
            }
            at.sub_progress = at.sub_progress.saturating_add(1).min(3);
            let done = at.sub_progress;
            if done >= 3 {
                at.stage = 1;
            }
            let clone = at.clone();
            sync_trial_quest(sim.world_mut(), &clone);
            if done >= 3 {
                Ok("Swept 3/3 gate steps spotless! Report back to the Examiner for your Sweeper robe.".to_string())
            } else {
                Ok(format!("Swept the stone steps cleanly ({done}/3 done)."))
            }
        }
        _ => Err("Not a sect trial prop action.".to_string()),
    }
}

/// Hooked from `systems::handle_damage`: keeps Orthodox/Monastic/Beggar spars strictly non-lethal,
/// and hauls knocked-out Demonic Blood-Pit initiates outside at `1 HP` to heal & retry.
pub fn try_resolve_sect_trial_combat(world: &mut World, target: Entity, _source: Option<Entity>) -> bool {
    let Some(t) = world.get_resource::<SectPoliticsState>().and_then(|p| p.active_trial.clone()) else {
        return false;
    };
    let in_combat_stage = matches!(
        (t.tradition, t.stage),
        (SectTrialTradition::Orthodox, 2)
            | (SectTrialTradition::Demonic, 0)
            | (SectTrialTradition::Monastic, 1)
            | (SectTrialTradition::Beggars, 2)
    );
    if !in_combat_stage {
        return false;
    }
    let Some(hp) = world.get::<Health>(target).copied() else { return false };
    let is_player = world.get::<DirectPlayerControl>(target).is_some();
    let t_sid = world.get::<StableId>(target).map(|s| s.0);
    let is_trial_foe = t_sid.is_some_and(|sid| t.combatant_sids.contains(&sid));
    if !is_player && !is_trial_foe {
        return false;
    }

    // Track exchange count each time a blow lands.
    let turns = {
        let mut pol = world.resource_mut::<SectPoliticsState>();
        if let Some(ref mut at) = pol.active_trial {
            at.spar_turns = at.spar_turns.saturating_add(1);
            at.spar_turns
        } else {
            0
        }
    };

    if is_player {
        let knocked_out = hp.current <= 1 || (t.tradition != SectTrialTradition::Demonic && hp.current * 100 <= hp.max * 10);
        if !knocked_out {
            return false;
        }
        if let Some(mut h) = world.get_mut::<Health>(target) {
            h.current = 1;
        }
        for &sid in &t.combatant_sids {
            activate_combatant(world, sid, false);
        }
        if t.tradition == SectTrialTradition::Demonic
            && let Some(pos) = world.get::<GridPos>(target).copied()
            && let Some(ex_pos) = find_entity_by_sid(world, t.examiner_sid).and_then(|e| world.get::<GridPos>(e).copied())
        {
            let dx = (pos.x - ex_pos.x).signum();
            let dy = (pos.y - ex_pos.y).signum();
            let toss = GridPos::new(pos.x + dx * 2, pos.y + dy * 2);
            if world.resource::<TileMap>().is_walkable(toss)
                && let Some(mut gp) = world.get_mut::<GridPos>(target)
            {
                *gp = toss;
            }
        }
        let mut pol = world.resource_mut::<SectPoliticsState>();
        if let Some(ref mut at) = pol.active_trial {
            at.bout_awaiting_retry = true;
            let clone = at.clone();
            sync_trial_quest(world, &clone);
        }
        push_log(
            world,
            if t.tradition == SectTrialTradition::Demonic {
                "Iron hooks haul you out of the Blood-Pit at 1 HP! Heal past 40% HP and speak with the Overseer to retry."
            } else {
                "The examiner intercepts the final blow at 1 HP! Heal past 40% HP and speak to the Proctor to re-challenge."
            },
        );
        return true;
    }

    // Check trial opponent defeat or exchange limit.
    let exchange_cap = match t.tradition {
        SectTrialTradition::Orthodox | SectTrialTradition::Monastic => 8,
        SectTrialTradition::Beggars => 5,
        _ => u16::MAX,
    };
    let threshold = if t.tradition == SectTrialTradition::Demonic { 15 } else { 25 };
    let defeated = hp.current * 100 <= hp.max * threshold || turns >= exchange_cap;
    if !defeated {
        return false;
    }
    let opp_pos = world.get::<GridPos>(target).copied().unwrap_or_default();
    if let Some(mut h) = world.get_mut::<Health>(target) {
        h.current = (hp.max * threshold / 100).max(1);
    }
    world.entity_mut(target).remove::<HostileAi>().insert(NeutralAi);
    if let Some(mut intent) = world.get_mut::<Intent>(target) {
        intent.0 = None;
    }

    if t.tradition == SectTrialTradition::Demonic {
        let new_sub = t.sub_progress.saturating_add(1);
        let mut pol = world.resource_mut::<SectPoliticsState>();
        if let Some(ref mut at) = pol.active_trial {
            at.sub_progress = new_sub;
            at.downed_rival_sid = t_sid;
            if new_sub >= 2 {
                at.prodigy_spar = turns <= 10;
                at.stage = 1;
                let clone = at.clone();
                sync_trial_quest(world, &clone);
                if let Some(tally) = crate::items::spawn_standard_item(world, "blood_pit_iron_tally") {
                    world.entity_mut(tally).insert(opp_pos);
                }
                push_log(world, "Blood-Pit cleared (2/2)! A Blood-Pit Iron Tally clatters to the stones, pick it up (and decide your downed rival's fate)!");
            } else {
                let clone = at.clone();
                sync_trial_quest(world, &clone);
                push_log(world, "First Blood-Pit Initiate downed (1/2)! Finish the second rival!");
            }
        }
        return true;
    }

    let fast_cap = match t.tradition {
        SectTrialTradition::Orthodox => 6,
        SectTrialTradition::Monastic => 7,
        SectTrialTradition::Beggars => 6,
        _ => 6,
    };
    let mut next_note = String::new();
    {
        let mut pol = world.resource_mut::<SectPoliticsState>();
        if let Some(ref mut at) = pol.active_trial {
            at.prodigy_spar = turns <= fast_cap;
            if at.tradition == SectTrialTradition::Monastic {
                at.stage = 2;
                at.sub_progress = 0;
                next_note = "Next: Kneel beside the Nine-Incense Ordination Brazier for 3 unbroken vows!".to_string();
            } else {
                at.stage = at.total_stages;
                next_note = "Report back to the Examiner to swear your gate oath!".to_string();
            }
            let clone = at.clone();
            sync_trial_quest(world, &clone);
        }
    }
    push_log(
        world,
        format!(
            "Trial bout won in {turns} exchanges{}! {next_note}",
            if turns <= fast_cap { " [Exceptional Form!]" } else { "" }
        ),
    );
    true
}

/// Demonic Blood-Pit post-victory choice: spare or ruthlessly finish/humiliate the downed rival.
pub fn handle_downed_rival_fate(sim: &mut Simulation, rival_sid: u64, ruthless: bool, record_replay: bool) -> Result<String, String> {
    let player = sim.player().ok_or("No active cultivator.")?;
    {
        let mut pol = sim.world_mut().resource_mut::<SectPoliticsState>();
        let Some(ref mut at) = pol.active_trial else {
            return Err("No active Blood-Pit trial.".to_string());
        };
        if at.downed_rival_sid != Some(rival_sid) {
            return Err("That combatant is not your downed Blood-Pit rival.".to_string());
        }
        at.downed_rival_sid = None;
        at.ruthless_pit_finish = Some(ruthless);
    }
    if ruthless {
        if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
            c.karma -= 10;
        }
        crate::persona_stats::grow_persona_stat(sim.world_mut(), player, crate::persona_stats::PersonaAttr::Presence, 1, "crushing a Blood-Pit rival");
    } else if let Some(rival_e) = find_entity_by_sid(sim.world(), rival_sid) {
        crate::social::remember(sim.world_mut(), rival_e, player, "spared my life in the Blood-Pit", 25, false);
    }
    if record_replay {
        sim.push_replay(ReplayCommand::SectTrialRivalFate { rival_sid, ruthless });
    }
    let msg = if ruthless {
        "You stomp your boot upon the downed rival before the roaring gallery (-10 Karma, +12 bonus Merit on induction!).".to_string()
    } else {
        "You toss the defeated initiate a nod and leave them breathing, earning quiet gratitude in the pit.".to_string()
    };
    push_log(sim.world_mut(), msg.clone());
    Ok(msg)
}

pub fn on_trial_item_picked_up(world: &mut World, item_id: &str) {
    if item_id != "blood_pit_iron_tally" {
        return;
    }
    let mut pol = world.resource_mut::<SectPoliticsState>();
    let Some(ref mut at) = pol.active_trial else { return };
    if at.tradition == SectTrialTradition::Demonic && at.stage == 1 {
        at.stage = 2;
        let clone = at.clone();
        sync_trial_quest(world, &clone);
        push_log(world, "Claimed the Blood-Pit Iron Tally! Hand it to the Blood-Pit Overseer to be inducted.");
    }
}

pub fn on_trial_beg_alms(world: &mut World, player: Entity) -> String {
    let Some(ppos) = world.get::<GridPos>(player).copied() else { return String::new() };
    let t_opt = world.get_resource::<SectPoliticsState>().and_then(|p| p.active_trial.clone());
    let Some(t) = t_opt else { return String::new() };
    if t.tradition != SectTrialTradition::Beggars || t.stage != 0 {
        return String::new();
    }
    let passerby_sid = world.iter_entities().find_map(|e| {
        let sid = e.get::<StableId>()?.0;
        (e.id() != player
            && sid != t.examiner_sid
            && e.contains::<NeutralAi>()
            && !e.contains::<Dead>()
            && !t.begged_npc_sids.contains(&sid)
            && e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 4))
            .then_some(sid)
    });
    let Some(psid) = passerby_sid else {
        return " [Trial: Move within 4 tiles of a new passerby to count toward 2/2.]".to_string();
    };
    let mut pol = world.resource_mut::<SectPoliticsState>();
    let Some(ref mut at) = pol.active_trial else { return String::new() };
    at.begged_npc_sids.push(psid);
    let cnt = at.begged_npc_sids.len();
    if cnt >= 2 {
        at.stage = 1;
        let clone = at.clone();
        sync_trial_quest(world, &clone);
        " [Gaibang Trial Stage 1/3 Complete! Next: Eavesdrop on Crowd Secrets.]".to_string()
    } else {
        let clone = at.clone();
        sync_trial_quest(world, &clone);
        format!(" [Gaibang Trial: Begged {cnt}/2 passersby.]")
    }
}

pub fn on_trial_eavesdrop(world: &mut World) -> String {
    let examiner_opt = {
        let mut pol = world.resource_mut::<SectPoliticsState>();
        let Some(ref mut at) = pol.active_trial else { return String::new() };
        if at.tradition != SectTrialTradition::Beggars || at.stage != 1 {
            return String::new();
        }
        at.stage = 2;
        at.spar_turns = 0;
        let ex_sid = at.examiner_sid;
        let clone = at.clone();
        sync_trial_quest(world, &clone);
        Some(ex_sid)
    };
    if let Some(ex_sid) = examiner_opt {
        activate_combatant(world, ex_sid, true);
    }
    " [Gaibang Trial Stage 2/3 Complete! Trade sticks in the non-lethal 1v1 bout with the Nine-Knots Elder!]".to_string()
}

/// Called periodically during player actions/moves to enforce Monastic brazier kneeling continuity.
pub fn tick_sect_trial(world: &mut World) {
    let Some(player) = world
        .query_filtered::<Entity, With<DirectPlayerControl>>()
        .iter(world)
        .next()
    else {
        return;
    };
    let Some(ppos) = world.get::<GridPos>(player).copied() else { return };
    let mut reset = false;
    {
        let mut pol = world.resource_mut::<SectPoliticsState>();
        if let Some(ref mut at) = pol.active_trial
            && at.tradition == SectTrialTradition::Monastic
            && at.stage == 2
            && at.sub_progress > 0
            && at.sub_progress < 3
            && at.brazier_anchor.is_some_and(|anc| anc != ppos)
        {
            at.sub_progress = 0;
            at.brazier_anchor = None;
            let clone = at.clone();
            sync_trial_quest(world, &clone);
            reset = true;
        }
    }
    if reset {
        push_log(world, "You stepped away from the Ordination Brazier, your Nine-Incense vow resets to 0/3!");
    }
}

pub fn cycle_preferred_trial_peak(sim: &mut Simulation) -> SectPeak {
    let mut pol = sim.world_mut().resource_mut::<SectPoliticsState>();
    let idx = SectPeak::ALL
        .iter()
        .position(|&p| p == pol.preferred_trial_peak)
        .unwrap_or(0);
    let next = SectPeak::ALL[(idx + 1) % SectPeak::ALL.len()];
    pol.preferred_trial_peak = next;
    next
}

pub fn yield_trial_bout(sim: &mut Simulation, record_replay: bool) -> Result<String, String> {
    let (ex_sid, sids) = {
        let mut pol = sim.world_mut().resource_mut::<SectPoliticsState>();
        let Some(ref mut t) = pol.active_trial else {
            return Err("No active Entrance Trial bout to yield.".to_string());
        };
        let in_combat = matches!(
            (t.tradition, t.stage),
            (SectTrialTradition::Orthodox, 2)
                | (SectTrialTradition::Demonic, 0)
                | (SectTrialTradition::Monastic, 1)
                | (SectTrialTradition::Beggars, 2)
        );
        if !in_combat || t.bout_awaiting_retry {
            return Err("You are not currently inside an active trial bout.".to_string());
        }
        t.bout_awaiting_retry = true;
        t.spar_turns = 0;
        (t.examiner_sid, t.combatant_sids.clone())
    };
    for sid in sids {
        activate_combatant(sim.world_mut(), sid, false);
    }
    if let Some(t) = sim.world().resource::<SectPoliticsState>().active_trial.clone() {
        sync_trial_quest(sim.world_mut(), &t);
    }
    if record_replay {
        sim.push_replay(ReplayCommand::SectTrialDialogAct {
            npc_sid: ex_sid,
            act: "trial_yield_bout".to_string(),
            arg: String::new(),
        });
    }
    let msg = "You cup your fists and yield the bout. Heal up and speak to the Gate Examiner to re-challenge!".to_string();
    push_log(sim.world_mut(), msg.clone());
    Ok(msg)
}

impl Simulation {
    pub fn sect_trial_dialog_act(
        &mut self,
        npc_sid: u64,
        act: &str,
        arg: &str,
    ) -> Result<String, String> {
        self.sect_trial_dialog_act_inner(npc_sid, act, arg, true)
    }

    pub(crate) fn sect_trial_dialog_act_inner(
        &mut self,
        npc_sid: u64,
        act: &str,
        arg: &str,
        record_replay: bool,
    ) -> Result<String, String> {
        let msg = match act {
            "trial_cycle_peak" => {
                let next = cycle_preferred_trial_peak(self);
                if record_replay {
                    self.push_replay(ReplayCommand::SectTrialDialogAct {
                        npc_sid,
                        act: act.to_string(),
                        arg: arg.to_string(),
                    });
                }
                format!("Selected preferred Peak: {} ({} focus).", next.label(), next.dao_focus())
            }
            "trial_start" => register_trial_via_dialogue(self, npc_sid, SectTrialStyle::StandardGate, record_replay)?,
            "trial_start_conceal" => register_trial_via_dialogue(self, npc_sid, SectTrialStyle::ConcealEvilHeart, record_replay)?,
            "trial_start_sweeper" => register_trial_via_dialogue(self, npc_sid, SectTrialStyle::SweeperTribute, record_replay)?,
            "trial_retry_bout" => retry_trial_bout(self, npc_sid, record_replay)?,
            "trial_yield_bout" => yield_trial_bout(self, record_replay)?,
            "trial_abandon" => {
                let m = abandon_trial(self)?;
                if record_replay {
                    self.push_replay(ReplayCommand::SectTrialDialogAct {
                        npc_sid,
                        act: act.to_string(),
                        arg: arg.to_string(),
                    });
                }
                m
            }
            "trial_turn_in" => turn_in_trial_via_dialogue(self, npc_sid, record_replay)?,
            "claim_trial_writ" => {
                let m = claim_recruiter_trial_writ(self, npc_sid)?;
                if record_replay {
                    self.push_replay(ReplayCommand::SectTrialDialogAct {
                        npc_sid,
                        act: act.to_string(),
                        arg: arg.to_string(),
                    });
                }
                m
            }
            _ => return Err(format!("Unknown sect trial action '{act}'.")),
        };
        Ok(msg)
    }
}
