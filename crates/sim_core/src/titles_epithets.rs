//! Phase 6 (`v0.5.30`): Dynamic 2-Tier Earned Titles (*Minghao*) & Sticky Street Epithets (*Waihao*).
//!
//! - **Official Titles (*Minghao*)**: Formal offices/ranks synced automatically from Sect Rank/Peak,
//!   player-founded Sect Patriarch/Matriarch, *Biaoju* Tally Rank, Imperial Court Office, *Gaibang*
//!   Knots, *Fomen* Dharma Rank, and `Lv.100` Dao Sainthoods. Freely equippable/unequippable.
//! - **Witnessed Street Epithets (*Waihao*)**: Coined organically by heroic feats and sticky
//!   blunders, tracked **separately for True Face vs. Thousand-Faces Masked Alias**.
//! - **Sticky Blunders**: Infamous nicknames (`sticky: true`) cannot be unequipped for free.
//!   Players must eclipse them with a higher-prestige witnessed feat, win a *Tianjiao* / Grand
//!   Tournament bout, or pay *Tianji* Storytellers (`25c`, or `15c` for *Gaibang*) to spin a new
//!   legend.
//! - **Live Modifiers**: Subtle trade discount, pickpocket suspicion, *Weiya* aura intimidation,
//!   and NPC first-impression opinion modifiers.

use crate::components::{
    CreatureKind, Cultivation, DirectPlayerControl, Faction, StableId, Wallet,
};
use crate::rng::splitmix64;
use crate::save::ReplayCommand;
use crate::sim::Simulation;
use crate::skills::{LearnedSkills, MAX_SKILL_LEVEL, SkillId};
use crate::systems::push_log;
use crate::tianji_scrolls::TianjiState;
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

/// Formal office, sect rank, or `Lv.100` Dao Sainthood title (*Minghao*).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfficialTitleEntry {
    pub id: String,
    pub label: String,
    pub source: String,
}

/// Subtle live gameplay modifiers conferred by an active Street Epithet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EpithetModifiers {
    /// Added to merchant haggle/buy discount percentage (negative = surcharge).
    pub trade_discount_pct: i32,
    /// Added to pickpocket / casing suspicion (positive = easier to spot, harder to steal).
    pub suspicion_delta: i32,
    /// Added to *Weiya* intimidation presence bonus (`>= 3` nudges intimidation threshold by 1).
    pub weiya_bonus: i32,
    /// Baseline NPC greeting / opinion flavor delta.
    pub opinion_delta: i32,
}

impl EpithetModifiers {
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if self.trade_discount_pct != 0 {
            parts.push(format!("Trade {:+}%", self.trade_discount_pct));
        }
        if self.suspicion_delta != 0 {
            parts.push(format!("Suspicion {:+}", self.suspicion_delta));
        }
        if self.weiya_bonus != 0 {
            parts.push(format!("Weiya {:+}", self.weiya_bonus));
        }
        if self.opinion_delta != 0 {
            parts.push(format!("Opinion {:+}", self.opinion_delta));
        }
        if parts.is_empty() {
            "Pure Fame".to_string()
        } else {
            parts.join(" · ")
        }
    }
}

/// Witnessed Jianghu Street Epithet (*Waihao*).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreetEpithetEntry {
    pub id: String,
    pub label: String,
    pub reason: String,
    #[serde(default)]
    pub sticky: bool,
    pub prestige: i32,
    #[serde(default)]
    pub modifiers: EpithetModifiers,
}

/// 2-Tier Earned Titles & Street Epithets attached to the Player and living NPCs.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EarnedTitles {
    pub official_titles: Vec<OfficialTitleEntry>,
    pub active_official: Option<String>,
    pub true_epithets: Vec<StreetEpithetEntry>,
    pub active_true_epithet: Option<String>,
    pub masked_epithets: Vec<StreetEpithetEntry>,
    pub active_masked_epithet: Option<String>,
}

impl EarnedTitles {
    pub fn active_official_entry(&self) -> Option<&OfficialTitleEntry> {
        let id = self.active_official.as_deref()?;
        self.official_titles.iter().find(|t| t.id == id)
    }

    pub fn active_official_label(&self) -> Option<&str> {
        self.active_official_entry().map(|t| t.label.as_str())
    }

    pub fn active_epithet_entry(&self, masked: bool) -> Option<&StreetEpithetEntry> {
        if masked {
            let id = self.active_masked_epithet.as_deref()?;
            self.masked_epithets.iter().find(|e| e.id == id)
        } else {
            let id = self.active_true_epithet.as_deref()?;
            self.true_epithets.iter().find(|e| e.id == id)
        }
    }

    pub fn active_epithet_label(&self, masked: bool) -> Option<&str> {
        self.active_epithet_entry(masked).map(|e| e.label.as_str())
    }

    pub fn upsert_official(&mut self, id: impl Into<String>, label: impl Into<String>, source: impl Into<String>) {
        let id = id.into();
        let label = label.into();
        let source = source.into();
        if let Some(existing) = self.official_titles.iter_mut().find(|t| t.id == id) {
            existing.label = label;
            existing.source = source;
        } else {
            self.official_titles.push(OfficialTitleEntry { id, label, source });
        }
    }
}

/// Replay-safe actions for equipping titles or paying *Tianji* Storytellers to spin a new legend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TitleEpithetAction {
    SelectOfficial(Option<String>),
    SelectEpithet { masked: bool, id: Option<String> },
    SpinNewLegend { masked: bool },
}

/// Active combat perk `(dmg_pct, armor_bonus, qi_discount, summary)` from an equipped Official Title (*Minghao*).
pub fn active_official_title_perk(world: &World, actor: Entity) -> (i32, i32, i32, &'static str) {
    if world.get::<DirectPlayerControl>(actor).is_none() {
        return (0, 0, 0, "");
    }
    let Some(entry) = world.get::<EarnedTitles>(actor).and_then(|t| t.active_official_entry()) else {
        return (0, 0, 0, "");
    };
    let id = entry.id.to_ascii_lowercase();
    if id == "npc_role" {
        return (0, 0, 0, "");
    }
    if id.starts_with("saint_") {
        (15, 1, 1, "Dao Saint: +15% dmg, -1 Qi cost")
    } else if id.starts_with("sect_") || id.contains("patriarch") || id.contains("elder") {
        (10, 2, 0, "Sect Authority: +10% dmg, +2 armor")
    } else if id.starts_with("imperial_") || id.contains("jinyiwei") || id.contains("preceptor") || id.contains("emperor") {
        (8, 3, 0, "Imperial Mandate: +8% dmg, +3 armor")
    } else if id.starts_with("fomen_") || id.contains("dharma") {
        (4, 4, 0, "Vajra Dharma: +4% dmg, +4 armor")
    } else if id.starts_with("biaoju_") || id.starts_with("gaibang_") {
        (5, 2, 1, "Jianghu Veteran: +5% dmg, +2 armor, -1 Qi cost")
    } else {
        (4, 1, 0, "Earned Office: +4% dmg, +1 armor")
    }
}

/// Catalog entry for every canonical witnessed deed & sticky blunder epithet.
pub fn epithet_template(id: &str) -> Option<StreetEpithetEntry> {
    let mk = |id: &str, label: &str, reason: &str, sticky: bool, prestige: i32, m: EpithetModifiers| {
        StreetEpithetEntry {
            id: id.to_string(),
            label: label.to_string(),
            reason: reason.to_string(),
            sticky,
            prestige,
            modifiers: m,
        }
    };
    Some(match id {
        // --- Heroic / Renowned Deeds ---
        "ghost_gate_defier" => mk(
            "ghost_gate_defier",
            "Ghost-Gate Defier",
            "Fought back out of the Ten Halls of Diyu and defied the Book of Life & Death.",
            false,
            75,
            EpithetModifiers { weiya_bonus: 2, opinion_delta: 5, ..Default::default() },
        ),
        "nine_kiln_ash_palm" => mk(
            "nine_kiln_ash_palm",
            "Nine-Kiln Ash Palm",
            "Harmonized a 3-slot Five-Element cauldron into high-grade pills.",
            false,
            60,
            EpithetModifiers { trade_discount_pct: 4, opinion_delta: 4, ..Default::default() },
        ),
        "fist_without_roots" => mk(
            "fist_without_roots",
            "Fist-Without-Roots",
            "Shattered cultivation dogma with rootless Ti Xiu flesh alone.",
            false,
            80,
            EpithetModifiers { weiya_bonus: 3, opinion_delta: 6, ..Default::default() },
        ),
        "silver_needle_bodhisattva" => mk(
            "silver_needle_bodhisattva",
            "Silver-Needle Bodhisattva",
            "Extracted lurking toxins and healed meridian wounds with silver needles.",
            false,
            65,
            EpithetModifiers { trade_discount_pct: 5, suspicion_delta: -10, opinion_delta: 8, ..Default::default() },
        ),
        "moonlight_vault_ghost" => mk(
            "moonlight_vault_ghost",
            "Moonlight Vault Ghost",
            "Lifted an Elder's spatial treasure or high-tier relic without leaving a trace.",
            false,
            70,
            EpithetModifiers { trade_discount_pct: 3, suspicion_delta: -8, ..Default::default() },
        ),
        "first_pride_under_heaven" => mk(
            "first_pride_under_heaven",
            "First Pride Under Heaven",
            "Swept the Continental Heavenly Pride Grand Tournament.",
            false,
            95,
            EpithetModifiers { trade_discount_pct: 8, weiya_bonus: 4, opinion_delta: 12, ..Default::default() },
        ),
        "six_peaks_grand_champion" => mk(
            "six_peaks_grand_champion",
            "Six-Peaks Grand Champion",
            "Swept all three rounds of the 7-Year Grand Sect Lei-Tai Tournament.",
            false,
            88,
            EpithetModifiers { trade_discount_pct: 6, weiya_bonus: 3, opinion_delta: 10, ..Default::default() },
        ),
        // --- Sticky Infamous Blunders (cannot be unequipped for free!) ---
        "soot_faced_pill_bomber" => mk(
            "soot_faced_pill_bomber",
            "Soot-Faced Pill Bomber",
            "Blew up an overheated alchemy cauldron in front of horrified onlookers.",
            true,
            35,
            EpithetModifiers { trade_discount_pct: -4, opinion_delta: -3, ..Default::default() },
        ),
        "sticky_fingers" => mk(
            "sticky_fingers",
            "Sticky-Fingers",
            "Caught red-handed reaching into another's sleeve.",
            true,
            30,
            EpithetModifiers { trade_discount_pct: -6, suspicion_delta: 18, opinion_delta: -8, ..Default::default() },
        ),
        "the_gong_ringer" => mk(
            "the_gong_ringer",
            "The Gong-Ringer",
            "Triggered a full settlement alarm gong lockdown.",
            true,
            40,
            EpithetModifiers { suspicion_delta: 22, weiya_bonus: 1, opinion_delta: -6, ..Default::default() },
        ),
        "river_duck_runaway" => mk(
            "river_duck_runaway",
            "River-Duck Runaway",
            "Bolted clumsily when constables cried halt.",
            true,
            25,
            EpithetModifiers { weiya_bonus: -2, opinion_delta: -5, ..Default::default() },
        ),
        "three_corpse_poisoner" => mk(
            "three_corpse_poisoner",
            "Three-Corpse Poisoner",
            "Implanted a dreaded 30-day antidote leash or poisoned a sect banquet.",
            true,
            45,
            EpithetModifiers { weiya_bonus: 2, suspicion_delta: 12, opinion_delta: -10, ..Default::default() },
        ),
        "lampblack_swindler" => mk(
            "lampblack_swindler",
            "Lampblack Swindler",
            "Sold a freshly painted counterfeit relic at auction that snapped in a duel.",
            true,
            45,
            EpithetModifiers { trade_discount_pct: -8, suspicion_delta: 14, opinion_delta: -6, ..Default::default() },
        ),
        "reeking_auction_fiend" => mk(
            "reeking_auction_fiend",
            "Reeking Auction Fiend",
            "Cleared out a velvet auction hall with lethal corpse-stench and horror.",
            true,
            50,
            EpithetModifiers { trade_discount_pct: -12, suspicion_delta: 25, weiya_bonus: 2, opinion_delta: -12 },
        ),
        "three_year_runaway" => mk(
            "three_year_runaway",
            "Three-Year Runaway",
            "Dodged or threw a scheduled Three-Year Duel Pact before the Jianghu.",
            true,
            35,
            EpithetModifiers { weiya_bonus: -2, opinion_delta: -8, ..Default::default() },
        ),
        "butcher_of_jade_faces" => mk(
            "butcher_of_jade_faces",
            "Butcher of Jade Faces",
            "Mangled a proud cultivator's face in a back-alley bone-sculpting clinic.",
            true,
            55,
            EpithetModifiers { weiya_bonus: 3, suspicion_delta: 16, opinion_delta: -14, ..Default::default() },
        ),
        "turnip_slaying_lunatic" => mk(
            "turnip_slaying_lunatic",
            "Turnip-Slaying Lunatic",
            "Delivered a feral Dao sermon that scared off bandits and watchmen alike.",
            true,
            40,
            EpithetModifiers { weiya_bonus: 3, opinion_delta: -12, ..Default::default() },
        ),
        "hot_potato_framer" => mk(
            "hot_potato_framer",
            "Sleeve-Framing Schemer",
            "Got a truce-bound rival arrested by slipping contraband into their sleeve.",
            false,
            60,
            EpithetModifiers { suspicion_delta: 10, opinion_delta: -4, ..Default::default() },
        ),
        "sand_mirage_swindler" => mk(
            "sand_mirage_swindler",
            "Sand-Mirage Swindler",
            "Flipped Mirage-Bound treasures to mortals before they dissolved into desert sand at sunrise.",
            true,
            -25,
            EpithetModifiers { trade_discount_pct: -8, suspicion_delta: 18, opinion_delta: -6, ..Default::default() },
        ),
        "sonic_busker_menace" => mk(
            "sonic_busker_menace",
            "Sonic Busker Menace",
            "Lulled town watchmen asleep in the bazaar with questionable Guqin street performances.",
            true,
            -15,
            EpithetModifiers { trade_discount_pct: -4, suspicion_delta: 10, opinion_delta: -5, ..Default::default() },
        ),
        "great_sage_stable_menace" => mk(
            "great_sage_stable_menace",
            "Great Sage of the Unlatched Stables",
            "Turned a Rank-0 Bimawen insult post into a stampede across the Jade Cloud terraces.",
            false,
            86,
            EpithetModifiers { weiya_bonus: 3, opinion_delta: 4, ..Default::default() },
        ),
        "banquet_table_flipper" => mk(
            "banquet_table_flipper",
            "Yaochi Table-Flipper",
            "Flipped the Millennial Peach Banquet table straight into an Imperial vault heist.",
            true,
            72,
            EpithetModifiers { weiya_bonus: 3, opinion_delta: -6, ..Default::default() },
        ),
        "legally_deceased_tax_dodger" => mk(
            "legally_deceased_tax_dodger",
            "Legally Deceased Citizen",
            "Used a Diyu death record to politely dodge imperial gate tolls and repo-men.",
            false,
            68,
            EpithetModifiers { trade_discount_pct: 6, suspicion_delta: -12, ..Default::default() },
        ),
        "stele_graffiti_menace" => mk(
            "stele_graffiti_menace",
            "Ancestral Stele Vandal",
            "Carved cheeky footwork critiques straight onto an ascended ancestor's Dao stele.",
            true,
            58,
            EpithetModifiers { weiya_bonus: 2, opinion_delta: -8, ..Default::default() },
        ),
        "false_god_franchisor" => mk(
            "false_god_franchisor",
            "Franchise Shrine Boss",
            "Recruited a con-artist weasel-yao as regional sub-deity for a forty percent incense cut.",
            false,
            70,
            EpithetModifiers { trade_discount_pct: 5, opinion_delta: 5, ..Default::default() },
        ),
        "zen_glare_laureate" => mk(
            "zen_glare_laureate",
            "Silent Zen Laureate",
            "Passed solemn state examinations purely through unbroken, terrifying silence.",
            false,
            76,
            EpithetModifiers { weiya_bonus: 2, opinion_delta: 8, ..Default::default() },
        ),
        "blade_limb_menace" => mk(
            "blade_limb_menace",
            "Trash-Talking Blade-Limb",
            "Bolted yourself straight into a Bronze Automaton's spare auxiliary arm rack.",
            false,
            66,
            EpithetModifiers { weiya_bonus: 2, opinion_delta: 4, ..Default::default() },
        ),
        "pyramid_qi_swindler" => mk(
            "pyramid_qi_swindler",
            "Sovereign Pyramid Swindler",
            "Ran a glossy Sovereign Ascension downline until the Law-Enforcement Hall kicked in the door.",
            true,
            42,
            EpithetModifiers { trade_discount_pct: -8, suspicion_delta: 18, opinion_delta: -10, ..Default::default() },
        ),
        "gullible_junior" => mk(
            "gullible_junior",
            "Gullible Junior",
            "Bought a suspiciously greasy Nine-Yang Foot-Massage manual from a weeping sidewalk beggar.",
            true,
            20,
            EpithetModifiers { trade_discount_pct: -5, opinion_delta: -4, ..Default::default() },
        ),
        "beggar_alley_fated_one" => mk(
            "beggar_alley_fated_one",
            "Alleyway Fated Prodigy",
            "Pulled an authentic Heaven-grade lost scripture out of a dubious sidewalk beggar's sleeve.",
            false,
            74,
            EpithetModifiers { weiya_bonus: 2, opinion_delta: 6, ..Default::default() },
        ),
        "midnight_rule_keeper" => mk(
            "midnight_rule_keeper",
            "Midnight Rule-Keeper",
            "Followed every wooden-board taboo inside a haunted roadside inn until dawn.",
            false,
            64,
            EpithetModifiers { suspicion_delta: -6, opinion_delta: 5, ..Default::default() },
        ),
        "inn_rule_breaker" => mk(
            "inn_rule_breaker",
            "Room-4 Rule-Breaker",
            "Looked straight at the haunted innkeeper's shadow and answered twice after midnight.",
            true,
            38,
            EpithetModifiers { weiya_bonus: 2, opinion_delta: -6, ..Default::default() },
        ),
        "rainstorm_umbrella_baron" => mk(
            "rainstorm_umbrella_baron",
            "Rainstorm Umbrella Baron",
            "Cornered town bamboo-hat and spirit-umbrella supply right before triggering a torrential downpour.",
            false,
            62,
            EpithetModifiers { trade_discount_pct: 6, opinion_delta: -3, ..Default::default() },
        ),
        _ => return None,
    })
}

fn storyteller_legend_pool() -> &'static [(&'static str, &'static str)] {
    &[
        ("cloud_drifting_blade", "Cloud-Drifting Blade"),
        ("jade_lantern_wanderer", "Jade-Lantern Wanderer"),
        ("bamboo_shadow_guest", "Bamboo-Shadow Guest"),
        ("frost_pine_traveler", "Frost-Pine Traveler"),
        ("quiet_river_sage", "Quiet-River Sage"),
        ("iron_tea_drinker", "Iron-Tea Drinker"),
    ]
}

fn npc_seed_epithets() -> &'static [(&'static str, &'static str)] {
    &[
        ("old_kettle", "Old Kettle"),
        ("red_sleeve", "Red-Sleeve"),
        ("three_cups", "Three-Cups"),
        ("iron_abacus", "Iron Abacus"),
        ("white_eyebrow", "White-Eyebrow"),
        ("night_lamp", "Night-Lamp"),
        ("copper_knuckle", "Copper-Knuckle"),
        ("smiling_needle", "Smiling Needle"),
        ("cold_reed", "Cold Reed"),
        ("river_ghost", "River-Ghost"),
    ]
}

fn is_player_masked(world: &World) -> bool {
    world.get_resource::<TianjiState>().is_some_and(|t| t.mask_active)
}

fn is_gaibang_member(world: &World) -> bool {
    world
        .get_resource::<crate::sect_politics::SectPoliticsState>()
        .and_then(|s| s.enrolled_faction.as_deref())
        .is_some_and(|f| f == "beggars_sect")
}

/// Copper cost for paying *Tianji* Storytellers (*Gaibang* members get a rumor discount).
pub fn spin_legend_cost_copper(world: &World) -> u64 {
    if is_gaibang_member(world) { 15 } else { 25 }
}

/// Compute deterministic NPC official title & optional street epithet without mutating RNG streams.
pub fn derive_npc_titles(world: &World, npc: Entity) -> EarnedTitles {
    let mut et = EarnedTitles::default();
    let kind = world.get::<CreatureKind>(npc).map(|k| k.0.as_str()).unwrap_or("");
    let faction = world.get::<Faction>(npc).map(|f| f.0.as_str()).unwrap_or("");
    let sid = world.get::<StableId>(npc).map_or(1, |s| s.0);
    let realm_ord = world
        .get::<Cultivation>(npc)
        .and_then(|c| world.resource::<crate::content::ContentRegistry>().realms.get(&c.realm))
        .map_or(0, |r| r.order);

    let official = match kind {
        "six_doors_catcher" => Some(("npc_role", "Six-Doors Catcher", "Imperial Yamen")),
        "constable" | "yamen_guard" | "town_guard" => Some(("npc_role", "Yamen Constable", "Town Watch")),
        "law_enforcement_elder" => Some(("npc_role", "Enforcement Elder", "Sect Tribunal")),
        "censorate_inquisitor" => Some(("npc_role", "Censorate Inquisitor", "Imperial Court")),
        "monastic_abbot" => Some(("npc_role", "Monastery Abbot", "Fomen Sangha")),
        "sect_elder" => Some(("npc_role", "Inner-Peak Elder", "Sect Council")),
        "sect_recruiter" | "sect_examiner" => Some(("npc_role", "Gate Examiner", "Sect Gate")),
        "herbalist" | "physician" => Some(("npc_role", "Herb-Hall Physician", "Medicine Hall")),
        "blacksmith" | "armorer" => Some(("npc_role", "Forge Master", "Refining Pavilion")),
        "merchant" | "vendor" | "shopkeeper" | "stall_vendor" => Some(("npc_role", "Pavilion Merchant", "Emerald Market")),
        "shadow_broker" => Some(("npc_role", "Shadow Broker", "Black Market")),
        "village_elder" => Some(("npc_role", "Village Elder", "Local Elders")),
        "bandit_chief" | "black_wind_chief" => Some(("npc_role", "Stronghold Chief", "Black Wind")),
        "bandit" | "jackal_bandit" | "raider" => Some(("npc_role", "Black-Wind Raider", "Jianghu Outlaw")),
        "masked_cutthroat" | "masked_elder_assassin" => Some(("npc_role", "Night Blade", "Shadow Pavilion")),
        "jianghu_impostor" => Some(("npc_role", "Wandering Scholar?", "Jianghu Rumor")),
        _ if faction == "azure_cloud_sect" && realm_ord >= 2 => {
            Some(("npc_role", "Azure Cloud Senior", "Azure Cloud Sect"))
        }
        _ if faction == "emerald_market" => Some(("npc_role", "Guild Steward", "Emerald Market")),
        _ if faction == "black_wind_bandits" => Some(("npc_role", "Outlaw Initiate", "Black Wind")),
        _ => None,
    };
    if let Some((oid, olabel, osrc)) = official {
        et.upsert_official(oid, olabel, osrc);
        et.active_official = Some(oid.to_string());
    }

    // Notable NPCs (realm >= 1, roles, or every ~3rd villager) carry a colorful Jianghu street epithet.
    let h = splitmix64(sid.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x51A7_E717);
    let notable = realm_ord >= 1
        || matches!(
            kind,
            "sect_elder" | "monastic_abbot" | "six_doors_catcher" | "shadow_broker" | "blacksmith" | "merchant" | "masked_elder_assassin" | "bandit_chief"
        )
        || h.is_multiple_of(3);
    if notable {
        let pool = npc_seed_epithets();
        let (eid, elabel) = pool[(h as usize) % pool.len()];
        let trade = if kind.contains("merchant") || kind.contains("vendor") { -2 } else { 0 };
        let weiya = if realm_ord >= 3 { 2 } else if realm_ord >= 1 { 1 } else { 0 };
        et.true_epithets.push(StreetEpithetEntry {
            id: eid.to_string(),
            label: elabel.to_string(),
            reason: "Known by locals across the market and tea-houses.".to_string(),
            sticky: false,
            prestige: 20 + realm_ord as i32 * 10,
            modifiers: EpithetModifiers {
                trade_discount_pct: trade,
                weiya_bonus: weiya,
                ..Default::default()
            },
        });
        et.active_true_epithet = Some(eid.to_string());
    }
    et
}

/// Seed `EarnedTitles` on a living NPC entity if it does not yet carry one.
pub fn seed_npc_titles_if_absent(world: &mut World, npc: Entity) {
    if world.get::<DirectPlayerControl>(npc).is_some() || world.get::<EarnedTitles>(npc).is_some() {
        return;
    }
    if world.get::<CreatureKind>(npc).is_none() {
        return;
    }
    let et = derive_npc_titles(world, npc);
    if !et.official_titles.is_empty() || !et.true_epithets.is_empty() {
        world.entity_mut(npc).insert(et);
    }
}

/// Ensure player has `EarnedTitles` synced with Sect, Biaoju, Court, Gaibang, Fomen & Lv.100 skills.
pub fn sync_player_official_titles(world: &mut World) {
    let Some(player) = world.iter_entities().find_map(|er| {
        er.contains::<DirectPlayerControl>().then_some(er.id())
    }) else {
        return;
    };

    let mut discovered: Vec<(String, String, String)> = Vec::new();
    // Baseline wanderer title so the player always has a selectable formal option.
    discovered.push((
        "wandering_cultivator".to_string(),
        "Wandering Cultivator".to_string(),
        "Jianghu".to_string(),
    ));

    if let Some(sp) = world.get_resource::<crate::sect_politics::SectPoliticsState>()
        && let Some(fac) = sp.enrolled_faction.as_deref()
    {
        let pretty_fac = match fac {
            "azure_cloud_sect" => "Azure Cloud",
            "black_wind_bandits" => "Black Wind",
            "beggars_sect" => "Gaibang",
            "monastic_order" | "fomen_monastery" => "Fomen",
            other => other,
        };
        let peak_lbl = sp.peak.label();
        let rank_lbl = sp.rank.label();
        discovered.push((
            "sect_office".to_string(),
            format!("{pretty_fac} · {peak_lbl} {rank_lbl}"),
            "Sect Roster".to_string(),
        ));
        if fac == "beggars_sect" {
            let knots = (sp.rank as u8).clamp(1, 9);
            discovered.push((
                "gaibang_knots".to_string(),
                format!("{knots}-Knot Beggar"),
                "Gaibang Sect".to_string(),
            ));
        }
        if fac.contains("monast") || fac.contains("fomen") {
            let karma = world.get::<Cultivation>(player).map_or(0, |c| c.karma);
            let dharma = if karma <= -20 { "Asura Monk" } else { "Dharma Disciple" };
            discovered.push((
                "fomen_dharma".to_string(),
                dharma.to_string(),
                "Fomen Precepts".to_string(),
            ));
        }
    }

    if let Some(sect) = world.get_resource::<crate::sect::SectState>()
        && sect.founded
        && !sect.name.trim().is_empty()
    {
        discovered.push((
            "sect_founder".to_string(),
            format!("Founder of {}", sect.name),
            "Self-Founded Sect".to_string(),
        ));
    }

    if let Some(bj) = world.get_resource::<crate::biaoju_caravan::BiaojuState>()
        && bj.escorts_completed > 0
    {
        let rank_lbl = crate::biaoju_caravan::BiaojuTallyRank::from_merit(bj.tally_merit).label();
        discovered.push((
            "biaoju_tally".to_string(),
            format!("{rank_lbl} Escort"),
            "Biaoju Guild".to_string(),
        ));
    }

    if let Some(emp) = world.get_resource::<crate::mortal_empire::MortalEmpireState>()
        && emp.player_is_emperor
    {
        discovered.push((
            "imperial_throne".to_string(),
            "Jade Son of Heaven".to_string(),
            "Imperial Court".to_string(),
        ));
    }

    if let Some(skills) = world.get::<LearnedSkills>(player) {
        for sid in SkillId::ALL {
            if skills.level(sid) >= MAX_SKILL_LEVEL {
                let sname = sid.name();
                discovered.push((
                    format!("saint_{sid:?}"),
                    format!("{sname} Saint"),
                    "Lv.100 Dao Sainthood".to_string(),
                ));
            }
        }
    }

    let mut et = world.get::<EarnedTitles>(player).cloned().unwrap_or_default();
    for (id, lbl, src) in discovered {
        et.upsert_official(id, lbl, src);
    }
    if et.active_official.is_none()
        && let Some(first) = et.official_titles.last()
    {
        et.active_official = Some(first.id.clone());
    }
    world.entity_mut(player).insert(et);
}

/// Award a canonical witnessed deed or sticky blunder epithet to the protagonist.
/// Automatically routes to the Masked Alias ledger when `TianjiState.mask_active` is `true`.
pub fn award_player_epithet(world: &mut World, id: &str) -> Option<String> {
    let mut entry = epithet_template(id)?;
    let player = world.iter_entities().find_map(|er| {
        er.contains::<DirectPlayerControl>().then_some(er.id())
    })?;
    let masked = is_player_masked(world);
    let mut et = world.get::<EarnedTitles>(player).cloned().unwrap_or_default();

    let (list, active_slot) = if masked {
        (&mut et.masked_epithets, &mut et.active_masked_epithet)
    } else {
        (&mut et.true_epithets, &mut et.active_true_epithet)
    };

    // Check current active prestige & sticky status for eclipse rules.
    let cur_prestige = active_slot
        .as_deref()
        .and_then(|aid| list.iter().find(|e| e.id == aid))
        .map_or(0, |e| e.prestige);
    let cur_sticky = active_slot
        .as_deref()
        .and_then(|aid| list.iter().find(|e| e.id == aid))
        .is_some_and(|e| e.sticky);

    let already_has = list.iter().any(|e| e.id == entry.id);
    if !already_has {
        // Automatic eclipse: a heroic epithet with strictly higher prestige unlocks any sticky blunder!
        if !entry.sticky
            && cur_sticky
            && entry.prestige > cur_prestige
            && let Some(aid) = active_slot.as_deref()
            && let Some(old) = list.iter_mut().find(|e| e.id == aid)
        {
            old.sticky = false;
        }
        let auto_equip = active_slot.is_none()
            || (entry.sticky && entry.prestige >= cur_prestige)
            || (!entry.sticky && cur_sticky && entry.prestige > cur_prestige)
            || (!entry.sticky && entry.prestige > cur_prestige);
        let label = entry.label.clone();
        if auto_equip {
            *active_slot = Some(entry.id.clone());
        }
        // Keep blunder sticky until eclipsed or spun away.
        if !entry.sticky {
            entry.sticky = false;
        }
        list.push(entry);

        // Sync backwards-compatible TianjiState display strings.
        if let Some(mut tj) = world.get_resource_mut::<TianjiState>() {
            if masked {
                tj.masked_epithet = et
                    .active_epithet_label(true)
                    .unwrap_or(&label)
                    .to_string();
            } else {
                tj.player_epithet = et
                    .active_epithet_label(false)
                    .map(str::to_string);
            }
        }
        world.entity_mut(player).insert(et);
        let where_tag = if masked { " (Masked Alias)" } else { "" };
        let sticky_note = if epithet_template(id).is_some_and(|t| t.sticky) {
            " [STICKY, cannot unequip for free!]"
        } else {
            ""
        };
        let msg = format!("New Jianghu Epithet coined{where_tag}: \"{label}\"{sticky_note}");
        push_log(world, msg.clone());
        if let Some(mut pq) = world.get_resource_mut::<crate::scene_popups::ScenePopupQueue>() {
            pq.push_toast(
                msg.clone(),
                if sticky_note.is_empty() { "gold" } else { "danger" },
            );
        }
        return Some(label);
    }

    // Re-triggering a sticky blunder re-locks and re-equips it if prestige is not eclipsed.
    if entry.sticky && entry.prestige >= cur_prestige {
        if let Some(existing) = list.iter_mut().find(|e| e.id == entry.id) {
            existing.sticky = true;
        }
        *active_slot = Some(entry.id.clone());
        world.entity_mut(player).insert(et);
    }
    None
}

/// Clear any active `sticky` lock on `masked` or True Face epithets (used on Tournament/Tianjiao wins
/// or Shadow Broker alias erasure).
pub fn clear_sticky_epithet_locks(world: &mut World, masked: bool) {
    let Some(player) = world.iter_entities().find_map(|er| {
        er.contains::<DirectPlayerControl>().then_some(er.id())
    }) else {
        return;
    };
    let Some(mut et) = world.get::<EarnedTitles>(player).cloned() else {
        return;
    };
    let list = if masked {
        &mut et.masked_epithets
    } else {
        &mut et.true_epithets
    };
    for e in list.iter_mut() {
        e.sticky = false;
    }
    world.entity_mut(player).insert(et);
}

/// Active `EpithetModifiers` for `who` (uses masked identity ledger if player is masked).
pub fn active_epithet_modifiers(world: &World, who: Entity) -> EpithetModifiers {
    let Some(et) = world.get::<EarnedTitles>(who) else {
        return EpithetModifiers::default();
    };
    let masked = world.get::<DirectPlayerControl>(who).is_some() && is_player_masked(world);
    et.active_epithet_entry(masked)
        .map(|e| e.modifiers)
        .unwrap_or_default()
}

/// Return `(official_title, street_epithet)` strings for display on tooltips, dialogues, POIs & tablets.
pub fn display_title_and_epithet(world: &World, who: Entity) -> (Option<String>, Option<String>) {
    if let Some(et) = world.get::<EarnedTitles>(who) {
        let masked = world.get::<DirectPlayerControl>(who).is_some() && is_player_masked(world);
        return (
            et.active_official_label().map(str::to_string),
            et.active_epithet_label(masked).map(str::to_string),
        );
    }
    if world.get::<DirectPlayerControl>(who).is_some() {
        let tj_ep = world
            .get_resource::<TianjiState>()
            .and_then(|t| {
                if t.mask_active && !t.masked_epithet.is_empty() {
                    Some(t.masked_epithet.clone())
                } else {
                    t.player_epithet.clone()
                }
            });
        return (None, tj_ep);
    }
    if world.get::<CreatureKind>(who).is_some() {
        let derived = derive_npc_titles(world, who);
        return (
            derived.active_official_label().map(str::to_string),
            derived.active_epithet_label(false).map(str::to_string),
        );
    }
    (None, None)
}

/// Compact inline badge string like `Inner-Peak Elder · "Old Kettle"`.
pub fn format_title_epithet_badge(world: &World, who: Entity) -> String {
    let (off, epi) = display_title_and_epithet(world, who);
    match (off, epi) {
        (Some(o), Some(e)) => format!("{o} · \"{e}\""),
        (Some(o), None) => o,
        (None, Some(e)) => format!("\"{e}\""),
        (None, None) => String::new(),
    }
}

impl Simulation {
    /// Ensure player titles are synced and apply a `TitleEpithetAction` cleanly.
    pub fn title_epithet_action(&mut self, act: TitleEpithetAction) -> Result<String, String> {
        self.title_epithet_action_inner(act, true)
    }

    pub(crate) fn title_epithet_action_inner(
        &mut self,
        act: TitleEpithetAction,
        record: bool,
    ) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        sync_player_official_titles(self.world_mut());

        let msg = match &act {
            TitleEpithetAction::SelectOfficial(opt_id) => {
                let mut et = self
                    .world()
                    .get::<EarnedTitles>(player)
                    .cloned()
                    .unwrap_or_default();
                match opt_id {
                    None => {
                        et.active_official = None;
                        self.world_mut().entity_mut(player).insert(et);
                        "Set aside your formal Official Title (Minghao).".to_string()
                    }
                    Some(id) => {
                        let Some(found) = et.official_titles.iter().find(|t| t.id == *id).cloned() else {
                            return Err("That Official Title has not been earned yet.".to_string());
                        };
                        et.active_official = Some(found.id.clone());
                        self.world_mut().entity_mut(player).insert(et);
                        format!("Official Title equipped: {}", found.label)
                    }
                }
            }
            TitleEpithetAction::SelectEpithet { masked, id } => {
                let mut et = self
                    .world()
                    .get::<EarnedTitles>(player)
                    .cloned()
                    .unwrap_or_default();
                let (list, active_slot) = if *masked {
                    (&et.masked_epithets, &mut et.active_masked_epithet)
                } else {
                    (&et.true_epithets, &mut et.active_true_epithet)
                };
                let cur_entry = active_slot
                    .as_deref()
                    .and_then(|aid| list.iter().find(|e| e.id == aid));
                match id {
                    None => {
                        if let Some(cur) = cur_entry
                            && cur.sticky
                        {
                            return Err(format!(
                                "Cannot unequip sticky nickname \"{}\" for free! Eclipse it with a grander feat, win a Tianjiao duel, or pay Tianji Storytellers to spin a new legend.",
                                cur.label
                            ));
                        }
                        *active_slot = None;
                        self.world_mut().entity_mut(player).insert(et);
                        "Cleared active street epithet.".to_string()
                    }
                    Some(target_id) => {
                        let Some(next) = list.iter().find(|e| e.id == *target_id).cloned() else {
                            return Err("That Street Epithet has not been coined yet.".to_string());
                        };
                        if let Some(cur) = cur_entry
                            && cur.sticky
                            && cur.id != next.id
                            && next.prestige <= cur.prestige
                        {
                            return Err(format!(
                                "Sticky nickname \"{}\" (Prestige {}) refuses to be replaced by lesser title \"{}\" (Prestige {}).",
                                cur.label, cur.prestige, next.label, next.prestige
                            ));
                        }
                        *active_slot = Some(next.id.clone());
                        let label = next.label.clone();
                        self.world_mut().entity_mut(player).insert(et);
                        if let Some(mut tj) = self.world_mut().get_resource_mut::<TianjiState>() {
                            if *masked {
                                tj.masked_epithet = label.clone();
                            } else {
                                tj.player_epithet = Some(label.clone());
                            }
                        }
                        format!("Active Street Epithet set to \"{label}\".")
                    }
                }
            }
            TitleEpithetAction::SpinNewLegend { masked } => {
                let cost = spin_legend_cost_copper(self.world());
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.pay_copper_value(cost));
                if !paid {
                    return Err(format!(
                        "Need {cost}c to commission Tianji Storytellers to spin a new legend."
                    ));
                }
                let pool = storyteller_legend_pool();
                let seed = self.seed()
                    ^ self.world().resource::<crate::systems::GameTime>().ticks
                    ^ if *masked { 0xABCD } else { 0x1234 };
                let (lid, llabel) = pool[(splitmix64(seed) as usize) % pool.len()];
                let mut et = self
                    .world()
                    .get::<EarnedTitles>(player)
                    .cloned()
                    .unwrap_or_default();
                let (list, active_slot) = if *masked {
                    (&mut et.masked_epithets, &mut et.active_masked_epithet)
                } else {
                    (&mut et.true_epithets, &mut et.active_true_epithet)
                };
                for e in list.iter_mut() {
                    e.sticky = false;
                }
                if !list.iter().any(|e| e.id == lid) {
                    list.push(StreetEpithetEntry {
                        id: lid.to_string(),
                        label: llabel.to_string(),
                        reason: "Spread across teahouses by paid Tianji Storytellers.".to_string(),
                        sticky: false,
                        prestige: 52,
                        modifiers: EpithetModifiers {
                            trade_discount_pct: 2,
                            opinion_delta: 3,
                            ..Default::default()
                        },
                    });
                }
                *active_slot = Some(lid.to_string());
                self.world_mut().entity_mut(player).insert(et);
                if let Some(mut tj) = self.world_mut().get_resource_mut::<TianjiState>() {
                    if *masked {
                        tj.masked_epithet = llabel.to_string();
                    } else {
                        tj.player_epithet = Some(llabel.to_string());
                    }
                }
                format!(
                    "Paid {cost}c to Tianji Storytellers! Rumors shift, sticky nicknames eclipsed by \"{llabel}\"."
                )
            }
        };

        if record {
            self.push_replay(ReplayCommand::TitleEpithetAct(act));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
