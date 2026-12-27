//! Phase 2.5 (`v0.5.30`): 3-Tier Fog-of-Intel for the Continental World Atlas.
//!
//! - **Tier 0, Unheard**: Distant supply caravans, roving raiders, Nemesis hunters, hidden steles,
//!   sealed ruins, and distant calamities never appear on the Atlas on their own.
//! - **Tier 1, Rumor Zone (`?`)**: Teahouse gossip, NPC dialogue, *Gaibang* eavesdropping, and
//!   bulletin notices place a deterministically jittered fuzzy search circle (`4..=6` tiles wide,
//!   widening slightly as days pass) with an unverified Rumor Ledger (*source, quote, age,
//!   confidence*), **never leaking exact coordinates or cargo**.
//! - **Tier 2, Pinpointed**: Revealed inside the player's **Overworld Divine Sense radius**
//!   (contested against enemy stealth concealment), by physically scouting, via a contracted
//!   *Biaoju* escort writ, or by buying **Informant Intel** / casting a **Divination Sweep**.
//!
//! All query methods are strictly read-only (`&self`) and all jitter uses pure deterministic
//! hashing over `(WorldSeed, subject_key, week)` so `SimRng` is never perturbed.

use crate::ascension_paths::AscensionPathsState;
use crate::components::{Cultivation, Qi, Wallet};
use crate::ecology_phenomena::EcologyPhenomenaState;
use crate::faction_wars::FactionDiplomacyState;
use crate::nemesis::NemesisBoard;
use crate::overworld_map::{RovingKind, RovingParty};
use crate::persona_stats::PersonaStats;
use crate::rng::WorldSeed;
use crate::save::ReplayCommand;
use crate::scene_popups::ScenePopupQueue;
use crate::sect_politics::SectPoliticsState;
use crate::sim::Simulation;
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use crate::world_sim::{SiteKind, WorldState};
use bevy_ecs::prelude::Resource;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtlasRumor {
    pub id: u32,
    pub subject_key: String,
    /// `"caravan"` | `"raiders"` | `"nemesis"` | `"stele"` | `"ruin"` | `"calamity"`
    pub kind: String,
    pub title: String,
    pub source: String,
    pub quote: String,
    pub heard_day: u32,
    /// Deterministically offset from the true coordinate so rumors never reveal the exact tile.
    pub center_x: i32,
    pub center_y: i32,
    /// Search circle radius (`4..=6` tiles; widens as days pass for moving targets).
    pub base_radius: i32,
    pub pinpointed: bool,
}

impl AtlasRumor {
    /// Effective displayed search radius (widens slowly for moving targets).
    pub fn effective_radius(&self, cur_day: u32) -> i32 {
        let age = cur_day.saturating_sub(self.heard_day) as i32;
        let drift = if matches!(self.kind.as_str(), "caravan" | "raiders" | "nemesis") {
            (age / 2).min(4)
        } else {
            0
        };
        (self.base_radius + drift).clamp(3, 10)
    }

    pub fn confidence_label(&self, cur_day: u32) -> &'static str {
        if self.pinpointed {
            return "Confirmed";
        }
        let age = cur_day.saturating_sub(self.heard_day);
        if age <= 2 {
            "Medium"
        } else if age <= 6 {
            "Low"
        } else {
            "Stale"
        }
    }
}

/// Phase 3 *Diyu* Corpse-Run marker hook (`✝` pin showing waiting gear).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtlasCorpsePin {
    pub x: i32,
    pub y: i32,
    pub label: String,
    pub day: u32,
}

/// Phase 3 One-Way Retired Cultivator marker hook.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtlasRetiredPin {
    pub x: i32,
    pub y: i32,
    pub name: String,
    pub title: String,
}

/// Pulsing amber divination omen pin forecasting meteors, mirages, ghost markets, or beast tides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtlasOmenPin {
    pub id: u32,
    /// `"meteor"` | `"mirage"` | `"ghost_market"` | `"beast_tide"`
    pub kind: String,
    pub label: String,
    pub x: i32,
    pub y: i32,
    pub expires_day: u32,
}

pub const ATLAS_PROVINCES: [crate::worldgen::ClimateProvince; 6] = [
    crate::worldgen::ClimateProvince::CentralJadePlains,
    crate::worldgen::ClimateProvince::NorthernFrozenPeaks,
    crate::worldgen::ClimateProvince::SouthernMiasmaRainforest,
    crate::worldgen::ClimateProvince::WesternSaltDesert,
    crate::worldgen::ClimateProvince::SunderedHeavenfallBadlands,
    crate::worldgen::ClimateProvince::EasternDragonSea,
];

#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AtlasIntelState {
    pub next_rumor_id: u32,
    pub rumors: Vec<AtlasRumor>,
    pub pinpointed_keys: BTreeSet<String>,
    pub seeded_keys: BTreeSet<String>,
    pub known_factions: BTreeSet<String>,
    pub charted_provinces: BTreeSet<String>,
    pub corpse_pins: Vec<AtlasCorpsePin>,
    pub retired_pins: Vec<AtlasRetiredPin>,
    #[serde(default)]
    pub omen_pins: Vec<AtlasOmenPin>,
    #[serde(default)]
    pub active_chains: Vec<crate::proc_systems::RumorChain>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_crisis: Option<crate::proc_systems::WorldCrisis>,
}

/// Shared Fog-of-Intel check deciding whether a site projects political borders & appears on
/// the Faction Territory Atlas overlay.
pub fn is_faction_site_known_on_atlas(
    s: &crate::world_sim::OverworldSite,
    ws: &WorldState,
    intel: &AtlasIntelState,
    quest_coords: &BTreeSet<(i32, i32)>,
    player_fac: &str,
) -> bool {
    if !crate::regional_factions::is_political_faction(&s.faction) {
        return false;
    }
    if s.id == ws.current_site
        || s.snapshot.is_some()
        || (!player_fac.is_empty() && s.faction == player_fac)
        || quest_coords.contains(&(s.x, s.y))
        || intel.known_factions.contains(&s.faction)
        || intel.pinpointed_keys.contains(&format!("site:{}", s.id))
    {
        return true;
    }
    let explored = ws
        .overworld_explored
        .get(s.y as usize)
        .and_then(|r| r.as_bytes().get(s.x as usize))
        .is_some_and(|&b| b == b'1' || b == b'#');
    if explored
        && (s.discovered || !crate::non_human_world::is_non_human_enclave_faction(&s.faction))
    {
        return true;
    }
    if crate::regional_factions::is_great_power_faction(&s.faction, player_fac) {
        return matches!(s.kind, SiteKind::ImperialCapital | SiteKind::Sect | SiteKind::MarketTown);
    }
    // Public lawful regional minor HQs (clans/sects/leagues) show on the Turn-1 Factions Atlas so
    // the continent feels alive everywhere; outlaw BanditFortress dens and minor satellite Villages
    // remain fogged until spotted or charted via Town Gate Signposts.
    if crate::regional_factions::is_regional_minor_faction(&s.faction)
        && matches!(s.kind, SiteKind::Sect | SiteKind::MarketTown)
    {
        return true;
    }
    // Charted provinces reveal minor satellite villages while keeping hidden bandit dens and secret non-human enclaves fogged.
    let prov_id = ws.grid.province_at(s.x, s.y).id();
    s.kind != SiteKind::BanditFortress
        && !crate::non_human_world::is_non_human_enclave_faction(&s.faction)
        && intel.charted_provinces.contains(prov_id)
}

/// Pure deterministic hash (FNV-1a 64-bit), never touches `SimRng`.
fn fnv_hash(seed: u64, key: &str, salt: u64) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ salt;
    for b in key.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    h
}

/// Offset `(tx, ty)` deterministically by Chebyshev distance `2..=3` so `center != true_pos`
/// while keeping `(tx, ty)` safely inside `base_radius` (`>= 4`).
pub fn deterministic_rumor_jitter(seed: u64, subject_key: &str, week: u32, tx: i32, ty: i32, w: i32, h: i32) -> (i32, i32) {
    let h1 = fnv_hash(seed, subject_key, week as u64);
    let h2 = fnv_hash(seed, subject_key, (week as u64).wrapping_add(1337));
    let mag_x = 2 + ((h1 % 2) as i32); // 2 or 3
    let mag_y = 2 + ((h2 % 2) as i32);
    let mut dx = if (h1 & 4) == 0 { mag_x } else { -mag_x };
    let mut dy = if (h2 & 4) == 0 { mag_y } else { -mag_y };
    if (h1 & 8) == 0 {
        dy = (h2 % 3) as i32 - 1;
    } else {
        dx = (h1 % 3) as i32 - 1;
    }
    // Clamp inside Overworld map while guaranteeing non-zero offset whenever map allows.
    let mut cx = (tx + dx).clamp(1, (w - 2).max(1));
    let mut cy = (ty + dy).clamp(1, (h - 2).max(1));
    if cx == tx && cy == ty {
        cx = if tx + 2 <= w - 2 { tx + 2 } else { (tx - 2).max(1) };
        cy = if ty < h - 2 { ty + 1 } else { (ty - 1).max(1) };
    }
    (cx, cy)
}

/// Concealment penalty subtracted from the player's Overworld Divine Sense radius.
pub fn stealth_sense_penalty_for_roving(party: &RovingParty, nemesis: &NemesisBoard) -> i32 {
    match party.kind {
        RovingKind::Caravan | RovingKind::SectPatrol => 0,
        RovingKind::BanditRaiders => 2,
        RovingKind::NemesisHunter(nid) => {
            let rank = nemesis
                .records
                .iter()
                .find(|r| r.id == nid)
                .map_or(1, |r| r.rank as i32);
            3 + rank
        }
    }
}

/// Resolve the live true `(x, y)` of any supported `subject_key`, if it still exists.
pub fn resolve_subject_true_pos(
    subject_key: &str,
    ws: &WorldState,
    dip: &FactionDiplomacyState,
    eco: &EcologyPhenomenaState,
) -> Option<(i32, i32, i32)> {
    // Returns (x, y, stealth_penalty)
    if let Some(rest) = subject_key.strip_prefix("roving:") {
        let id: u64 = rest.parse().ok()?;
        let p = ws.roving_parties.iter().find(|r| r.id == id)?;
        let pen = match p.kind {
            RovingKind::Caravan | RovingKind::SectPatrol => 0,
            RovingKind::BanditRaiders => 2,
            RovingKind::NemesisHunter(_) => 4,
        };
        return Some((p.x, p.y, pen));
    }
    if let Some(rest) = subject_key.strip_prefix("supply_caravan:") {
        let id: u16 = rest.parse().ok()?;
        let c = dip.caravans.iter().find(|c| c.id == id && !c.arrived && !c.intercepted)?;
        let orig = ws.sites.get(c.origin_site as usize)?;
        let dest = ws.sites.get(c.target_site as usize)?;
        let t = ((5u8.saturating_sub(c.days_left)) as f32 / 5.0).clamp(0.15, 0.85);
        let cx = orig.x + ((dest.x - orig.x) as f32 * t).round() as i32;
        let cy = orig.y + ((dest.y - orig.y) as f32 * t).round() as i32;
        return Some((cx, cy, 0));
    }
    if let Some(rest) = subject_key.strip_prefix("site:") {
        let id: u16 = rest.parse().ok()?;
        let s = ws.sites.iter().find(|s| s.id == id)?;
        return Some((s.x, s.y, if s.kind == SiteKind::SecretRealm { 2 } else { 1 }));
    }
    if let Some(rest) = subject_key.strip_prefix("nemesis:") {
        let nid: u64 = rest.parse().ok()?;
        if let Some(p) = ws.roving_parties.iter().find(|r| matches!(r.kind, RovingKind::NemesisHunter(id) if id == nid)) {
            return Some((p.x, p.y, 4));
        }
        return None;
    }
    if subject_key == "phenomenon:meteor" && eco.active_meteor_days_left > 0 {
        let s = ws
            .sites
            .iter()
            .find(|s| s.kind == SiteKind::Wilds || s.kind == SiteKind::SecretRealm)?;
        return Some((s.x, s.y, 0));
    }
    if subject_key == "phenomenon:ghost_market" && eco.ghost_market_open {
        let s = ws
            .sites
            .iter()
            .find(|s| s.procedural_tag.as_deref() == Some("ghost_market") || s.kind == SiteKind::BanditFortress)?;
        return Some((s.x, s.y, 3));
    }
    None
}

impl Simulation {
    pub fn atlas_intel(&self) -> &AtlasIntelState {
        self.world().resource::<AtlasIntelState>()
    }

    /// Pure read-only Overworld Divine Sense radius (tiles) and human-readable label.
    pub fn overworld_divine_sense_radius(&self) -> (i32, String) {
        let world = self.world();
        let Some(player) = world
            .iter_entities()
            .find_map(|er| er.contains::<crate::components::DirectPlayerControl>().then_some(er.id()))
        else {
            return (3, "3 Tiles (Mortal)".to_string());
        };
        let realm_id = world.get::<Cultivation>(player).map(|c| c.realm.as_str()).unwrap_or("mortal");
        let realm_idx = self.content().realms.get(realm_id).map_or(0, |r| r.order);
        let soul_tier = world
            .get_resource::<AscensionPathsState>()
            .map_or(0, |ap| ap.soul.soul_tier);
        let unbound_flesh = world
            .get_resource::<AscensionPathsState>()
            .map_or(0, |ap| ap.tixiu.unbound_flesh_tier);
        let wit_bonus = world
            .get::<PersonaStats>(player)
            .map_or(0, |ps| (ps.wit as i32 - 50).max(0) / 18);

        let (base, label_rank) = if realm_idx >= 7 || soul_tier >= 5 || unbound_flesh >= 5 {
            (28, "Immortal / Martial God")
        } else if realm_idx >= 5 || soul_tier >= 4 || unbound_flesh >= 3 {
            (22, "Spirit Severing / Void")
        } else if realm_idx >= 4 || soul_tier >= 3 {
            (16, "Nascent Soul")
        } else if realm_idx >= 3 || soul_tier >= 2 {
            (11, "Core Formation")
        } else if realm_idx >= 2 || soul_tier >= 1 {
            (7, "Foundation / Soul Sense")
        } else if realm_idx >= 1 {
            (5, "Qi Condensation")
        } else {
            (3, "Mortal")
        };
        let total = (base + wit_bonus).clamp(3, 36);
        (total, format!("{total} Tiles ({label_rank})"))
    }

    /// Deterministically seed up to 2 unheard `Tier 1` `?` Rumor Zones from a local teahouse/NPC/board.
    /// Idempotent per `(current_site, week, source_label)` and never touches `SimRng`.
    pub fn seed_local_atlas_rumors(&mut self, source_label: &str) -> usize {
        let cur_day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32 + 1;
        let week = cur_day.saturating_sub(1) / 7;
        let cur_site = self.world_state().current_site;
        let seed_key = format!("{cur_site}:{week}:{source_label}");
        if self.world().resource::<AtlasIntelState>().seeded_keys.contains(&seed_key) {
            return 0;
        }
        let world_seed = self.world().resource::<WorldSeed>().0;
        let (px, py) = self.world_state().player_overworld_pos();
        let (w, h) = self.world_state().ow_dims();
        let existing_keys: BTreeSet<String> = self
            .world()
            .resource::<AtlasIntelState>()
            .rumors
            .iter()
            .map(|r| r.subject_key.clone())
            .collect();
        let pinpointed_keys = self.world().resource::<AtlasIntelState>().pinpointed_keys.clone();
        let (sense_r, _) = self.overworld_divine_sense_radius();

        let ws = self.world_state();
        let dip = self.diplomacy();
        let eco = self.ecology();

        // Candidate list: (subject_key, kind, title, quote, true_x, true_y, base_radius)
        let mut candidates: Vec<(String, String, String, String, i32, i32, i32)> = Vec::new();
        for c in &dip.caravans {
            if c.arrived || c.intercepted {
                continue;
            }
            let sk = format!("supply_caravan:{}", c.id);
            if let Some((tx, ty, _)) = resolve_subject_true_pos(&sk, ws, dip, eco) {
                candidates.push((
                    sk,
                    "caravan".to_string(),
                    format!("? Rumored Caravan: {}", c.faction.replace('_', " ")),
                    format!("Traders whisper of '{}' moving toward its destination along the roads.", c.route_label),
                    tx,
                    ty,
                    5,
                ));
            }
        }
        for p in &ws.roving_parties {
            let sk = format!("roving:{}", p.id);
            let (kind, title, quote) = match p.kind {
                RovingKind::NemesisHunter(_) => (
                    "nemesis",
                    "? Whisper: Masked Blade Asking Your Name".to_string(),
                    "Travelers saw a cold-eyed hunter inquiring after your trail along the back roads.".to_string(),
                ),
                RovingKind::BanditRaiders => (
                    "raiders",
                    "? Rumored Raider Pack".to_string(),
                    format!("Carters warn of armed marauders matching {} lurking off the main pass.", p.name),
                ),
                RovingKind::Caravan => (
                    "caravan",
                    "? Rumored Supply Train".to_string(),
                    format!("Merchants spoke of {} hauling goods through this stretch of province.", p.name),
                ),
                RovingKind::SectPatrol => continue,
            };
            candidates.push((sk, kind.to_string(), title, quote, p.x, p.y, 4));
        }
        for s in ws.sites.iter().filter(|s| {
            crate::regional_factions::is_regional_minor_faction(&s.faction)
                && matches!(s.kind, SiteKind::Sect | SiteKind::MarketTown | SiteKind::BanditFortress)
                && s.id != cur_site
                && !self.world().resource::<AtlasIntelState>().known_factions.contains(&s.faction)
        }) {
            let sk = format!("site:{}", s.id);
            let prov_name = ws.grid.province_at(s.x, s.y).name();
            let (title, quote) = if s.kind == SiteKind::BanditFortress {
                (
                    "? Rumored Outlaw Stronghold".to_string(),
                    format!("Peddlers whisper of black-banner tolls somewhere in {prov_name}."),
                )
            } else {
                (
                    "? Rumored Regional Power".to_string(),
                    format!("Travelers mention local clan banners holding sway out in {prov_name}."),
                )
            };
            candidates.push((sk, "faction".to_string(), title, quote, s.x, s.y, 5));
        }
        for s in ws.sites.iter().filter(|s| {
            matches!(s.kind, SiteKind::SecretRealm | SiteKind::Wilds) && s.id != cur_site
        }) {
            let sk = format!("site:{}", s.id);
            let is_ruin = s.procedural_tag.as_deref().is_some_and(|t| t.contains("ruin") || t.contains("tomb"));
            candidates.push((
                sk,
                if is_ruin { "ruin" } else { "stele" }.to_string(),
                if is_ruin {
                    "? Rumored Forgotten Vault".to_string()
                } else {
                    "? Tale of an Ancient Stele".to_string()
                },
                "Old locals tell tales of hidden qi surges and relics somewhere near this stretch of wilds.".to_string(),
                s.x,
                s.y,
                5,
            ));
        }
        if eco.active_meteor_days_left > 0 {
            let sk = "phenomenon:meteor".to_string();
            if let Some((tx, ty, _)) = resolve_subject_true_pos(&sk, ws, dip, eco) {
                candidates.push((
                    sk,
                    "calamity".to_string(),
                    "? Rumor: Heavenfall Meteor Omen".to_string(),
                    "Night-watchmen swear a falling star streaked toward the outer wilds.".to_string(),
                    tx,
                    ty,
                    6,
                ));
            }
        }
        if eco.ghost_market_open {
            let sk = "phenomenon:ghost_market".to_string();
            if let Some((tx, ty, _)) = resolve_subject_true_pos(&sk, ws, dip, eco) {
                candidates.push((
                    sk,
                    "calamity".to_string(),
                    "? Rumor: Midnight Ghost Market Lights".to_string(),
                    "Night travelers spotted jade-green lanterns vanishing into the mist.".to_string(),
                    tx,
                    ty,
                    5,
                ));
            }
        }

        // Filter to unheard & outside immediate sense; sort deterministically by distance then hash.
        candidates.retain(|(sk, _, _, _, tx, ty, _)| {
            !existing_keys.contains(sk)
                && !pinpointed_keys.contains(sk)
                && (*tx - px).abs().max((*ty - py).abs()) > sense_r
        });
        candidates.sort_by_key(|(sk, _, _, _, tx, ty, _)| {
            (
                (*tx - px).abs().max((*ty - py).abs()),
                fnv_hash(world_seed, sk, week as u64),
            )
        });

        let mut intel = self.world_mut().resource_mut::<AtlasIntelState>();
        intel.seeded_keys.insert(seed_key);
        let mut added = 0usize;
        for (sk, kind, title, quote, tx, ty, rad) in candidates.into_iter().take(2) {
            let (cx, cy) = deterministic_rumor_jitter(world_seed, &sk, week, tx, ty, w, h);
            let id = intel.next_rumor_id.max(1);
            intel.next_rumor_id = id + 1;
            intel.rumors.push(AtlasRumor {
                id,
                subject_key: sk,
                kind,
                title,
                source: source_label.to_string(),
                quote,
                heard_day: cur_day,
                center_x: cx,
                center_y: cy,
                base_radius: rad,
                pinpointed: false,
            });
            added += 1;
        }
        // Keep list tidy (at most 24 active rumors).
        if intel.rumors.len() > 24 {
            let excess = intel.rumors.len() - 24;
            intel.rumors.drain(0..excess);
        }
        added
    }

    /// Upgrade any existing `Tier 1` rumor to `Tier 2` when its true position enters the
    /// player's effective Overworld Divine Sense radius (called on overworld movement/turns).
    pub fn refresh_sensed_atlas_intel(&mut self) {
        let (sense_r, _) = self.overworld_divine_sense_radius();
        let (px, py) = self.world_state().player_overworld_pos();
        let mut newly_spotted: Vec<(String, String)> = Vec::new();
        self.world_mut().resource_scope(|world, mut intel: bevy_ecs::prelude::Mut<AtlasIntelState>| {
            let ws = world.resource::<WorldState>();
            let dip = world.resource::<crate::faction_wars::FactionDiplomacyState>();
            let eco = world.resource::<crate::ecology_phenomena::EcologyPhenomenaState>();
            let nem = world.resource::<NemesisBoard>();
            let mut to_pin: Vec<String> = Vec::new();
            for r in &mut intel.rumors {
                if r.pinpointed {
                    continue;
                }
                if let Some((tx, ty, pen)) = resolve_subject_true_pos(&r.subject_key, ws, dip, eco) {
                    let eff = (sense_r - pen).max(1);
                    if (tx - px).abs().max((ty - py).abs()) <= eff {
                        r.pinpointed = true;
                        to_pin.push(r.subject_key.clone());
                        newly_spotted.push((r.title.clone(), r.subject_key.clone()));
                    }
                }
            }
            for k in to_pin {
                if let Some(rest) = k.strip_prefix("site:")
                    && let Ok(sid) = rest.parse::<u16>()
                    && let Some(site) = ws.sites.iter().find(|s| s.id == sid)
                    && crate::regional_factions::is_political_faction(&site.faction)
                {
                    intel.known_factions.insert(site.faction.clone());
                }
                intel.pinpointed_keys.insert(k);
            }
            // Auto-reveal any regional minor-faction site inside Sense (bandit dens stealth -2).
            for s in &ws.sites {
                if !crate::regional_factions::is_regional_minor_faction(&s.faction) {
                    continue;
                }
                let pen = if s.kind == SiteKind::BanditFortress { 2 } else { 0 };
                let eff = (sense_r - pen).max(1);
                if (s.x - px).abs().max((s.y - py).abs()) <= eff {
                    intel.known_factions.insert(s.faction.clone());
                    intel.pinpointed_keys.insert(format!("site:{}", s.id));
                }
            }
            // Stepping into a province outside the starting province charts its lawful minor factions.
            if !ws.grid.is_empty() {
                let start_prov = ws
                    .sites
                    .first()
                    .map(|s| ws.grid.province_at(s.x, s.y));
                let cur_prov = ws.grid.province_at(px, py);
                if start_prov.is_some_and(|sp| sp != cur_prov) {
                    intel.charted_provinces.insert(cur_prov.id().to_string());
                }
            }
            // Also auto-pinpoint any roving party currently right inside sense.
            for p in &ws.roving_parties {
                let pen = stealth_sense_penalty_for_roving(p, nem);
                let eff = (sense_r - pen).max(1);
                if (p.x - px).abs().max((p.y - py).abs()) <= eff {
                    intel.pinpointed_keys.insert(format!("roving:{}", p.id));
                }
            }
        });
        for (title, _) in newly_spotted {
            let msg = format!("Your Divine Sense pierces the fog, confirmed: {}!", title.trim_start_matches("? "));
            if let Some(mut pq) = self.world_mut().get_resource_mut::<ScenePopupQueue>() {
                pq.push_toast(msg.clone(), "info");
            }
            push_log(self.world_mut(), msg);
        }
    }

    /// Replay-safe intel action (`"buy_informant"` | `"divine_rumor"`) to promote a `Tier 1` rumor
    /// into a `Tier 2` pinpointed exact location on the World Atlas.
    pub fn atlas_intel_action(&mut self, act: &str, rumor_id: u32) -> Result<String, String> {
        self.atlas_intel_action_inner(act, rumor_id, true)
    }

    /// Project up to 3 active divination omen pins (`meteor`, `mirage`, `ghost_market`, `beast_tide`)
    /// onto the World Atlas and prune expired pins.
    pub fn divine_atlas_omens(&mut self) -> Result<String, String> {
        let cur_day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32;
        let seed = self.world().resource::<WorldSeed>().0;
        let (w, h) = (self.world_state().grid.width(), self.world_state().grid.height());
        let mut added = 0usize;
        let mut new_pins: Vec<AtlasOmenPin> = Vec::new();
        {
            let eco = self.world().resource::<EcologyPhenomenaState>();
            let mut next_id = self
                .world()
                .resource::<AtlasIntelState>()
                .omen_pins
                .iter()
                .map(|p| p.id)
                .max()
                .unwrap_or(0)
                + 1;
            if let Some(prov) = eco.active_beast_tide_province {
                let (nx, ny) = match prov {
                    crate::worldgen::ClimateProvince::CentralJadePlains => (0.50f32, 0.45f32),
                    crate::worldgen::ClimateProvince::NorthernFrozenPeaks => (0.45, 0.14),
                    crate::worldgen::ClimateProvince::SouthernMiasmaRainforest => (0.30, 0.80),
                    crate::worldgen::ClimateProvince::WesternSaltDesert => (0.16, 0.48),
                    crate::worldgen::ClimateProvince::SunderedHeavenfallBadlands => (0.72, 0.78),
                    crate::worldgen::ClimateProvince::EasternDragonSea => (0.84, 0.34),
                };
                new_pins.push(AtlasOmenPin {
                    id: next_id,
                    kind: "beast_tide".to_string(),
                    label: format!("Beast Tide: {}", prov.name()),
                    x: (nx * w as f32) as i32,
                    y: (ny * h as f32) as i32,
                    expires_day: cur_day + 7,
                });
                next_id += 1;
            }
            for ts in eco.timed_sites.iter().take(2) {
                if let Some(site) = self.world_state().sites.iter().find(|s| s.id == ts.site_id) {
                    let kind = match ts.kind.as_str() {
                        "mirage" => "mirage",
                        "ghost_market" => "ghost_market",
                        _ => "meteor",
                    };
                    new_pins.push(AtlasOmenPin {
                        id: next_id,
                        kind: kind.to_string(),
                        label: site.name.clone(),
                        x: site.x,
                        y: site.y,
                        expires_day: ts.expires_day.max(cur_day + 3),
                    });
                    next_id += 1;
                }
            }
            if new_pins.is_empty() {
                let mut rng = crate::rng::SimRng::derive(seed, 0x0AE1_0000u64 ^ u64::from(cur_day / 3));
                let kinds = [("meteor", "Heavenfall Meteor Omen"), ("mirage", "Mirage City Shimmer"), ("ghost_market", "Nocturnal Ghost Market")];
                for &(k, lbl) in kinds.iter().take(2) {
                    let span_x = ((w - 8).max(1)) as u32;
                    let span_y = ((h - 8).max(1)) as u32;
                    let ox = 4 + rng.below(span_x) as i32;
                    let oy = 4 + rng.below(span_y) as i32;
                    new_pins.push(AtlasOmenPin {
                        id: next_id,
                        kind: k.to_string(),
                        label: lbl.to_string(),
                        x: ox,
                        y: oy,
                        expires_day: cur_day + 6,
                    });
                    next_id += 1;
                }
            }
        }
        let mut intel = self.world_mut().resource_mut::<AtlasIntelState>();
        intel.omen_pins.retain(|p| p.expires_day >= cur_day);
        for np in new_pins {
            if intel.omen_pins.len() >= 4 {
                break;
            }
            if !intel.omen_pins.iter().any(|p| p.kind == np.kind && p.x == np.x && p.y == np.y) {
                intel.omen_pins.push(np);
                added += 1;
            }
        }
        let total = intel.omen_pins.len();
        let msg = if added > 0 {
            format!("Divination projected {added} Omen Pin(s) onto the World Atlas ({total} active).")
        } else {
            format!("All {total} active Omen Pin(s) are already charted on the World Atlas.")
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Purchase a Cartographer's Province Chart (65c) revealing non-hidden settlements & terrain
    /// across the chosen `ATLAS_PROVINCES[prov_idx]`.
    pub fn buy_province_chart(&mut self, prov_idx: usize) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let prov = ATLAS_PROVINCES
            .get(prov_idx)
            .copied()
            .ok_or("Invalid province index.")?;
        let pid = prov.id().to_string();
        if self.world().resource::<AtlasIntelState>().charted_provinces.contains(&pid) {
            return Ok(format!("{} is already charted on your Atlas.", prov.name()));
        }
        let paid = self
            .world_mut()
            .get_mut::<Wallet>(player)
            .is_some_and(|mut w| w.pay_copper_value(65));
        if !paid {
            return Err("Need 65c (or equivalent silver/spirit stones) for a Province Chart.".to_string());
        }
        let (w, h) = (self.world_state().grid.width(), self.world_state().grid.height());
        let mut revealed_sites = 0usize;
        {
            let mut ws = self.world_mut().resource_mut::<WorldState>();
            let ws_ref = &mut *ws;
            let grid_ref = &ws_ref.grid;
            let mut coords_to_reveal = Vec::new();
            for s in &mut ws_ref.sites {
                if grid_ref.province_at(s.x, s.y) == prov
                    && s.kind != SiteKind::BanditFortress
                    && !crate::non_human_world::is_non_human_enclave_faction(&s.faction)
                {
                    if !s.discovered {
                        s.discovered = true;
                        revealed_sites += 1;
                    }
                    coords_to_reveal.push((s.x, s.y));
                }
            }
            for (sx, sy) in coords_to_reveal {
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let nx = sx + dx;
                        let ny = sy + dy;
                        if nx >= 0
                            && ny >= 0
                            && nx < w
                            && ny < h
                            && let Some(row) = ws.overworld_explored.get_mut(ny as usize)
                        {
                            let bytes = unsafe { row.as_bytes_mut() };
                            if let Some(b) = bytes.get_mut(nx as usize) && *b == b'0' {
                                *b = b'1';
                            }
                        }
                    }
                }
            }
        }
        self.world_mut()
            .resource_mut::<AtlasIntelState>()
            .charted_provinces
            .insert(pid);
        let msg = format!(
            "Bought {} Chart (-65c): revealed {revealed_sites} public landmark(s) on your Atlas!",
            prov.name()
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub(crate) fn atlas_intel_action_inner(
        &mut self,
        act: &str,
        rumor_id: u32,
        record_replay: bool,
    ) -> Result<String, String> {
        if act == "divine_omens" {
            let msg = self.divine_atlas_omens()?;
            if record_replay {
                self.push_replay(ReplayCommand::AtlasIntelAction {
                    act: act.to_string(),
                    rumor_id,
                });
            }
            return Ok(msg);
        }
        if act == "buy_province_chart" {
            let msg = self.buy_province_chart(rumor_id as usize)?;
            if record_replay {
                self.push_replay(ReplayCommand::AtlasIntelAction {
                    act: act.to_string(),
                    rumor_id,
                });
            }
            return Ok(msg);
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let (target_key, target_title, already_pinned) = self
            .world()
            .resource::<AtlasIntelState>()
            .rumors
            .iter()
            .find(|r| r.id == rumor_id)
            .map(|r| (r.subject_key.clone(), r.title.clone(), r.pinpointed))
            .ok_or("Unknown Atlas rumor.")?;
        if already_pinned {
            return Ok(format!("{} is already pinpointed on the Atlas.", target_title.trim_start_matches("? ")));
        }

        let msg = match act {
            "buy_informant" => {
                let in_settlement = !self.in_overworld_map()
                    && self.world_state().sites.get(self.world_state().current_site as usize).is_some_and(|s| {
                        matches!(
                            s.kind,
                            SiteKind::Village | SiteKind::MarketTown | SiteKind::Sect | SiteKind::ImperialCapital
                        )
                    });
                let is_beggar = self
                    .world()
                    .get_resource::<SectPoliticsState>()
                    .is_some_and(|sp| sp.enrolled_faction.as_deref() == Some("beggars_sect"));
                if !in_settlement && !is_beggar {
                    return Err("Visit a town, market, or sect (or join the Beggars' Sect) to hire an informant.".to_string());
                }
                if !is_beggar {
                    let cop = self.world().get::<Wallet>(player).map_or(0, |w| w.copper);
                    if cop < 35 {
                        return Err("Informant fee requires 35c (free for Nine-Knot Beggars' Sect).".to_string());
                    }
                    if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                        w.copper -= 35;
                    }
                }
                let resolved_fac = target_key
                    .strip_prefix("site:")
                    .and_then(|rest| rest.parse::<u16>().ok())
                    .and_then(|sid| self.world_state().sites.iter().find(|s| s.id == sid))
                    .map(|s| s.faction.clone());
                let mut intel = self.world_mut().resource_mut::<AtlasIntelState>();
                if let Some(r) = intel.rumors.iter_mut().find(|r| r.id == rumor_id) {
                    r.pinpointed = true;
                }
                if let Some(fac) = resolved_fac
                    && crate::regional_factions::is_political_faction(&fac)
                {
                    intel.known_factions.insert(fac);
                }
                intel.pinpointed_keys.insert(target_key.clone());
                let fee_note = if is_beggar { "via Gaibang network (free)" } else { "for 35c" };
                format!("Informant confirmed exact route {fee_note}: {}!", target_title.trim_start_matches("? "))
            }
            "divine_rumor" => {
                let realm_id = self
                    .world()
                    .get::<Cultivation>(player)
                    .map(|c| c.realm.as_str())
                    .unwrap_or("mortal");
                let realm_idx = self.content().realms.get(realm_id).map_or(0, |r| r.order);
                let soul_tier = self
                    .world()
                    .get_resource::<AscensionPathsState>()
                    .map_or(0, |ap| ap.soul.soul_tier);
                let has_div = self
                    .world()
                    .get_resource::<EcologyPhenomenaState>()
                    .is_some_and(|e| e.divination_foresight > 0);
                if realm_idx < 2 && soul_tier < 1 && !has_div {
                    return Err("Divination Sweep requires Foundation Establishment, Pure Soul Tier 1+, or Divination Foresight.".to_string());
                }
                let qi_cur = self.world().get::<Qi>(player).map_or(0, |q| q.current);
                if qi_cur < 25 {
                    return Err("Need 25 Qi to cast a Divination Sweep.".to_string());
                }
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current -= 25;
                }
                let resolved_fac = target_key
                    .strip_prefix("site:")
                    .and_then(|rest| rest.parse::<u16>().ok())
                    .and_then(|sid| self.world_state().sites.iter().find(|s| s.id == sid))
                    .map(|s| s.faction.clone());
                let mut intel = self.world_mut().resource_mut::<AtlasIntelState>();
                if let Some(r) = intel.rumors.iter_mut().find(|r| r.id == rumor_id) {
                    r.pinpointed = true;
                }
                if let Some(fac) = resolved_fac
                    && crate::regional_factions::is_political_faction(&fac)
                {
                    intel.known_factions.insert(fac);
                }
                intel.pinpointed_keys.insert(target_key.clone());
                format!("Heaven-Sense sweep locked true coordinates (-25 Qi): {}!", target_title.trim_start_matches("? "))
            }
            _ => return Err(format!("Unknown atlas intel action '{act}'.")),
        };

        if record_replay {
            self.push_replay(ReplayCommand::AtlasIntelAction {
                act: act.to_string(),
                rumor_id,
            });
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Populate deterministic demo rumors, an active siege, a meteor omen, and 1 nearby patrol
    /// inside Divine Sense for `F12` Dev Playtest / screenshot verification.
    pub fn seed_demo_atlas_showcase(&mut self) -> String {
        let cur_day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32 + 1;
        let week = cur_day.saturating_sub(1) / 7;
        let world_seed = self.world().resource::<WorldSeed>().0;
        let (px, py) = self.world_state().player_overworld_pos();
        let (w, h) = self.world_state().ow_dims();

        // Ensure 1 Sect Patrol sits right inside the player's Sense ring for Tier-2 demonstration.
        {
            let mut ws = self.world_mut().resource_mut::<WorldState>();
            let near_x = (px + 2).clamp(1, (w - 2).max(1));
            let near_y = py.clamp(1, (h - 2).max(1));
            if let Some(pat) = ws.roving_parties.iter_mut().find(|p| matches!(p.kind, RovingKind::SectPatrol)) {
                pat.x = near_x;
                pat.y = near_y;
                pat.goal = ((near_x + 4).min(w - 2), near_y);
            }
        }
        // Trigger a sample Meteor omen and Gate Siege if none is active.
        if let Some(mut eco) = self.world_mut().get_resource_mut::<EcologyPhenomenaState>()
            && eco.active_meteor_days_left == 0
        {
            eco.active_meteor_days_left = 3;
        }
        let target_sect = self
            .world_state()
            .sites
            .iter()
            .find(|s| s.kind == SiteKind::Sect)
            .map(|s| (s.id, s.name.clone()));
        if let Some((sid, sname)) = target_sect
            && let Some(mut dip) = self.world_mut().get_resource_mut::<FactionDiplomacyState>()
            && dip.active_siege.is_none()
        {
            dip.active_siege = Some(crate::faction_wars::ActiveGateSiege {
                site_id: sid,
                site_name: sname,
                defending: true,
                wave: 2,
                max_waves: 4,
                enemy_strength: 70,
                defense_arrays_power: 45,
            });
        }

        // Seed up to 3 vivid Tier-1 ? Rumor Zones cleanly around the starting province.
        let mut seeded_n = self.seed_local_atlas_rumors("Willow Ford Teahouse");
        let extra_specs = [
            (
                "roving:901",
                "nemesis",
                "? Whisper: Masked Blade Asking Your Name",
                "Lantern District Inn",
                "A scarred swordsman in a bamboo douli paid silver to ask which road you took.",
                (px - 6).clamp(2, (w - 3).max(2)),
                (py + 4).clamp(2, (h - 3).max(2)),
                4,
            ),
            (
                "site:902",
                "stele",
                "? Rumored Ancient Sword Stele",
                "Old Woodcutter's Tale",
                "A mossy stone blade hums softly when rain falls somewhere east of the river.",
                (px + 8).clamp(2, (w - 3).max(2)),
                (py + 2).clamp(2, (h - 3).max(2)),
                4,
            ),
        ];
        {
            let mut intel = self.world_mut().resource_mut::<AtlasIntelState>();
            // Showcase neighboring provincial regional minor factions alongside Great Powers.
            intel.charted_provinces.insert("central_jade_plains".to_string());
            intel.charted_provinces.insert("western_salt_desert".to_string());
            intel.charted_provinces.insert("northern_frozen_peaks".to_string());
            for (sk, kind, title, src, quote, tx, ty, rad) in extra_specs {
                if intel.rumors.iter().any(|r| r.subject_key == sk) {
                    continue;
                }
                let (cx, cy) = deterministic_rumor_jitter(world_seed, sk, week, tx, ty, w, h);
                let id = intel.next_rumor_id.max(1);
                intel.next_rumor_id = id + 1;
                intel.rumors.push(AtlasRumor {
                    id,
                    subject_key: sk.to_string(),
                    kind: kind.to_string(),
                    title: title.to_string(),
                    source: src.to_string(),
                    quote: quote.to_string(),
                    heard_day: cur_day,
                    center_x: cx,
                    center_y: cy,
                    base_radius: rad,
                    pinpointed: false,
                });
                seeded_n += 1;
            }
        }
        self.refresh_sensed_atlas_intel();
        format!("[DEV] Seeded {seeded_n} Atlas ? rumor zone(s), Gate Siege Wave 2/4, Meteor omen, & nearby Sense patrol.")
    }
}
