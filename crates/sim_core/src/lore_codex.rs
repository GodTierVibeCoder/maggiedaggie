//! Caves-of-Qud-inspired Living Lore Codex (`v0.5.30` Pillar 3).
//!
//! Combines 8 handcrafted foundational myths with a deterministic replacement-grammar
//! chronicle composer that reads the live `WorldHistoryLedger` through biased faction
//! lenses (`Orthodox`, `Demonic`, `Monastic`, `Imperial`, `Rogue`). Reading physical
//! steles, plaques, and murals grants tangible payoffs: uncovering fogged causal ruins
//! on the World Atlas, surfacing faction quirks, or earning Dao comprehension.

use crate::atlas_intel::AtlasIntelState;
use crate::grid::GridPos;
use crate::rng::SimRng;
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use crate::world_history::WorldHistoryLedger;
use crate::world_sim::{SiteKind, WorldState};
use bevy_ecs::prelude::{Entity, Resource, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Political or doctrinal bias coloring how a historical event is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactionSpin {
    Orthodox,
    Demonic,
    Monastic,
    Imperial,
    Rogue,
}

impl FactionSpin {
    pub const ALL: [Self; 5] = [
        Self::Orthodox,
        Self::Demonic,
        Self::Monastic,
        Self::Imperial,
        Self::Rogue,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Orthodox => "Orthodox Chronicle",
            Self::Demonic => "Demonic Account",
            Self::Monastic => "Monastic Sutra",
            Self::Imperial => "Imperial Record",
            Self::Rogue => "Teahouse Ballad",
        }
    }

    pub fn from_seed(seed: u64, salt: u64) -> Self {
        let mut rng = SimRng::derive(seed, 0x10AE_5A17u64 ^ salt);
        Self::ALL[rng.below(Self::ALL.len() as u32) as usize]
    }
}

/// A handcrafted foundational myth shared across runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandcraftedMyth {
    pub id: &'static str,
    pub title: &'static str,
    pub era: &'static str,
    pub summary: &'static str,
}

pub const HANDCRAFTED_MYTHS: [HandcraftedMyth; 8] = [
    HandcraftedMyth {
        id: "primordial_five_phase_dawn",
        title: "The Primordial Five-Phase Dawn",
        era: "Before Counting",
        summary: "Before sects carved jade gates, Wood, Fire, Earth, Metal, and Water traded blows across an unlit ocean. Where two elements struck in balance, spirit veins settled into stone; where they clashed in spite, the first venomous marshes and cracked peaks woke beneath the sky.",
    },
    HandcraftedMyth {
        id: "sundered_heaven_war",
        title: "The Sundered Heaven War",
        era: "First Sundering",
        summary: "Three Immortal ministries broke their oaths above the Jade Cloud Sea and tore celestial palaces loose from the firmament. Shattered lintels, mad sword spirits, and star-iron debris rained down on mortal valleys, turning old kingdoms into what cultivators now call Fallen Immortal Ruins.",
    },
    HandcraftedMyth {
        id: "meng_po_cauldron",
        title: "The Forging of Meng Po's Cauldron",
        era: "Age of Yellow Springs",
        summary: "After a runaway sovereign refused to forget his debts and flooded three halls of Diyu with lawsuits, Yama cast a bronze cauldron cooled in River Naihe. Every cup erases a lifetime of grudges, though careless souls sometimes spill a drop on their sleeve and remember everything.",
    },
    HandcraftedMyth {
        id: "first_rootless_body_god",
        title: "The First Rootless Body-God",
        era: "Iron-Bone Epoch",
        summary: "Mocked for carrying no spirit root, a blacksmith's apprentice bathed in volcanic slag and quenched his ribs under nine storms of tribulation lightning. When Orthodox elders offered him a seat at the table, he lifted the table, broke it over a stone lock, and walked into the sky on bare feet.",
    },
    HandcraftedMyth {
        id: "birth_of_xinmo",
        title: "The Birth of Parasitic Xinmo",
        era: "Second Shadow Age",
        summary: "Heart Demons did not descend from the void. Legends say the first Xinmo crept out of an elder's swallowed pride during a rushed breakthrough, then learned to whisper polite advice until the elder forgot which voice belonged to the mirror.",
    },
    HandcraftedMyth {
        id: "jade_plains_and_dragon_sea",
        title: "Chronicle of the Jade Plains & Dragon-Sea",
        era: "Early Dynastic Era",
        summary: "Post roads bind the Central Jade Plains to the Dragon-Sea ports, where Great Qian tax clerks argue with Sword-Hall emissaries over every barge of spirit rice. Summer monsoons push skiffs swiftly west while salt winds whisper over sunken bell towers.",
    },
    HandcraftedMyth {
        id: "salt_desert_and_frozen_peaks",
        title: "Chronicle of the Salt Desert & Frozen Peaks",
        era: "Border Watch Era",
        summary: "Caravans crossing the Western Salt Desert distrust mirages that shimmer brighter than silver ingots; at dawn, half those cities return to sand. Northward, hot-spring bathhouses keep frozen-peak watchmen sane through blizzards sharp enough to peel qi shields.",
    },
    HandcraftedMyth {
        id: "southern_miasma_and_badlands",
        title: "Chronicle of the Miasma & Heavenfall Badlands",
        era: "Bitter Harvest Era",
        summary: "Southern stilt towns hang incense lanterns above lotus canals to keep Gu swarms outside the bamboo fences. Beyond them lie the Heavenfall Badlands, where sky-scars still hum with stray thunder and disgraced patriarchs trade stolen manuals under velvet curtains.",
    },
];

/// A single seed-specific inscription or biased book recorded by the player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoreDiscoveryRecord {
    pub title: String,
    pub text: String,
    pub era: String,
    pub spin: FactionSpin,
    pub x: i32,
    pub y: i32,
    pub day: u32,
}

/// Persistent lore codex saved per run (`#[serde(default)]`).
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LoreCodexState {
    pub discovered_myth_ids: BTreeSet<String>,
    pub discovered_inscriptions: Vec<LoreDiscoveryRecord>,
    /// Tracks `(site_id, x, y)` for lore props already read so rewards only fire once.
    pub read_prop_coords: BTreeSet<(u16, i32, i32)>,
}

/// Compose a deterministic, faction-biased chronicle entry from live `WorldHistoryLedger`.
pub fn compose_seed_chronicle_entry(
    seed: u64,
    history: &WorldHistoryLedger,
    spin: FactionSpin,
    salt: u64,
) -> (String, String, String) {
    let mut rng = SimRng::derive(seed, 0xC0DE_10AEu64 ^ salt);

    if !history.fallen_sects.is_empty() && rng.below(3) == 0 {
        let fs = &history.fallen_sects[rng.below(history.fallen_sects.len() as u32) as usize];
        let title = match spin {
            FactionSpin::Orthodox => format!("The Cleansing of {}", fs.sect_name),
            FactionSpin::Demonic => format!("The Treachery Against {}", fs.sect_name),
            FactionSpin::Monastic => format!("Lament for {}'s Fallen Bell", fs.sect_name),
            FactionSpin::Imperial => format!("Case Record: {} ({})", fs.sect_name, fs.fall_year),
            FactionSpin::Rogue => format!("Drinking Song of {}", fs.patriarch_name),
        };
        let body = match spin {
            FactionSpin::Orthodox => format!(
                "In Year {}, righteous banners led by {} ended the unruly ways of {} and cast down {}. The lost manual \"{}\" was sealed beneath the rubble so fools would not repeat their errors.",
                fs.fall_year, fs.destroyer_faction, fs.sect_name, fs.patriarch_name, fs.lost_manual_name
            ),
            FactionSpin::Demonic => format!(
                "Hypocrites of {} ambushed {} in Year {} out of sheer envy for the {}. Remember the name {}: blood paid for that stolen \"{}\" will be collected tenfold.",
                fs.destroyer_faction, fs.sect_name, fs.fall_year, fs.relic_name, fs.patriarch_name, fs.lost_manual_name
            ),
            FactionSpin::Monastic => format!(
                "Year {} saw {} fade like morning dew after clashing with {}. {}, keeper of the {} Dao, chose ash over surrender. Leave incense beside the ruined gate.",
                fs.fall_year, fs.sect_name, fs.destroyer_faction, fs.patriarch_name, fs.dao
            ),
            FactionSpin::Imperial => format!(
                "Ministry Seal, Year {}: {} dissolved following hostilities with {}. Surviving claims to the relic {} and tax arrears remain disputed at coordinates [{}, {}].",
                fs.fall_year, fs.sect_name, fs.destroyer_faction, fs.relic_name, fs.x, fs.y
            ),
            FactionSpin::Rogue => format!(
                "Word in the teahouse says {} hid a chest beside {} when {} burned down in Year {}. Half the drunks swear {} still haunts the broken courtyard.",
                fs.patriarch_name, fs.relic_name, fs.sect_name, fs.fall_year, fs.lost_manual_name
            ),
        };
        return (title, body, format!("Year {}", fs.fall_year));
    }

    if !history.conflicts.is_empty() && rng.below(2) == 0 {
        let cf = &history.conflicts[rng.below(history.conflicts.len() as u32) as usize];
        let title = match spin {
            FactionSpin::Orthodox => format!("Annals of {}", cf.name),
            FactionSpin::Demonic => format!("Blood Ledger: {}", cf.name),
            FactionSpin::Monastic => format!("Vow Against {} Strife", cf.era_name),
            FactionSpin::Imperial => format!("War Register: Year {}", cf.year),
            FactionSpin::Rogue => format!("The Folly of {}", cf.attackers),
        };
        let body = match spin {
            FactionSpin::Orthodox => format!(
                "During the {}, {} met {} in {} and restored order. {} The elders engraved this stone so later disciples remember discipline.",
                cf.era_name, cf.attackers, cf.defenders, cf.name, cf.outcome
            ),
            FactionSpin::Demonic => format!(
                "In Year {}, {} tore straight through {}'s smug defenses at {}. Call it whatever lies {} writes: the strong ate first.",
                cf.year, cf.attackers, cf.defenders, cf.name, cf.defenders
            ),
            FactionSpin::Monastic => format!(
                "During {}, {} and {} spilled bitter qi across [{}, {}]. Ten thousand bells could not wash away the outcome: {}",
                cf.era_name, cf.attackers, cf.defenders, cf.x, cf.y, cf.outcome
            ),
            FactionSpin::Imperial => format!(
                "Filed under {}: conflict {} between {} and {} (Year {}). Assessment: {}.",
                cf.era_name, cf.name, cf.attackers, cf.defenders, cf.year, cf.outcome
            ),
            FactionSpin::Rogue => format!(
                "Everyone laughs about Year {} when {} marched at {} during {}. Half the soldiers forgot their boots, yet history still says: {}",
                cf.year, cf.attackers, cf.defenders, cf.name, cf.outcome
            ),
        };
        return (title, body, cf.era_name.clone());
    }

    if !history.eras.is_empty() {
        let era = &history.eras[rng.below(history.eras.len() as u32) as usize];
        let title = format!("{} ({})", era.name, spin.label());
        let body = match spin {
            FactionSpin::Orthodox => format!(
                "In Years {}-{}, the {} shaped the Jianghu through {}. {}",
                era.start_year, era.end_year, era.name, era.theme, era.summary
            ),
            FactionSpin::Demonic => format!(
                "The old masters call Years {}-{} the {}, preaching {}. Those who lived through it know only iron blades held peace. {}",
                era.start_year, era.end_year, era.name, era.theme, era.summary
            ),
            _ => format!(
                "{} (Years {}-{}): {}. {}",
                era.name, era.start_year, era.end_year, era.theme, era.summary
            ),
        };
        return (title, body, era.name.clone());
    }

    let myth = &HANDCRAFTED_MYTHS[rng.below(HANDCRAFTED_MYTHS.len() as u32) as usize];
    (
        format!("{} ({})", myth.title, spin.label()),
        myth.summary.to_string(),
        myth.era.to_string(),
    )
}

/// Read a physical stele, plaque, or mural. First read per prop records a biased inscription
/// (or unlocks a foundational myth) and grants a concrete gameplay payoff.
pub fn read_lore_inscription(
    world: &mut World,
    player: Entity,
    prop_pos: GridPos,
) -> Result<String, String> {
    let cur_site = world.resource::<WorldState>().current_site;
    let key = (cur_site, prop_pos.x, prop_pos.y);
    let already_read = world
        .get_resource::<LoreCodexState>()
        .is_some_and(|lc| lc.read_prop_coords.contains(&key));
    let seed = world.resource::<crate::rng::WorldSeed>().0;
    let cur_day = (world.resource::<GameTime>().ticks / TICKS_PER_DAY) as u32;
    let salt = (u64::from(cur_site) << 32)
        ^ ((prop_pos.x as u32 as u64) << 16)
        ^ (prop_pos.y as u32 as u64);
    let spin = FactionSpin::from_seed(seed, salt);
    let (title, text, era) = {
        let ws = world.resource::<WorldState>();
        compose_seed_chronicle_entry(seed, &ws.history, spin, salt)
    };

    if already_read {
        return Ok(format!("[{}] {}: {}", spin.label(), title, text));
    }

    let myth_unlocked = {
        let mut lc = world.resource_mut::<LoreCodexState>();
        lc.read_prop_coords.insert(key);
        let next_myth = HANDCRAFTED_MYTHS
            .iter()
            .find(|m| !lc.discovered_myth_ids.contains(m.id));
        let unlocked = next_myth.map(|m| {
            lc.discovered_myth_ids.insert(m.id.to_string());
            m.title.to_string()
        });
        if lc.discovered_inscriptions.len() < 40 {
            lc.discovered_inscriptions.push(LoreDiscoveryRecord {
                title: title.clone(),
                text: text.clone(),
                era,
                spin,
                x: prop_pos.x,
                y: prop_pos.y,
                day: cur_day,
            });
        }
        unlocked
    };

    // Concrete first-read payoff: reveal 1 fogged causal ruin on Atlas OR grant +8 Dao comprehension.
    let revealed_ruin = {
        let mut ws = world.resource_mut::<WorldState>();
        let mut found: Option<(u16, String, i32, i32)> = None;
        for s in &mut ws.sites {
            if !s.discovered
                && (s.kind == SiteKind::SecretRealm
                    || s.procedural_tag
                        .as_deref()
                        .is_some_and(|t| t.starts_with("causal_ruin:")))
            {
                s.discovered = true;
                found = Some((s.id, s.name.clone(), s.x, s.y));
                break;
            }
        }
        found
    };

    let payoff = if let Some((sid, sname, sx, sy)) = revealed_ruin {
        if let Some(mut intel) = world.get_resource_mut::<AtlasIntelState>() {
            intel.pinpointed_keys.insert(format!("site:{sid}"));
        }
        format!("Atlas updated: uncovered {sname} [{sx},{sy}]!")
    } else {
        crate::skills::add_dao_points_for_skill(world, player, "sword", 8);
        "Insight gained: +8 Sword Dao comprehension.".to_string()
    };

    let myth_note = myth_unlocked
        .map(|m| format!(" Myth recorded: \"{m}\"."))
        .unwrap_or_default();
    crate::main_saga::on_lore_read(world, cur_site);
    let msg = format!("[{}] {}: {} ({payoff}{myth_note})", spin.label(), title, text);
    push_log(world, msg.clone());
    Ok(msg)
}

/// Compute permanent Dao Forge `(budget_bonus, comprehension_bonus, myths_count)` from `LoreCodexState`.
pub fn lore_dao_forge_bonuses(world: &World) -> (u32, u32, u32) {
    let Some(lc) = world.get_resource::<LoreCodexState>() else {
        return (0, 0, 0);
    };
    let myths = lc.discovered_myth_ids.len() as u32;
    let inscriptions = lc.discovered_inscriptions.len() as u32;
    let budget_bonus = (myths * 3).min(24) + inscriptions.min(12);
    let comprehension_bonus = (myths * 2 + inscriptions / 2).min(20);
    (budget_bonus, comprehension_bonus, myths)
}

/// Compute Dao Forge budget discount (`0..=15`) for modifiers tied to discovered myths.
pub fn lore_modifier_discount(world: &World, spec: &crate::dao_creation::CustomArtSpec) -> u32 {
    use crate::dao_creation::{ArtDelivery, ArtPayload, ArtVfxMotif, ArtVow};
    let Some(lc) = world.get_resource::<LoreCodexState>() else {
        return 0;
    };
    let mut disc = 0u32;
    let delivery = spec.delivery.unwrap_or_else(|| ArtDelivery::from_kind(spec.kind));
    if lc.discovered_myth_ids.contains("sundered_heaven_war")
        && (matches!(delivery, ArtDelivery::NovaRing | ArtDelivery::TargetedBlast)
            || spec.vfx_motif == Some(ArtVfxMotif::VoidShockwave))
    {
        disc += 5;
    }
    if lc.discovered_myth_ids.contains("first_rootless_body_god")
        && (spec.payloads.contains(&ArtPayload::HeavyKnockback)
            || spec.payloads.contains(&ArtPayload::FlurryDouble)
            || spec.vows.contains(&ArtVow::BarehandOnly))
    {
        disc += 5;
    }
    if lc.discovered_myth_ids.contains("primordial_five_phase_dawn")
        && (spec.payloads.contains(&ArtPayload::PaintSurface)
            || delivery == ArtDelivery::ChainArc)
    {
        disc += 5;
    }
    if lc.discovered_myth_ids.contains("birth_of_xinmo")
        && (spec.payloads.contains(&ArtPayload::LifeSiphon)
            || spec.payloads.contains(&ArtPayload::QiSiphon)
            || spec.vfx_motif == Some(ArtVfxMotif::BloodSlash))
    {
        disc += 5;
    }
    disc.min(15)
}
