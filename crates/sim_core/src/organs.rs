//! V2.5 Forbidden Organ Alchemy, Corpses, Chimera Roots & Corpse Puppets.
//!
//! Named cultivators, spirit-root bearers, realm guardians, and major beasts leave
//! persistent [`Corpse`] bodies when slain. Predatory cultivators can extract organs
//! from corpses or living [`CagedCaptive`]s, graft stolen spirit roots / bloodlines /
//! golden cores / nascent souls onto themselves (at steep heart-demon and meridian
//! trauma cost), or nail a remnant soul into a corpse to raise an obedient [`CorpsePuppet`].
//!
//! Stolen qi carries provenance: observers bonded with or sharing a faction with the
//! donor who pierce the bearer's aura veil (or spot a walking puppet) turn hostile and
//! remember the outrage permanently.

use crate::components::*;
use crate::content::{ContentRegistry, PhysiqueKind};
use crate::dungeon::RealmGuardian;
use crate::grid::GridPos;
use crate::nemesis::{NemesisBoard, NemesisMark, NemesisStatus};
use crate::rng::SimRng;
use crate::save::ReplayCommand;
use crate::sect::ColonistAi;
use crate::sim::Simulation;
use crate::skills::{SkillId, skill_level};
use crate::social::{Bond, Memory, SocialGraph, add_reputation, note_names};
use crate::systems::{GameTime, TICKS_PER_DAY, capitalize, label, push_log, push_log_seen};
use crate::world_sim::{ChronicleEntry, WorldState};
use bevy_ecs::prelude::*;
use std::cmp::Reverse;
use std::collections::BTreeSet;

const NEMESIS_HISTORY_LIMIT: usize = 16;

fn creature_realm_order(world: &World, entity: Entity) -> u32 {
    let reg = world.resource::<ContentRegistry>();
    world
        .get::<Cultivation>(entity)
        .and_then(|c| reg.realms.get(&c.realm))
        .map_or(0, |r| r.order)
}

/// Compute the percent chance (5..=75) of tearing a meridian when grafting a Spirit Root.
pub fn graft_meridian_risk_pct(world: &World, actor: Entity) -> u32 {
    let butchery = skill_level(world, actor, SkillId::OrganButchery) as i32;
    let body_stage = world.get::<ThreePaths>(actor).map_or(0, |p| p.body_stage as i32);
    (55 - butchery * 4 - body_stage * 5).clamp(5, 75) as u32
}

/// A nearby NPC bonded with or sharing a faction with a grafted organ's or thrall's donor.
#[derive(Debug, Clone)]
pub struct StolenQiWatcher {
    pub sid: u64,
    pub name: String,
    pub faction: String,
    pub dist: i32,
    pub donor_name: String,
    pub obs_sense: i32,
    pub pierces_veil: bool,
    pub via_puppet: bool,
    pub already_knows: bool,
}

/// Snapshot of an actor's stolen-qi aura concealment and nearby donor-kin observers.
#[derive(Debug, Clone)]
pub struct AuraVeilSnapshot {
    pub organ_butchery_lv: u16,
    pub breath_stealth_lv: u16,
    pub bearer_sense: i32,
    pub conceal_threshold: i32,
    pub meridian_risk_pct: u32,
    pub unbound_hybrid_warning: bool,
    pub watchers: Vec<StolenQiWatcher>,
}

/// Compute an actor's aura concealment telemetry and list nearby watchers who share donor provenance.
pub fn aura_veil_snapshot(world: &World, actor: Entity) -> AuraVeilSnapshot {
    let organ_butchery_lv = skill_level(world, actor, SkillId::OrganButchery);
    let breath_stealth_lv = skill_level(world, actor, SkillId::BreathStealth);
    let bearer_sense = aura_sense_score(world, actor);
    let conceal_threshold = bearer_sense + (breath_stealth_lv as i32) * 3;
    let meridian_risk_pct = graft_meridian_risk_pct(world, actor);
    let unbound_hybrid_warning = world.get::<DirectPlayerControl>(actor).is_some()
        && world
            .get_resource::<crate::ascension_paths::AscensionPathsState>()
            .is_some_and(|ap| ap.tixiu.unbound_flesh_tier >= 1);

    let mut watchers = Vec::new();
    let (Some(actor_sid), Some(apos)) = (
        world.get::<StableId>(actor).copied(),
        world.get::<GridPos>(actor).copied(),
    ) else {
        return AuraVeilSnapshot {
            organ_butchery_lv,
            breath_stealth_lv,
            bearer_sense,
            conceal_threshold,
            meridian_risk_pct,
            unbound_hybrid_warning,
            watchers,
        };
    };

    let mut sources: Vec<(u64, String, String, bool)> = Vec::new();
    if let Some(g) = world.get::<GraftedOrgans>(actor) {
        for rec in &g.records {
            sources.push((
                rec.donor_id,
                rec.donor_name.clone(),
                rec.donor_faction.clone(),
                false,
            ));
        }
    }
    for er in world.iter_entities() {
        if er.contains::<Dead>() {
            continue;
        }
        if let (Some(puppet), Some(comp)) = (er.get::<CorpsePuppet>(), er.get::<Companion>())
            && comp.leader == actor_sid.0
        {
            sources.push((
                puppet.donor_id,
                puppet.donor_name.clone(),
                puppet.donor_faction.clone(),
                true,
            ));
        }
    }

    if !sources.is_empty() {
        let graph = world.resource::<SocialGraph>();
        let mut seen: BTreeSet<(u64, String)> = BTreeSet::new();
        for er in world.iter_entities() {
            let obs = er.id();
            if obs == actor
                || er.contains::<Dead>()
                || er.contains::<CorpsePuppet>()
                || er.contains::<DirectPlayerControl>()
                || !er.contains::<Viewshed>()
            {
                continue;
            }
            let (Some(obs_id), Some(gp)) = (er.get::<StableId>().copied(), er.get::<GridPos>().copied()) else {
                continue;
            };
            let dist = apos.chebyshev(gp);
            if dist > 12 {
                continue;
            }
            let obs_faction = er.get::<Faction>().map(|f| f.0.clone());
            let obs_name = label(world, obs).0;
            let obs_sense = aura_sense_score(world, obs);

            for (donor_id, donor_name, donor_faction, via_puppet) in &sources {
                if !seen.insert((obs_id.0, donor_name.clone())) {
                    continue;
                }
                let positive_bond = obs_id.0 == *donor_id
                    || graph.get(obs_id, StableId(*donor_id)).is_some_and(|r| {
                        r.bonds
                            .iter()
                            .any(|b| !matches!(b, Bond::Enemy | Bond::Nemesis | Bond::Rival))
                    });
                let same_faction = !donor_faction.is_empty()
                    && donor_faction != "beasts"
                    && obs_faction.as_deref() == Some(donor_faction.as_str());
                if !positive_bond && !same_faction {
                    continue;
                }
                let pierces_veil = *via_puppet || (obs_sense + 6 >= conceal_threshold);
                let already_knows = graph
                    .get(obs_id, actor_sid)
                    .is_some_and(|r| r.memories.iter().any(|m| m.reason.contains(donor_name)));
                watchers.push(StolenQiWatcher {
                    sid: obs_id.0,
                    name: obs_name.clone(),
                    faction: obs_faction.clone().unwrap_or_default(),
                    dist,
                    donor_name: donor_name.clone(),
                    obs_sense,
                    pierces_veil,
                    via_puppet: *via_puppet,
                    already_knows,
                });
            }
        }
        watchers.sort_by_key(|w| (w.dist, w.sid));
    }

    AuraVeilSnapshot {
        organ_butchery_lv,
        breath_stealth_lv,
        bearer_sense,
        conceal_threshold,
        meridian_risk_pct,
        unbound_hybrid_warning,
        watchers,
    }
}

fn aura_sense_score(world: &World, entity: Entity) -> i32 {
    let realm_order = creature_realm_order(world, entity) as i32;
    let stage = world.get::<Cultivation>(entity).map_or(0, |c| c.stage as i32);
    let soul = world.get::<ThreePaths>(entity).map_or(0, |p| p.soul_stage as i32);
    let vig = skill_level(world, entity, SkillId::DivineVigilance) as i32;
    realm_order * 3 + stage + soul * 2 + vig
}

fn current_day(world: &World) -> u32 {
    (world.resource::<GameTime>().ticks / TICKS_PER_DAY) as u32 + 1
}

/// Determine whether `victim` should leave a persistent harvestable [`Corpse`] on death.
pub fn should_leave_corpse(world: &World, victim: Entity) -> Option<Corpse> {
    if world.get_entity(victim).is_err()
        || world.get::<CorpsePuppet>(victim).is_some()
        || world.get::<ConstructPuppet>(victim).is_some()
    {
        return None;
    }
    if world.get::<CreatureKind>(victim).is_some_and(|k| {
        matches!(
            k.0.as_str(),
            "lantern_moth"
                | "bronze_spider"
                | "bronze_puppet"
                | "jade_automaton_puppet"
                | "star_golem_puppet"
                | "heart_demon_shadow"
                | "tribulation_lightning_spirit"
        )
    }) {
        return None;
    }
    if let Some(mark) = world.get::<NemesisMark>(victim)
        && world
            .get_resource::<NemesisBoard>()
            .and_then(|b| b.get(mark.0))
            .is_some_and(|r| matches!(r.status, NemesisStatus::Missing { .. }))
    {
        return None;
    }

    let qualifies = world.get::<ProperName>(victim).is_some()
        || world.get::<Persona>(victim).is_some()
        || world.get::<SpiritRoot>(victim).is_some()
        || world.get::<RealmGuardian>(victim).is_some()
        || (world.get::<Faction>(victim).is_some_and(|f| f.0 == "beasts")
            && world.get::<Health>(victim).is_some_and(|h| h.max >= 14));
    if !qualifies {
        return None;
    }

    let days: u32 = if creature_realm_order(world, victim) >= 3 { 5 } else { 2 };
    Some(Corpse { decay_ticks: days * TICKS_PER_DAY as u32, harvested: 0 })
}

/// List organs still available for extraction from a preserved [`Corpse`] or living [`CagedCaptive`].
pub fn extractable_organs(world: &World, target: Entity) -> Vec<OrganKind> {
    if world.get_entity(target).is_err() {
        return Vec::new();
    }
    let harvested = if let Some(corpse) = world.get::<Corpse>(target) {
        corpse.harvested
    } else if world.get::<Dead>(target).is_none() && world.get::<CagedCaptive>(target).is_some() {
        0
    } else {
        return Vec::new();
    };

    let realm_order = creature_realm_order(world, target);
    let mut out = Vec::new();

    if (harvested & OrganKind::SpiritRoot.mask()) == 0
        && world.get::<SpiritRoot>(target).is_some_and(|r| r.0 != "no_root")
    {
        out.push(OrganKind::SpiritRoot);
    }

    let has_bloodline = world.get::<InnatePhysiques>(target).is_some_and(|p| !p.0.is_empty())
        || (world.get::<Faction>(target).is_some_and(|f| f.0 == "beasts")
            && (world.get::<Health>(target).is_some_and(|h| h.max >= 14) || realm_order >= 3));
    if (harvested & OrganKind::BloodlineEssence.mask()) == 0 && has_bloodline {
        out.push(OrganKind::BloodlineEssence);
    }

    let has_core = world
        .get::<Cultivation>(target)
        .is_some_and(|c| c.golden_core_grade.is_some() || realm_order >= 4);
    if (harvested & OrganKind::GoldenCore.mask()) == 0 && has_core {
        out.push(OrganKind::GoldenCore);
    }

    let has_soul = world.get::<Cultivation>(target).is_some() && realm_order >= 5;
    if (harvested & OrganKind::NascentSoul.mask()) == 0 && has_soul {
        out.push(OrganKind::NascentSoul);
    }

    out
}

/// Decay corpses over time and periodically run stolen-qi / corpse-puppet recognition checks.
pub fn tick_corpses_and_stolen_qi(world: &mut World) {
    let mut expired = Vec::new();
    {
        let mut q = world.query_filtered::<(Entity, &mut Corpse), Without<DirectPlayerControl>>();
        for (entity, mut corpse) in q.iter_mut(world) {
            corpse.decay_ticks = corpse.decay_ticks.saturating_sub(1);
            if corpse.decay_ticks == 0 {
                expired.push(entity);
            }
        }
    }
    for entity in expired {
        if let Ok(mut em) = world.get_entity_mut(entity) {
            em.remove::<Corpse>();
        }
    }

    if world.resource::<GameTime>().ticks.is_multiple_of(5) {
        detect_stolen_qi(world);
    }
}

struct StolenQiDetection {
    obs: Entity,
    obs_id: StableId,
    obs_name: String,
    bearer: Entity,
    bearer_id: StableId,
    bearer_name: String,
    bearer_is_player_side: bool,
    puppet_leader: Option<u64>,
    donor_name: String,
    donor_faction: String,
    is_puppet: bool,
}

fn push_nemesis_history(record: &mut crate::nemesis::NemesisRecord, day: u32, category: &str, text: String) {
    record.history.push(ChronicleEntry { day, category: category.to_string(), text });
    if record.history.len() > NEMESIS_HISTORY_LIMIT {
        let overflow = record.history.len() - NEMESIS_HISTORY_LIMIT;
        record.history.drain(0..overflow);
    }
}

fn record_stolen_qi_grudge(world: &mut World, observer: Entity, donor_name: &str) {
    let Some(mark) = world.get::<NemesisMark>(observer).copied() else { return };
    if !crate::nemesis::is_enabled(world) {
        return;
    }
    let day = current_day(world);
    let mut board = world.resource_mut::<NemesisBoard>();
    if let Some(rec) = board.get_mut(mark.0) {
        rec.grudge = (rec.grudge + 35).min(100);
        rec.knows_player = true;
        push_nemesis_history(rec, day, "Outrage", format!("Recognized {donor_name}'s stolen qi."));
    }
}

fn detect_stolen_qi(world: &mut World) {
    let player_ids: BTreeSet<u64> = {
        let mut q = world.query_filtered::<&StableId, With<DirectPlayerControl>>();
        q.iter(world).map(|s| s.0).collect()
    };

    let mut bearers: Vec<(Entity, StableId, GridPos, Vec<(u64, String, String, bool)>, Option<u64>, bool)> = {
        let mut q = world.query_filtered::<(
            Entity,
            &StableId,
            &GridPos,
            Option<&GraftedOrgans>,
            Option<&CorpsePuppet>,
            Option<&Companion>,
            Has<DirectPlayerControl>,
        ), Without<Dead>>();
        q.iter(world)
            .filter_map(|(e, sid, pos, grafted, puppet, comp, is_player)| {
                let mut sources = Vec::new();
                if let Some(g) = grafted {
                    for rec in &g.records {
                        sources.push((rec.donor_id, rec.donor_name.clone(), rec.donor_faction.clone(), false));
                    }
                }
                if let Some(p) = puppet {
                    sources.push((p.donor_id, p.donor_name.clone(), p.donor_faction.clone(), true));
                }
                if sources.is_empty() {
                    return None;
                }
                let puppet_leader = puppet.and_then(|_| comp.map(|c| c.leader));
                let player_side = is_player || comp.is_some_and(|c| player_ids.contains(&c.leader));
                Some((e, *sid, *pos, sources, puppet_leader, player_side))
            })
            .collect()
    };
    if bearers.is_empty() {
        return;
    }
    bearers.sort_by_key(|b| b.1);

    let mut observers: Vec<(Entity, StableId, Option<String>)> = {
        let mut q = world.query_filtered::<
            (Entity, &StableId, Option<&Faction>),
            (Without<Dead>, With<Viewshed>, Without<DirectPlayerControl>, Without<CorpsePuppet>),
        >();
        q.iter(world)
            .map(|(e, sid, fac)| (e, *sid, fac.map(|f| f.0.clone())))
            .collect()
    };
    observers.sort_by_key(|o| o.1);

    let mut detections = Vec::new();
    let mut queued: BTreeSet<(u64, u64, String)> = BTreeSet::new();

    for (obs, obs_id, obs_faction) in observers {
        let Some(viewshed) = world.get::<Viewshed>(obs) else { continue };
        let obs_sense = aura_sense_score(world, obs);
        let obs_name = label(world, obs).0;

        for (bearer, bearer_id, bearer_pos, sources, puppet_leader, bearer_is_player_side) in &bearers {
            if obs == *bearer || !viewshed.visible.contains(*bearer_pos) {
                continue;
            }
            let bearer_sense = aura_sense_score(world, *bearer);
            let bearer_stealth = skill_level(world, *bearer, SkillId::BreathStealth) as i32;
            let bearer_name = label(world, *bearer).0;
            let graph = world.resource::<SocialGraph>();

            for (donor_id, donor_name, donor_faction, is_puppet) in sources {
                if !queued.insert((obs_id.0, bearer_id.0, donor_name.clone())) {
                    continue;
                }
                let positive_bond = obs_id.0 == *donor_id
                    || graph
                        .get(obs_id, StableId(*donor_id))
                        .is_some_and(|r| r.bonds.iter().any(|b| !matches!(b, Bond::Enemy | Bond::Nemesis | Bond::Rival)));
                let same_faction = !donor_faction.is_empty()
                    && donor_faction != "beasts"
                    && obs_faction.as_deref() == Some(donor_faction.as_str());
                if !positive_bond && !same_faction {
                    continue;
                }
                let pierced = *is_puppet || (obs_sense + 6 >= bearer_sense + bearer_stealth * 3);
                if !pierced {
                    continue;
                }
                let already_known = graph
                    .get(obs_id, *bearer_id)
                    .is_some_and(|r| r.memories.iter().any(|m| m.reason.contains(donor_name)));
                if already_known {
                    continue;
                }
                detections.push(StolenQiDetection {
                    obs,
                    obs_id,
                    obs_name: obs_name.clone(),
                    bearer: *bearer,
                    bearer_id: *bearer_id,
                    bearer_name: bearer_name.clone(),
                    bearer_is_player_side: *bearer_is_player_side,
                    puppet_leader: *puppet_leader,
                    donor_name: donor_name.clone(),
                    donor_faction: donor_faction.clone(),
                    is_puppet: *is_puppet,
                });
            }
        }
    }

    for det in detections {
        note_names(world, &[det.obs, det.bearer]);
        let reason = if det.is_puppet {
            format!("defiled {}'s corpse into a puppet", det.donor_name)
        } else {
            format!("stole {}'s qi and organs", det.donor_name)
        };
        let tick = world.resource::<GameTime>().ticks;
        {
            let mut graph = world.resource_mut::<SocialGraph>();
            graph.remember(
                det.obs_id,
                det.bearer_id,
                Memory { tick, reason: reason.clone(), opinion: -85, fades: false },
            );
            graph.bond(det.obs_id, det.bearer_id, Bond::Nemesis);
            if let Some(leader_id) = det.puppet_leader
                && leader_id != det.bearer_id.0
            {
                graph.remember(
                    det.obs_id,
                    StableId(leader_id),
                    Memory { tick, reason, opinion: -85, fades: false },
                );
                graph.bond(det.obs_id, StableId(leader_id), Bond::Nemesis);
            }
        }
        if det.bearer_is_player_side && !det.donor_faction.is_empty() && det.donor_faction != "beasts" {
            add_reputation(world, &det.donor_faction, -35);
        }
        if world.get::<NeutralAi>(det.obs).is_some() {
            world.entity_mut(det.obs).remove::<NeutralAi>().insert(HostileAi);
        }
        record_stolen_qi_grudge(world, det.obs, &det.donor_name);
        let msg = if det.is_puppet {
            format!(
                "{} recoils in fury upon recognizing {}'s reanimated corpse!",
                capitalize(&det.obs_name),
                det.donor_name
            )
        } else {
            format!(
                "{}'s eyes flash cold, they sense {}'s stolen qi inside {}!",
                capitalize(&det.obs_name),
                det.donor_name,
                det.bearer_name
            )
        };
        push_log_seen(world, &[det.obs, det.bearer], msg);
    }
}

fn fallback_specimen(world: &World, item: Entity) -> OrganSpecimen {
    let item_id = world.get::<ItemKind>(item).map_or("", |k| k.0.as_str());
    let default_physique = world
        .resource::<ContentRegistry>()
        .physiques
        .keys()
        .next()
        .cloned()
        .unwrap_or_else(|| "iron_bone_body".to_string());
    let (kind, payload, grade) = match item_id {
        "bloodline_essence" => (OrganKind::BloodlineEssence, default_physique, 3),
        "harvested_golden_core" => (OrganKind::GoldenCore, "golden_core".to_string(), 5),
        "captive_nascent_soul" => (OrganKind::NascentSoul, "nascent_soul".to_string(), 5),
        _ => (OrganKind::SpiritRoot, "triple_root".to_string(), 3),
    };
    OrganSpecimen {
        kind,
        payload,
        grade,
        donor_id: 0,
        donor_name: "an unknown cultivator".to_string(),
        donor_faction: String::new(),
    }
}

/// Graft a harvested organ specimen onto `actor` when using a `grafts_organ` item.
pub fn apply_graft_organ(world: &mut World, actor: Entity, item: Entity) -> bool {
    if world.get_entity(actor).is_err() || world.get_entity(item).is_err() {
        return false;
    }
    let spec = world
        .get::<ItemInstance>(item)
        .and_then(|inst| inst.organ.clone())
        .unwrap_or_else(|| fallback_specimen(world, item));

    let (who, is_player) = label(world, actor);
    let mut notes: Vec<String> = Vec::new();
    let mut set_chimera: Option<String> = None;

    match spec.kind {
        OrganKind::SpiritRoot => {
            let replace_primary = {
                let reg = world.resource::<ContentRegistry>();
                match world.get::<SpiritRoot>(actor) {
                    None => true,
                    Some(root) => {
                        root.0 == "no_root"
                            || reg.spirit_roots.get(&root.0).is_some_and(|r| r.progress_percent == 0)
                    }
                }
            };
            let root_name = world
                .resource::<ContentRegistry>()
                .spirit_roots
                .get(&spec.payload)
                .map_or_else(|| spec.payload.clone(), |r| r.name.clone());
            let unbound_hybrid_backlash = world.get::<DirectPlayerControl>(actor).is_some()
                && world
                    .get_resource::<crate::ascension_paths::AscensionPathsState>()
                    .is_some_and(|ap| ap.tixiu.unbound_flesh_tier >= 1);
            if replace_primary {
                if let Some(mut sr) = world.get_mut::<SpiritRoot>(actor) {
                    sr.0 = spec.payload.clone();
                } else {
                    world.entity_mut(actor).insert(SpiritRoot(spec.payload.clone()));
                }
                notes.push(format!("primary spirit root replaced with {root_name}"));
            } else {
                set_chimera = Some(spec.payload.clone());
                notes.push(format!("grafted chimera {root_name}"));
            }
            if unbound_hybrid_backlash {
                {
                    let mut ap = world.resource_mut::<crate::ascension_paths::AscensionPathsState>();
                    ap.tixiu.hybrid_graft_scar = true;
                    ap.tixiu.max_blood_vitality = (ap.tixiu.max_blood_vitality * 80 / 100).max(20);
                    ap.tixiu.blood_vitality = ap.tixiu.blood_vitality.min(ap.tixiu.max_blood_vitality);
                }
                if let Some(mut h) = world.get_mut::<Health>(actor) {
                    let drop_hp = ((h.current as i64) * 40 / 100).max(1) as i32;
                    h.current = (h.current - drop_hp).max(1);
                }
                for _ in 0..3 {
                    let _ = crate::meridians::injure_random_meridian(world, actor);
                }
                if let Some(mut ps) = world.get_mut::<crate::persona_stats::PersonaStats>(actor) {
                    ps.sanity = ps.sanity.saturating_sub(35).max(5);
                }
                crate::cultivation::add_heart_demon(world, actor, 45, -30);
                notes.push("UNBOUND HYBRID BACKLASH: Titan marrow scarred (-50% Unbound bonuses, -20% Max Blood-Vitality, 3 meridians torn, -35 Sanity)".to_string());
                if let Some(mut q) = world.get_resource_mut::<crate::scene_popups::ScenePopupQueue>() {
                    q.push_toast(
                        "HYBRID BACKLASH! Unbound Flesh scarred (-50% bonus, -40% HP, 3 meridians torn, -35 Sanity, +45 Heart Demon).",
                        "danger",
                    );
                }
            } else {
                crate::cultivation::add_heart_demon(world, actor, 18, -20);
            }
            let risk = graft_meridian_risk_pct(world, actor);
            if world.resource_mut::<SimRng>().chance(risk)
                && let Some((part, cond)) = crate::meridians::injure_random_meridian(world, actor)
            {
                notes.push(format!("{part} {}", cond.label()));
            }
        }
        OrganKind::BloodlineEssence => {
            let added = match world.get_mut::<InnatePhysiques>(actor) {
                Some(mut phys) => {
                    if !phys.0.contains(&spec.payload) {
                        phys.0.push(spec.payload.clone());
                        true
                    } else {
                        false
                    }
                }
                None => {
                    world.entity_mut(actor).insert(InnatePhysiques(vec![spec.payload.clone()]));
                    true
                }
            };
            let phys_name = world
                .resource::<ContentRegistry>()
                .physiques
                .get(&spec.payload)
                .map_or_else(|| spec.payload.clone(), |p| p.name.clone());
            if added {
                notes.push(format!("awakened {phys_name}"));
            } else {
                notes.push(format!("reinforced {phys_name}"));
            }
            crate::cultivation::add_heart_demon(world, actor, 12, -15);
        }
        OrganKind::GoldenCore => {
            let spec_grade = spec.grade.clamp(1, 9);
            let was_shattered = crate::meridians::is_dantian_shattered(world, actor);
            if was_shattered {
                crate::meridians::restore_shattered_dantian(world, actor);
                if let Some(mut ps) = world.get_mut::<crate::persona_stats::PersonaStats>(actor) {
                    ps.sanity = ps.sanity.saturating_sub(15).max(5);
                }
                notes.push("the plundered Golden Core roots into your ruined lower dantian, re-forging a blood-stained sea of qi!".to_string());
                if is_player
                    && let Some(mut q) = world.get_resource_mut::<crate::scene_popups::ScenePopupQueue>()
                {
                    q.push_scene(crate::scene_popups::ScenePopupData {
                        kind: "dantian_restored".to_string(),
                        icon: "body".to_string(),
                        title: "Forbidden Dantian Transplanted".to_string(),
                        subtitle: format!("Plundered Core from {}", spec.donor_name),
                        flavor: "You jam a stolen Golden Core into your ruptured abdomen. It beats like a foreign heart, roaring with borrowed fury.".to_string(),
                        lines: vec![
                            "Lower Dantian: Re-forged (Blood-Stained)".to_string(),
                            format!("Core Grade Anchored: Grade {spec_grade}"),
                            "Backlash: +35 Heart Demon · -40 Karma · -15 Sanity".to_string(),
                            format!("Origin Grudge: {}'s kin will hunt this qi", spec.donor_name),
                        ],
                        badges: vec!["Dantian Reborn".to_string(), "Route 3: Stolen Core".to_string()],
                    });
                }
            }
            if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
                let next_grade = cult.golden_core_grade.map_or(spec_grade, |cur| cur.min(spec_grade));
                cult.golden_core_grade = Some(next_grade);
                cult.breakthrough_aid += 15;
                notes.push(format!("core grade {next_grade}, +35 progress, +15% breakthrough"));
            }
            crate::cultivation::add_progress(world, actor, 35);
            if was_shattered {
                crate::cultivation::add_heart_demon(world, actor, 35, -40);
            } else {
                crate::cultivation::add_heart_demon(world, actor, 20, -25);
            }
        }
        OrganKind::NascentSoul => {
            if world.get::<ThreePaths>(actor).is_none() {
                world.entity_mut(actor).insert(ThreePaths::default());
            }
            if let Some(mut paths) = world.get_mut::<ThreePaths>(actor) {
                paths.soul_stage = paths.soul_stage.saturating_add(1).min(5);
                notes.push(format!("soul stage {}, +40 progress", paths.soul_stage));
            }
            crate::cultivation::add_progress(world, actor, 40);
            crate::cultivation::add_heart_demon(world, actor, 25, -35);
        }
    }

    if world.get::<GraftedOrgans>(actor).is_none() {
        world.entity_mut(actor).insert(GraftedOrgans::default());
    }
    if let Some(mut grafted) = world.get_mut::<GraftedOrgans>(actor) {
        if let Some(chimera) = set_chimera {
            grafted.chimera_root = Some(chimera);
        }
        grafted.records.push(spec.clone());
    }

    crate::cultivation::recompute_stats(world, actor);
    crate::skills::practice(world, actor, SkillId::OrganButchery, 1);

    let verb = if is_player { "graft" } else { "grafts" };
    let detail = if notes.is_empty() { String::new() } else { format!(" ({})", notes.join(", ")) };
    push_log_seen(
        world,
        &[actor],
        format!("{} {verb} {}'s {}{detail}.", capitalize(&who), spec.donor_name, spec.kind.label()),
    );
    true
}

fn beast_bloodline_payload(reg: &ContentRegistry, seed_id: u64) -> String {
    let mut bloodlines: Vec<String> = reg
        .physiques
        .values()
        .filter(|p| p.kind == PhysiqueKind::Bloodline)
        .map(|p| p.id.clone())
        .collect();
    if bloodlines.is_empty() {
        bloodlines = reg.physiques.keys().cloned().collect();
    }
    if bloodlines.is_empty() {
        return "fallen_immortal_blood".to_string();
    }
    let idx = (crate::rng::splitmix64(seed_id ^ 0xB100_D11E) as usize) % bloodlines.len();
    bloodlines[idx].clone()
}

fn build_specimen(world: &World, target: Entity, target_sid: u64, donor_name: String, donor_faction: String, kind: OrganKind) -> OrganSpecimen {
    let reg = world.resource::<ContentRegistry>();
    let realm_order = creature_realm_order(world, target);
    let (payload, grade) = match kind {
        OrganKind::SpiritRoot => {
            let root_id = world
                .get::<SpiritRoot>(target)
                .map(|r| r.0.clone())
                .unwrap_or_else(|| "triple_root".to_string());
            let grade = reg
                .spirit_roots
                .get(&root_id)
                .map_or(3, |r| (r.progress_percent / 30).clamp(1, 9) as u8);
            (root_id, grade)
        }
        OrganKind::BloodlineEssence => {
            let phys_id = world
                .get::<InnatePhysiques>(target)
                .and_then(|p| p.0.first().cloned())
                .unwrap_or_else(|| beast_bloodline_payload(reg, target_sid));
            let grade = (realm_order as u8 + 2).clamp(1, 9);
            (phys_id, grade)
        }
        OrganKind::GoldenCore => {
            let grade = world
                .get::<Cultivation>(target)
                .and_then(|c| c.golden_core_grade)
                .unwrap_or(5)
                .clamp(1, 9);
            (format!("golden_core_grade_{grade}"), grade)
        }
        OrganKind::NascentSoul => {
            let realm = world
                .get::<Cultivation>(target)
                .map(|c| c.realm.clone())
                .unwrap_or_else(|| "nascent_soul".to_string());
            let grade = (realm_order as u8).clamp(5, 9);
            (realm, grade)
        }
    };
    OrganSpecimen { kind, payload, grade, donor_id: target_sid, donor_name, donor_faction }
}

fn mark_nemesis_slain_from_organ(world: &mut World, target: Entity, killer_name: &str, text: String) {
    let Some(mark) = world.get::<NemesisMark>(target).copied() else { return };
    if !crate::nemesis::is_enabled(world) {
        return;
    }
    let day = current_day(world);
    let mut board = world.resource_mut::<NemesisBoard>();
    if let Some(rec) = board.get_mut(mark.0)
        && !matches!(rec.status, NemesisStatus::Slain | NemesisStatus::Puppeted)
    {
        rec.status = NemesisStatus::Slain;
        push_nemesis_history(rec, day, "Death", format!("{text} ({killer_name})."));
    }
}

impl Simulation {
    /// Extract a biological organ/root/core/soul from an adjacent preserved corpse or living [`CagedCaptive`].
    pub fn harvest_organ(&mut self, target: Entity, kind: OrganKind) -> Result<String, String> {
        let player = self.player().ok_or_else(|| "No active cultivator.".to_string())?;
        let player_pos = self
            .world
            .get::<GridPos>(player)
            .copied()
            .ok_or_else(|| "No active cultivator position.".to_string())?;
        if self.world.get_entity(target).is_err() {
            return Err("There is nothing there to harvest.".to_string());
        }
        let target_pos = self
            .world
            .get::<GridPos>(target)
            .copied()
            .ok_or_else(|| "Target has no position.".to_string())?;
        if player_pos.chebyshev(target_pos) > 1 {
            return Err("Move beside the body first.".to_string());
        }

        let is_dead = self.world.get::<Dead>(target).is_some();
        let is_corpse = is_dead && self.world.get::<Corpse>(target).is_some();
        let is_captive = !is_dead && self.world.get::<CagedCaptive>(target).is_some();
        if !is_corpse && !is_captive {
            return Err("You can only harvest organs from a preserved corpse or a caged captive.".to_string());
        }
        if !extractable_organs(&self.world, target).contains(&kind) {
            return Err(format!("No unharvested {} remains on that target.", kind.label()));
        }
        if self.active_duel_active() {
            crate::duels::breach_honor_duel(self.world_mut(), "vivisecting organs on the dueling ground");
        }

        let target_sid = self.world.get::<StableId>(target).map_or(0, |s| s.0);
        let donor_name = self
            .world
            .get::<DisplayName>(target)
            .map_or_else(|| "an unknown cultivator".to_string(), |n| n.0.clone());
        let donor_faction = self.world.get::<Faction>(target).map_or_else(String::new, |f| f.0.clone());
        let pname = self
            .world
            .get::<DisplayName>(player)
            .map_or_else(|| "the wanderer".to_string(), |n| n.0.clone());
        let spec = build_specimen(&self.world, target, target_sid, donor_name.clone(), donor_faction.clone(), kind);

        let fatal_live_rip = is_captive && matches!(kind, OrganKind::GoldenCore | OrganKind::NascentSoul);

        if is_corpse {
            if let Some(mut corpse) = self.world.get_mut::<Corpse>(target) {
                corpse.harvested |= kind.mask();
            }
            mark_nemesis_slain_from_organ(self.world_mut(), target, &pname, "Corpse harvested".to_string());
        } else {
            match kind {
                OrganKind::SpiritRoot => {
                    if let Some(mut sr) = self.world.get_mut::<SpiritRoot>(target) {
                        sr.0 = "no_root".to_string();
                    }
                }
                OrganKind::BloodlineEssence => {
                    if let Some(mut phys) = self.world.get_mut::<InnatePhysiques>(target)
                        && !phys.0.is_empty()
                    {
                        phys.0.remove(0);
                    }
                }
                OrganKind::GoldenCore => {
                    if let Some(mut cult) = self.world.get_mut::<Cultivation>(target) {
                        cult.golden_core_grade = None;
                    }
                }
                OrganKind::NascentSoul => {}
            }

            if fatal_live_rip {
                if let Some(mut hp) = self.world.get_mut::<Health>(target) {
                    hp.current = 0;
                }
                {
                    let mut em = self.world.entity_mut(target);
                    em.insert((Dead, Intent(None), AutoTravel(None)));
                    em.remove::<BlocksMovement>();
                    em.remove::<CagedCaptive>();
                }
                mark_nemesis_slain_from_organ(self.world_mut(), target, &pname, "Vivisected alive".to_string());
                if let Some(mut corpse) = should_leave_corpse(&self.world, target) {
                    corpse.harvested |= kind.mask();
                    self.world.entity_mut(target).insert(corpse);
                }
                crate::social::propagate_harm(self.world_mut(), player, target, true);
            } else {
                if let Some(mut hp) = self.world.get_mut::<Health>(target) {
                    let dmg = (hp.max / 3).max(4);
                    hp.current = (hp.current - dmg).max(1);
                }
                let _ = crate::meridians::injure_random_meridian(self.world_mut(), target);
                crate::cultivation::recompute_stats(self.world_mut(), target);
                let reason = format!("ripped out my {}", kind.label());
                crate::social::remember(self.world_mut(), target, player, &reason, -90, false);
                crate::social::propagate_harm(self.world_mut(), player, target, false);
            }
        }

        let item = crate::items::spawn_standard_item(self.world_mut(), kind.item_id())
            .ok_or_else(|| format!("Unknown organ item '{}'.", kind.item_id()))?;
        if let Some(mut inst) = self.world.get_mut::<ItemInstance>(item) {
            inst.organ = Some(spec);
        }

        let item_weight = self
            .world
            .resource::<ContentRegistry>()
            .items
            .get(kind.item_id())
            .map_or(0.0, |d| d.weight);
        let can_carry = self.world.get::<Inventory>(player).is_some()
            && crate::items::carried_weight(&self.world, player) + item_weight
                <= crate::items::effective_capacity(&self.world, player);
        if can_carry {
            if let Some(mut inv) = self.world.get_mut::<Inventory>(player) {
                inv.items.push(item);
            }
        } else if let Ok(mut em) = self.world.get_entity_mut(item) {
            em.insert(player_pos);
        }

        let is_beast = donor_faction == "beasts";
        let (raw_demon, karma_delta) = if is_captive {
            (10, -12)
        } else if is_beast {
            (0, 0)
        } else {
            (5, -10)
        };
        if raw_demon > 0 || karma_delta != 0 {
            crate::cultivation::add_heart_demon(self.world_mut(), player, raw_demon, karma_delta);
        }
        crate::skills::practice(self.world_mut(), player, SkillId::OrganButchery, 1);
        self.world_mut().resource_mut::<crate::world_sim::WorldState>().mark_wilderness_dirty();
        crate::persona_stats::adjust_hygiene(self.world_mut(), player, -22);
        if !is_beast {
            crate::persona_stats::adjust_sanity(self.world_mut(), player, -4, "carving warm organs");
        }

        let drop_note = if can_carry { "" } else { " (pack full, dropped at your feet)" };
        let msg = if fatal_live_rip {
            format!(
                "You tear {donor_name}'s {} straight from their living dantian, they expire on the spot!{drop_note}",
                kind.label()
            )
        } else if is_captive {
            format!(
                "You carve {donor_name}'s {} from their shackled flesh while they shriek!{drop_note}",
                kind.label()
            )
        } else {
            format!("You harvest {donor_name}'s {} from the corpse.{drop_note}", kind.label())
        };

        self.push_replay(ReplayCommand::HarvestOrgan { target: target_sid, kind });
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_FORBIDDEN_ORGAN);
        push_log(self.world_mut(), msg.clone());
        self.refresh_vision();

        if self
            .world
            .get::<Energy>(player)
            .is_some_and(|e| e.current >= ACTION_COST)
        {
            if let Some(mut e) = self.world.get_mut::<Energy>(player) {
                e.current = e.current.saturating_sub(ACTION_COST);
            }
            self.advance_until_input();
        }
        Ok(msg)
    }

    /// Nail a remnant soul back into an adjacent [`Corpse`] using a `corpse_refining_talisman`,
    /// raising it as an obedient [`CorpsePuppet`] companion.
    pub fn refine_corpse_puppet(&mut self, corpse_entity: Entity) -> Result<String, String> {
        let player = self.player().ok_or_else(|| "No active cultivator.".to_string())?;
        let pid = self
            .world
            .get::<StableId>(player)
            .map(|s| s.0)
            .ok_or_else(|| "Player has no StableId.".to_string())?;
        let player_pos = self
            .world
            .get::<GridPos>(player)
            .copied()
            .ok_or_else(|| "Player has no position.".to_string())?;
        let player_faction = self
            .world
            .get::<Faction>(player)
            .map_or_else(|| "jianghu".to_string(), |f| f.0.clone());

        if self.world.get_entity(corpse_entity).is_err() {
            return Err("There is no corpse there.".to_string());
        }
        if self.world.get::<Dead>(corpse_entity).is_none() || self.world.get::<Corpse>(corpse_entity).is_none() {
            return Err("Only a preserved corpse can be refined into a Corpse Puppet.".to_string());
        }
        let corpse_pos = self
            .world
            .get::<GridPos>(corpse_entity)
            .copied()
            .ok_or_else(|| "The corpse has no position.".to_string())?;
        if player_pos.chebyshev(corpse_pos) > 1 {
            return Err("Stand beside the corpse to refine it.".to_string());
        }

        let talisman = self
            .world
            .get::<Inventory>(player)
            .and_then(|inv| {
                inv.items.iter().copied().find(|&item| {
                    self.world
                        .get::<ItemKind>(item)
                        .is_some_and(|k| k.0 == "corpse_refining_talisman")
                })
            })
            .ok_or_else(|| "You need a corpse-refining puppet talisman in your pack.".to_string())?;

        if let Some(mut inv) = self.world.get_mut::<Inventory>(player) {
            inv.items.retain(|e| *e != talisman);
        }
        if self.world.get_entity(talisman).is_ok() {
            self.world.despawn(talisman);
        }

        let corpse_sid = self.world.get::<StableId>(corpse_entity).map_or(0, |s| s.0);
        let donor_name = self
            .world
            .get::<DisplayName>(corpse_entity)
            .map_or_else(|| "the fallen".to_string(), |n| n.0.clone());
        let donor_faction = self
            .world
            .get::<Faction>(corpse_entity)
            .map_or_else(String::new, |f| f.0.clone());
        let mark = self.world.get::<NemesisMark>(corpse_entity).map(|m| m.0);
        let pname = self
            .world
            .get::<DisplayName>(player)
            .map_or_else(|| "the wanderer".to_string(), |n| n.0.clone());

        let spawn_spot = {
            let mut blockers = self.world.query_filtered::<(Entity, &GridPos), (With<BlocksMovement>, Without<Dead>)>();
            let occupied = blockers.iter(&self.world).any(|(e, p)| e != corpse_entity && *p == corpse_pos);
            if occupied {
                self.nearest_free_cell_except(corpse_pos, &[]).unwrap_or(corpse_pos)
            } else {
                corpse_pos
            }
        };

        {
            let mut em = self.world.entity_mut(corpse_entity);
            em.remove::<(
                Dead,
                Corpse,
                HostileAi,
                NeutralAi,
                Persona,
                PersonalityTraits,
                RomancePref,
                ColonistAi,
                Home,
                Meditating,
                crate::explore::AutoExplore,
            )>();
            em.insert((
                Companion { leader: pid },
                CorpsePuppet {
                    donor_id: corpse_sid,
                    donor_name: donor_name.clone(),
                    donor_faction: donor_faction.clone(),
                },
                Faction(player_faction),
                BlocksMovement,
                Intent(None),
                AutoTravel(None),
                spawn_spot,
            ));
            if let Some(mut hp) = em.get_mut::<Health>() {
                hp.current = hp.max.max(1);
            }
            if let Some(mut qi) = em.get_mut::<Qi>() {
                qi.current = qi.max;
            }
            if let Some(mut energy) = em.get_mut::<Energy>() {
                energy.current = 0;
            }
        }

        crate::cultivation::add_heart_demon(self.world_mut(), player, 18, -25);
        crate::skills::practice(self.world_mut(), player, SkillId::OrganButchery, 2);

        if !donor_faction.is_empty() && donor_faction != "beasts" {
            add_reputation(self.world_mut(), &donor_faction, -50);
        }

        let mut blood_brother_note = String::new();
        if let Some(nid) = mark
            && crate::nemesis::is_enabled(&self.world)
        {
            let day = current_day(&self.world);
            let mut chronicle_title = None;
            {
                let mut board = self.world_mut().resource_mut::<NemesisBoard>();
                let target_faction;
                let title;
                if let Some(rec) = board.get_mut(nid) {
                    rec.status = NemesisStatus::Puppeted;
                    push_nemesis_history(
                        rec,
                        day,
                        "Puppeted",
                        format!("Corpse refined into a puppet by {pname}."),
                    );
                    target_faction = rec.faction.clone();
                    title = rec.title();
                    chronicle_title = Some(title.clone());
                } else {
                    target_faction = String::new();
                    title = donor_name.clone();
                }

                if !target_faction.is_empty() {
                    let mut kin_ids: Vec<(Reverse<u8>, Reverse<u8>, u64)> = board
                        .records
                        .iter()
                        .filter(|r| r.id != nid && r.is_active() && r.faction == target_faction)
                        .map(|r| (Reverse(r.rank), Reverse(r.level), r.id))
                        .collect();
                    kin_ids.sort();
                    let avenger_id = kin_ids.first().map(|(_, _, id)| *id);
                    for (_, _, kin_id) in kin_ids {
                        if let Some(kin) = board.get_mut(kin_id) {
                            kin.grudge = (kin.grudge + 35).min(100);
                            kin.knows_player = true;
                            if Some(kin_id) == avenger_id {
                                push_nemesis_history(
                                    kin,
                                    day,
                                    "Vengeance",
                                    format!("Swore blood vengeance for {title}'s defiled corpse."),
                                );
                            }
                        }
                    }
                    if let Some(avenger) = avenger_id {
                        if board.pending_ambush.is_none() {
                            board.pending_ambush = Some(avenger);
                        }
                        if let Some(av) = board.get(avenger) {
                            blood_brother_note = format!(" {} swears blood vengeance!", av.title());
                        }
                    }
                }
            }
            if let Some(title) = chronicle_title
                && let Some(mut ws) = self.world.get_resource_mut::<WorldState>()
            {
                ws.push_chronicle(day, "Nemesis", format!("{pname} defiled {title}'s corpse into a walking puppet!"));
            }
        }

        let msg = format!(
            "You slap a cinnabar funeral seal onto {donor_name}'s brow, the corpse lurches upright as your Corpse Puppet!{blood_brother_note}"
        );
        self.push_replay(ReplayCommand::RefineCorpsePuppet { target: corpse_sid });
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_FORBIDDEN_ORGAN);
        push_log(self.world_mut(), msg.clone());
        self.refresh_vision();
        Ok(msg)
    }

    /// StableId wrapper around [`Self::harvest_organ`].
    pub fn harvest_organ_by_sid(&mut self, target_sid: u64, kind: OrganKind) -> Result<String, String> {
        let target = self
            .entity_by_id(StableId(target_sid))
            .ok_or_else(|| "Target body or captive not found.".to_string())?;
        self.harvest_organ(target, kind)
    }

    /// StableId wrapper around [`Self::refine_corpse_puppet`].
    pub fn refine_corpse_puppet_by_sid(&mut self, corpse_sid: u64) -> Result<String, String> {
        let corpse = self
            .entity_by_id(StableId(corpse_sid))
            .ok_or_else(|| "Corpse not found.".to_string())?;
        self.refine_corpse_puppet(corpse)
    }

    /// Graft a carried `grafts_organ` item directly onto the active cultivator in a replay-safe way.
    pub fn graft_carried_organ(&mut self, item: Entity) -> Result<String, String> {
        let player = self.player().ok_or_else(|| "No active cultivator.".to_string())?;
        let carried = self
            .world
            .get::<Inventory>(player)
            .is_some_and(|inv| inv.items.contains(&item));
        if !carried {
            return Err("That organ specimen is not in your pack.".to_string());
        }
        if crate::storage_stacking::item_locked(&self.world, item) {
            return Err("Unlock this organ specimen before grafting it.".to_string());
        }
        let is_graftable = self
            .world
            .get::<ItemKind>(item)
            .and_then(|k| self.world.resource::<ContentRegistry>().items.get(&k.0))
            .is_some_and(|d| d.grafts_organ);
        if !is_graftable {
            return Err("That item is not a graftable organ specimen.".to_string());
        }
        let item_sid = self.world.get::<StableId>(item).map_or(0, |s| s.0);
        let spec = self
            .world
            .get::<ItemInstance>(item)
            .and_then(|i| i.organ.clone())
            .unwrap_or_else(|| fallback_specimen(&self.world, item));
        if !apply_graft_organ(self.world_mut(), player, item) {
            return Err("Failed to graft organ specimen.".to_string());
        }
        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
            inv.items.retain(|&e| e != item);
        }
        if self.world.get_entity(item).is_ok() {
            self.world_mut().despawn(item);
        }
        self.push_replay(ReplayCommand::GraftOrgan { item: item_sid });
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_FORBIDDEN_ORGAN);
        self.refresh_vision();
        if self
            .world
            .get::<Energy>(player)
            .is_some_and(|e| e.current >= ACTION_COST)
        {
            if let Some(mut e) = self.world.get_mut::<Energy>(player) {
                e.current = e.current.saturating_sub(ACTION_COST);
            }
            self.advance_until_input();
        }
        Ok(format!(
            "Grafted {}'s {} into your meridians.",
            spec.donor_name,
            spec.kind.label()
        ))
    }

    /// StableId wrapper around [`Self::graft_carried_organ`].
    pub fn graft_carried_organ_by_sid(&mut self, item_sid: u64) -> Result<String, String> {
        let item = self
            .entity_by_id(StableId(item_sid))
            .ok_or_else(|| "Carried organ specimen not found.".to_string())?;
        self.graft_carried_organ(item)
    }
}
