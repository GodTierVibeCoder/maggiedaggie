//! Strict Destiny Point-Buy Boons (22), Karmic Flaws (22), live Persona modifiers,
//! spawn-time mechanical effects, and deterministic Random Fate / Full Random Character rollers.

use crate::components::*;
use crate::content::ContentRegistry;
use crate::nemesis::NemesisBoard;
use crate::persona_stats::PersonaStats;
use crate::rng::{SimRng, streams};
use crate::sim::CharacterSpec;
use crate::skills::{LearnedSkills, SkillId};
use crate::social::Reputation;
use crate::species::PlayableSpecies;
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Base Destiny budget for ordinary origins under strict point-buy.
pub const BASE_DESTINY_BUDGET: i32 = 5;

/// Persistent record of chosen Destiny Boons & Karmic Flaws on a character.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DestinyFate {
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub boons: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub flaws: BTreeSet<String>,
}

impl DestinyFate {
    pub fn has_boon(&self, id: &str) -> bool {
        self.boons.contains(id)
    }

    pub fn has_flaw(&self, id: &str) -> bool {
        self.flaws.contains(id)
    }

    pub fn is_empty(&self) -> bool {
        self.boons.is_empty() && self.flaws.is_empty()
    }
}

/// Static definition of a Destiny Boon (`cost > 0`) or Karmic Flaw (`cost < 0` refund).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DestinyTraitDef {
    pub id: &'static str,
    pub name: &'static str,
    /// Positive = spends Destiny points (Boon). Negative = refunds Destiny points (Flaw).
    pub cost: i32,
    pub category: &'static str,
    pub description: &'static str,
    pub excludes: &'static [&'static str],
}

const BOONS: [DestinyTraitDef; 22] = [
    DestinyTraitDef {
        id: "ancestral_ring",
        name: "Ancestral Spatial Ring",
        cost: 3,
        category: "Relic",
        description: "Begin carrying a Cosmos Storage Ring for extradimensional loot.",
        excludes: &[],
    },
    DestinyTraitDef {
        id: "alchemy_eye",
        name: "Cauldron Intuition",
        cost: 2,
        category: "Craft",
        description: "Furnace Tamer Lv.4, +35% alchemy aptitude XP, and +6 Wit.",
        excludes: &[],
    },
    DestinyTraitDef {
        id: "silver_tongue",
        name: "Silver Tongue",
        cost: 2,
        category: "Social",
        description: "Silver Tongue Lv.4, +35% persuasion aptitude, and +18 Presence.",
        excludes: &["mute_vow"],
    },
    DestinyTraitDef {
        id: "seven_star_luck",
        name: "Seven-Star Fortune",
        cost: 3,
        category: "Fate",
        description: "+22 Fortune; favors rare Qiyu encounters, shrines, and loot luck.",
        excludes: &["ill_starred"],
    },
    DestinyTraitDef {
        id: "jade_beauty",
        name: "Peerless Jade Visage",
        cost: 2,
        category: "Persona",
        description: "+50 Beauty; townsfolk greet you warmly with gifts and discounts.",
        excludes: &["scarred_visage"],
    },
    DestinyTraitDef {
        id: "sword_glimpse",
        name: "Sword-Intent Glimpse",
        cost: 3,
        category: "Martial",
        description: "Swordplay Lv.5, +35% sword aptitude, and +250 Sword Dao mastery.",
        excludes: &[],
    },
    DestinyTraitDef {
        id: "iron_marrow_aptitude",
        name: "Body-Forging Prodigy",
        cost: 2,
        category: "Martial",
        description: "Iron Fist & Weightlifting Lv.4, +35% aptitude, and +10 Constitution.",
        excludes: &[],
    },
    DestinyTraitDef {
        id: "herb_whisperer",
        name: "Green-Thumb Herbalist",
        cost: 2,
        category: "Life",
        description: "Herbalism & Farming Lv.4, +35% aptitude, Herb Satchel & 2 herbs.",
        excludes: &[],
    },
    DestinyTraitDef {
        id: "master_smith_spark",
        name: "Earth-Flame Forge Spark",
        cost: 2,
        category: "Craft",
        description: "Spirit Forging Lv.4, Mining Lv.3, +35% aptitude, and 2 Spirit-Iron Ores.",
        excludes: &["clumsy_hands"],
    },
    DestinyTraitDef {
        id: "array_scholar",
        name: "Formation & Talisman Savant",
        cost: 2,
        category: "Craft",
        description: "Array & Talisman Lv.4, +35% aptitude, and a starting Ward Array Flag.",
        excludes: &["blind_to_arrays"],
    },
    DestinyTraitDef {
        id: "guqin_virtuoso",
        name: "Celestial Zither Heart",
        cost: 2,
        category: "Life",
        description: "Guqin Music Lv.5, +35% aptitude, Jade Guqin Zither, and +8 Willpower.",
        excludes: &[],
    },
    DestinyTraitDef {
        id: "golden_angler",
        name: "River-Dragon Angler",
        cost: 1,
        category: "Life",
        description: "Fishing Lv.4, Cooking Lv.3, +35% aptitude, and a Bamboo Fishing Rod.",
        excludes: &[],
    },
    DestinyTraitDef {
        id: "clear_mind_sea",
        name: "Unshakeable Dao-Heart",
        cost: 2,
        category: "Mind",
        description: "Heart Calm Lv.4, +16 Willpower, and pristine 100% Sanity.",
        excludes: &["fragile_mind", "night_terrors"],
    },
    DestinyTraitDef {
        id: "wealthy_patron",
        name: "Merchant-Clan Stipend",
        cost: 2,
        category: "Wealth",
        description: "Start with +180 copper cash and 3 extra Spirit Stones.",
        excludes: &["debt_slave"],
    },
    DestinyTraitDef {
        id: "antique_eye",
        name: "Treasure-Appraiser's Pupil",
        cost: 1,
        category: "Life",
        description: "Appraisal Lv.5, +40% appraisal aptitude, and +8 Wit.",
        excludes: &["blind_to_arrays"],
    },
    DestinyTraitDef {
        id: "fleet_qinggong",
        name: "Swallow-Step Footwork",
        cost: 2,
        category: "Footwork",
        description: "Qinggong Lv.4, Seven-Star Evasion Lv.3, and +30% footwork aptitude.",
        excludes: &["slow_footwork"],
    },
    DestinyTraitDef {
        id: "shadow_fingers",
        name: "Ghost-Alley Cutpurse",
        cost: 1,
        category: "Footwork",
        description: "Pickpocketing & Breath Stealth Lv.4 with +35% aptitude on both.",
        excludes: &[],
    },
    DestinyTraitDef {
        id: "lucid_dreamer",
        name: "Nine-Dream Daoist",
        cost: 2,
        category: "Mind",
        description: "Dream Cultivation Lv.4, +40% aptitude, and +600 Inspiration XP pool.",
        excludes: &["night_terrors"],
    },
    DestinyTraitDef {
        id: "pious_incense",
        name: "Shrine-Blessed Pilgrim",
        cost: 1,
        category: "Fate",
        description: "Shrine Faith Lv.4, +35% aptitude, +15 Karma, and +8 Fortune.",
        excludes: &["heavy_karma"],
    },
    DestinyTraitDef {
        id: "poison_immunity_gut",
        name: "Hundred-Venom Stomach",
        cost: 2,
        category: "Body",
        description: "Poison Stomach Lv.5, +40% aptitude, and +8 Constitution.",
        excludes: &["pill_poison"],
    },
    DestinyTraitDef {
        id: "imperial_land_charter",
        name: "Ancestral Land Deed",
        cost: 2,
        category: "Wealth",
        description: "Carry a stamped Land Deed and Town Furniture Ticket from Turn 1.",
        excludes: &["imperial_fugitive"],
    },
    DestinyTraitDef {
        id: "beast_kinship",
        name: "Yao-Whisperer Bond",
        cost: 2,
        category: "Relic",
        description: "Beast Whispering Lv.4, +35% aptitude, and a Spirit-Beast Bag.",
        excludes: &[],
    },
];

const FLAWS: [DestinyTraitDef; 22] = [
    DestinyTraitDef {
        id: "blood_nemesis",
        name: "Sworn Blood-Feud Nemesis",
        cost: -4,
        category: "Rival",
        description: "A fierce Nemesis already knows your face with +65 blood grudge.",
        excludes: &[],
    },
    DestinyTraitDef {
        id: "blocked_yin",
        name: "Blocked Yin Meridians",
        cost: -3,
        category: "Body",
        description: "3 internal meridians start clogged, slowing early Qi circulation.",
        excludes: &[],
    },
    DestinyTraitDef {
        id: "fragile_mind",
        name: "Fragile Mind-Sea",
        cost: -3,
        category: "Mind",
        description: "Start at 60% Sanity, -14 Willpower, and +15 Heart Demon tension.",
        excludes: &["clear_mind_sea"],
    },
    DestinyTraitDef {
        id: "scarred_visage",
        name: "Repulsive Scarred Visage",
        cost: -3,
        category: "Persona",
        description: "-60 Beauty; villagers recoil unless concealed by a silk veil.",
        excludes: &["jade_beauty"],
    },
    DestinyTraitDef {
        id: "debt_slave",
        name: "Penniless Broker Debt",
        cost: -2,
        category: "Wealth",
        description: "Zero starting coin and -20 Emerald Caravan Guild standing.",
        excludes: &["wealthy_patron"],
    },
    DestinyTraitDef {
        id: "pill_poison",
        name: "Pill-Poison Sensitivity",
        cost: -2,
        category: "Body",
        description: "-35% Poison Stomach & Alchemy aptitude; 1 meridian starts clogged.",
        excludes: &["poison_immunity_gut"],
    },
    DestinyTraitDef {
        id: "thunder_magnet",
        name: "Heaven-Envied Body",
        cost: -4,
        category: "Fate",
        description: "Every Heavenly Tribulation draws +1 extra storm wave of lightning.",
        excludes: &[],
    },
    DestinyTraitDef {
        id: "crippled_arm",
        name: "Withered Left Arm",
        cost: -5,
        category: "Body",
        description: "Begin with 1 severed arm (-10 Con); awakens One-Armed Balance Lv.2.",
        excludes: &[],
    },
    DestinyTraitDef {
        id: "shattered_dantian_start",
        name: "Cracked Lower Dantian",
        cost: -4,
        category: "Body",
        description: "Lower Dantian starts shattered — unlocks the Phase 3 Dantian Fork!",
        excludes: &[],
    },
    DestinyTraitDef {
        id: "ill_starred",
        name: "Black-Omen Misfortune",
        cost: -3,
        category: "Fate",
        description: "-24 Fortune; Heaven seems determined to test your patience.",
        excludes: &["seven_star_luck"],
    },
    DestinyTraitDef {
        id: "frail_lungs",
        name: "Coughing Sickly Frame",
        cost: -2,
        category: "Body",
        description: "-14 Constitution; fragile vitality until tempered by pills or Ti Xiu.",
        excludes: &[],
    },
    DestinyTraitDef {
        id: "sect_blacklist",
        name: "Orthodox Blacklist",
        cost: -2,
        category: "Social",
        description: "-35 standing with Azure Cloud Sect and Golden Bell Monastery.",
        excludes: &[],
    },
    DestinyTraitDef {
        id: "bandit_bounty",
        name: "Black-Wind Marked Prey",
        cost: -2,
        category: "Social",
        description: "-45 standing with Black Wind Stronghold raiders.",
        excludes: &[],
    },
    DestinyTraitDef {
        id: "clumsy_hands",
        name: "Stiff Artisan Fingers",
        cost: -2,
        category: "Craft",
        description: "-35% Forging, Alchemy, and Talisman Inscription XP aptitude.",
        excludes: &["master_smith_spark"],
    },
    DestinyTraitDef {
        id: "qi_leak_meridian",
        name: "Leaky Governing Vessel",
        cost: -3,
        category: "Body",
        description: "Start at 25% Qi capacity with 1 clogged meridian channel.",
        excludes: &[],
    },
    DestinyTraitDef {
        id: "mute_vow",
        name: "Broken-Tongue Silence",
        cost: -2,
        category: "Social",
        description: "-20 Presence and -40% Silver Tongue persuasion aptitude.",
        excludes: &["silver_tongue"],
    },
    DestinyTraitDef {
        id: "imperial_fugitive",
        name: "Censorate Wanted Warrant",
        cost: -3,
        category: "Social",
        description: "-45 Great Qian & Censorate standing and -15 Karma.",
        excludes: &["imperial_land_charter"],
    },
    DestinyTraitDef {
        id: "night_terrors",
        name: "Sleepless Ghost-Whispers",
        cost: -2,
        category: "Mind",
        description: "72% starting Sanity and -40% Dream & Heart Calm aptitude.",
        excludes: &["clear_mind_sea", "lucid_dreamer"],
    },
    DestinyTraitDef {
        id: "heavy_karma",
        name: "Inherited Sin-Karma",
        cost: -2,
        category: "Fate",
        description: "Begin burdened by -35 ancestral Karma.",
        excludes: &["pious_incense"],
    },
    DestinyTraitDef {
        id: "slow_footwork",
        name: "Lead-Heavy Steps",
        cost: -2,
        category: "Footwork",
        description: "-35% Qinggong Lightness and Seven-Star Evasion aptitude.",
        excludes: &["fleet_qinggong"],
    },
    DestinyTraitDef {
        id: "hungry_furnace",
        name: "Ravenous Blood-Metabolism",
        cost: -1,
        category: "Body",
        description: "Begin begrimed and weary at 55% Hygiene.",
        excludes: &[],
    },
    DestinyTraitDef {
        id: "blind_to_arrays",
        name: "Formation-Blind",
        cost: -1,
        category: "Craft",
        description: "-40% Array Comprehension and Appraisal XP aptitude.",
        excludes: &["array_scholar", "antique_eye"],
    },
];

pub fn all_boons() -> &'static [DestinyTraitDef] {
    &BOONS
}

pub fn all_flaws() -> &'static [DestinyTraitDef] {
    &FLAWS
}

pub fn find_boon(id: &str) -> Option<&'static DestinyTraitDef> {
    BOONS.iter().find(|b| b.id == id)
}

pub fn find_flaw(id: &str) -> Option<&'static DestinyTraitDef> {
    FLAWS.iter().find(|f| f.id == id)
}

pub fn find_any(id: &str) -> Option<&'static DestinyTraitDef> {
    find_boon(id).or_else(|| find_flaw(id))
}

pub fn traits_conflict(a: &str, b: &str) -> bool {
    if a == b {
        return false;
    }
    let ea = find_any(a).is_some_and(|d| d.excludes.contains(&b));
    let eb = find_any(b).is_some_and(|d| d.excludes.contains(&a));
    ea || eb
}

/// Apply live Stage 2/3 Persona stat deltas from Spirit Root, Boons, and Flaws.
/// Shared verbatim between `evaluate_character_spec_impl` and `Simulation::apply_character_spec`.
pub fn preview_persona_modifiers(
    pstats: &mut PersonaStats,
    root_id: Option<&str>,
    boons: &[String],
    flaws: &[String],
) {
    if root_id == Some("no_root") {
        pstats.constitution = (pstats.constitution + 10).min(100);
        pstats.willpower = (pstats.willpower + 12).min(100);
    }
    for b in boons {
        match b.as_str() {
            "alchemy_eye" | "antique_eye" => pstats.wit = (pstats.wit + 6).min(100),
            "silver_tongue" => pstats.presence = (pstats.presence + 18).min(100),
            "seven_star_luck" => pstats.fortune = (pstats.fortune + 22).min(100),
            "jade_beauty" => pstats.beauty = (pstats.beauty + 50).clamp(-100, 100),
            "iron_marrow_aptitude" => pstats.constitution = (pstats.constitution + 10).min(100),
            "guqin_virtuoso" => pstats.willpower = (pstats.willpower + 8).min(100),
            "clear_mind_sea" => {
                pstats.willpower = (pstats.willpower + 16).min(100);
                pstats.sanity = 100;
            }
            "pious_incense" => pstats.fortune = (pstats.fortune + 8).min(100),
            "poison_immunity_gut" => pstats.constitution = (pstats.constitution + 8).min(100),
            _ => {}
        }
    }
    for f in flaws {
        match f.as_str() {
            "fragile_mind" => {
                pstats.willpower = pstats.willpower.saturating_sub(14).max(10);
                pstats.sanity = pstats.sanity.min(60);
            }
            "scarred_visage" => pstats.beauty = (pstats.beauty - 60).clamp(-100, 100),
            "crippled_arm" => pstats.constitution = pstats.constitution.saturating_sub(10).max(10),
            "ill_starred" => pstats.fortune = pstats.fortune.saturating_sub(24).max(5),
            "frail_lungs" => pstats.constitution = pstats.constitution.saturating_sub(14).max(10),
            "mute_vow" => pstats.presence = pstats.presence.saturating_sub(20).max(10),
            "night_terrors" => pstats.sanity = pstats.sanity.min(72),
            "hungry_furnace" => pstats.hygiene = pstats.hygiene.min(55),
            _ => {}
        }
    }
}

fn ensure_skill_min_and_apt(world: &mut World, actor: Entity, id: SkillId, min_lv: u16, apt_delta: i16) {
    if world.get::<LearnedSkills>(actor).is_none() {
        world.entity_mut(actor).insert(LearnedSkills::default());
    }
    if let Some(mut ls) = world.get_mut::<LearnedSkills>(actor) {
        if min_lv > 0 {
            let entry = ls.core.entry(id).or_default();
            if entry.level < min_lv {
                entry.level = min_lv;
                entry.xp = 0;
            }
        }
        if apt_delta != 0 {
            let slot = ls.aptitude_mods.entry(id).or_insert(0);
            *slot = (*slot + apt_delta).clamp(-60, 100);
        }
    }
}

fn grant_item_to_inv(sim: &mut crate::sim::Simulation, actor: Entity, item_id: &str) {
    if !sim.content().items.contains_key(item_id) {
        return;
    }
    if let Ok(item) = sim.spawn_item(item_id, crate::grid::GridPos::default()) {
        if let Ok(mut e) = sim.world_mut().get_entity_mut(item) {
            e.remove::<crate::grid::GridPos>();
        }
        if let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(actor) {
            inv.items.push(item);
        }
    }
}

fn clog_meridians(world: &mut World, actor: Entity, count: usize) {
    let mer_kind = world.resource::<ContentRegistry>().rules.meridian_kind.clone();
    let mut clogged = 0usize;
    if let Some(mut body) = world.get_mut::<Body>(actor) {
        for p in &mut body.parts {
            if clogged >= count {
                break;
            }
            if p.kind == mer_kind && p.condition == PartCondition::Healthy {
                p.condition = PartCondition::Blocked;
                clogged += 1;
            }
        }
    }
}

/// Apply all chosen Boons & Flaws mechanically at game start (after scenario base setup).
pub fn apply_destiny_boons_and_flaws(
    sim: &mut crate::sim::Simulation,
    player: Entity,
    spec: &CharacterSpec,
) {
    let mut fate = DestinyFate::default();
    let mut active_boons: Vec<String> = Vec::new();
    let mut active_flaws: Vec<String> = Vec::new();

    for bid in &spec.boons {
        if find_boon(bid).is_some()
            && !fate.boons.contains(bid)
            && !active_boons.iter().any(|x| traits_conflict(x, bid))
        {
            fate.boons.insert(bid.clone());
            active_boons.push(bid.clone());
        }
    }
    for fid in &spec.flaws {
        if find_flaw(fid).is_some()
            && !fate.flaws.contains(fid)
            && !active_boons.iter().any(|x| traits_conflict(x, fid))
            && !active_flaws.iter().any(|x| traits_conflict(x, fid))
        {
            fate.flaws.insert(fid.clone());
            active_flaws.push(fid.clone());
        }
    }

    if let Some(mut ps) = sim.world_mut().get_mut::<PersonaStats>(player) {
        preview_persona_modifiers(&mut ps, spec.spirit_root.as_deref(), &active_boons, &active_flaws);
    }

    if !fate.is_empty() {
        sim.world_mut().entity_mut(player).insert(fate.clone());
    }

    // Apply Boons
    for bid in &active_boons {
        match bid.as_str() {
            "ancestral_ring" => grant_item_to_inv(sim, player, "cosmos_storage_ring"),
            "alchemy_eye" => ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::FurnaceTamer, 4, 35),
            "silver_tongue" => ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::SilverTongue, 4, 35),
            "sword_glimpse" => {
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::Swordplay, 5, 35);
                if let Some(mut dm) = sim.world_mut().get_mut::<DaoMastery>(player) {
                    *dm.daos.entry("sword".to_string()).or_insert(0) += 250;
                }
            }
            "iron_marrow_aptitude" => {
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::IronFist, 4, 35);
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::Weightlifting, 4, 35);
            }
            "herb_whisperer" => {
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::Herbalism, 4, 35);
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::Farming, 4, 35);
                grant_item_to_inv(sim, player, "herb_satchel");
                grant_item_to_inv(sim, player, "dried_spirit_herb");
                grant_item_to_inv(sim, player, "dried_spirit_herb");
            }
            "master_smith_spark" => {
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::SpiritForging, 4, 35);
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::Mining, 3, 35);
                grant_item_to_inv(sim, player, "spirit_iron_ore");
                grant_item_to_inv(sim, player, "spirit_iron_ore");
            }
            "array_scholar" => {
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::ArrayComprehension, 4, 35);
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::TalismanInscription, 4, 35);
                grant_item_to_inv(sim, player, "ward_array_flag");
            }
            "guqin_virtuoso" => {
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::GuqinMusic, 5, 35);
                grant_item_to_inv(sim, player, "jade_guqin_zither");
            }
            "golden_angler" => {
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::Fishing, 4, 35);
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::Cooking, 3, 35);
                grant_item_to_inv(sim, player, "bamboo_fishing_rod");
            }
            "clear_mind_sea" => ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::HeartCalm, 4, 35),
            "wealthy_patron" => {
                if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
                    w.receive_copper_value(180);
                    w.add(CurrencyKind::SpiritStone, 3);
                }
            }
            "antique_eye" => ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::Appraisal, 5, 40),
            "fleet_qinggong" => {
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::QinggongLightness, 4, 30);
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::SevenStarEvasion, 3, 30);
            }
            "shadow_fingers" => {
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::Pickpocketing, 4, 35);
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::BreathStealth, 4, 35);
            }
            "lucid_dreamer" => {
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::DreamCultivation, 4, 40);
                crate::skills::grant_inspiration(sim.world_mut(), player, 600);
            }
            "pious_incense" => {
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::ShrineFaith, 4, 35);
                if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
                    c.karma += 15;
                }
            }
            "poison_immunity_gut" => ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::PoisonStomach, 5, 40),
            "imperial_land_charter" => {
                grant_item_to_inv(sim, player, "land_deed");
                grant_item_to_inv(sim, player, "town_furniture_ticket");
            }
            "beast_kinship" => {
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::BeastWhispering, 4, 35);
                grant_item_to_inv(sim, player, "spirit_beast_bag");
            }
            _ => {}
        }
    }

    // Apply Flaws
    for fid in &active_flaws {
        match fid.as_str() {
            "blood_nemesis" => {
                if let Some(rec) = sim.world_mut().resource_mut::<NemesisBoard>().records.first_mut() {
                    rec.knows_player = true;
                    rec.grudge = rec.grudge.max(65);
                }
            }
            "blocked_yin" => clog_meridians(sim.world_mut(), player, 3),
            "fragile_mind" => {
                if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
                    c.heart_demon = c.heart_demon.saturating_add(15).min(100);
                }
            }
            "debt_slave" => {
                if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
                    *w = Wallet::default();
                }
                sim.world_mut().resource_mut::<Reputation>().add("emerald_market", -20);
            }
            "pill_poison" => {
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::PoisonStomach, 0, -35);
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::FurnaceTamer, 0, -35);
                clog_meridians(sim.world_mut(), player, 1);
            }
            "crippled_arm" => {
                let unequipped = {
                    let mut taken = None;
                    if let Some(mut body) = sim.world_mut().get_mut::<Body>(player)
                        && let Some(part) = body
                            .parts
                            .iter_mut()
                            .find(|p| !p.internal && matches!(p.kind.as_str(), "arm" | "hand") && p.condition != PartCondition::Severed)
                    {
                        part.condition = PartCondition::Severed;
                        taken = part.equipped.take();
                    }
                    taken
                };
                if let Some(item) = unequipped
                    && let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(player)
                {
                    inv.items.push(item);
                }
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::OneArmedBalance, 2, 20);
            }
            "shattered_dantian_start" => {
                let dantian_kind = sim.content().rules.dantian_kind.clone();
                if let Some(mut body) = sim.world_mut().get_mut::<Body>(player) {
                    for p in &mut body.parts {
                        if p.kind == dantian_kind || p.id.contains("dantian") {
                            p.condition = PartCondition::Severed;
                        }
                    }
                }
            }
            "sect_blacklist" => {
                let mut rep = sim.world_mut().resource_mut::<Reputation>();
                rep.add("azure_cloud_sect", -35);
                rep.add("golden_bell_monastery", -35);
            }
            "bandit_bounty" => {
                sim.world_mut().resource_mut::<Reputation>().add("black_wind_bandits", -45);
            }
            "clumsy_hands" => {
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::SpiritForging, 0, -35);
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::FurnaceTamer, 0, -35);
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::TalismanInscription, 0, -35);
            }
            "qi_leak_meridian" => {
                clog_meridians(sim.world_mut(), player, 1);
            }
            "mute_vow" => {
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::SilverTongue, 0, -40);
            }
            "imperial_fugitive" => {
                let mut rep = sim.world_mut().resource_mut::<Reputation>();
                rep.add("mortal_imperial_court", -45);
                rep.add("censorate_clique", -45);
                if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
                    c.karma -= 15;
                }
            }
            "night_terrors" => {
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::DreamCultivation, 0, -40);
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::HeartCalm, 0, -40);
            }
            "heavy_karma" => {
                if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
                    c.karma -= 35;
                }
            }
            "slow_footwork" => {
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::QinggongLightness, 0, -35);
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::SevenStarEvasion, 0, -35);
            }
            "blind_to_arrays" => {
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::ArrayComprehension, 0, -40);
                ensure_skill_min_and_apt(sim.world_mut(), player, SkillId::Appraisal, 0, -40);
            }
            _ => {}
        }
    }

    crate::cultivation::recompute_stats(sim.world_mut(), player);
    if active_flaws.iter().any(|f| f == "qi_leak_meridian")
        && let Some(mut q) = sim.world_mut().get_mut::<Qi>(player)
    {
        q.current = (q.max / 4).max(1);
    }
}

/// Deterministically roll Spirit Root (respecting locked scenario roots), Physique, Boons, and
/// balancing Karmic Flaws so the returned [`CharacterSpec`] fits cleanly inside strict Destiny budget.
pub fn roll_random_fate(reg: &ContentRegistry, seed: u64, base_spec: &CharacterSpec) -> CharacterSpec {
    let mut rng = SimRng::derive(seed, streams::GAMEPLAY ^ 0xFA7E_5EED);
    let mut out = base_spec.clone();
    let scenario = out.scenario.as_deref().and_then(|id| reg.scenarios.get(id));
    let locked_root = scenario.and_then(|s| s.spirit_root.as_deref()).filter(|s| !s.is_empty());

    // 1. Spirit Root
    if let Some(lr) = locked_root {
        out.spirit_root = Some(lr.to_string());
    } else {
        let mut roots: Vec<&str> = reg.spirit_roots.keys().map(String::as_str).collect();
        roots.sort_unstable();
        if !roots.is_empty() {
            let pick = rng.below(roots.len() as u32) as usize;
            out.spirit_root = Some(roots[pick].to_string());
        }
    }

    // 2. Optional Physique (45% chance)
    let mut phys_ids: Vec<&str> = reg.physiques.keys().map(String::as_str).collect();
    phys_ids.sort_unstable();
    if !phys_ids.is_empty() && rng.chance(45) {
        let pick = rng.below(phys_ids.len() as u32) as usize;
        out.physique = Some(phys_ids[pick].to_string());
    } else {
        out.physique = Some("none".to_string());
    }

    // 3. Pick 1..=3 non-conflicting Boons
    out.boons.clear();
    out.flaws.clear();
    let boon_count = 1 + rng.below(3) as usize;
    let mut boon_pool: Vec<&str> = BOONS.iter().map(|b| b.id).collect();
    for _ in 0..boon_count {
        if boon_pool.is_empty() {
            break;
        }
        let idx = rng.below(boon_pool.len() as u32) as usize;
        let pick = boon_pool.remove(idx);
        if !out.boons.iter().any(|x| traits_conflict(x, pick)) {
            out.boons.push(pick.to_string());
        }
    }

    // 4. Balance with non-conflicting Karmic Flaws until `spent <= budget` and surplus <= 3.
    let mut flaw_pool: Vec<&str> = FLAWS.iter().map(|f| f.id).collect();
    for _ in 0..FLAWS.len() {
        let (spent, budget, _) = crate::scenarios::compute_destiny_points(reg, &out);
        if spent <= budget {
            break;
        }
        if flaw_pool.is_empty() {
            break;
        }
        let idx = rng.below(flaw_pool.len() as u32) as usize;
        let pick = flaw_pool.remove(idx);
        if out.boons.iter().any(|x| traits_conflict(x, pick))
            || out.flaws.iter().any(|x| traits_conflict(x, pick))
        {
            continue;
        }
        out.flaws.push(pick.to_string());
    }

    // Safety fallback if random boons/physique exceeded all available flaws.
    let (spent, budget, _) = crate::scenarios::compute_destiny_points(reg, &out);
    if spent > budget {
        out.boons.clear();
        let (sp2, b2, _) = crate::scenarios::compute_destiny_points(reg, &out);
        if sp2 > b2 {
            out.physique = Some("none".to_string());
        }
    }
    out
}

/// Deterministically generate an entire legal randomized character within the strict Destiny budget.
pub fn roll_full_random_character(reg: &ContentRegistry, seed: u64, _keep_sect_mode: bool) -> CharacterSpec {
    let mut rng = SimRng::derive(seed, streams::GAMEPLAY ^ 0xC4A7_1234);
    let mut spec = CharacterSpec::default();

    let scenarios = crate::scenarios::sorted_scenarios(reg);
    if !scenarios.is_empty() {
        let sc = scenarios[rng.below(scenarios.len() as u32) as usize];
        spec.scenario = Some(sc.id.clone());
        spec.species = Some(PlayableSpecies::from_id(&sc.species));
        spec.tutorial = Some(sc.tutorial_default);
        if let Some(sr) = &sc.spirit_root {
            spec.spirit_root = Some(sr.clone());
        }
    }

    let bgs = crate::sim::character_backgrounds();
    if !bgs.is_empty() {
        spec.background = Some(bgs[rng.below(bgs.len() as u32) as usize].id.to_string());
    }

    spec.sex = Some(if rng.chance(50) { Sex::Female } else { Sex::Male });
    spec.age = Some(rng.range_inclusive(17, 28) as u32);
    spec.portrait_seed = Some(1 + rng.below(99_999) as u64);

    if let Some(pool) = reg.name_pools.get("jianghu_person") {
        spec.name = Some(crate::names::generate(pool, &mut rng));
    }

    let mut tids: Vec<&str> = reg.traits.keys().map(String::as_str).collect();
    tids.sort_unstable();
    if !tids.is_empty() {
        let t1 = tids[rng.below(tids.len() as u32) as usize];
        spec.traits.push(t1.to_string());
        let compat: Vec<&str> = tids
            .iter()
            .copied()
            .filter(|&id| {
                id != t1
                    && !reg.traits[t1].excludes.iter().any(|e| e == id)
                    && !reg.traits[id].excludes.iter().any(|e| e == t1)
            })
            .collect();
        if !compat.is_empty() {
            spec.traits.push(compat[rng.below(compat.len() as u32) as usize].to_string());
        }
    }

    roll_random_fate(reg, seed.wrapping_add(17), &spec)
}
