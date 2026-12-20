//! V3.5 Mortal Emperor, Jade Imperial Palace Career, Imperial Dragon-Qi (*Longqi*) & Dynastic Succession Wars.

use crate::components::{Cultivation, DirectPlayerControl, DisplayName, Faction, HostileAi, Wallet};
use crate::content::ContentRegistry;
use crate::sim::{ActiveBiome, Simulation};
use crate::social::Reputation;
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use crate::world_sim::{SiteKind, WorldState};
use bevy_ecs::prelude::{Entity, Resource, World};
use serde::{Deserialize, Serialize};

/// Mortal Dynasty Civil / Scholarly examination & ministry ladder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CivilRank {
    #[default]
    Commoner,
    CountyCandidate,
    ProvincialJuren,
    PalaceJinshi,
    CountyMagistrate,
    ProvincialGovernor,
    SixMinistriesLord,
    DragonGuardCommander,
    GrandChancellor,
}

impl CivilRank {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Commoner => "Commoner Scholar",
            Self::CountyCandidate => "Tongsheng (County Candidate)",
            Self::ProvincialJuren => "Juren (Provincial Laureate)",
            Self::PalaceJinshi => "Jinshi (Palace Scholar)",
            Self::CountyMagistrate => "County Magistrate (7th Grade)",
            Self::ProvincialGovernor => "Provincial Governor (3rd Grade)",
            Self::SixMinistriesLord => "Minister of the Six Boards",
            Self::DragonGuardCommander => "Dragon-Guard Night-Watchman",
            Self::GrandChancellor => "Grand Chancellor (1st Grade)",
        }
    }

    pub const fn next(self) -> Option<Self> {
        match self {
            Self::Commoner => Some(Self::CountyCandidate),
            Self::CountyCandidate => Some(Self::ProvincialJuren),
            Self::ProvincialJuren => Some(Self::PalaceJinshi),
            Self::PalaceJinshi => Some(Self::CountyMagistrate),
            Self::CountyMagistrate => Some(Self::ProvincialGovernor),
            Self::ProvincialGovernor => Some(Self::SixMinistriesLord),
            Self::SixMinistriesLord => Some(Self::DragonGuardCommander),
            Self::DragonGuardCommander => Some(Self::GrandChancellor),
            Self::GrandChancellor => None,
        }
    }

    pub const fn required_insight(self) -> i32 {
        match self {
            Self::Commoner => 0,
            Self::CountyCandidate => 1,
            Self::ProvincialJuren => 2,
            Self::PalaceJinshi => 4,
            Self::CountyMagistrate => 6,
            Self::ProvincialGovernor => 9,
            Self::SixMinistriesLord => 13,
            Self::DragonGuardCommander => 17,
            Self::GrandChancellor => 22,
        }
    }

    pub const fn required_merit(self) -> i32 {
        match self {
            Self::Commoner | Self::CountyCandidate => 0,
            Self::ProvincialJuren => 10,
            Self::PalaceJinshi => 20,
            Self::CountyMagistrate => 35,
            Self::ProvincialGovernor => 55,
            Self::SixMinistriesLord => 75,
            Self::DragonGuardCommander => 95,
            Self::GrandChancellor => 120,
        }
    }

    pub const fn salary_copper(self) -> i32 {
        match self {
            Self::Commoner => 0,
            Self::CountyCandidate => 5,
            Self::ProvincialJuren => 12,
            Self::PalaceJinshi => 24,
            Self::CountyMagistrate => 40,
            Self::ProvincialGovernor => 65,
            Self::SixMinistriesLord => 95,
            Self::DragonGuardCommander => 120,
            Self::GrandChancellor => 180,
        }
    }
}

/// Mortal Dynasty Military commission ladder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MilitaryRank {
    #[default]
    Unenlisted,
    BorderSoldier,
    SquadBannerman,
    GoldenScaleGuard,
    FrontierGeneral,
    GrandMarshal,
    EnfeoffedDuke,
}

impl MilitaryRank {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Unenlisted => "Unenlisted Civilian",
            Self::BorderSoldier => "Border Garrisonsman",
            Self::SquadBannerman => "Banner Centurion",
            Self::GoldenScaleGuard => "Golden-Scale Imperial Guard",
            Self::FrontierGeneral => "Frontier Pacification General",
            Self::GrandMarshal => "Grand Marshal of the Nine Gates",
            Self::EnfeoffedDuke => "Enfeoffed Pillar Duke",
        }
    }

    pub const fn next(self) -> Option<Self> {
        match self {
            Self::Unenlisted => Some(Self::BorderSoldier),
            Self::BorderSoldier => Some(Self::SquadBannerman),
            Self::SquadBannerman => Some(Self::GoldenScaleGuard),
            Self::GoldenScaleGuard => Some(Self::FrontierGeneral),
            Self::FrontierGeneral => Some(Self::GrandMarshal),
            Self::GrandMarshal => Some(Self::EnfeoffedDuke),
            Self::EnfeoffedDuke => None,
        }
    }

    pub const fn required_merit(self) -> i32 {
        match self {
            Self::Unenlisted | Self::BorderSoldier => 0,
            Self::SquadBannerman => 15,
            Self::GoldenScaleGuard => 32,
            Self::FrontierGeneral => 55,
            Self::GrandMarshal => 85,
            Self::EnfeoffedDuke => 120,
        }
    }

    pub const fn formation_cap_bonus(self) -> i32 {
        match self {
            Self::Unenlisted => 0,
            Self::BorderSoldier | Self::SquadBannerman => 1,
            Self::GoldenScaleGuard => 2,
            Self::FrontierGeneral => 4,
            Self::GrandMarshal => 6,
            Self::EnfeoffedDuke => 8,
        }
    }
}

/// Interactive Imperial Palace & Dynastic Intrigue actions (Copy for MenuCommand).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapitalGateChoice {
    PayToll,
    ShowReputation,
    BribeWarden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImperialAction {
    TakeImperialExam,
    EnlistOrPromoteMilitary,
    ToggleWarFormation,
    PoliceRogueCultivators,
    BackPrince(u8),
    CurbEunuchsAndConsorts,
    BecomeStatePreceptor,
    SuppressRebellion,
    UsurpDragonThrone,
    ClearCapitalGate { inner_palace: bool, choice: CapitalGateChoice },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImperialPrince {
    pub id: u8,
    pub name: String,
    pub clique: String,
    pub influence: i32,
    pub backed_by_player: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Resource, Serialize, Deserialize)]
#[serde(default)]
pub struct MortalEmpireState {
    pub dynasty_name: String,
    pub emperor_name: String,
    /// National Dragon Vein & Jade Seal potency (`0..=100`).
    pub dragon_qi: i32,
    pub civil_rank: CivilRank,
    pub military_rank: MilitaryRank,
    pub imperial_merit: i32,
    pub war_formation_active: bool,
    pub is_state_preceptor: bool,
    pub player_is_emperor: bool,
    pub princes: Vec<ImperialPrince>,
    pub eunuch_influence: i32,
    pub consort_influence: i32,
    pub rebellion_unrest: i32,
    pub edicts_log: Vec<String>,
    #[serde(default)]
    pub city_gate_cleared: bool,
    #[serde(default)]
    pub palace_gate_cleared: bool,
}

impl Default for MortalEmpireState {
    fn default() -> Self {
        Self {
            dynasty_name: "Great Qian Dynasty".to_string(),
            emperor_name: "Emperor Chongzhen".to_string(),
            dragon_qi: 82,
            civil_rank: CivilRank::Commoner,
            military_rank: MilitaryRank::Unenlisted,
            imperial_merit: 0,
            war_formation_active: false,
            is_state_preceptor: false,
            player_is_emperor: false,
            princes: vec![
                ImperialPrince {
                    id: 0,
                    name: "Crown Prince Zhu Youjian".to_string(),
                    clique: "Orthodox Six Ministries".to_string(),
                    influence: 52,
                    backed_by_player: false,
                },
                ImperialPrince {
                    id: 1,
                    name: "Prince of Qi Zhu Youke".to_string(),
                    clique: "Northern Frontier Generals".to_string(),
                    influence: 41,
                    backed_by_player: false,
                },
                ImperialPrince {
                    id: 2,
                    name: "Prince of Qin Zhu Youning".to_string(),
                    clique: "Inner Court Eunuchs & Sect Envoys".to_string(),
                    influence: 36,
                    backed_by_player: false,
                },
            ],
            eunuch_influence: 42,
            consort_influence: 38,
            rebellion_unrest: 18,
            edicts_log: vec![
                "Imperial Jade Seal rests atop the Golden Luan Hall; Great Qian Dragon-Qi stands firm.".to_string(),
            ],
            city_gate_cleared: false,
            palace_gate_cleared: false,
        }
    }
}

// `MortalEmpireState` uses `#[derive(Resource)]` above.

impl MortalEmpireState {
    pub fn push_edict(&mut self, msg: String) {
        self.edicts_log.push(msg);
        if self.edicts_log.len() > 14 {
            let drain = self.edicts_log.len() - 14;
            self.edicts_log.drain(..drain);
        }
    }

    pub fn is_court_protected(&self) -> bool {
        self.player_is_emperor
            || self.is_state_preceptor
            || self.civil_rank >= CivilRank::CountyMagistrate
            || self.military_rank >= MilitaryRank::GoldenScaleGuard
    }
}

/// True when the active local map is governed by the Imperial Dragon-Qi Seal.
pub fn is_imperial_site(world: &World) -> bool {
    let biome = world.get_resource::<ActiveBiome>().map_or("", |b| b.0.as_str());
    if biome == "jade_imperial_capital" {
        return true;
    }
    world.get_resource::<WorldState>().is_some_and(|ws| {
        ws.overworld_pos.is_none()
            && ws
                .sites
                .get(ws.current_site as usize)
                .is_some_and(|s| s.kind == SiteKind::ImperialCapital || s.faction == "mortal_imperial_court")
    })
}

/// Extra Qi surcharge inflicted by the Capital's Dragon Vein (*Longqi*) on rogue / hostile cultivators.
pub fn longqi_qi_cost_surcharge(world: &World, actor: Entity, base_cost: i32) -> i32 {
    let Some(emp) = world.get_resource::<MortalEmpireState>() else { return 0 };
    if emp.dragon_qi < 25 || !is_imperial_site(world) {
        return 0;
    }
    if world.get::<Faction>(actor).is_some_and(|f| f.0 == "mortal_imperial_court") {
        return 0;
    }
    let is_player = world.get::<DirectPlayerControl>(actor).is_some();
    if is_player {
        if emp.is_court_protected() {
            return 0;
        }
        let hostile_rep = world
            .get_resource::<Reputation>()
            .is_some_and(|r| r.get("mortal_imperial_court") < 0);
        if !hostile_rep {
            return 0;
        }
        return ((base_cost * emp.dragon_qi) / 100).max(1);
    }
    let hostile_npc = world.get::<HostileAi>(actor).is_some();
    if hostile_npc {
        ((base_cost * emp.dragon_qi) / 100).max(1)
    } else {
        0
    }
}

/// Army War-Formation `(bonus_damage, bonus_armor)` empowered by Imperial Dragon-Qi.
pub fn war_formation_combat_bonus(world: &World, entity: Entity) -> (i32, i32) {
    let Some(emp) = world.get_resource::<MortalEmpireState>() else { return (0, 0) };
    if emp.dragon_qi < 20 {
        return (0, 0);
    }
    let is_imperial_npc = world.get::<Faction>(entity).is_some_and(|f| f.0 == "mortal_imperial_court");
    let player_commanding = world.get::<DirectPlayerControl>(entity).is_some()
        && (emp.war_formation_active || emp.player_is_emperor);
    if is_imperial_npc || player_commanding {
        let rank_boost = if world.get::<DirectPlayerControl>(entity).is_some() {
            emp.military_rank.formation_cap_bonus() / 2
        } else {
            0
        };
        let dmg = 2 + emp.dragon_qi / 25 + rank_boost;
        let arm = 2 + emp.dragon_qi / 35 + rank_boost / 2;
        (dmg, arm)
    } else {
        (0, 0)
    }
}

/// Heaven Karma backlash when slaughtering Imperial Court soldiers / officials protected by Longqi.
pub fn on_imperial_casualty(world: &mut World, killer: Entity, victim: Entity) {
    if !world.get::<Faction>(victim).is_some_and(|f| f.0 == "mortal_imperial_court") {
        return;
    }
    let dq = world.get_resource::<MortalEmpireState>().map_or(0, |e| e.dragon_qi);
    let penalty = if dq >= 50 { 25 } else { 15 };
    if let Some(mut cult) = world.get_mut::<Cultivation>(killer) {
        cult.karma = (cult.karma - penalty).clamp(-100, 100);
    }
    if let Some(mut emp) = world.get_resource_mut::<MortalEmpireState>() {
        emp.dragon_qi = (emp.dragon_qi - 4).max(0);
        emp.rebellion_unrest = (emp.rebellion_unrest + 3).min(100);
        emp.push_edict("Imperial blood spilled; Dragon-Qi recoils upon the slayer's Heaven Karma!".to_string());
    }
    if world.get::<DirectPlayerControl>(killer).is_some() {
        if let Some(mut rep) = world.get_resource_mut::<Reputation>() {
            rep.add("mortal_imperial_court", -15);
        }
        push_log(
            world,
            format!("Golden Dragon-Qi punishes imperial slaughter (-{penalty} Heaven Karma, -15 Court reputation)!"),
        );
    }
}

/// Deterministic daily dynastic drift — uses zero RNG to preserve existing simulation hashes.
pub fn tick_dynasty_day(world: &mut World, day: u32) {
    let mut chronicle_note: Option<(u32, String)> = None;
    {
        let Some(mut emp) = world.get_resource_mut::<MortalEmpireState>() else { return };
        if emp.eunuch_influence + emp.consort_influence >= 110 && emp.dragon_qi > 25 && day.is_multiple_of(3) {
            emp.dragon_qi -= 1;
            emp.rebellion_unrest = (emp.rebellion_unrest + 2).min(100);
        }
        if emp.rebellion_unrest >= 65 && day.is_multiple_of(5) {
            emp.dragon_qi = (emp.dragon_qi - 2).max(10);
            chronicle_note = Some((
                day,
                format!(
                    "Peasant and warlord banners rise against the {} (unrest {}%, Dragon-Qi {}%).",
                    emp.dynasty_name, emp.rebellion_unrest, emp.dragon_qi
                ),
            ));
        }
    }
    if let Some((d, msg)) = chronicle_note
        && let Some(mut ws) = world.get_resource_mut::<WorldState>()
    {
        ws.push_chronicle(d, "Dynasty", msg);
    }
}

fn check_prince_succession(emp: &mut MortalEmpireState) -> Option<String> {
    if emp.player_is_emperor {
        return None;
    }
    let idx = emp.princes.iter().position(|p| p.influence >= 90)?;
    let prince_name = emp.princes[idx].name.clone();
    let backed = emp.princes[idx].backed_by_player;
    emp.emperor_name = format!("Emperor {prince_name}");
    emp.dragon_qi = emp.dragon_qi.max(88);
    emp.rebellion_unrest = (emp.rebellion_unrest - 15).max(8);
    emp.eunuch_influence = (emp.eunuch_influence - 10).max(15);
    if backed {
        emp.imperial_merit += 40;
        if emp.civil_rank < CivilRank::GrandChancellor {
            emp.civil_rank = CivilRank::GrandChancellor;
        }
        if emp.military_rank < MilitaryRank::EnfeoffedDuke {
            emp.military_rank = MilitaryRank::EnfeoffedDuke;
        }
    }
    for p in &mut emp.princes {
        p.influence = (p.influence / 2).clamp(15, 45);
        p.backed_by_player = false;
    }
    let msg = format!(
        "Dynastic Succession! {prince_name} ascends the Dragon Throne (Dragon-Qi restored to {}%).",
        emp.dragon_qi
    );
    emp.push_edict(msg.clone());
    Some(msg)
}

impl Simulation {
    pub fn mortal_empire(&self) -> &MortalEmpireState {
        self.world().resource::<MortalEmpireState>()
    }

    pub fn imperial_action(&mut self, act: ImperialAction) -> Result<String, String> {
        self.imperial_action_inner(act, true)
    }

    pub(crate) fn imperial_action_inner(&mut self, act: ImperialAction, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32 + 1;
        let player_name = self
            .world()
            .get::<DisplayName>(player)
            .map_or_else(|| "Sovereign Hero".to_string(), |n| n.0.clone());
        let scholarly = self
            .world()
            .get::<Cultivation>(player)
            .map_or(0, |c| c.progress as i32);
        let realm_order = self
            .world()
            .get::<Cultivation>(player)
            .and_then(|c| self.world().resource::<ContentRegistry>().realms.get(&c.realm))
            .map_or(0, |r| r.order);
        let in_capital = is_imperial_site(self.world());

        let msg = match act {
            ImperialAction::TakeImperialExam => {
                let next = self
                    .world()
                    .resource::<MortalEmpireState>()
                    .civil_rank
                    .next()
                    .ok_or("You already hold the highest Civil post: Grand Chancellor!")?;
                let emp_merit = self.world().resource::<MortalEmpireState>().imperial_merit;
                let merit_bonus = if in_capital { 14 } else { 10 };
                let qualifies = scholarly >= next.required_insight() || emp_merit >= next.required_merit();
                if let Some(mut emp) = self.world_mut().get_resource_mut::<MortalEmpireState>() {
                    emp.imperial_merit += merit_bonus;
                    if qualifies {
                        emp.civil_rank = next;
                        emp.push_edict(format!("{player_name} passed the Imperial Exam -> {}.", next.label()));
                    }
                }
                if qualifies {
                    if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                        cult.progress += 4;
                    }
                    let stipend = next.salary_copper();
                    if stipend > 0
                        && let Some(mut w) = self.world_mut().get_mut::<Wallet>(player)
                    {
                        w.copper += stipend as u64;
                    }
                    self.world_mut().resource_mut::<Reputation>().add("mortal_imperial_court", 6);
                    format!("Imperial Examination passed! Promoted to {} (+{stipend}c stipend).", next.label())
                } else {
                    if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                        cult.progress += 2;
                    }
                    format!(
                        "Submitted Imperial essays for {} (+{merit_bonus} merit, +2 progress; need {} progress or {} merit).",
                        next.label(),
                        next.required_insight(),
                        next.required_merit()
                    )
                }
            }
            ImperialAction::EnlistOrPromoteMilitary => {
                let next = self
                    .world()
                    .resource::<MortalEmpireState>()
                    .military_rank
                    .next()
                    .ok_or("You already hold the supreme Military dignity: Enfeoffed Pillar Duke!")?;
                let merit = self.world().resource::<MortalEmpireState>().imperial_merit;
                let drill_merit = if in_capital { 16 } else { 12 };
                let qualifies = merit >= next.required_merit() || realm_order >= 2;
                if let Some(mut emp) = self.world_mut().get_resource_mut::<MortalEmpireState>() {
                    emp.imperial_merit += drill_merit;
                    if qualifies {
                        emp.military_rank = next;
                        emp.push_edict(format!("{player_name} commissioned as {}.", next.label()));
                    }
                }
                if qualifies {
                    self.world_mut().resource_mut::<Reputation>().add("mortal_imperial_court", 6);
                    format!("Military Commission granted: promoted to {}!", next.label())
                } else {
                    format!(
                        "Drilled beneath the Golden-Scale Banner (+{drill_merit} merit; need {} merit for {}).",
                        next.required_merit(),
                        next.label()
                    )
                }
            }
            ImperialAction::ToggleWarFormation => {
                let mut emp = self.world_mut().resource_mut::<MortalEmpireState>();
                let allowed = emp.player_is_emperor
                    || emp.military_rank >= MilitaryRank::FrontierGeneral
                    || emp.civil_rank >= CivilRank::DragonGuardCommander;
                if !allowed {
                    return Err("Only Frontier Generals+, Dragon-Guard Commanders, or the Emperor can muster Army War-Formations.".to_string());
                }
                emp.war_formation_active = !emp.war_formation_active;
                let active = emp.war_formation_active;
                let dq = emp.dragon_qi;
                if active {
                    emp.push_edict(format!("Army War-Formation unfurled (+{} dmg/+{} armor via {dq}% Longqi).", 2 + dq / 25, 2 + dq / 35));
                    format!("Dragon-Qi War-Formation engaged! Linked soldiers empower you (+{} dmg, +{} armor).", 2 + dq / 25, 2 + dq / 35)
                } else {
                    "War-Formation banners furled.".to_string()
                }
            }
            ImperialAction::PoliceRogueCultivators => {
                let allowed = {
                    let emp = self.world().resource::<MortalEmpireState>();
                    emp.player_is_emperor
                        || emp.is_state_preceptor
                        || emp.civil_rank >= CivilRank::CountyMagistrate
                        || emp.military_rank >= MilitaryRank::GoldenScaleGuard
                };
                if !allowed {
                    return Err("Reach County Magistrate, Golden-Scale Guard, or State Preceptor to enforce Dragon-Guard law.".to_string());
                }
                if let Some(mut emp) = self.world_mut().get_resource_mut::<MortalEmpireState>() {
                    emp.imperial_merit += 20;
                    emp.dragon_qi = (emp.dragon_qi + 4).min(100);
                    emp.rebellion_unrest = (emp.rebellion_unrest - 6).max(0);
                    emp.push_edict("Dragon-Guard Night-Watchman disciplined lawless rogue cultivators (+4% Longqi).".to_string());
                }
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    cult.karma = (cult.karma + 4).clamp(-100, 100);
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper += 20;
                }
                self.world_mut().resource_mut::<Reputation>().add("mortal_imperial_court", 5);
                "Policed rogue cultivators under the Dragon Seal (+20 merit, +4% Longqi, +20c, +4 Karma).".to_string()
            }
            ImperialAction::BackPrince(pid) => {
                let mut emp = self.world_mut().resource_mut::<MortalEmpireState>();
                let Some(idx) = emp.princes.iter().position(|p| p.id == pid) else {
                    return Err("Unknown Imperial Prince faction.".to_string());
                };
                for (i, p) in emp.princes.iter_mut().enumerate() {
                    if i == idx {
                        p.influence = (p.influence + 18).min(100);
                        p.backed_by_player = true;
                    } else {
                        p.influence = (p.influence - 5).max(5);
                    }
                }
                emp.imperial_merit += 10;
                let pname = emp.princes[idx].name.clone();
                let pinf = emp.princes[idx].influence;
                if let Some(succ) = check_prince_succession(&mut emp) {
                    let mut ws = self.world_mut().resource_mut::<WorldState>();
                    ws.push_chronicle(day, "Imperial Succession", succ.clone());
                    succ
                } else {
                    emp.push_edict(format!("{player_name} lent sect & court backing to {pname} (influence {pinf}%)."));
                    format!("Backed {pname} (court influence now {pinf}%; 90% crowns him Emperor).")
                }
            }
            ImperialAction::CurbEunuchsAndConsorts => {
                let mut emp = self.world_mut().resource_mut::<MortalEmpireState>();
                emp.eunuch_influence = (emp.eunuch_influence - 14).max(5);
                emp.consort_influence = (emp.consort_influence - 12).max(5);
                emp.dragon_qi = (emp.dragon_qi + 6).min(100);
                emp.rebellion_unrest = (emp.rebellion_unrest - 5).max(0);
                emp.imperial_merit += 15;
                emp.push_edict("Curbed Eunuch cabals and Consort clans; imperial Longqi rebounds (+6%).".to_string());
                format!(
                    "Cleaned Inner Court corruption (Eunuchs {}%, Consorts {}%, Dragon-Qi {}%).",
                    emp.eunuch_influence, emp.consort_influence, emp.dragon_qi
                )
            }
            ImperialAction::BecomeStatePreceptor => {
                let is_elder = self.world().resource::<crate::sect_politics::SectPoliticsState>().rank >= crate::sect::SectRank::Elder;
                let merit = self.world().resource::<MortalEmpireState>().imperial_merit;
                let backed_any = self.world().resource::<MortalEmpireState>().princes.iter().any(|p| p.backed_by_player);
                if realm_order < 2 && !is_elder && merit < 35 && !backed_any {
                    return Err("Becoming Imperial State Preceptor (Guoshi) requires Foundation Establishment+, Inner Elder status, or 35 imperial merit.".to_string());
                }
                let dyn_name = {
                    let mut emp = self.world_mut().resource_mut::<MortalEmpireState>();
                    emp.is_state_preceptor = true;
                    emp.dragon_qi = (emp.dragon_qi + 10).min(100);
                    emp.imperial_merit += 25;
                    let dyn_name = emp.dynasty_name.clone();
                    emp.push_edict(format!("{player_name} invested as Imperial State Preceptor (Guoshi) of the {dyn_name}!"));
                    dyn_name
                };
                self.world_mut().resource_mut::<Reputation>().add("mortal_imperial_court", 15);
                self.world_mut()
                    .resource_mut::<WorldState>()
                    .push_chronicle(day, "State Preceptor", format!("{player_name} became Guoshi of {dyn_name}."));
                format!("Invested as Imperial State Preceptor (Guoshi) of {dyn_name}! Dragon-Qi +10%, exempt from Longqi suppression.")
            }
            ImperialAction::SuppressRebellion => {
                let allowed = {
                    let emp = self.world().resource::<MortalEmpireState>();
                    emp.player_is_emperor
                        || emp.is_state_preceptor
                        || emp.military_rank >= MilitaryRank::BorderSoldier
                        || emp.civil_rank >= CivilRank::CountyMagistrate
                };
                if !allowed {
                    return Err("Enlist in the military or earn Magistrate/Preceptor rank to lead pacification campaigns.".to_string());
                }
                let (unrest, dq) = {
                    let mut emp = self.world_mut().resource_mut::<MortalEmpireState>();
                    emp.rebellion_unrest = (emp.rebellion_unrest - 24).max(0);
                    emp.dragon_qi = (emp.dragon_qi + 6).min(100);
                    emp.imperial_merit += 22;
                    emp.push_edict("Warlord & peasant rebellion crushed under imperial banners (-24% unrest, +6% Longqi).".to_string());
                    (emp.rebellion_unrest, emp.dragon_qi)
                };
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper += 25;
                }
                self.world_mut().resource_mut::<Reputation>().add("mortal_imperial_court", 8);
                format!("Rebellion pacified (Unrest {unrest}%, Dragon-Qi {dq}%, +25c war bounty).")
            }
            ImperialAction::UsurpDragonThrone => {
                let can_usurp = {
                    let emp = self.world().resource::<MortalEmpireState>();
                    if emp.player_is_emperor {
                        return Err("You already reign upon the Mortal Dragon Throne!".to_string());
                    }
                    realm_order >= 3
                        || emp.civil_rank == CivilRank::GrandChancellor
                        || emp.military_rank >= MilitaryRank::GrandMarshal
                        || emp.imperial_merit >= 90
                        || (emp.dragon_qi <= 55 && emp.rebellion_unrest >= 30)
                };
                if !can_usurp {
                    return Err("Usurping the Dragon Throne requires Golden Core+, Grand Chancellor/Grand Marshal, 90+ merit, or weak Longqi during a rebellion.".to_string());
                }
                let dynasty = format!("Great {} Dynasty", player_name.split_whitespace().next().unwrap_or("Xuan"));
                let dq = {
                    let mut emp = self.world_mut().resource_mut::<MortalEmpireState>();
                    emp.player_is_emperor = true;
                    emp.emperor_name = format!("Emperor {player_name}");
                    emp.dynasty_name = dynasty.clone();
                    emp.dragon_qi = emp.dragon_qi.max(78);
                    emp.rebellion_unrest = emp.rebellion_unrest.min(12);
                    emp.war_formation_active = true;
                    let dq = emp.dragon_qi;
                    emp.push_edict(format!("{player_name} seized the Jade Seal and proclaimed the {dynasty}!"));
                    dq
                };
                self.world_mut().resource_mut::<Reputation>().add("mortal_imperial_court", 25);
                let mut ws = self.world_mut().resource_mut::<WorldState>();
                ws.legends.push(format!("Day {day}: {player_name} founded the {dynasty} atop the Jade Imperial Capital."));
                ws.push_chronicle(day, "New Dynasty", format!("{player_name} proclaimed the {dynasty} ({dq}% Dragon-Qi)!"));
                format!("You ascend the Mortal Dragon Throne and proclaim the {dynasty} (Dragon-Qi {dq}%)!")
            }
            ImperialAction::ClearCapitalGate { inner_palace, choice } => {
                if !is_imperial_site(self.world()) {
                    return Err("There is no Imperial Gate Warden here.".to_string());
                }
                let (hd, karma) = self
                    .world()
                    .get::<Cultivation>(player)
                    .map_or((0, 0), |c| (c.heart_demon, c.karma));
                let masked = crate::persona_stats::is_face_veiled(self.world(), player);
                let concealed = self
                    .world()
                    .get::<crate::components::AuraStance>(player)
                    .copied()
                    == Some(crate::components::AuraStance::Concealed);
                let is_protected = self.mortal_empire().is_court_protected();
                if matches!(choice, CapitalGateChoice::PayToll)
                    && !is_protected
                    && !masked
                    && !concealed
                    && (hd >= 60 || karma <= -60)
                {
                    return Err("Halt! The Warden's Dragon-Mirror flares crimson at your baleful karma — wear a mask/conceal your aura, prove high Court Rank, or slip a discreet bribe!".to_string());
                }
                if inner_palace {
                    match choice {
                        CapitalGateChoice::ShowReputation => {
                            let rep = self.world().resource::<Reputation>().get("mortal_imperial_court");
                            let fame = self.world().resource::<crate::tianji_scrolls::TianjiState>().street_fame;
                            if !is_protected && rep < 35 && fame < 60 {
                                return Err("The Palace Warden bars your halberd: 'Inner Palace passage requires Imperial Court Rank, +35 Imperial Reputation, or +60 Jianghu Fame — or offer 60c Audience Tribute.'".to_string());
                            }
                            self.world_mut().resource_mut::<MortalEmpireState>().palace_gate_cleared = true;
                            unlock_capital_gates(self.world_mut(), "Forbidden Palace Dragon Gate");
                            "Golden-Scale Sentries bow before your seal and unbar the Forbidden Palace Dragon Gates across the White-Jade Bridges!".to_string()
                        }
                        CapitalGateChoice::PayToll => {
                            let paid = self.world_mut().get_mut::<Wallet>(player).is_some_and(|mut w| w.pay_copper_value(60));
                            if !paid {
                                return Err("Audience Tribute costs 60c (3 Spirit Stones).".to_string());
                            }
                            self.world_mut().resource_mut::<MortalEmpireState>().palace_gate_cleared = true;
                            unlock_capital_gates(self.world_mut(), "Forbidden Palace Dragon Gate");
                            "You offer 60c in Audience Tribute; the Palace Wardens record your name and open the Forbidden Palace Dragon Gates!".to_string()
                        }
                        CapitalGateChoice::BribeWarden => {
                            let paid = self.world_mut().get_mut::<Wallet>(player).is_some_and(|mut w| w.pay_copper_value(120));
                            if !paid {
                                return Err("Slipping past the Inner Palace Dragon-Mirror requires a 120c bribe.".to_string());
                            }
                            self.world_mut().resource_mut::<MortalEmpireState>().palace_gate_cleared = true;
                            unlock_capital_gates(self.world_mut(), "Forbidden Palace Dragon Gate");
                            "You press 120c into the Palace Captain's gauntlet; the Dragon-Mirror dims and the Forbidden Palace Gates swing open.".to_string()
                        }
                    }
                } else {
                    match choice {
                        CapitalGateChoice::ShowReputation => {
                            let rep = self.world().resource::<Reputation>().get("mortal_imperial_court");
                            let fame = self.world().resource::<crate::tianji_scrolls::TianjiState>().street_fame;
                            let sect_rank = self.world().resource::<crate::sect_politics::SectPoliticsState>().rank;
                            let orthodox_inner = sect_rank >= crate::sect::SectRank::InnerDisciple;
                            if !is_protected && rep < 10 && fame < 20 && !orthodox_inner {
                                return Err("The Gate Warden shakes his head: 'Free passage requires Imperial Court Rank, +10 Imperial Reputation, +20 Jianghu Fame, or an Inner Sect Token — otherwise pay the 15c entry toll.'".to_string());
                            }
                            self.world_mut().resource_mut::<MortalEmpireState>().city_gate_cleared = true;
                            unlock_capital_gates(self.world_mut(), "Vermilion Imperial City Gate");
                            "'Welcome to Jade Imperial Capital, esteemed guest!' The Gate Warden salutes your standing and opens the Vermilion Gates for free.".to_string()
                        }
                        CapitalGateChoice::PayToll => {
                            let paid = self.world_mut().get_mut::<Wallet>(player).is_some_and(|mut w| w.pay_copper_value(15));
                            if !paid {
                                return Err("The Imperial Entry Toll is 15c.".to_string());
                            }
                            self.world_mut().resource_mut::<MortalEmpireState>().city_gate_cleared = true;
                            unlock_capital_gates(self.world_mut(), "Vermilion Imperial City Gate");
                            "You pay the 15c Imperial Entry Toll. The Vermilion Gate Warden stamps your wooden pass and swings open the towering City Gates!".to_string()
                        }
                        CapitalGateChoice::BribeWarden => {
                            let paid = self.world_mut().get_mut::<Wallet>(player).is_some_and(|mut w| w.pay_copper_value(40));
                            if !paid {
                                return Err("A discreet bribe at the Vermilion Gate costs 40c.".to_string());
                            }
                            self.world_mut().resource_mut::<MortalEmpireState>().city_gate_cleared = true;
                            unlock_capital_gates(self.world_mut(), "Vermilion Imperial City Gate");
                            "You discreetly palm 40c into the Warden's sleeve; he coughs, turns off the Dragon-Mirror, and waves you through the Vermilion Gates.".to_string()
                        }
                    }
                }
            }
        };

        if record {
            self.push_replay(crate::save::ReplayCommand::ImperialAction(act));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}

pub(crate) fn unlock_capital_gates(world: &mut World, match_name: &str) {
    let matches: Vec<Entity> = world
        .iter_entities()
        .filter(|e| {
            e.get::<crate::components::PlacedFurniture>().is_some()
                && e.get::<DisplayName>().is_some_and(|dn| dn.0 == match_name)
        })
        .map(|e| e.id())
        .collect();
    for ge in matches {
        if let Some(mut pf) = world.get_mut::<crate::components::PlacedFurniture>(ge) {
            pf.locked = false;
            pf.closed = false;
        }
        if let Some(mut ap) = world.get_mut::<crate::components::Appearance>(ge) {
            ap.sprite = Some("furn_door_open".to_string());
        }
        world.entity_mut(ge).remove::<crate::components::BlocksMovement>();
    }
}
