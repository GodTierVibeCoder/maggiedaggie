//! Phase 20A (`v0.5.30`): Non-Human Living World, 5 Hidden Enclaves, Disguised NPCs,
//! Divine Sense Probing, Companion/Sect Recruitment, and Enclave Rumor Charting.
//!
//! Strictly deterministic via isolated `SimRng` streams (`streams::WORLD_SIM + 937` and `+ 943`).

use crate::atlas_intel::AtlasIntelState;
use crate::components::{
    Appearance, Companion, CreatureKind, CurrencyKind, Dead, DirectPlayerControl, DisplayName,
    Faction, Health, Home, HostileAi, Inventory, NeutralAi, Persona, StableId, ThreePaths, Wallet,
};
use crate::companions::{CompanionOrder, max_companion_party_cap};
use crate::content::{ContentRegistry, FactionGoal};
use crate::grid::GridPos;
use crate::rng::{SimRng, WorldSeed, streams};
use crate::sect::{ColonistAi, SectJob, SectRank, SectState};
use crate::sim::Simulation;
use crate::skills::{SkillId, practice, skill_level};
use crate::social::{Bond, SocialGraph, add_reputation, remember};
use crate::species::{NonHumanState, PlayableSpecies, is_socially_disguised, species_of};
use crate::surfaces::{SurfaceKind, place_surface};
use crate::systems::{GameTime, capitalize, push_log};
use crate::world_sim::{BackgroundNpc, FactionState, OverworldSite, SiteKind, WorldState};
use crate::worldgen::{
    ClimateProvince, OverworldGrid, RoadPathScratch, carve_overworld_road,
};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Marks an NPC living inside an orthodox/human settlement while secretly concealing a
/// non-human `NonHumanState`.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HiddenNonHuman {
    pub revealed: bool,
    pub secret_kept: bool,
}

/// Static template for one of the 5 hidden mortal non-human enclave factions.
#[derive(Debug, Clone, Copy)]
pub struct NonHumanEnclaveTemplate {
    pub id: &'static str,
    pub name: &'static str,
    pub species: PlayableSpecies,
    pub province: ClimateProvince,
    pub biome_id: &'static str,
    pub kind: SiteKind,
    pub color: [u8; 3],
    pub elder_title: &'static str,
    pub specialty_items: &'static [&'static str],
    pub signature_prop: &'static str,
}

pub const NON_HUMAN_ENCLAVES: &[NonHumanEnclaveTemplate; 5] = &[
    NonHumanEnclaveTemplate {
        id: "enclave_yao_court",
        name: "Ten-Thousand-Peaks Yao Court",
        species: PlayableSpecies::SpiritBeast,
        province: ClimateProvince::SouthernMiasmaRainforest,
        biome_id: "misty_bamboo_forest",
        kind: SiteKind::Sect,
        color: [124, 212, 118],
        elder_title: "Yao Court Elder",
        specialty_items: &["beast_core", "huaxing_veil_pill", "lingzhi", "veil_cloak_talisman"],
        signature_prop: "wayside_shrine",
    },
    NonHumanEnclaveTemplate {
        id: "enclave_ghost_town",
        name: "Nine-Springs Ghost Town",
        species: PlayableSpecies::YinGhost,
        province: ClimateProvince::SunderedHeavenfallBadlands,
        biome_id: "weeping_jade_caverns",
        kind: SiteKind::MarketTown,
        color: [158, 124, 224],
        elder_title: "Yin-Gate Magistrate",
        specialty_items: &["veil_cloak_talisman", "bamboo_hat", "soul_cleansing_incense", "minor_healing_pill"],
        signature_prop: "town_bulletin_board",
    },
    NonHumanEnclaveTemplate {
        id: "enclave_mohist_vault",
        name: "Sundered Mohist Gear-Vault",
        species: PlayableSpecies::BronzeAutomaton,
        province: ClimateProvince::WesternSaltDesert,
        biome_id: "fallen_immortal_ruins",
        kind: SiteKind::Sect,
        color: [218, 168, 86],
        elder_title: "Grand Artificer Chassis",
        specialty_items: &["bronze_auxiliary_arm", "spirit_iron_ore", "spirit_stone", "mid_spirit_stone"],
        signature_prop: "furnace",
    },
    NonHumanEnclaveTemplate {
        id: "enclave_sword_mound",
        name: "Ancient Sword-Mound Sanctuary",
        species: PlayableSpecies::SwordSpirit,
        province: ClimateProvince::EasternDragonSea,
        biome_id: "azure_cloud_sect",
        kind: SiteKind::Sect,
        color: [108, 216, 242],
        elder_title: "Mound-Keeper Spirit Blade",
        specialty_items: &["spirit_iron_jian", "spirit_iron_ore", "sword_qi_scroll", "whetstone"],
        signature_prop: "town_bulletin_board",
    },
    NonHumanEnclaveTemplate {
        id: "enclave_banyan_grove",
        name: "Primordial Banyan Shrine-Grove",
        species: PlayableSpecies::PlantSpirit,
        province: ClimateProvince::CentralJadePlains,
        biome_id: "river_village",
        kind: SiteKind::Village,
        color: [98, 226, 174],
        elder_title: "Ancient Banyan Keeper",
        specialty_items: &["lingzhi", "blood_ginseng", "soul_cleansing_incense", "huaxing_veil_pill"],
        signature_prop: "spirit_herb_bed",
    },
];

pub fn is_non_human_enclave_faction(fid: &str) -> bool {
    fid.starts_with("enclave_")
}

pub fn enclave_template(fid: &str) -> Option<&'static NonHumanEnclaveTemplate> {
    NON_HUMAN_ENCLAVES.iter().find(|t| t.id == fid)
}

pub fn enclave_by_species(sp: PlayableSpecies) -> Option<&'static NonHumanEnclaveTemplate> {
    NON_HUMAN_ENCLAVES.iter().find(|t| t.species == sp)
}

/// Seed all 5 hidden non-human enclaves onto every mortal Overworld using an isolated RNG stream.
/// Runs AFTER regional minor factions so existing site indices and streams stay untouched.
pub fn seed_non_human_enclaves(
    seed: u64,
    reg: &ContentRegistry,
    grid: &mut OverworldGrid,
    sites: &mut Vec<OverworldSite>,
    factions: &mut BTreeMap<String, FactionState>,
    npcs: &mut Vec<BackgroundNpc>,
    next_npc_id: &mut u64,
) {
    let w = grid.width();
    let h = grid.height();
    if w < 10 || h < 10 {
        return;
    }
    let mut rng = SimRng::derive(seed ^ 0xE4C1_A7E5_0000_0020, streams::WORLD_SIM + 937);
    let mut prov_cells: BTreeMap<ClimateProvince, Vec<(i32, i32)>> = BTreeMap::new();
    let mut all_land: Vec<(i32, i32)> = Vec::new();
    for y in 3..(h - 3) {
        for x in 3..(w - 3) {
            if grid.get(x, y).walkable_on_foot() {
                let p = grid.province_at(x, y);
                prov_cells.entry(p).or_default().push((x, y));
                all_land.push((x, y));
            }
        }
    }
    if all_land.is_empty() {
        return;
    }

    let mut scratch = RoadPathScratch::new(w, h);
    let fallback_biome = reg.biomes.values().next().map(|b| b.id.clone()).unwrap_or_default();
    let existing_roads: Vec<(i32, i32)> = sites.iter().take(18).map(|s| (s.x, s.y)).collect();

    for tpl in NON_HUMAN_ENCLAVES {
        let mut placed: Option<(i32, i32)> = None;
        let native = prov_cells.get(&tpl.province).filter(|c| !c.is_empty());
        let candidates: &[(i32, i32)] = native.map_or(all_land.as_slice(), Vec::as_slice);

        let start_xy = sites.first().map(|s| (s.x, s.y));
        for min_dist in [5i32, 3i32] {
            for _ in 0..80 {
                let idx = rng.below(candidates.len() as u32) as usize;
                let (cx, cy) = candidates[idx];
                let far_from_start = start_xy.is_none_or(|(sx, sy)| (cx - sx).abs().max((cy - sy).abs()) >= 14);
                let clear_of_sites = sites.iter().all(|s| {
                    let req = if s.discovered { min_dist.max(5) } else { min_dist };
                    (cx - s.x).abs().max((cy - s.y).abs()) >= req
                });
                if far_from_start && clear_of_sites {
                    placed = Some((cx, cy));
                    break;
                }
            }
            if placed.is_some() {
                break;
            }
        }
        if placed.is_none() {
            for _ in 0..60 {
                let idx = rng.below(all_land.len() as u32) as usize;
                let (cx, cy) = all_land[idx];
                if sites.iter().all(|s| (cx - s.x).abs().max((cy - s.y).abs()) >= 2) {
                    placed = Some((cx, cy));
                    break;
                }
            }
        }
        let Some((hx, hy)) = placed else {
            continue;
        };

        let biome_id = reg
            .biomes
            .get(tpl.biome_id)
            .or_else(|| reg.biomes.get(tpl.province.local_biome_id()))
            .map_or_else(|| fallback_biome.clone(), |b| b.id.clone());
        let site_id = sites.len() as u16;
        sites.push(OverworldSite {
            id: site_id,
            name: tpl.name.to_string(),
            kind: tpl.kind,
            faction: tpl.id.to_string(),
            biome_id,
            realm_biome: None,
            x: hx,
            y: hy,
            danger: 3,
            prosperity: 56,
            cleared: false,
            active_event: None,
            snapshot: None,
            discovered: false,
            procedural_tag: Some(format!("non_human_enclave:{}", tpl.id)),
            gate_rung_cleared: 0,
            footprint: Vec::new(),
        });

        // Connect enclave discreetly to the nearest major road/site.
        if let Some(&(rx, ry)) = existing_roads
            .iter()
            .min_by_key(|&&(sx, sy)| (sx - hx).abs() + (sy - hy).abs())
        {
            carve_overworld_road(grid, (hx, hy), (rx, ry), &mut scratch);
        }

        factions.entry(tpl.id.to_string()).or_insert_with(|| FactionState {
            id: tpl.id.to_string(),
            name: tpl.name.to_string(),
            goal: FactionGoal::SecludedDao,
            power: 58,
            wealth: 68,
            grudges: BTreeMap::new(),
            wars: Default::default(),
        });

        // Seed 1 enclave Elder background NPC.
        let nid = *next_npc_id;
        *next_npc_id += 1;
        npcs.push(BackgroundNpc {
            id: nid,
            name: format!("{} {}", tpl.elder_title, (nid % 9) + 1),
            faction: tpl.id.to_string(),
            site_id,
            realm_idx: 3,
            age: 160 + rng.below(180),
            lifespan: 800,
            spouse: None,
            children: Vec::new(),
            rival: None,
            alive: true,
            titles: vec![format!("Keeper of {}", tpl.name)],
        });
    }
}

/// Populate a non-human enclave interior with 4 authentic open non-human residents,
/// a specialty merchant stocked with enclave wares, and a signature enclave landmark prop.
pub fn populate_non_human_enclave_site(sim: &mut Simulation, enclave_id: &str, center: GridPos) {
    let Some(tpl) = enclave_template(enclave_id) else {
        return;
    };
    // Guard against duplicate population on revisiting the same active floor.
    let already_has = sim
        .world_mut()
        .query::<&Faction>()
        .iter(sim.world())
        .any(|f| f.0 == tpl.id);
    if already_has {
        return;
    }

    let seed = sim.world().resource::<WorldSeed>().0;
    let mut rng = SimRng::derive(seed ^ 0xE4C1_0000 ^ (tpl.species as u64 * 97), streams::WORLD_SIM + 939);

    let prop_pos = sim.nearest_free_cell_except(GridPos::new(center.x, center.y - 2), &[]).unwrap_or(center);
    if sim.content().furniture.contains_key(tpl.signature_prop) {
        let _ = crate::furniture::spawn_furniture(
            sim.world_mut(),
            tpl.signature_prop,
            None,
            prop_pos,
            None,
            false,
            None,
        );
    } else {
        place_surface(sim.world_mut(), prop_pos, SurfaceKind::SpiritSpring, None);
    }

    let roles: [(&str, &str, GridPos); 4] = [
        ("sect_elder", tpl.elder_title, GridPos::new(center.x - 2, center.y - 1)),
        ("merchant", &format!("{} Quartermaster", tpl.species.label()), GridPos::new(center.x + 2, center.y - 1)),
        ("herbalist", &format!("{} Tender", tpl.species.label()), GridPos::new(center.x - 2, center.y + 2)),
        ("blacksmith", &format!("{} Artisan", tpl.species.label()), GridPos::new(center.x + 2, center.y + 2)),
    ];

    for (idx, (tmpl, role_name, desired)) in roles.iter().enumerate() {
        let spot = sim.nearest_free_cell_except(*desired, &[]).unwrap_or(center);
        let base_tmpl = if sim.content().creatures.contains_key(*tmpl) {
            *tmpl
        } else if sim.content().creatures.contains_key("villager") {
            "villager"
        } else {
            "wanderer"
        };
        let Ok(e) = sim.spawn_creature(base_tmpl, spot, false) else {
            continue;
        };
        let p_seed = seed ^ ((idx as u64 + 1) * 0x51C0_FFEE) ^ (tpl.species as u64 * 313);
        let persona = crate::portrait::roll_persona(&mut rng, crate::content::IntRange { min: 45, max: 220 });
        let port = crate::portrait::build_custom_portrait(sim.content(), seed, p_seed, persona, tpl.species, None);
        {
            let mut em = sim.world_mut().entity_mut(e);
            em.remove::<HostileAi>();
            em.insert((
                DisplayName(role_name.to_string()),
                Faction(tpl.id.to_string()),
                NeutralAi,
                NonHumanState::new(tpl.species),
                persona,
                Appearance {
                    glyph: '@',
                    palette_index: 30,
                    sprite: Some(tpl.species.default_sprite().to_string()),
                },
            ));
            if let Some(p) = port {
                em.insert(p);
            }
        }
        // Stock the quartermaster/merchant with specialty enclave wares.
        if idx == 1 {
            let mut spawned_items = Vec::new();
            for &item_id in tpl.specialty_items {
                if sim.content().items.contains_key(item_id)
                    && let Ok(ie) = sim.spawn_item(item_id, spot)
                {
                    if let Ok(mut iem) = sim.world_mut().get_entity_mut(ie) {
                        iem.remove::<GridPos>();
                    }
                    spawned_items.push(ie);
                }
            }
            if !spawned_items.is_empty() {
                if let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(e) {
                    inv.items.extend(spawned_items);
                } else {
                    sim.world_mut().entity_mut(e).insert(Inventory {
                        items: spawned_items,
                        capacity: 120.0,
                    });
                }
            }
        }
    }
    push_log(
        sim.world_mut(),
        format!(
            "Welcome to {}! Openly {} residents dwell safely here without fear of orthodox patrols.",
            tpl.name,
            tpl.species.label()
        ),
    );
}

/// Convert ~15% of eligible neutral humanoid NPCs on floor-0 non-enclave settlements into
/// secretly disguised non-humans (`HiddenNonHuman`). Uses a strictly isolated RNG stream.
pub fn maybe_seed_disguised_non_humans_on_floor(sim: &mut Simulation, seed: u64, floor: u8) {
    if floor != 0 {
        return;
    }
    let is_enclave = {
        let ws = sim.world().resource::<WorldState>();
        ws.sites
            .get(ws.current_site as usize)
            .and_then(|s| s.procedural_tag.as_deref())
            .is_some_and(|t| t.starts_with("non_human_enclave:"))
    };
    if is_enclave {
        return;
    }
    let eligible: Vec<Entity> = sim
        .world_mut()
        .query_filtered::<(Entity, &CreatureKind), (
            With<NeutralAi>,
            With<Persona>,
            Without<NonHumanState>,
            Without<DirectPlayerControl>,
            Without<Dead>,
            Without<Companion>,
        )>()
        .iter(sim.world())
        .filter(|(_, ck)| {
            !matches!(
                ck.0.as_str(),
                "village_elder" | "imperial_guard" | "censorate_inquisitor" | "shadow_broker"
            )
        })
        .map(|(e, _)| e)
        .collect();
    if eligible.is_empty() {
        return;
    }
    let cur_site = sim.world().resource::<WorldState>().current_site as u64;
    let mut rng = SimRng::derive(
        seed ^ ((cur_site + 1) * 0xD156_015E) ^ (floor as u64 + 1),
        streams::WORLD_SIM + 943,
    );
    let pool = [
        PlayableSpecies::SpiritBeast,
        PlayableSpecies::YinGhost,
        PlayableSpecies::PlantSpirit,
        PlayableSpecies::BronzeAutomaton,
        PlayableSpecies::SwordSpirit,
    ];
    let mut converted = 0usize;
    for &e in &eligible {
        if rng.chance(15) {
            let sp = pool[rng.below(pool.len() as u32) as usize];
            let mut nh = NonHumanState::new(sp);
            nh.human_form = true;
            sim.world_mut().entity_mut(e).insert((
                nh,
                HiddenNonHuman { revealed: false, secret_kept: false },
            ));
            converted += 1;
        }
    }
    // Guarantee at least 1 hidden non-human on settlements with 5+ eligible NPCs.
    if converted == 0 && eligible.len() >= 5 {
        let idx = rng.below(eligible.len() as u32) as usize;
        let sp = pool[rng.below(pool.len() as u32) as usize];
        let mut nh = NonHumanState::new(sp);
        nh.human_form = true;
        sim.world_mut().entity_mut(eligible[idx]).insert((
            nh,
            HiddenNonHuman { revealed: false, secret_kept: false },
        ));
    }
}

/// True when the player can perceive an NPC's non-human identity without extra probing.
pub fn can_sense_hidden_non_human(world: &World, player: Entity, npc: Entity) -> bool {
    if world.get::<HiddenNonHuman>(npc).is_some_and(|h| h.revealed) {
        return true;
    }
    if world.get::<NonHumanState>(npc).is_some() && world.get::<HiddenNonHuman>(npc).is_none() {
        return true;
    }
    if species_of(world, player) != PlayableSpecies::Human {
        return true;
    }
    if world.get::<ThreePaths>(player).is_some_and(|p| p.soul_stage >= 1) {
        return true;
    }
    skill_level(world, player, SkillId::DivineVigilance) >= 3
        || skill_level(world, player, SkillId::Appraisal) >= 3
}

fn find_npc_by_sid(world: &mut World, sid: u64) -> Option<Entity> {
    world
        .query_filtered::<(Entity, &StableId), Without<Dead>>()
        .iter(world)
        .find(|(_, s)| s.0 == sid)
        .map(|(e, _)| e)
}

impl Simulation {
    /// Scan an NPC with Divine Sense to reveal a disguised `HiddenNonHuman` identity.
    pub fn probe_npc_true_form(&mut self, npc_sid: u64) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let npc = find_npc_by_sid(self.world_mut(), npc_sid).ok_or("Person not nearby.")?;
        practice(self.world_mut(), player, SkillId::Appraisal, 2);
        let nname = self
            .world()
            .get::<DisplayName>(npc)
            .map_or_else(|| "Wayfarer".to_string(), |d| d.0.clone());

        let info = self.world().get::<NonHumanState>(npc).map(|s| s.species);
        let has_hidden = self.world().get::<HiddenNonHuman>(npc).is_some();
        if let Some(sp) = info {
            if has_hidden {
                if let Some(mut h) = self.world_mut().get_mut::<HiddenNonHuman>(npc) {
                    h.revealed = true;
                }
                let msg = format!(
                    "Your Divine Sense pierces their mirage! Beneath mortal robes stands a disguised {} ({})!",
                    sp.label(),
                    capitalize(&nname)
                );
                push_log(self.world_mut(), msg.clone());
                return Ok(msg);
            }
            let msg = format!("{nname} stands openly as a {}.", sp.label());
            push_log(self.world_mut(), msg.clone());
            return Ok(msg);
        }
        let msg = format!("You scan {nname}'s meridians closely. Their aura appears purely mortal.");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Promise to keep a revealed non-human NPC's disguise secret for a major bond boost.
    pub fn keep_non_human_secret(&mut self, npc_sid: u64) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let npc = find_npc_by_sid(self.world_mut(), npc_sid).ok_or("Person not nearby.")?;
        let Some(h) = self.world().get::<HiddenNonHuman>(npc).cloned() else {
            return Err("They have no secret non-human disguise to keep.".to_string());
        };
        if !h.revealed {
            return Err("Probe their true form with Divine Sense first.".to_string());
        }
        if h.secret_kept {
            return Err("You have already sworn to keep their secret.".to_string());
        }
        if let Some(mut dst) = self.world_mut().get_mut::<HiddenNonHuman>(npc) {
            dst.secret_kept = true;
        }
        remember(self.world_mut(), npc, player, "kept non-human secret", 18, true);
        let nname = self
            .world()
            .get::<DisplayName>(npc)
            .map_or_else(|| "Wayfarer".to_string(), |d| d.0.clone());
        let msg = format!("{nname} exhales softly in deep relief. 'Few mortals show such mercy.' (+18 opinion)");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Publicly expose a revealed hidden non-human to orthodox locals.
    pub fn expose_non_human_npc(&mut self, npc_sid: u64) -> Result<String, String> {
        let npc = find_npc_by_sid(self.world_mut(), npc_sid).ok_or("Person not nearby.")?;
        let Some(h) = self.world().get::<HiddenNonHuman>(npc).cloned() else {
            return Err("They are not hiding a secret disguise.".to_string());
        };
        if !h.revealed {
            return Err("Probe their true form before exposing them.".to_string());
        }
        let sp = species_of(self.world(), npc);
        let nname = self
            .world()
            .get::<DisplayName>(npc)
            .map_or_else(|| "Wayfarer".to_string(), |d| d.0.clone());
        if let Some(mut nh) = self.world_mut().get_mut::<NonHumanState>(npc) {
            nh.human_form = false;
        }
        if let Some(mut app) = self.world_mut().get_mut::<Appearance>(npc) {
            app.sprite = Some(sp.default_sprite().to_string());
        }
        if let Ok(mut em) = self.world_mut().get_entity_mut(npc) {
            em.remove::<NeutralAi>().insert(HostileAi);
        }
        let site_fac = self
            .world()
            .resource::<WorldState>()
            .sites
            .get(self.world().resource::<WorldState>().current_site as usize)
            .map(|s| s.faction.clone())
            .unwrap_or_default();
        if !site_fac.is_empty() && !is_non_human_enclave_faction(&site_fac) {
            add_reputation(self.world_mut(), &site_fac, 8);
        }
        let enc_fac = enclave_by_species(sp).map_or("undead", |e| e.id);
        crate::nemesis::mint_social_nemesis(
            self.world_mut(),
            &nname,
            sp.creature_id(),
            enc_fac,
            65,
            "exposed true non-human form to orthodox guards",
        );
        let msg = format!(
            "You expose {nname}'s true {} form! Their mirage shatters and they lunge at you! (+8 local orthodox rep)",
            sp.label()
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Recruit a revealed disguised non-human or open enclave resident as a Companion.
    pub fn recruit_non_human_ally(&mut self, npc_sid: u64) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let npc = find_npc_by_sid(self.world_mut(), npc_sid).ok_or("Person not nearby.")?;
        if self.world().get::<Companion>(npc).is_some() {
            return Err("They already travel in your party.".to_string());
        }
        let Some(nh) = self.world().get::<NonHumanState>(npc).cloned() else {
            return Err("This person is not a non-human ally candidate.".to_string());
        };
        let hidden_opt = self.world().get::<HiddenNonHuman>(npc).cloned();
        if let Some(ref h) = hidden_opt
            && !h.revealed
        {
            return Err("Probe their true form before inviting them as a non-human ally.".to_string());
        }
        let (cap, _) = max_companion_party_cap(self.world(), player);
        let psid = self.world().get::<StableId>(player).map_or(0, |s| s.0);
        let cur_party = self
            .world_mut()
            .query_filtered::<&Companion, Without<Dead>>()
            .iter(self.world())
            .filter(|c| c.leader == psid)
            .count();
        if cur_party >= cap {
            return Err(format!("Party cap reached ({cur_party}/{cap}). Raise Presence or Realm to lead more allies."));
        }
        let nsid = self.world().get::<StableId>(npc).map_or(0, |s| s.0);
        let op = self.opinion_of(StableId(nsid), StableId(psid));
        let same_sp = species_of(self.world(), player) == nh.species;
        let enclave_rep = self
            .world()
            .get::<Faction>(npc)
            .map_or(0, |f| self.world().resource::<crate::social::Reputation>().get(&f.0));
        let willing = op >= 10
            || hidden_opt.is_some_and(|h| h.secret_kept)
            || (same_sp && enclave_rep >= 0)
            || (species_of(self.world(), player) != PlayableSpecies::Human && enclave_rep >= 0);
        if !willing {
            return Err("Build trust first (Keep Their Secret, raise opinion to 10+, or share non-human kinship).".to_string());
        }
        {
            let mut em = self.world_mut().entity_mut(npc);
            em.remove::<(NeutralAi, Home, HostileAi)>();
            em.insert((Companion { leader: psid }, CompanionOrder::default()));
        }
        self.world_mut()
            .resource_mut::<SocialGraph>()
            .bond(StableId(psid), StableId(nsid), Bond::Friend);
        let nname = self
            .world()
            .get::<DisplayName>(npc)
            .map_or_else(|| "Wayfarer".to_string(), |d| d.0.clone());
        let msg = format!("{nname} ({}) pledges to walk the Jianghu beside you!", nh.species.label());
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Invite a revealed/open non-human NPC into your founded Sect roster (`ColonistAi`).
    pub fn invite_non_human_to_sect(&mut self, npc_sid: u64) -> Result<String, String> {
        if !self.sect_founded() {
            return Err("Found your own Sect first (F6) before inviting disciples.".to_string());
        }
        let npc = find_npc_by_sid(self.world_mut(), npc_sid).ok_or("Person not nearby.")?;
        let Some(nh) = self.world().get::<NonHumanState>(npc).cloned() else {
            return Err("This person is not a non-human candidate.".to_string());
        };
        if let Some(h) = self.world().get::<HiddenNonHuman>(npc)
            && !h.revealed
        {
            return Err("Probe their true form before recruiting them into your Sect.".to_string());
        }
        let sect_fac = self.world().resource::<SectState>().faction.clone();
        let disguised = is_socially_disguised(self.world(), npc);
        self.world_mut().entity_mut(npc).remove::<(NeutralAi, Home, HostileAi)>().insert((
            Faction(sect_fac),
            ColonistAi { job: SectJob::Cultivate, rank: SectRank::OuterDisciple, loyalty: 80 },
        ));
        if let Some(tpl) = enclave_by_species(nh.species) {
            add_reputation(self.world_mut(), tpl.id, 8);
        }
        let ortho_note = if !disguised {
            add_reputation(self.world_mut(), "azure_cloud_sect", -3);
            " (Orthodox whispers ripple: Azure Cloud -3 rep.)"
        } else {
            ""
        };
        let nname = self
            .world()
            .get::<DisplayName>(npc)
            .map_or_else(|| "Wayfarer".to_string(), |d| d.0.clone());
        let msg = format!("{nname} ({}) joins your Sect roster as an Outer Disciple!{ortho_note}", nh.species.label());
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Pay 25c (or free if matching species!) to discover & pinpoint a hidden non-human enclave on the Atlas.
    pub fn chart_non_human_enclave_rumor(&mut self, enclave_id: &str) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let tpl = enclave_template(enclave_id).ok_or("Unknown non-human enclave.")?;
        let is_kin = species_of(self.world(), player) == tpl.species;
        if !is_kin {
            let paid = self
                .world_mut()
                .get_mut::<Wallet>(player)
                .is_some_and(|mut w| w.spend(CurrencyKind::CopperCash, 25));
            if !paid {
                return Err("Need 25c to purchase secret enclave bearings from rumor-brokers.".to_string());
            }
        }
        let found = {
            let mut ws = self.world_mut().resource_mut::<WorldState>();
            let Some(site) = ws.sites.iter_mut().find(|s| s.faction == tpl.id) else {
                return Err("That enclave was not charted on this continent.".to_string());
            };
            site.discovered = true;
            (site.id, site.x, site.y)
        };
        let mut intel = self.world_mut().resource_mut::<AtlasIntelState>();
        intel.known_factions.insert(tpl.id.to_string());
        intel.pinpointed_keys.insert(format!("site:{}", found.0));
        let day = self.world().resource::<GameTime>().day() as u32;
        let cost_txt = if is_kin { "kin intuition (free)" } else { "25c broker fee" };
        let msg = format!(
            "Charted {} at [{},{}] via {cost_txt}! (Day {day})",
            tpl.name, found.1, found.2
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}

/// Companion health & species check helper used by `species.rs`.
pub(crate) fn check_orthodox_companion_shelter(world: &mut World, player: Entity, pos: GridPos) {
    let site_info = {
        let ws = world.resource::<WorldState>();
        if ws.overworld_pos.is_some() {
            return;
        }
        ws.sites.get(ws.current_site as usize).and_then(|s| {
            let p_fac = world
                .get::<Faction>(player)
                .map_or_else(String::new, |f| f.0.clone());
            if is_non_human_enclave_faction(&s.faction)
                || s.faction == "player_sect"
                || (!p_fac.is_empty() && s.faction == p_fac)
            {
                return None;
            }
            matches!(
                s.kind,
                SiteKind::Village | SiteKind::MarketTown | SiteKind::ImperialCapital | SiteKind::Sect
            )
            .then(|| (s.id, s.name.clone(), s.faction.clone()))
        })
    };
    let Some((sid, sname, sfac)) = site_info else {
        return;
    };
    let psid = world.get::<StableId>(player).map_or(0, |s| s.0);
    let exposed_comp: Option<(Entity, String, Option<u16>)> = world
        .iter_entities()
        .filter(|e| {
            e.get::<Dead>().is_none()
                && e.get::<Companion>().is_some_and(|c| c.leader == psid)
                && e.get::<GridPos>().is_some_and(|cp| cp.chebyshev(pos) <= 6)
                && e.get::<NonHumanState>()
                    .is_some_and(|st| st.species != PlayableSpecies::Human)
                && !is_socially_disguised(world, e.id())
        })
        .map(|e| {
            let nm = e
                .get::<DisplayName>()
                .map_or_else(|| "companion".to_string(), |d| d.0.clone());
            let warned = e.get::<NonHumanState>().and_then(|s| s.warned_at_site);
            (e.id(), nm, warned)
        })
        .next();
    if let Some((ce, cname, warned)) = exposed_comp {
        let _ = Health { current: 1, max: 1 };
        if warned != Some(sid) {
            if let Some(mut dst) = world.get_mut::<NonHumanState>(ce) {
                dst.warned_at_site = Some(sid);
            }
            push_log(
                world,
                format!(
                    "Town watchmen at {sname} eye your undisguised non-human companion {cname} darkly! Disguise them or depart."
                ),
            );
        } else {
            add_reputation(world, &sfac, -2);
            push_log(
                world,
                format!("Harboring undisguised {cname} inside {sname} alarms the orthodox elders (-2 rep)."),
            );
        }
    }
}
