//! Phase 5 & 6 (v0.5.30): Four Iconic Calendar Festivals & Midnight Ghost Markets (Guishi).
//!
//! Synced deterministically to a 120-day cultivation year (refreshes every year automatically!):
//! - Lantern Festival (Yuanxiao): Days 14..=15
//! - Qingming Tomb-Sweeping:      Days 44..=45
//! - Mid-Autumn (Zhongqiu):       Days 74..=75 (+15 Golden Core Crucible Moon Qi bonus)
//! - Ghost Festival (Zhongyuan):  Days 104..=105 (ephemeral Midnight Ghost Market pop-up)

use crate::components::*;
use crate::content::{BiomeKind, ContentRegistry};
use crate::grid::{GridPos, Tile, TileMap};
use crate::save::ReplayCommand;
use crate::scene_popups::{ScenePopupQueue, VfxEvent};
use crate::sim::{ActiveBiome, Simulation};
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use crate::world_sim::WorldState;
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_GHOST_TRADES_PER_YEAR: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FestivalKind {
    LanternYuanxiao,
    Qingming,
    MidAutumnZhongqiu,
    GhostZhongyuan,
}

impl FestivalKind {
    pub fn id(self) -> &'static str {
        match self {
            Self::LanternYuanxiao => "lantern_yuanxiao",
            Self::Qingming => "qingming",
            Self::MidAutumnZhongqiu => "mid_autumn_zhongqiu",
            Self::GhostZhongyuan => "ghost_zhongyuan",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::LanternYuanxiao => "Lantern Festival (Yuanxiao)",
            Self::Qingming => "Qingming (Tomb-Sweeping)",
            Self::MidAutumnZhongqiu => "Mid-Autumn Festival (Zhongqiu)",
            Self::GhostZhongyuan => "Ghost Festival (Zhongyuan)",
        }
    }

    pub fn short_badge(self) -> &'static str {
        match self {
            Self::LanternYuanxiao => "Lantern Festival",
            Self::Qingming => "Qingming",
            Self::MidAutumnZhongqiu => "Mid-Autumn",
            Self::GhostZhongyuan => "Ghost Festival",
        }
    }

    pub fn days_text(self) -> &'static str {
        match self {
            Self::LanternYuanxiao => "Days 14-15",
            Self::Qingming => "Days 44-45",
            Self::MidAutumnZhongqiu => "Days 74-75",
            Self::GhostZhongyuan => "Days 104-105",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Self::LanternYuanxiao => "Floating Kongming sky lanterns over river towns, riddles, and moonlit bonds.",
            Self::Qingming => "Incense offerings before ancestral tablets and graves grant serenity and karma.",
            Self::MidAutumnZhongqiu => "Peak Yin/Moon Qi grants +15 Golden Core Crucible resonance and rooftop poetry.",
            Self::GhostZhongyuan => "Midnight Ghost Markets barter rare relics for lifespan, karma, or face.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GhostTradeOffer {
    NetherMoonPill,
    GhostMistTalisman,
    StolenFragmentScroll,
}

impl GhostTradeOffer {
    pub fn from_idx(i: u8) -> Self {
        match i {
            1 => Self::GhostMistTalisman,
            2 => Self::StolenFragmentScroll,
            _ => Self::NetherMoonPill,
        }
    }
}

#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FestivalState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub festival_override: Option<FestivalKind>,
    pub lanterns_released: u32,
    pub qingming_offerings: u32,
    pub mid_autumn_toasts: u32,
    pub ghost_trades_made: u32,
    pub last_announced_day: u32,
    #[serde(default)]
    pub claimed_yearly_bonuses: BTreeMap<String, u32>,
    #[serde(default)]
    pub ghost_market_stock_year: u32,
    #[serde(default)]
    pub ghost_trades_this_year: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ephemeral_ghost_stall_sid: Option<u64>,
}

/// 1-indexed cultivation year on a 120-day calendar.
pub fn festival_year(day: u32) -> u32 {
    day.saturating_sub(1) / 120 + 1
}

/// Calendar lookup on a 120-day cultivation year (1-indexed day).
pub fn active_festival_for_day(day: u32) -> Option<FestivalKind> {
    let d = day.saturating_sub(1) % 120 + 1;
    match d {
        14..=15 => Some(FestivalKind::LanternYuanxiao),
        44..=45 => Some(FestivalKind::Qingming),
        74..=75 => Some(FestivalKind::MidAutumnZhongqiu),
        104..=105 => Some(FestivalKind::GhostZhongyuan),
        _ => None,
    }
}

pub fn active_festival(world: &World) -> Option<FestivalKind> {
    if let Some(st) = world.get_resource::<FestivalState>()
        && let Some(ov) = st.festival_override
    {
        return Some(ov);
    }
    let day = world
        .get_resource::<GameTime>()
        .map_or(1, |gt| (gt.ticks / TICKS_PER_DAY) as u32 + 1);
    active_festival_for_day(day)
}

pub fn mid_autumn_crucible_bonus(world: &World) -> i32 {
    if active_festival(world) == Some(FestivalKind::MidAutumnZhongqiu) {
        15
    } else {
        0
    }
}

fn current_day(world: &World) -> u32 {
    world
        .get_resource::<GameTime>()
        .map_or(1, |gt| (gt.ticks / TICKS_PER_DAY) as u32 + 1)
}

fn ensure_state(world: &mut World) {
    if world.get_resource::<FestivalState>().is_none() {
        world.insert_resource(FestivalState::default());
    }
}

fn sync_ghost_stock_year(st: &mut FestivalState, cur_year: u32) {
    if cur_year > st.ghost_market_stock_year {
        st.ghost_market_stock_year = cur_year;
        st.ghost_trades_this_year = 0;
    }
}

/// Remaining Midnight Ghost Market trades for the given 1-indexed day's year.
pub fn ghost_stock_remaining(st: &FestivalState, day: u32) -> u8 {
    let yr = festival_year(day);
    if yr > st.ghost_market_stock_year {
        MAX_GHOST_TRADES_PER_YEAR
    } else {
        MAX_GHOST_TRADES_PER_YEAR.saturating_sub(st.ghost_trades_this_year)
    }
}

/// Daily calendar hook called from `world_sim::step_background_days`.
/// Zero `SimRng` or `NameRng` consumption.
pub fn tick_festivals_day(world: &mut World, day: u32) {
    ensure_state(world);
    let yr = festival_year(day);
    let day_of_year = day.saturating_sub(1) % 120 + 1;
    let announce = {
        let mut st = world.resource_mut::<FestivalState>();
        sync_ghost_stock_year(&mut st, yr);
        if let Some(fest) = active_festival_for_day(day)
            && matches!(day_of_year, 14 | 44 | 74 | 104)
            && st.last_announced_day != day
        {
            st.last_announced_day = day;
            Some(fest)
        } else {
            None
        }
    };
    if let Some(fest) = announce {
        let text = format!("Year {yr} {} dawns! {}", fest.label(), fest.summary());
        if let Some(mut ws) = world.get_resource_mut::<WorldState>() {
            ws.push_chronicle(day, "Festival", text.clone());
        }
        push_log(world, text.clone());
        if let Some(mut pq) = world.get_resource_mut::<ScenePopupQueue>() {
            pq.push_toast(text, "qi");
        }
    }
    sync_ghost_market_stall(world);
}

/// Materialize an ephemeral Midnight Ghost Market stall in settlement squares during Zhongyuan
/// and dissolve it cleanly into mist once the festival ends. Zero RNG consumption.
pub fn sync_ghost_market_stall(world: &mut World) {
    ensure_state(world);
    let is_ghost = active_festival(world) == Some(FestivalKind::GhostZhongyuan);
    let in_ow = world
        .get_resource::<WorldState>()
        .is_some_and(|ws| ws.in_overworld_map);

    if !is_ghost || in_ow {
        let old_sid = world
            .resource_mut::<FestivalState>()
            .ephemeral_ghost_stall_sid
            .take();
        if let Some(sid) = old_sid {
            let target_e = world.iter_entities().find_map(|er| {
                (er.get::<StableId>().is_some_and(|s| s.0 == sid)
                    && er.get::<PlacedFurniture>()
                        .is_some_and(|pf| pf.def_id == "ghost_market_stall"))
                .then_some(er.id())
            });
            if let Some(e) = target_e
                && world.get_entity(e).is_ok()
            {
                let _ = world.despawn(e);
                push_log(
                    world,
                    "Dawn mist swallows the Midnight Ghost Market stalls until next Zhongyuan.",
                );
            }
        }
        return;
    }

    // Only spawn automatically inside settlements and never duplicate an existing stall.
    let is_settlement = {
        let Some(biome_id) = world.get_resource::<ActiveBiome>().map(|b| b.0.clone()) else {
            return;
        };
        let Some(reg) = world.get_resource::<ContentRegistry>() else {
            return;
        };
        reg.biomes
            .get(&biome_id)
            .is_some_and(|b| b.kind == BiomeKind::Settlement)
            && reg.furniture.contains_key("ghost_market_stall")
    };
    if !is_settlement {
        return;
    }
    let already_exists = world.iter_entities().any(|er| {
        er.get::<PlacedFurniture>()
            .is_some_and(|pf| pf.def_id == "ghost_market_stall")
    });
    if already_exists {
        return;
    }
    let Some(ppos) = world
        .query_filtered::<&GridPos, With<DirectPlayerControl>>()
        .iter(world)
        .next()
        .copied()
    else {
        return;
    };

    // Deterministically pick an open floor tile within Chebyshev 2..=5 of the player.
    let mut spot = None;
    for r in 2i32..=5 {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs().max(dy.abs()) != r {
                    continue;
                }
                let cand = GridPos::new(ppos.x + dx, ppos.y + dy);
                let map = world.resource::<TileMap>();
                if !map.in_bounds(cand)
                    || matches!(map.get(cand), Tile::Wall | Tile::StairsDown | Tile::StairsUp)
                    || !map.is_walkable(cand)
                {
                    continue;
                }
                let occupied = world.iter_entities().any(|er| {
                    er.get::<GridPos>().copied() == Some(cand)
                        && (er.contains::<PlacedFurniture>()
                            || (er.contains::<CreatureKind>() && !er.contains::<Dead>()))
                });
                if !occupied {
                    spot = Some(cand);
                    break;
                }
            }
            if spot.is_some() {
                break;
            }
        }
        if spot.is_some() {
            break;
        }
    }

    if let Some(sp) = spot
        && let Some(fe) =
            crate::furniture::spawn_furniture(world, "ghost_market_stall", Some("ironwood"), sp, None, false, None)
    {
        let sid = world.get::<StableId>(fe).map(|s| s.0);
        world.resource_mut::<FestivalState>().ephemeral_ghost_stall_sid = sid;
        push_log(
            world,
            "Spectral jade lanterns flicker alight: a Midnight Ghost Market (Guishi) has materialized nearby!",
        );
    }
}

impl Simulation {
    pub fn festivals(&self) -> &FestivalState {
        self.world().resource::<FestivalState>()
    }

    pub fn active_festival(&self) -> Option<FestivalKind> {
        active_festival(self.world())
    }

    pub fn sync_festival_world_props(&mut self) {
        sync_ghost_market_stall(self.world_mut());
        self.refresh_vision();
    }

    /// Release a warm Kongming sky lantern into the night river sky (Yuanxiao Festival).
    /// Awards a yearly Lantern Riddle prize (+20c, +15 Inspiration) during Yuanxiao!
    pub fn festival_release_lantern(&mut self, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        let is_yuanxiao = self.active_festival() == Some(FestivalKind::LanternYuanxiao);
        let face_gain = if is_yuanxiao { 12 } else { 8 };

        let prize_note = {
            let world = self.world_mut();
            ensure_state(world);
            let cur_day = current_day(world);
            let cur_yr = festival_year(cur_day);
            crate::jianghu_code::add_face(world, face_gain);
            crate::persona_stats::adjust_sanity(world, player, 10, "releasing a sky lantern");
            let nearby: Vec<Entity> = {
                let mut q = world.query_filtered::<(Entity, &GridPos), (Without<HostileAi>, Without<Dead>)>();
                q.iter(world)
                    .filter(|(e, p)| *e != player && p.chebyshev(ppos) <= 8)
                    .map(|(e, _)| e)
                    .collect()
            };
            for ne in nearby {
                crate::social::remember(world, ne, player, "shared sky lantern wish", 20, false);
            }
            let mut note = String::new();
            let claim_prize = is_yuanxiao
                && world
                    .resource::<FestivalState>()
                    .claimed_yearly_bonuses
                    .get("lantern_yuanxiao")
                    != Some(&cur_yr);
            if claim_prize {
                world
                    .resource_mut::<FestivalState>()
                    .claimed_yearly_bonuses
                    .insert("lantern_yuanxiao".to_string(), cur_yr);
                if let Some(mut w) = world.get_mut::<Wallet>(player) {
                    w.receive_copper_value(20);
                } else {
                    let mut w = Wallet::default();
                    w.receive_copper_value(20);
                    world.entity_mut(player).insert(w);
                }
                crate::skills::grant_inspiration(world, player, 15);
                note = format!(" (Year {cur_yr} Lantern Riddle Prize: +20c, +15 Inspiration!)");
            }
            world.resource_mut::<FestivalState>().lanterns_released += 1;
            let mut pq = world.resource_mut::<ScenePopupQueue>();
            pq.push_vfx(VfxEvent::CellBurst {
                cx: ppos.x,
                cy: ppos.y,
                cells: vec![(ppos.x, ppos.y)],
                motif: "festival_lantern_chime".to_string(),
                color_slot: 29,
                shockwave: false,
            });
            pq.push_floating(ppos, "SKY LANTERN WISH!", "qi");
            note
        };
        if record {
            self.push_replay(ReplayCommand::FestivalReleaseLantern);
        }
        let msg = format!(
            "A warm paper sky lantern lifts into the mist carrying your wish (+{face_gain} Face, +10 Sanity, +20 nearby bond).{prize_note}"
        );
        push_log(self.world_mut(), msg.clone());
        crate::tutorial::tick_tutorial(self.world_mut());
        Ok(msg)
    }

    /// Light sandalwood incense at an ancestral tablet or shrine (Qingming Tomb-Sweeping).
    /// Awards a yearly Ancestral Blessing (+1 Fortune & incense) during Qingming!
    pub fn festival_qingming_offering(&mut self, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        let is_qm = self.active_festival() == Some(FestivalKind::Qingming);
        let karma_gain = if is_qm { 20 } else { 15 };

        let prize_note = {
            let world = self.world_mut();
            ensure_state(world);
            let cur_day = current_day(world);
            let cur_yr = festival_year(cur_day);
            if let Some(mut c) = world.get_mut::<Cultivation>(player) {
                c.karma += karma_gain;
                c.heart_demon = c.heart_demon.saturating_sub(15);
                c.progress = c.progress.saturating_add(25);
            }
            let mut note = String::new();
            let claim_prize = is_qm
                && world
                    .resource::<FestivalState>()
                    .claimed_yearly_bonuses
                    .get("qingming")
                    != Some(&cur_yr);
            if claim_prize {
                world
                    .resource_mut::<FestivalState>()
                    .claimed_yearly_bonuses
                    .insert("qingming".to_string(), cur_yr);
                crate::persona_stats::grow_persona_stat(
                    world,
                    player,
                    crate::persona_stats::PersonaAttr::Fortune,
                    1,
                    "yearly Qingming ancestral offering",
                );
                if world
                    .resource::<ContentRegistry>()
                    .items
                    .contains_key("soul_cleansing_incense")
                    && let Some(ie) = crate::items::spawn_standard_item(world, "soul_cleansing_incense")
                    && let Some(mut inv) = world.get_mut::<Inventory>(player)
                {
                    inv.items.push(ie);
                }
                note = format!(" (Year {cur_yr} Ancestral Blessing: +1 Fortune!)");
            }
            world.resource_mut::<FestivalState>().qingming_offerings += 1;
            let mut pq = world.resource_mut::<ScenePopupQueue>();
            pq.push_vfx(VfxEvent::CellBurst {
                cx: ppos.x,
                cy: ppos.y,
                cells: vec![(ppos.x, ppos.y)],
                motif: "biguan_chime".to_string(),
                color_slot: 30,
                shockwave: false,
            });
            pq.push_floating(ppos, "ANCESTRAL BLESSING!", "qi");
            note
        };
        if record {
            self.push_replay(ReplayCommand::FestivalQingmingOffering);
        }
        let msg = format!(
            "White smoke rises cleanly from the Qingming incense offering (+{karma_gain} Karma, -15 Heart Demon, +25 Cult XP).{prize_note}"
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Raise a rooftop cup to the Harvest Moon (Mid-Autumn Zhongqiu Festival).
    /// Awards a yearly Harvest Moon Gift (+20 Cult XP, +1 Willpower) during Zhongqiu!
    pub fn festival_mid_autumn_toast(&mut self, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        let is_ma = self.active_festival() == Some(FestivalKind::MidAutumnZhongqiu);

        let prize_note = {
            let world = self.world_mut();
            ensure_state(world);
            let cur_day = current_day(world);
            let cur_yr = festival_year(cur_day);
            crate::skills::grant_inspiration(world, player, 12);
            if let Some(mut q) = world.get_mut::<Qi>(player) {
                q.current = (q.current + 10).min(q.max);
            }
            crate::jianghu_code::add_public_renown(world, 5);
            let mut note = String::new();
            let claim_prize = is_ma
                && world
                    .resource::<FestivalState>()
                    .claimed_yearly_bonuses
                    .get("mid_autumn_zhongqiu")
                    != Some(&cur_yr);
            if claim_prize {
                world
                    .resource_mut::<FestivalState>()
                    .claimed_yearly_bonuses
                    .insert("mid_autumn_zhongqiu".to_string(), cur_yr);
                if let Some(mut c) = world.get_mut::<Cultivation>(player) {
                    c.progress = c.progress.saturating_add(20);
                }
                crate::persona_stats::grow_persona_stat(
                    world,
                    player,
                    crate::persona_stats::PersonaAttr::Willpower,
                    1,
                    "yearly Mid-Autumn Harvest Moon toast",
                );
                note = format!(" (Year {cur_yr} Harvest Moon Gift: +20 Cult XP, +1 Willpower!)");
            }
            world.resource_mut::<FestivalState>().mid_autumn_toasts += 1;
            let mut pq = world.resource_mut::<ScenePopupQueue>();
            pq.push_vfx(VfxEvent::CellBurst {
                cx: ppos.x,
                cy: ppos.y,
                cells: vec![(ppos.x, ppos.y)],
                motif: "guqin_moonlight_chord".to_string(),
                color_slot: 30,
                shockwave: false,
            });
            pq.push_floating(ppos, "HARVEST MOON QI!", "qi");
            note
        };
        if record {
            self.push_replay(ReplayCommand::FestivalMidAutumnToast);
        }
        let msg = format!(
            "You toast the silver Mid-Autumn moon beneath drifting clouds (+12 Inspiration, +10 Qi, +5 Public Renown).{prize_note}"
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Barter lifespan, karma, or face at a Midnight Ghost Market stall (Zhongyuan).
    /// Yearly stock of 3 bargains refreshes automatically each new 120-day year.
    pub fn festival_ghost_market_trade(&mut self, offer: GhostTradeOffer, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();

        {
            let world = self.world_mut();
            ensure_state(world);
            let cur_yr = festival_year(current_day(world));
            let mut st = world.resource_mut::<FestivalState>();
            sync_ghost_stock_year(&mut st, cur_yr);
            if st.ghost_trades_this_year >= MAX_GHOST_TRADES_PER_YEAR {
                return Err(format!(
                    "The masked spirit folds up its mat: Ghost Market stock refreshes next Zhongyuan (Year {}).",
                    cur_yr + 1
                ));
            }
        }

        let msg = {
            let world = self.world_mut();
            let reg_items = world.resource::<ContentRegistry>().items.clone();
            let note = match offer {
                GhostTradeOffer::NetherMoonPill => {
                    if let Some(mut pe) = world.get_mut::<Persona>(player) {
                        pe.age = pe.age.saturating_add(5);
                    }
                    if let Some(mut q) = world.get_mut::<Qi>(player) {
                        q.max += 5;
                        q.current = (q.current + 5).min(q.max);
                    }
                    if reg_items.contains_key("nether_moon_bone_pill")
                        && let Some(ie) = crate::items::spawn_standard_item(world, "nether_moon_bone_pill")
                        && let Some(mut inv) = world.get_mut::<Inventory>(player)
                    {
                        inv.items.push(ie);
                    }
                    "Paid 5 years of mortal youth to a masked ghost merchant for a Nether-Moon Marrow Pill (+5 max Qi)!".to_string()
                }
                GhostTradeOffer::GhostMistTalisman => {
                    if let Some(mut c) = world.get_mut::<Cultivation>(player) {
                        c.karma -= 15;
                    }
                    if world.get::<DaoMastery>(player).is_none() {
                        world.entity_mut(player).insert(DaoMastery::default());
                    }
                    if let Some(mut dm) = world.get_mut::<DaoMastery>(player) {
                        *dm.daos.entry("sword".to_string()).or_insert(0) += 20;
                    }
                    if reg_items.contains_key("ghost_mist_talisman")
                        && let Some(ie) = crate::items::spawn_standard_item(world, "ghost_mist_talisman")
                        && let Some(mut inv) = world.get_mut::<Inventory>(player)
                    {
                        inv.items.push(ie);
                    }
                    "Traded 15 Karma into the spectral ledger for a Ghost-Mist Ferryman Talisman (+20 Sword Dao)!".to_string()
                }
                GhostTradeOffer::StolenFragmentScroll => {
                    crate::jianghu_code::add_face(world, -12);
                    let target_id = if reg_items.contains_key("fragment_nine_yin_middle") {
                        "fragment_nine_yin_middle"
                    } else {
                        "ancient_sweeper_sutra"
                    };
                    if reg_items.contains_key(target_id)
                        && let Some(ie) = crate::items::spawn_standard_item(world, target_id)
                        && let Some(mut inv) = world.get_mut::<Inventory>(player)
                    {
                        inv.items.push(ie);
                    }
                    "Traded 12 Face for a damp forbidden scripture fragment slipped beneath the counter!".to_string()
                }
            };
            {
                let mut st = world.resource_mut::<FestivalState>();
                st.ghost_trades_made += 1;
                st.ghost_trades_this_year = st.ghost_trades_this_year.saturating_add(1);
            }
            let mut pq = world.resource_mut::<ScenePopupQueue>();
            pq.push_vfx(VfxEvent::CellBurst {
                cx: ppos.x,
                cy: ppos.y,
                cells: vec![(ppos.x, ppos.y)],
                motif: "blood_oath_bell".to_string(),
                color_slot: 19,
                shockwave: false,
            });
            pq.push_floating(ppos, "GHOST BARGAIN!", "status");
            note
        };
        if record {
            self.push_replay(ReplayCommand::FestivalGhostTrade(offer));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
