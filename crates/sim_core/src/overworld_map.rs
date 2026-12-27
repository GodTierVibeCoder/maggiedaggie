//! Live 80x50 Overworld traversal, Sword-Flight, roving caravans/patrols/Nemeses,
//! tactical road ambushes/skirmishes, and procedural site-bonus seeding.

use crate::components::*;
use crate::dungeon::{Dungeon, rows_to_tileset, tileset_rows};
use crate::fov::TileSet;
use crate::grid::{Direction, GridPos, Tile, TileMap};
use crate::rng::{SimRng, streams};
use crate::save::{EntitySave, save_entity, spawn_entities};
use crate::sim::{ActiveBiome, Simulation, ZoneName};
use crate::surfaces::{SurfaceKind, SurfaceMap};
use crate::systems::{GameTime, PlayerVision, TICKS_PER_DAY, capitalize, push_log};
use crate::world_sim::{OverworldSite, SiteSnapshot, WorldState, tick_world_sim};
use crate::worldgen::{OverworldGrid, OverworldTerrain};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RovingKind {
    Caravan,
    SectPatrol,
    BanditRaiders,
    NemesisHunter(u64),
}

impl RovingKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Caravan => "Emerald Caravan",
            Self::SectPatrol => "Sect Patrol",
            Self::BanditRaiders => "Bandit Raiders",
            Self::NemesisHunter(_) => "Nemesis Hunting Party",
        }
    }

    pub fn sprite(self) -> &'static str {
        match self {
            Self::Caravan => "roving_caravan",
            Self::SectPatrol => "ow_sect_patrol",
            Self::BanditRaiders => "ow_bandit_raiders",
            Self::NemesisHunter(_) => "ow_nemesis_hunter",
        }
    }

    pub fn glyph(self) -> char {
        match self {
            Self::Caravan => 'C',
            Self::SectPatrol => 'P',
            Self::BanditRaiders => 'B',
            Self::NemesisHunter(_) => 'N',
        }
    }

    pub fn palette_index(self) -> u8 {
        match self {
            Self::Caravan => 29,
            Self::SectPatrol => 30,
            Self::BanditRaiders | Self::NemesisHunter(_) => 26,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RovingParty {
    pub id: u64,
    pub kind: RovingKind,
    pub name: String,
    pub faction: String,
    pub x: i32,
    pub y: i32,
    pub goal: (i32, i32),
    #[serde(default)]
    pub cooldown_until_tick: u64,
}

pub fn seed_roving_parties(grid: &OverworldGrid, sites: &[OverworldSite], rng: &mut SimRng) -> Vec<RovingParty> {
    let mut parties = Vec::new();
    if sites.is_empty() {
        return parties;
    }
    let anchor_max = sites.len().min(9);
    let specs = [
        (1, RovingKind::Caravan, "Emerald Guild Wagon", "emerald_market"),
        (2, RovingKind::Caravan, "Cloud-Silk Spice Caravan", "emerald_market"),
        (3, RovingKind::SectPatrol, "Azure Cloud Sword Patrol", "azure_cloud_sect"),
        (4, RovingKind::SectPatrol, "Lotus Road Watchers", "jianghu"),
        (5, RovingKind::BanditRaiders, "Black Wind Scouting Pack", "black_wind_bandits"),
        (6, RovingKind::BanditRaiders, "Mountain Pass Raiders", "black_wind_bandits"),
    ];
    for (idx, (pid, kind, name, faction)) in specs.into_iter().enumerate() {
        let s_idx = (idx + 1) % anchor_max;
        let g_idx = (idx + 3) % anchor_max;
        let (mut x, mut y) = (sites[s_idx].x, sites[s_idx].y);
        for d in Direction::ALL {
            let p = GridPos::new(x, y).step(d);
            if grid.in_bounds(p.x, p.y) && grid.get(p.x, p.y).walkable_on_foot() {
                x = p.x;
                y = p.y;
                break;
            }
        }
        let goal = (sites[g_idx].x, sites[g_idx].y);
        let _ = rng.below(10);
        parties.push(RovingParty {
            id: pid,
            kind,
            name: name.to_string(),
            faction: faction.to_string(),
            x,
            y,
            goal,
            cooldown_until_tick: 0,
        });
    }
    // Seed deterministic regional minor-faction patrols without perturbing the base RNG stream.
    let mut added_reg = 0usize;
    let mut seen_fac = BTreeSet::new();
    for (i, s) in sites.iter().enumerate() {
        if added_reg >= 6 {
            break;
        }
        if !crate::regional_factions::is_regional_minor_faction(&s.faction)
            || !seen_fac.insert(s.faction.clone())
        {
            continue;
        }
        let (kind, suffix) = match s.kind {
            crate::world_sim::SiteKind::BanditFortress => (RovingKind::BanditRaiders, "Road Raiders"),
            crate::world_sim::SiteKind::MarketTown => (RovingKind::Caravan, "Trade Wagon"),
            _ => (RovingKind::SectPatrol, "Border Patrol"),
        };
        let (mut x, mut y) = (s.x, s.y);
        for d in Direction::ALL {
            let p = GridPos::new(x, y).step(d);
            if grid.in_bounds(p.x, p.y) && grid.get(p.x, p.y).walkable_on_foot() {
                x = p.x;
                y = p.y;
                break;
            }
        }
        let g_idx = (i + 3) % sites.len();
        parties.push(RovingParty {
            id: 100 + added_reg as u64,
            kind,
            name: format!("{} {suffix}", s.name),
            faction: s.faction.clone(),
            x,
            y,
            goal: (sites[g_idx].x, sites[g_idx].y),
            cooldown_until_tick: 0,
        });
        added_reg += 1;
    }
    parties
}

pub(crate) fn despawn_roving_markers(world: &mut World) {
    let markers: Vec<Entity> = world
        .query_filtered::<Entity, With<OverworldRovingRef>>()
        .iter(world)
        .collect();
    for e in markers {
        if world.get_entity(e).is_ok() {
            world.despawn(e);
        }
    }
}

pub(crate) fn sync_roving_markers(sim: &mut Simulation) {
    despawn_roving_markers(sim.world_mut());
    let parties = sim.world_state().roving_parties.clone();
    let player_fac = sim
        .player()
        .and_then(|p| sim.world().get::<Faction>(p))
        .map(|f| f.0.clone())
        .unwrap_or_else(|| "jianghu".to_string());
    for party in parties {
        let pos = GridPos::new(party.x, party.y);
        let sid = sim.next_stable_id();
        let hostile = matches!(party.kind, RovingKind::BanditRaiders | RovingKind::NemesisHunter(_))
            || (party.faction != player_fac
                && sim
                    .world()
                    .resource::<WorldState>()
                    .factions
                    .get(&party.faction)
                    .is_some_and(|f| f.wars.contains(&player_fac)));
        let mut e = sim.world_mut().spawn((
            (
                sid,
                CreatureKind(if matches!(party.kind, RovingKind::Caravan) {
                    "roving_caravan".into()
                } else {
                    "villager".into()
                }),
                DisplayName(party.name),
                Appearance {
                    glyph: party.kind.glyph(),
                    palette_index: party.kind.palette_index(),
                    sprite: Some(party.kind.sprite().to_string()),
                },
                pos,
            ),
            (
                Faction(party.faction),
                Health { current: 30, max: 30 },
                OverworldRovingRef(party.id),
            ),
        ));
        if hostile {
            e.insert(HostileAi);
        } else {
            e.insert(NeutralAi);
        }
    }
}

/// Apply thematic terrain, herbs, veins, steles, rings, or ancient seals on first visit to a procedural site.
pub fn seed_procedural_site_bonuses(sim: &mut Simulation, site_idx: usize) {
    let Some(tag) = sim
        .world_state()
        .sites
        .get(site_idx)
        .and_then(|s| s.procedural_tag.clone())
    else {
        return;
    };
    let (w, h) = (sim.tile_map().width(), sim.tile_map().height());
    let center = GridPos::new(w / 2, h / 2);
    let spot = sim.nearest_free_cell_except(center, &[]).unwrap_or(center);
    match tag.as_str() {
        "qiyu_stele" => {
            let _ = sim.spawn_item("sword_scar_stele", spot);
        }
        "heavenfall_crater" => {
            crate::surfaces::place_surface(sim.world_mut(), spot, SurfaceKind::Fire, None);
            let _ = sim.spawn_item("heavenfall_star_iron", spot);
            let _ = sim.spawn_item("heavenfall_star_iron", center.step(Direction::E));
            let _ = sim.spawn_creature("bandit_chief", center.step(Direction::W), true);
            let _ = sim.spawn_creature("sect_disciple", center.step(Direction::N), true);
        }
        "mirage_city" => {
            crate::surfaces::place_surface(sim.world_mut(), spot, SurfaceKind::SpiritSpring, None);
            let _ = sim.spawn_item("face_changing_mirage_silk", spot);
            let _ = sim.spawn_item("tianji_jade_scroll", center.step(Direction::E));
            let _ = sim.spawn_creature("astral_fiend", center.step(Direction::W), true);
        }
        "sundering_anomaly" => {
            crate::surfaces::place_surface(sim.world_mut(), spot, SurfaceKind::SpiritVein, None);
            let _ = sim.spawn_item("sentient_beast_flame_seed", spot);
            let _ = sim.spawn_creature("tribulation_lightning_spirit", center.step(Direction::E), true);
        }
        "mijing_palace" => {
            let _ = sim.spawn_item("golden_mutant_spirit_herb", spot);
            let _ = sim.spawn_item("mid_spirit_stone", center.step(Direction::E));
            let names: Vec<String> = sim.ecology().mijing.prodigy_roster.iter().take(3).cloned().collect();
            let dirs = [Direction::N, Direction::W, Direction::S];
            for (i, rname) in names.into_iter().enumerate() {
                if let Ok(re) = sim.spawn_creature("sect_disciple", center.step(dirs[i % dirs.len()]), true) {
                    sim.world_mut().entity_mut(re).insert((DisplayName(rname), crate::components::ProperName));
                }
            }
        }
        "herb_valley" => {
            let _ = sim.spawn_item("lingzhi", spot);
            let _ = sim.spawn_item("frost_lotus", spot);
            crate::surfaces::place_surface(sim.world_mut(), spot, SurfaceKind::SpiritSpring, None);
        }
        "dragon_vein" => {
            crate::surfaces::place_surface(sim.world_mut(), spot, SurfaceKind::SpiritVein, None);
            let _ = sim.spawn_item("mid_spirit_stone", spot);
        }
        "ancient_tomb" => {
            let _ = sim.spawn_item("ancient_soul_ring", spot);
            let _ = sim.spawn_creature("moss_jiangshi", center.step(Direction::E), false);
        }
        "sealed_ruin" => {
            if let Ok(prisoner) = sim.spawn_creature("sealed_ancient_cultivator", spot, false) {
                let psid = sim.world().get::<StableId>(prisoner).map_or(1, |s| s.0);
                let hist = sim.world_state().history.figures.iter().find_map(|f| match &f.fate {
                    crate::world_history::FigureFate::SealedAncient { .. } => Some((f.name.clone(), f.dao.clone())),
                    _ => None,
                });
                let (pname, pdao) = hist.unwrap_or_else(|| ("Chain-Bound Elder".to_string(), "seal".to_string()));
                let seed = sim.seed();
                let skill_id = sim
                    .world_mut()
                    .resource_mut::<crate::skills::SkillRegistry>()
                    .insert_generated(seed ^ psid ^ 0xA9C1_0001, pname.clone(), Some(&pdao));
                sim.world_mut().entity_mut(prisoner).insert((
                    DisplayName(pname),
                    AncientPrisoner {
                        skill_id,
                        dao: pdao,
                        righteous: psid.is_multiple_of(2),
                        bargained: false,
                    },
                ));
            }
        }
        other if other.starts_with("sword_scar_canyon:") => {
            let _ = sim.spawn_item("sword_scar_stele", spot);
            crate::surfaces::place_surface(sim.world_mut(), spot, SurfaceKind::SpiritVein, None);
        }
        other if other.starts_with("thunder_crater:") => {
            crate::surfaces::place_surface(sim.world_mut(), spot, SurfaceKind::SpiritSpring, None);
            let _ = sim.spawn_item("mid_spirit_stone", spot);
        }
        other if other.starts_with("non_human_enclave:") => {
            crate::non_human_world::populate_non_human_enclave_site(
                sim,
                other.trim_start_matches("non_human_enclave:"),
                spot,
            );
        }
        other if other.starts_with("causal_ruin:") => {
            if let Ok(rid) = other.trim_start_matches("causal_ruin:").parse::<u16>()
                && let Some(rec) = sim.world_state().history.fallen_sects.get(rid as usize).cloned()
            {
                let corpse_id = sim.next_stable_id();
                sim.world_mut().spawn((
                    corpse_id,
                    spot,
                    DisplayName(format!("Patriarch {}'s Remains ({})", rec.patriarch_name, rec.sect_name)),
                    Appearance { glyph: '%', palette_index: 28, sprite: Some("corpse".into()) },
                    Corpse { decay_ticks: 0, harvested: 0 },
                ));
                let manual_spot = sim.nearest_free_cell_except(spot, &[]).unwrap_or(spot);
                let art_num = {
                    let mut reg = sim.world_mut().resource_mut::<crate::dao_creation::CustomArtsRegistry>();
                    let n = reg.next_id.max(1);
                    reg.next_id = n + 1;
                    n
                };
                let art_id = format!("custom_art_{art_num}");
                let tdef = crate::dao_creation::CustomTechniqueDef {
                    id: art_id.clone(),
                    name: rec.lost_manual_name.clone(),
                    description: format!("Lost secret scripture recovered from Ruins of {}.", rec.sect_name),
                    effect: crate::content::TechniqueEffect::Bolt,
                    qi_cost: 5,
                    damage: Some(crate::content::IntRange { min: 10, max: 16 }),
                    heal: 0,
                    range: 5,
                    accuracy_bonus: 12,
                    min_realm: None,
                    element: None,
                    dao: Some(rec.dao.clone()),
                    meridian: Some("ren_vessel".to_string()),
                    grade: "earth".to_string(),
                    perfection: 85,
                    flaws: Vec::new(),
                    creator_name: rec.patriarch_name.clone(),
                    revisions: 1,
                    delivery: crate::dao_creation::ArtDelivery::PiercingLine,
                    payloads: vec![crate::dao_creation::ArtPayload::ArmorWeiyaPierce],
                    vows: Vec::new(),
                    power_scale: 110,
                    vfx_motif: crate::dao_creation::ArtVfxMotif::SwordCrescent,
                    vfx_color: 30,
                    callout: String::new(),
                    budget_used: 0,
                    budget_cap: 0,
                    practice_uses: 0,
                    evolution_milestone: String::new(),
                    secondary_dao: None,
                    fused_from: Vec::new(),
                    fame_kills: 0,
                };
                sim.world_mut().resource_mut::<crate::dao_creation::CustomArtsRegistry>().techniques.insert(art_id.clone(), tdef);
                if let Ok(slip) = sim.spawn_item("inscribed_jade_slip", manual_spot) {
                    if let Some(mut inst) = sim.world_mut().get_mut::<ItemInstance>(slip) {
                        inst.inscribed_art = Some(art_id);
                    }
                    if let Some(mut dn) = sim.world_mut().get_mut::<DisplayName>(slip) {
                        dn.0 = format!("Lost Manual ({})", rec.lost_manual_name);
                    }
                }
                let relic_spot = sim.nearest_free_cell_except(spot, &[]).unwrap_or(spot);
                if let Ok(relic) = sim.spawn_item("spirit_iron_jian", relic_spot) {
                    let era = sim.world_state().history.active_era_name().to_string();
                    if let Some(mut inst) = sim.world_mut().get_mut::<ItemInstance>(relic) {
                        inst.grade = "earth".to_string();
                        inst.refinement = 3;
                        inst.history = Some(crate::world_history::ItemHistory {
                            artifact_title: Some(rec.relic_name.clone()),
                            creator: rec.patriarch_name.clone(),
                            forged_year: rec.fall_year.saturating_sub(15),
                            era_name: era,
                            past_owners: vec![rec.patriarch_name.clone()],
                            notable_kills: vec![format!("Defended {} against {}", rec.sect_name, rec.destroyer_faction)],
                            provenance_events: vec![format!("Yr {}: entombed alongside Patriarch {}", rec.fall_year, rec.patriarch_name)],
                        });
                    }
                    if let Some(mut dn) = sim.world_mut().get_mut::<DisplayName>(relic) {
                        dn.0 = rec.relic_name;
                    }
                }
                // Phase 19: Era-stratified ruin props matching the fallen sect's Dao!
                let dao_l = rec.dao.to_ascii_lowercase();
                let sname_l = rec.sect_name.to_ascii_lowercase();
                if dao_l.contains("sword") || sname_l.contains("sword") {
                    crate::surfaces::place_surface(sim.world_mut(), spot, SurfaceKind::SpiritVein, None);
                    let _ = sim.spawn_item("sword_scar_stele", center.step(Direction::N));
                } else if dao_l.contains("alchem") || sname_l.contains("pill") || sname_l.contains("herb") {
                    let _ = crate::furniture::spawn_furniture(sim.world_mut(), "alchemy_tripod", None, center.step(Direction::E), None, false, None);
                    let _ = sim.spawn_item("wild_spirit_moss", center.step(Direction::W));
                } else if dao_l.contains("blood") || dao_l.contains("demon") || sname_l.contains("blood") {
                    crate::surfaces::place_surface(sim.world_mut(), center.step(Direction::S), SurfaceKind::BloodPuddle, None);
                    crate::surfaces::place_surface(sim.world_mut(), center.step(Direction::W), SurfaceKind::BloodPuddle, None);
                    let _ = sim.spawn_item("beast_core", center.step(Direction::N));
                } else {
                    crate::surfaces::place_surface(sim.world_mut(), center.step(Direction::E), SurfaceKind::SteamFog, Some(16));
                }
            }
        }
        "imm_ascension_pool" => {
            crate::surfaces::place_surface(sim.world_mut(), spot, SurfaceKind::SpiritSpring, None);
            let _ = sim.spawn_item("high_spirit_stone", spot);
            let _ = sim.spawn_creature("imm_fresh_ascendant", center.step(Direction::E), true);
            let _ = sim.spawn_creature("imm_cloud_crane", center.step(Direction::N), true);
        }
        "imm_jade_mine" => {
            crate::surfaces::place_surface(sim.world_mut(), spot, SurfaceKind::SpiritVein, None);
            let _ = sim.spawn_item("immortal_spirit_jade", spot);
            let _ = sim.spawn_item("heavenfall_star_iron", center.step(Direction::W));
            let _ = sim.spawn_creature("imm_star_golem", center.step(Direction::E), true);
        }
        "imm_medicine_garden" => {
            crate::surfaces::place_surface(sim.world_mut(), spot, SurfaceKind::SpiritSpring, None);
            let _ = sim.spawn_item("golden_mutant_spirit_herb", spot);
            let _ = sim.spawn_item("frost_lotus", center.step(Direction::S));
            let _ = sim.spawn_creature("imm_crane_alchemist", center.step(Direction::E), true);
        }
        "imm_fallen_grotto" => {
            let _ = sim.spawn_item("heaven_opening_pill", spot);
            let _ = sim.spawn_item("immortal_spirit_jade", center.step(Direction::N));
            let _ = sim.spawn_creature("imm_void_stalker", center.step(Direction::E), true);
            let _ = sim.spawn_creature("imm_loose_hermit", center.step(Direction::W), true);
        }
        "imm_planar_bazaar" => {
            let _ = sim.spawn_item("immortal_spirit_jade", spot);
            let _ = sim.spawn_creature("imm_celestial_auctioneer", center.step(Direction::E), true);
            let _ = sim.spawn_creature("imm_fox_courtesan", center.step(Direction::W), true);
        }
        "imm_astral_rift" => {
            crate::surfaces::place_surface(sim.world_mut(), spot, SurfaceKind::Fire, None);
            let _ = sim.spawn_item("earth_fire_essence", spot);
            let _ = sim.spawn_creature("imm_astral_sentinel", center.step(Direction::E), true);
            let _ = sim.spawn_creature("imm_eclipse_wraith", center.step(Direction::N), true);
        }
        _ => {}
    }
}

/// Extract the player + companion entity list and snapshot all non-travellers when leaving a local chunk.
pub(crate) fn freeze_current_chunk(sim: &mut Simulation, park_companions: bool) -> Result<(Entity, Vec<Entity>), String> {
    crate::nemesis::withdraw_all(sim.world_mut());
    let world = sim.world_mut();
    let player = world
        .query_filtered::<(Entity, &StableId), With<DirectPlayerControl>>()
        .iter(world)
        .min_by_key(|(_, id)| **id)
        .map(|(e, _)| e)
        .ok_or("No traveller under your control.")?;
    let leader_id = world.get::<StableId>(player).map(|id| id.0);
    let companions: Vec<Entity> = world
        .query_filtered::<(Entity, &Companion), Without<Dead>>()
        .iter(world)
        .filter(|(_, c)| Some(c.leader) == leader_id)
        .map(|(e, _)| e)
        .collect();

    let mut travellers = BTreeSet::from([player]);
    if !park_companions {
        for &c in &companions {
            travellers.insert(c);
        }
    }
    let inspect_list: Vec<Entity> = if park_companions { vec![player] } else { travellers.iter().copied().collect() };
    for member in inspect_list {
        if let Some(inv) = world.get::<Inventory>(member) {
            travellers.extend(inv.items.iter().copied());
        }
        if let Some(body) = world.get::<Body>(member) {
            travellers.extend(body.equipped());
        }
    }

    // Also include companions' equipment/inventory inside parked EntitySaves!
    let mut companion_saves: Vec<EntitySave> = Vec::new();
    if park_companions && !companions.is_empty() {
        let mut comp_entities = Vec::new();
        for &c in &companions {
            comp_entities.push(c);
            if let Some(inv) = world.get::<Inventory>(c) {
                for &it in &inv.items {
                    comp_entities.push(it);
                }
            }
            if let Some(body) = world.get::<Body>(c) {
                comp_entities.extend(body.equipped());
            }
        }
        let mut seen = BTreeSet::new();
        let mut ordered = Vec::new();
        for e in comp_entities {
            if seen.insert(e)
                && let Some(id) = world.get::<StableId>(e)
            {
                ordered.push((id.0, e));
            }
        }
        ordered.sort();
        companion_saves = ordered.iter().map(|(id, e)| save_entity(world, *id, *e)).collect();
        for (_, e) in &ordered {
            travellers.insert(*e); // exclude from local floor snapshot
            world.despawn(*e);
        }
    }

    let mut staying: Vec<(u64, Entity)> = world
        .query::<(Entity, &StableId)>()
        .iter(world)
        .filter(|(e, _)| !travellers.contains(e) && world.get::<OverworldRovingRef>(*e).is_none())
        .map(|(e, id)| (id.0, e))
        .collect();
    staying.sort();
    let active_entities: Vec<EntitySave> = staying.iter().map(|(id, e)| save_entity(world, *id, *e)).collect();
    for (_, e) in &staying {
        world.despawn(*e);
    }

    let old_map = world.resource::<TileMap>().clone();
    let active_explored = tileset_rows(&world.resource::<PlayerVision>().explored, &old_map);
    let active_surfaces = std::mem::take(&mut *world.resource_mut::<SurfaceMap>());
    let old_dungeon = world.resource::<Dungeon>().clone();
    let snap = SiteSnapshot {
        biome: world.resource::<ActiveBiome>().0.clone(),
        zone_name: world.resource::<ZoneName>().0.clone(),
        dungeon: old_dungeon,
        active_map: old_map.to_ascii(),
        active_explored,
        active_entities,
        active_surfaces,
    };

    let mut ws = world.resource_mut::<WorldState>();
    if park_companions {
        ws.overworld_party.extend(companion_saves);
    }
    if ws.active_skirmish.take().is_none() {
        if let Some((wx, wy)) = ws.overworld_pos {
            ws.upsert_wilderness_snapshot(wx, wy, snap);
        } else {
            let cur_site = ws.current_site;
            ws.save_site_cell_snapshot(cur_site, snap);
        }
    }

    Ok((player, companions))
}

/// Restore parked Overworld companions cleanly near `landing`.
pub(crate) fn restore_parked_companions(sim: &mut Simulation, player: Entity, landing: GridPos) -> Vec<Entity> {
    let parked = std::mem::take(&mut sim.world_mut().resource_mut::<WorldState>().overworld_party);
    if parked.is_empty() {
        return Vec::new();
    }
    let spawned = spawn_entities(sim.world_mut(), &parked);
    let mut restored = Vec::new();
    let mut unplaced = vec![player];
    for e in spawned.into_values() {
        if sim.world().get::<Companion>(e).is_some() {
            let spot = sim.nearest_free_cell_except(landing, &unplaced).unwrap_or(landing);
            unplaced.push(e);
            if let Ok(mut ent) = sim.world_mut().get_entity_mut(e) {
                ent.insert((spot, AutoTravel(None), Intent(None)));
            }
            restored.push(e);
        }
    }
    restored
}

/// Advance 80x50 Overworld traversal on every player move/wait: terrain time, site discovery,
/// roving parties, and sudden tactical skirmishes.
pub fn on_overworld_player_turn(sim: &mut Simulation, prev_pos: GridPos, spent: bool) {
    let Some(player) = sim.player() else { return };
    let Some(now_pos) = sim.world().get::<GridPos>(player).copied() else { return };
    let moved = now_pos != prev_pos;
    if !moved && !spent {
        return;
    }

    // 1. Update Overworld coordinates & spend flight Qi / terrain travel time.
    let (flight_on, terrain, sight_bonus) = {
        let mut ws = sim.world_mut().resource_mut::<WorldState>();
        ws.overworld_pos = Some((now_pos.x, now_pos.y));
        let t = ws.grid.get(now_pos.x, now_pos.y);
        let f = ws.sword_flight;
        if moved && f {
            ws.flight_step_parity = ws.flight_step_parity.wrapping_add(1);
        }
        let soul = sim.world().get::<ThreePaths>(player).map_or(0, |p| p.soul_stage as i32);
        let astral_uplift = sim
            .world()
            .get_resource::<crate::immortal::ImmortalState>()
            .is_some_and(|im| im.current_world == "jade_cloud_heaven");
        let bonus = soul + i32::from(f && astral_uplift);
        (f, t, bonus)
    };

    if moved {
        let astral_uplift = flight_on
            && sim
                .world()
                .get_resource::<crate::immortal::ImmortalState>()
                .is_some_and(|im| im.current_world == "jade_cloud_heaven");
        let mut extra_ticks = if flight_on {
            if astral_uplift { 51 } else { 60 }
        } else {
            terrain.move_ticks()
        };
        if sim.player_has_mount() && !flight_on {
            extra_ticks = (extra_ticks * 55 / 100).max(40);
        }
        extra_ticks = extra_ticks.saturating_sub(1);
        sim.world_mut().resource_mut::<GameTime>().ticks += extra_ticks;
        tick_world_sim(sim.world_mut());

        let drain_mod = if astral_uplift { 3 } else { 2 };
        if flight_on && sim.world().resource::<WorldState>().flight_step_parity.is_multiple_of(drain_mod) {
            let drained = if let Some(mut qi) = sim.world_mut().get_mut::<Qi>(player) {
                qi.current = (qi.current - 1).max(0);
                qi.current == 0
            } else {
                true
            };
            let has_skiff = sim.player_has_skiff();
            if drained && terrain.walkable_with(false, has_skiff) {
                sim.world_mut().resource_mut::<WorldState>().sword_flight = false;
                let (sites, grid) = {
                    let ws = sim.world().resource::<WorldState>();
                    (ws.sites.clone(), ws.grid.clone())
                };
                *sim.world_mut().resource_mut::<TileMap>() = grid.to_tile_map_passable(&sites, false, has_skiff);
                push_log(sim.world_mut(), "Your dantian runs dry; your flying sword drops cleanly to the road.");
            }
        }
        // Subtle climate hazard whisper on remote macro-provinces.
        let ticks = sim.time().ticks;
        if ticks.is_multiple_of(1200) && !sim.world_state().grid.is_empty() {
            let prov = sim.world_state().grid.province_at(now_pos.x, now_pos.y);
            if prov != crate::worldgen::ClimateProvince::CentralJadePlains {
                push_log(
                    sim.world_mut(),
                    format!("[{}] {}", prov.name(), prov.weather_hazard_note()),
                );
            }
        }
        // Phase 19: Highway Bridge Customs Checkpoints when crossing provincial borders.
        if !sim.world_state().grid.is_empty() {
            let prev_prov = sim.world_state().grid.province_at(prev_pos.x, prev_pos.y);
            let now_prov = sim.world_state().grid.province_at(now_pos.x, now_pos.y);
            if prev_prov != now_prov {
                let karma = sim.world().get::<Cultivation>(player).map_or(0, |c| c.karma);
                let decree = sim.world_depth().active_decree;
                let karma_flag = karma <= -25 || (decree == crate::world_depth::ImperialDecree::DemonicPurge && karma < 0);
                let bounty_flag = sim.world().get_resource::<crate::crime_justice::CrimeJusticeState>().is_some_and(|cj| cj.ledgers.values().any(|l| l.unmasked_heat_copper > 0));
                if (karma_flag || bounty_flag) && sim.world_depth().pending_checkpoint.is_none() {
                    let pname = now_prov.name().to_string();
                    let reason = if karma_flag && bounty_flag {
                        "Demonic karma & active town bounty"
                    } else if karma_flag {
                        "Demonic karma check under Imperial edict"
                    } else {
                        "Active town bounty warrant"
                    };
                    sim.world_mut().resource_mut::<crate::world_depth::WorldDepthState>().pending_checkpoint =
                        Some(crate::world_depth::PendingCheckpoint {
                            province: pname.clone(),
                            reason: reason.to_string(),
                            bribe_copper: 40,
                            fine_copper: 75,
                            karma_flagged: karma_flag,
                            bounty_flagged: bounty_flag,
                            contraband_flagged: false,
                        });
                    let _ = crate::wacky_mini::queue_checkpoint_world_event(sim.world_mut());
                    push_log(sim.world_mut(), format!("[Border Checkpoint] Imperial guards halt you entering {pname}: {reason}."));
                }
            }
        }
        // Phase 25 (Part VII): Organic roadside encounters (Haunted Inns, Old Beggars, Tabloid hawkers).
        let _ = crate::wacky_mini::maybe_trigger_organic_world_event(
            sim.world_mut(),
            crate::wacky_mini::OrganicEventContext::RoadTravel,
        );
        // Prompt clearly when stepping onto a discovered landmark or multi-tile district.
        if let Some(s) = sim.world_state().site_at(now_pos.x, now_pos.y).filter(|s| s.discovered).cloned()
            && !s.occupies(prev_pos.x, prev_pos.y)
        {
            push_log(
                sim.world_mut(),
                format!("You arrive at {} ({}), press > (or click yourself -> Enter) to step inside!", s.name, s.kind.label()),
            );
        }
    }

    // 2. Discover hidden sites within sight / Divine Sense radius & pause AutoTravel!
    let disc_rad = 2 + sight_bonus;
    let newly_found: Vec<(usize, String, i32, i32)> = {
        let mut ws = sim.world_mut().resource_mut::<WorldState>();
        let mut found = Vec::new();
        for (i, s) in ws.sites.iter_mut().enumerate() {
            if !s.discovered && (s.x - now_pos.x).abs().max((s.y - now_pos.y).abs()) <= disc_rad {
                s.discovered = true;
                found.push((i, format!("{} ({})", s.name, s.kind.label()), s.x, s.y));
            }
        }
        found
    };
    if !newly_found.is_empty() {
        for &(_, ref label_s, sx, sy) in &newly_found {
            sim.world_mut().resource_mut::<TileMap>().set(GridPos::new(sx, sy), Tile::StairsDown);
            push_log(
                sim.world_mut(),
                format!("Your senses uncover a hidden landmark: {label_s} at [{sx},{sy}]!"),
            );
        }
        if let Some(mut travel) = sim.world_mut().get_mut::<AutoTravel>(player) {
            travel.0 = None;
        }
    }

    // 3. Persist Overworld fog-of-war incrementally (dirty rows around player, zero 109k-cell clone!).
    {
        let (w, h) = {
            let m = sim.tile_map();
            (m.width(), m.height())
        };
        let needs_init = sim.world_state().overworld_explored.len() != h as usize;
        if needs_init {
            let map = sim.tile_map().clone();
            let rows = tileset_rows(&sim.player_vision().explored, &map);
            sim.world_mut().resource_mut::<WorldState>().overworld_explored = rows;
        } else if w > 0 && h > 0 {
            let y0 = (now_pos.y - 12).max(0);
            let y1 = (now_pos.y + 12).min(h - 1);
            let x0 = (now_pos.x - 12).max(0);
            let x1 = (now_pos.x + 12).min(w - 1);
            sim.world_mut().resource_scope(|world, mut ws: Mut<WorldState>| {
                let vis = world.resource::<PlayerVision>();
                for y in y0..=y1 {
                    if let Some(row) = ws.overworld_explored.get_mut(y as usize) {
                        let mut bytes = std::mem::take(row).into_bytes();
                        if bytes.len() == w as usize {
                            for x in x0..=x1 {
                                if vis.explored.contains(GridPos::new(x, y)) {
                                    bytes[x as usize] = b'1';
                                }
                            }
                        }
                        *row = String::from_utf8(bytes).unwrap_or_default();
                    }
                }
            });
        }
    }

    // 4. Advance roving parties (road-preferring, reputation-reactive) & roll road/reputation ambushes!
    let player_fac = sim
        .world()
        .get::<Faction>(player)
        .map_or_else(|| "jianghu".to_string(), |f| f.0.clone());
    let cur_ticks = sim.time().ticks;
    let karma = sim.world().get::<Cultivation>(player).map_or(0, |c| c.karma);
    let mask_active = sim
        .world()
        .get_resource::<crate::tianji_scrolls::TianjiState>()
        .is_some_and(|t| t.mask_active);
    let realm_order = sim
        .world()
        .get::<Cultivation>(player)
        .and_then(|c| sim.content().realms.get(&c.realm))
        .map_or(0, |r| r.order);
    let unleashed_high_realm = realm_order >= 4
        && sim
            .world()
            .get::<AuraStance>(player)
            .is_some_and(|a| *a == AuraStance::Unleashed);
    let rep_map = sim
        .world()
        .get_resource::<crate::social::Reputation>()
        .map(|r| r.0.clone())
        .unwrap_or_default();
    let rep_of = |fac: &str| -> i32 { rep_map.get(fac).copied().unwrap_or(0) };

    let mut trigger_skirmish: Option<(RovingParty, String)> = None;
    {
        let mut ws = sim.world_mut().resource_mut::<WorldState>();
        let WorldState {
            ref grid,
            ref sites,
            ref factions,
            ref mut roving_parties,
            ref mut rng,
            ref mut ambush_cooldown_steps,
            ..
        } = *ws;
        let war_facs: BTreeSet<&str> = factions
            .values()
            .filter(|f| f.wars.contains(&player_fac))
            .map(|f| f.id.as_str())
            .collect();
        let (gw, gh) = (grid.width().max(4), grid.height().max(4));
        let on_road = terrain == OverworldTerrain::Road;
        let mut rng_state = SimRng::from_state(*rng);

        for party in roving_parties.iter_mut() {
            let on_cd = cur_ticks < party.cooldown_until_tick;
            let party_rep = rep_of(&party.faction);
            let fac_goal = factions
                .get(&party.faction)
                .map_or(crate::content::FactionGoal::RighteousOrder, |f| f.goal);
            let hostile_reason: Option<&'static str> = if on_cd {
                None
            } else {
                match party.kind {
                    RovingKind::NemesisHunter(_) => Some("A sworn nemesis hunter closes in for blood!"),
                    RovingKind::BanditRaiders => {
                        if party_rep >= 25 || unleashed_high_realm {
                            None
                        } else {
                            Some("Highway raiders leap from ambush across your path!")
                        }
                    }
                    RovingKind::SectPatrol => {
                        if war_facs.contains(party.faction.as_str()) {
                            Some("A warring sect patrol intercepts you on sight!")
                        } else if !mask_active && party_rep <= -25 {
                            Some("A hostile patrol recognizes your ill reputation and strikes!")
                        } else if !mask_active
                            && fac_goal == crate::content::FactionGoal::RighteousOrder
                            && (karma <= -35 || rep_of("jianghu") <= -30 || rep_of("mortal_imperial_court") <= -30)
                        {
                            Some("Righteous enforcers spot your demonic aura and move to apprehend you!")
                        } else {
                            None
                        }
                    }
                    RovingKind::Caravan => {
                        if !mask_active && party_rep <= -35 {
                            Some("Armed caravan guards draw blades on a notorious highway thief!")
                        } else {
                            None
                        }
                    }
                }
            };

            let chase_rad = if on_road { 6 } else { 4 };
            let (gx, gy) = if hostile_reason.is_some()
                && (party.x - now_pos.x).abs().max((party.y - now_pos.y).abs()) <= chase_rad
            {
                (now_pos.x, now_pos.y)
            } else {
                if (party.x, party.y) == party.goal && !sites.is_empty() {
                    let pick = rng_state.below(sites.len().min(12) as u32) as usize;
                    party.goal = (sites[pick].x, sites[pick].y);
                }
                party.goal
            };

            // Pick best passable step toward (gx, gy), preferring Road tiles when traveling.
            let cur_dist = (gx - party.x).abs() + (gy - party.y).abs();
            let mut best = (party.x, party.y);
            let mut best_score = i32::MAX;
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let (nx, ny) = ((party.x + dx).clamp(1, gw - 2), (party.y + dy).clamp(1, gh - 2));
                    if !grid.get(nx, ny).walkable_on_foot() {
                        continue;
                    }
                    let nd = (gx - nx).abs() + (gy - ny).abs();
                    if nd > cur_dist {
                        continue;
                    }
                    let road_bonus = if grid.get(nx, ny) == OverworldTerrain::Road { 0 } else { 1 };
                    let score = nd * 2 + road_bonus;
                    if score < best_score {
                        best_score = score;
                        best = (nx, ny);
                    }
                }
            }
            party.x = best.0;
            party.y = best.1;

            if let Some(reason) = hostile_reason
                && trigger_skirmish.is_none()
                && (party.x - now_pos.x).abs().max((party.y - now_pos.y).abs()) <= 1
            {
                let snap_party = party.clone();
                // Push party to furthest site anchor + set cooldown so winning never re-triggers a loop.
                party.cooldown_until_tick = cur_ticks + TICKS_PER_DAY * 2;
                if let Some(far) = sites
                    .iter()
                    .max_by_key(|s| (s.x - now_pos.x).abs() + (s.y - now_pos.y).abs())
                {
                    party.x = far.x;
                    party.y = far.y;
                    party.goal = (far.x, far.y);
                }
                *ambush_cooldown_steps = 18;
                trigger_skirmish = Some((snap_party, reason.to_string()));
            }
        }

        // Dynamic Reputation- & Road-Scaled Highway Ambush Roll (isolated on ws.rng!).
        if moved && !flight_on && trigger_skirmish.is_none() {
            if *ambush_cooldown_steps > 0 {
                *ambush_cooldown_steps -= 1;
            } else {
                let in_town = sites
                    .iter()
                    .any(|s| s.discovered && s.occupies(now_pos.x, now_pos.y));
                if !in_town {
                    let (min_town_dist, local_fac) = sites
                        .iter()
                        .filter(|s| {
                            !matches!(
                                s.kind,
                                crate::world_sim::SiteKind::BanditFortress | crate::world_sim::SiteKind::SecretRealm
                            )
                        })
                        .map(|s| ((s.x - now_pos.x).abs() + (s.y - now_pos.y).abs(), s.faction.as_str()))
                        .min_by_key(|(d, _)| *d)
                        .unwrap_or((99, "jianghu"));
                    let local_rep = if mask_active { 0 } else { rep_of(local_fac) };
                    let (worst_fac, worst_rep) = if mask_active {
                        ("jianghu", 0)
                    } else {
                        rep_map
                            .iter()
                            .min_by_key(|(_, v)| **v)
                            .map_or(("jianghu", 0), |(k, v)| (k.as_str(), *v))
                    };
                    let best_rep = if mask_active {
                        0
                    } else {
                        rep_map.values().copied().max().unwrap_or(0)
                    };
                    let eff_karma = if mask_active { 0 } else { karma };

                    let ambush_spec: Option<(u32, String, String, String)> =
                        if local_rep <= -20 || worst_rep <= -25 || eff_karma <= -30 {
                            let sev = ((-local_rep).max(-worst_rep).max(-eff_karma)).clamp(20, 100) as u32;
                            let chance_bp = if on_road {
                                28 + (sev - 20) * 110 / 80
                            } else {
                                10 + (sev - 20) * 35 / 80
                            };
                            let hunter_fac = if local_rep <= -20 {
                                local_fac
                            } else if worst_rep <= -25 {
                                worst_fac
                            } else {
                                "jianghu"
                            };
                            let label = if on_road {
                                "Bounty-Hunter Roadblock"
                            } else {
                                "Tracked Pursuit Squad"
                            };
                            let msg = if on_road {
                                "Your notoriety echoes along the highway, bounty enforcers spring an ambush!"
                            } else {
                                "Pursuers track your scent off the beaten trail and attack!"
                            };
                            Some((chance_bp, hunter_fac.to_string(), label.to_string(), msg.to_string()))
                        } else if (best_rep >= 35 || eff_karma >= 40)
                            && min_town_dist > 3
                            && !unleashed_high_realm
                        {
                            let fame = best_rep.max(eff_karma).clamp(35, 100) as u32;
                            let chance_bp = if on_road {
                                24 + (fame - 35) * 46 / 65
                            } else {
                                12
                            };
                            let label = if on_road {
                                "Highway Brigand Ambush"
                            } else {
                                "Jealous Jianghu Challengers"
                            };
                            let msg = if on_road {
                                "Your fame travels faster than your boots, brigands lie in wait along the road!"
                            } else {
                                "Rivals seek to claim your renown in a sudden wilds ambush!"
                            };
                            Some((chance_bp, "black_wind_bandits".to_string(), label.to_string(), msg.to_string()))
                        } else if min_town_dist > 4 && !unleashed_high_realm {
                            let chance_bp = match terrain {
                                OverworldTerrain::Road => 10,
                                OverworldTerrain::Hills
                                | OverworldTerrain::BambooForest
                                | OverworldTerrain::SpiritMarsh => 14,
                                _ => 7,
                            };
                            let msg = if on_road {
                                "Outlaws step out from the roadside brush!"
                            } else {
                                "A lurking danger ambushes you in the wilds!"
                            };
                            Some((chance_bp, "black_wind_bandits".to_string(), "Roadside Outlaws".to_string(), msg.to_string()))
                        } else {
                            None
                        };

                    if let Some((chance_bp, fac, pname, reason)) = ambush_spec
                        && rng_state.below(1000) < chance_bp
                    {
                        *ambush_cooldown_steps = 18;
                        trigger_skirmish = Some((
                            RovingParty {
                                id: 9000 + (cur_ticks % 997),
                                kind: RovingKind::BanditRaiders,
                                name: pname,
                                faction: fac,
                                x: now_pos.x,
                                y: now_pos.y,
                                goal: (now_pos.x, now_pos.y),
                                cooldown_until_tick: cur_ticks + TICKS_PER_DAY * 2,
                            },
                            reason,
                        ));
                    }
                }
            }
        }
        *rng = rng_state.state();
    }
    sync_roving_markers(sim);

    if let Some((party, reason)) = trigger_skirmish {
        if let Some(mut travel) = sim.world_mut().get_mut::<AutoTravel>(player) {
            travel.0 = None;
        }
        let _ = drop_into_skirmish_with_reason(sim, &party, Some(&reason));
        return;
    }

    if crate::biaoju_caravan::maybe_trigger_biaoju_ambush(sim, (now_pos.x, now_pos.y))
        && let Some(mut travel) = sim.world_mut().get_mut::<AutoTravel>(player)
    {
        travel.0 = None;
    }
    sim.refresh_sensed_atlas_intel();
}

pub fn drop_into_skirmish(sim: &mut Simulation, party: &RovingParty) -> Result<(), String> {
    drop_into_skirmish_with_reason(sim, party, None)
}

pub fn drop_into_skirmish_with_reason(
    sim: &mut Simulation,
    party: &RovingParty,
    reason: Option<&str>,
) -> Result<(), String> {
    if sim.in_overworld_map() {
        let _ = freeze_current_chunk(sim, false);
    }
    let player = sim.player().ok_or("No active protagonist.")?;
    let (ox, oy) = sim.world_state().player_overworld_pos();
    let cur_world = sim.immortal_state().current_world.clone();
    let (terrain, prov, neighbors, faction) = {
        let mut ws = sim.world_mut().resource_mut::<WorldState>();
        ws.in_overworld_map = false;
        ws.active_skirmish = Some((ox, oy));
        ws.overworld_pos = Some((ox, oy));
        let prov = ws.grid.province_at(ox, oy);
        let is_road = |nx: i32, ny: i32| ws.grid.get(nx, ny) == OverworldTerrain::Road;
        let is_riv = |nx: i32, ny: i32| matches!(ws.grid.get(nx, ny), OverworldTerrain::River | OverworldTerrain::DeepWater);
        let neighbors = crate::mapgen::WildernessNeighbors {
            road_n: is_road(ox, oy - 1),
            road_s: is_road(ox, oy + 1),
            road_e: is_road(ox + 1, oy),
            road_w: is_road(ox - 1, oy),
            river_n: is_riv(ox, oy - 1),
            river_s: is_riv(ox, oy + 1),
            river_e: is_riv(ox + 1, oy),
            river_w: is_riv(ox - 1, oy),
        };
        (ws.grid.get(ox, oy), prov, neighbors, party.faction.clone())
    };
    despawn_roving_markers(sim.world_mut());

    let biome_id = terrain.local_biome_for_world(&cur_world);
    let reg = sim.content().clone();
    let mut biome = reg.biomes.get(biome_id).cloned().ok_or("Biome missing.")?;
    biome.floors = 1;
    biome.guardian = None;
    let mut wild_params = biome.map;
    wild_params.width = wild_params.width.max(104);
    wild_params.height = wild_params.height.max(68);
    let mut layout = crate::mapgen::wilderness_for_terrain(
        &wild_params,
        terrain,
        prov,
        neighbors,
        &mut SimRng::derive(sim.seed() ^ party.id ^ 0x51C1_7777, streams::MAPGEN + 50),
    );
    let landing = GridPos::new(layout.map.width() / 2, layout.map.height() / 2);
    // Road ambushes feature a visible 3-tile-wide PavedRoad highway running through the skirmish.
    if terrain == OverworldTerrain::Road {
        let mw = layout.map.width();
        let mh = layout.map.height();
        for y in (landing.y - 1).max(1)..=(landing.y + 1).min(mh - 2) {
            for x in 1..(mw - 1) {
                let p = GridPos::new(x, y);
                let cur = layout.map.get(p);
                let road_tile = if cur.is_water() || cur == Tile::LotusPond {
                    Tile::Bridge
                } else {
                    Tile::PavedRoad
                };
                layout.map.set(p, road_tile);
            }
        }
    }
    {
        let w = sim.world_mut();
        w.insert_resource(ActiveBiome(biome.id.clone()));
        w.insert_resource(ZoneName(format!("Skirmish: {}", terrain.label())));
        w.insert_resource(Dungeon {
            floor: 0,
            total: 1,
            cleared: false,
            stored: Vec::new(),
            biomes: vec![biome.id.clone()],
            zone_names: vec![format!("Skirmish: {}", terrain.label())],
            seed_offset: party.id,
            cleared_at_tick: None,
            last_surface_tick: None,
            refresh_cycle: 0,
            realm_profile: None,
        });
        w.insert_resource(layout.map.clone());
    }
    sim.world_mut().entity_mut(player).insert((landing, AutoTravel(None), Intent(None)));
    let _ = restore_parked_companions(sim, player, landing);
    {
        let w = sim.world_mut();
        w.insert_resource(PlayerVision::default());
        w.insert_resource(SurfaceMap::default());
    }
    let is_bounty_pursuit = party.name.contains("Six-Doors") && reg.creatures.contains_key("six_doors_catcher");
    let raider_kind = if is_bounty_pursuit {
        "six_doors_catcher"
    } else if (party.faction.contains("azure")
        || party.faction.contains("sect")
        || party.faction == "jianghu"
        || party.faction == "mortal_imperial_court")
        && reg.creatures.contains_key("sect_disciple")
    {
        "sect_disciple"
    } else if reg.creatures.contains_key("jackal_bandit") {
        "jackal_bandit"
    } else {
        "bandit"
    };
    for (idx, dx) in [3, -3].into_iter().enumerate() {
        let kind_id = if is_bounty_pursuit && idx == 1 && reg.creatures.contains_key("iron_badge_constable") {
            "iron_badge_constable"
        } else {
            raider_kind
        };
        let spot = sim.nearest_free_cell_except(GridPos::new(landing.x + dx, landing.y), &[]).unwrap_or(landing);
        if let Ok(e) = sim.spawn_creature(kind_id, spot, false) {
            sim.world_mut().entity_mut(e).insert((Faction(faction.clone()), HostileAi)).remove::<NeutralAi>();
        }
    }
    sim.refresh_vision();
    let msg = if let Some(r) = reason {
        format!("Ambush! {r} ({})", capitalize(&party.name))
    } else {
        format!("Ambush! {} blocks the {} trail, draw your blade!", capitalize(&party.name), terrain.label())
    };
    push_log(sim.world_mut(), msg);
    Ok(())
}

impl Simulation {
    pub fn in_overworld_map(&self) -> bool {
        self.world().resource::<WorldState>().in_overworld_map
    }

    pub fn sword_flight_active(&self) -> bool {
        self.world().resource::<WorldState>().sword_flight
    }

    pub fn toggle_sword_flight(&mut self) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let req_ord = self.content().realms.get("foundation_establishment").map_or(3, |r| r.order);
        let cur_ord = self
            .world()
            .get::<Cultivation>(player)
            .and_then(|c| self.content().realms.get(&c.realm))
            .map_or(0, |r| r.order);
        let species_flight_ready = self
            .world()
            .get::<crate::species::NonHumanState>(player)
            .is_some_and(|s| {
                (s.species == crate::species::PlayableSpecies::SwordSpirit && s.blade_integrity >= 40)
                    || (s.species == crate::species::PlayableSpecies::YinGhost
                        && s.jiangshi_rank >= crate::species::JiangshiRank::FlyingJiangshi)
            });
        if cur_ord < req_ord && !species_flight_ready {
            return Err("Sword-Flight requires Foundation Establishment or higher cultivation!".to_string());
        }
        let next = !self.world().resource::<WorldState>().sword_flight;
        if next && self.world().get::<Qi>(player).is_none_or(|q| q.current < 1) {
            return Err("Need at least 1 Qi to mount your flying sword.".to_string());
        }
        {
            let mut ws = self.world_mut().resource_mut::<WorldState>();
            ws.sword_flight = next;
        }
        if self.in_overworld_map() {
            let (sites, grid) = {
                let ws = self.world_state();
                (ws.sites.clone(), ws.grid.clone())
            };
            let has_skiff = self.player_has_skiff();
            let new_map = grid.to_tile_map_passable(&sites, next, has_skiff);
            *self.world_mut().resource_mut::<TileMap>() = new_map;
            self.refresh_vision();
        }
        self.push_replay(crate::save::ReplayCommand::ToggleSwordFlight);
        let msg = if next {
            "You leap atop your spirit sword, peaks and rivers open beneath you!".to_string()
        } else {
            "You recall your flying sword beneath your robe and walk on foot.".to_string()
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn enter_overworld(&mut self) -> Result<String, String> {
        self.enter_overworld_inner(0, 0, true)
    }

    pub(crate) fn enter_overworld_with_step(&mut self, dx: i32, dy: i32, record: bool) -> Result<String, String> {
        self.enter_overworld_inner(dx, dy, record)
    }

    fn enter_overworld_inner(&mut self, dx: i32, dy: i32, record: bool) -> Result<String, String> {
        if self.in_overworld_map() {
            return Err("You are already walking the Overworld map.".to_string());
        }
        if self
            .world()
            .get_resource::<crate::biaoju_caravan::BiaojuState>()
            .and_then(|b| b.active_escort.as_ref())
            .is_some_and(|e| e.in_skirmish)
        {
            return Err("Protect the Spirit-Ox Caravan Cart and defeat the ambushers before returning to the Overworld!".to_string());
        }
        if self.is_sect_mode() {
            return Err("Return to embodied control (F6) before stepping onto the Overworld.".to_string());
        }
        if self.in_auction_hall() {
            return Err("Step back out the Pavilion Exit Curtain (<) before leaving to the Overworld.".to_string());
        }
        if self.in_jade_palace() {
            return Err("Step out the Jade Imperial Palace Gate (<) before leaving to the Overworld.".to_string());
        }
        if self.current_floor() != 0 {
            return Err("Climb back to the surface before stepping onto the Overworld.".to_string());
        }
        if let Some(hostile) = self.player().and_then(|p| crate::cultivation::hostile_in_view(self.world_mut(), p)) {
            return Err(format!("Cannot retreat to the Overworld while {hostile} is in sight!"));
        }
        if let Some(reason) = crate::crime_justice::check_border_escape_blocked(self) {
            return Err(reason);
        }
        if self.world_state().grid.is_empty() {
            return Err("This scenario has no 80x50 Overworld grid.".to_string());
        }

        let has_skiff = self.player_has_skiff();
        let has_flying_mount = self.world().get_resource::<crate::world_depth::WorldDepthState>().is_some_and(|wd| {
            wd.active_mount_id.as_deref().is_some_and(|id| wd.mounts.iter().any(|m| m.id == id && m.flying))
        });
        let (player, _) = freeze_current_chunk(self, true)?;
        let (target_x, target_y, map, explored_rows) = {
            let mut ws = self.world_mut().resource_mut::<WorldState>();
            let (cx, cy) = ws.player_overworld_pos();
            let (ow_w, ow_h) = ws.ow_dims();
            let (cand_x, cand_y) = if dx != 0 || dy != 0 {
                let (sx, sy) = ws.step_past_current_site(dx, dy);
                (sx.clamp(1, (ow_w - 2).max(1)), sy.clamp(1, (ow_h - 2).max(1)))
            } else {
                (cx.clamp(1, (ow_w - 2).max(1)), cy.clamp(1, (ow_h - 2).max(1)))
            };
            let flight = ws.sword_flight || has_flying_mount;
            let (tx, ty) = if ws.grid.get(cand_x, cand_y).walkable_with(flight, has_skiff) {
                (cand_x, cand_y)
            } else {
                (cx, cy)
            };
            ws.overland_active = true;
            ws.in_overworld_map = true;
            ws.overworld_pos = Some((tx, ty));
            ws.active_district = None;
            let map = ws.grid.to_tile_map_passable(&ws.sites, flight, has_skiff);
            if ws.overworld_explored.is_empty() {
                ws.overworld_explored = ws.grid.initial_explored(&ws.sites);
            }
            (tx, ty, map, ws.overworld_explored.clone())
        };

        let landing = GridPos::new(target_x, target_y);
        let explored = rows_to_tileset(&explored_rows, &map);
        {
            let w = self.world_mut();
            w.insert_resource(ActiveBiome("misty_bamboo_forest".into()));
            w.insert_resource(ZoneName("Jianghu Overworld".into()));
            w.insert_resource(map);
            w.insert_resource(SurfaceMap::default());
            w.resource_mut::<PlayerVision>().explored = explored;
        }
        if let Ok(mut e) = self.world_mut().get_entity_mut(player) {
            e.insert((landing, AutoTravel(None), Intent(None)));
            e.remove::<Meditating>();
            e.remove::<crate::explore::AutoExplore>();
        }
        sync_roving_markers(self);
        crate::poi_directory::reset_floor_directory(self.world_mut());
        self.refresh_vision();
        if dx != 0 || dy != 0 {
            self.world_mut().resource_mut::<GameTime>().ticks += TICKS_PER_DAY / 2;
            tick_world_sim(self.world_mut());
        }
        if record {
            self.push_replay(crate::save::ReplayCommand::EnterOverworld);
        }
        crate::tutorial::tick_tutorial(self.world_mut());
        let (ow_w, ow_h) = self.world_state().ow_dims();
        let tname = self.world_state().grid.get(target_x, target_y).label();
        let msg = format!("You survey the {ow_w}x{ow_h} Jianghu Overworld at [{target_x},{target_y}] ({tname}).");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Zoom from the current 80x50 Overworld cell down into a discovered Landmark or local Wilderness chunk.
    pub fn enter_local_tile(&mut self) -> Result<String, String> {
        if !self.in_overworld_map() {
            return Err("Already inside a local zone.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let (ox, oy) = self.world_state().player_overworld_pos();
        // Multi-tile Imperial Capitals can only be entered through their North/South Gates
        // unless the player holds Sword-Flight, a cleared Gate Pass, or Court Rank protection.
        if let Some(cap) = self.world_state().sites.iter().find(|s| s.occupies(ox, oy))
            && cap.kind == crate::world_sim::SiteKind::ImperialCapital
            && cap.tile_span() >= 4
        {
            let is_gate_tile = ox == cap.x && (oy == cap.y + 1 || oy == cap.y - 1);
            let privileged = self.sword_flight_active()
                || self.mortal_empire().city_gate_cleared
                || self.mortal_empire().is_court_protected();
            if !is_gate_tile && !privileged {
                let msg = format!(
                    "Towering Vermilion City Ramparts bar entry at [{ox},{oy}]! Approach {} via the Vermilion South Gate [{},{}] (or hold an Imperial Gate Pass / Court Rank).",
                    cap.name, cap.x, cap.y + 1
                );
                push_log(self.world_mut(), msg.clone());
                return Err(msg);
            }
        }
        despawn_roving_markers(self.world_mut());

        // Save explored Overworld fog-of-war before leaving.
        {
            let map = self.tile_map().clone();
            let rows = tileset_rows(&self.player_vision().explored, &map);
            let mut ws = self.world_mut().resource_mut::<WorldState>();
            ws.overworld_explored = rows;
            ws.in_overworld_map = false;
        }

        let is_immortal_world = self.immortal_state().current_world != "mortal_jianghu";
        let cap_gate_bypassed = self.mortal_empire().city_gate_cleared || self.mortal_empire().is_court_protected();
        let site_idx = self.world_state().sites.iter().position(|s| s.occupies(ox, oy));
        let msg = if let Some(sidx) = site_idx {
            let (sid, sname, biome_id, realm_biome, restored, first_visit, district) = {
                let mut ws = self.world_mut().resource_mut::<WorldState>();
                ws.sites[sidx].discovered = true;
                let sid = ws.sites[sidx].id;
                let (ax, ay) = (ws.sites[sidx].x, ws.sites[sidx].y);
                let is_cap_gate_uncleared = ws.sites[sidx].kind == crate::world_sim::SiteKind::ImperialCapital
                    && ws.sites[sidx].tile_span() >= 4
                    && !cap_gate_bypassed
                    && ox == ax
                    && (oy == ay + 1 || oy == ay - 1);
                let (target_tx, target_ty, district) = if (ox == ax && oy == ay) || is_cap_gate_uncleared {
                    (ax, ay, None)
                } else {
                    let info = ws.sites[sidx]
                        .district_info(ox, oy, is_immortal_world)
                        .unwrap_or(("ow_sect_quarters", "Outer Ward"));
                    (ox, oy, Some((ox, oy, info.0, info.1)))
                };
                ws.current_site = sid;
                ws.overworld_pos = None;
                ws.active_district = district.map(|(dx, dy, _, _)| (dx, dy));
                let sname = ws.sites[sidx].name.clone();
                let biome_id = ws.sites[sidx].biome_id.clone();
                let realm_biome = ws.sites[sidx].realm_biome.clone();
                let snap = ws.take_site_cell_snapshot(sid, target_tx, target_ty);
                let first = snap.is_none();
                (sid, sname, biome_id, realm_biome, snap, first, district)
            };
            let (map, explored, entry) = match restored {
                Some(snap) => {
                    let rows: Vec<&str> = snap.active_map.iter().map(String::as_str).collect();
                    let map = TileMap::from_ascii(&rows);
                    let explored = rows_to_tileset(&snap.active_explored, &map);
                    let w = self.world_mut();
                    w.insert_resource(ActiveBiome(snap.biome));
                    w.insert_resource(ZoneName(snap.zone_name));
                    w.insert_resource(snap.dungeon);
                    w.insert_resource(map.clone());
                    w.insert_resource(snap.active_surfaces);
                    crate::poi_directory::reset_floor_directory(w);
                    spawn_entities(w, &snap.active_entities);
                    (map, explored, None)
                }
                None => {
                    let reg = self.content().clone();
                    let biome = reg.biomes.get(&biome_id).cloned().ok_or("Missing site biome.")?;
                    let site_offset = (sid as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
                    let site_seed = self.seed() ^ site_offset;
                    let prov = self.world_state().grid.province_at(ox, oy);
                    let (zone_title, total, biomes, zone_names, layout) = if let Some((ddx, ddy, dsprite, dlabel)) = district {
                        let dseed = site_seed ^ ((ddx as u64).wrapping_mul(0x517c_c1b7) ^ (ddy as u64).wrapping_mul(0x9e37_79b9));
                        let zname = if dlabel.is_empty() { sname.clone() } else { format!("{sname} - {dlabel}") };
                        let lay = crate::mapgen::district_layout_for_cell(dsprite, prov, dlabel, dseed);
                        (zname.clone(), 1u8, vec![biome_id.clone()], vec![zname], lay)
                    } else {
                        let mut biomes = vec![biome_id.clone(); if realm_biome.is_some() { 1 } else { biome.floors.max(1) as usize }];
                        let mut zone_names = vec![sname.clone(); biomes.len()];
                        if let Some(rb_id) = &realm_biome
                            && let Some(rb) = reg.biomes.get(rb_id)
                        {
                            let n = rb.floors.max(1) as usize;
                            biomes.extend(std::iter::repeat_n(rb_id.clone(), n));
                            zone_names.extend(std::iter::repeat_n(rb.name.clone(), n));
                        }
                        let total = biomes.len().min(u8::MAX as usize) as u8;
                        let site_span = self.world_state().sites.get(sidx).map_or(2, |s| s.tile_span().max(1));
                        let mut lay = crate::furniture::floor_layout_for_site(&biome, site_seed, 0, total, prov, site_span);
                        if biome.map.style == crate::content::MapStyle::RoomsAndCorridors {
                            crate::mapgen::carve_surface_edge_trails(&mut lay.map);
                        }
                        (sname.clone(), total, biomes, zone_names, lay)
                    };
                    let w = self.world_mut();
                    w.insert_resource(ActiveBiome(biome_id));
                    w.insert_resource(ZoneName(zone_title));
                    w.insert_resource(Dungeon {
                        floor: 0,
                        total,
                        cleared: false,
                        stored: Vec::new(),
                        biomes,
                        zone_names,
                        seed_offset: site_offset,
                        cleared_at_tick: None,
                        last_surface_tick: None,
                        refresh_cycle: 0,
                        realm_profile: None,
                    });
                    w.insert_resource(layout.map.clone());
                    crate::poi_directory::reset_floor_directory(w);
                    self.populate_floor(&biome, &layout, 0, total).map_err(|e| format!("{e}"))?;
                    if first_visit && district.is_none() {
                        seed_procedural_site_bonuses(self, sidx);
                        let site_fac = self.world_state().sites.get(sidx).map(|s| s.faction.clone()).unwrap_or_default();
                        let center = GridPos::new(layout.map.width() / 2, layout.map.height() / 2);
                        let spot = self.nearest_free_cell_except(center, &[]).unwrap_or(center);
                        if site_fac == "golden_bell_monastery" && self.content().creatures.contains_key("monastic_abbot") {
                            let _ = self.spawn_creature("monastic_abbot", spot, false);
                        } else if site_fac == "beggars_sect" && self.content().creatures.contains_key("vagrant_beggar_elder") {
                            let _ = self.spawn_creature("vagrant_beggar_elder", spot, false);
                        }
                    }
                    let (site_kind, site_fac) = self
                        .world_state()
                        .sites
                        .get(sidx)
                        .map_or((crate::world_sim::SiteKind::Village, String::new()), |s| (s.kind, s.faction.clone()));
                    if district.is_none()
                        && matches!(site_kind, crate::world_sim::SiteKind::Sect | crate::world_sim::SiteKind::BanditFortress)
                        && site_fac != "undead"
                    {
                        crate::sect_trials::ensure_sect_trial_courtyard(self, &site_fac, &sname);
                    } else if matches!(site_kind, crate::world_sim::SiteKind::Village | crate::world_sim::SiteKind::MarketTown) {
                        crate::sect_trials::ensure_town_sect_recruiter(self, site_kind == crate::world_sim::SiteKind::MarketTown);
                    }
                    let explored = TileSet::for_map(&layout.map);
                    let center = layout.rooms.first().map(|r| r.center());
                    (layout.map, explored, center)
                }
            };
            let gate_override = (self.world().resource::<ActiveBiome>().0 == "jade_imperial_capital"
                && !self.mortal_empire().city_gate_cleared
                && !self.mortal_empire().is_court_protected())
            .then(|| GridPos::new(map.width() / 2, map.height() - 3));
            let target = gate_override
                .or_else(|| map.find(Tile::StairsUp))
                .or(entry)
                .unwrap_or(GridPos::new(map.width() / 2, map.height() / 2));
            let landing = self.nearest_free_cell_except(target, &[player]).unwrap_or(target);
            self.world_mut().entity_mut(player).insert((landing, AutoTravel(None), Intent(None)));
            let _ = restore_parked_companions(self, player, landing);
            self.world_mut().resource_mut::<PlayerVision>().explored = explored;
            self.garrison_site_nemeses();
            crate::commerce::restock_settlement_merchants(self.world_mut());
            format!("You descend from the Overworld into {sname}.")
        } else {
            let cur_world = self.immortal_state().current_world.clone();
            let restored = self.world_mut().resource_mut::<WorldState>().take_wilderness_snapshot(ox, oy);
            let _terrain = self.world_state().grid.get(ox, oy);
            let (map, explored, zone_label) = match restored {
                Some(snap) => {
                    let rows: Vec<&str> = snap.active_map.iter().map(String::as_str).collect();
                    let map = TileMap::from_ascii(&rows);
                    let explored = rows_to_tileset(&snap.active_explored, &map);
                    let zname = snap.zone_name.clone();
                    let w = self.world_mut();
                    w.resource_mut::<WorldState>().wilderness_dirty = true;
                    w.insert_resource(ActiveBiome(snap.biome));
                    w.insert_resource(ZoneName(snap.zone_name));
                    w.insert_resource(snap.dungeon);
                    w.insert_resource(map.clone());
                    w.insert_resource(snap.active_surfaces);
                    crate::poi_directory::reset_floor_directory(w);
                    spawn_entities(w, &snap.active_entities);
                    (map, explored, zname)
                }
                None => {
                    self.world_mut().resource_mut::<WorldState>().wilderness_dirty = false;
                    let (map, explored) = spawn_wilderness_chunk(self, &cur_world, ox, oy)?;
                    let zname = self.zone_name().to_string();
                    (map, explored, zname)
                }
            };
            let target = GridPos::new(map.width() / 2, map.height() / 2);
            let landing = self.nearest_free_cell_except(target, &[player]).unwrap_or(target);
            self.world_mut().entity_mut(player).insert((landing, AutoTravel(None), Intent(None)));
            let _ = restore_parked_companions(self, player, landing);
            self.world_mut().resource_mut::<PlayerVision>().explored = explored;
            format!("You step down into {zone_label}.")
        };

        let _ = crate::duels::maybe_trigger_sore_loser_ambush(self);
        crate::quests::on_explore_quest_progress(self.world_mut());
        self.refresh_vision();
        self.push_replay(crate::save::ReplayCommand::EnterLocalTile);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}

/// Generate a 2-floor province-matched wilderness parcel + underground cavern floor on demand.
pub(crate) fn spawn_wilderness_chunk(sim: &mut Simulation, cur_world: &str, ox: i32, oy: i32) -> Result<(TileMap, TileSet), String> {
    let reg = sim.content().clone();
    let terrain = sim.world_state().grid.get(ox, oy);
    let prov = sim.world_state().grid.province_at(ox, oy);
    let pref = terrain.local_biome_for_world(cur_world);
    let mut surface_biome = reg.biomes.get(pref).or_else(|| reg.biomes.values().next()).cloned().ok_or("No biome.")?;
    let cavern_id = if cur_world != "mortal_jianghu" {
        pref
    } else {
        reg.biomes.get(prov.local_biome_id()).map_or(surface_biome.id.as_str(), |b| b.id.as_str())
    };
    let cavern_name = format!("{} ({})", prov.cavern_name(), ox * 100 + oy);
    surface_biome.floors = 2;
    surface_biome.guardian = None;
    let zone_name = if cur_world != "mortal_jianghu" {
        format!("{} [{ox},{oy}]", terrain.label())
    } else {
        format!("{} · {} [{ox},{oy}]", prov.name(), terrain.label())
    };
    let cell_offset = ((ox as u64).wrapping_mul(31) ^ (oy as u64).wrapping_mul(997) ^ 0xA5A5_5A5A)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let cell_seed = sim.seed() ^ cell_offset;
    let mut wild_params = surface_biome.map;
    wild_params.width = wild_params.width.max(104);
    wild_params.height = wild_params.height.max(68);
    let neighbors = {
        let g = &sim.world_state().grid;
        let is_road = |nx: i32, ny: i32| g.get(nx, ny) == OverworldTerrain::Road;
        let is_riv = |nx: i32, ny: i32| matches!(g.get(nx, ny), OverworldTerrain::River | OverworldTerrain::DeepWater);
        crate::mapgen::WildernessNeighbors {
            road_n: is_road(ox, oy - 1),
            road_s: is_road(ox, oy + 1),
            road_e: is_road(ox + 1, oy),
            road_w: is_road(ox - 1, oy),
            river_n: is_riv(ox, oy - 1),
            river_s: is_riv(ox, oy + 1),
            river_e: is_riv(ox + 1, oy),
            river_w: is_riv(ox - 1, oy),
        }
    };
    let mut layout = crate::mapgen::wilderness_for_terrain(
        &wild_params,
        terrain,
        prov,
        neighbors,
        &mut SimRng::derive(cell_seed, streams::MAPGEN + 100),
    );
    let cave_x = (layout.map.width() / 2 + 4).min(layout.map.width() - 3);
    let cave_y = (layout.map.height() / 2 - 2).max(2);
    if layout.map.is_walkable(GridPos::new(cave_x, cave_y)) {
        layout.map.set(GridPos::new(cave_x, cave_y), Tile::StairsDown);
    }
    let w = sim.world_mut();
    w.insert_resource(ActiveBiome(surface_biome.id.clone()));
    w.insert_resource(ZoneName(zone_name.clone()));
    w.insert_resource(Dungeon {
        floor: 0,
        total: 2,
        cleared: false,
        stored: Vec::new(),
        biomes: vec![surface_biome.id.clone(), cavern_id.to_string()],
        zone_names: vec![zone_name, cavern_name],
        seed_offset: cell_offset,
        cleared_at_tick: None,
        last_surface_tick: None,
        refresh_cycle: 0,
        realm_profile: None,
    });
    w.insert_resource(layout.map.clone());
    sim.populate_floor(&surface_biome, &layout, 0, 2).map_err(|e| format!("{e}"))?;
    crate::furniture::populate_resource_nodes(
        sim,
        prov,
        52,
        &mut SimRng::derive(cell_seed, crate::rng::streams::SPAWNING + 920),
    );
    crate::furniture::populate_wildlife_and_microlife(
        sim,
        prov,
        false,
        &mut SimRng::derive(cell_seed, crate::rng::streams::SPAWNING + 975),
    );
    let center = GridPos::new(layout.map.width() / 2, layout.map.height() / 2);
    if terrain == OverworldTerrain::SpiritValley || (ox + oy).rem_euclid(4) == 0 {
        crate::surfaces::place_surface(sim.world_mut(), center, SurfaceKind::SpiritSpring, None);
    } else if terrain == OverworldTerrain::SpiritMarsh || prov == crate::worldgen::ClimateProvince::SouthernMiasmaRainforest {
        crate::surfaces::place_surface(sim.world_mut(), center, SurfaceKind::PoisonMist, Some(18));
    }
    let explored = TileSet::for_map(&layout.map);
    Ok((layout.map, explored))
}

impl Simulation {
    pub fn player_has_skiff(&self) -> bool {
        let Some(p) = self.player_readonly() else { return false };
        let inv_hit = self.world().get::<Inventory>(p).is_some_and(|inv| {
            inv.items.iter().any(|&it| self.world().get::<ItemKind>(it).is_some_and(|k| k.0 == "folding_spirit_skiff"))
        });
        let eq_hit = self.world().get::<Body>(p).is_some_and(|b| {
            b.equipped().any(|it| self.world().get::<ItemKind>(it).is_some_and(|k| k.0 == "folding_spirit_skiff"))
        });
        inv_hit || eq_hit
    }

    pub fn player_has_mount(&self) -> bool {
        let Some(p) = self.player_readonly() else { return false };
        let inv_hit = self.world().get::<Inventory>(p).is_some_and(|inv| {
            inv.items.iter().any(|&it| self.world().get::<ItemKind>(it).is_some_and(|k| k.0 == "wind_steed_bridle"))
        });
        let eq_hit = self.world().get::<Body>(p).is_some_and(|b| {
            b.equipped().any(|it| self.world().get::<ItemKind>(it).is_some_and(|k| k.0 == "wind_steed_bridle"))
        });
        inv_hit || eq_hit
    }

    /// Warp between discovered Inter-Province Ancient Teleport Arrays (cost 2 low stones if mortal).
    pub fn travel_provincial_array(&mut self, site_id: u16) -> Result<String, String> {
        self.travel_provincial_array_inner(site_id, true)
    }

    pub(crate) fn travel_provincial_array_inner(&mut self, site_id: u16, record_replay: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let dest = self
            .world_state()
            .sites
            .get(site_id as usize)
            .cloned()
            .ok_or("Unknown teleport hub.")?;
        if dest.procedural_tag.as_deref() != Some("provincial_teleport_array") {
            return Err("Destination is not a Provincial Teleport Array.".to_string());
        }
        if !dest.discovered {
            return Err("You have not attuned to that Provincial Array yet.".to_string());
        }
        let foundation_up = crate::persona_stats::is_foundation_or_higher(self.world(), player);
        if !foundation_up {
            let paid = self
                .world_mut()
                .get_mut::<Wallet>(player)
                .is_some_and(|mut w| w.pay_copper_value(40));
            if !paid {
                return Err("Mortal travelers need 2 low Spirit Stones (40c) to power the Provincial Teleport Array.".to_string());
            }
        }
        if !self.in_overworld_map() {
            self.enter_overworld_with_step(0, 0, false)?;
        }
        {
            let mut ws = self.world_mut().resource_mut::<WorldState>();
            ws.overworld_pos = Some((dest.x, dest.y));
            ws.in_overworld_map = true;
        }
        if let Some(mut gp) = self.world_mut().get_mut::<GridPos>(player) {
            *gp = GridPos::new(dest.x, dest.y);
        }
        self.refresh_vision();
        let prov = self.world_state().grid.province_at(dest.x, dest.y);
        let msg = format!("Array runes flare! Space folds instantly to {} in {} [{},{}].", dest.name, prov.name(), dest.x, dest.y);
        if record_replay {
            self.push_replay(crate::save::ReplayCommand::TravelProvincialArray(site_id));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
