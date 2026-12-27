//! Phase 2 (v0.5.30): The Rainy Inn, Teahouse Theater & Live Storyteller (*Shuoshu*).
//!
//! Pure headless deterministic simulation for:
//! 1. Sit, Sip & Eavesdrop (*Tingfeng*): regional tea/wine buffs + organic world hooks.
//! 2. Tavern Drinking Duels (*Doujiu*): Qi-vaporizing fingertip contests against patrons.
//! 3. *Dragon Inn* Furniture Brawls: kick/hurl wooden stools, clay wine jars, tables & lanterns
//!    into foes with 3x3 flammable `AlcoholSpill` chain-ignition.
//! 4. Live Storyteller (*Shuoshu*): dynamic serialized chapters from live world rumors/history,
//!    silver tipping to praise your deeds or smear a rival, and local legend leads.

use crate::components::*;
use crate::content::Element;
use crate::duels::RumorEntry;
use crate::grid::{Direction, GridPos, TileMap};
use crate::persona_stats::PersonaStats;
use crate::rng::SimRng;
use crate::save::ReplayCommand;
use crate::scene_popups::{ScenePopupData, ScenePopupQueue, VfxEvent};
use crate::sim::Simulation;
use crate::skills::{SkillId, practice};
use crate::surfaces::{SurfaceKind, SurfaceMap, place_surface, react_element_at};
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use crate::world_sim::{SiteKind, WorldState};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TeahouseDrink {
    LongjingTea,
    BambooLeafGreen,
    ScorchingSorghum,
}

impl TeahouseDrink {
    pub fn label(self) -> &'static str {
        match self {
            Self::LongjingTea => "West Lake Longjing Tea",
            Self::BambooLeafGreen => "Bamboo Leaf Green",
            Self::ScorchingSorghum => "Scorching Sorghum Wine",
        }
    }

    pub fn short_badge(self) -> &'static str {
        match self {
            Self::LongjingTea => "Longjing +25% XP",
            Self::BambooLeafGreen => "Bamboo +Qi/Calm",
            Self::ScorchingSorghum => "Sorghum +3 ATK",
        }
    }

    pub fn cost_copper(self) -> u64 {
        match self {
            Self::LongjingTea => 3,
            Self::BambooLeafGreen => 5,
            Self::ScorchingSorghum => 8,
        }
    }

    pub fn duration_turns(self) -> u16 {
        match self {
            Self::LongjingTea => 120,
            Self::BambooLeafGreen => 120,
            Self::ScorchingSorghum => 100,
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::LongjingTea => "+25% skill XP, +3 Sanity, sharpens the ear for teahouse secrets.",
            Self::BambooLeafGreen => "+8 Qi immediately, +2 meditate Qi regen, calms heart demons (-6).",
            Self::ScorchingSorghum => "+3 melee brawl damage, +6 drinking duel vigor, warms the marrow.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EavesdropHookKind {
    BanditAmbush,
    StolenManual,
    SecretRealmOmen,
    SectScandal,
}

impl EavesdropHookKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::BanditAmbush => "Bandit Ambush",
            Self::StolenManual => "Stolen Manual",
            Self::SecretRealmOmen => "Secret Realm Omen",
            Self::SectScandal => "Sect Scandal",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EavesdropHook {
    pub id: u64,
    pub kind: EavesdropHookKind,
    pub title: String,
    pub detail: String,
    pub day_heard: u32,
    #[serde(default)]
    pub target_coord: Option<(i32, i32)>,
    #[serde(default)]
    pub resolved: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorytellerAction {
    Listen,
    TipPraiseSelf,
    TipSmearRival,
    AskLegend,
}

#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeahouseState {
    #[serde(default)]
    pub active_drink: Option<TeahouseDrink>,
    #[serde(default)]
    pub drink_turns_left: u16,
    #[serde(default)]
    pub hooks: Vec<EavesdropHook>,
    #[serde(default)]
    pub next_hook_id: u64,
    #[serde(default)]
    pub chapters_heard: u32,
    #[serde(default)]
    pub drinking_duels_won: u32,
    #[serde(default)]
    pub furniture_hurled: u32,
    #[serde(default)]
    pub last_eavesdrop_day: u32,
    #[serde(default)]
    pub last_storyteller_day: u32,
    #[serde(default)]
    pub last_drinking_duel_day: u32,
    #[serde(default)]
    pub rumor_fame_bonus: i32,
}

impl TeahouseState {
    pub fn push_hook(&mut self, mut hook: EavesdropHook) -> EavesdropHook {
        self.next_hook_id = self.next_hook_id.saturating_add(1);
        hook.id = self.next_hook_id;
        self.hooks.push(hook.clone());
        if self.hooks.len() > 12 {
            self.hooks.remove(0);
        }
        hook
    }

    pub fn active_drink_label(&self) -> String {
        self.active_drink
            .map(|d| d.short_badge().to_string())
            .unwrap_or_default()
    }
}

/// True if a furniture def ID can be kicked or hurled in a *Dragon Inn* tavern brawl.
pub fn is_hurlable_tavern_prop(def_id: &str) -> bool {
    matches!(
        def_id,
        "tavern_stool" | "clay_wine_jar" | "tea_table" | "street_lantern" | "wine_cellar_rack"
    )
}

/// Tick down active regional tea/wine buff once per turn (called from `tick_homestead_and_chores`).
pub fn tick_teahouse_drink(world: &mut World) {
    let faded = {
        let Some(mut ts) = world.get_resource_mut::<TeahouseState>() else {
            return;
        };
        if ts.drink_turns_left == 0 {
            return;
        }
        ts.drink_turns_left = ts.drink_turns_left.saturating_sub(1);
        if ts.drink_turns_left == 0 {
            ts.active_drink.take()
        } else {
            None
        }
    };
    if let Some(drink) = faded {
        push_log(
            world,
            format!("The lingering warmth of {} fades away.", drink.label()),
        );
    }
}

/// Skill XP bonus percent from active teahouse drink (`+25` for Longjing Tea).
pub fn active_drink_xp_bonus_pct(world: &World, actor: Entity) -> i32 {
    if world.get::<DirectPlayerControl>(actor).is_none() {
        return 0;
    }
    match world
        .get_resource::<TeahouseState>()
        .and_then(|t| t.active_drink)
    {
        Some(TeahouseDrink::LongjingTea) => 25,
        _ => 0,
    }
}

/// Melee brawl damage bonus from active teahouse drink (`+3` for Scorching Sorghum).
pub fn active_drink_melee_bonus(world: &World, actor: Entity) -> i32 {
    if world.get::<DirectPlayerControl>(actor).is_none() {
        return 0;
    }
    match world
        .get_resource::<TeahouseState>()
        .and_then(|t| t.active_drink)
    {
        Some(TeahouseDrink::ScorchingSorghum) => 3,
        _ => 0,
    }
}

/// Meditation Qi regen bonus from active teahouse drink (`+2` for Bamboo Leaf Green).
pub fn active_drink_meditate_qi_bonus(world: &World, actor: Entity) -> i32 {
    if world.get::<DirectPlayerControl>(actor).is_none() {
        return 0;
    }
    match world
        .get_resource::<TeahouseState>()
        .and_then(|t| t.active_drink)
    {
        Some(TeahouseDrink::BambooLeafGreen) => 2,
        _ => 0,
    }
}

fn current_day(world: &World) -> u32 {
    (world.resource::<GameTime>().ticks / TICKS_PER_DAY + 1) as u32
}

fn push_rumor(world: &mut World, base_deed: String, rendered: String) {
    let day = current_day(world);
    let mut ws = world.resource_mut::<WorldState>();
    ws.push_rumor(RumorEntry {
        day,
        distortion: 0,
        base_deed,
        rendered,
    });
}

fn build_eavesdrop_hook(world: &mut World, force_legend: bool) -> EavesdropHook {
    let day = current_day(world);
    let roll = world.resource_mut::<SimRng>().range_inclusive(0, 3);
    // Live world briefing hooks take priority over generic fallback whispers when active.
    if !force_legend {
        if roll == 0
            && let Some(warrant) = world
                .get_resource::<crate::mortal_empire::MortalEmpireState>()
                .and_then(|e| e.active_jinyiwei_warrant.clone())
        {
            return world.resource_mut::<TeahouseState>().push_hook(EavesdropHook {
                id: 0,
                kind: EavesdropHookKind::SectScandal,
                title: format!("Jinyiwei Warrant: {}", warrant.target_name),
                detail: format!(
                    "Dragon-Guard riders pin a crimson warrant at {} ({}, {}) for '{}'. Reward: {}c.",
                    warrant.target_site, warrant.x, warrant.y, warrant.charge, warrant.reward_copper
                ),
                day_heard: day,
                target_coord: Some((warrant.x, warrant.y)),
                resolved: false,
            });
        }
        if roll == 1
            && let Some(fest) = crate::festivals::active_festival(world)
        {
            return world.resource_mut::<TeahouseState>().push_hook(EavesdropHook {
                id: 0,
                kind: EavesdropHookKind::SecretRealmOmen,
                title: format!("{} Buzz", fest.short_badge()),
                detail: format!(
                    "Lantern-lit stalls bustle for {}. {}",
                    fest.label(),
                    fest.summary()
                ),
                day_heard: day,
                target_coord: None,
                resolved: false,
            });
        }
        if roll == 2
            && let Some(feud) = world
                .get_resource::<crate::jianghu_code::JianghuCodeState>()
                .and_then(|jc| jc.blood_feuds.iter().find(|f| !f.resolved).cloned())
        {
            return world.resource_mut::<TeahouseState>().push_hook(EavesdropHook {
                id: 0,
                kind: EavesdropHookKind::BanditAmbush,
                title: format!("Blood Feud: {}", feud.avenger_name),
                detail: format!(
                    "A pale stranger asks after the killer of {}. Keep steel close on the road.",
                    feud.slain_kin
                ),
                day_heard: day,
                target_coord: None,
                resolved: false,
            });
        }
        if roll == 3
            && world
                .get_resource::<crate::lore_codex::LoreCodexState>()
                .is_some_and(|lc| !lc.discovered_myth_ids.is_empty())
            && let Some(spec) = crate::manuals::MANUAL_SETS.iter().find(|sp| {
                !world
                    .get_resource::<crate::manuals::ManualFragmentState>()
                    .is_some_and(|ms| ms.completed_sets.iter().any(|c| c == sp.id))
            })
        {
            return world.resource_mut::<TeahouseState>().push_hook(EavesdropHook {
                id: 0,
                kind: EavesdropHookKind::StolenManual,
                title: format!("Myth & Manual: {}", spec.name),
                detail: format!(
                    "A grey-robed scholar ties your uncovered ancient steles to missing fragments of {}.",
                    spec.name
                ),
                day_heard: day,
                target_coord: None,
                resolved: false,
            });
        }
    }
    let kind = if force_legend {
        if roll % 2 == 0 {
            EavesdropHookKind::SecretRealmOmen
        } else {
            EavesdropHookKind::StolenManual
        }
    } else {
        match roll {
            0 => EavesdropHookKind::BanditAmbush,
            1 => EavesdropHookKind::StolenManual,
            2 => EavesdropHookKind::SecretRealmOmen,
            _ => EavesdropHookKind::SectScandal,
        }
    };

    let (title, detail, target_coord) = {
        let mut ws = world.resource_mut::<WorldState>();
        match kind {
            EavesdropHookKind::BanditAmbush => {
                if let Some(site) = ws
                    .sites
                    .iter_mut()
                    .find(|s| matches!(s.kind, SiteKind::BanditFortress))
                {
                    site.discovered = true;
                    let coord = (site.x, site.y);
                    let name = site.name.clone();
                    (
                        format!("Ambush Near {name}"),
                        format!("Caravan guards whisper that raiders from {name} ({}, {}) plot a midnight strike.", coord.0, coord.1),
                        Some(coord),
                    )
                } else {
                    (
                        "Crossroads Bandit Whisper".to_string(),
                        "A scarred courier muttered that Black Wind scouts watch the eastern bridge tonight.".to_string(),
                        None,
                    )
                }
            }
            EavesdropHookKind::StolenManual => {
                let idx = ws
                    .sites
                    .iter()
                    .position(|s| matches!(s.kind, SiteKind::MarketTown | SiteKind::Village) && !s.discovered)
                    .or_else(|| ws.sites.iter().position(|s| matches!(s.kind, SiteKind::MarketTown | SiteKind::Village)));
                if let Some(i) = idx {
                    let site = &mut ws.sites[i];
                    site.discovered = true;
                    let coord = (site.x, site.y);
                    let name = site.name.clone();
                    (
                        format!("Stolen Slip at {name}"),
                        format!("A bragging Young Master dropped hints of a stolen jade manual hidden near {name} ({}, {}).", coord.0, coord.1),
                        Some(coord),
                    )
                } else {
                    (
                        "Lost Sword Manual Rumor".to_string(),
                        "Two robed drifters argued over a half-burned manual pawned under the canal lantern.".to_string(),
                        None,
                    )
                }
            }
            EavesdropHookKind::SecretRealmOmen => {
                let idx = ws
                    .sites
                    .iter()
                    .position(|s| matches!(s.kind, SiteKind::SecretRealm | SiteKind::Wilds) && !s.discovered)
                    .or_else(|| ws.sites.iter().position(|s| matches!(s.kind, SiteKind::SecretRealm | SiteKind::Wilds)));
                if let Some(i) = idx {
                    let site = &mut ws.sites[i];
                    site.discovered = true;
                    let coord = (site.x, site.y);
                    let name = site.name.clone();
                    (
                        format!("Omen at {name}"),
                        format!("Old Daoists saw crimson aurora rise above {name} ({}, {}). The seal is thinning!", coord.0, coord.1),
                        Some(coord),
                    )
                } else {
                    (
                        "Mist-Veiled Grotto Omen".to_string(),
                        "Fishermen heard bronze bells ringing beneath an untouched mountain mist.".to_string(),
                        None,
                    )
                }
            }
            EavesdropHookKind::SectScandal => {
                let fname = ws
                    .factions
                    .keys()
                    .next()
                    .cloned()
                    .unwrap_or_else(|| "Azure Cloud Sect".to_string());
                let pretty = fname.replace('_', " ");
                (
                    format!("Scandal in {pretty}"),
                    format!("A tipsy steward spilled that an elder of {pretty} secretly wagered sect pills at the inn."),
                    None,
                )
            }
        }
    };

    let hook = EavesdropHook {
        id: 0,
        kind,
        title,
        detail,
        day_heard: day,
        target_coord,
        resolved: false,
    };
    world.resource_mut::<TeahouseState>().push_hook(hook)
}

fn near_teahouse_prop(world: &World, ppos: GridPos, radius: i32) -> bool {
    world.iter_entities().any(|er| {
        er.get::<GridPos>()
            .is_some_and(|p| p.chebyshev(ppos) <= radius)
            && er.get::<PlacedFurniture>().is_some_and(|pf| {
                matches!(
                    pf.def_id.as_str(),
                    "teahouse_rumor_table" | "tea_table" | "storyteller_drum_stand"
                )
            })
    })
}

fn find_teahouse_target_pos(world: &World, sid: u64) -> Option<(Entity, GridPos)> {
    world.iter_entities().find_map(|er| {
        let s = er.get::<StableId>()?;
        if s.0 != sid || er.get::<Dead>().is_some() {
            return None;
        }
        Some((er.id(), er.get::<GridPos>().copied()?))
    })
}

impl Simulation {
    pub fn teahouse(&self) -> &TeahouseState {
        self.world().resource::<TeahouseState>()
    }

    /// 1. Sit, Sip & Eavesdrop (*Tingfeng*) at a teahouse table or beside an innkeeper.
    pub fn order_teahouse_drink_and_eavesdrop(
        &mut self,
        table_sid: u64,
        drink: TeahouseDrink,
        record: bool,
    ) -> Result<String, String> {
        if self.in_overworld_map() {
            return Err("Step inside a town teahouse first.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let (_te, tpos) = find_teahouse_target_pos(self.world(), table_sid)
            .ok_or("That teahouse table is out of reach.")?;
        if ppos.chebyshev(tpos) > 2 {
            return Err("Move closer to the teahouse table to sit and sip.".to_string());
        }

        let cost = drink.cost_copper();
        let paid = self
            .world_mut()
            .get_mut::<Wallet>(player)
            .is_some_and(|mut w| w.pay_copper_value(cost));
        if !paid {
            return Err(format!("{} costs {} copper.", drink.label(), cost));
        }

        let day = current_day(self.world());
        {
            let mut ts = self.world_mut().resource_mut::<TeahouseState>();
            ts.active_drink = Some(drink);
            ts.drink_turns_left = drink.duration_turns();
            ts.last_eavesdrop_day = day;
        }

        match drink {
            TeahouseDrink::LongjingTea => {
                if let Some(mut ps) = self.world_mut().get_mut::<PersonaStats>(player) {
                    ps.sanity = ps.sanity.saturating_add(3).min(100);
                }
            }
            TeahouseDrink::BambooLeafGreen => {
                if let Some(mut qi) = self.world_mut().get_mut::<Qi>(player) {
                    qi.current = qi.current.saturating_add(8).min(qi.max);
                }
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    cult.heart_demon = cult.heart_demon.saturating_sub(6);
                }
            }
            TeahouseDrink::ScorchingSorghum => {
                if let Some(mut hp) = self.world_mut().get_mut::<Health>(player) {
                    hp.current = hp.current.saturating_add(2).min(hp.max);
                }
                if let Some(mut ps) = self.world_mut().get_mut::<PersonaStats>(player) {
                    ps.intoxication = ps.intoxication.saturating_add(16).min(100);
                }
            }
        }

        // Festival toast bonus while a seasonal calendar festival is active.
        let active_fest = crate::festivals::active_festival(self.world());
        if active_fest.is_some() {
            if let Some(mut qi) = self.world_mut().get_mut::<Qi>(player) {
                qi.current = qi.current.saturating_add(4).min(qi.max);
            }
            if let Some(mut ps) = self.world_mut().get_mut::<PersonaStats>(player) {
                ps.sanity = ps.sanity.saturating_add(3).min(100);
            }
        }

        // Share a round with any living sworn companions within Chebyshev 6.
        let player_sid = self.world().get::<StableId>(player).map_or(0, |s| s.0);
        let comp_targets: Vec<(Entity, GridPos)> = self
            .world()
            .iter_entities()
            .filter_map(|er| {
                if er.get::<Dead>().is_some()
                    || !er.get::<Companion>().is_some_and(|c| c.leader == player_sid)
                {
                    return None;
                }
                let cp = er.get::<GridPos>().copied()?;
                (cp.chebyshev(ppos) <= 6).then_some((er.id(), cp))
            })
            .collect();
        if !comp_targets.is_empty() {
            for &(ce, _) in &comp_targets {
                match drink {
                    TeahouseDrink::LongjingTea => {
                        crate::companions::grant_companion_xp(self.world_mut(), ce, 12);
                    }
                    TeahouseDrink::BambooLeafGreen => {
                        if let Some(mut qi) = self.world_mut().get_mut::<Qi>(ce) {
                            qi.current = qi.current.saturating_add(6).min(qi.max);
                        }
                    }
                    TeahouseDrink::ScorchingSorghum => {
                        if let Some(mut hp) = self.world_mut().get_mut::<Health>(ce) {
                            hp.current = hp.current.saturating_add(6).min(hp.max);
                        }
                    }
                }
            }
            let banter = match drink {
                TeahouseDrink::LongjingTea => "Fine leaves! My mind feels clearer.",
                TeahouseDrink::BambooLeafGreen => "Smooth as bamboo rain!",
                TeahouseDrink::ScorchingSorghum => "To the Jianghu!",
            };
            self.world_mut()
                .resource_mut::<ScenePopupQueue>()
                .push_floating(comp_targets[0].1, banter, "buff");
        }

        let hook = build_eavesdrop_hook(self.world_mut(), false);
        let nearby_patrons: Vec<GridPos> = self
            .world()
            .iter_entities()
            .filter_map(|er| {
                if er.id() == player || er.get::<Dead>().is_some() || er.contains::<HostileAi>() {
                    return None;
                }
                if !er.contains::<CreatureKind>() {
                    return None;
                }
                let pos = er.get::<GridPos>().copied()?;
                (pos.chebyshev(tpos) <= 5).then_some(pos)
            })
            .take(2)
            .collect();

        {
            let mut pq = self.world_mut().resource_mut::<ScenePopupQueue>();
            if let Some(&pos0) = nearby_patrons.first() {
                pq.push_floating(pos0, format!("\"{}...\"", hook.title), "info");
            } else {
                pq.push_floating(tpos, format!("Overheard: {}", hook.title), "info");
            }
            if let Some(&pos1) = nearby_patrons.get(1) {
                pq.push_floating(pos1, "Lower your voice...", "info");
            }
            pq.push_floating(ppos, drink.short_badge().to_string(), "buff");
            pq.push_toast(format!("Overheard: {}", hook.title), "info");
        }

        if record {
            let act = match drink {
                TeahouseDrink::LongjingTea => crate::furniture::FurnitureAction::SipLongjingTea,
                TeahouseDrink::BambooLeafGreen => crate::furniture::FurnitureAction::SipBambooWine,
                TeahouseDrink::ScorchingSorghum => crate::furniture::FurnitureAction::SipSorghumLiquor,
            };
            self.push_replay(ReplayCommand::FurnitureAct {
                target: table_sid,
                act,
            });
        }

        let fest_note = active_fest
            .map(|f| format!(" [{} Toast: +4 Qi, +3 Sanity]", f.short_badge()))
            .unwrap_or_default();
        let comp_note = if comp_targets.is_empty() {
            String::new()
        } else {
            format!(" Shared a round with {} companion(s).", comp_targets.len())
        };
        let msg = format!(
            "You sip {} (-{}c, {}).{fest_note}{comp_note} While listening over the rain, you overhear: {} {}",
            drink.label(),
            cost,
            drink.short_badge(),
            hook.title,
            hook.detail
        );
        push_log(self.world_mut(), msg.clone());
        crate::tutorial::tick_tutorial(self.world_mut());
        Ok(msg)
    }

    /// 2. Tavern Drinking Duel (*Doujiu*): Qi-vaporizing fingertip check against a patron.
    pub fn challenge_drinking_duel(
        &mut self,
        target_sid: u64,
        record: bool,
    ) -> Result<String, String> {
        self.challenge_drinking_duel_inner(target_sid, record)
    }

    pub(crate) fn challenge_drinking_duel_inner(
        &mut self,
        target_sid: u64,
        record: bool,
    ) -> Result<String, String> {
        if self.in_overworld_map() {
            return Err("Enter a town teahouse to challenge patrons.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let psid = self.world().get::<StableId>(player).copied().ok_or("Missing player ID.")?;

        // Target can be a neutral NPC directly, or a table (picks nearest neutral patron within 6).
        let rival_opt = self
            .world()
            .iter_entities()
            .find_map(|er| {
                let s = er.get::<StableId>()?;
                (s.0 == target_sid
                    && er.id() != player
                    && er.get::<Dead>().is_none()
                    && er.contains::<CreatureKind>()
                    && !er.contains::<HostileAi>())
                .then_some((er.id(), *s, er.get::<GridPos>().copied()?))
            })
            .filter(|(_, _, rp)| rp.chebyshev(ppos) <= 4)
            .or_else(|| {
                if !near_teahouse_prop(self.world(), ppos, 4) {
                    return None;
                }
                self.world()
                    .iter_entities()
                    .filter_map(|er| {
                        if er.id() == player
                            || er.get::<Dead>().is_some()
                            || er.contains::<HostileAi>()
                            || !er.contains::<CreatureKind>()
                        {
                            return None;
                        }
                        let s = er.get::<StableId>().copied()?;
                        let rp = er.get::<GridPos>().copied()?;
                        (rp.chebyshev(ppos) <= 6).then_some((er.id(), s, rp))
                    })
                    .min_by_key(|(_, _, rp)| rp.chebyshev(ppos))
            });

        let Some((rival, rsid, rpos)) = rival_opt else {
            return Err("There is no seated patron nearby to challenge to a drinking duel.".to_string());
        };
        let rname = self
            .world()
            .get::<DisplayName>(rival)
            .map_or_else(|| "the patron".to_string(), |d| d.0.clone());

        let wager = 5u64;
        let paid = self
            .world_mut()
            .get_mut::<Wallet>(player)
            .is_some_and(|mut w| w.pay_copper_value(wager));
        if !paid {
            return Err("A tavern drinking duel requires a 5 copper wager.".to_string());
        }

        let p_con = self
            .world()
            .get::<PersonaStats>(player)
            .map_or(50, |s| s.constitution as i32);
        let p_qi = self.world().get::<Qi>(player).map_or(0, |q| q.max);
        let sorghum_bonus = if self.teahouse().active_drink == Some(TeahouseDrink::ScorchingSorghum) {
            6
        } else {
            0
        };
        let r_con = self
            .world()
            .get::<PersonaStats>(rival)
            .map_or(45, |s| s.constitution as i32);
        let r_realm_tier = self
            .world()
            .get::<Cultivation>(rival)
            .map_or(0, |c| {
                self.content()
                    .realms
                    .iter()
                    .position(|r| r.1.id == c.realm)
                    .unwrap_or(0) as i32
            });

        let (p_roll, r_roll) = {
            let mut rng = self.world_mut().resource_mut::<SimRng>();
            (rng.range_inclusive(1, 20), rng.range_inclusive(1, 20))
        };
        let p_score = p_con + (p_qi / 3) + sorghum_bonus + p_roll;
        let r_score = r_con + (r_realm_tier * 8) + r_roll;
        let won = p_score >= r_score;
        let day = current_day(self.world());

        if let Some(mut ps) = self.world_mut().get_mut::<PersonaStats>(player) {
            ps.intoxication = ps.intoxication.saturating_add(14).min(100);
        }
        practice(self.world_mut(), player, SkillId::DrunkenSway, 5);

        let msg = if won {
            if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                w.receive_copper_value(12);
            }
            {
                let mut ts = self.world_mut().resource_mut::<TeahouseState>();
                ts.drinking_duels_won = ts.drinking_duels_won.saturating_add(1);
                ts.rumor_fame_bonus += 3;
                ts.last_drinking_duel_day = day;
            }
            self.remember(rsid, psid, "lost a qi-vaporizing drinking duel", 8, false);
            let hook = build_eavesdrop_hook(self.world_mut(), false);
            let mut pq = self.world_mut().resource_mut::<ScenePopupQueue>();
            pq.push_floating(ppos, "Qi steams from fingertips! WIN!", "buff");
            pq.push_floating(rpos, "I concede... take this rumor!", "info");
            pq.push_toast(format!("Drinking Duel Won! +7c net & {}", hook.title), "success");
            format!(
                "You force liquor-mist straight out your fingertips ({p_score} vs {r_score}) and outdrink {rname}! Won +12c (+7c net, +8 opinion) and pried loose a secret: {}",
                hook.title
            )
        } else {
            {
                let mut ts = self.world_mut().resource_mut::<TeahouseState>();
                ts.active_drink = Some(TeahouseDrink::ScorchingSorghum);
                ts.drink_turns_left = ts.drink_turns_left.max(40);
                ts.last_drinking_duel_day = day;
            }
            self.remember(rsid, psid, "shared a roaring drinking match", 2, false);
            let mut pq = self.world_mut().resource_mut::<ScenePopupQueue>();
            pq.push_floating(rpos, "Hah! Outdrunk by half a jar!", "info");
            pq.push_floating(ppos, "Hic! Room is spinning...", "damage");
            pq.push_toast(format!("Outdrunk by {rname}! (+3 Brawl ATK)", ), "warn");
            format!(
                "{rname} slams the last bowl down ahead of you ({p_score} vs {r_score})! Lost 5c, gained +2 camaraderie and 40 turns of fiery liquor vigor."
            )
        };

        if record {
            self.push_replay(ReplayCommand::DrinkingDuel { target: target_sid });
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// 3. *Dragon Inn* Improvised Furniture Brawl: kick or hurl stool, wine jar, table, or lantern.
    pub fn hurl_tavern_furniture(&mut self, furn_sid: u64, record: bool) -> Result<String, String> {
        if self.in_overworld_map() {
            return Err("No tavern furniture here to hurl.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let (fe, fpos, pf) = self
            .world()
            .iter_entities()
            .find_map(|er| {
                let s = er.get::<StableId>()?;
                if s.0 != furn_sid {
                    return None;
                }
                let p = er.get::<GridPos>().copied()?;
                let f = er.get::<PlacedFurniture>().cloned()?;
                Some((er.id(), p, f))
            })
            .ok_or("That prop is no longer there.")?;
        if !is_hurlable_tavern_prop(&pf.def_id) {
            return Err("That fixture is bolted down too tightly to kick or hurl.".to_string());
        }
        if ppos.chebyshev(fpos) > 1 {
            return Err("Step beside the prop to kick or hurl it.".to_string());
        }

        let dir = if fpos != ppos {
            Direction::toward(ppos, fpos).unwrap_or(Direction::E)
        } else {
            let foe = self
                .world()
                .iter_entities()
                .filter_map(|er| {
                    if er.id() == player || er.get::<Dead>().is_some() || !er.contains::<CreatureKind>() {
                        return None;
                    }
                    let pos = er.get::<GridPos>().copied()?;
                    let d = ppos.chebyshev(pos);
                    (1..=4).contains(&d).then_some((er.contains::<HostileAi>(), d, pos))
                })
                .min_by_key(|(hostile, d, _)| (!*hostile, *d))
                .map(|(_, _, pos)| pos);
            foe.and_then(|tp| Direction::toward(ppos, tp))
                .unwrap_or(Direction::E)
        };

        let mut cur = fpos;
        let mut hit_creature: Option<Entity> = None;
        for _ in 0..3 {
            let next = cur.step(dir);
            if !self.tile_map().is_walkable(next) {
                break;
            }
            let creature_here = self.world().iter_entities().find_map(|er| {
                (er.id() != player
                    && er.get::<Dead>().is_none()
                    && er.contains::<Health>()
                    && er.contains::<CreatureKind>()
                    && er.get::<GridPos>().copied() == Some(next))
                .then_some(er.id())
            });
            if let Some(ve) = creature_here {
                cur = next;
                hit_creature = Some(ve);
                break;
            }
            let blocked_by_furn = self.world().iter_entities().any(|er| {
                er.id() != fe
                    && er.get::<GridPos>().copied() == Some(next)
                    && er.get::<PlacedFurniture>().is_some_and(|opf| {
                        self.content()
                            .furniture
                            .get(&opf.def_id)
                            .is_some_and(|d| d.blocks_movement)
                    })
            });
            if blocked_by_furn {
                break;
            }
            cur = next;
        }
        let land = cur;
        let is_jar = matches!(pf.def_id.as_str(), "clay_wine_jar" | "wine_cellar_rack");
        let is_lantern = pf.def_id == "street_lantern";
        let impact_key = if is_jar { "jar_shatter" } else { "stool_crash" };
        let fname = self
            .world()
            .get::<DisplayName>(fe)
            .map_or_else(|| pf.def_id.clone(), |d| d.0.clone());

        {
            let mut pq = self.world_mut().resource_mut::<ScenePopupQueue>();
            pq.push_vfx(VfxEvent::Slide {
                entity_sid: furn_sid,
                from_x: fpos.x,
                from_y: fpos.y,
                to_x: land.x,
                to_y: land.y,
                impact: impact_key.to_string(),
            });
            pq.push_vfx(VfxEvent::CameraPulse {
                shake_px: 4,
                duration_ms: 140,
                flash_slot: 0,
            });
        }

        let mut hit_note = String::new();
        if let Some(victim) = hit_creature {
            let p_atk = self
                .world()
                .get::<Combat>(player)
                .map_or(4, |c| (c.damage.min + c.damage.max) / 2);
            let base = if matches!(pf.def_id.as_str(), "tea_table" | "wine_cellar_rack") {
                14
            } else {
                10
            };
            let dmg = base + p_atk / 2;
            let vname = self
                .world()
                .get::<DisplayName>(victim)
                .map_or_else(|| "a brawler".to_string(), |d| d.0.clone());
            crate::systems::handle_damage(self.world_mut(), victim, Some(player), dmg);
            if self.world().get::<Dead>(victim).is_none() {
                if let Some(mut st) = self.world_mut().get_mut::<CombatStatus>(victim) {
                    st.stunned_turns = st.stunned_turns.saturating_add(1);
                } else {
                    self.world_mut().entity_mut(victim).insert(CombatStatus {
                        stunned_turns: 1,
                        ..Default::default()
                    });
                }
                if self.world().get::<Companion>(victim).is_none()
                    && self.world().get::<NeutralAi>(victim).is_some()
                {
                    self.world_mut()
                        .entity_mut(victim)
                        .remove::<NeutralAi>()
                        .insert(HostileAi);
                }
            }
            self.world_mut()
                .resource_mut::<ScenePopupQueue>()
                .push_floating(land, format!("-{dmg} CRASH! STUN!"), "damage");
            hit_note = format!(" It smashes into {vname} for {dmg} dmg and stuns them!");
        }

        let mut chain_note = String::new();
        if is_jar {
            if self.world().get_entity(fe).is_ok() {
                let _ = self.world_mut().despawn(fe);
            }
            let mut saw_fire = false;
            let mut splash_cells = Vec::with_capacity(9);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let sp = GridPos::new(land.x + dx, land.y + dy);
                    if self.world().resource::<TileMap>().is_walkable(sp) {
                        if self
                            .world()
                            .resource::<SurfaceMap>()
                            .get(sp)
                            .is_some_and(|c| c.kind == SurfaceKind::Fire)
                        {
                            saw_fire = true;
                        }
                        splash_cells.push(sp);
                    }
                }
            }
            for sp in &splash_cells {
                place_surface(self.world_mut(), *sp, SurfaceKind::AlcoholSpill, Some(14));
            }
            self.world_mut()
                .resource_mut::<ScenePopupQueue>()
                .push_floating(land, "WINE SPLASH!", "info");
            if saw_fire {
                let bonus = react_element_at(self.world_mut(), land, Element::Fire);
                chain_note = format!(" Spirit wine meets open flame and roars ablaze (+{bonus} ignition)!");
            } else {
                chain_note = " Earthenware shatters into a 3x3 flammable wine spill!".to_string();
            }
        } else if is_lantern {
            if self.world().get_entity(fe).is_ok() {
                let _ = self.world_mut().despawn(fe);
            }
            let had_alcohol = self
                .world()
                .resource::<SurfaceMap>()
                .get(land)
                .is_some_and(|c| c.kind == SurfaceKind::AlcoholSpill)
                || Direction::ALL.into_iter().any(|d| {
                    self.world()
                        .resource::<SurfaceMap>()
                        .get(land.step(d))
                        .is_some_and(|c| c.kind == SurfaceKind::AlcoholSpill)
                });
            let bonus = react_element_at(self.world_mut(), land, Element::Fire);
            if had_alcohol {
                self.world_mut()
                    .resource_mut::<ScenePopupQueue>()
                    .push_floating(land, "TAVERN ABLAZE!", "damage");
                if let Some(victim) = hit_creature
                    && self.world().get::<Dead>(victim).is_none()
                    && bonus > 0
                {
                    crate::systems::handle_damage(self.world_mut(), victim, Some(player), bonus);
                }
                chain_note = format!(" The shattered lantern ignites the wine spill into a roaring inferno (+{bonus} fire)!");
            } else {
                chain_note = " Oil from the shattered lantern sparks across the floor!".to_string();
            }
        } else if land != fpos && hit_creature.is_none() && self.world().get_entity(fe).is_ok() {
            self.world_mut().entity_mut(fe).insert(land);
        }

        self.world_mut().resource_mut::<TeahouseState>().furniture_hurled += 1;
        crate::systems::invalidate_all_viewsheds(self.world_mut());
        if record {
            self.push_replay(ReplayCommand::FurnitureAct {
                target: furn_sid,
                act: crate::furniture::FurnitureAction::HurlFurniture,
            });
        }
        let msg = format!("You kick the {fname} across the tavern!{hit_note}{chain_note}");
        push_log(self.world_mut(), msg.clone());
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_MARTIAL_CHOREOGRAPHY);
        Ok(msg)
    }

    /// 4. Live Storyteller (*Shuoshu*): Listen to serialized chapters, tip to steer rumors, or ask legends.
    pub fn storyteller_action(
        &mut self,
        target_sid: u64,
        act: StorytellerAction,
        record: bool,
    ) -> Result<String, String> {
        self.storyteller_action_inner(target_sid, act, record)
    }

    pub(crate) fn storyteller_action_inner(
        &mut self,
        target_sid: u64,
        act: StorytellerAction,
        record: bool,
    ) -> Result<String, String> {
        if self.in_overworld_map() {
            return Err("Visit a teahouse storyteller first.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let (_te, tpos) = find_teahouse_target_pos(self.world(), target_sid)
            .ok_or("The storyteller is not here.")?;
        if ppos.chebyshev(tpos) > 3 {
            return Err("Move closer to the storyteller's drum stand.".to_string());
        }

        self.world_mut()
            .resource_mut::<ScenePopupQueue>()
            .push_vfx(VfxEvent::CellBurst {
                cx: tpos.x,
                cy: tpos.y,
                cells: vec![(tpos.x, tpos.y)],
                motif: "clapper_ripple".to_string(),
                color_slot: 29,
                shockwave: false,
            });

        let hero_name = self
            .world()
            .get::<DisplayName>(player)
            .map_or_else(|| "a nameless blade".to_string(), |d| d.0.clone());
        let day = current_day(self.world());

        let msg = match act {
            StorytellerAction::Listen => {
                let (chapters, first_today) = {
                    let mut ts = self.world_mut().resource_mut::<TeahouseState>();
                    ts.chapters_heard = ts.chapters_heard.saturating_add(1);
                    let first = ts.last_storyteller_day != day;
                    ts.last_storyteller_day = day;
                    (ts.chapters_heard, first)
                };
                let latest_rumor = self
                    .world()
                    .resource::<WorldState>()
                    .rumors
                    .last()
                    .map(|r| r.rendered.clone());
                let latest_chron = self
                    .world()
                    .resource::<WorldState>()
                    .chronicles
                    .last()
                    .map(|c| c.text.clone());
                let latest_hook = self
                    .world()
                    .resource::<TeahouseState>()
                    .hooks
                    .last()
                    .map(|h| h.detail.clone());

                let (ch_title, lines) = if let Some(rumor) = latest_rumor {
                    (
                        "Tall Tales of the Rainy Crossing".to_string(),
                        vec![
                            format!("The rosewood clapper rings twice. \"Friends, hear of {hero_name} and tonight's storm!\""),
                            rumor,
                            latest_hook.unwrap_or_else(|| "Every bowl in the tavern goes silent as the drum rolls softly.".to_string()),
                        ],
                    )
                } else if let Some(ch) = latest_chron {
                    (
                        "Echoes of the Jianghu Chronicle".to_string(),
                        vec![
                            "\"Clack! Before the lantern oil burns dry, remember what shook the provinces:\"".to_string(),
                            ch,
                            latest_hook.unwrap_or_else(|| "\"Who among you will write the next chapter?\" the old scholar grins.".to_string()),
                        ],
                    )
                } else {
                    (
                        "The Lantern Beneath the Rain".to_string(),
                        vec![
                            "\"Clack! On a night like this, three blades met beneath Willow Bridge without spilling a drop of tea.\"".to_string(),
                            format!("\"Even now, travelers whisper that {hero_name} carries a destiny yet unwritten.\""),
                            latest_hook.unwrap_or_else(|| "\"Tip a handful of silver if you want your name carved into tomorrow's ballad!\"".to_string()),
                        ],
                    )
                };

                if first_today {
                    if let Some(mut ps) = self.world_mut().get_mut::<PersonaStats>(player) {
                        ps.sanity = ps.sanity.saturating_add(2).min(100);
                    }
                    practice(self.world_mut(), player, SkillId::HeartCalm, 4);
                }

                self.world_mut()
                    .resource_mut::<ScenePopupQueue>()
                    .push_scene(ScenePopupData {
                        kind: "storyteller_chapter".to_string(),
                        icon: "scroll".to_string(),
                        title: format!("Chapter {chapters}: {ch_title}"),
                        subtitle: "Live Storyteller (Shuoshu)".to_string(),
                        flavor: "Clack! Listen well, guests of the rainy inn...".to_string(),
                        lines,
                        badges: if first_today {
                            vec!["Shuoshu Tale".to_string(), "+4 Heart Calm XP".to_string(), "+2 Sanity".to_string()]
                        } else {
                            vec!["Shuoshu Tale".to_string(), "Serialized Chapter".to_string()]
                        },
                    });

                format!("You listen to Chapter {chapters} ({ch_title}) at the storyteller's drum stand.")
            }
            StorytellerAction::TipPraiseSelf => {
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.pay_copper_value(15));
                if !paid {
                    return Err("Tipping the storyteller to spread your fame costs 15 copper.".to_string());
                }
                let rendered = format!(
                    "Teahouse ballads hail {hero_name} as a peerless blade who calmed a storm with one sip of wine!"
                );
                push_rumor(self.world_mut(), format!("{hero_name} praised at inn"), rendered);
                self.world_mut().resource_mut::<TeahouseState>().rumor_fame_bonus += 5;
                crate::social::add_reputation(self.world_mut(), "villagers", 6);
                let mut pq = self.world_mut().resource_mut::<ScenePopupQueue>();
                pq.push_floating(tpos, "+Fame! Tale spreads!", "buff");
                pq.push_toast("Rumor planted: +5 Fame, +6 local standing!", "success");
                format!("You toss 15c onto the drum stand. By dusk, {hero_name}'s name echoes across every teahouse!")
            }
            StorytellerAction::TipSmearRival => {
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.pay_copper_value(15));
                if !paid {
                    return Err("Bribing the storyteller to smear a rival costs 15 copper.".to_string());
                }
                let rival_name = self
                    .world()
                    .get_resource::<crate::nemesis::NemesisBoard>()
                    .and_then(|nb| {
                        nb.records
                            .iter()
                            .find(|n| n.status == crate::nemesis::NemesisStatus::Active)
                            .map(|n| n.name.clone())
                    })
                    .or_else(|| {
                        self.world()
                            .resource::<WorldState>()
                            .factions
                            .keys()
                            .find(|k| *k != "villagers")
                            .map(|k| k.replace('_', " "))
                    })
                    .unwrap_or_else(|| "a boastful Young Master".to_string());
                let rendered = format!(
                    "Guests roar with laughter hearing how {rival_name} tripped over a tavern stool while fleeing a goose!"
                );
                push_rumor(self.world_mut(), format!("{rival_name} mocked at inn"), rendered.clone());
                let hook = EavesdropHook {
                    id: 0,
                    kind: EavesdropHookKind::SectScandal,
                    title: format!("Scandal: {rival_name}"),
                    detail: rendered,
                    day_heard: day,
                    target_coord: None,
                    resolved: false,
                };
                self.world_mut().resource_mut::<TeahouseState>().push_hook(hook);
                let mut pq = self.world_mut().resource_mut::<ScenePopupQueue>();
                pq.push_floating(tpos, "Rival mocked across town!", "info");
                pq.push_toast(format!("Smear spread against {rival_name}!"), "success");
                format!("You slip 15c under the clapper block. Soon the whole inn mocks {rival_name}!")
            }
            StorytellerAction::AskLegend => {
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.pay_copper_value(10));
                if !paid {
                    return Err("Asking the storyteller for a local legend lead costs 10 copper.".to_string());
                }
                let hook = build_eavesdrop_hook(self.world_mut(), true);
                let mut pq = self.world_mut().resource_mut::<ScenePopupQueue>();
                pq.push_floating(tpos, "Legend marked on Atlas!", "buff");
                pq.push_toast(format!("Legend: {}", hook.title), "info");
                format!("For 10c, the storyteller lowers his voice and reveals a lead: {} {}", hook.title, hook.detail)
            }
        };

        if record {
            self.push_replay(ReplayCommand::StorytellerAct {
                target: target_sid,
                act,
            });
        }
        push_log(self.world_mut(), msg.clone());
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_WEATHER_INN_OR_FESTIVAL);
        Ok(msg)
    }
}
