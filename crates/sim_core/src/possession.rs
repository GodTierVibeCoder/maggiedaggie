//! Body Possession (*Duoshe*) & "Grandpa-in-a-Ring" remnant souls.
//!
//! Antique rings (`ancient_soul_ring`) house latent Nascent Soul mentors who offer guidance, secret
//! skills, and emergency 1-HP bailouts at rising Soul-Sea erosion risk. At Nascent Soul+ (`order >= 5`),
//! the player can also abandon a dying or spent vessel to seize an eligible Puppet or weakened NPC body.

use crate::components::*;
use crate::grid::GridPos;
use crate::rng::{SimRng, WorldSeed, streams};
use crate::skills::{LearnedSkills, SkillId, SkillRef, SkillRegistry, awaken_or_boost, skill_level};
use crate::systems::{capitalize, label, push_log, push_log_seen};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RingSoulData {
    pub mentor_name: String,
    pub dao: String,
    pub secret_skill_id: u32,
    #[serde(default)]
    pub taught_secret: bool,
    pub erosion: u8,
    pub malicious: bool,
    #[serde(default)]
    pub exorcised: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub historical_note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RingSoulAction {
    SeekGuidance,
    LearnSecretSkill,
    BorrowPower,
    Exorcise,
}

/// Populate deterministic remnant soul data when `ancient_soul_ring` is spawned.
pub fn init_ring_soul_on_spawn(world: &mut World, item: Entity) {
    crate::skills::ensure_skill_registry(world);
    let sid = world.get::<StableId>(item).map_or(1, |s| s.0);
    let seed = world.resource::<WorldSeed>().0;
    let mut rng = SimRng::derive(seed ^ sid.wrapping_mul(0xD1B5_4A32_D192_ED03), streams::SKILLS);

    let historical_match = world.get_resource::<crate::world_sim::WorldState>().and_then(|ws| {
        let candidates: Vec<_> = ws
            .history
            .figures
            .iter()
            .filter_map(|f| match &f.fate {
                crate::world_history::FigureFate::RemnantRingSoul { relic_name, grudge_against } => {
                    Some((f.name.clone(), f.dao.clone(), format!("{relic_name}; felled by {grudge_against}")))
                }
                _ => None,
            })
            .collect();
        (!candidates.is_empty()).then(|| candidates[(sid as usize) % candidates.len()].clone())
    });

    let (mentor_name, dao, historical_note) = if let Some((hname, hdao, hnote)) = historical_match {
        (hname, hdao, Some(hnote))
    } else {
        let surnames = ["Gu", "Mo", "Shen", "Yao", "Bai", "Han", "Xue", "Ouyang"];
        let titles = ["Old Demon", "Sword Patriarch", "Sovereign Remnant", "Blind Alchemist", "Gilded Ancestor"];
        let mentor_name = format!(
            "{} {}",
            surnames[rng.below(surnames.len() as u32) as usize],
            titles[rng.below(titles.len() as u32) as usize]
        );
        let daos = ["sword", "flame", "soul", "seal", "blood", "void"];
        let dao = daos[rng.below(daos.len() as u32) as usize].to_string();
        (mentor_name, dao, None)
    };
    let malicious = rng.chance(55);
    let secret_skill_id = world
        .resource_mut::<SkillRegistry>()
        .insert_generated(seed ^ sid ^ 0x5011_0001, mentor_name.clone(), Some(&dao));

    if let Some(mut inst) = world.get_mut::<ItemInstance>(item) {
        inst.ring_soul = Some(RingSoulData {
            mentor_name: mentor_name.clone(),
            dao,
            secret_skill_id,
            taught_secret: false,
            erosion: 10,
            malicious,
            exorcised: false,
            historical_note,
        });
    }
    if let Some(mut dn) = world.get_mut::<DisplayName>(item) {
        dn.0 = format!("soul-housing ring ({mentor_name})");
    }
}

fn find_ring_in_inventory(world: &World, actor: Entity) -> Option<(Entity, RingSoulData)> {
    let inv = world.get::<Inventory>(actor)?;
    for &item in &inv.items {
        if let Some(rs) = world.get::<ItemInstance>(item).and_then(|i| i.ring_soul.as_ref())
            && !rs.exorcised
        {
            return Some((item, rs.clone()));
        }
    }
    None
}

/// Emergency 1-HP Grandpa-in-a-Ring bailout when `target` takes a lethal blow while carrying an intact ring.
pub fn try_ring_bailout(world: &mut World, target: Entity) -> bool {
    if world.get::<DirectPlayerControl>(target).is_none() {
        return false;
    }
    let Some((ring_e, mut data)) = find_ring_in_inventory(world, target) else {
        return false;
    };
    if data.erosion >= 95 {
        return false;
    }
    data.erosion = data.erosion.saturating_add(30).min(100);
    let mname = data.mentor_name.clone();
    let erosion = data.erosion;
    if let Some(mut inst) = world.get_mut::<ItemInstance>(ring_e) {
        inst.ring_soul = Some(data);
    }
    if let Some(mut hp) = world.get_mut::<Health>(target) {
        hp.current = 1.max(hp.max / 6);
    }
    push_log(
        world,
        format!("\"{mname}\" erupts from your antique ring, parrying death for you! (Soul erosion -> {erosion}%!)"),
    );
    if erosion >= 100 {
        resolve_ring_takeover_contest(world, target, ring_e);
    }
    true
}

fn resolve_ring_takeover_contest(world: &mut World, host: Entity, ring_e: Entity) {
    let soul_stage = world.get::<ThreePaths>(host).map_or(0, |p| p.soul_stage as i32);
    let heart_calm = skill_level(world, host, SkillId::HeartCalm) as i32;
    let host_will = soul_stage * 18 + heart_calm * 8 + 30;
    let seed = world.resource::<WorldSeed>().0 ^ world.resource::<crate::systems::GameTime>().ticks;
    let mut rng = SimRng::derive(seed, streams::SKILLS);
    let win_chance = (host_will - 20).clamp(20, 95) as u32;
    let data = world
        .get::<ItemInstance>(ring_e)
        .and_then(|i| i.ring_soul.clone())
        .unwrap_or(RingSoulData {
            mentor_name: "Remnant Soul".to_string(),
            dao: "soul".to_string(),
            secret_skill_id: 1,
            taught_secret: true,
            erosion: 100,
            malicious: true,
            exorcised: false,
            historical_note: None,
        });

    if crate::ascension_paths::tixiu_incinerates_poison_and_possession(world, host)
        || rng.chance(win_chance)
    {
        if let Some(mut inst) = world.get_mut::<ItemInstance>(ring_e)
            && let Some(ref mut rs) = inst.ring_soul
        {
            rs.exorcised = true;
            rs.erosion = 0;
        }
        crate::cultivation::gain_soul_exp(world, host, 45);
        push_log(
            world,
            format!(
                "At 100% erosion, {} lunges for your Soul Sea — your will crushes and refines the remnant soul (+45 soul exp)!",
                data.mentor_name
            ),
        );
    } else {
        if let Some(mut inst) = world.get_mut::<ItemInstance>(ring_e)
            && let Some(ref mut rs) = inst.ring_soul
        {
            rs.erosion = 60;
        }
        crate::cultivation::add_heart_demon(world, host, 25, -15);
        crate::mishaps::apply_mishap_from_strain(world, host);
        push_log(
            world,
            format!(
                "{} nearly seizes your Soul Sea in a *Duoshe* duel! Your meridians twist under +25 Heart Demon!",
                data.mentor_name
            ),
        );
    }
}

fn transfer_consciousness(world: &mut World, old_body: Entity, new_vessel: Entity, voluntary: bool) -> String {
    let old_cult = world.get::<Cultivation>(old_body).cloned();
    let old_skills = world.get::<LearnedSkills>(old_body).cloned();
    let old_dao = world.get::<DaoMastery>(old_body).cloned();
    let old_techs = world.get::<Techniques>(old_body).cloned();
    let old_wallet = world.get::<Wallet>(old_body).copied().unwrap_or_default();
    let is_puppet = world.get::<CorpsePuppet>(new_vessel).is_some();
    let is_hostile = world.get::<HostileAi>(new_vessel).is_some();
    let (vname, _) = label(world, new_vessel);

    world.entity_mut(old_body).remove::<DirectPlayerControl>();
    let mut target = world.entity_mut(new_vessel);
    target
        .insert(DirectPlayerControl)
        .remove::<HostileAi>()
        .remove::<NeutralAi>()
        .remove::<Companion>()
        .remove::<crate::sect::ColonistAi>();
    if let Some(mut c) = old_cult {
        c.heart_demon = c.heart_demon.saturating_add(20);
        if !is_puppet && !is_hostile {
            c.karma -= 25;
        }
        target.insert(c);
    }
    if let Some(s) = old_skills {
        target.insert(s);
    }
    if let Some(d) = old_dao {
        target.insert(d);
    }
    if let Some(t) = old_techs {
        target.insert(t);
    }
    if let Some(mut nw) = target.get_mut::<Wallet>() {
        nw.copper = nw.copper.saturating_add(old_wallet.copper);
        nw.low_stones = nw.low_stones.saturating_add(old_wallet.low_stones);
        nw.mid_stones = nw.mid_stones.saturating_add(old_wallet.mid_stones);
        nw.high_stones = nw.high_stones.saturating_add(old_wallet.high_stones);
        nw.immortal_jade = nw.immortal_jade.saturating_add(old_wallet.immortal_jade);
    } else {
        target.insert(old_wallet);
    }
    if let Some(mut hp) = world.get_mut::<Health>(new_vessel) {
        hp.current = hp.current.max(hp.max / 2).min(hp.max);
    }
    crate::cultivation::recompute_stats(world, new_vessel);
    if !voluntary {
        // Kill the discarded physical husk cleanly without failing the run.
        world.entity_mut(old_body).insert(Dead).remove::<BlocksMovement>();
    }
    world.resource_mut::<crate::systems::PlayerVision>().has_player = true;
    format!(
        "A miniature Nascent Soul streaks out and seizes [{vname}] via *Duoshe* possession (+20 heart demon{})!",
        if !is_puppet && !is_hostile { ", -25 karma" } else { "" }
    )
}

/// On physical death of a Nascent Soul+ (`order >= 4`) player, auto-possess a nearby CorpsePuppet or weakened vessel.
pub fn try_player_duoshe_on_death(world: &mut World, dead_player: Entity) -> bool {
    if world.get::<DirectPlayerControl>(dead_player).is_none() {
        return false;
    }
    let reg = world.resource::<crate::content::ContentRegistry>().clone();
    let nascent_ord = reg.realms.get("nascent_soul").map_or(4, |r| r.order);
    let cur_ord = world
        .get::<Cultivation>(dead_player)
        .and_then(|c| reg.realms.get(&c.realm))
        .map_or(0, |r| r.order);
    if cur_ord < nascent_ord {
        return false;
    }
    let Some(ppos) = world.get::<GridPos>(dead_player).copied() else { return false };
    let pid = world.get::<StableId>(dead_player).map_or(0, |s| s.0);

    let candidate: Option<Entity> = {
        let mut q = world.query_filtered::<(Entity, &GridPos, &Health, &StableId), Without<Dead>>();
        let mut list: Vec<(u8, u64, Entity)> = q
            .iter(world)
            .filter(|(e, pos, hp, _)| {
                *e != dead_player
                    && pos.chebyshev(ppos) <= 4
                    && world.get::<crate::dungeon::RealmGuardian>(*e).is_none()
                    && (world.get::<CorpsePuppet>(*e).is_some()
                        || world.get::<Companion>(*e).is_some_and(|c| c.leader == pid)
                        || hp.current * 100 <= hp.max * 40)
            })
            .map(|(e, _, _, sid)| {
                let prio = if world.get::<CorpsePuppet>(e).is_some() { 0 } else { 1 };
                (prio, sid.0, e)
            })
            .collect();
        list.sort_by_key(|(prio, sid, _)| (*prio, *sid));
        list.first().map(|(_, _, e)| *e)
    };
    let Some(vessel) = candidate else { return false };
    let msg = transfer_consciousness(world, dead_player, vessel, false);
    push_log_seen(world, &[vessel], msg);
    true
}

impl crate::sim::Simulation {
    pub fn ring_soul_action(&mut self, ring: Entity, act: RingSoulAction) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let has_ring = self.world().get::<Inventory>(player).is_some_and(|inv| inv.items.contains(&ring));
        if !has_ring {
            return Err("Hold the antique soul-housing ring in your inventory first.".to_string());
        }
        let mut data = self
            .world()
            .get::<ItemInstance>(ring)
            .and_then(|i| i.ring_soul.clone())
            .ok_or("This ring holds no remnant soul.")?;
        if data.exorcised {
            return Err("The ring's remnant soul has already been refined into silence.".to_string());
        }

        let ring_sid = self.world().get::<StableId>(ring).map_or(0, |s| s.0);
        let mname = data.mentor_name.clone();
        let dao = data.dao.clone();
        let secret_id = data.secret_skill_id;
        let msg = match act {
            RingSoulAction::SeekGuidance => {
                data.erosion = data.erosion.saturating_add(12).min(100);
                if let Some(mut dm) = self.world_mut().get_mut::<DaoMastery>(player) {
                    *dm.daos.entry(dao.clone()).or_insert(0) += 20;
                }
                crate::cultivation::gain_soul_exp(self.world_mut(), player, 18);
                format!("{mname} whispers secrets of the [{dao}] Dao (+20 Dao, +18 soul exp; erosion {}%).", data.erosion)
            }
            RingSoulAction::LearnSecretSkill => {
                if data.taught_secret {
                    return Err(format!("{mname} has already transmitted their ring-sealed style."));
                }
                data.taught_secret = true;
                data.erosion = data.erosion.saturating_add(22).min(100);
                awaken_or_boost(self.world_mut(), player, SkillRef::Unique(secret_id), 1);
                format!("{mname} impresses their lost style directly into your mind (erosion {}%)!", data.erosion)
            }
            RingSoulAction::BorrowPower => {
                data.erosion = data.erosion.saturating_add(25).min(100);
                if let Some(mut qi) = self.world_mut().get_mut::<Qi>(player) {
                    qi.current = (qi.current + 12).min(qi.max);
                }
                if let Some(mut hp) = self.world_mut().get_mut::<Health>(player) {
                    hp.current = (hp.current + 14).min(hp.max);
                }
                format!("Ancient qi floods out of the ring (+12 Qi, +14 HP; erosion {}%)!", data.erosion)
            }
            RingSoulAction::Exorcise => {
                data.exorcised = true;
                data.erosion = 0;
                crate::cultivation::gain_soul_exp(self.world_mut(), player, 25);
                format!("You purge {mname} from the antique ring with clean spirit fire (+25 soul exp)!")
            }
        };

        let trigger_contest = !data.exorcised && data.erosion >= 100;
        if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(ring) {
            inst.ring_soul = Some(data);
        }
        push_log(self.world_mut(), msg.clone());
        if trigger_contest {
            resolve_ring_takeover_contest(self.world_mut(), player, ring);
        }
        self.push_replay(crate::save::ReplayCommand::RingSoulAction { ring: ring_sid, act });
        Ok(msg)
    }

    pub fn possess_body(&mut self, target: Entity) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        if target == player || self.world().get::<Dead>(target).is_some() {
            return Err("Pick a living creature or Corpse Puppet as your vessel.".to_string());
        }
        if self.world().get::<crate::dungeon::RealmGuardian>(target).is_some() {
            return Err("A Realm Guardian's fate-anchored body resists *Duoshe* possession!".to_string());
        }
        let reg = self.content();
        let nascent_ord = reg.realms.get("nascent_soul").map_or(4, |r| r.order);
        let cur_ord = self
            .world()
            .get::<Cultivation>(player)
            .and_then(|c| reg.realms.get(&c.realm))
            .map_or(0, |r| r.order);
        if cur_ord < nascent_ord {
            return Err("Voluntary *Duoshe* soul-hopping requires Nascent Soul or higher!".to_string());
        }
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let tpos = self.world().get::<GridPos>(target).copied().ok_or("Vessel missing.")?;
        if ppos.chebyshev(tpos) > 3 {
            return Err("Move within 3 tiles of the intended vessel.".to_string());
        }
        let ok_vessel = self.world().get::<CorpsePuppet>(target).is_some()
            || self.world().get::<Health>(target).is_some_and(|h| h.current * 100 <= h.max * 40);
        if !ok_vessel {
            return Err("Weaken a living target below 40% HP (or use a loyal Corpse Puppet) before *Duoshe*!".to_string());
        }

        let target_sid = self.world().get::<StableId>(target).map_or(0, |s| s.0);
        let msg = transfer_consciousness(self.world_mut(), player, target, true);
        self.push_replay(crate::save::ReplayCommand::PossessBody { target: target_sid });
        push_log_seen(self.world_mut(), &[target], capitalize(&msg));
        Ok(msg)
    }
}
