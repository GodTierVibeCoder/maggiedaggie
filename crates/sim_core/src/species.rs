//! Playable non-human species mechanics:
//! - Spirit Beast (Yao): feral claw vigor, *Huaxing* human transformation & essence digestion
//! - Sword & Treasure Spirit (Qi Ling): metal devouring, natural Sword-Flight, and hybrid NPC Wielder symbiosis
//! - Yin Ghost / Awakened Jiangshi: thin-wall/door phasing, midday sun burn vs. nocturnal Yin mastery & corpse stitching
//! - Plant Spirit / Shrine Deity: rooted photosynthesis, accelerated herb growth, fire weakness
//! - Sundered Bronze Automaton: 4-to-6 arm multi-wielding, pill-poison immunity, and spirit-stone chest furnace

use crate::components::*;
use crate::content::ContentRegistry;
use crate::dungeon::Dungeon;
use crate::events::{EventQueue, SimEvent};
use crate::grid::{Direction, GridPos};
use crate::rng::SimRng;
use crate::save::ReplayCommand;
use crate::social::SocialGraph;
use crate::systems::{GameTime, TimeOfDay, TurnOutcome, capitalize, label, push_log, push_log_seen};
use crate::world_sim::{SiteKind, WorldState};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PlayableSpecies {
    #[default]
    Human,
    SpiritBeast,
    SwordSpirit,
    YinGhost,
    PlantSpirit,
    BronzeAutomaton,
    HeartDemon,
}

impl PlayableSpecies {
    pub const ALL: [Self; 7] = [
        Self::Human,
        Self::SpiritBeast,
        Self::SwordSpirit,
        Self::YinGhost,
        Self::PlantSpirit,
        Self::BronzeAutomaton,
        Self::HeartDemon,
    ];

    pub fn from_id(s: &str) -> Self {
        match s {
            "spirit_beast" => Self::SpiritBeast,
            "sword_spirit" => Self::SwordSpirit,
            "yin_ghost" => Self::YinGhost,
            "plant_spirit" => Self::PlantSpirit,
            "bronze_automaton" => Self::BronzeAutomaton,
            "heart_demon" => Self::HeartDemon,
            _ => Self::Human,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Human => "human",
            Self::SpiritBeast => "spirit_beast",
            Self::SwordSpirit => "sword_spirit",
            Self::YinGhost => "yin_ghost",
            Self::PlantSpirit => "plant_spirit",
            Self::BronzeAutomaton => "bronze_automaton",
            Self::HeartDemon => "heart_demon",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Human => "Human Cultivator",
            Self::SpiritBeast => "Spirit Beast (Yao)",
            Self::SwordSpirit => "Sword Spirit (Qi Ling)",
            Self::YinGhost => "Yin Ghost / Jiangshi",
            Self::PlantSpirit => "Plant / Shrine Spirit",
            Self::BronzeAutomaton => "Sundered Bronze Automaton",
            Self::HeartDemon => "Heart Demon (Xinmo)",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Human => "Balanced two-armed mortal cultivator accepted in every town and sect.",
            Self::SpiritBeast => "Fast clawed beast; cultivates a Yaodan and unlocks Huaxing human form at Foundation+.",
            Self::SwordSpirit => "Sentient flying blade: devours metals, flies early, and optionally bonds an NPC Wielder.",
            Self::YinGhost => "Nocturnal undead: phases through 1-tile walls & stitches corpses, but fears midday sun.",
            Self::PlantSpirit => "Roots into earth to heal & speed herb growth 2x; vulnerable to open fire.",
            Self::BronzeAutomaton => "4-to-6 armed construct immune to poison/pill toxicity, powered by spirit stones.",
            Self::HeartDemon => "Mind-Sea parasite: whispers madness into an obsessed host, wins the Soul Duel, and wears their social life.",
        }
    }

    pub fn creature_id(self) -> &'static str {
        match self {
            Self::Human => "wanderer",
            Self::SpiritBeast => "playable_spirit_beast",
            Self::SwordSpirit => "playable_sword_spirit",
            Self::YinGhost => "playable_jiangshi",
            Self::PlantSpirit => "playable_plant_spirit",
            Self::BronzeAutomaton => "playable_automaton",
            Self::HeartDemon => "playable_heart_demon",
        }
    }

    pub fn default_sprite(self) -> &'static str {
        match self {
            Self::Human => "wanderer",
            Self::SpiritBeast => "player_yao_beast",
            Self::SwordSpirit => "player_sword_spirit",
            Self::YinGhost => "player_jiangshi",
            Self::PlantSpirit => "player_plant_spirit",
            Self::BronzeAutomaton => "player_automaton",
            Self::HeartDemon => "player_heart_demon",
        }
    }
}

fn default_integrity() -> u8 {
    100
}

fn default_blade_tier() -> u8 {
    1
}

/// Phase 20B: Six Spirit Beast (Yao) bloodline lineages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum YaoLineage {
    #[default]
    Unawakened,
    NineTailFox,
    FloodDragon,
    SpiritApe,
    JadeCrane,
    WhiteTiger,
    VoidSerpent,
}

impl YaoLineage {
    pub const ALL: [Self; 6] = [
        Self::NineTailFox,
        Self::FloodDragon,
        Self::SpiritApe,
        Self::JadeCrane,
        Self::WhiteTiger,
        Self::VoidSerpent,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Unawakened => "unawakened",
            Self::NineTailFox => "nine_tail_fox",
            Self::FloodDragon => "flood_dragon",
            Self::SpiritApe => "spirit_ape",
            Self::JadeCrane => "jade_crane",
            Self::WhiteTiger => "white_tiger",
            Self::VoidSerpent => "void_serpent",
        }
    }

    pub fn from_id(s: &str) -> Self {
        match s {
            "nine_tail_fox" => Self::NineTailFox,
            "flood_dragon" => Self::FloodDragon,
            "spirit_ape" => Self::SpiritApe,
            "jade_crane" => Self::JadeCrane,
            "white_tiger" => Self::WhiteTiger,
            "void_serpent" => Self::VoidSerpent,
            _ => Self::Unawakened,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Unawakened => "Unawakened Cub",
            Self::NineTailFox => "Nine-Tail Fox",
            Self::FloodDragon => "Flood Dragon",
            Self::SpiritApe => "Spirit Ape",
            Self::JadeCrane => "Jade Crane",
            Self::WhiteTiger => "White Tiger",
            Self::VoidSerpent => "Void Serpent",
        }
    }

    pub fn bonuses(self) -> (i32, i32, i32, i32, i32) {
        match self {
            Self::Unawakened => (0, 0, 0, 0, 0),
            Self::NineTailFox => (2, 8, 2, 6, 0),
            Self::FloodDragon => (8, 2, 4, 2, 3),
            Self::SpiritApe => (10, 0, 6, 0, 2),
            Self::JadeCrane => (4, 12, 2, 8, 0),
            Self::WhiteTiger => (4, 6, 7, 6, 1),
            Self::VoidSerpent => (2, 10, 4, 10, 0),
        }
    }
}

/// Phase 20B: Plant / Shrine Spirit thousand-year wood rings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PlantRingRank {
    #[default]
    Sapling,
    CenturySpirit,
    MillenniaTreant,
    WorldTreeSovereign,
}

impl PlantRingRank {
    pub fn rank_u8(self) -> u8 {
        match self {
            Self::Sapling => 1,
            Self::CenturySpirit => 2,
            Self::MillenniaTreant => 3,
            Self::WorldTreeSovereign => 4,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Sapling => "Sapling Spirit",
            Self::CenturySpirit => "Century Lotus Spirit",
            Self::MillenniaTreant => "Millennia Treant",
            Self::WorldTreeSovereign => "World-Tree Sovereign",
        }
    }

    pub fn next_cost(self) -> Option<u32> {
        match self {
            Self::Sapling => Some(25),
            Self::CenturySpirit => Some(60),
            Self::MillenniaTreant => Some(120),
            Self::WorldTreeSovereign => None,
        }
    }

    pub fn next(self) -> Option<Self> {
        match self {
            Self::Sapling => Some(Self::CenturySpirit),
            Self::CenturySpirit => Some(Self::MillenniaTreant),
            Self::MillenniaTreant => Some(Self::WorldTreeSovereign),
            Self::WorldTreeSovereign => None,
        }
    }
}

/// Phase 20B: Five Jiangshi undead evolution tiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum JiangshiRank {
    #[default]
    WhiteHair,
    BlackHair,
    IronSkin,
    FlyingJiangshi,
    DroughtHanba,
}

impl JiangshiRank {
    pub fn rank_u8(self) -> u8 {
        match self {
            Self::WhiteHair => 1,
            Self::BlackHair => 2,
            Self::IronSkin => 3,
            Self::FlyingJiangshi => 4,
            Self::DroughtHanba => 5,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::WhiteHair => "White-Hair Jiangshi",
            Self::BlackHair => "Black-Hair Jiangshi",
            Self::IronSkin => "Iron-Skin Jiangshi",
            Self::FlyingJiangshi => "Flying Jiangshi",
            Self::DroughtHanba => "Drought-Demon (Hanba)",
        }
    }

    pub fn next_cost(self) -> Option<u32> {
        match self {
            Self::WhiteHair => Some(30),
            Self::BlackHair => Some(60),
            Self::IronSkin => Some(100),
            Self::FlyingJiangshi => Some(160),
            Self::DroughtHanba => None,
        }
    }

    pub fn next(self) -> Option<Self> {
        match self {
            Self::WhiteHair => Some(Self::BlackHair),
            Self::BlackHair => Some(Self::IronSkin),
            Self::IronSkin => Some(Self::FlyingJiangshi),
            Self::FlyingJiangshi => Some(Self::DroughtHanba),
            Self::DroughtHanba => None,
        }
    }
}

/// Phase 20B: Modular chassis upgrades for Sundered Bronze Automatons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AutomatonModule {
    #[default]
    StandardFrame,
    RunePlating,
    ChestSpiritCannon,
    FormationWardCore,
    SteamOverclock,
}

impl AutomatonModule {
    pub const UPGRADES: [Self; 4] = [
        Self::RunePlating,
        Self::ChestSpiritCannon,
        Self::FormationWardCore,
        Self::SteamOverclock,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::StandardFrame => "standard_frame",
            Self::RunePlating => "rune_plating",
            Self::ChestSpiritCannon => "chest_spirit_cannon",
            Self::FormationWardCore => "formation_ward_core",
            Self::SteamOverclock => "steam_overclock",
        }
    }

    pub fn from_id(s: &str) -> Self {
        match s {
            "rune_plating" => Self::RunePlating,
            "chest_spirit_cannon" => Self::ChestSpiritCannon,
            "formation_ward_core" => Self::FormationWardCore,
            "steam_overclock" => Self::SteamOverclock,
            _ => Self::StandardFrame,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::StandardFrame => "Standard Frame",
            Self::RunePlating => "Rune-Plating (+3 Armor)",
            Self::ChestSpiritCannon => "Chest Spirit Cannon",
            Self::FormationWardCore => "Formation Ward Core (+10 HP)",
            Self::SteamOverclock => "Steam-Vent Overclock",
        }
    }
}

#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NonHumanState {
    pub species: PlayableSpecies,
    #[serde(default)]
    pub human_form: bool,
    #[serde(default)]
    pub disguise_turns: u16,
    #[serde(default)]
    pub rooted: bool,
    #[serde(default = "default_integrity")]
    pub blade_integrity: u8,
    #[serde(default)]
    pub metal_absorbed: u32,
    #[serde(default)]
    pub bonded_wielder: Option<u64>,
    #[serde(default)]
    pub riding_wielder: bool,
    #[serde(default)]
    pub stitched_hp: i32,
    #[serde(default)]
    pub furnace_fuel: u32,
    #[serde(default)]
    pub extra_arms_installed: u8,
    #[serde(default)]
    pub warned_at_site: Option<u16>,
    // Phase 20B deep evolution fields (all serde-default for save compatibility).
    #[serde(default)]
    pub yao_lineage: YaoLineage,
    #[serde(default)]
    pub huaxing_tribulation_cleared: bool,
    #[serde(default)]
    pub yao_parley_active: bool,
    #[serde(default)]
    pub shrine_incense: u32,
    #[serde(default)]
    pub shrine_claimed: bool,
    #[serde(default)]
    pub plant_ring: PlantRingRank,
    #[serde(default)]
    pub seed_clone_pos: Option<(u16, GridPos)>,
    #[serde(default)]
    pub jiangshi_rank: JiangshiRank,
    #[serde(default)]
    pub blood_qi: u32,
    #[serde(default)]
    pub corpse_thrall_sids: Vec<u64>,
    #[serde(default)]
    pub automaton_modules: Vec<AutomatonModule>,
    #[serde(default)]
    pub overclock_turns: u8,
    #[serde(default = "default_blade_tier")]
    pub blade_tier: u8,
    #[serde(default)]
    pub blade_inscriptions: Vec<String>,
    #[serde(default)]
    pub live_host_sid: Option<u64>,
    #[serde(default)]
    pub host_temptations_done: u8,
    #[serde(default)]
    pub non_consumption_accord: bool,
    #[serde(default)]
    pub last_parley_day: u32,
    #[serde(default)]
    pub last_shrine_claim_day: u32,
    #[serde(default)]
    pub last_tempt_day: u32,
}

impl NonHumanState {
    pub fn new(species: PlayableSpecies) -> Self {
        Self {
            species,
            human_form: false,
            disguise_turns: 0,
            rooted: false,
            blade_integrity: 100,
            metal_absorbed: 0,
            bonded_wielder: None,
            riding_wielder: false,
            stitched_hp: 0,
            furnace_fuel: if species == PlayableSpecies::BronzeAutomaton { 30 } else { 0 },
            extra_arms_installed: 0,
            warned_at_site: None,
            yao_lineage: YaoLineage::Unawakened,
            huaxing_tribulation_cleared: false,
            yao_parley_active: false,
            shrine_incense: 0,
            shrine_claimed: false,
            plant_ring: PlantRingRank::Sapling,
            seed_clone_pos: None,
            jiangshi_rank: JiangshiRank::WhiteHair,
            blood_qi: 0,
            corpse_thrall_sids: Vec::new(),
            automaton_modules: Vec::new(),
            overclock_turns: 0,
            blade_tier: 1,
            blade_inscriptions: Vec::new(),
            live_host_sid: None,
            host_temptations_done: 0,
            non_consumption_accord: false,
            last_parley_day: 0,
            last_shrine_claim_day: 0,
            last_tempt_day: 0,
        }
    }

    pub fn hud_badge(&self, disguise_active: bool) -> String {
        match self.species {
            PlayableSpecies::Human => String::new(),
            PlayableSpecies::SpiritBeast => {
                if self.human_form || self.disguise_turns > 0 {
                    "[YAO: HUAXING]".to_string()
                } else {
                    "[YAO: FERAL]".to_string()
                }
            }
            PlayableSpecies::SwordSpirit => {
                if self.riding_wielder {
                    format!("[QI LING {}% · WIELDER]", self.blade_integrity)
                } else {
                    format!("[QI LING {}%]", self.blade_integrity)
                }
            }
            PlayableSpecies::YinGhost => {
                if disguise_active {
                    "[JIANGSHI · VEILED]".to_string()
                } else {
                    "[JIANGSHI]".to_string()
                }
            }
            PlayableSpecies::PlantSpirit => {
                if self.rooted {
                    "[PLANT: ROOTED]".to_string()
                } else if disguise_active {
                    "[PLANT · HUAXING]".to_string()
                } else {
                    "[PLANT SPIRIT]".to_string()
                }
            }
            PlayableSpecies::BronzeAutomaton => {
                let arms = 4 + self.extra_arms_installed;
                format!("[AUTOMATON {arms}-ARM · FUEL {}]", self.furnace_fuel)
            }
            PlayableSpecies::HeartDemon => {
                if disguise_active {
                    "[XINMO · VESSEL MASK]".to_string()
                } else {
                    "[XINMO · UNBOUND SHADE]".to_string()
                }
            }
        }
    }

    pub fn hud_badge_with_world(&self, world: &World, disguise_active: bool) -> String {
        if self.species == PlayableSpecies::HeartDemon
            && let Some(ap) = world.get_resource::<crate::ascension_paths::AscensionPathsState>()
        {
            if ap.xinmo.riding_host {
                return "[XINMO · INSIDE HOST]".to_string();
            }
            if ap.xinmo.seized_body {
                if ap.xinmo.masquerade >= 35 {
                    return "[XINMO · STOLEN VESSEL]".to_string();
                }
                return "[XINMO · SLIPPING MASK]".to_string();
            }
            return "[XINMO · UNBOUND SHADE]".to_string();
        }
        self.hud_badge(disguise_active)
    }
}

pub fn species_of(world: &World, e: Entity) -> PlayableSpecies {
    world.get::<NonHumanState>(e).map_or(PlayableSpecies::Human, |s| s.species)
}

/// True when a non-human is legally passing in orthodox settlements via Huaxing, Veil Cloak,
/// Stealth/Soul veil, Wielder symbiosis, Illusion Array, or a vouching human companion.
pub fn is_socially_disguised(world: &World, entity: Entity) -> bool {
    let Some(st) = world.get::<NonHumanState>(entity) else {
        return true;
    };
    if st.species == PlayableSpecies::Human
        || st.human_form
        || st.disguise_turns > 0
        || world
            .get_resource::<crate::mortal_empire::MortalEmpireState>()
            .is_some_and(|e| e.active_species_citizenship.iter().any(|s| s == st.species.id()))
        || (st.species == PlayableSpecies::SwordSpirit && st.riding_wielder)
        || (st.species == PlayableSpecies::HeartDemon
            && world
                .get_resource::<crate::ascension_paths::AscensionPathsState>()
                .is_some_and(|ap| ap.xinmo.riding_host || (ap.xinmo.seized_body && ap.xinmo.masquerade >= 35)))
    {
        return true;
    }
    if let Some(body) = world.get::<Body>(entity)
        && body.equipped().any(|it| {
            world
                .get::<ItemKind>(it)
                .is_some_and(|k| matches!(k.0.as_str(), "veil_cloak_talisman" | "bamboo_hat"))
        })
    {
        return true;
    }
    if crate::skills::skill_level(world, entity, crate::skills::SkillId::BreathStealth) >= 3
        || world.get::<ThreePaths>(entity).is_some_and(|p| p.soul_stage >= 2)
        || crate::dongfu::has_active_illusion_veil(world)
    {
        return true;
    }
    if let (Some(my_pos), Some(my_id)) = (world.get::<GridPos>(entity), world.get::<StableId>(entity)) {
        for er in world.iter_entities() {
            if let (Some(c), Some(cp)) = (er.get::<Companion>(), er.get::<GridPos>())
                && c.leader == my_id.0
                && er.get::<Dead>().is_none()
                && er.get::<NonHumanState>().is_none()
                && my_pos.chebyshev(*cp) <= 5
            {
                return true;
            }
        }
    }
    false
}

/// `(max_hp_bonus, speed_bonus, melee_dmg_bonus, accuracy_bonus, armor_bonus)` from active species state.
pub fn stat_modifiers_for(world: &World, e: Entity) -> (i32, i32, i32, i32, i32) {
    let Some(st) = world.get::<NonHumanState>(e) else {
        return (0, 0, 0, 0, 0);
    };
    match st.species {
        PlayableSpecies::Human => (0, 0, 0, 0, 0),
        PlayableSpecies::SpiritBeast => {
            let (lh, ls, ld, la, lr) = st.yao_lineage.bonuses();
            let tr = if st.huaxing_tribulation_cleared { 4 } else { 0 };
            if st.human_form {
                (lh + tr, ls, 1 + ld, 2 + la, lr)
            } else {
                (2 + lh + tr, 10 + ls, 3 + ld, 4 + la, lr)
            }
        }
        PlayableSpecies::SwordSpirit => {
            let edge = (st.metal_absorbed / 25) as i32 + (st.blade_tier.saturating_sub(1) as i32) * 2;
            let guard = (st.metal_absorbed / 50) as i32 + (st.blade_tier.saturating_sub(1) as i32);
            let rune_dmg = st.blade_inscriptions.len() as i32 * 2;
            let integrity_pen = if st.blade_integrity < 30 { -2 } else { 0 };
            (0, 5, edge + rune_dmg + integrity_pen, 6 + st.blade_inscriptions.len() as i32 * 3, guard)
        }
        PlayableSpecies::YinGhost => {
            let rk = st.jiangshi_rank.rank_u8().saturating_sub(1) as i32;
            (st.stitched_hp + rk * 5, rk * 3, 1 + rk * 2, rk * 2, 1 + rk)
        }
        PlayableSpecies::PlantSpirit => {
            let rk = st.plant_ring.rank_u8().saturating_sub(1) as i32;
            let (rh, rs, ra) = if st.rooted { (4, -20, 2) } else { (0, 0, 0) };
            (rh + rk * 6, rs + rk * 2, rk * 2, rk * 2, ra + rk)
        }
        PlayableSpecies::BronzeAutomaton => {
            let plate = if st.automaton_modules.contains(&AutomatonModule::RunePlating) { 3 } else { 0 };
            let ward = if st.automaton_modules.contains(&AutomatonModule::FormationWardCore) { 10 } else { 0 };
            let (oc_spd, oc_dmg) = if st.overclock_turns > 0 { (30, 5) } else { (0, 0) };
            if st.furnace_fuel > 0 {
                (4 + ward, oc_spd, 2 + oc_dmg, 10, 2 + plate)
            } else {
                (ward, -10 + oc_spd, oc_dmg, 0, 1 + plate)
            }
        }
        PlayableSpecies::HeartDemon => {
            let tb = st.host_temptations_done as i32;
            (tb * 2, 5, 2 + tb, 4 + tb * 2, 0)
        }
    }
}

/// Extra growth step granted to `SpiritCrop` tiles when a rooted Plant Spirit nurtures them nearby.
pub fn plant_growth_boost_at(world: &World, crop_pos: GridPos) -> i32 {
    let any_rooted = world.iter_entities().any(|er| {
        er.get::<Dead>().is_none()
            && er.get::<NonHumanState>().is_some_and(|s| s.species == PlayableSpecies::PlantSpirit && s.rooted)
            && er.get::<GridPos>().is_some_and(|p| p.chebyshev(crop_pos) <= 3)
    });
    i32::from(any_rooted)
}

fn find_entity_by_stable(world: &World, stable: u64) -> Option<Entity> {
    world
        .iter_entities()
        .find(|e| e.get::<StableId>().is_some_and(|s| s.0 == stable) && e.get::<Dead>().is_none())
        .map(|e| e.id())
}

/// Keep Sword Spirit riding position & Plant Spirit unrooting in sync after movement/action.
pub fn on_actor_acted(world: &mut World, actor: Entity, prev_pos: GridPos) {
    let cur_pos = world.get::<GridPos>(actor).copied();
    let moved = cur_pos.is_some_and(|p| p != prev_pos);
    let unrooted = {
        let Some(mut st) = world.get_mut::<NonHumanState>(actor) else { return };
        if st.species == PlayableSpecies::PlantSpirit && moved && st.rooted {
            st.rooted = false;
            true
        } else {
            false
        }
    };
    if unrooted {
        crate::cultivation::recompute_stats(world, actor);
        push_log(world, "You pull your roots free from the earth as you stride forward.");
        return;
    }
    if let Some(st) = world.get::<NonHumanState>(actor) {
        if st.species == PlayableSpecies::SwordSpirit
            && st.riding_wielder
            && moved
            && let (Some(wid), Some(npos)) = (st.bonded_wielder, cur_pos)
        {
            if let Some(we) = find_entity_by_stable(world, wid) {
                if let Ok(mut wem) = world.get_entity_mut(we) {
                    wem.insert((npos, AutoTravel(None)));
                }
            } else if let Some(mut st2) = world.get_mut::<NonHumanState>(actor) {
                st2.riding_wielder = false;
                st2.bonded_wielder = None;
            }
        } else if st.species == PlayableSpecies::HeartDemon
            && moved
            && let Some(npos) = cur_pos
        {
            let hsid_opt = world
                .get_resource::<crate::ascension_paths::AscensionPathsState>()
                .filter(|ap| ap.xinmo.riding_host)
                .and_then(|ap| ap.xinmo.host_sid);
            if let Some(hsid) = hsid_opt {
                if let Some(he) = find_entity_by_stable(world, hsid) {
                    if let Ok(mut hem) = world.get_entity_mut(he) {
                        hem.insert((npos, AutoTravel(None)));
                    }
                    let ticks = world.resource::<GameTime>().ticks;
                    if ticks.is_multiple_of(3)
                        && let Some(mut ap) = world.get_resource_mut::<crate::ascension_paths::AscensionPathsState>()
                    {
                        ap.xinmo.erosion = (ap.xinmo.erosion + 1).min(100);
                    }
                } else if let Some(mut ap) = world.get_resource_mut::<crate::ascension_paths::AscensionPathsState>() {
                    ap.xinmo.riding_host = false;
                }
            }
        }
    }
}

/// Per-tick maintenance for non-human players: Huaxing upkeep, Plant photosynthesis,
/// Jiangshi midday sunlight vs. nocturnal Yin, Sword Spirit counter-slash, and settlement veil gating.
pub fn tick_species(world: &mut World) {
    let ticks = world.resource::<GameTime>().ticks;
    let in_ow = world.resource::<WorldState>().in_overworld_map;
    let floor = world.resource::<Dungeon>().floor;

    let nh_entities: Vec<(Entity, GridPos)> = {
        let mut q = world.query_filtered::<(Entity, &GridPos), (With<NonHumanState>, Without<Dead>)>();
        q.iter(world).map(|(e, p)| (e, *p)).collect()
    };

    for (e, pos) in nh_entities {
        let Some(mut st) = world.get::<NonHumanState>(e).cloned() else { continue };
        let is_player = world.get::<DirectPlayerControl>(e).is_some();

        // Decay temporary Huaxing disguise pills cleanly.
        if st.disguise_turns > 0 {
            st.disguise_turns -= 1;
            if st.disguise_turns == 0 && is_player {
                push_log(world, "Your Huaxing disguise pill's mirage fades away.");
            }
        }

        match st.species {
            PlayableSpecies::SpiritBeast => {
                if st.human_form && !st.huaxing_tribulation_cleared && ticks.is_multiple_of(12) {
                    let core_ord = world.resource::<ContentRegistry>().realms.get("core_formation").map_or(4, |r| r.order);
                    let ord = world
                        .get::<Cultivation>(e)
                        .and_then(|c| world.resource::<ContentRegistry>().realms.get(&c.realm))
                        .map_or(0, |r| r.order);
                    if ord < core_ord {
                        let ok = world.get_mut::<Qi>(e).is_some_and(|mut q| {
                            if q.current >= 1 {
                                q.current -= 1;
                                true
                            } else {
                                false
                            }
                        });
                        if !ok {
                            st.human_form = false;
                            if let Some(mut app) = world.get_mut::<Appearance>(e) {
                                app.sprite = Some(PlayableSpecies::SpiritBeast.default_sprite().to_string());
                            }
                            if is_player {
                                push_log(world, "Your qi runs dry, your Huaxing human guise snaps back into Yao form!");
                            }
                        }
                    }
                }
            }
            PlayableSpecies::SwordSpirit => {
                if st.riding_wielder
                    && let Some(wid) = st.bonded_wielder
                    && ticks.is_multiple_of(4)
                {
                    if let Some(we) = find_entity_by_stable(world, wid) {
                        if let Some(wpos) = world.get::<GridPos>(we).copied() {
                            // Strike adjacent hostiles automatically with autonomous flying-sword arc!
                            let my_fac = world.get::<Faction>(e).map_or_else(String::new, |f| f.0.clone());
                            let target = world
                                .iter_entities()
                                .filter(|cand| {
                                    cand.id() != e
                                        && cand.id() != we
                                        && cand.contains::<HostileAi>()
                                        && cand.get::<Dead>().is_none()
                                        && cand.get::<Faction>().is_some_and(|f| f.0 != my_fac)
                                        && cand.get::<GridPos>().is_some_and(|gp| gp.chebyshev(wpos) <= 1)
                                })
                                .map(|c| c.id())
                                .next();
                            if let Some(t) = target
                                && st.blade_integrity > 5
                            {
                                st.blade_integrity = st.blade_integrity.saturating_sub(1);
                                let dmg = 3 + (st.metal_absorbed / 20) as i32;
                                let (tname, _) = label(world, t);
                                push_log_seen(world, &[e, t], format!("Your spirit blade flashes past {tname} (-{dmg} HP)!"));
                                world.resource_mut::<EventQueue>().push(SimEvent::Damage {
                                    target: t,
                                    source: Some(e),
                                    amount: dmg,
                                });
                            }
                        }
                    } else {
                        st.riding_wielder = false;
                        st.bonded_wielder = None;
                        if is_player {
                            push_log(world, "Your bonded wielder fell, you hover free in spirit-blade form!");
                        }
                    }
                }
            }
            PlayableSpecies::YinGhost => {
                let tod = world.resource::<GameTime>().time_of_day();
                let shaded = {
                    let has_hat = world.get::<Body>(e).is_some_and(|b| {
                        b.equipped().any(|it| {
                            world
                                .get::<ItemKind>(it)
                                .is_some_and(|k| matches!(k.0.as_str(), "bamboo_hat" | "veil_cloak_talisman"))
                        })
                    });
                    let under_plant_shade = world.iter_entities().any(|er| {
                        er.id() != e
                            && er.get::<Dead>().is_none()
                            && er.get::<NonHumanState>().is_some_and(|s| s.species == PlayableSpecies::PlantSpirit)
                            && er.get::<GridPos>().is_some_and(|gp| gp.chebyshev(pos) <= 3)
                    });
                    has_hat || under_plant_shade || crate::dongfu::evaluate_feng_shui(world, pos).enclosed
                };
                if floor == 0 && !in_ow && matches!(tod, TimeOfDay::Day) && !shaded && st.jiangshi_rank != JiangshiRank::DroughtHanba {
                    let sun_interval = if st.jiangshi_rank >= JiangshiRank::IronSkin { 24 } else { 12 };
                    if ticks.is_multiple_of(sun_interval) {
                        if is_player {
                            push_log(world, "Harsh midday sun blisters your Jiangshi flesh (-1 HP; find shade, cave, or bamboo hat)!");
                        }
                        world.resource_mut::<EventQueue>().push(SimEvent::Damage {
                            target: e,
                            source: None,
                            amount: 1,
                        });
                    }
                } else if (floor > 0 || matches!(tod, TimeOfDay::Night | TimeOfDay::Dusk)) && ticks.is_multiple_of(10) {
                    if let Some(mut h) = world.get_mut::<Health>(e) {
                        h.current = (h.current + 1).min(h.max);
                    }
                    if let Some(mut q) = world.get_mut::<Qi>(e) {
                        q.current = (q.current + 2).min(q.max);
                    }
                }
            }
            PlayableSpecies::PlantSpirit => {
                if st.rooted && ticks.is_multiple_of(6) {
                    if let Some(mut h) = world.get_mut::<Health>(e) {
                        h.current = (h.current + 2).min(h.max);
                    }
                    if let Some(mut q) = world.get_mut::<Qi>(e) {
                        q.current = (q.current + 2).min(q.max);
                    }
                }
                if is_player
                    && ticks > 0
                    && ticks.is_multiple_of(crate::systems::TICKS_PER_DAY)
                    && world
                        .resource::<WorldState>()
                        .sites
                        .get(world.resource::<WorldState>().current_site as usize)
                        .is_some_and(|s| s.faction == "enclave_ghost_town")
                {
                    st.shrine_incense = st.shrine_incense.saturating_add(3);
                    if let Some(mut cd) = world.get_resource_mut::<crate::diyu_celestial::CelestialDiyuState>() {
                        cd.incense_power += 2;
                    }
                    push_log(
                        world,
                        "Ghost-Town residents offer incense beneath your boughs, honoring you as a Walking Shade-Umbrella Deity (+3 Incense).",
                    );
                }
            }
            PlayableSpecies::BronzeAutomaton => {
                if st.overclock_turns > 0 {
                    st.overclock_turns -= 1;
                }
                if st.furnace_fuel > 0 && ticks.is_multiple_of(16) {
                    let in_fight = world
                        .iter_entities()
                        .any(|c| c.contains::<HostileAi>() && c.get::<Dead>().is_none() && c.get::<GridPos>().is_some_and(|p| p.chebyshev(pos) <= 4));
                    if in_fight {
                        st.furnace_fuel -= 1;
                    }
                }
            }
            PlayableSpecies::Human => {}
            PlayableSpecies::HeartDemon => {
                if is_player {
                    let (riding, seized, stolen, hsid_opt, impulse) = world
                        .get_resource::<crate::ascension_paths::AscensionPathsState>()
                        .map_or(
                            (false, false, false, None, crate::ascension_paths::XinmoHostImpulse::Observe),
                            |ap| {
                                (
                                    ap.xinmo.riding_host,
                                    ap.xinmo.seized_body,
                                    ap.xinmo.stolen_identity_active,
                                    ap.xinmo.host_sid,
                                    ap.xinmo.whisper_impulse,
                                )
                            },
                        );
                    if riding {
                        if let Some(hsid) = hsid_opt {
                            if let Some(he) = find_entity_by_stable(world, hsid) {
                                if let Some(hpos) = world.get::<GridPos>(he).copied()
                                    && hpos != pos
                                {
                                    world.entity_mut(e).insert(hpos);
                                }
                                if ticks > 0 && ticks.is_multiple_of(20) {
                                    use crate::ascension_paths::XinmoHostImpulse;
                                    let (eg, og, whisper_txt) = match impulse {
                                        XinmoHostImpulse::Observe => (2, 0, "You listen quietly behind your host's heartbeat (+2% Erosion)."),
                                        XinmoHostImpulse::SeekSolitude => (3, 0, "Your whispers coax your host toward quiet corners (+3% Erosion)."),
                                        XinmoHostImpulse::ProvokeRival => (4, 3, "Your malice stirs petty rage behind their eyes (+4% Erosion, +3% Obsession)."),
                                        XinmoHostImpulse::HoardGreed => (4, 3, "Your hunger sharpens their covetous thoughts (+4% Erosion, +3% Obsession)."),
                                    };
                                    if let Some(mut ap) = world.get_resource_mut::<crate::ascension_paths::AscensionPathsState>() {
                                        ap.xinmo.erosion = (ap.xinmo.erosion + eg).min(100);
                                        ap.xinmo.host_obsession = (ap.xinmo.host_obsession + og).min(100);
                                    }
                                    push_log(world, whisper_txt);
                                }
                            } else {
                                // Ridden host died or vanished: eject parasite safely.
                                if let Some(mut ap) = world.get_resource_mut::<crate::ascension_paths::AscensionPathsState>() {
                                    ap.xinmo.riding_host = false;
                                }
                                world.entity_mut(e).insert(BlocksMovement);
                                if let Some(mut h) = world.get_mut::<Health>(e) {
                                    h.current = (h.current - 10).max(1);
                                }
                                push_log(world, "Your host vessel perishes! You rip free into the shadows (-10 HP).");
                            }
                        }
                    } else if seized && stolen && floor == 0 && !in_ow && ticks > 0 && ticks.is_multiple_of(40) {
                        let sfac = world
                            .resource::<WorldState>()
                            .sites
                            .get(world.resource::<WorldState>().current_site as usize)
                            .map(|s| s.faction.clone())
                            .unwrap_or_default();
                        if !crate::non_human_world::is_non_human_enclave_faction(&sfac) {
                            let p_ord = world
                                .get::<Cultivation>(e)
                                .and_then(|c| world.resource::<ContentRegistry>().realms.get(&c.realm))
                                .map_or(0, |r| r.order);
                            let psid = world.get::<StableId>(e).map_or(0, |s| s.0);
                            let mut probe_hit = 0i32;
                            for cand in world.iter_entities() {
                                if cand.id() == e || cand.get::<Dead>().is_some() || cand.get::<NeutralAi>().is_none() {
                                    continue;
                                }
                                if cand.get::<GridPos>().is_none_or(|cp| cp.chebyshev(pos) > 5) {
                                    continue;
                                }
                                let c_ord = cand
                                    .get::<Cultivation>()
                                    .and_then(|c| world.resource::<ContentRegistry>().realms.get(&c.realm))
                                    .map_or(0, |r| r.order);
                                let c_kind = cand.get::<CreatureKind>().map_or("", |k| k.0.as_str());
                                let is_watcher = matches!(
                                    c_kind,
                                    "sect_elder" | "palace_guard" | "corrupt_censor" | "censorate_inquisitor" | "law_enforcement_elder"
                                );
                                let c_sid = cand.get::<StableId>().map_or(0, |s| s.0);
                                let is_close_friend = psid != 0
                                    && c_sid != 0
                                    && world
                                        .resource::<SocialGraph>()
                                        .get(StableId(c_sid), StableId(psid))
                                        .is_some_and(|r| r.opinion(ticks, crate::systems::TICKS_PER_DAY * 30) >= 25);
                                if c_ord >= p_ord + 2 || is_watcher {
                                    probe_hit = probe_hit.max(6);
                                } else if is_close_friend {
                                    probe_hit = probe_hit.max(3);
                                }
                            }
                            if probe_hit > 0 {
                                let hc = crate::skills::skill_level(world, e, crate::skills::SkillId::HeartCalm);
                                let pres = world.get::<crate::persona_stats::PersonaStats>(e).map_or(50, |ps| ps.presence);
                                let has_mask = world.get::<Body>(e).is_some_and(|b| {
                                    b.equipped().any(|it| {
                                        world.get::<ItemKind>(it).is_some_and(|k| {
                                            k.0.contains("mask") || k.0.contains("veil") || k.0 == "bamboo_hat"
                                        })
                                    })
                                });
                                let mut decay = probe_hit;
                                if hc >= 4 || pres >= 60 {
                                    decay -= 2;
                                }
                                if has_mask {
                                    decay -= 2;
                                }
                                decay = decay.max(1);
                                let new_masq = if let Some(mut ap) = world.get_resource_mut::<crate::ascension_paths::AscensionPathsState>() {
                                    ap.xinmo.masquerade = (ap.xinmo.masquerade - decay).max(0);
                                    ap.xinmo.suspicion_warnings = ap.xinmo.suspicion_warnings.saturating_add(1);
                                    ap.xinmo.masquerade
                                } else {
                                    100
                                };
                                push_log(
                                    world,
                                    format!("Sharp eyes linger on your borrowed face (-{decay}% Masquerade -> {new_masq}%)."),
                                );
                            }
                        }
                    }
                }
            }
        }

        // Write updated NonHumanState before disguise patrol check.
        if let Some(mut dst) = world.get_mut::<NonHumanState>(e) {
            *dst = st.clone();
        }

        // Orthodox settlement reaction when undisguised on floor 0.
        if is_player
            && st.species != PlayableSpecies::Human
            && floor == 0
            && !in_ow
            && ticks > 0
            && ticks.is_multiple_of(15)
        {
            let site_info = {
                let ws = world.resource::<WorldState>();
                if ws.overworld_pos.is_none() {
                    ws.sites.get(ws.current_site as usize).and_then(|s| {
                        matches!(
                            s.kind,
                            SiteKind::Village | SiteKind::MarketTown | SiteKind::ImperialCapital | SiteKind::Sect
                        )
                            .then(|| (s.id, s.name.clone(), s.faction.clone()))
                    })
                } else {
                    None
                }
            };
            if let Some((sid, sname, sfac)) = site_info {
                if crate::non_human_world::is_non_human_enclave_faction(&sfac) {
                    continue;
                }
                if is_socially_disguised(world, e) {
                    if st.warned_at_site.is_some()
                        && let Some(mut dst) = world.get_mut::<NonHumanState>(e)
                    {
                        dst.warned_at_site = None;
                    }
                } else {
                    let nearby_witness = world
                        .iter_entities()
                        .filter(|c| {
                            c.id() != e
                                && c.contains::<NeutralAi>()
                                && c.get::<Dead>().is_none()
                                && c.get::<Companion>().is_none()
                                && c.get::<Faction>().is_some_and(|f| f.0 == sfac)
                                && c.get::<GridPos>().is_some_and(|p| p.chebyshev(pos) <= 7)
                        })
                        .map(|c| c.id())
                        .next();
                    if let Some(guard) = nearby_witness {
                        if st.warned_at_site != Some(sid) {
                            if let Some(mut dst) = world.get_mut::<NonHumanState>(e) {
                                dst.warned_at_site = Some(sid);
                            }
                            push_log(
                                world,
                                format!(
                                    "Lookouts at {sname} gasp at your uncovered non-human aura! Equip a Veil Cloak, shift form, or leave immediately!"
                                ),
                            );
                        } else {
                            crate::social::add_reputation(world, &sfac, -4);
                            let (gname, _) = label(world, guard);
                            if let Ok(mut em) = world.get_entity_mut(guard) {
                                em.remove::<NeutralAi>().insert(HostileAi);
                            }
                            push_log(
                                world,
                                format!("{} cries 'Slay the monster!' as your undisguised form triggers panic at {sname}!", capitalize(&gname)),
                            );
                        }
                    }
                }
            }
        }
    }

    // Phase 20A: Orthodox settlement check if a human player shelters an undisguised non-human companion.
    if floor == 0 && !in_ow && ticks > 0 && ticks.is_multiple_of(15) {
        let player_opt = world
            .iter_entities()
            .find(|e| e.contains::<DirectPlayerControl>() && e.get::<Dead>().is_none())
            .and_then(|e| Some((e.id(), *e.get::<GridPos>()?)));
        if let Some((player, ppos)) = player_opt
            && species_of(world, player) == PlayableSpecies::Human
        {
            crate::non_human_world::check_orthodox_companion_shelter(world, player, ppos);
        }
    }
}

pub fn equip_is_metal(world: &World, item: Entity) -> bool {
    let Some(ik) = world.get::<ItemKind>(item) else { return false };
    let Some(def) = world.resource::<ContentRegistry>().items.get(&ik.0) else { return false };
    matches!(def.material.as_str(), "iron" | "bronze" | "copper" | "stone")
        || matches!(def.id.as_str(), "spirit_iron_ore" | "rusted_jian" | "notched_dao" | "spirit_iron_jian" | "heavy_iron_halberd")
}

pub fn item_is_automaton_fuel(world: &World, item: Entity) -> Option<(u32, i32)> {
    let ik = world.get::<ItemKind>(item)?;
    match ik.0.as_str() {
        "spirit_stone" | "spirit_iron_ore" => Some((45, 18)),
        "mid_spirit_stone" | "earth_fire_essence" | "beast_core" => Some((90, 32)),
        "high_spirit_stone" => Some((160, 60)),
        "immortal_spirit_jade" => Some((300, 120)),
        _ => None,
    }
}

impl crate::sim::Simulation {
    pub(crate) fn player_readonly(&self) -> Option<Entity> {
        let mut out: Option<(u64, Entity)> = None;
        for e in self.world().iter_entities() {
            if e.contains::<DirectPlayerControl>()
                && let Some(id) = e.get::<StableId>()
                && out.is_none_or(|(best, _)| id.0 < best)
            {
                out = Some((id.0, e.id()));
            }
        }
        out.map(|(_, e)| e)
    }

    pub fn player_species(&self) -> PlayableSpecies {
        self.player_readonly()
            .map_or(PlayableSpecies::Human, |p| species_of(self.world(), p))
    }

    pub fn non_human_state(&self) -> Option<&NonHumanState> {
        let p = self.player_readonly()?;
        self.world().get::<NonHumanState>(p)
    }

    pub fn metallic_inventory_items(&self) -> Vec<(Entity, String)> {
        let Some(p) = self.player_readonly() else { return Vec::new() };
        let Some(inv) = self.world().get::<Inventory>(p) else { return Vec::new() };
        inv.items
            .iter()
            .copied()
            .filter(|&it| equip_is_metal(self.world(), it))
            .map(|it| (it, crate::items::display_name(self.world(), it)))
            .collect()
    }

    pub fn fuel_inventory_items(&self) -> Vec<(Entity, String)> {
        let Some(p) = self.player_readonly() else { return Vec::new() };
        let Some(inv) = self.world().get::<Inventory>(p) else { return Vec::new() };
        inv.items
            .iter()
            .copied()
            .filter(|&it| item_is_automaton_fuel(self.world(), it).is_some())
            .map(|it| (it, crate::items::display_name(self.world(), it)))
            .collect()
    }

    pub fn toggle_species_form(&mut self) -> Result<String, String> {
        self.toggle_species_form_inner(true)
    }

    pub(crate) fn toggle_species_form_inner(&mut self, record: bool) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        let Some(st) = self.world().get::<NonHumanState>(p).cloned() else {
            return Err("Only non-human species can shift form or root.".to_string());
        };
        let msg = match st.species {
            PlayableSpecies::SpiritBeast => {
                let req_ord = self.content().realms.get("foundation_establishment").map_or(3, |r| r.order);
                let cur_ord = self
                    .world()
                    .get::<Cultivation>(p)
                    .and_then(|c| self.content().realms.get(&c.realm))
                    .map_or(0, |r| r.order);
                if !st.human_form && cur_ord < req_ord && st.disguise_turns == 0 {
                    return Err("Huaxing human transformation requires Foundation Establishment (or a Huaxing Veil Pill)!".to_string());
                }
                let next = !st.human_form;
                if next && self.world().get::<Qi>(p).is_none_or(|q| q.current < 1) {
                    return Err("Need at least 1 Qi to weave Huaxing human form.".to_string());
                }
                if let Some(mut dst) = self.world_mut().get_mut::<NonHumanState>(p) {
                    dst.human_form = next;
                }
                if let Some(mut app) = self.world_mut().get_mut::<Appearance>(p) {
                    app.sprite = Some(if next { "wanderer" } else { PlayableSpecies::SpiritBeast.default_sprite() }.to_string());
                }
                crate::cultivation::recompute_stats(self.world_mut(), p);
                if next {
                    "Mist swirls around your Yaodan, you condense a human Huaxing guise!".to_string()
                } else {
                    "You release your Huaxing guise and bare your feral spirit-beast claws!".to_string()
                }
            }
            PlayableSpecies::PlantSpirit => {
                if self.in_overworld_map() {
                    return Err("Enter a local tile (>) before taking root.".to_string());
                }
                if st.plant_ring >= PlantRingRank::CenturySpirit && st.rooted {
                    // Century+ Plant Spirits toggle smoothly between Rooted, Human Huaxing, and Treant form.
                    if let Some(mut dst) = self.world_mut().get_mut::<NonHumanState>(p) {
                        dst.rooted = false;
                        dst.human_form = true;
                    }
                    if let Some(mut app) = self.world_mut().get_mut::<Appearance>(p) {
                        app.sprite = Some("wanderer".to_string());
                    }
                    crate::cultivation::recompute_stats(self.world_mut(), p);
                    "You withdraw your roots and step forth in Century-Lotus Huaxing form!".to_string()
                } else if st.human_form {
                    if let Some(mut dst) = self.world_mut().get_mut::<NonHumanState>(p) {
                        dst.human_form = false;
                    }
                    if let Some(mut app) = self.world_mut().get_mut::<Appearance>(p) {
                        app.sprite = Some(PlayableSpecies::PlantSpirit.default_sprite().to_string());
                    }
                    crate::cultivation::recompute_stats(self.world_mut(), p);
                    "You release your Huaxing veil and reveal your spirit-flora crown.".to_string()
                } else {
                    let next = !st.rooted;
                    if let Some(mut dst) = self.world_mut().get_mut::<NonHumanState>(p) {
                        dst.rooted = next;
                    }
                    crate::cultivation::recompute_stats(self.world_mut(), p);
                    if next {
                        "Your tendrils sink deep into the soil, drinking dew and nourishing nearby herbs (+regen & 2x herb growth)!".to_string()
                    } else {
                        "You draw your roots back from the earth.".to_string()
                    }
                }
            }
            PlayableSpecies::SwordSpirit => {
                if st.riding_wielder {
                    return self.detach_wielder_inner(record);
                }
                if let Some(wid) = st.bonded_wielder {
                    if let Some(we) = find_entity_by_stable(self.world(), wid)
                        && let (Some(ppos), Some(wpos)) = (self.world().get::<GridPos>(p).copied(), self.world().get::<GridPos>(we).copied())
                        && ppos.chebyshev(wpos) <= 2
                    {
                        if let Some(mut dst) = self.world_mut().get_mut::<NonHumanState>(p) {
                            dst.riding_wielder = true;
                        }
                        if let Ok(mut pem) = self.world_mut().get_entity_mut(p) {
                            pem.insert(wpos);
                        }
                        self.refresh_vision();
                        "You flash back into your bonded wielder's palm!".to_string()
                    } else {
                        return Err("Move beside your bonded wielder to ride in their grip.".to_string());
                    }
                } else {
                    return Err("Right-click a friendly NPC to forge Sword-Wielder Symbiosis first.".to_string());
                }
            }
            PlayableSpecies::HeartDemon => {
                let (riding, hsid_opt) = self
                    .world()
                    .get_resource::<crate::ascension_paths::AscensionPathsState>()
                    .map_or((false, None), |ap| (ap.xinmo.riding_host, ap.xinmo.host_sid));
                if riding {
                    return self.detach_from_live_host();
                } else if let Some(hsid) = hsid_opt
                    && let Some(he) = find_entity_by_stable(self.world(), hsid)
                    && let (Some(ppos), Some(hpos)) = (self.player_pos(), self.world().get::<GridPos>(he).copied())
                    && ppos.chebyshev(hpos) <= 3
                {
                    return self.anchor_live_host_target(hsid);
                } else {
                    return Err("Pick a living vessel in Species & Kin (or within 3 tiles) to slip inside their Mind-Sea.".to_string());
                }
            }
            _ => return Err("This species does not toggle an alternate form.".to_string()),
        };
        if record {
            self.push_replay(ReplayCommand::ToggleSpeciesForm);
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn devour_metal_item(&mut self, item: Entity) -> Result<String, String> {
        self.devour_metal_inner(item, true)
    }

    pub(crate) fn devour_metal_inner(&mut self, item: Entity, record: bool) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::SwordSpirit {
            return Err("Only a Sword Spirit (Qi Ling) can devour metal directly.".to_string());
        }
        let item_sid = self.world().get::<StableId>(item).map_or(0, |s| s.0);
        let in_bag = self.world().get::<Inventory>(p).is_some_and(|inv| inv.items.contains(&item));
        if !in_bag || !equip_is_metal(self.world(), item) {
            return Err("Select an unequipped metallic weapon or ore in your pack.".to_string());
        }
        let item_name = crate::items::display_name(self.world(), item);
        let val = self
            .world()
            .get::<ItemKind>(item)
            .and_then(|k| self.content().items.get(&k.0))
            .map_or(20, |d| d.value.max(15));
        let gain_int = ((val / 4) as u8).clamp(25, 65);
        let gain_abs = (val / 3).max(8);

        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(p)
            && let Some(idx) = inv.items.iter().position(|&e| e == item)
        {
            inv.items.remove(idx);
        }
        if let Ok(em) = self.world_mut().get_entity_mut(item) {
            em.despawn();
        }
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.blade_integrity = st.blade_integrity.saturating_add(gain_int).min(100);
            st.metal_absorbed = st.metal_absorbed.saturating_add(gain_abs);
        }
        crate::cultivation::recompute_stats(self.world_mut(), p);
        crate::skills::practice(self.world_mut(), p, crate::skills::SkillId::Swordplay, 2);
        crate::skills::practice(self.world_mut(), p, crate::skills::SkillId::SpiritForging, 2);
        if record {
            self.push_replay(ReplayCommand::DevourMetal(item_sid));
        }
        let (int, abs) = self
            .world()
            .get::<NonHumanState>(p)
            .map_or((100, 0), |s| (s.blade_integrity, s.metal_absorbed));
        let msg = format!("You refine and devour the {item_name}, Blade Integrity {int}%, Essence {abs}!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn bond_wielder(&mut self, npc: Entity) -> Result<String, String> {
        self.bond_wielder_inner(npc, true)
    }

    pub(crate) fn bond_wielder_inner(&mut self, npc: Entity, record: bool) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::SwordSpirit {
            return Err("Only a Sword Spirit can bond a mortal Wielder.".to_string());
        }
        if npc == p || self.world().get::<Dead>(npc).is_some() || self.world().get::<HostileAi>(npc).is_some() {
            return Err("Target must be a living non-hostile person.".to_string());
        }
        let (Some(ppos), Some(npos)) = (self.world().get::<GridPos>(p).copied(), self.world().get::<GridPos>(npc).copied()) else {
            return Err("No valid position.".to_string());
        };
        if ppos.chebyshev(npos) > 1 {
            return Err("Hover beside a willing wielder first.".to_string());
        }
        let (Some(psid), Some(nsid)) = (self.world().get::<StableId>(p).copied(), self.world().get::<StableId>(npc).copied()) else {
            return Err("Missing stable id.".to_string());
        };
        let nname = label(self.world(), npc).0;
        let power_bonus = self
            .world()
            .get::<NonHumanState>(p)
            .map_or(3, |s| 3 + (s.metal_absorbed / 30) as i32);

        if let Some(mut c) = self.world_mut().get_mut::<Combat>(npc) {
            c.damage.min += power_bonus;
            c.damage.max += power_bonus + 1;
            c.accuracy = (c.accuracy + 12).min(100);
            c.armor += 2;
        }
        if let Ok(mut em) = self.world_mut().get_entity_mut(npc) {
            em.remove::<(NeutralAi, Home)>().insert(Companion { leader: psid.0 });
        }
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.bonded_wielder = Some(nsid.0);
            st.riding_wielder = true;
        }
        if let Ok(mut pem) = self.world_mut().get_entity_mut(p) {
            pem.insert(npos);
        }
        {
            let mut graph = self.world_mut().resource_mut::<SocialGraph>();
            graph.bond(psid, nsid, crate::social::Bond::Friend);
        }
        crate::social::remember(self.world_mut(), npc, p, "attuned to sentient sword", 25, true);
        self.refresh_vision();
        if record {
            self.push_replay(ReplayCommand::BondWielder(nsid.0));
        }
        let msg = format!(
            "Sword-Spirit Symbiosis! You settle cleanly into {}'s grip (+{power_bonus} wielder damage, +autonomous guard)!",
            capitalize(&nname)
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn detach_wielder(&mut self) -> Result<String, String> {
        self.detach_wielder_inner(true)
    }

    pub(crate) fn detach_wielder_inner(&mut self, record: bool) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::SwordSpirit {
            return Err("Only a Sword Spirit rides a Wielder.".to_string());
        }
        let ppos = self.player_pos().ok_or("Nowhere to hover.")?;
        let (was_riding, wid) = self
            .world()
            .get::<NonHumanState>(p)
            .map_or((false, None), |s| (s.riding_wielder, s.bonded_wielder));
        if !was_riding {
            return Err("You are already hovering solo.".to_string());
        }
        let free = self.nearest_free_cell_except(ppos.step(Direction::E), &[p]).unwrap_or(ppos);
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.riding_wielder = false;
        }
        if let Some(w) = wid.and_then(|id| find_entity_by_stable(self.world(), id))
            && let Ok(mut wem) = self.world_mut().get_entity_mut(w)
        {
            wem.insert(ppos);
        }
        if let Ok(mut pem) = self.world_mut().get_entity_mut(p) {
            pem.insert(free);
        }
        self.refresh_vision();
        if record {
            self.push_replay(ReplayCommand::DetachWielder);
        }
        let msg = "You spring from your wielder's scabbard and hover free in solo sword-flight!".to_string();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn wielder_whisper_dao(&mut self) -> Result<String, String> {
        self.wielder_whisper_dao_inner(true)
    }

    pub(crate) fn wielder_whisper_dao_inner(&mut self, record: bool) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::SwordSpirit {
            return Err("Only a Sword Spirit can whisper sword-Dao to a Wielder.".to_string());
        }
        let wid = self
            .world()
            .get::<NonHumanState>(p)
            .and_then(|s| s.bonded_wielder)
            .ok_or("Bond an NPC Wielder first.")?;
        let we = find_entity_by_stable(self.world(), wid).ok_or("Your bonded Wielder is not nearby.")?;
        let paid = self.world_mut().get_mut::<Qi>(p).is_some_and(|mut q| {
            if q.current >= 3 {
                q.current -= 3;
                true
            } else {
                false
            }
        });
        if !paid {
            return Err("Need 3 Qi to transmit Sword-Dao insight.".to_string());
        }
        if let Some(mut h) = self.world_mut().get_mut::<Health>(we) {
            h.current = (h.current + 6).min(h.max);
        }
        if let Some(mut q) = self.world_mut().get_mut::<Qi>(we) {
            q.current = (q.current + 6).min(q.max);
        }
        crate::social::remember(self.world_mut(), we, p, "imparted sword-dao", 8, true);
        crate::cultivation::gain_soul_exp(self.world_mut(), p, 8);
        if record {
            self.push_replay(ReplayCommand::WhisperWielderDao);
        }
        let wname = label(self.world(), we).0;
        let msg = format!("You hum ancient sword-Dao into {}'s spirit-sea (+6 Wielder HP/Qi, +8 Soul exp)!", capitalize(&wname));
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn stitch_corpse_flesh(&mut self, corpse: Entity) -> Result<String, String> {
        self.stitch_corpse_inner(corpse, true)
    }

    pub(crate) fn stitch_corpse_inner(&mut self, corpse: Entity, record: bool) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::YinGhost {
            return Err("Only an awakened Yin Jiangshi can stitch corpses into their frame.".to_string());
        }
        if self.world().get::<Dead>(corpse).is_none() || self.world().get::<Corpse>(corpse).is_none() {
            return Err("Need an intact corpse nearby.".to_string());
        }
        let (Some(ppos), Some(cpos)) = (self.world().get::<GridPos>(p).copied(), self.world().get::<GridPos>(corpse).copied()) else {
            return Err("No valid corpse position.".to_string());
        };
        if ppos.chebyshev(cpos) > 1 {
            return Err("Stand beside the corpse to stitch its tendons.".to_string());
        }
        let csid = self.world().get::<StableId>(corpse).map_or(0, |s| s.0);
        let cname = label(self.world(), corpse).0;
        let is_metal_corpse = self
            .world()
            .get::<CreatureKind>(corpse)
            .is_some_and(|k| k.0.contains("automaton") || k.0.contains("puppet"))
            || self
                .world()
                .get::<NonHumanState>(corpse)
                .is_some_and(|s| s.species == PlayableSpecies::BronzeAutomaton);
        let is_beast_corpse = self
            .world()
            .get::<Faction>(corpse)
            .is_some_and(|f| f.0 == "beasts")
            || self
                .world()
                .get::<NonHumanState>(corpse)
                .is_some_and(|s| s.species == PlayableSpecies::SpiritBeast);
        if let Ok(em) = self.world_mut().get_entity_mut(corpse) {
            em.despawn();
        }
        let mut clash_note = String::new();
        if is_metal_corpse {
            if let Some(mut h) = self.world_mut().get_mut::<Health>(p) {
                h.current = (h.current - 3).max(1);
            }
            crate::surfaces::place_surface(
                self.world_mut(),
                ppos,
                crate::surfaces::SurfaceKind::AlcoholSpill,
                Some(8),
            );
            clash_note = " CRACK! You chip a fang on bronze gears and cough up flammable Rancid Gear-Oil (-3 HP)!".to_string();
        } else {
            let bonus_hp = if is_beast_corpse { 5 } else { 3 };
            if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
                st.stitched_hp = (st.stitched_hp + bonus_hp).min(24);
            }
            if is_beast_corpse {
                clash_note = " Fox-tail agility and tiger-claw sinews knit into your undead frame (+2 bonus max HP)!".to_string();
            }
        }
        let _ = crate::meridians::mend_limbs(self.world_mut(), p, 1);
        let _ = crate::meridians::mend(self.world_mut(), p, 1);
        crate::cultivation::recompute_stats(self.world_mut(), p);
        if !is_metal_corpse && let Some(mut h) = self.world_mut().get_mut::<Health>(p) {
            h.current = (h.current + 12).min(h.max);
        }
        crate::cultivation::add_heart_demon(self.world_mut(), p, 4, -5);
        if record {
            self.push_replay(ReplayCommand::StitchCorpse(csid));
        }
        let msg = format!("You graft {cname}'s sinews into your Jiangshi frame!{clash_note}");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn stoke_chest_furnace(&mut self, item: Entity) -> Result<String, String> {
        self.stoke_furnace_inner(Some(item), true)
    }

    pub fn stoke_chest_furnace_from_pouch(&mut self) -> Result<String, String> {
        self.stoke_furnace_inner(None, true)
    }

    pub(crate) fn stoke_furnace_inner(&mut self, item: Option<Entity>, record: bool) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::BronzeAutomaton {
            return Err("Only a Bronze Automaton operates an internal Chest Core-Furnace.".to_string());
        }
        let (fuel_gain, qi_gain, label_used, item_sid) = match item {
            Some(it) => {
                let in_bag = self.world().get::<Inventory>(p).is_some_and(|inv| inv.items.contains(&it));
                let Some((fg, qg)) = item_is_automaton_fuel(self.world(), it).filter(|_| in_bag) else {
                    return Err("Pick a spirit stone, ore, beast core, or flame essence to stoke the furnace.".to_string());
                };
                let name = crate::items::display_name(self.world(), it);
                let sid = self.world().get::<StableId>(it).map_or(0, |s| s.0);
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(p)
                    && let Some(idx) = inv.items.iter().position(|&e| e == it)
                {
                    inv.items.remove(idx);
                }
                if let Ok(em) = self.world_mut().get_entity_mut(it) {
                    em.despawn();
                }
                (fg, qg, name, sid)
            }
            None => {
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(p)
                    .is_some_and(|mut w| w.spend(CurrencyKind::SpiritStone, 1));
                if !paid {
                    return Err("Carry a spirit stone in pack or pouch to stoke your Chest Core-Furnace.".to_string());
                }
                (45, 20, "spirit stone from pouch".to_string(), 0)
            }
        };

        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.furnace_fuel = st.furnace_fuel.saturating_add(fuel_gain);
        }
        let _ = crate::meridians::mend_limbs(self.world_mut(), p, 1);
        crate::cultivation::recompute_stats(self.world_mut(), p);
        if let Some(mut q) = self.world_mut().get_mut::<Qi>(p) {
            q.current = (q.current + qi_gain).min(q.max);
        }
        if let Some(mut h) = self.world_mut().get_mut::<Health>(p) {
            h.current = (h.current + 10).min(h.max);
        }
        if record {
            self.push_replay(ReplayCommand::StokeFurnace(item_sid));
        }
        let fuel = self.world().get::<NonHumanState>(p).map_or(0, |s| s.furnace_fuel);
        let msg = format!("Chest furnace roars on {label_used} (+{fuel_gain} fuel -> {fuel}, +{qi_gain} Qi, +10 HP)!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn species_phase_step(&mut self, dir: Direction) -> Result<String, String> {
        self.phase_step_inner(dir, true)
    }

    pub(crate) fn phase_step_inner(&mut self, dir: Direction, record: bool) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::YinGhost {
            return Err("Only a Yin Ghost / Jiangshi can phase through solid barriers.".to_string());
        }
        if self.in_overworld_map() {
            return Err("Step down onto a local map before phasing through walls.".to_string());
        }
        let pos = self.player_pos().ok_or("No position.")?;
        let mid = pos.step(dir);
        let dest = mid.step(dir);
        let (w, h) = (self.tile_map().width(), self.tile_map().height());
        if mid.x <= 0 || mid.y <= 0 || mid.x >= w - 1 || mid.y >= h - 1 || !self.tile_map().in_bounds(dest) {
            return Err("Outer world boundaries resist ghost phasing.".to_string());
        }
        if !self.tile_map().is_walkable(dest) {
            return Err("Solid bedrock lies beyond that wall, you need open floor on the far side.".to_string());
        }
        let blocked = self.entity_views().into_iter().any(|v| v.is_creature && !v.dead && v.pos == dest);
        if blocked {
            return Err("Something stands directly on the landing tile.".to_string());
        }
        let sealed = {
            let sid = self.world().get::<StableId>(p).map_or(0, |s| s.0);
            let reg = self.world().resource::<ContentRegistry>();
            self.world().iter_entities().any(|er| {
                let Some(fpos) = er.get::<GridPos>() else { return false };
                let Some(pf) = er.get::<PlacedFormation>() else { return false };
                let Some(def) = reg.formations.get(&pf.def_id) else { return false };
                def.kind == crate::content::FormationKind::SealingArray
                    && pf.owner_id != sid
                    && pf.spirit_stones > 0
                    && pos.chebyshev(*fpos) <= def.radius
                    && dest.chebyshev(*fpos) > def.radius
            })
        };
        if sealed {
            return Err("An active Sealing Array bars ghost phasing across its boundary!".to_string());
        }
        let paid = self.world_mut().get_mut::<Qi>(p).is_some_and(|mut q| {
            if q.current >= 2 {
                q.current -= 2;
                true
            } else {
                false
            }
        });
        if !paid {
            return Err("Need 2 Qi to phase through stone or closed doors.".to_string());
        }
        if let Ok(mut pem) = self.world_mut().get_entity_mut(p) {
            pem.insert((dest, AutoTravel(None)));
        }
        self.refresh_vision();
        if record {
            self.push_replay(ReplayCommand::GhostPhase(dir));
        }
        let msg = "Yin mist dissolves your frame, you drift straight through the barrier!".to_string();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Install an auxiliary bronze arm pair (up to 6 hands/arms total) on a Bronze Automaton.
    pub(crate) fn install_bronze_arm(world: &mut World, actor: Entity) -> Result<(), String> {
        let slot_num = {
            let Some(mut st) = world.get_mut::<NonHumanState>(actor) else {
                return Err("Only a Sundered Bronze Automaton can bolt on extra war-arms.".to_string());
            };
            if st.species != PlayableSpecies::BronzeAutomaton {
                return Err("Only a Sundered Bronze Automaton can bolt on extra war-arms.".to_string());
            }
            if st.extra_arms_installed >= 2 {
                return Err("Your shoulder rack already holds the maximum six bronze arms!".to_string());
            }
            let s = 5 + st.extra_arms_installed;
            st.extra_arms_installed += 1;
            s
        };
        if let Some(mut body) = world.get_mut::<Body>(actor) {
            body.parts.push(BodyPart {
                id: format!("aux_hand_{slot_num}"),
                name: format!("auxiliary hand #{slot_num}"),
                kind: "hand".to_string(),
                internal: false,
                condition: PartCondition::Healthy,
                equipped: None,
            });
            body.parts.push(BodyPart {
                id: format!("aux_arm_{slot_num}"),
                name: format!("auxiliary bronze arm #{slot_num}"),
                kind: "arm".to_string(),
                internal: false,
                condition: PartCondition::Healthy,
                equipped: None,
            });
        }
        Ok(())
    }
}

pub fn tick_species_world_idle_safe(_world: &mut World, _actor: Entity, _outcome: &TurnOutcome) {}

/// Phase 20B: Canonical hotbar-bindable racial technique id for each non-human species.
pub fn racial_skill_id(sp: PlayableSpecies) -> Option<&'static str> {
    match sp {
        PlayableSpecies::Human => None,
        PlayableSpecies::SpiritBeast => Some("yao_feral_pounce"),
        PlayableSpecies::PlantSpirit => Some("plant_vine_snare"),
        PlayableSpecies::YinGhost => Some("jiangshi_yin_grasp"),
        PlayableSpecies::BronzeAutomaton => Some("automaton_spirit_cannon"),
        PlayableSpecies::SwordSpirit => Some("sword_spirit_clone_slash"),
        PlayableSpecies::HeartDemon => Some("xinmo_mind_shatter"),
    }
}

impl crate::sim::Simulation {
    /// Phase 20B: Bind the protagonist's signature racial technique directly onto their hotbar `Techniques`.
    pub fn bind_racial_hotbar_skill(&mut self) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        let sp = species_of(self.world(), p);
        let Some(tid) = racial_skill_id(sp) else {
            return Err("Human cultivators learn arts from manuals or the Dao Forge.".to_string());
        };
        if !self.content().techniques.contains_key(tid) {
            return Err(format!("Racial technique `{tid}` missing from core mods."));
        }
        let added = match self.world_mut().get_mut::<Techniques>(p) {
            Some(mut t) => {
                if t.0.iter().any(|x| x == tid) {
                    false
                } else {
                    t.0.push(tid.to_string());
                    true
                }
            }
            None => {
                self.world_mut().entity_mut(p).insert(Techniques(vec![tid.to_string()]));
                true
            }
        };
        let tname = self.content().techniques.get(tid).map_or(tid, |d| d.name.as_str());
        let msg = if added {
            format!("Bound racial art [{tname}] directly to your hotbar ([1]-[8])!")
        } else {
            format!("[{tname}] is already bound to your hotbar.")
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    // --- Spirit Beast (Yao) ---
    pub fn select_yao_lineage(&mut self, lineage: YaoLineage) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::SpiritBeast {
            return Err("Only a Spirit Beast (Yao) awakens a beast lineage.".to_string());
        }
        if lineage == YaoLineage::Unawakened {
            return Err("Choose a valid Yao bloodline.".to_string());
        }
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.yao_lineage = lineage;
        }
        crate::cultivation::recompute_stats(self.world_mut(), p);
        let msg = format!("Your Yaodan roars! Awakened the {} bloodline.", lineage.label());
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn attempt_huaxing_tribulation(&mut self) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        if species_of(self.world(), p) != PlayableSpecies::SpiritBeast {
            return Err("Only a Spirit Beast faces the Huaxing Transformation Tribulation.".to_string());
        }
        if self.world().get::<NonHumanState>(p).is_some_and(|s| s.huaxing_tribulation_cleared) {
            return Err("You have already conquered the Huaxing Transformation Tribulation.".to_string());
        }
        let realm_ord = self
            .world()
            .get::<Cultivation>(p)
            .and_then(|c| self.content().realms.get(&c.realm))
            .map_or(0, |r| r.order);
        if realm_ord < 3 {
            return Err("Huaxing Transformation Tribulation requires Foundation Establishment or higher.".to_string());
        }
        let max_hp = self.world().get::<Health>(p).map_or(20, |h| h.max);
        let bolt = (max_hp / 5).max(4);
        if let Some(mut h) = self.world_mut().get_mut::<Health>(p) {
            h.current = (h.current - bolt).max(1);
            h.max += 6;
        }
        if let Some(mut q) = self.world_mut().get_mut::<Qi>(p) {
            q.max += 8;
        }
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.huaxing_tribulation_cleared = true;
            st.human_form = true;
        }
        if let Some(mut app) = self.world_mut().get_mut::<Appearance>(p) {
            app.sprite = Some("wanderer".to_string());
        }
        crate::cultivation::recompute_stats(self.world_mut(), p);
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_SPECIES_OR_XINMO_ACT);
        {
            let mut pq = self.world_mut().resource_mut::<crate::scene_popups::ScenePopupQueue>();
            pq.push_vfx(crate::scene_popups::VfxEvent::TribulationPillar { x: ppos.x, y: ppos.y, shockwave: true });
            pq.push_vfx(crate::scene_popups::VfxEvent::CameraPulse { shake_px: 5, duration_ms: 260, flash_slot: 30 });
        }
        let msg = format!("Huaxing Tribulation shattered (-{bolt} HP)! Permanent zero-upkeep human guise unlocked (+6 Max HP, +8 Max Qi)!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn parley_wild_beasts(&mut self) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::SpiritBeast {
            return Err("Only a Spirit Beast can parley directly with wild beasts.".to_string());
        }
        let cur_day = self.world().resource::<GameTime>().day() as u32 + 1;
        if self.world().get::<NonHumanState>(p).is_some_and(|s| s.last_parley_day >= cur_day) {
            return Err("Your sovereign Yao roar needs a day to recover before parleying again.".to_string());
        }
        let paid_qi = self.world_mut().get_mut::<Qi>(p).is_some_and(|mut q| {
            if q.current >= 6 { q.current -= 6; true } else { false }
        });
        if !paid_qi {
            return Err("Need 6 Qi to emit a sovereign Yao parley roar.".to_string());
        }
        let beasts: Vec<Entity> = self
            .world()
            .iter_entities()
            .filter(|e| {
                e.get::<Dead>().is_none()
                    && e.contains::<HostileAi>()
                    && e.get::<Faction>().is_some_and(|f| f.0 == "beasts")
            })
            .map(|e| e.id())
            .collect();
        let count = beasts.len();
        for be in beasts {
            if let Ok(mut em) = self.world_mut().get_entity_mut(be) {
                em.remove::<HostileAi>().insert(NeutralAi);
            }
        }
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.yao_parley_active = true;
            st.last_parley_day = cur_day;
        }
        let msg = format!("You emit a sovereign Yao roar! {count} wild beast(s) lower their fangs and turn neutral.");
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_SPECIES_OR_XINMO_ACT);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    // --- Plant / Shrine Spirit ---
    pub fn claim_plant_shrine(&mut self) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        if species_of(self.world(), p) != PlayableSpecies::PlantSpirit {
            return Err("Only a Plant / Shrine Spirit claims incense shrines.".to_string());
        }
        let cur_day = self.world().resource::<GameTime>().day() as u32 + 1;
        let (was_claimed, last_day) = self
            .world()
            .get::<NonHumanState>(p)
            .map_or((false, 0), |s| (s.shrine_claimed, s.last_shrine_claim_day));
        if was_claimed && last_day >= cur_day {
            return Err("Pilgrims have already offered today's incense. Return tomorrow.".to_string());
        }
        let gain = if was_claimed { 6 } else { 12 };
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.shrine_claimed = true;
            st.last_shrine_claim_day = cur_day;
            st.shrine_incense = st.shrine_incense.saturating_add(gain);
        }
        if let Some(mut cd) = self.world_mut().get_resource_mut::<crate::diyu_celestial::CelestialDiyuState>() {
            cd.incense_power += ((gain / 2) as i32).max(1);
        }
        if !was_claimed && self.content().furniture.contains_key("wayside_shrine") {
            let spot = self.nearest_free_cell_except(ppos.step(Direction::E), &[p]).unwrap_or(ppos);
            let _ = crate::furniture::spawn_furniture(self.world_mut(), "wayside_shrine", None, spot, None, false, None);
        }
        let inc = self.world().get::<NonHumanState>(p).map_or(0, |s| s.shrine_incense);
        let msg = format!("Pilgrims whisper prayers to your boughs! Shrine Incense: {inc} (+4/day passive).");
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_SPECIES_OR_XINMO_ACT);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn ascend_plant_ring(&mut self) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::PlantSpirit {
            return Err("Only a Plant Spirit grows Thousand-Year Wood Rings.".to_string());
        }
        let cur = self.world().get::<NonHumanState>(p).map_or(PlantRingRank::Sapling, |s| s.plant_ring);
        let (Some(next), Some(cost)) = (cur.next(), cur.next_cost()) else {
            return Err("You have already reached World-Tree Sovereign!".to_string());
        };
        let have = self.world().get::<NonHumanState>(p).map_or(0, |s| s.shrine_incense);
        if have < cost {
            return Err(format!("Need {cost} Shrine Incense to grow into {} (have {have}).", next.label()));
        }
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.shrine_incense -= cost;
            st.plant_ring = next;
        }
        crate::cultivation::recompute_stats(self.world_mut(), p);
        let msg = format!("An ancient jade wood-ring seals around your spirit core! Ascended to {}!", next.label());
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn plant_seed_clone(&mut self) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        if species_of(self.world(), p) != PlayableSpecies::PlantSpirit {
            return Err("Only a Plant Spirit anchors a Living Seed-Clone.".to_string());
        }
        let have = self.world().get::<NonHumanState>(p).map_or(0, |s| s.shrine_incense);
        if have < 15 {
            return Err("Need 15 Shrine Incense to weave a Living Seed-Clone.".to_string());
        }
        let site_id = self.world_state().current_site;
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.shrine_incense -= 15;
            st.seed_clone_pos = Some((site_id, ppos));
        }
        let msg = format!("Buried a luminous Living Seed-Clone at [{},{}] (backup rebirth anchored!).", ppos.x, ppos.y);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn trigger_seed_clone_revive(&mut self) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        let Some(_) = self.world().get::<NonHumanState>(p).and_then(|s| s.seed_clone_pos) else {
            return Err("No Living Seed-Clone planted yet.".to_string());
        };
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.seed_clone_pos = None;
        }
        if let Some(mut h) = self.world_mut().get_mut::<Health>(p) {
            h.current = (h.max * 65 / 100).max(h.current).min(h.max);
        }
        if let Some(mut q) = self.world_mut().get_mut::<Qi>(p) {
            q.current = (q.max * 65 / 100).max(q.current).min(q.max);
        }
        if let Ok(mut em) = self.world_mut().get_entity_mut(p) {
            em.remove::<CombatStatus>();
        }
        let msg = "Your Living Seed-Clone bursts open in emerald light, renewing 65% HP/Qi and clearing binds!".to_string();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn cast_plant_vine_snare(&mut self) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        if species_of(self.world(), p) != PlayableSpecies::PlantSpirit {
            return Err("Only a Plant Spirit casts Vine-Snare.".to_string());
        }
        let paid = self.world_mut().get_mut::<Qi>(p).is_some_and(|mut q| {
            if q.current >= 5 { q.current -= 5; true } else { false }
        });
        if !paid {
            return Err("Need 5 Qi to cast Vine-Snare.".to_string());
        }
        let ring = self.world().get::<NonHumanState>(p).map_or(1, |s| s.plant_ring.rank_u8());
        let target = self
            .world()
            .iter_entities()
            .filter_map(|e| {
                (e.contains::<HostileAi>() && e.get::<Dead>().is_none())
                    .then(|| e.get::<GridPos>().copied())
                    .flatten()
                    .filter(|gp| gp.chebyshev(ppos) <= 4)
                    .map(|gp| (e.id(), gp))
            })
            .min_by_key(|(_, gp)| gp.chebyshev(ppos));
        if let Some((te, tpos)) = target {
            let dmg = (5 + ring as i32 * 3)
                .max(crate::cultivation::realm_scale_atk(self.world(), p) * (45 + ring as i32 * 8) / 100);
            crate::systems::deal_systemic_damage(self.world_mut(), te, Some(p), dmg);
            if self.world().get::<Dead>(te).is_none() {
                self.world_mut().entity_mut(te).insert(CombatStatus { stunned_turns: 0, rooted_turns: 3 });
            }
            self.world_mut().resource_mut::<crate::scene_popups::ScenePopupQueue>().push_vfx(
                crate::scene_popups::VfxEvent::CellBurst { cx: tpos.x, cy: tpos.y, cells: vec![(tpos.x, tpos.y)], motif: "petal_swirl".to_string(), color_slot: 20, shockwave: false },
            );
            let msg = format!("Thorny spirit-vines bind a foe for 3 turns (-{dmg} HP)!");
            push_log(self.world_mut(), msg.clone());
            Ok(msg)
        } else {
            Ok("Spirit-vines ripple across the soil, finding no hostile within 4 tiles.".to_string())
        }
    }

    pub fn cast_plant_spore_cloud(&mut self) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        if species_of(self.world(), p) != PlayableSpecies::PlantSpirit {
            return Err("Only a Plant Spirit releases Spore-Clouds.".to_string());
        }
        let paid = self.world_mut().get_mut::<Qi>(p).is_some_and(|mut q| {
            if q.current >= 5 { q.current -= 5; true } else { false }
        });
        if !paid {
            return Err("Need 5 Qi to release Spore-Cloud.".to_string());
        }
        for d in Direction::ALL {
            let tp = ppos.step(d);
            if self.tile_map().in_bounds(tp) {
                crate::surfaces::place_surface(self.world_mut(), tp, crate::surfaces::SurfaceKind::PoisonMist, Some(10));
            }
        }
        let msg = "Emerald pollen spores bloom around you (heals Plant Spirits, poisons foes)!".to_string();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    // --- Yin Ghost / Jiangshi ---
    pub fn feed_blood_qi(&mut self) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        if species_of(self.world(), p) != PlayableSpecies::YinGhost {
            return Err("Only a Yin Ghost / Jiangshi drinks Blood-Qi.".to_string());
        }
        let corpse = self
            .world()
            .iter_entities()
            .find(|e| e.contains::<Dead>() && e.contains::<Corpse>() && e.get::<GridPos>().is_some_and(|cp| cp.chebyshev(ppos) <= 1))
            .map(|e| e.id())
            .ok_or("Stand beside an intact corpse to drain Blood-Qi.")?;
        let is_metal_corpse = self
            .world()
            .get::<CreatureKind>(corpse)
            .is_some_and(|k| k.0.contains("automaton") || k.0.contains("puppet"))
            || self
                .world()
                .get::<NonHumanState>(corpse)
                .is_some_and(|s| s.species == PlayableSpecies::BronzeAutomaton);
        let is_beast_corpse = self
            .world()
            .get::<Faction>(corpse)
            .is_some_and(|f| f.0 == "beasts")
            || self
                .world()
                .get::<NonHumanState>(corpse)
                .is_some_and(|s| s.species == PlayableSpecies::SpiritBeast);
        let _ = self.world_mut().despawn(corpse);
        if is_metal_corpse {
            if let Some(mut h) = self.world_mut().get_mut::<Health>(p) {
                h.current = (h.current - 3).max(1);
            }
            crate::surfaces::place_surface(
                self.world_mut(),
                ppos,
                crate::surfaces::SurfaceKind::AlcoholSpill,
                Some(8),
            );
            let msg = "CRACK! You bite a Bronze Automaton corpse, chip a fang (-3 HP), and cough flammable Rancid Gear-Oil!".to_string();
            push_log(self.world_mut(), msg.clone());
            return Ok(msg);
        }
        let bq_gain = if is_beast_corpse { 35 } else { 25 };
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.blood_qi = st.blood_qi.saturating_add(bq_gain);
        }
        if let Some(mut h) = self.world_mut().get_mut::<Health>(p) {
            h.current = (h.current + 14).min(h.max);
        }
        if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(p) {
            c.karma -= 2;
        }
        let bq = self.world().get::<NonHumanState>(p).map_or(0, |s| s.blood_qi);
        let beast_note = if is_beast_corpse { " Fox-tail agility surges (+10 bonus Blood-Qi)!" } else { "" };
        let msg = format!("You drain cold Blood-Qi from the corpse (+{bq_gain} Blood-Qi -> {bq}, +14 HP, -2 Karma).{beast_note}");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn evolve_jiangshi_rank(&mut self) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::YinGhost {
            return Err("Only a Yin Ghost / Jiangshi undergoes Corpse Evolution.".to_string());
        }
        let cur = self.world().get::<NonHumanState>(p).map_or(JiangshiRank::WhiteHair, |s| s.jiangshi_rank);
        let (Some(next), Some(cost)) = (cur.next(), cur.next_cost()) else {
            return Err("You already stand as a Drought-Demon (Hanba)!".to_string());
        };
        let have = self.world().get::<NonHumanState>(p).map_or(0, |s| s.blood_qi);
        if have < cost {
            return Err(format!("Need {cost} Blood-Qi to evolve into {} (have {have}).", next.label()));
        }
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.blood_qi -= cost;
            st.jiangshi_rank = next;
        }
        crate::cultivation::recompute_stats(self.world_mut(), p);
        let extra = match next {
            JiangshiRank::IronSkin => " (Sunlight burn halved!)",
            JiangshiRank::FlyingJiangshi => " (Overworld Flight unlocked!)",
            JiangshiRank::DroughtHanba => " (Sunlight immunity achieved!)",
            _ => "",
        };
        let msg = format!("Corpse Evolution! Your Yin frame ascends to {}{extra}!", next.label());
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn raise_corpse_thrall(&mut self) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        if species_of(self.world(), p) != PlayableSpecies::YinGhost {
            return Err("Only a Yin Ghost / Jiangshi raises Corpse-Thralls.".to_string());
        }
        let live_thralls: Vec<u64> = self
            .world()
            .get::<NonHumanState>(p)
            .map(|s| {
                let ow_party = &self.world().resource::<crate::world_sim::WorldState>().overworld_party;
                s.corpse_thrall_sids
                    .iter()
                    .copied()
                    .filter(|&sid| {
                        let on_floor = self
                            .world()
                            .get_resource::<crate::social::StableIndex>()
                            .and_then(|idx| idx.get(StableId(sid)))
                            .is_some_and(|e| self.world().get::<Dead>(e).is_none());
                        let in_party = ow_party.iter().any(|m| m.id == sid);
                        on_floor || in_party
                    })
                    .collect()
            })
            .unwrap_or_default();
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.corpse_thrall_sids = live_thralls;
        }
        let cur_thralls = self.world().get::<NonHumanState>(p).map_or(0, |s| s.corpse_thrall_sids.len());
        if cur_thralls >= 2 {
            return Err("Your Jiangshi thrall cap (2 thralls) is already full.".to_string());
        }
        let corpse = self
            .world()
            .iter_entities()
            .find(|e| e.contains::<Dead>() && e.contains::<Corpse>() && e.get::<GridPos>().is_some_and(|cp| cp.chebyshev(ppos) <= 1))
            .map(|e| e.id())
            .ok_or("Stand beside an intact corpse to raise a Jiangshi Thrall.")?;
        let cpos = self.world().get::<GridPos>(corpse).copied().unwrap_or(ppos);
        let _ = self.world_mut().despawn(corpse);
        let psid = self.world().get::<StableId>(p).map_or(0, |s| s.0);
        let te = self
            .spawn_creature("moss_jiangshi", cpos, false)
            .or_else(|_| self.spawn_creature("playable_jiangshi", cpos, false))
            .map_err(|e| format!("{e}"))?;
        let tsid = self.world().get::<StableId>(te).map_or(0, |s| s.0);
        {
            let mut em = self.world_mut().entity_mut(te);
            em.remove::<HostileAi>();
            em.insert((
                DisplayName(format!("Jiangshi Thrall #{}", (tsid % 90) + 10)),
                Companion { leader: psid },
            ));
        }
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.corpse_thrall_sids.push(tsid);
        }
        let msg = "Dark Yin runes knit rigid sinews together! A loyal Jiangshi Thrall rises to serve you!".to_string();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    // --- Sundered Bronze Automaton ---
    pub fn install_automaton_module(&mut self, module: AutomatonModule) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::BronzeAutomaton {
            return Err("Only a Sundered Bronze Automaton installs chassis modules.".to_string());
        }
        if module == AutomatonModule::StandardFrame {
            return Err("Choose a real chassis upgrade module.".to_string());
        }
        if self.world().get::<NonHumanState>(p).is_some_and(|s| s.automaton_modules.contains(&module)) {
            return Err(format!("{} is already bolted onto your chassis.", module.label()));
        }
        let installed_cnt = self.world().get::<NonHumanState>(p).map_or(0, |s| s.automaton_modules.len());
        let is_advanced = matches!(module, AutomatonModule::ChestSpiritCannon | AutomatonModule::SteamOverclock)
            || installed_cnt >= 2;
        if is_advanced {
            let realm_ord = self
                .world()
                .get::<Cultivation>(p)
                .and_then(|c| self.content().realms.get(&c.realm))
                .map_or(0, |r| r.order);
            if realm_ord < 3 {
                return Err(format!("{} requires Foundation-equivalent cultivation (Realm Order >= 3).", module.label()));
            }
        }
        let (fuel_cost, stone_cost) = if is_advanced { (25u32, 2u32) } else { (20u32, 1u32) };
        let fuel = self.world().get::<NonHumanState>(p).map_or(0, |s| s.furnace_fuel);
        if fuel >= fuel_cost {
            if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
                st.furnace_fuel -= fuel_cost;
                st.automaton_modules.push(module);
            }
        } else {
            let paid = self.world_mut().get_mut::<Wallet>(p).is_some_and(|mut w| w.spend(CurrencyKind::SpiritStone, stone_cost));
            if !paid {
                return Err(format!("Need {fuel_cost} Furnace Fuel or {stone_cost} Spirit Stone(s) to install this chassis module."));
            }
            if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
                st.automaton_modules.push(module);
            }
        }
        crate::cultivation::recompute_stats(self.world_mut(), p);
        let msg = format!("Rivets seal shut! Installed {} onto your bronze chassis!", module.label());
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_SPECIES_OR_XINMO_ACT);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn activate_steam_overclock(&mut self) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        let _ppos = self.player_pos().unwrap_or_default();
        if species_of(self.world(), p) != PlayableSpecies::BronzeAutomaton {
            return Err("Only a Bronze Automaton can trigger Steam-Vent Overclock.".to_string());
        }
        let has_mod = self.world().get::<NonHumanState>(p).is_some_and(|s| s.automaton_modules.contains(&AutomatonModule::SteamOverclock));
        if !has_mod {
            return Err("Install the Steam-Vent Overclock chassis module first.".to_string());
        }
        let fuel = self.world().get::<NonHumanState>(p).map_or(0, |s| s.furnace_fuel);
        if fuel < 12 {
            return Err("Need 12 Furnace Fuel to trigger Steam-Vent Overclock.".to_string());
        }
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.furnace_fuel -= 12;
            st.overclock_turns = 6;
        }
        crate::cultivation::recompute_stats(self.world_mut(), p);
        self.world_mut().resource_mut::<crate::scene_popups::ScenePopupQueue>().push_vfx(
            crate::scene_popups::VfxEvent::CameraPulse { shake_px: 4, duration_ms: 220, flash_slot: 29 },
        );
        let msg = "STEAM-VENT OVERCLOCK! Pistons scream (+30 Speed, +5 Damage for 6 turns)!".to_string();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn fire_chest_cannon(&mut self) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        if species_of(self.world(), p) != PlayableSpecies::BronzeAutomaton {
            return Err("Only a Bronze Automaton mounts a Chest Spirit Cannon.".to_string());
        }
        let (has_mod, fuel, arms) = self
            .world()
            .get::<NonHumanState>(p)
            .map_or((false, 0, 0), |s| (s.automaton_modules.contains(&AutomatonModule::ChestSpiritCannon), s.furnace_fuel, s.extra_arms_installed));
        if !has_mod {
            return Err("Install the Chest Spirit Cannon chassis module first.".to_string());
        }
        if fuel < 8 {
            return Err("Need 8 Furnace Fuel to fire the Chest Spirit Cannon.".to_string());
        }
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.furnace_fuel -= 8;
        }
        let target = self
            .world()
            .iter_entities()
            .filter_map(|e| {
                (e.contains::<HostileAi>() && e.get::<Dead>().is_none())
                    .then(|| e.get::<GridPos>().copied())
                    .flatten()
                    .filter(|gp| gp.chebyshev(ppos) <= 6)
                    .map(|gp| (e.id(), gp))
            })
            .min_by_key(|(_, gp)| gp.chebyshev(ppos));
        if let Some((te, tpos)) = target {
            let dmg = (10 + arms as i32 * 4)
                .max(crate::cultivation::realm_scale_atk(self.world(), p) * (75 + arms as i32 * 10) / 100);
            crate::systems::deal_systemic_damage(self.world_mut(), te, Some(p), dmg);
            self.world_mut().resource_mut::<crate::scene_popups::ScenePopupQueue>().push_vfx(
                crate::scene_popups::VfxEvent::Beam { from_x: ppos.x, from_y: ppos.y, to_x: tpos.x, to_y: tpos.y, motif: "thunder_bolt".to_string(), color_slot: 29 },
            );
            let msg = format!("Chest Spirit Cannon fires a molten rune-beam (-{dmg} HP)!");
            push_log(self.world_mut(), msg.clone());
            Ok(msg)
        } else {
            Ok("Chest Spirit Cannon vents harmlessly; no hostile within 6 tiles.".to_string())
        }
    }

    pub fn repair_chassis_ore(&mut self) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::BronzeAutomaton {
            return Err("Only a Bronze Automaton patches its chassis with raw metal.".to_string());
        }
        let ore = self
            .metallic_inventory_items()
            .into_iter()
            .next()
            .map(|(e, _)| e)
            .ok_or("Carry metallic ore or scrap gear in your pack to repair.")?;
        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(p) {
            inv.items.retain(|&x| x != ore);
        }
        let _ = self.world_mut().despawn(ore);
        if let Some(mut h) = self.world_mut().get_mut::<Health>(p) {
            h.current = (h.current + 30).min(h.max);
        }
        let _ = crate::meridians::mend_limbs(self.world_mut(), p, 2);
        let msg = "Molten ore welds cracked bronze plates (+30 HP, limbs mended)!".to_string();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    // --- Sword Spirit (Qi Ling) ---
    pub fn self_quench_blade(&mut self) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        if species_of(self.world(), p) != PlayableSpecies::SwordSpirit {
            return Err("Only a Sword Spirit (Qi Ling) self-quenches its living blade.".to_string());
        }
        let (tier, abs) = self.world().get::<NonHumanState>(p).map_or((1, 0), |s| (s.blade_tier, s.metal_absorbed));
        if tier >= 9 {
            return Err("Your living blade has already reached Tier 9 Apex!".to_string());
        }
        if abs < 20 {
            return Err(format!("Devour more metal first (need 20 Metal Absorbed, have {abs})."));
        }
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.metal_absorbed -= 20;
            st.blade_tier = (st.blade_tier + 1).min(9);
            st.blade_integrity = 100;
        }
        crate::cultivation::recompute_stats(self.world_mut(), p);
        self.world_mut().resource_mut::<crate::scene_popups::ScenePopupQueue>().push_vfx(
            crate::scene_popups::VfxEvent::CellBurst { cx: ppos.x, cy: ppos.y, cells: vec![(ppos.x, ppos.y)], motif: "sword_crescent".to_string(), color_slot: 30, shockwave: true },
        );
        let nt = tier + 1;
        let msg = format!("Your blade sings in bright fire! Ascended to Living Blade Tier {nt}/9 (100% integrity)!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn carve_self_inscription(&mut self, rune: &str) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::SwordSpirit {
            return Err("Only a Sword Spirit etches runes onto its own blade spine.".to_string());
        }
        let valid = matches!(rune, "thunder_edge" | "soul_drink" | "armor_rend" | "frost_gleam");
        if !valid {
            return Err("Unknown blade rune.".to_string());
        }
        let already = self.world().get::<NonHumanState>(p).is_some_and(|s| s.blade_inscriptions.iter().any(|x| x == rune));
        if already {
            return Err("That rune is already etched onto your blade.".to_string());
        }
        let count = self.world().get::<NonHumanState>(p).map_or(0, |s| s.blade_inscriptions.len());
        if count >= 3 {
            return Err("Your blade spine holds the maximum 3 etched inscriptions.".to_string());
        }
        let paid = self.world_mut().get_mut::<Qi>(p).is_some_and(|mut q| {
            if q.current >= 10 { q.current -= 10; true } else { false }
        });
        if !paid {
            return Err("Need 10 Qi to etch a self-inscription.".to_string());
        }
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.blade_inscriptions.push(rune.to_string());
        }
        crate::cultivation::recompute_stats(self.world_mut(), p);
        let msg = format!("Carved [{rune}] into your living blade spine (+2 DMG, +3 ACC)!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn project_thousand_sword_clones(&mut self) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        if species_of(self.world(), p) != PlayableSpecies::SwordSpirit {
            return Err("Only a Sword Spirit projects Thousand-Sword Clones.".to_string());
        }
        let paid = self.world_mut().get_mut::<Qi>(p).is_some_and(|mut q| {
            if q.current >= 10 { q.current -= 10; true } else { false }
        });
        if !paid {
            return Err("Need 10 Qi to project Thousand-Sword Clones.".to_string());
        }
        let tier = self.world().get::<NonHumanState>(p).map_or(1, |s| s.blade_tier);
        let dmg = (6 + tier as i32 * 2)
            .max(crate::cultivation::realm_scale_atk(self.world(), p) * (50 + tier as i32 * 6) / 100);
        let targets: Vec<(Entity, GridPos)> = self
            .world()
            .iter_entities()
            .filter_map(|e| {
                (e.contains::<HostileAi>() && e.get::<Dead>().is_none())
                    .then(|| e.get::<GridPos>().copied())
                    .flatten()
                    .filter(|gp| gp.chebyshev(ppos) <= 5)
                    .map(|gp| (e.id(), gp))
            })
            .take(3)
            .collect();
        let hit_n = targets.len();
        for (te, tpos) in targets {
            crate::systems::deal_systemic_damage(self.world_mut(), te, Some(p), dmg);
            self.world_mut().resource_mut::<crate::scene_popups::ScenePopupQueue>().push_vfx(
                crate::scene_popups::VfxEvent::Beam { from_x: ppos.x, from_y: ppos.y, to_x: tpos.x, to_y: tpos.y, motif: "sword_crescent".to_string(), color_slot: 30 },
            );
        }
        self.world_mut().resource_mut::<crate::scene_popups::ScenePopupQueue>().push_vfx(
            crate::scene_popups::VfxEvent::CameraPulse { shake_px: 3, duration_ms: 200, flash_slot: 30 },
        );
        let msg = format!("Thousand-Sword Clones fan outward! {hit_n} foe(s) struck for {dmg} Qi-blade damage!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    // --- Heart Demon (Xinmo) ---
    pub fn anchor_live_host(&mut self) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        if species_of(self.world(), p) != PlayableSpecies::HeartDemon {
            return Err("Only a Heart Demon anchors a living Mind-Sea host.".to_string());
        }
        let target_sid = self
            .world()
            .iter_entities()
            .filter(|e| {
                e.id() != p
                    && e.get::<Dead>().is_none()
                    && e.contains::<NeutralAi>()
                    && e.get::<crate::dungeon::RealmGuardian>().is_none()
                    && e.get::<Companion>().is_none()
                    && e.get::<DisplayName>().is_some()
            })
            .min_by_key(|e| {
                let d = e.get::<GridPos>().map_or(999, |gp| gp.chebyshev(ppos));
                (d, e.get::<StableId>().map_or(0, |s| s.0))
            })
            .and_then(|e| e.get::<StableId>().map(|s| s.0));
        let hsid = if let Some(sid) = target_sid {
            sid
        } else {
            let spot = self.nearest_free_cell_except(ppos.step(Direction::E), &[p]).unwrap_or(ppos);
            let e = self.spawn_creature("villager", spot, false).map_err(|err| format!("{err}"))?;
            self.world().get::<StableId>(e).map_or(0, |s| s.0)
        };
        self.anchor_live_host_target(hsid)
    }

    pub fn anchor_live_host_target(&mut self, npc_sid: u64) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::HeartDemon {
            return Err("Only a Heart Demon slips inside a living Mind-Sea host.".to_string());
        }
        let Some(he) = find_entity_by_stable(self.world(), npc_sid) else {
            return Err("Target vessel is no longer living on this map.".to_string());
        };
        if he == p {
            return Err("Cannot anchor yourself as a host.".to_string());
        }
        if self.world().get::<crate::dungeon::RealmGuardian>(he).is_some() {
            return Err("A Realm Guardian's fate-anchored soul repels parasitic riding!".to_string());
        }
        let hname = self.world().get::<DisplayName>(he).map_or_else(|| "Host Vessel".to_string(), |d| d.0.clone());
        let hrealm = self.world().get::<Cultivation>(he).map_or_else(|| "mortal".to_string(), |c| c.realm.clone());
        let hfac = self.world().get::<Faction>(he).map_or_else(String::new, |f| f.0.clone());
        let hsprite = self.world().get::<Appearance>(he).and_then(|a| a.sprite.clone());
        let hpos = self.world().get::<GridPos>(he).copied().unwrap_or_default();

        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.live_host_sid = Some(npc_sid);
        }
        {
            let mut ap = self.world_mut().resource_mut::<crate::ascension_paths::AscensionPathsState>();
            ap.xinmo.riding_host = true;
            ap.xinmo.seized_body = false;
            ap.xinmo.stolen_identity_active = false;
            ap.xinmo.host_sid = Some(npc_sid);
            ap.xinmo.host_name = hname.clone();
            ap.xinmo.host_realm = hrealm;
            ap.xinmo.host_faction = hfac;
            ap.xinmo.host_sprite = hsprite;
        }
        self.world_mut().entity_mut(p).remove::<BlocksMovement>().insert(hpos);
        self.refresh_vision();
        let msg = format!("Your shadow coils invisibly inside {hname}'s Mind-Sea (Riding Host)!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn detach_from_live_host(&mut self) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::HeartDemon {
            return Err("Only a Heart Demon detaches from a living host.".to_string());
        }
        let ppos = self.player_pos().unwrap_or_default();
        let spot = self.nearest_free_cell_except(ppos.step(Direction::E), &[p]).unwrap_or(ppos);
        let seized = {
            let mut ap = self.world_mut().resource_mut::<crate::ascension_paths::AscensionPathsState>();
            ap.xinmo.riding_host = false;
            ap.xinmo.seized_body
        };
        if !seized
            && let Some(mut app) = self.world_mut().get_mut::<Appearance>(p)
        {
            app.sprite = Some(PlayableSpecies::HeartDemon.default_sprite().to_string());
        }
        self.world_mut().entity_mut(p).insert((spot, BlocksMovement));
        self.refresh_vision();
        let msg = "You slip out of your host's Mind-Sea into unbound shadow form.".to_string();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn set_xinmo_host_impulse(&mut self, impulse: crate::ascension_paths::XinmoHostImpulse) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::HeartDemon {
            return Err("Only a Heart Demon whispers directional impulses.".to_string());
        }
        self.world_mut().resource_mut::<crate::ascension_paths::AscensionPathsState>().xinmo.whisper_impulse = impulse;
        let msg = format!("Host impulse shifted to [{}].", impulse.label());
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn plant_demon_seed_on(&mut self, npc_sid: u64) -> Result<String, String> {
        self.plant_demon_seed_on_inner(npc_sid)
    }

    pub(crate) fn plant_demon_seed_on_inner(&mut self, npc_sid: u64) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::HeartDemon {
            return Err("Only a Heart Demon can plant dormant Demon-Seeds.".to_string());
        }
        let Some(ne) = find_entity_by_stable(self.world(), npc_sid) else {
            return Err("Target NPC is not present on this map.".to_string());
        };
        if ne == p || self.world().get::<crate::dungeon::RealmGuardian>(ne).is_some() {
            return Err("Cannot plant a Demon-Seed inside that target.".to_string());
        }
        if self.ascension_paths().xinmo.seeded_hosts.iter().any(|s| s.sid == npc_sid) {
            return Err("A dormant Demon-Seed already coils inside this vessel.".to_string());
        }
        if self.ascension_paths().xinmo.seeded_hosts.len() >= 5 {
            return Err("Maximum 5 Dormant Demon-Seeds can be anchored concurrently.".to_string());
        }
        let nm = self.world().get::<DisplayName>(ne).map_or_else(|| "Wayfarer".to_string(), |d| d.0.clone());
        let realm = self.world().get::<Cultivation>(ne).map_or_else(|| "qi_condensation".to_string(), |c| c.realm.clone());
        let fac = self.world().get::<Faction>(ne).map_or_else(|| "willow_ford".to_string(), |f| f.0.clone());
        let sp = self.world().get::<Appearance>(ne).and_then(|a| a.sprite.clone()).unwrap_or_else(|| "wanderer".to_string());
        let port = self.world().get::<Portrait>(ne).cloned();
        let (site_id, site_name) = {
            let ws = self.world_state();
            ws.sites.get(ws.current_site as usize).map_or((0, "Jianghu".to_string()), |s| (s.id, s.name.clone()))
        };
        let day = (self.world().resource::<GameTime>().ticks / crate::systems::TICKS_PER_DAY) as u32 + 1;
        let count = {
            let mut ap = self.world_mut().resource_mut::<crate::ascension_paths::AscensionPathsState>();
            ap.xinmo.seeded_hosts.push(crate::ascension_paths::XinmoDemonSeed {
                sid: npc_sid,
                name: nm.clone(),
                realm,
                faction: fac,
                site_id: site_id.into(),
                site_name,
                sprite: sp,
                portrait: port,
                planted_day: day,
                ripeness: 15,
                is_synthetic: false,
            });
            ap.xinmo.demon_seeds = ap.xinmo.seeded_hosts.len() as u8;
            ap.xinmo.demon_seeds
        };
        let msg = format!("Planted a dormant Demon-Seed inside {nm} ({count}/5 anchored).");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn body_hop_to_seed(&mut self, target_sid: u64) -> Result<String, String> {
        self.body_hop_to_seed_inner(target_sid)
    }

    pub(crate) fn body_hop_to_seed_inner(&mut self, target_sid: u64) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::HeartDemon {
            return Err("Only a Heart Demon can body-hop through Demon-Seeds.".to_string());
        }
        let popped = {
            let mut ap = self.world_mut().resource_mut::<crate::ascension_paths::AscensionPathsState>();
            if ap.xinmo.seeded_hosts.is_empty() {
                return Err("No dormant Demon-Seeds planted to escape into!".to_string());
            }
            let idx = if target_sid != 0 {
                ap.xinmo.seeded_hosts.iter().position(|s| s.sid == target_sid).ok_or("Selected Demon-Seed not found.")?
            } else {
                ap.xinmo.seeded_hosts.iter().enumerate().max_by_key(|(_, s)| (s.ripeness, s.sid)).map(|(i, _)| i).unwrap_or(0)
            };
            let s = ap.xinmo.seeded_hosts.remove(idx);
            ap.xinmo.demon_seeds = ap.xinmo.seeded_hosts.len() as u8;
            s
        };
        let content = self.content().clone();
        let masq = if popped.ripeness >= 60 { 90 } else { 85 };
        let vname = crate::ascension_paths::steal_npc_vessel_body(
            self.world_mut(),
            &content,
            p,
            (popped.sid != 0).then_some(popped.sid),
            &popped.name,
            &popped.realm,
            &popped.faction,
            Some(popped.sprite.as_str()),
            popped.portrait.clone(),
            masq,
        );
        if let Some(mut h) = self.world_mut().get_mut::<Health>(p) {
            h.current = h.max;
        }
        self.refresh_vision();
        let left = self.ascension_paths().xinmo.seeded_hosts.len();
        let msg = format!("Body-hopped through dormant Demon-Seed into [{vname}]! ({left} seed(s) left, full HP, {masq}% Masquerade).");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn tempt_live_host(&mut self) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::HeartDemon {
            return Err("Only a Heart Demon whispers temptations to a live host.".to_string());
        }
        if self.world().get::<NonHumanState>(p).is_none_or(|s| s.live_host_sid.is_none()) {
            return Err("Anchor a live host first.".to_string());
        }
        let cur_day = self.world().resource::<GameTime>().day() as u32 + 1;
        if self.world().get::<NonHumanState>(p).is_some_and(|s| s.last_tempt_day >= cur_day) {
            return Err("Your host is still rattled by today's whispers. Tempt them again tomorrow.".to_string());
        }
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.last_tempt_day = cur_day;
            st.host_temptations_done = st.host_temptations_done.saturating_add(1);
        }
        let (ero, obs, hname) = {
            let mut ap = self.world_mut().resource_mut::<crate::ascension_paths::AscensionPathsState>();
            ap.xinmo.erosion = (ap.xinmo.erosion + 22).min(100);
            ap.xinmo.host_obsession = (ap.xinmo.host_obsession + 15).min(100);
            (ap.xinmo.erosion, ap.xinmo.host_obsession, ap.xinmo.host_name.clone())
        };
        crate::cultivation::recompute_stats(self.world_mut(), p);
        let msg = format!("Whispered forbidden desire into {hname}'s daily cycle (Obsession {obs}%, Erosion {ero}%)!");
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_SPECIES_OR_XINMO_ACT);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn cast_mass_whisper_aura(&mut self) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        if species_of(self.world(), p) != PlayableSpecies::HeartDemon {
            return Err("Only a Heart Demon unleashes a Mass Whisper Aura.".to_string());
        }
        let paid = self.world_mut().get_mut::<Qi>(p).is_some_and(|mut q| {
            if q.current >= 8 { q.current -= 8; true } else { false }
        });
        if !paid {
            return Err("Need 8 Qi to unleash Mass Whisper Aura.".to_string());
        }
        let targets: Vec<Entity> = self
            .world()
            .iter_entities()
            .filter(|e| e.contains::<HostileAi>() && e.get::<Dead>().is_none() && e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 4))
            .map(|e| e.id())
            .collect();
        let n = targets.len();
        let whisper_dmg = 7.max(crate::cultivation::realm_scale_atk(self.world(), p) * 45 / 100);
        for te in targets {
            crate::systems::deal_systemic_damage(self.world_mut(), te, Some(p), whisper_dmg);
            if self.world().get::<Dead>(te).is_none() {
                self.world_mut().entity_mut(te).insert(CombatStatus { stunned_turns: 2, rooted_turns: 0 });
            }
        }
        let witnesses = self.world().iter_entities().any(|e| {
            e.id() != p
                && e.contains::<NeutralAi>()
                && e.get::<Dead>().is_none()
                && e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 6)
        });
        let mut slip_note = String::new();
        if witnesses {
            let mut ap = self.world_mut().resource_mut::<crate::ascension_paths::AscensionPathsState>();
            if ap.xinmo.stolen_identity_active {
                ap.xinmo.masquerade = (ap.xinmo.masquerade - 12).max(0);
                slip_note = format!(" Witnesses shudder at your demonic aura (-12% Masquerade -> {}%).", ap.xinmo.masquerade);
            }
        }
        self.world_mut().resource_mut::<crate::scene_popups::ScenePopupQueue>().push_vfx(
            crate::scene_popups::VfxEvent::CellBurst { cx: ppos.x, cy: ppos.y, cells: vec![(ppos.x, ppos.y)], motif: "soul_ring".to_string(), color_slot: 27, shockwave: true },
        );
        let msg = format!("Obsidian whispers shake the mind-seas of {n} foe(s) (-7 HP, stunned 2 turns)!{slip_note}");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Phase 24: Sword Spirit signs a Non-Consumption Accord with the Mohist Gear-Vault.
    pub fn sign_mohist_non_consumption_accord(&mut self) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::SwordSpirit {
            return Err("Only a Sword Spirit signs the Mohist Non-Consumption Accord.".to_string());
        }
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.non_consumption_accord = true;
        }
        crate::social::add_reputation(self.world_mut(), "enclave_mohist_vault", 10);
        let msg = "You sign the Mohist Non-Consumption Accord promising not to snack on spare gears (+10 Mohist Vault Rep)!".to_string();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Phase 24: Bolt a Sword Spirit directly into a friendly Bronze Automaton's aux_hand_5 slot.
    pub fn bolt_sword_spirit_into_automaton(&mut self, npc_sid: u64) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::SwordSpirit {
            return Err("Only a Sword Spirit can bolt itself into an Automaton's blade-limb slot.".to_string());
        }
        let ppos = self.player_pos().unwrap_or_default();
        let target_opt = if npc_sid != 0 {
            find_entity_by_stable(self.world(), npc_sid).filter(|&ae| {
                ae != p
                    && self.world().get::<HostileAi>(ae).is_none()
                    && species_of(self.world(), ae) == PlayableSpecies::BronzeAutomaton
            })
        } else {
            self.world().iter_entities().find_map(|er| {
                let e = er.id();
                if e == p || er.get::<Dead>().is_some() || er.contains::<HostileAi>() {
                    return None;
                }
                if species_of(self.world(), e) != PlayableSpecies::BronzeAutomaton {
                    return None;
                }
                er.get::<GridPos>()
                    .is_some_and(|gp| gp.chebyshev(ppos) <= 2)
                    .then_some(e)
            })
        };
        let ae = target_opt.ok_or("Stand within 2 tiles of a friendly Bronze Automaton to bolt onto aux_hand_5.")?;
        let actual_sid = self.world().get::<StableId>(ae).map_or(0, |s| s.0);
        let psid = self.world().get::<StableId>(p).map_or(1, |s| s.0);
        let apos = self.world().get::<GridPos>(ae).copied().unwrap_or(ppos);
        if self
            .world()
            .get::<NonHumanState>(ae)
            .is_some_and(|s| s.extra_arms_installed == 0)
        {
            let _ = Self::install_bronze_arm(self.world_mut(), ae);
        }
        if let Some(mut cmb) = self.world_mut().get_mut::<Combat>(ae) {
            cmb.damage.min += 8;
            cmb.damage.max += 8;
            cmb.armor += 4;
        }
        let aname = label(self.world(), ae).0;
        self.world_mut()
            .entity_mut(ae)
            .remove::<(NeutralAi, Home)>()
            .insert(Companion { leader: psid });
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.bonded_wielder = Some(actual_sid);
            st.riding_wielder = true;
        }
        if let Ok(mut pem) = self.world_mut().get_entity_mut(p) {
            pem.insert(apos);
        }
        crate::titles_epithets::award_player_epithet(self.world_mut(), "blade_limb_menace");
        self.refresh_vision();
        let msg = format!(
            "CLANK! Bolted straight into {}'s aux_hand_5 rack as a trash-talking blade-limb (+8 DMG, +4 ARM)!",
            capitalize(&aname)
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}

/// Automatically consume a Plant Spirit's planted Living Seed-Clone to cheat death.
pub fn try_seed_clone_death_revive(world: &mut World, victim: Entity) -> bool {
    if species_of(world, victim) != PlayableSpecies::PlantSpirit {
        return false;
    }
    let clone_pos = world
        .get::<NonHumanState>(victim)
        .and_then(|st| st.seed_clone_pos);
    let Some((_, cpos)) = clone_pos else {
        return false;
    };
    let old_pos = world.get::<GridPos>(victim).copied().unwrap_or(cpos);
    if let Some(mut st) = world.get_mut::<NonHumanState>(victim) {
        st.seed_clone_pos = None;
    }
    let dropped_robe = world.get_mut::<Body>(victim).and_then(|mut b| {
        b.parts
            .iter_mut()
            .find(|p| p.kind == "torso" && p.equipped.is_some())
            .and_then(|p| p.equipped.take())
    });
    if let Some(robe) = dropped_robe {
        if let Some(mut inv) = world.get_mut::<Inventory>(victim) {
            inv.items.retain(|&x| x != robe);
        }
        crate::items::place_on_ground(world, robe, old_pos);
    }
    if world.resource::<crate::grid::TileMap>().in_bounds(cpos)
        && world.resource::<crate::grid::TileMap>().is_walkable(cpos)
        && let Some(mut gp) = world.get_mut::<GridPos>(victim)
    {
        *gp = cpos;
    }
    if let Some(mut h) = world.get_mut::<Health>(victim) {
        h.current = (h.max * 65 / 100).max(1);
    }
    if let Some(mut q) = world.get_mut::<Qi>(victim) {
        q.current = (q.max * 65 / 100).max(1);
    }
    if let Ok(mut em) = world.get_entity_mut(victim) {
        em.remove::<CombatStatus>();
    }
    push_log(
        world,
        format!(
            "Your Living Seed-Clone bursts open at [{},{}]! Reborn naked in emerald light (65% HP/Qi)!",
            cpos.x, cpos.y
        ),
    );
    true
}

/// Trigger combat procs for a Sword Spirit's self-carved blade inscriptions.
pub fn apply_blade_inscription_procs(world: &mut World, attacker: Entity, target: Entity, amount: i32) {
    if species_of(world, attacker) != PlayableSpecies::SwordSpirit {
        return;
    }
    let Some(runes) = world
        .get::<NonHumanState>(attacker)
        .map(|s| s.blade_inscriptions.clone())
    else {
        return;
    };
    if runes.is_empty() {
        return;
    }
    let tpos = world.get::<GridPos>(target).copied();
    for rune in runes {
        match rune.as_str() {
            "thunder_edge" => {
                if world.resource_mut::<SimRng>().chance(25) {
                    world
                        .resource_mut::<crate::events::EventQueue>()
                        .push(crate::events::SimEvent::Damage {
                            target,
                            source: Some(attacker),
                            amount: 4,
                        });
                    push_log(world, "Thunder-Edge rune arcs for +4 lightning damage!");
                }
            }
            "soul_drink" => {
                let heal = (amount / 5).max(1);
                if let Some(mut hp) = world.get_mut::<Health>(attacker) {
                    hp.current = (hp.current + heal).min(hp.max);
                }
            }
            "armor_rend" => {
                if world.resource_mut::<SimRng>().chance(25) {
                    world
                        .resource_mut::<crate::events::EventQueue>()
                        .push(crate::events::SimEvent::Damage {
                            target,
                            source: Some(attacker),
                            amount: 3,
                        });
                    if let Some(tp) = tpos {
                        crate::surfaces::place_surface(world, tp, crate::surfaces::SurfaceKind::BloodPuddle, Some(6));
                    }
                }
            }
            "frost_gleam" => {
                if let Some(tp) = tpos
                    && world.resource_mut::<SimRng>().chance(25)
                {
                    crate::surfaces::place_surface(world, tp, crate::surfaces::SurfaceKind::IceSheet, Some(4));
                }
            }
            _ => {}
        }
    }
}
