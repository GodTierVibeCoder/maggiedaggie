//! Phase 7.5: Reverend Insanity inspired Gu worm ecosystem.
//!
//! Nurture, Use, and Refine living Gu worms inside a real `hundred_venom_gu_jar`:
//! - Distinct Rank 1 to 5 Gu species with passive/active effects and real item diets.
//! - Aperture capacity scales with Cultivation Realm; one Gu may be bound as your Vital Gu.
//! - Failed high-rank fusions kill the secondary Gu; Vital Gu survive injured & dormant.
//! - Daily auto-eat tick feeds hosted Gu from unlocked inventory items first, turning dormant
//!   (or cannibalizing weaker Gu at Rank 3+) only if matching food runs out.
//! - Rank 5 Spring Autumn Cicada acts as a once-per-recovery lethal-blow fate reversal.

use crate::components::{
    Cultivation, Dead, DisplayName, Health, Inventory, ItemKind, Qi, StableId,
};
use crate::grid::{Direction, GridPos, TileMap};
use crate::natal_alchemy::NatalAlchemyState;
use crate::sim::Simulation;
use crate::skills::{SkillId, skill_level};
use crate::systems::push_log;
use bevy_ecs::prelude::{Entity, World};
use serde::{Deserialize, Serialize};

pub const GU_HUNGER_DAYS: u8 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuSpecies {
    LiquorWorm,
    MoonlightGu,
    BlackBoarGu,
    JadeSkinGu,
    StealthScalesGu,
    ChainsawCentipedeGu,
    BloodSkullGu,
    SpringAutumnCicada,
}

impl GuSpecies {
    pub const fn label(self) -> &'static str {
        match self {
            Self::LiquorWorm => "Liquor Worm",
            Self::MoonlightGu => "Moonlight Gu",
            Self::BlackBoarGu => "Black Boar Gu",
            Self::JadeSkinGu => "Jade Skin Gu",
            Self::StealthScalesGu => "Stealth Scales Gu",
            Self::ChainsawCentipedeGu => "Golden Chainsaw Centipede",
            Self::BloodSkullGu => "Blood Skull Gu",
            Self::SpringAutumnCicada => "Spring Autumn Cicada",
        }
    }

    pub const fn role_note(self) -> &'static str {
        match self {
            Self::LiquorWorm => "+15% meditation gain per rank",
            Self::MoonlightGu => "Active crescent blade (range 5, 3 Qi)",
            Self::BlackBoarGu => "+3 melee damage per rank",
            Self::JadeSkinGu => "+2 armor per rank",
            Self::StealthScalesGu => "-10 crime suspicion per rank",
            Self::ChainsawCentipedeGu => "+4 armor piercing dmg per rank",
            Self::BloodSkullGu => "+4 Max Qi per rank, blood refinement",
            Self::SpringAutumnCicada => "Reverses 1 lethal blow (Rank 5, -10 Fortune)",
        }
    }

    pub const fn diet(self) -> &'static [&'static str] {
        match self {
            Self::LiquorWorm => &["aged_spirit_wine", "wild_spirit_moss", "lingzhi"],
            Self::MoonlightGu => &["frost_lotus", "lingzhi"],
            Self::BlackBoarGu => &["beast_core", "meat_bun", "spirit_carp"],
            Self::JadeSkinGu => &["polished_jade_slab", "cut_stone_block"],
            Self::StealthScalesGu => &["wild_spirit_moss", "silk_face_veil"],
            Self::ChainsawCentipedeGu => &["spirit_iron_ore", "heavenfall_star_iron"],
            Self::BloodSkullGu => &["bloodline_essence", "blood_ginseng"],
            Self::SpringAutumnCicada => &["mid_spirit_stone", "spirit_stone"],
        }
    }

    pub fn diet_label(self) -> String {
        self.diet()
            .iter()
            .map(|id| id.replace('_', " "))
            .collect::<Vec<_>>()
            .join(" / ")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuWorm {
    pub id: u32,
    pub species: GuSpecies,
    pub rank: u8,
    pub hunger_days_left: u8,
    pub dormant: bool,
    pub injured: bool,
    pub in_aperture: bool,
    pub is_vital: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuAction {
    RefineNewGu { r1_sid: u64, r2_sid: u64 },
    FuseGuRank { gu_id_a: u32, gu_id_b: u32, catalyst_sid: u64 },
    ToggleApertureHost(u32),
    BindVitalGu(u32),
    ManualFeedGu(u32),
    CastActiveGu { gu_id: u32, target_sid: u64 },
}

pub fn aperture_capacity(realm_order: u32) -> usize {
    (realm_order as usize + 1).clamp(1, 5)
}

pub fn has_gu_jar(world: &World, actor: Entity) -> bool {
    world.get::<Inventory>(actor).is_some_and(|inv| {
        inv.items
            .iter()
            .any(|&it| world.get::<ItemKind>(it).is_some_and(|k| k.0 == "hundred_venom_gu_jar"))
    })
}

pub fn derive_species_from_reagents(k1: &str, k2: &str) -> GuSpecies {
    let pair = format!("{k1}|{k2}");
    if pair.contains("bloodline") || pair.contains("blood_ginseng") {
        GuSpecies::BloodSkullGu
    } else if pair.contains("iron") || pair.contains("star_iron") {
        GuSpecies::ChainsawCentipedeGu
    } else if pair.contains("jade") || pair.contains("stone") {
        GuSpecies::JadeSkinGu
    } else if pair.contains("frost") || pair.contains("lotus") {
        GuSpecies::MoonlightGu
    } else if pair.contains("wine") || pair.contains("lingzhi") {
        GuSpecies::LiquorWorm
    } else if pair.contains("beast_core") || pair.contains("meat") || pair.contains("carp") {
        GuSpecies::BlackBoarGu
    } else {
        GuSpecies::StealthScalesGu
    }
}

pub fn sync_legacy_gu_rank(na: &mut NatalAlchemyState) {
    let active_max = na
        .gu_roster
        .iter()
        .filter(|g| g.in_aperture && !g.dormant)
        .map(|g| g.rank)
        .max()
        .unwrap_or(0);
    if !na.gu_roster.is_empty() {
        na.gu_rank = active_max;
    }
}

/// Passive `(bonus_dmg, bonus_armor, bonus_max_qi, suspicion_reduction, med_pct, fortune_delta)` from hosted active Gu.
pub fn active_gu_bonuses(world: &World, actor: Entity) -> (i32, i32, i32, i32, i32, i32) {
    if world.get::<crate::components::DirectPlayerControl>(actor).is_none() {
        return (0, 0, 0, 0, 0, 0);
    }
    let Some(na) = world.get_resource::<NatalAlchemyState>() else {
        return (0, 0, 0, 0, 0, 0);
    };
    let order = world
        .get::<Cultivation>(actor)
        .and_then(|c| world.resource::<crate::content::ContentRegistry>().realms.get(&c.realm))
        .map_or(0, |r| r.order);
    let r_mult = (1 + (order as i32 / 3) * (order as i32 / 2)).max(1);
    let mut dmg = 0;
    let mut arm = 0;
    let mut qi = 0;
    let mut susp = 0;
    let mut med = 0;
    let mut luck = 0;
    for g in &na.gu_roster {
        if !g.in_aperture || g.dormant {
            continue;
        }
        let r = g.rank as i32;
        match g.species {
            GuSpecies::LiquorWorm => med += 15 * r,
            GuSpecies::BlackBoarGu => dmg += 3 * r * r_mult,
            GuSpecies::JadeSkinGu => arm += 2 * r * r_mult,
            GuSpecies::StealthScalesGu => susp += 10 * r,
            GuSpecies::ChainsawCentipedeGu => dmg += 4 * r * r_mult,
            GuSpecies::BloodSkullGu => qi += 4 * r * r_mult,
            GuSpecies::SpringAutumnCicada => luck -= 10,
            GuSpecies::MoonlightGu => {}
        }
    }
    (dmg, arm, qi, susp, med, luck)
}

fn find_unlocked_diet_item(world: &World, actor: Entity, diet: &[&str]) -> Option<(Entity, String)> {
    let inv = world.get::<Inventory>(actor)?;
    for &ie in &inv.items {
        if crate::storage_stacking::item_locked(world, ie) {
            continue;
        }
        if let Some(ik) = world.get::<ItemKind>(ie)
            && diet.contains(&ik.0.as_str())
        {
            return Some((ie, ik.0.clone()));
        }
    }
    None
}

fn consume_one_item(world: &mut World, actor: Entity, item: Entity) {
    if let Some(mut inv) = world.get_mut::<Inventory>(actor) {
        inv.items.retain(|&x| x != item);
    }
    if world.get_entity(item).is_ok() {
        world.despawn(item);
    }
}

/// Deterministic daily hunger & auto-eat tick for all hosted and jarred Gu worms.
pub fn step_gu_day(world: &mut World, _day: u32) {
    let Some(player) = world
        .iter_entities()
        .find(|e| e.contains::<crate::components::DirectPlayerControl>() && e.get::<Dead>().is_none())
        .map(|e| e.id())
    else {
        return;
    };
    let mut logs: Vec<String> = Vec::new();
    let mut hp_bite = 0i32;
    let mut qi_bite = 0i32;

    let gu_ids: Vec<u32> = world
        .get_resource::<NatalAlchemyState>()
        .map(|na| na.gu_roster.iter().map(|g| g.id).collect())
        .unwrap_or_default();

    for gid in gu_ids {
        let Some((species, rank, need_food, is_vital)) = world.get_resource_mut::<NatalAlchemyState>().and_then(|mut na| {
            let g = na.gu_roster.iter_mut().find(|x| x.id == gid)?;
            if g.hunger_days_left > 1 {
                g.hunger_days_left -= 1;
                return Some((g.species, g.rank, false, g.is_vital));
            }
            g.hunger_days_left = 0;
            Some((g.species, g.rank, true, g.is_vital))
        }) else {
            continue;
        };
        if !need_food {
            continue;
        }
        // Auto-eat matching diet item from unlocked inventory first.
        if let Some((food_e, food_kind)) = find_unlocked_diet_item(world, player, species.diet()) {
            consume_one_item(world, player, food_e);
            if let Some(mut na) = world.get_resource_mut::<NatalAlchemyState>()
                && let Some(g) = na.gu_roster.iter_mut().find(|x| x.id == gid)
            {
                g.hunger_days_left = GU_HUNGER_DAYS;
                g.dormant = false;
                g.injured = false;
            }
            logs.push(format!(
                "Your {} (Rank {rank}) auto-ate 1x {} from your pack.",
                species.label(),
                food_kind.replace('_', " ")
            ));
            continue;
        }
        // Otherwise Rank 3+ tries to cannibalize a weaker non-vital Gu.
        let mut ate_gu = false;
        if rank >= 3
            && let Some(mut na) = world.get_resource_mut::<NatalAlchemyState>()
            && let Some(pos) = na
                .gu_roster
                .iter()
                .position(|x| x.id != gid && !x.is_vital && x.rank < rank)
        {
            let prey = na.gu_roster.remove(pos);
            if let Some(g) = na.gu_roster.iter_mut().find(|x| x.id == gid) {
                g.hunger_days_left = 18;
                g.dormant = false;
            }
            logs.push(format!(
                "Starving {} (Rank {rank}) cannibalized your weaker {} (Rank {})!",
                species.label(),
                prey.species.label(),
                prey.rank
            ));
            ate_gu = true;
        }
        if !ate_gu {
            if let Some(mut na) = world.get_resource_mut::<NatalAlchemyState>()
                && let Some(g) = na.gu_roster.iter_mut().find(|x| x.id == gid)
            {
                g.dormant = true;
            }
            if rank >= 3 || is_vital {
                hp_bite += 3;
                qi_bite += 4;
            }
            logs.push(format!(
                "Your {} (Rank {rank}) found no {} and slipped into hungry dormancy.",
                species.label(),
                species.diet_label()
            ));
        }
    }

    if let Some(mut na) = world.get_resource_mut::<NatalAlchemyState>() {
        sync_legacy_gu_rank(&mut na);
    }
    if hp_bite > 0
        && let Some(mut h) = world.get_mut::<Health>(player)
    {
        h.current = (h.current - hp_bite).max(1);
    }
    if qi_bite > 0
        && let Some(mut q) = world.get_mut::<Qi>(player)
    {
        q.current = q.current.saturating_sub(qi_bite);
    }
    for msg in logs {
        push_log(world, msg);
    }
}

/// Rank 5 Spring Autumn Cicada fate reversal hook before a lethal blow kills the player.
pub fn try_spring_autumn_cicada_revive(world: &mut World, victim: Entity) -> bool {
    if world.get::<crate::components::DirectPlayerControl>(victim).is_none() {
        return false;
    }
    let triggered = world
        .get_resource_mut::<NatalAlchemyState>()
        .and_then(|mut na| {
            let g = na.gu_roster.iter_mut().find(|x| {
                x.species == GuSpecies::SpringAutumnCicada
                    && x.in_aperture
                    && !x.dormant
                    && !x.injured
            })?;
            g.dormant = true;
            g.injured = true;
            g.hunger_days_left = 1;
            Some(())
        })
        .is_some();
    if !triggered {
        return false;
    }
    if let Some(mut h) = world.get_mut::<Health>(victim) {
        h.current = (h.max * 35 / 100).max(5);
    }
    if let Some(mut q) = world.get_mut::<Qi>(victim) {
        q.current = (q.max * 35 / 100).max(3);
    }
    if let Some(pos) = world.get::<GridPos>(victim).copied() {
        let map = world.resource::<TileMap>();
        let escape = Direction::ALL
            .into_iter()
            .map(|d| GridPos::new(pos.x + d.delta().0 * 2, pos.y + d.delta().1 * 2))
            .find(|p| map.in_bounds(*p) && map.is_walkable(*p));
        if let Some(ep) = escape {
            world.entity_mut(victim).insert(ep);
        }
    }
    push_log(
        world,
        "Spring Autumn Cicada cries across the River of Time, reversing your fatal blow at heavy aperture cost!",
    );
    true
}

impl Simulation {
    pub fn gu_action(&mut self, act: GuAction) -> Result<String, String> {
        self.gu_action_inner(act, true)
    }

    pub(crate) fn gu_action_inner(&mut self, act: GuAction, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        if self.world().get::<Dead>(player).is_some() {
            return Err("Fallen cultivators cannot tend Gu worms.".to_string());
        }
        let realm_order = self
            .world()
            .get::<Cultivation>(player)
            .and_then(|c| self.content().realms.get(&c.realm))
            .map_or(0, |r| r.order);
        let cap = aperture_capacity(realm_order);

        let msg = match act {
            GuAction::RefineNewGu { r1_sid, r2_sid } => {
                if !has_gu_jar(self.world(), player) {
                    return Err("Carry a Hundred Venom Gu Jar first (buy at the Midnight Ghost Market or craft at an alchemy tripod).".to_string());
                }
                if r1_sid == 0 || r2_sid == 0 || r1_sid == r2_sid {
                    return Err("Select two distinct carried reagents to refine a Gu worm.".to_string());
                }
                let find_ent = |sid: u64| {
                    self.world().get::<Inventory>(player).and_then(|inv| {
                        inv.items.iter().copied().find(|&e| {
                            !crate::storage_stacking::item_locked(self.world(), e)
                                && self.world().get::<StableId>(e).is_some_and(|s| s.0 == sid)
                        })
                    })
                };
                let e1 = find_ent(r1_sid).ok_or("First reagent is missing or locked.")?;
                let e2 = find_ent(r2_sid).ok_or("Second reagent is missing or locked.")?;
                let k1 = self.world().get::<ItemKind>(e1).map(|k| k.0.clone()).unwrap_or_default();
                let k2 = self.world().get::<ItemKind>(e2).map(|k| k.0.clone()).unwrap_or_default();
                consume_one_item(self.world_mut(), player, e1);
                consume_one_item(self.world_mut(), player, e2);

                let species = derive_species_from_reagents(&k1, &k2);
                if species == GuSpecies::BloodSkullGu
                    && let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player)
                {
                    c.karma = (c.karma - 5).clamp(-100, 100);
                }
                let hosted = {
                    let mut na = self.world_mut().resource_mut::<NatalAlchemyState>();
                    na.next_gu_id = na.next_gu_id.saturating_add(1).max(1);
                    let id = na.next_gu_id;
                    let used = na.gu_roster.iter().filter(|g| g.in_aperture).count();
                    let in_ap = used < cap;
                    na.gu_roster.push(GuWorm {
                        id,
                        species,
                        rank: 1,
                        hunger_days_left: GU_HUNGER_DAYS,
                        dormant: false,
                        injured: false,
                        in_aperture: in_ap,
                        is_vital: false,
                    });
                    sync_legacy_gu_rank(&mut na);
                    in_ap
                };
                crate::skills::practice(self.world_mut(), player, SkillId::FurnaceTamer, 6);
                format!(
                    "Refined Rank 1 {} ({}) from {} and {}. {}",
                    species.label(),
                    species.role_note(),
                    k1.replace('_', " "),
                    k2.replace('_', " "),
                    if hosted { "Hosted in your aperture." } else { "Stored in your Gu jar (aperture full)." }
                )
            }
            GuAction::FuseGuRank { gu_id_a, gu_id_b, catalyst_sid } => {
                if !has_gu_jar(self.world(), player) {
                    return Err("Carry a Hundred Venom Gu Jar to fuse Gu worms.".to_string());
                }
                if gu_id_a == gu_id_b {
                    return Err("Choose two different Gu worms of the same rank.".to_string());
                }
                let (rank_a, rank_b, sp_a, vital_a) = {
                    let na = self.world().resource::<NatalAlchemyState>();
                    let a = na.gu_roster.iter().find(|g| g.id == gu_id_a).ok_or("Primary Gu not found.")?;
                    let b = na.gu_roster.iter().find(|g| g.id == gu_id_b).ok_or("Secondary Gu not found.")?;
                    (a.rank, b.rank, a.species, a.is_vital)
                };
                if rank_a != rank_b || rank_a >= 5 {
                    return Err("Fusion requires two Gu worms of the same rank (below Rank 5).".to_string());
                }
                let mut cat_bonus = 0u64;
                if catalyst_sid != 0 {
                    let cat_e = self
                        .world()
                        .get::<Inventory>(player)
                        .and_then(|inv| {
                            inv.items.iter().copied().find(|&e| {
                                !crate::storage_stacking::item_locked(self.world(), e)
                                    && self.world().get::<StableId>(e).is_some_and(|s| s.0 == catalyst_sid)
                            })
                        })
                        .ok_or("Selected catalyst item is missing or locked.")?;
                    consume_one_item(self.world_mut(), player, cat_e);
                    cat_bonus = 12;
                }
                let base_pct: u64 = match rank_a {
                    1 => 88,
                    2 => 68,
                    3 => 48,
                    _ => 28,
                };
                let skill_bonus = skill_level(self.world(), player, SkillId::FurnaceTamer) as u64;
                let chance = (base_pct + skill_bonus + cat_bonus).min(98);
                let roll = crate::rng::splitmix64(
                    self.seed() ^ (gu_id_a as u64).wrapping_mul(31) ^ (gu_id_b as u64).wrapping_mul(17) ^ (rank_a as u64),
                ) % 100;
                if roll < chance {
                    let new_rank = rank_a + 1;
                    let became_cicada = new_rank == 5 && cat_bonus > 0;
                    {
                        let mut na = self.world_mut().resource_mut::<NatalAlchemyState>();
                        na.gu_roster.retain(|g| g.id != gu_id_b);
                        if let Some(a) = na.gu_roster.iter_mut().find(|g| g.id == gu_id_a) {
                            a.rank = new_rank;
                            a.hunger_days_left = GU_HUNGER_DAYS;
                            a.dormant = false;
                            a.injured = false;
                            if became_cicada {
                                a.species = GuSpecies::SpringAutumnCicada;
                            }
                        }
                        sync_legacy_gu_rank(&mut na);
                    }
                    if became_cicada {
                        "Fusion broke Heaven's limit: your Rank 5 worm metamorphosed into the Spring Autumn Cicada!".to_string()
                    } else {
                        format!(
                            "Gu fusion succeeded ({chance}% chance): {} ascended to Rank {new_rank}!",
                            sp_a.label()
                        )
                    }
                } else {
                    {
                        let mut na = self.world_mut().resource_mut::<NatalAlchemyState>();
                        na.gu_roster.retain(|g| g.id != gu_id_b);
                        if vital_a {
                            if let Some(a) = na.gu_roster.iter_mut().find(|g| g.id == gu_id_a) {
                                a.injured = true;
                                a.dormant = true;
                            }
                        } else {
                            na.gu_roster.retain(|g| g.id != gu_id_a);
                        }
                        sync_legacy_gu_rank(&mut na);
                    }
                    if vital_a {
                        if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                            let dmg = (h.max * 15 / 100).max(4);
                            h.current = (h.current - dmg).max(1);
                        }
                        format!(
                            "Fusion failed! Secondary Gu perished, while Vital Gu {} survived injured and dormant (-15% HP backlash).",
                            sp_a.label()
                        )
                    } else {
                        format!(
                            "Fusion failed! Both {} and the secondary Gu turned to ash inside the jar.",
                            sp_a.label()
                        )
                    }
                }
            }
            GuAction::ToggleApertureHost(gu_id) => {
                let mut na = self.world_mut().resource_mut::<NatalAlchemyState>();
                let used = na.gu_roster.iter().filter(|g| g.in_aperture).count();
                let g = na.gu_roster.iter_mut().find(|x| x.id == gu_id).ok_or("Gu worm not found.")?;
                if g.in_aperture {
                    g.in_aperture = false;
                    let nm = g.species.label();
                    sync_legacy_gu_rank(&mut na);
                    format!("Moved {nm} back into your Gu jar.")
                } else if used >= cap {
                    return Err(format!("Aperture capacity full ({used}/{cap}). Advance realm or store another Gu first."));
                } else {
                    g.in_aperture = true;
                    let nm = g.species.label();
                    sync_legacy_gu_rank(&mut na);
                    format!("Hosted {nm} inside your Aperture ({}/{cap}).", used + 1)
                }
            }
            GuAction::BindVitalGu(gu_id) => {
                let mut na = self.world_mut().resource_mut::<NatalAlchemyState>();
                if !na.gu_roster.iter().any(|g| g.id == gu_id) {
                    return Err("Gu worm not found.".to_string());
                }
                let mut name = "";
                for g in &mut na.gu_roster {
                    g.is_vital = g.id == gu_id;
                    if g.is_vital {
                        name = g.species.label();
                    }
                }
                format!("Bound {name} as your Vital Gu. It will survive failed fusions injured instead of perishing.")
            }
            GuAction::ManualFeedGu(gu_id) => {
                let (species, rank) = {
                    let na = self.world().resource::<NatalAlchemyState>();
                    let g = na.gu_roster.iter().find(|x| x.id == gu_id).ok_or("Gu worm not found.")?;
                    (g.species, g.rank)
                };
                let (food_e, food_kind) = find_unlocked_diet_item(self.world(), player, species.diet())
                    .ok_or_else(|| format!("Need {} to feed {}.", species.diet_label(), species.label()))?;
                consume_one_item(self.world_mut(), player, food_e);
                {
                    let mut na = self.world_mut().resource_mut::<NatalAlchemyState>();
                    if let Some(g) = na.gu_roster.iter_mut().find(|x| x.id == gu_id) {
                        g.hunger_days_left = GU_HUNGER_DAYS;
                        g.dormant = false;
                        g.injured = false;
                    }
                    sync_legacy_gu_rank(&mut na);
                }
                format!(
                    "Fed 1x {} to {} (Rank {rank}). Sated for {GU_HUNGER_DAYS} days.",
                    food_kind.replace('_', " "),
                    species.label()
                )
            }
            GuAction::CastActiveGu { gu_id, target_sid } => {
                let (species, rank, dormant, in_ap) = {
                    let na = self.world().resource::<NatalAlchemyState>();
                    let g = na.gu_roster.iter().find(|x| x.id == gu_id).ok_or("Gu worm not found.")?;
                    (g.species, g.rank, g.dormant, g.in_aperture)
                };
                if !in_ap || dormant {
                    return Err("Host and feed this Gu worm in your aperture before activating it.".to_string());
                }
                if species != GuSpecies::MoonlightGu {
                    return Err(format!("{} confers a passive aperture effect rather than an active blast.", species.label()));
                }
                if self.world().get::<Qi>(player).is_none_or(|q| q.current < 3) {
                    return Err("Need 3 Qi to unleash Moonlight Gu.".to_string());
                }
                let ppos = self.player_pos().unwrap_or_default();
                let target_e = self
                    .world()
                    .iter_entities()
                    .find(|e| {
                        e.id() != player
                            && e.get::<Health>().is_some()
                            && e.get::<Dead>().is_none()
                            && e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 5)
                            && (target_sid == 0 || e.get::<StableId>().is_some_and(|s| s.0 == target_sid))
                    })
                    .map(|e| e.id())
                    .ok_or("No living enemy within 5 tiles for Moonlight Gu.")?;
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current -= 3;
                }
                let base_dmg = 6 + rank as i32 * 6;
                let dmg = base_dmg.max(crate::cultivation::realm_scale_atk(self.world(), player) * (40 + rank as i32 * 12) / 100);
                let tname = self.world().get::<DisplayName>(target_e).map_or_else(|| "foe".to_string(), |n| n.0.clone());
                crate::systems::deal_systemic_damage(self.world_mut(), target_e, Some(player), dmg);
                format!("Moonlight Gu crescent sliced {tname} for {dmg} damage!")
            }
        };

        crate::cultivation::recompute_stats_preserve_vitals(self.world_mut(), player);
        if record {
            self.push_replay(crate::save::ReplayCommand::GuAct(act));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Phase 23: Underground Spirit-Cricket & Gu-Pit 3-Round Betting Ring!
    pub fn enter_gu_pit_match(&mut self, wager_copper: u64, spike_with_liquor: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        if wager_copper < 10 {
            return Err("Minimum Gu-Pit wager is 10c.".to_string());
        }
        let paid = self
            .world_mut()
            .get_mut::<crate::components::Wallet>(player)
            .is_some_and(|mut w| w.pay_copper_value(wager_copper));
        if !paid {
            return Err(format!("Need {wager_copper}c to enter the Gu-Pit betting ring."));
        }
        let (champ_name, champ_rank, is_chainsaw, has_liquor_worm) = {
            let na = self.world().resource::<NatalAlchemyState>();
            let has_lw = na.gu_roster.iter().any(|g| g.species == GuSpecies::LiquorWorm && !g.dormant);
            if let Some(best) = na
                .gu_roster
                .iter()
                .filter(|g| !g.dormant)
                .max_by_key(|g| g.rank)
            {
                (
                    best.species.label().to_string(),
                    best.rank as i32,
                    best.species == GuSpecies::ChainsawCentipedeGu,
                    has_lw,
                )
            } else {
                ("Wild Bamboo Cricket".to_string(), 1, false, has_lw)
            }
        };
        let has_wine = self.world().get::<Inventory>(player).is_some_and(|inv| {
            inv.items
                .iter()
                .any(|&e| self.world().get::<ItemKind>(e).is_some_and(|k| k.0 == "aged_spirit_wine"))
        });
        let spike_bonus = if spike_with_liquor && (has_wine || has_liquor_worm) { 3 } else { 0 };
        let dq = spike_bonus > 0 && self.world_mut().resource_mut::<crate::rng::SimRng>().chance(25);
        let fence_chew = is_chainsaw
            && champ_rank >= 2
            && self.world_mut().resource_mut::<crate::rng::SimRng>().chance(25);

        let msg = if fence_chew {
            let payout = (wager_copper * 3) / 2;
            if let Some(mut w) = self.world_mut().get_mut::<crate::components::Wallet>(player) {
                w.receive_copper_value(payout);
            }
            let skey = crate::crime_justice::current_settlement_key(self.world());
            self.world_mut()
                .resource_mut::<crate::crime_justice::CrimeJusticeState>()
                .ledgers
                .entry(skey)
                .or_default()
                .unmasked_heat_copper += 12;
            format!(
                "CHAOS! Your Rank-{champ_rank} {champ_name} chews straight through the pit fence and scatters spectators (+{payout}c, +12 heat)!"
            )
        } else if dq {
            let mut na = self.world_mut().resource_mut::<NatalAlchemyState>();
            na.gu_pit_losses += 1;
            "DISQUALIFIED! The pit referee smells liquor on your champion and confiscates your wager!".to_string()
        } else {
            let mut player_wins = 0u8;
            for round in 1..=3 {
                let p_roll = self.world_mut().resource_mut::<crate::rng::SimRng>().range_inclusive(1, 10)
                    + champ_rank * 2
                    + spike_bonus;
                let foe_roll = self.world_mut().resource_mut::<crate::rng::SimRng>().range_inclusive(1, 10) + round + 1;
                if p_roll >= foe_roll {
                    player_wins += 1;
                }
            }
            if player_wins >= 2 {
                let payout = wager_copper * 2;
                if let Some(mut w) = self.world_mut().get_mut::<crate::components::Wallet>(player) {
                    w.receive_copper_value(payout);
                }
                self.world_mut().resource_mut::<NatalAlchemyState>().gu_pit_wins += 1;
                format!(
                    "VICTORY ({player_wins}/3 rounds)! Your Rank-{champ_rank} {champ_name} sweeps the pit (+{payout}c payout)!"
                )
            } else {
                self.world_mut().resource_mut::<NatalAlchemyState>().gu_pit_losses += 1;
                format!(
                    "DEFEAT ({player_wins}/3 rounds). Your Rank-{champ_rank} {champ_name} limps back into its jar (-{wager_copper}c)."
                )
            }
        };
        self.world_mut().resource_mut::<NatalAlchemyState>().gu_pit_last_log = msg.clone();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
