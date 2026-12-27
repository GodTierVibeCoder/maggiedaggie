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
    /// Phase 7 (`E7`): Interactive 3-question *Jinshi* Imperial Examination.
    StartJinshiExam,
    AnswerJinshiQuestion(u8),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JinshiExamSession {
    pub question_indices: [u8; 3],
    pub current_step: u8,
    pub correct_answers: u8,
}

/// 9 authentic Imperial *Jinshi* exam questions `(prompt, [choice0, choice1, choice2], correct_idx)`.
pub const JINSHI_QUESTIONS: [(&str, [&str; 3], u8); 9] = [
    ("In times of river flood and grain hoarding, what is the First Edict of a worthy Magistrate?", ["Seize merchant children as hostages", "Open state granaries & tax-audit hoarders", "Burn the flood-dike petitions"], 1),
    ("Which virtue anchors the Six Ministries according to the Great Qian Rites?", ["Unbending Righteousness & Frugality", "Secret Poison Craft", "Endless Conscription"], 0),
    ("When a rogue cultivator ignores mortal law inside a prefecture, who bears first duty?", ["Close the city gates and flee", "Censorate & Dragon-Guard Seal Array", "Sell the county deed"], 1),
    ("To preserve the Imperial Dragon Vein (Longqi), a Chancellor must curb which corruption?", ["Harvest festivals", "Eunuch cliques selling border posts", "County road paving"], 1),
    ("What balances the Five Elements in the Jade Luan Hall's annual solstice rite?", ["Mutual generation of Wood-Fire-Earth-Metal-Water", "Slaughtering 100 spirit cranes", "Melting copper cash for swords"], 0),
    ("A frontier garrison begs for relief grain while winter approaches. How do you route it?", ["Via armored courier barges along post canals", "Wait until spring snowmelt", "Force villagers to forge iron bows"], 0),
    ("Which scholar's maxim governs fair civil trials in the Seven-Grade Yamen?", ["Judge by silver weight", "Weigh evidence, testimony, and circumstance", "Whip both accuser and accused"], 1),
    ("If two rival sects feud across a mortal town, what restores Imperial Mandate?", ["Offer the town as spoils", "Enforce a 30-day truce edict & station wardens", "Ally with the bandit fortress"], 1),
    ("Why does the Golden Palace test classics alongside statecraft (Ce-Lun)?", ["To memorize dead ink", "To fuse moral clarity with practical governance", "To stall ambitious generals"], 1),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImperialPrince {
    pub id: u8,
    pub name: String,
    pub clique: String,
    pub influence: i32,
    pub backed_by_player: bool,
}

fn default_ministries_inf() -> i32 {
    52
}

fn default_jinyiwei_terror() -> i32 {
    25
}

fn default_warrant_id() -> u32 {
    1
}

/// Active *Jinyiwei* (Dragon-Guard) warrant pinned to the Continental Atlas.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct JinyiweiWarrant {
    pub id: u32,
    pub target_name: String,
    pub charge: String,
    pub target_site: String,
    pub x: i32,
    pub y: i32,
    pub reward_copper: u64,
    pub reward_merit: i32,
    pub issued_day: u32,
}

/// 6 Ming/Qing Imperial Memorial dilemmas `(title, body, [(choice_label, hint); 3])`.
pub const IMPERIAL_MEMORIALS: [(&str, &str, [(&str, &str); 3]); 6] = [
    (
        "Salt-Monopoly Audit",
        "The Board of Revenue submits ledgers showing two prefectures short of silver tax while Eunuch salt barges sail past customs uninspected.",
        [
            ("Back Six Ministries Audit", "Ministries +12, Eunuchs -8, +10 merit"),
            ("Shield Eunuch Barges", "Eunuchs +14, Ministries -8, +55c"),
            ("Send Jinyiwei Auditors", "Jinyiwei +14, Both -5, +4% Longqi"),
        ],
    ),
    (
        "Frontier Horse-Tea Tribute",
        "Northern border garrisons beg for tea-barter silver before autumn snows close the passes, yet Inner Court clerks demand silk banners first.",
        [
            ("Fund Border Logistics", "Ministries +12, Eunuchs -8, +12 merit"),
            ("Redirect to Palace Silk", "Eunuchs +14, Ministries -8, +60c"),
            ("Impress Draftsmen", "Jinyiwei +14, Both -5, +10 merit"),
        ],
    ),
    (
        "Sect Tax Immunity Petition",
        "Three righteous mountain sects wave century-old founder charters refusing imperial grain levies while nearby villages starve.",
        [
            ("Negotiate Scholarly Accord", "Ministries +12, Eunuchs -8, +8 merit"),
            ("Sell Exemptions Privately", "Eunuchs +14, Ministries -8, +65c"),
            ("Dispatch Dragon-Guard Taxmen", "Jinyiwei +14, Both -5, +4% Longqi"),
        ],
    ),
    (
        "Censorate Impeachment Scroll",
        "A fearless censor kowtows outside the Meridian Gate accusing the Inner Tea Pavilion of selling Dragon-Guard badges to wealthy merchants.",
        [
            ("Hear the Censor Publicly", "Ministries +12, Eunuchs -8, +12 merit"),
            ("Table the Scroll Quietly", "Eunuchs +14, Ministries -8, +50c"),
            ("Interrogate Both Sides", "Jinyiwei +14, Both -5, +10 merit"),
        ],
    ),
    (
        "Grand Canal Dike Collapse",
        "Monsoon surges crack two stone locks near the southern grain barges. Ministries request emergency rations while Eunuchs pitch a jade dredging shrine.",
        [
            ("Release Relief Granaries", "Ministries +12, Eunuchs -8, +10 merit"),
            ("Contract Eunuch Guilds", "Eunuchs +14, Ministries -8, +55c"),
            ("Enforce Corvee Quota", "Jinyiwei +14, Both -5, +4% Longqi"),
        ],
    ),
    (
        "Forbidden-City Night-Watch Report",
        "Shadow lanterns were spotted crossing the East Wing eaves past midnight bearing a wax seal matching no registered prince.",
        [
            ("Empower Board of Justice", "Ministries +12, Eunuchs -8, +10 merit"),
            ("Keep Inner Gate Secret", "Eunuchs +14, Ministries -8, +45c"),
            ("Launch Jinyiwei Sweep", "Jinyiwei +14, Both -5, +10 merit"),
        ],
    ),
];

/// Curated *Jinyiwei* warrant targets `(target_name, charge)`.
const JINYIWEI_TARGETS: [(&str, &str); 6] = [
    ("Salt-Baron Lu Wei", "Siphoning 400 taels from the Imperial salt ledger"),
    ("Fake Censor Zhou Ming", "Forging dragon-seal passes across two prefectures"),
    ("Eunuch Courier Gao", "Smuggling forbidden spirit-iron past border watchtowers"),
    ("Smuggler Captain Lin", "Harboring fugitive rogue cultivators in grain barges"),
    ("Corrupt Bailiff Song", "Selling court arrest dockets to river bandits"),
    ("Cult Broker Madam Xue", "Bribing county clerks to hide unlicensed elixirs"),
];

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
    #[serde(default)]
    pub active_exam: Option<JinshiExamSession>,
    #[serde(default)]
    pub exams_passed: u32,
    #[serde(default)]
    pub last_exam_day: u32,
    #[serde(default)]
    pub active_species_citizenship: Vec<String>,
    #[serde(default)]
    pub taxed_sect_faction: Option<String>,
    #[serde(default)]
    pub heart_demon_throne_coup: bool,
    #[serde(default)]
    pub capital_court_spawned: bool,
    #[serde(default = "default_ministries_inf")]
    pub ministries_influence: i32,
    #[serde(default = "default_jinyiwei_terror")]
    pub jinyiwei_terror: i32,
    #[serde(default)]
    pub palace_longqi_suppressed: bool,
    #[serde(default)]
    pub active_jinyiwei_warrant: Option<JinyiweiWarrant>,
    #[serde(default)]
    pub warrants_enforced: u32,
    #[serde(default)]
    pub last_memorial_day: u32,
    #[serde(default)]
    pub palace_coup_active: bool,
    #[serde(default = "default_warrant_id")]
    pub next_warrant_id: u32,
    #[serde(default)]
    pub active_memorial_idx: u8,
    #[serde(default)]
    pub palace_archive_read_day: u32,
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
            active_exam: None,
            exams_passed: 0,
            last_exam_day: 0,
            active_species_citizenship: Vec::new(),
            taxed_sect_faction: None,
            heart_demon_throne_coup: false,
            capital_court_spawned: false,
            ministries_influence: 52,
            jinyiwei_terror: 25,
            palace_longqi_suppressed: false,
            active_jinyiwei_warrant: None,
            warrants_enforced: 0,
            last_memorial_day: 0,
            palace_coup_active: false,
            next_warrant_id: 1,
            active_memorial_idx: 0,
            palace_archive_read_day: 0,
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

/// Extra Qi surcharge inflicted by the Capital's Dragon Vein (*Longqi*) on rogue / hostile / taxed-sect cultivators.
pub fn longqi_qi_cost_surcharge(world: &World, actor: Entity, base_cost: i32) -> i32 {
    if world
        .get_resource::<crate::immortal::ImmortalState>()
        .is_some_and(|im| im.current_world != "mortal_jianghu")
    {
        return 0;
    }
    let Some(emp) = world.get_resource::<MortalEmpireState>() else { return 0 };
    if emp.dragon_qi < 25 {
        return 0;
    }
    if let Some(taxed) = emp.taxed_sect_faction.as_deref() {
        let actor_matches = world.get::<Faction>(actor).is_some_and(|f| f.0 == taxed);
        let site_matches = world.get_resource::<WorldState>().is_some_and(|ws| {
            ws.overworld_pos.is_none()
                && ws
                    .sites
                    .get(ws.current_site as usize)
                    .is_some_and(|s| s.faction == taxed)
        });
        if actor_matches || site_matches {
            let s = ((base_cost * emp.dragon_qi) / 100).max(1);
            return if emp.palace_longqi_suppressed { s / 4 } else { s };
        }
    }
    if !is_imperial_site(world) {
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
        let s = ((base_cost * emp.dragon_qi) / 100).max(1);
        return if emp.palace_longqi_suppressed { s / 4 } else { s };
    }
    let hostile_npc = world.get::<HostileAi>(actor).is_some();
    if hostile_npc {
        let s = ((base_cost * emp.dragon_qi) / 100).max(1);
        if emp.palace_longqi_suppressed { s / 4 } else { s }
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

/// Deterministic daily dynastic drift, uses zero RNG to preserve existing simulation hashes.
pub fn tick_dynasty_day(world: &mut World, day: u32) {
    let mut chronicle_note: Option<(u32, String)> = None;
    {
        let Some(mut emp) = world.get_resource_mut::<MortalEmpireState>() else { return };
        if day > 0 && day.is_multiple_of(4) && !emp.player_is_emperor {
            emp.eunuch_influence = (emp.eunuch_influence + 2).min(95);
            emp.consort_influence = (emp.consort_influence + 2).min(95);
        }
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
    let _ = trigger_imperial_memorial(world, false);
}

fn check_palace_coup(world: &mut World, day: u32) -> Option<String> {
    let triggered_bloc = {
        let mut emp = world.get_resource_mut::<MortalEmpireState>()?;
        if emp.palace_coup_active {
            return None;
        }
        let bloc = if emp.ministries_influence >= 100 {
            Some("Six Ministries Scholars")
        } else if emp.eunuch_influence >= 100 {
            Some("Inner Court Eunuch Cabal")
        } else if emp.jinyiwei_terror >= 100 {
            Some("Jinyiwei Dragon-Guard")
        } else {
            None
        };
        if let Some(b) = bloc {
            emp.palace_coup_active = true;
            emp.rebellion_unrest = (emp.rebellion_unrest + 20).min(100);
            emp.push_edict(format!("PALACE COUP! The {b} seized the courtyard gates inside the Jade Imperial Palace!"));
        }
        bloc
    };
    if let Some(b) = triggered_bloc {
        let msg = format!("Palace Coup erupts inside the Jade Imperial Palace led by the {b}!");
        if let Some(mut ws) = world.get_resource_mut::<WorldState>() {
            ws.push_chronicle(day, "Palace Coup", msg.clone());
        }
        return Some(msg);
    }
    None
}

/// Queue an organic Ming/Qing Imperial Memorial popup using pure hash selection (zero `SimRng` drift).
pub fn trigger_imperial_memorial(world: &mut World, force: bool) -> bool {
    if world.get_resource::<crate::wacky_mini::WackyMiniState>().is_none() {
        world.insert_resource(crate::wacky_mini::WackyMiniState::default());
    }
    if world
        .resource::<crate::wacky_mini::WackyMiniState>()
        .pending_event
        .is_some()
    {
        return false;
    }
    let day = world.get_resource::<GameTime>().map_or(1, |t| t.day() as u32);
    if !force {
        if world
            .get_resource::<crate::continuity::DiyuContinuityState>()
            .is_some_and(|d| d.in_diyu_trial)
            || world
                .iter_entities()
                .any(|er| er.contains::<crate::sect::CommanderCursor>())
            || world
                .get_resource::<crate::tutorial::TutorialState>()
                .is_some_and(|t| t.active && !t.completed && t.chapter > 0 && t.chapter <= 15)
        {
            return false;
        }
        let Some(emp) = world.get_resource::<MortalEmpireState>() else {
            return false;
        };
        if !emp.is_court_protected() || day < emp.last_memorial_day.saturating_add(6) {
            return false;
        }
    }
    let seed = world.get_resource::<crate::rng::WorldSeed>().map_or(19, |s| s.0);
    let idx = ((seed as usize).wrapping_add((day as usize) / 6)) % IMPERIAL_MEMORIALS.len();
    let (title, body, raw_choices) = IMPERIAL_MEMORIALS[idx];
    if let Some(mut emp) = world.get_resource_mut::<MortalEmpireState>() {
        emp.active_memorial_idx = idx as u8;
        emp.last_memorial_day = day;
    }
    let ev_id = {
        let mut wm = world.resource_mut::<crate::wacky_mini::WackyMiniState>();
        wm.next_event_id = wm.next_event_id.saturating_add(1).max(1);
        wm.next_event_id
    };
    let choices: Vec<crate::wacky_mini::WorldEventChoice> = raw_choices
        .iter()
        .enumerate()
        .map(|(i, (lbl, hint))| crate::wacky_mini::WorldEventChoice {
            label: (*lbl).to_string(),
            hint: (*hint).to_string(),
            accent: i == 0,
            ..Default::default()
        })
        .collect();
    world.resource_mut::<crate::wacky_mini::WackyMiniState>().pending_event =
        Some(crate::wacky_mini::PendingWorldEvent {
            id: ev_id,
            kind: crate::wacky_mini::WorldEventKind::ImperialMemorial,
            badge: "Imperial Memorial".to_string(),
            title: title.to_string(),
            body: body.to_string(),
            choices,
            rarity: "uncommon".to_string(),
            actor_tag: "Grand Secretariat Courier".to_string(),
            ..Default::default()
        });
    true
}

/// Build the physical `38x24` 3-Wing Jade Imperial Palace layout:
/// West Wing (Six-Ministries Archive & Dragon-Guard Barracks),
/// Central Audience Hall (Golden Luan Throne & South Exit Gate),
/// East Wing (Eunuch Tea Pavilion & Longqi Lantern Gallery).
pub(crate) fn build_jade_palace_map() -> crate::grid::TileMap {
    use crate::grid::{GridPos, Tile, TileMap};
    let mut map = TileMap::new(38, 24, Tile::Wall);
    for y in 1..23 {
        for x in 1..37 {
            map.set(GridPos::new(x, y), Tile::WoodFloor);
        }
    }
    // Partition walls dividing West, Central, and East wings with wide 3-tile archways at y=11..=13.
    for y in 1..23 {
        if !(11..=13).contains(&y) {
            map.set(GridPos::new(12, y), Tile::Wall);
            map.set(GridPos::new(25, y), Tile::Wall);
        }
    }
    // West Wing Jade Archive Dais.
    for y in 2..7 {
        for x in 2..10 {
            map.set(GridPos::new(x, y), Tile::JadeFloor);
        }
    }
    // Central Hall Golden Luan Throne Dais.
    for y in 2..8 {
        for x in 15..23 {
            map.set(GridPos::new(x, y), Tile::JadeFloor);
        }
    }
    // Central crimson audience aisle.
    for y in 8..=21 {
        map.set(GridPos::new(18, y), Tile::PavedRoad);
        map.set(GridPos::new(19, y), Tile::PavedRoad);
    }
    // East Wing Eunuch Tea Terrace.
    for y in 2..7 {
        for x in 28..36 {
            map.set(GridPos::new(x, y), Tile::JadeFloor);
        }
    }
    map.set(GridPos::new(19, 21), Tile::StairsUp);
    map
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
                ws.push_legend(format!("Day {day}: {player_name} founded the {dynasty} atop the Jade Imperial Capital."));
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
                    return Err("Halt! The Warden's Dragon-Mirror flares crimson at your baleful karma, wear a mask/conceal your aura, prove high Court Rank, or slip a discreet bribe!".to_string());
                }
                if inner_palace {
                    match choice {
                        CapitalGateChoice::ShowReputation => {
                            let rep = self.world().resource::<Reputation>().get("mortal_imperial_court");
                            let fame = self.world().resource::<crate::tianji_scrolls::TianjiState>().street_fame;
                            let jc = self.world().get_resource::<crate::jianghu_code::JianghuCodeState>();
                            let unmasked = jc.is_some_and(|s| s.unmasked_hypocrite);
                            let facade = jc.is_some_and(|s| s.is_weijunzi_hypocrite());
                            let eff_rep = rep + if unmasked { -25 } else if facade { 15 } else { 0 };
                            if !is_protected && eff_rep < 35 && (unmasked || fame < 60) {
                                let extra = if unmasked {
                                    " Scandalized hypocrite reputation undermines your credentials."
                                } else {
                                    ""
                                };
                                return Err(format!("The Palace Warden bars your halberd: 'Inner Palace passage requires Imperial Court Rank, +35 Imperial Reputation, or +60 Jianghu Fame, or offer 60c Audience Tribute.'{extra}"));
                            }
                            self.world_mut().resource_mut::<MortalEmpireState>().palace_gate_cleared = true;
                            unlock_capital_gates(self.world_mut(), "Forbidden Palace Dragon Gate");
                            let _ = crate::main_saga::trigger_companion_setpiece_banter(self.world_mut(), "jade_palace");
                            let facade_note = if facade {
                                " Your spotless Weijunzi facade impresses the gate wardens!"
                            } else {
                                ""
                            };
                            format!("Golden-Scale Sentries bow before your seal and unbar the Forbidden Palace Dragon Gates across the White-Jade Bridges!{facade_note}")
                        }
                        CapitalGateChoice::PayToll => {
                            let paid = self.world_mut().get_mut::<Wallet>(player).is_some_and(|mut w| w.pay_copper_value(60));
                            if !paid {
                                return Err("Audience Tribute costs 60c (3 Spirit Stones).".to_string());
                            }
                            self.world_mut().resource_mut::<MortalEmpireState>().palace_gate_cleared = true;
                            unlock_capital_gates(self.world_mut(), "Forbidden Palace Dragon Gate");
                            let _ = crate::main_saga::trigger_companion_setpiece_banter(self.world_mut(), "jade_palace");
                            "You offer 60c in Audience Tribute; the Palace Wardens record your name and open the Forbidden Palace Dragon Gates!".to_string()
                        }
                        CapitalGateChoice::BribeWarden => {
                            let paid = self.world_mut().get_mut::<Wallet>(player).is_some_and(|mut w| w.pay_copper_value(120));
                            if !paid {
                                return Err("Slipping past the Inner Palace Dragon-Mirror requires a 120c bribe.".to_string());
                            }
                            self.world_mut().resource_mut::<MortalEmpireState>().palace_gate_cleared = true;
                            unlock_capital_gates(self.world_mut(), "Forbidden Palace Dragon Gate");
                            let _ = crate::main_saga::trigger_companion_setpiece_banter(self.world_mut(), "jade_palace");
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
                            let jc = self.world().get_resource::<crate::jianghu_code::JianghuCodeState>();
                            let unmasked = jc.is_some_and(|s| s.unmasked_hypocrite);
                            let facade = jc.is_some_and(|s| s.is_weijunzi_hypocrite());
                            let eff_rep = rep + if unmasked { -25 } else if facade { 15 } else { 0 };
                            if !is_protected && eff_rep < 10 && (unmasked || (fame < 20 && !orthodox_inner)) {
                                let extra = if unmasked {
                                    " Scandalized hypocrite reputation undermines your credentials."
                                } else {
                                    ""
                                };
                                return Err(format!("The Gate Warden shakes his head: 'Free passage requires Imperial Court Rank, +10 Imperial Reputation, +20 Jianghu Fame, or an Inner Sect Token, otherwise pay the 15c entry toll.'{extra}"));
                            }
                            self.world_mut().resource_mut::<MortalEmpireState>().city_gate_cleared = true;
                            unlock_capital_gates(self.world_mut(), "Vermilion Imperial City Gate");
                            let facade_note = if facade {
                                " Your spotless Weijunzi facade impresses the gate wardens!"
                            } else {
                                ""
                            };
                            format!("'Welcome to Jade Imperial Capital, esteemed guest!' The Gate Warden salutes your standing and opens the Vermilion Gates for free.{facade_note}")
                        }
                        CapitalGateChoice::PayToll => {
                            if crate::continuity::is_legally_dead_tax_exempt(self.world()) {
                                self.world_mut().resource_mut::<MortalEmpireState>().city_gate_cleared = true;
                                unlock_capital_gates(self.world_mut(), "Vermilion Imperial City Gate");
                                crate::titles_epithets::award_player_epithet(self.world_mut(), "legally_deceased_tax_dodger");
                                "Bureaucratic error! The clerk flips the census ledger, sees you listed as Deceased in Diyu, and politely waives the 15c toll!".to_string()
                            } else {
                                let paid = self.world_mut().get_mut::<Wallet>(player).is_some_and(|mut w| w.pay_copper_value(15));
                                if !paid {
                                    return Err("The Imperial Entry Toll is 15c.".to_string());
                                }
                                self.world_mut().resource_mut::<MortalEmpireState>().city_gate_cleared = true;
                                unlock_capital_gates(self.world_mut(), "Vermilion Imperial City Gate");
                                "You pay the 15c Imperial Entry Toll. The Vermilion Gate Warden stamps your wooden pass and swings open the towering City Gates!".to_string()
                            }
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
            ImperialAction::StartJinshiExam => {
                let day_u32 = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32 + 1;
                let (last_day, civil) = {
                    let emp = self.world().resource::<MortalEmpireState>();
                    (emp.last_exam_day, emp.civil_rank)
                };
                if last_day > 0 && day_u32 < last_day + 15 {
                    return Err(format!("Imperial Examinations convene every 15 days ({} day(s) remaining).", (last_day + 15) - day_u32));
                }
                if civil >= CivilRank::ProvincialJuren {
                    let at_hall = self.world_state().sites.get(self.world_state().current_site as usize).is_some_and(|s| {
                        matches!(s.kind, SiteKind::MarketTown | SiteKind::Sect | SiteKind::ImperialCapital)
                    });
                    if !at_hall {
                        return Err("Provincial and Palace Jinshi exams must be taken at a Market Town, Sect, or the Imperial Capital.".to_string());
                    }
                }
                let day = day_u32.saturating_sub(1) as usize;
                let base = (day + self.world().resource::<MortalEmpireState>().exams_passed as usize * 3) % JINSHI_QUESTIONS.len();
                let q0 = base as u8;
                let q1 = ((base + 3) % JINSHI_QUESTIONS.len()) as u8;
                let q2 = ((base + 6) % JINSHI_QUESTIONS.len()) as u8;
                let first_q = JINSHI_QUESTIONS[q0 as usize].0;
                self.world_mut().resource_mut::<MortalEmpireState>().active_exam = Some(JinshiExamSession {
                    question_indices: [q0, q1, q2],
                    current_step: 0,
                    correct_answers: 0,
                });
                format!("Imperial Jinshi Examination convened. Question 1/3: {first_q}")
            }
            ImperialAction::AnswerJinshiQuestion(choice_idx) => {
                let wit = self
                    .world()
                    .get::<crate::persona_stats::PersonaStats>(player)
                    .map_or(50, |s| s.wit);
                let (finished, correct_total, was_right, q_prompt) = {
                    let mut emp = self.world_mut().resource_mut::<MortalEmpireState>();
                    let Some(mut sess) = emp.active_exam.take() else {
                        return Err("No active Jinshi Imperial Exam session.".to_string());
                    };
                    let step = (sess.current_step as usize).min(2);
                    let qi = sess.question_indices[step] as usize;
                    let (prompt, _, ans) = JINSHI_QUESTIONS[qi % JINSHI_QUESTIONS.len()];
                    let right = choice_idx == ans;
                    if right {
                        sess.correct_answers += 1;
                    }
                    sess.current_step += 1;
                    if sess.current_step >= 3 {
                        (true, sess.correct_answers, right, prompt)
                    } else {
                        let c = sess.correct_answers;
                        emp.active_exam = Some(sess);
                        (false, c, right, prompt)
                    }
                };
                if !finished {
                    let _ = q_prompt;
                    return Ok(if was_right {
                        format!("Examiner nods approvingly! ({correct_total} correct so far, next scroll unrolled.)")
                    } else {
                        format!("Examiner frowns over your ink brush. ({correct_total} correct so far, next scroll unrolled.)")
                    });
                }
                let cur_day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32 + 1;
                self.world_mut().resource_mut::<MortalEmpireState>().last_exam_day = cur_day;
                let passed = correct_total >= 3 || (correct_total >= 2 && wit >= 75);
                if passed {
                    let promoted = {
                        let mut emp = self.world_mut().resource_mut::<MortalEmpireState>();
                        emp.exams_passed += 1;
                        emp.imperial_merit += 22;
                        let target_rank = emp.civil_rank.next().unwrap_or(CivilRank::GrandChancellor);
                        let new_rank = if emp.civil_rank < CivilRank::PalaceJinshi && correct_total >= 3 {
                            CivilRank::PalaceJinshi
                        } else {
                            target_rank
                        };
                        emp.civil_rank = new_rank;
                        emp.push_edict(format!("{player_name} aced the Jinshi Palace Exam ({correct_total}/3) -> {}!", new_rank.label()));
                        new_rank
                    };
                    if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                        w.copper += 45;
                    }
                    self.world_mut().resource_mut::<Reputation>().add("mortal_imperial_court", 12);
                    let grace = if correct_total == 2 { " (Wit >= 75 essay grace!)" } else { "" };
                    format!("JINSHI PASSED ({correct_total}/3){grace}! Elevated to {} (+22 Imperial Merit, +45c stipend, +12 Rep)!", promoted.label())
                } else {
                    self.world_mut().resource_mut::<MortalEmpireState>().imperial_merit += 6;
                    format!("Exam concluded ({correct_total}/3, need 3/3, or 2/3 with Wit >= 75). Awarded +6 Imperial Merit for participation.")
                }
            }
        };

        if record {
            self.push_replay(crate::save::ReplayCommand::ImperialAction(act));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Phase 24: Cheat or improvise during an active Jinshi Palace Examination.
    pub fn jinshi_exam_trick(&mut self, trick: &str) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let (step, qi) = {
            let emp = self.world().resource::<MortalEmpireState>();
            let Some(sess) = emp.active_exam.as_ref() else {
                return Err("Start a Jinshi Imperial Examination first.".to_string());
            };
            let s = (sess.current_step as usize).min(2);
            (s, sess.question_indices[s] as usize % JINSHI_QUESTIONS.len())
        };
        let correct_ans = JINSHI_QUESTIONS[qi].2;
        let msg = match trick {
            "whisper" => {
                let sp = crate::species::species_of(self.world(), player);
                let has_helper = matches!(
                    sp,
                    crate::species::PlayableSpecies::SwordSpirit | crate::species::PlayableSpecies::HeartDemon
                ) || self
                    .world()
                    .get_resource::<crate::chaos::ChaosState>()
                    .is_some_and(|cs| cs.sword_spirit.bound_weapon_sid.is_some())
                    || self.world().get::<crate::components::Inventory>(player).is_some_and(|inv| {
                        inv.items.iter().any(|&it| {
                            self.world()
                                .get::<crate::components::ItemInstance>(it)
                                .is_some_and(|inst| inst.ring_soul.as_ref().is_some_and(|rs| !rs.exorcised))
                        })
                    });
                if !has_helper {
                    return Err("Need a Sword Spirit, Heart Demon, or bound Ring Soul to whisper answers inside your booth.".to_string());
                }
                let inner = self.imperial_action_inner(ImperialAction::AnswerJinshiQuestion(correct_ans), false)?;
                format!("Spirit-whisper trick! {inner}")
            }
            "bribe_wine" => {
                let wine = self
                    .world()
                    .get::<crate::components::Inventory>(player)
                    .and_then(|inv| {
                        inv.items.iter().copied().find(|&it| {
                            self.world()
                                .get::<crate::components::ItemKind>(it)
                                .is_some_and(|k| k.0 == "aged_spirit_wine")
                        })
                    });
                if let Some(we) = wine {
                    if let Some(mut inv) = self.world_mut().get_mut::<crate::components::Inventory>(player) {
                        inv.items.retain(|&x| x != we);
                    }
                    let _ = self.world_mut().despawn(we);
                } else {
                    let paid = self
                        .world_mut()
                        .get_mut::<Wallet>(player)
                        .is_some_and(|mut w| w.pay_copper_value(40));
                    if !paid {
                        return Err("Need Aged Spirit Wine or 40c copper to grease the proctor's inkstone.".to_string());
                    }
                }
                let inner = self.imperial_action_inner(ImperialAction::AnswerJinshiQuestion(correct_ans), false)?;
                format!("Proctor slipped you the answer key! {inner}")
            }
            "zen_glare" => {
                let has_mute = self
                    .world()
                    .get::<crate::destiny::DestinyFate>(player)
                    .is_some_and(|f| f.has_flaw("mute_vow"));
                if !has_mute {
                    return Err("Only cultivators bound by Broken-Tongue Silence (mute_vow) can pass by silent Zen glare.".to_string());
                }
                crate::titles_epithets::award_player_epithet(self.world_mut(), "zen_glare_laureate");
                let inner = self.imperial_action_inner(ImperialAction::AnswerJinshiQuestion(correct_ans), false)?;
                format!("The Chief Examiner weeps at your profound silent Zen glare! {inner}")
            }
            "awful_poem" => {
                let day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as usize + 1;
                if (day + step).is_multiple_of(2) {
                    if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                        cult.progress = cult.progress.saturating_add(15);
                    }
                    let inner = self.imperial_action_inner(ImperialAction::AnswerJinshiQuestion(correct_ans), false)?;
                    format!("Your terrible martial poem accidentally sparks a Dao epiphany in the Chief Examiner (+15 progress)! {inner}")
                } else {
                    let wrong = (correct_ans + 1) % 3;
                    self.world_mut().resource_mut::<Reputation>().add("mortal_imperial_court", -10);
                    let inner = self.imperial_action_inner(ImperialAction::AnswerJinshiQuestion(wrong), false)?;
                    format!("The Chief Examiner winces at your rhyming cabbage poem (-10 Imperial Rep). {inner}")
                }
            }
            _ => return Err(format!("Unknown Jinshi exam trick: {trick}")),
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Phase 24: Issue weaponized Jade Seal decrees (sect Qi-tax or non-human citizenship).
    pub fn issue_imperial_special_decree(&mut self, decree: &str, arg: &str) -> Result<String, String> {
        let allowed = {
            let emp = self.world().resource::<MortalEmpireState>();
            emp.player_is_emperor
                || emp.is_state_preceptor
                || emp.civil_rank >= CivilRank::SixMinistriesLord
        };
        if !allowed {
            return Err("Requires Six Ministries Lord, State Preceptor, or Emperor to seal special decrees.".to_string());
        }
        let msg = match decree {
            "qi_tax_sect" => {
                let target = if arg.trim().is_empty() { "azure_cloud_sect" } else { arg.trim() };
                let line = {
                    let mut emp = self.world_mut().resource_mut::<MortalEmpireState>();
                    emp.taxed_sect_faction = Some(target.to_string());
                    let l = format!("Dragon-Vein Qi-Tax Edict levied against [{target}]!");
                    emp.push_edict(l.clone());
                    l
                };
                let day = self.world().resource::<GameTime>().day() as u32;
                if let Some(mut wd) = self.world_mut().get_resource_mut::<crate::world_depth::WorldDepthState>() {
                    wd.active_decree = crate::world_depth::ImperialDecree::WarTaxHike;
                    wd.decree_until_day = day + 30;
                }
                line
            }
            "species_citizenship" => {
                let sp = match arg.trim() {
                    "spirit_beast" | "bronze_automaton" | "yin_ghost" | "plant_spirit" | "sword_spirit" => arg.trim(),
                    _ => return Err(format!("Invalid species id for citizenship decree: {arg}")),
                };
                let role_lbl = match sp {
                    "bronze_automaton" => "Official Imperial Bridge-Inspectors",
                    "spirit_beast" => "Protected Royal Pets & Mountain Wardens",
                    "yin_ghost" => "Night-Shift Census Clerks",
                    "plant_spirit" => "Imperial Shade & Tea Commissioners",
                    _ => "Honorary Palace Sword-Bearers",
                };
                let mut emp = self.world_mut().resource_mut::<MortalEmpireState>();
                if !emp.active_species_citizenship.iter().any(|s| s == sp) {
                    emp.active_species_citizenship.push(sp.to_string());
                }
                let line = format!("Species Citizenship Decree: [{sp}] recognized as {role_lbl} (no veil needed)!");
                emp.push_edict(line.clone());
                line
            }
            _ => return Err(format!("Unknown imperial special decree: {decree}")),
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Phase 24: Heart-Demon Palace Coup edicts issued from the Mortal Emperor's chair.
    pub fn issue_heart_demon_throne_edict(&mut self, edict_idx: u8) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        if crate::species::species_of(self.world(), player) != crate::species::PlayableSpecies::HeartDemon {
            return Err("Only a Heart Demon (Xinmo) issues parasitic throne edicts.".to_string());
        }
        let (riding, seized, masq) = {
            let ap = self.world().resource::<crate::ascension_paths::AscensionPathsState>();
            (ap.xinmo.riding_host, ap.xinmo.seized_body, ap.xinmo.masquerade)
        };
        if !(riding || seized || self.mortal_empire().player_is_emperor) {
            return Err("Ride a host, wear a stolen vessel, or hold the Dragon Throne first.".to_string());
        }
        let ppos = self.player_pos().unwrap_or(crate::grid::GridPos::new(10, 10));
        let mut brawl_note = String::new();
        if masq < 35 {
            for dx in [1, -1] {
                let spot = crate::grid::GridPos::new(ppos.x + dx, ppos.y);
                if self.content().creatures.contains_key("imperial_guard")
                    && let Ok(ge) = self.spawn_creature("imperial_guard", spot, false)
                {
                    self.world_mut()
                        .entity_mut(ge)
                        .remove::<crate::components::NeutralAi>()
                        .insert(HostileAi);
                }
            }
            brawl_note = " Eunuchs shriek 'EXORCISM!' as 2 palace guards storm Golden Luan Hall!".to_string();
        }
        let decree_txt = match edict_idx % 3 {
            0 => "Outlaw bamboo hats and procure 500 pounds of raw Yin-ghost incense!",
            1 => "Declare mandatory midnight tea-time curfew for all orthodox Law Elders!",
            _ => "Appoint a suspiciously quiet Demon-Seed cousin as Grand Chancellor!",
        };
        {
            let mut emp = self.world_mut().resource_mut::<MortalEmpireState>();
            emp.heart_demon_throne_coup = true;
            emp.imperial_merit += 35;
            emp.push_edict(format!("Heart-Demon Decree: {decree_txt}"));
        }
        let day = self.world().resource::<GameTime>().day() as u32;
        if let Some(mut wd) = self.world_mut().get_resource_mut::<crate::world_depth::WorldDepthState>() {
            wd.active_decree = crate::world_depth::ImperialDecree::DemonicPurge;
            wd.decree_until_day = day + 30;
        }
        {
            let mut ap = self.world_mut().resource_mut::<crate::ascension_paths::AscensionPathsState>();
            ap.xinmo.erosion = (ap.xinmo.erosion + 15).min(100);
            ap.xinmo.masquerade = ap.xinmo.masquerade.saturating_sub(15);
        }
        let msg = format!("Throne Edict sealed: {decree_txt} (+35 Imperial Merit, +15% Erosion, -15% Masquerade).{brawl_note}");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Phase 24: Spawn the living Mortal Emperor, Chief Eunuch, and Consort Envoy in the capital.
    pub fn spawn_imperial_court_figures(&mut self) {
        if self.world().resource::<MortalEmpireState>().capital_court_spawned {
            return;
        }
        let ppos = self.player_pos().unwrap_or(crate::grid::GridPos::new(10, 10));
        let figs = [
            ("Emperor Chongzhen", crate::grid::GridPos::new(ppos.x + 2, ppos.y)),
            ("Chief Eunuch Wei", crate::grid::GridPos::new(ppos.x + 3, ppos.y - 1)),
            ("Consort Envoy Lin", crate::grid::GridPos::new(ppos.x + 3, ppos.y + 1)),
        ];
        for (nm, sp) in figs {
            if self.content().creatures.contains_key("villager")
                && let Ok(fe) = self.spawn_creature("villager", sp, false)
            {
                if let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(fe) {
                    dn.0 = nm.to_string();
                }
                self.world_mut()
                    .entity_mut(fe)
                    .remove::<HostileAi>()
                    .insert((
                        crate::components::ProperName,
                        crate::components::NeutralAi,
                        Faction("mortal_imperial_court".to_string()),
                    ));
            }
        }
        self.world_mut().resource_mut::<MortalEmpireState>().capital_court_spawned = true;
    }

    /// True while the player is physically inside the `38x24` 3-Wing Jade Imperial Palace.
    pub fn in_jade_palace(&self) -> bool {
        self.world()
            .get_resource::<WorldState>()
            .is_some_and(|ws| ws.palace_return.is_some())
    }

    /// Enter the physical `38x24` 3-Wing Jade Imperial Palace.
    pub fn enter_jade_palace(&mut self) -> Result<String, String> {
        self.enter_jade_palace_inner()
    }

    pub(crate) fn enter_jade_palace_inner(&mut self) -> Result<String, String> {
        use crate::components::{Companion, NeutralAi, ProperName};
        use crate::grid::GridPos;
        use crate::fov::TileSet;
        use crate::furniture::spawn_furniture;
        use crate::sim::ZoneName;
        use crate::surfaces::SurfaceMap;
        use crate::systems::{PlayerVision, invalidate_all_viewsheds};

        if self.is_sect_mode() {
            return Err("Return to embodied control (F6) before entering the Jade Imperial Palace.".to_string());
        }
        if self.in_jade_palace() {
            return Err("You are already inside the 3-Wing Jade Imperial Palace.".to_string());
        }
        if self.in_overworld_map() {
            return Err("Enter a local site before stepping into the Jade Imperial Palace.".to_string());
        }
        if self.in_auction_hall() {
            return Err("Step outside the Grand Auction Hall before entering the Jade Imperial Palace.".to_string());
        }
        if self.world().resource::<WorldState>().basement_return.is_some() {
            return Err("Climb out of the cellar before entering the Jade Imperial Palace.".to_string());
        }
        if self
            .world()
            .get_resource::<crate::chaos::ChaosState>()
            .is_some_and(|cs| cs.in_spirit_gourd)
        {
            return Err("Step out of the Spirit Gourd before entering the Jade Imperial Palace.".to_string());
        }
        if self
            .world()
            .get_resource::<crate::continuity::DiyuContinuityState>()
            .is_some_and(|d| d.in_diyu_trial)
        {
            return Err("Return from Diyu before entering the Jade Imperial Palace.".to_string());
        }
        if self
            .world()
            .get_resource::<crate::heaven_court_depth::HeavenCourtDepthState>()
            .is_some_and(|h| h.active_raid.is_some())
        {
            return Err("Finish the celestial raid before entering the Jade Imperial Palace.".to_string());
        }

        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let (travellers, surface_snap) = self.capture_and_despawn_non_travellers(player);
        let palace_map = build_jade_palace_map();
        let companions: Vec<Entity> = travellers
            .iter()
            .copied()
            .filter(|&e| e != player && self.world().get::<Companion>(e).is_some())
            .collect();
        let comp_spots = [
            GridPos::new(18, 18),
            GridPos::new(20, 18),
            GridPos::new(19, 19),
        ];

        {
            let w = self.world_mut();
            w.resource_mut::<WorldState>().palace_return = Some((ppos, surface_snap));
            w.insert_resource(ZoneName("Jade Imperial Palace (3-Wing Court)".to_string()));
            w.insert_resource(palace_map.clone());
            w.insert_resource(SurfaceMap::default());
            w.resource_mut::<PlayerVision>().explored = TileSet::for_map(&palace_map);
            if let Some(mut wd) = w.get_resource_mut::<crate::world_depth::WorldDepthState>() {
                wd.in_throne_hall = true;
            }
            if let Some(mut gp) = w.get_mut::<GridPos>(player) {
                *gp = GridPos::new(19, 18);
            }
            for (idx, ce) in companions.into_iter().enumerate() {
                let spot = comp_spots[idx % comp_spots.len()];
                if let Some(mut gp) = w.get_mut::<GridPos>(ce) {
                    *gp = spot;
                }
            }
        }

        let fac = Some("mortal_imperial_court");
        // Key interactive props in East & West Wings.
        let _ = spawn_furniture(self.world_mut(), "palace_longqi_lantern", Some("spirit_jade"), GridPos::new(31, 4), fac, false, None);
        let _ = spawn_furniture(self.world_mut(), "imperial_edict_archive", Some("ironwood"), GridPos::new(5, 4), fac, false, None);
        // Ceremonial palace decor.
        for sp in [GridPos::new(16, 8), GridPos::new(21, 8)] {
            let _ = spawn_furniture(self.world_mut(), "stone_guardian_lion", Some("limestone"), sp, fac, false, None);
        }
        for lp in [
            GridPos::new(15, 14),
            GridPos::new(22, 14),
            GridPos::new(16, 20),
            GridPos::new(21, 20),
        ] {
            let _ = spawn_furniture(self.world_mut(), "street_lantern", None, lp, fac, false, None);
        }
        for tp in [GridPos::new(31, 10), GridPos::new(31, 14)] {
            let _ = spawn_furniture(self.world_mut(), "tea_table", Some("bamboo"), tp, fac, false, None);
        }
        for fp in [GridPos::new(28, 8), GridPos::new(34, 8)] {
            let _ = spawn_furniture(self.world_mut(), "folding_screen", Some("spirit_silk"), fp, fac, false, None);
        }
        for bp in [GridPos::new(15, 3), GridPos::new(22, 3)] {
            let _ = spawn_furniture(self.world_mut(), "spirit_bonsai", None, bp, fac, false, None);
        }

        let emperor_label = self.mortal_empire().emperor_name.clone();
        let coup_active = self.mortal_empire().palace_coup_active;
        let court_roster = [
            ("villager", emperor_label.as_str(), GridPos::new(19, 4)),
            ("sect_elder", "Grand Secretary Zhang", GridPos::new(16, 6)),
            ("villager", "Crown Prince Zhu Youjian", GridPos::new(22, 6)),
            ("villager", "Chief Eunuch Wei", GridPos::new(31, 8)),
            ("villager", "Consort Envoy Lin", GridPos::new(33, 10)),
            ("six_doors_catcher", "Dragon-Guard Commander Shen", GridPos::new(6, 9)),
            ("sect_elder", "Minister of Justice Fang", GridPos::new(6, 6)),
        ];
        for (cid, nm, pos) in court_roster {
            if !self.content().creatures.contains_key(cid) {
                continue;
            }
            if let Ok(fe) = self.spawn_creature(cid, pos, false) {
                if let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(fe) {
                    dn.0 = nm.to_string();
                }
                if let Ok(mut em) = self.world_mut().get_entity_mut(fe) {
                    em.remove::<HostileAi>();
                    em.insert((ProperName, NeutralAi, Faction("mortal_imperial_court".to_string())));
                }
            }
        }
        if coup_active && self.content().creatures.contains_key("imperial_guard") {
            for cpos in [GridPos::new(17, 13), GridPos::new(21, 13), GridPos::new(19, 11)] {
                if let Ok(ge) = self.spawn_creature("imperial_guard", cpos, false) {
                    if let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(ge) {
                        dn.0 = "Palace Coup Insurgent".to_string();
                    }
                    if let Ok(mut em) = self.world_mut().get_entity_mut(ge) {
                        em.remove::<NeutralAi>();
                        em.insert(HostileAi);
                    }
                }
            }
        }

        crate::poi_directory::reset_floor_directory(self.world_mut());
        invalidate_all_viewsheds(self.world_mut());
        self.refresh_vision();

        let msg = if coup_active {
            "You step into the 3-Wing Jade Imperial Palace as Palace Coup insurgents storm the audience aisle!".to_string()
        } else {
            "You enter the 3-Wing Jade Imperial Palace! West: Six-Ministries Archive & Dragon-Guard. Center: Golden Luan Hall. East: Eunuch Tea Pavilion & Longqi Lantern.".to_string()
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Leave the 3-Wing Jade Imperial Palace back to the outer site tile.
    pub fn exit_jade_palace(&mut self) -> Result<String, String> {
        self.exit_jade_palace_inner(false)
    }

    pub(crate) fn exit_jade_palace_inner(&mut self, _record: bool) -> Result<String, String> {
        let Some((return_pos, surface_snap)) = self
            .world_mut()
            .get_resource_mut::<WorldState>()
            .and_then(|mut ws| ws.palace_return.take())
        else {
            if let Some(mut wd) = self.world_mut().get_resource_mut::<crate::world_depth::WorldDepthState>() {
                wd.in_throne_hall = false;
            }
            return Err("You are not inside the Jade Imperial Palace.".to_string());
        };
        let player = self.player().ok_or("No active protagonist.")?;
        let (travellers, _palace_snap) = self.capture_and_despawn_non_travellers(player);
        self.restore_site_snapshot(surface_snap, &travellers, return_pos);
        if let Some(mut wd) = self.world_mut().get_resource_mut::<crate::world_depth::WorldDepthState>() {
            wd.in_throne_hall = false;
        }
        crate::poi_directory::reset_floor_directory(self.world_mut());
        crate::systems::invalidate_all_viewsheds(self.world_mut());
        self.refresh_vision();
        let msg = "You descend the marble steps out of the Jade Imperial Palace.".to_string();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Resolve a choice inside an organic Imperial Memorial popup.
    pub fn resolve_imperial_memorial(&mut self, choice_idx: u8) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let day = self.world().resource::<GameTime>().day() as u32;
        let idx = (self.mortal_empire().active_memorial_idx as usize) % IMPERIAL_MEMORIALS.len();
        let (title, _, _) = IMPERIAL_MEMORIALS[idx];
        let copper_bonus = [0u64, 55, 0][choice_idx.min(2) as usize];
        let msg = {
            let mut emp = self.world_mut().resource_mut::<MortalEmpireState>();
            match choice_idx {
                0 => {
                    emp.ministries_influence = (emp.ministries_influence + 12).clamp(0, 100);
                    emp.eunuch_influence = (emp.eunuch_influence - 8).clamp(0, 100);
                    emp.imperial_merit += 10;
                    emp.push_edict(format!("Memorial '{title}': sided with Six Ministries (+10 merit)."));
                    format!("Sealed '{title}' for the Six Ministries (Ministries {}%, Eunuchs {}%, +10 merit).", emp.ministries_influence, emp.eunuch_influence)
                }
                1 => {
                    emp.eunuch_influence = (emp.eunuch_influence + 14).clamp(0, 100);
                    emp.ministries_influence = (emp.ministries_influence - 8).clamp(0, 100);
                    emp.push_edict(format!("Memorial '{title}': favored Inner Court Eunuchs (+{copper_bonus}c)."));
                    format!("Sealed '{title}' for the Inner Court Eunuchs (Eunuchs {}%, Ministries {}%, +{copper_bonus}c).", emp.eunuch_influence, emp.ministries_influence)
                }
                _ => {
                    emp.jinyiwei_terror = (emp.jinyiwei_terror + 14).clamp(0, 100);
                    emp.ministries_influence = (emp.ministries_influence - 5).clamp(0, 100);
                    emp.eunuch_influence = (emp.eunuch_influence - 5).clamp(0, 100);
                    emp.dragon_qi = (emp.dragon_qi + 4).min(100);
                    emp.imperial_merit += 10;
                    emp.push_edict(format!("Memorial '{title}': unleashed Jinyiwei Dragon-Guard (+4% Longqi, +10 merit)."));
                    format!("Dispatched Jinyiwei over '{title}' (Jinyiwei {}%, +4% Longqi, +10 merit).", emp.jinyiwei_terror)
                }
            }
        };
        if copper_bonus > 0
            && let Some(mut w) = self.world_mut().get_mut::<Wallet>(player)
        {
            w.receive_copper_value(copper_bonus);
        }
        let coup_note = check_palace_coup(self.world_mut(), day)
            .map(|c| format!(" {c}"))
            .unwrap_or_default();
        let full = format!("{msg}{coup_note}");
        push_log(self.world_mut(), full.clone());
        Ok(full)
    }

    /// Quell an active Palace Coup inside the court triangle.
    pub fn quell_palace_coup(&mut self) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        if !self.mortal_empire().palace_coup_active {
            return Err("No Palace Coup is currently active.".to_string());
        }
        let authorized = self.mortal_empire().is_court_protected();
        if !authorized {
            let paid = self
                .world_mut()
                .get_mut::<Wallet>(player)
                .is_some_and(|mut w| w.pay_copper_value(60));
            if !paid {
                return Err("Quelling a Palace Coup without high Court rank costs 60c to rally loyal guards.".to_string());
            }
        }
        let mut emp = self.world_mut().resource_mut::<MortalEmpireState>();
        emp.palace_coup_active = false;
        emp.ministries_influence = emp.ministries_influence.min(72);
        emp.eunuch_influence = emp.eunuch_influence.min(72);
        emp.jinyiwei_terror = emp.jinyiwei_terror.min(72);
        emp.dragon_qi = (emp.dragon_qi + 6).min(100);
        emp.rebellion_unrest = (emp.rebellion_unrest - 12).max(0);
        emp.imperial_merit += 25;
        emp.push_edict("Palace Coup crushed! All court blocs restrained under the Jade Seal.".to_string());
        let msg = "Palace Coup quelled! Factional blocs capped at 72%, +25 merit, +6% Longqi.".to_string();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Draw a playable *Jinyiwei* warrant and pin it on the Continental Atlas.
    pub fn issue_jinyiwei_warrant(&mut self) -> Result<String, String> {
        if self.mortal_empire().active_jinyiwei_warrant.is_some() {
            return Err("Complete or settle your current Jinyiwei warrant first.".to_string());
        }
        let day = self.world().resource::<GameTime>().day() as u32;
        let seed = self.world().get_resource::<crate::rng::WorldSeed>().map_or(19, |s| s.0);
        let (target_site, tx, ty) = {
            let ws = self.world().resource::<WorldState>();
            let site = ws
                .sites
                .iter()
                .find(|s| s.kind != SiteKind::ImperialCapital)
                .or_else(|| ws.sites.first());
            match site {
                Some(s) => (s.name.clone(), s.x, s.y),
                None => ("Outer Prefecture".to_string(), 20, 20),
            }
        };
        let (target_name, charge, wid) = {
            let mut emp = self.world_mut().resource_mut::<MortalEmpireState>();
            let wid = emp.next_warrant_id;
            emp.next_warrant_id = emp.next_warrant_id.saturating_add(1);
            let tidx = ((seed as usize).wrapping_add(wid as usize)) % JINYIWEI_TARGETS.len();
            let (tn, ch) = JINYIWEI_TARGETS[tidx];
            emp.jinyiwei_terror = (emp.jinyiwei_terror + 4).min(100);
            emp.active_jinyiwei_warrant = Some(JinyiweiWarrant {
                id: wid,
                target_name: tn.to_string(),
                charge: ch.to_string(),
                target_site: target_site.clone(),
                x: tx,
                y: ty,
                reward_copper: 55,
                reward_merit: 18,
                issued_day: day,
            });
            emp.push_edict(format!("Jinyiwei Warrant #{wid} issued for {tn} near {target_site} [{tx},{ty}]."));
            (tn.to_string(), ch.to_string(), wid)
        };
        {
            let w = self.world_mut();
            if w.get_resource::<crate::atlas_intel::AtlasIntelState>().is_none() {
                w.insert_resource(crate::atlas_intel::AtlasIntelState::default());
            }
            let mut intel = w.resource_mut::<crate::atlas_intel::AtlasIntelState>();
            let pin_id = intel.next_rumor_id.max(900) + wid;
            intel.omen_pins.push(crate::atlas_intel::AtlasOmenPin {
                id: pin_id,
                kind: "warrant".to_string(),
                label: format!("Jinyiwei Warrant: {target_name}"),
                x: tx,
                y: ty,
                expires_day: day.saturating_add(20),
            });
        }
        let msg = format!("Jinyiwei Warrant #{wid} sealed: arrest {target_name} at {target_site} [{tx},{ty}] ({charge}).");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Enforce (`spare_bribe=false`) or quietly settle (`spare_bribe=true`) the active *Jinyiwei* warrant.
    pub fn resolve_jinyiwei_warrant(&mut self, spare_bribe: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let day = self.world().resource::<GameTime>().day() as u32;
        let winfo = self
            .world_mut()
            .resource_mut::<MortalEmpireState>()
            .active_jinyiwei_warrant
            .take()
            .ok_or("No active Jinyiwei warrant to resolve.")?;
        if let Some(mut intel) = self.world_mut().get_resource_mut::<crate::atlas_intel::AtlasIntelState>() {
            let match_lbl = format!("Jinyiwei Warrant: {}", winfo.target_name);
            intel.omen_pins.retain(|p| !(p.kind == "warrant" && p.label == match_lbl));
        }
        let msg = if !spare_bribe {
            if let Some(mut emp) = self.world_mut().get_resource_mut::<MortalEmpireState>() {
                emp.imperial_merit += winfo.reward_merit;
                emp.jinyiwei_terror = (emp.jinyiwei_terror + 8).min(100);
                emp.rebellion_unrest = (emp.rebellion_unrest - 6).max(0);
                emp.warrants_enforced = emp.warrants_enforced.saturating_add(1);
                emp.push_edict(format!("Enforced Jinyiwei Warrant against {} (+{} merit, +{}c).", winfo.target_name, winfo.reward_merit, winfo.reward_copper));
            }
            if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                w.receive_copper_value(winfo.reward_copper);
            }
            self.world_mut().resource_mut::<Reputation>().add("mortal_imperial_court", 4);
            format!("Warrant enforced! Arrested {} (+{} merit, +{}c, +4 Court rep).", winfo.target_name, winfo.reward_merit, winfo.reward_copper)
        } else {
            if let Some(mut emp) = self.world_mut().get_resource_mut::<MortalEmpireState>() {
                emp.jinyiwei_terror = (emp.jinyiwei_terror - 6).max(0);
                emp.eunuch_influence = (emp.eunuch_influence + 8).min(100);
                emp.push_edict(format!("Quietly settled Jinyiwei docket for {} (hush silver collected).", winfo.target_name));
            }
            if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                w.receive_copper_value(90);
            }
            self.world_mut().resource_mut::<Reputation>().add("mortal_imperial_court", -5);
            format!("Accepted 90c hush silver and buried {}'s warrant (Eunuchs +8, -5 Court rep).", winfo.target_name)
        };
        let coup_note = check_palace_coup(self.world_mut(), day)
            .map(|c| format!(" {c}"))
            .unwrap_or_default();
        let full = format!("{msg}{coup_note}");
        push_log(self.world_mut(), full.clone());
        Ok(full)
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
