//! Body Possession (Duoshe) & "Grandpa-in-a-Ring" remnant souls.
//!
//! Antique rings (`ancient_soul_ring`) house latent Nascent Soul mentors who offer guidance, secret
//! skills, and emergency 1-HP bailouts at rising Soul-Sea erosion risk. At Nascent Soul+ (`order >= 5`),
//! the player can step out into a Puppet or weakened NPC body and later return to their dormant original vessel.

use crate::components::*;
use crate::grid::GridPos;
use crate::rng::{SimRng, WorldSeed, streams};
use crate::skills::{LearnedSkills, SkillId, SkillRef, SkillRegistry, awaken_or_boost, skill_level};
use crate::systems::{capitalize, label, push_log, push_log_seen};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

/// Tracks the player's dormant original body during voluntary Duoshe possession.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PossessionState {
    pub original_vessel_sid: Option<u64>,
    pub original_site_id: Option<u16>,
    pub borrowed_from_was_puppet: bool,
    pub borrowed_from_was_hostile: bool,
}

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
    #[serde(default)]
    pub trust: u8,
    #[serde(default)]
    pub revealed_nature: bool,
    #[serde(default)]
    pub breakthrough_aid_used: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RingSoulAction {
    SeekGuidance,
    LearnSecretSkill,
    BorrowPower,
    CalmErosion,
    NourishMentor,
    MentorBreakthroughAid,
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
            trust: 15,
            revealed_nature: false,
            breakthrough_aid_used: false,
        });
    }
    if let Some(mut dn) = world.get_mut::<DisplayName>(item) {
        dn.0 = format!("soul-housing ring ({mentor_name})");
    }
}

/// Collect all soul-housing rings held by `actor`: equipped slots first, then loose pack,
/// then 1-level nested storage containers (pouches/spatial rings), deduplicated by entity.
pub fn find_all_ring_souls(world: &World, actor: Entity) -> Vec<(Entity, bool, RingSoulData)> {
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    if let Some(body) = world.get::<Body>(actor) {
        for item in body.equipped() {
            if seen.insert(item)
                && let Some(rs) = world.get::<ItemInstance>(item).and_then(|i| i.ring_soul.as_ref())
            {
                out.push((item, true, rs.clone()));
            }
        }
    }
    if let Some(inv) = world.get::<Inventory>(actor) {
        for &item in &inv.items {
            if seen.insert(item)
                && let Some(rs) = world.get::<ItemInstance>(item).and_then(|i| i.ring_soul.as_ref())
            {
                out.push((item, false, rs.clone()));
            }
        }
        for &bag in &inv.items {
            if let Some(binv) = world.get::<Inventory>(bag) {
                for &inner in &binv.items {
                    if seen.insert(inner)
                        && let Some(rs) = world.get::<ItemInstance>(inner).and_then(|i| i.ring_soul.as_ref())
                    {
                        out.push((inner, false, rs.clone()));
                    }
                }
            }
        }
    }
    out
}

fn find_ring_in_inventory(world: &World, actor: Entity) -> Option<(Entity, RingSoulData)> {
    find_all_ring_souls(world, actor)
        .into_iter()
        .find(|(_, _, rs)| !rs.exorcised)
        .map(|(e, _, rs)| (e, rs))
}

/// Percent chance for `host` to win a 100%-erosion Soul-Sea Duoshe takeover duel against a ring soul.
pub fn ring_takeover_win_chance(world: &World, host: Entity) -> u32 {
    if crate::ascension_paths::tixiu_incinerates_poison_and_possession(world, host) {
        return 100;
    }
    let soul_stage = world.get::<ThreePaths>(host).map_or(0, |p| p.soul_stage as i32);
    let heart_calm = skill_level(world, host, SkillId::HeartCalm) as i32;
    let host_will = soul_stage * 18 + heart_calm * 8 + 30;
    (host_will - 20).clamp(20, 95) as u32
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
    let seed = world.resource::<WorldSeed>().0 ^ world.resource::<crate::systems::GameTime>().ticks;
    let mut rng = SimRng::derive(seed, streams::SKILLS);
    let win_chance = ring_takeover_win_chance(world, host);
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
            trust: 0,
            revealed_nature: true,
            breakthrough_aid_used: false,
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
                "At 100% erosion, {} lunges for your Soul Sea, your will crushes and refines the remnant soul (+45 soul exp)!",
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
        let splurge_note = if data.malicious {
            let taken = world.get_mut::<Wallet>(host).map_or(0, |mut w| {
                let fee = w.copper / 4;
                w.copper = w.copper.saturating_sub(fee);
                fee
            });
            if taken > 0 {
                format!(" While blacked out, the malicious soul splurges {taken} copper cash!")
            } else {
                String::new()
            }
        } else {
            String::new()
        };
        push_log(
            world,
            format!(
                "{} nearly seizes your Soul Sea in a Duoshe duel. Your meridians twist under +25 Heart Demon.{splurge_note}",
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
    let old_sid = world.get::<StableId>(old_body).map_or(0, |s| s.0);
    let is_puppet = world.get::<CorpsePuppet>(new_vessel).is_some();
    let is_hostile = world.get::<HostileAi>(new_vessel).is_some();
    let (vname, _) = label(world, new_vessel);
    let cur_site = world
        .get_resource::<crate::world_sim::WorldState>()
        .map(|ws| ws.current_site);
    let already_possessing = world
        .get_resource::<PossessionState>()
        .is_some_and(|ps| ps.original_vessel_sid.is_some());

    {
        let mut ob = world.entity_mut(old_body);
        ob.remove::<DirectPlayerControl>();
        if voluntary && !already_possessing && old_sid != 0 {
            ob.remove::<HostileAi>()
                .remove::<NeutralAi>()
                .remove::<AutoTravel>()
                .remove::<Intent>()
                .remove::<Meditating>()
                .insert(OriginalVessel { soul_owner_sid: old_sid });
        }
    }
    if voluntary && !already_possessing && old_sid != 0 {
        if world.get_resource::<PossessionState>().is_none() {
            world.insert_resource(PossessionState::default());
        }
        let mut ps = world.resource_mut::<PossessionState>();
        ps.original_vessel_sid = Some(old_sid);
        ps.original_site_id = cur_site;
        ps.borrowed_from_was_puppet = is_puppet;
        ps.borrowed_from_was_hostile = is_hostile;
    } else if !voluntary {
        if world.get_resource::<PossessionState>().is_none() {
            world.insert_resource(PossessionState::default());
        }
        let mut ps = world.resource_mut::<PossessionState>();
        ps.original_vessel_sid = None;
        ps.original_site_id = None;
        ps.borrowed_from_was_puppet = false;
        ps.borrowed_from_was_hostile = false;
    }

    let mut target = world.entity_mut(new_vessel);
    target
        .insert(DirectPlayerControl)
        .remove::<HostileAi>()
        .remove::<NeutralAi>()
        .remove::<Companion>()
        .remove::<crate::sect::ColonistAi>()
        .remove::<OriginalVessel>();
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
    let return_note = if voluntary {
        " Your original body sleeps in trance. Use Return to Original Body to come back."
    } else {
        " Your old body is gone for good."
    };
    format!(
        "Your Nascent Soul slips into {vname} (+20 heart demon{}).{return_note}",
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
        self.ring_soul_action_inner(ring, act, true)
    }

    pub(crate) fn ring_soul_action_inner(
        &mut self,
        ring: Entity,
        act: RingSoulAction,
        record: bool,
    ) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let found = find_all_ring_souls(self.world(), player)
            .into_iter()
            .find(|(e, _, _)| *e == ring);
        let Some((_, _, mut data)) = found else {
            return Err("Wear or hold the antique soul-housing ring in your inventory first.".to_string());
        };
        if data.exorcised {
            return Err("The ring's remnant soul has already been refined into silence.".to_string());
        }

        let ring_sid = self.world().get::<StableId>(ring).map_or(0, |s| s.0);
        let mname = data.mentor_name.clone();
        let dao = data.dao.clone();
        let secret_id = data.secret_skill_id;
        let msg = match act {
            RingSoulAction::SeekGuidance => {
                let ero_add = if !data.malicious && data.trust >= 60 { 8 } else { 12 };
                let dao_gain = 20 + if data.trust >= 60 { 10 } else { 0 };
                data.erosion = data.erosion.saturating_add(ero_add).min(100);
                data.trust = data.trust.saturating_add(5).min(100);
                if let Some(mut dm) = self.world_mut().get_mut::<DaoMastery>(player) {
                    *dm.daos.entry(dao.clone()).or_insert(0) += dao_gain;
                }
                crate::cultivation::gain_soul_exp(self.world_mut(), player, 18);
                format!("{mname} whispers secrets of the [{dao}] Dao (+{dao_gain} Dao, +18 soul exp; erosion {}%, trust {}%).", data.erosion, data.trust)
            }
            RingSoulAction::LearnSecretSkill => {
                if data.taught_secret {
                    return Err(format!("{mname} has already transmitted their ring-sealed style."));
                }
                data.taught_secret = true;
                data.erosion = data.erosion.saturating_add(22).min(100);
                data.trust = data.trust.saturating_add(10).min(100);
                awaken_or_boost(self.world_mut(), player, SkillRef::Unique(secret_id), 1);
                format!("{mname} impresses their lost style directly into your mind (erosion {}%, trust {}%)!", data.erosion, data.trust)
            }
            RingSoulAction::BorrowPower => {
                let ero_add = if !data.malicious && data.trust >= 60 { 18 } else { 25 };
                data.erosion = data.erosion.saturating_add(ero_add).min(100);
                let qi_gain = self.world_mut().get_mut::<Qi>(player).map_or(0, |mut qi| {
                    let g = 12.max(qi.max / 3);
                    qi.current = (qi.current + g).min(qi.max);
                    g
                });
                let hp_gain = self.world_mut().get_mut::<Health>(player).map_or(0, |mut hp| {
                    let g = 14.max(hp.max / 3);
                    hp.current = (hp.current + g).min(hp.max);
                    g
                });
                format!("Ancient qi floods out of the ring (+{qi_gain} Qi, +{hp_gain} HP; erosion {}%)!", data.erosion)
            }
            RingSoulAction::CalmErosion => {
                let hd = self.world().get::<Cultivation>(player).map_or(0, |c| c.heart_demon);
                if data.erosion == 0 && hd < 10 {
                    return Err("The ring soul and your Soul Sea are already tranquil.".to_string());
                }
                let (inc_pack, inc_chest) = crate::crafts::count_craft_material(self.world(), player, "soul_cleansing_incense");
                let cost_note = if inc_pack + inc_chest >= 1 {
                    crate::crafts::consume_craft_materials(self.world_mut(), player, "soul_cleansing_incense", 1);
                    "1 soul-cleansing incense".to_string()
                } else {
                    let (st_pack, st_chest) = crate::crafts::count_craft_material(self.world(), player, "spirit_stone");
                    if st_pack + st_chest < 1 {
                        return Err("Need 1 soul-cleansing incense or 1 Spirit Stone to calm ring erosion.".to_string());
                    }
                    crate::crafts::consume_craft_materials(self.world_mut(), player, "spirit_stone", 1);
                    if let Some(mut qi) = self.world_mut().get_mut::<Qi>(player) {
                        qi.current = qi.current.saturating_sub(10);
                    }
                    "1 Spirit Stone".to_string()
                };
                data.erosion = data.erosion.saturating_sub(30);
                data.revealed_nature = true;
                if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                    c.heart_demon = c.heart_demon.saturating_sub(6);
                }
                crate::skills::practice(self.world_mut(), player, SkillId::HeartCalm, 3);
                let nature = if data.malicious { "predatory" } else { "benevolent" };
                format!("Cool smoke stills {mname} ({cost_note}; erosion {}%, -6 Heart Demon; nature: {nature}).", data.erosion)
            }
            RingSoulAction::NourishMentor => {
                let (st_pack, st_chest) = crate::crafts::count_craft_material(self.world(), player, "spirit_stone");
                if st_pack + st_chest < 1 {
                    return Err("Need 1 Spirit Stone to nourish the slumbering mentor soul.".to_string());
                }
                crate::crafts::consume_craft_materials(self.world_mut(), player, "spirit_stone", 1);
                data.trust = data.trust.saturating_add(25).min(100);
                let ero_drop = if data.malicious { 5 } else { 10 };
                data.erosion = data.erosion.saturating_sub(ero_drop);
                if data.trust >= 40 {
                    data.revealed_nature = true;
                }
                crate::cultivation::gain_soul_exp(self.world_mut(), player, 12);
                crate::skills::practice(self.world_mut(), player, SkillId::HeartCalm, 2);
                format!("You feed 1 Spirit Stone into the band; {mname}'s phantom steadies (+25 trust -> {}%, erosion {}%, +12 soul exp).", data.trust, data.erosion)
            }
            RingSoulAction::MentorBreakthroughAid => {
                if data.trust < 60 {
                    return Err(format!("Build trust with {mname} to at least 60% first (currently {}%).", data.trust));
                }
                if data.breakthrough_aid_used {
                    return Err(format!("{mname} has already lent their breakthrough protection once."));
                }
                data.breakthrough_aid_used = true;
                data.erosion = data.erosion.saturating_add(15).min(100);
                if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                    c.breakthrough_aid = c.breakthrough_aid.saturating_add(12);
                }
                if let Some(mut dm) = self.world_mut().get_mut::<DaoMastery>(player) {
                    *dm.daos.entry(dao.clone()).or_insert(0) += 15;
                }
                crate::skills::practice(self.world_mut(), player, SkillId::QiControl, 3);
                format!("{mname} weaves ancient Dao seals around your bottleneck (+12% breakthrough aid, +15 [{dao}] Dao; erosion {}%)!", data.erosion)
            }
            RingSoulAction::Exorcise => {
                data.exorcised = true;
                data.erosion = 0;
                crate::cultivation::gain_soul_exp(self.world_mut(), player, 25);
                if let Some(mut dm) = self.world_mut().get_mut::<DaoMastery>(player) {
                    *dm.daos.entry(dao.clone()).or_insert(0) += 15;
                }
                if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                    c.heart_demon = c.heart_demon.saturating_sub(10);
                }
                format!("You purge {mname} from the antique ring with clean spirit fire (+25 soul exp, +15 [{dao}] Dao, -10 Heart Demon)!")
            }
        };

        if !data.exorcised && (data.erosion >= 50 || data.trust >= 40) {
            data.revealed_nature = true;
        }
        let trigger_contest = !data.exorcised && data.erosion >= 100;
        if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(ring) {
            inst.ring_soul = Some(data);
        }
        push_log(self.world_mut(), msg.clone());
        if trigger_contest {
            resolve_ring_takeover_contest(self.world_mut(), player, ring);
        }
        if record {
            self.push_replay(crate::save::ReplayCommand::RingSoulAction { ring: ring_sid, act });
        }
        Ok(msg)
    }

    pub fn has_original_vessel(&self) -> bool {
        self.world()
            .get_resource::<PossessionState>()
            .and_then(|ps| ps.original_vessel_sid)
            .is_some()
    }

    pub fn possession_state(&self) -> PossessionState {
        self.world()
            .get_resource::<PossessionState>()
            .cloned()
            .unwrap_or_default()
    }

    pub fn return_to_original_body(&mut self) -> Result<String, String> {
        let Some((orig_sid, orig_site, was_puppet)) = self
            .world()
            .get_resource::<PossessionState>()
            .and_then(|ps| {
                ps.original_vessel_sid
                    .map(|sid| (sid, ps.original_site_id, ps.borrowed_from_was_puppet))
            })
        else {
            return Err("You are already in your original body.".to_string());
        };

        let find_orig = |world: &World| -> Option<Entity> {
            world
                .iter_entities()
                .find(|er| {
                    er.get::<StableId>().is_some_and(|s| s.0 == orig_sid)
                        || er.get::<OriginalVessel>().is_some_and(|ov| ov.soul_owner_sid == orig_sid)
                })
                .map(|er| er.id())
        };

        let mut orig_opt = find_orig(self.world());
        if orig_opt.is_none()
            && let Some(site_id) = orig_site
        {
            let cur_site = self.world().get_resource::<crate::world_sim::WorldState>().map(|ws| ws.current_site);
            let in_mortal = self.immortal_state().current_world == "mortal_jianghu";
            if in_mortal && cur_site != Some(site_id) {
                let _ = self.travel_to_site_with(site_id, false, false);
                orig_opt = find_orig(self.world());
            }
        }

        let Some(orig_body) = orig_opt else {
            if let Some(mut ps) = self.world_mut().get_resource_mut::<PossessionState>() {
                *ps = PossessionState::default();
            }
            return Err("Your original body can no longer be reached. That thread is gone.".to_string());
        };
        if self.world().get::<Dead>(orig_body).is_some() {
            if let Some(mut ps) = self.world_mut().get_resource_mut::<PossessionState>() {
                *ps = PossessionState::default();
            }
            return Err("Your original body has died. You are bound to this vessel now.".to_string());
        }

        let cur_body = self.player().ok_or("No active vessel.")?;
        if cur_body == orig_body {
            if let Some(mut ps) = self.world_mut().get_resource_mut::<PossessionState>() {
                *ps = PossessionState::default();
            }
            self.world_mut().entity_mut(orig_body).remove::<OriginalVessel>();
            return Ok("You are already inside your original body.".to_string());
        }

        let cur_pos = self.world().get::<GridPos>(cur_body).copied();
        let orig_pos = self.world().get::<GridPos>(orig_body).copied();
        let distant = match (cur_pos, orig_pos) {
            (Some(a), Some(b)) => a.chebyshev(b) > 3,
            _ => false,
        };
        if distant {
            let has_qi = self
                .world()
                .get::<Qi>(cur_body)
                .is_none_or(|q| q.current >= 10);
            if !has_qi {
                return Err("Recalling your soul from afar takes 10 Qi.".to_string());
            }
            if let Some(mut qi) = self.world_mut().get_mut::<Qi>(cur_body) {
                qi.current = qi.current.saturating_sub(10);
            }
            if let Some(mut orig_qi) = self.world_mut().get_mut::<Qi>(orig_body) {
                orig_qi.current = orig_qi.current.saturating_sub(10);
            }
        }

        let world = self.world_mut();
        let cult = world.get::<Cultivation>(cur_body).cloned();
        let skills = world.get::<LearnedSkills>(cur_body).cloned();
        let dao = world.get::<DaoMastery>(cur_body).cloned();
        let techs = world.get::<Techniques>(cur_body).cloned();
        let wallet = world.get::<Wallet>(cur_body).copied().unwrap_or_default();

        {
            let mut cb = world.entity_mut(cur_body);
            cb.remove::<DirectPlayerControl>();
            cb.remove::<AutoTravel>();
            cb.remove::<Meditating>();
            if !was_puppet && cb.get::<CorpsePuppet>().is_none() {
                cb.insert(NeutralAi);
                if let Some(p) = cur_pos {
                    cb.insert(Home(p));
                }
            }
            if let Some(mut cw) = cb.get_mut::<Wallet>() {
                *cw = Wallet::default();
            }
        }
        {
            let mut ob = world.entity_mut(orig_body);
            ob.insert(DirectPlayerControl)
                .remove::<OriginalVessel>()
                .remove::<HostileAi>()
                .remove::<NeutralAi>();
            if let Some(c) = cult {
                ob.insert(c);
            }
            if let Some(s) = skills {
                ob.insert(s);
            }
            if let Some(d) = dao {
                ob.insert(d);
            }
            if let Some(t) = techs {
                ob.insert(t);
            }
            if let Some(mut ow) = ob.get_mut::<Wallet>() {
                *ow = wallet;
            } else {
                ob.insert(wallet);
            }
        }
        if let Some(mut ps) = world.get_resource_mut::<PossessionState>() {
            *ps = PossessionState::default();
        }
        crate::cultivation::recompute_stats(world, orig_body);
        world.resource_mut::<crate::systems::PlayerVision>().has_player = true;
        crate::systems::invalidate_all_viewsheds(world);
        self.refresh_vision();
        self.push_replay(crate::save::ReplayCommand::ReturnOriginalBody);
        let msg = if distant {
            "Your Nascent Soul pulls back along the silver thread into your original body (-10 Qi).".to_string()
        } else {
            "You exhale and settle back into your original body.".to_string()
        };
        push_log_seen(self.world_mut(), &[orig_body], msg.clone());
        Ok(msg)
    }

    pub fn possess_body(&mut self, target: Entity) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        if self.world().get::<OriginalVessel>(target).is_some() {
            return self.return_to_original_body();
        }
        if target == player || self.world().get::<Dead>(target).is_some() {
            return Err("Pick a living creature or Corpse Puppet as your vessel.".to_string());
        }
        if self.world().get::<crate::dungeon::RealmGuardian>(target).is_some() {
            return Err("A Realm Guardian's body rejects Duoshe possession.".to_string());
        }
        let reg = self.content();
        let nascent_ord = reg.realms.get("nascent_soul").map_or(4, |r| r.order);
        let cur_ord = self
            .world()
            .get::<Cultivation>(player)
            .and_then(|c| reg.realms.get(&c.realm))
            .map_or(0, |r| r.order);
        if cur_ord < nascent_ord {
            return Err("Voluntary Duoshe soul-hopping requires Nascent Soul or higher.".to_string());
        }
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let tpos = self.world().get::<GridPos>(target).copied().ok_or("Vessel missing.")?;
        if ppos.chebyshev(tpos) > 3 {
            return Err("Move within 3 tiles of the intended vessel.".to_string());
        }
        let ok_vessel = self.world().get::<CorpsePuppet>(target).is_some()
            || self.world().get::<Health>(target).is_some_and(|h| h.current * 100 <= h.max * 40);
        if !ok_vessel {
            return Err("Weaken a living target below 40% HP (or use a loyal Corpse Puppet) before Duoshe.".to_string());
        }

        let target_sid = self.world().get::<StableId>(target).map_or(0, |s| s.0);
        let msg = transfer_consciousness(self.world_mut(), player, target, true);
        self.push_replay(crate::save::ReplayCommand::PossessBody { target: target_sid });
        push_log_seen(self.world_mut(), &[target], capitalize(&msg));
        Ok(msg)
    }
}
