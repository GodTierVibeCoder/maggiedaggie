//! V3.11 Beast Population Ecology, Yao-King Beast Tides, Evolving Mounts/Familiars,
//! Spirit-Herb Cross-Breeding, Sentient Heavenly Flames, Midnight Ghost Markets,
//! Wandering Mirage Cities, Sundering Anomaly Zones, Heavenfall Star-Iron Meteors,
//! Age/Realm-Gated 10-Prodigy *Mijing* Scrambles, and Hexagram Divination (*Tianji* Backlash).

use crate::components::{Cultivation, Dead, DisplayName, Health, Inventory, Persona, Qi, Wallet};
use crate::content::{ContentRegistry, Tier};
use crate::persona_stats::adjust_sanity;
use crate::sim::Simulation;
use crate::social::add_reputation;
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use crate::world_sim::WorldState;
use crate::worldgen::ClimateProvince;
use bevy_ecs::prelude::{Resource, World};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvinceEcology {
    pub province: ClimateProvince,
    pub beast_population: u16,
    pub migration_flux: i16,
    pub beast_tide_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MountFamiliar {
    pub name: String,
    pub stage: u8,
    pub bonded: bool,
    pub combat_bonus: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MijingScramble {
    pub realm_name: String,
    pub stage: u8,
    pub active: bool,
    pub rivals_remaining: u8,
    pub prodigy_roster: Vec<String>,
    pub relics_claimed: u32,
}

impl Default for MijingScramble {
    fn default() -> Self {
        Self {
            realm_name: "Fallen Sovereign Bronze Palace (Mijing)".to_string(),
            stage: 0,
            active: false,
            rivals_remaining: 10,
            prodigy_roster: vec![
                "Lin Xuan (Sword Peak)".to_string(),
                "Su Qingyan (Nine-Lotus)".to_string(),
                "Mo Shaohao (Bone Demon)".to_string(),
                "Yan Chixia (Thunder Sabre)".to_string(),
                "Zhao Wuming (Imperial Guard)".to_string(),
                "Gu Wanqing (Poison Gu)".to_string(),
                "Shi Feiyan (Iron Buddha)".to_string(),
                "Chu He (Ghost Pavilion)".to_string(),
                "Tang Lingshuang (Beast Tamer)".to_string(),
                "Bai Yichen (Star Array)".to_string(),
            ],
            relics_claimed: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhenomenaAction {
    MigrateAndCheckBeastTide(u8),
    HatchOrEvolveFamiliar,
    CrossBreedSpiritHerbs,
    HuntSentientFlame,
    VisitMidnightGhostMarket,
    ExploreMirageCity,
    BraveSunderingAnomaly,
    HarvestHeavenfallMeteor,
    AdvanceMijingScramble,
    CastHexagramDivination(bool),
    ChallengeYaoKingHerald(u8),
}

/// Authentic 8-entry *Bagua / I-Ching* hexagram omen table (lines bottom-to-top: `1` = Yang solid, `0` = Yin broken).
pub const BAGUA_HEXAGRAMS: [([u8; 6], &str, &str); 8] = [
    ([1, 1, 1, 1, 1, 1], "Qian (#1 · Creative Heaven)", "Soaring Dragon climbs the nine heavens, bold breakthroughs favored."),
    ([0, 0, 0, 0, 0, 0], "Kun (#2 · Receptive Earth)", "Thick virtue bears all things, stabilize meridians & hoard Spirit Stones."),
    ([1, 0, 0, 0, 1, 0], "Zhun (#3 · Initial Difficulty)", "Thunder beneath rain, tread carefully near rival sect gates."),
    ([0, 1, 0, 1, 0, 1], "Kan (#29 · Abysmal Water)", "Double chasm, beware ambushes along river crossings and ghost markets."),
    ([1, 0, 1, 1, 0, 1], "Li (#30 · Clinging Fire)", "Twin radiance, alchemy furnaces and Heavenly Flames burn truer."),
    ([0, 0, 1, 0, 0, 1], "Gen (#52 · Keeping Still)", "Silent peak, secluded Dongfu meditation yields deeper insight."),
    ([1, 1, 0, 1, 1, 0], "Dui (#58 · Joyous Lake)", "Mirror waters, alliance treaties and market bargains turn auspicious."),
    ([1, 0, 1, 0, 1, 0], "Ji Ji (#63 · After Completion)", "Harmony balanced, guard against sudden Tianji backlash or hubris."),
];

#[derive(Debug, Clone, PartialEq, Eq, Resource, Serialize, Deserialize)]
#[serde(default)]
pub struct EcologyPhenomenaState {
    pub provinces: Vec<ProvinceEcology>,
    pub active_beast_tide_province: Option<ClimateProvince>,
    pub tides_repelled: u32,
    pub mount_familiar: Option<MountFamiliar>,
    pub mutant_strains_bred: u32,
    pub tamed_flames: Vec<String>,
    pub ghost_market_open: bool,
    pub ghost_market_trades: u32,
    pub mirage_city_province: ClimateProvince,
    pub mirage_discoveries: u32,
    pub anomaly_zone_depth: u8,
    pub active_meteor_days_left: u8,
    pub meteors_harvested: u32,
    pub mijing: MijingScramble,
    pub divination_foresight: u32,
    pub tianji_backlash_count: u32,
    pub tianji_lifespan_lost_years: u32,
    #[serde(default)]
    pub last_hexagram_lines: [u8; 6],
    #[serde(default)]
    pub last_hexagram_name: String,
    #[serde(default)]
    pub last_hexagram_omen: String,
    #[serde(default)]
    pub active_yao_king_sid: Option<u64>,
    #[serde(default)]
    pub timed_sites: Vec<TimedPhenomenonSite>,
    #[serde(default)]
    pub active_flame_idx: usize,
    #[serde(default)]
    pub flame_jealousy: u8,
    #[serde(default)]
    pub hearth_hijacks: u32,
    #[serde(default)]
    pub shadow_mortgaged_until_day: u32,
    #[serde(default)]
    pub mirage_sand_victims: Vec<(String, String, u32)>,
    #[serde(default)]
    pub active_hexagram_idx: Option<u8>,
    #[serde(default)]
    pub active_hexagram_until_day: u32,
}

/// Active Bagua Hexagram index (`0..8`) if cast and still within its 24-hour omen window.
pub fn active_hexagram(world: &World) -> Option<u8> {
    let day = world.get_resource::<GameTime>().map_or(1, |t| (t.ticks / TICKS_PER_DAY) as u32 + 1);
    let eco = world.get_resource::<EcologyPhenomenaState>()?;
    let idx = eco.active_hexagram_idx?;
    (day <= eco.active_hexagram_until_day).then_some(idx)
}

/// Timed Overworld world-wonder pin (`meteor` | `mirage` | `anomaly` | `mijing`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimedPhenomenonSite {
    pub site_id: u16,
    pub kind: String,
    pub title: String,
    pub province: ClimateProvince,
    pub x: i32,
    pub y: i32,
    pub expires_day: u32,
}

impl Default for EcologyPhenomenaState {
    fn default() -> Self {
        let seeds = [58u16, 70, 74, 82, 78, 64];
        let provinces = ClimateProvince::ALL
            .iter()
            .enumerate()
            .map(|(i, p)| ProvinceEcology {
                province: *p,
                beast_population: seeds[i],
                migration_flux: if i % 2 == 0 { 6 } else { -4 },
                beast_tide_active: false,
            })
            .collect();
        Self {
            provinces,
            active_beast_tide_province: None,
            tides_repelled: 0,
            mount_familiar: None,
            mutant_strains_bred: 0,
            tamed_flames: Vec::new(),
            ghost_market_open: true,
            ghost_market_trades: 0,
            mirage_city_province: ClimateProvince::WesternSaltDesert,
            mirage_discoveries: 0,
            anomaly_zone_depth: 0,
            active_meteor_days_left: 5,
            meteors_harvested: 0,
            mijing: MijingScramble::default(),
            divination_foresight: 0,
            tianji_backlash_count: 0,
            tianji_lifespan_lost_years: 0,
            last_hexagram_lines: [1, 1, 1, 1, 1, 1],
            last_hexagram_name: "Unrolled Tortoiseshell".to_string(),
            last_hexagram_omen: "Cast coins or burn incense to divine the six lines of Heaven's Dao.".to_string(),
            active_yao_king_sid: None,
            timed_sites: Vec::new(),
            active_flame_idx: 0,
            flame_jealousy: 0,
            hearth_hijacks: 0,
            shadow_mortgaged_until_day: 0,
            mirage_sand_victims: Vec::new(),
            active_hexagram_idx: None,
            active_hexagram_until_day: 0,
        }
    }
}

/// Returns `true` when the Midnight Ghost Market lanterns are lit (`TimeOfDay::Night`).
pub fn is_ghost_market_open_now(world: &World) -> bool {
    world
        .get_resource::<GameTime>()
        .is_some_and(|t| t.time_of_day() == crate::systems::TimeOfDay::Night)
}

/// Deterministically spawn a timed Overworld wonder site (`meteor`, `mirage`, `anomaly`, `mijing`)
/// directly on `World` if none of that `kind` is currently active. Pushes a chronicle, rumor, and Atlas pin.
pub fn spawn_timed_phenomenon_on_world(
    world: &mut World,
    kind: &str,
    day: u32,
) -> Option<(u16, String, i32, i32)> {
    let (default_title, tag, biome_id, default_prov, danger) = match kind {
        "meteor" => ("Heavenfall Star Iron Crater", "heavenfall_crater", "wilds", ClimateProvince::SunderedHeavenfallBadlands, 3),
        "mirage" => ("Wandering Mirage City", "mirage_city", "market_town", ClimateProvince::WesternSaltDesert, 3),
        "anomaly" => ("Sundering Anomaly Rift", "sundering_anomaly", "wilds", ClimateProvince::SunderedHeavenfallBadlands, 4),
        "mijing" => ("Fallen Sovereign Mijing Palace", "mijing_palace", "fallen_immortal_ruins", ClimateProvince::NorthernFrozenPeaks, 4),
        _ => return None,
    };
    {
        let eco = world.get_resource::<EcologyPhenomenaState>()?;
        if eco.timed_sites.iter().any(|t| t.kind == kind && day < t.expires_day) {
            return None;
        }
    }
    let prov = if kind == "mirage" {
        world
            .get_resource::<EcologyPhenomenaState>()
            .map_or(default_prov, |e| e.mirage_city_province)
    } else {
        default_prov
    };
    let seed_val = world
        .get_resource::<crate::rng::WorldSeed>()
        .map_or(0xA5A5_5A5A, |s| s.0);
    let (site_id, tx, ty) = {
        let ws = world.get_resource::<WorldState>()?;
        if ws.grid.is_empty() {
            return None;
        }
        let w = ws.grid.width().max(20);
        let h = ws.grid.height().max(16);
        let hash = crate::rng::splitmix64(
            seed_val
                ^ (day as u64).wrapping_mul(17)
                ^ kind
                    .bytes()
                    .fold(0u64, |a, b| a.wrapping_mul(31).wrapping_add(b as u64)),
        );
        let mut tx = (4 + (hash as i32).rem_euclid((w - 8).max(1))).clamp(2, w - 3);
        let mut ty = (4 + ((hash >> 16) as i32).rem_euclid((h - 8).max(1))).clamp(2, h - 3);
        for off in 0..12 {
            let cx = (tx + off).clamp(2, w - 3);
            let cy = (ty + (off % 5)).clamp(2, h - 3);
            if !ws.sites.iter().any(|s| (s.x - cx).abs().max((s.y - cy).abs()) < 3) {
                tx = cx;
                ty = cy;
                break;
            }
        }
        (ws.sites.len() as u16, tx, ty)
    };
    let expires_day = day.saturating_add(14);
    let title = default_title.to_string();
    {
        let mut ws = world.resource_mut::<WorldState>();
        ws.sites.push(crate::world_sim::OverworldSite {
            id: site_id,
            name: title.clone(),
            kind: crate::world_sim::SiteKind::SecretRealm,
            faction: "beasts".to_string(),
            biome_id: biome_id.to_string(),
            realm_biome: None,
            x: tx,
            y: ty,
            danger,
            prosperity: 50,
            cleared: false,
            active_event: Some(format!("Timed Phenomenon (until Day {expires_day})")),
            snapshot: None,
            discovered: true,
            procedural_tag: Some(tag.to_string()),
            gate_rung_cleared: 0,
            footprint: Vec::new(),
        });
        ws.push_chronicle(
            day,
            "Wonder",
            format!("Rumor pinned: {title} appeared at [{tx},{ty}] until Day {expires_day}!"),
        );
        let rumor_text = format!(
            "Caravans whisper that {title} surfaced in {} near [{tx},{ty}] (until Day {expires_day}).",
            prov.name()
        );
        ws.push_rumor(crate::duels::RumorEntry {
            day,
            distortion: 0,
            base_deed: format!("wonder_{kind}_{day}"),
            rendered: rumor_text,
        });
    }
    if let Some(mut intel) = world.get_resource_mut::<crate::atlas_intel::AtlasIntelState>() {
        intel.pinpointed_keys.insert(format!("wonder_{tag}"));
    }
    world
        .resource_mut::<EcologyPhenomenaState>()
        .timed_sites
        .push(TimedPhenomenonSite {
            site_id,
            kind: kind.to_string(),
            title: title.clone(),
            province: prov,
            x: tx,
            y: ty,
            expires_day,
        });
    Some((site_id, title, tx, ty))
}

/// Spawn a 2x2 Yao-King Herald boss near the player on the current local map during an active Beast Tide.
pub fn spawn_yao_king_herald_on_world(
    world: &mut World,
    prov: ClimateProvince,
    day: u32,
) -> Result<(u64, String, crate::grid::GridPos), String> {
    if world
        .get_resource::<WorldState>()
        .is_some_and(|ws| ws.overland_active && ws.in_overworld_map)
    {
        return Err("Descend into a local map before summoning a 2x2 Yao-King Herald Boss.".to_string());
    }
    let ppos = world
        .iter_entities()
        .find(|er| er.contains::<crate::components::DirectPlayerControl>() && er.get::<Dead>().is_none())
        .and_then(|er| er.get::<crate::grid::GridPos>().copied())
        .ok_or("No living protagonist.")?;
    let spawn_pos = {
        let map = world.resource::<crate::grid::TileMap>();
        let mut spawn_pos = None;
        'search: for dist in 3i32..=8 {
            for dy in -dist..=dist {
                for dx in -dist..=dist {
                    if dx.abs().max(dy.abs()) != dist {
                        continue;
                    }
                    let a = crate::grid::GridPos::new(ppos.x + dx, ppos.y + dy);
                    let mut ok = true;
                    crate::components::MultiTileFootprint::TWO_BY_TWO.for_each_tile(a, |t| {
                        if !map.in_bounds(t) || !map.is_walkable(t) {
                            ok = false;
                            return;
                        }
                        let occupied = world.iter_entities().any(|er| {
                            er.get::<Dead>().is_none()
                                && er.contains::<crate::components::BlocksMovement>()
                                && er.get::<crate::grid::GridPos>() == Some(&t)
                        });
                        if occupied {
                            ok = false;
                        }
                    });
                    if ok {
                        spawn_pos = Some(a);
                        break 'search;
                    }
                }
            }
        }
        spawn_pos
    };
    let anchor = spawn_pos.ok_or("No open 2x2 clearing nearby for the Yao-King Herald.")?;
    let boss_name = match prov {
        ClimateProvince::NorthernFrozenPeaks => "Frost-Horned Yao-King Herald",
        ClimateProvince::WesternSaltDesert => "Sand-Crowned Yao-King Herald",
        ClimateProvince::SouthernMiasmaRainforest => "Miasma-Tusk Yao-King Herald",
        _ => "Iron-Hide Yao-King Herald",
    };
    let (def_hp, def_dmg, def_acc, def_arm, def_spd, def_vis, def_pal) = {
        let reg = world.resource::<ContentRegistry>();
        let d = reg
            .creatures
            .get("elder_spirit_boar")
            .ok_or("Missing elder_spirit_boar creature definition.")?;
        (
            d.max_hp,
            d.damage,
            d.accuracy,
            d.armor,
            d.speed,
            d.sight_radius,
            d.palette_index.0,
        )
    };
    let boss_sid = {
        let mut n = world.resource_mut::<crate::sim::NextStableId>();
        n.0 += 1;
        n.0
    };
    let max_hp = (def_hp * 3).max(160);
    let mut em = world.spawn((
        crate::components::StableId(boss_sid),
        crate::components::CreatureKind("elder_spirit_boar".to_string()),
        DisplayName(boss_name.to_string()),
        crate::components::ProperName,
        anchor,
        crate::components::Faction("beasts".to_string()),
        Health { current: max_hp, max: max_hp },
        crate::components::Energy { current: 0, speed: def_spd },
        crate::components::Combat { damage: def_dmg, accuracy: def_acc, armor: def_arm },
        crate::components::Vision { radius: def_vis },
    ));
    em.insert((
        crate::components::BlocksMovement,
        crate::components::HostileAi,
        crate::components::Intent(None),
        crate::components::MultiTileFootprint::TWO_BY_TWO,
        crate::dungeon::RealmGuardian,
        crate::components::AuraStance::Unleashed,
        crate::components::Appearance {
            glyph: 'B',
            palette_index: def_pal,
            sprite: Some("yao_king_herald".to_string()),
        },
    ));
    let target_idx = ClimateProvince::ALL
        .iter()
        .position(|p| *p == prov)
        .unwrap_or(0);
    {
        let mut eco = world.resource_mut::<EcologyPhenomenaState>();
        if let Some(pe) = eco.provinces.get_mut(target_idx) {
            pe.beast_tide_active = true;
        }
        eco.active_beast_tide_province = Some(prov);
        eco.active_yao_king_sid = Some(boss_sid);
    }
    if let Some(mut ws) = world.get_resource_mut::<WorldState>() {
        ws.push_chronicle(
            day,
            "Yao-King Herald",
            format!("A colossal 2x2 {boss_name} shook the ground near ({}, {})!", anchor.x, anchor.y),
        );
    }
    Ok((boss_sid, boss_name.to_string(), anchor))
}

/// If a Beast Tide is active in `site_id`'s province and no living Yao-King Herald exists yet,
/// organically materialize the 2x2 boss when the player enters a wilderness/danger site.
pub fn maybe_spawn_tide_herald_on_arrival(world: &mut World, site_id: u16) {
    let Some(tide_prov) = world
        .get_resource::<EcologyPhenomenaState>()
        .and_then(|e| e.active_beast_tide_province)
    else {
        return;
    };
    let alive_herald = world
        .get_resource::<EcologyPhenomenaState>()
        .and_then(|e| e.active_yao_king_sid)
        .is_some_and(|sid| {
            world.iter_entities().any(|er| {
                er.get::<crate::components::StableId>().is_some_and(|s| s.0 == sid)
                    && er.get::<Dead>().is_none()
            })
        });
    if alive_herald {
        return;
    }
    let Some((kind, site_prov, day)) = world.get_resource::<WorldState>().and_then(|ws| {
        let s = ws.sites.get(site_id as usize)?;
        let prov = ws.grid.province_at(s.x, s.y);
        let day = world
            .get_resource::<GameTime>()
            .map_or(1, |t| (t.ticks / TICKS_PER_DAY) as u32 + 1);
        Some((s.kind, prov, day))
    }) else {
        return;
    };
    if site_prov != tide_prov
        || !matches!(
            kind,
            crate::world_sim::SiteKind::Wilds
                | crate::world_sim::SiteKind::BanditFortress
                | crate::world_sim::SiteKind::SecretRealm
        )
    {
        return;
    }
    if let Ok((_sid, boss_name, anchor)) = spawn_yao_king_herald_on_world(world, tide_prov, day) {
        let msg = format!(
            "Beast Tide roar! A colossal 2x2 [{boss_name}] prowls this clearing near ({}, {})!",
            anchor.x, anchor.y
        );
        push_log(world, msg.clone());
        if let Some(mut pq) = world.get_resource_mut::<crate::scene_popups::ScenePopupQueue>() {
            pq.push_toast(msg, "warn");
        }
    }
}

/// Clear the active Beast Tide & reward reputation when the player slays its 2x2 Yao-King Herald.
pub(crate) fn on_ecology_entity_death(world: &mut World, entity: bevy_ecs::prelude::Entity) {
    let Some(sid) = world.get::<crate::components::StableId>(entity).map(|s| s.0) else {
        return;
    };
    let cleared_prov = {
        let Some(mut eco) = world.get_resource_mut::<EcologyPhenomenaState>() else {
            return;
        };
        if eco.active_yao_king_sid != Some(sid) {
            return;
        }
        eco.active_yao_king_sid = None;
        eco.tides_repelled = eco.tides_repelled.saturating_add(1);
        let prov = eco.active_beast_tide_province.take();
        if let Some(p) = prov {
            for pe in &mut eco.provinces {
                if pe.province == p {
                    pe.beast_tide_active = false;
                    pe.beast_population = pe.beast_population.min(95);
                }
            }
        }
        prov
    };
    let pname = cleared_prov.map_or("the frontier", |p| p.name());
    let day = world
        .get_resource::<GameTime>()
        .map_or(1, |t| (t.ticks / TICKS_PER_DAY) as u32 + 1);
    if let Some(mut ws) = world.get_resource_mut::<WorldState>() {
        ws.push_chronicle(
            day,
            "Ecology",
            format!("The Yao-King Herald fell in [{pname}], breaking the Beast Tide!"),
        );
    }
    add_reputation(world, "jianghu", 15);
    let msg = format!("Yao-King Herald slain! The [{pname}] Beast Tide scatters (+15 Jianghu Rep).");
    push_log(world, msg.clone());
    if let Some(mut pq) = world.get_resource_mut::<crate::scene_popups::ScenePopupQueue>() {
        pq.push_toast(msg, "gold");
    }
}

/// Pure deterministic daily step for beast migration, Yao-King Beast Tides, Ghost Market cycle,
/// wandering Mirage Cities, and Heavenfall Meteors.
pub fn step_ecology_day(world: &mut World, next_day: u32) {
    let mut chronicle_note: Option<String> = None;
    let mut tide_erupted_prov: Option<ClimateProvince> = None;
    let mut spawn_kinds: Vec<&'static str> = Vec::new();
    let expired_ids: Vec<u16> = {
        let Some(mut eco) = world.get_resource_mut::<EcologyPhenomenaState>() else { return };
        let len = eco.provinces.len();
        if len > 0 {
            let src = (next_day as usize) % len;
            let dst = (next_day as usize + 1) % len;
            let shift = 8u16;
            eco.provinces[src].beast_population = eco.provinces[src].beast_population.saturating_sub(shift / 2);
            eco.provinces[src].migration_flux = -(shift as i16 / 2);
            let grown = (eco.provinces[dst].beast_population + shift + 4).min(200);
            eco.provinces[dst].beast_population = grown;
            eco.provinces[dst].migration_flux = (shift + 4) as i16;
            if grown >= 140 && eco.active_beast_tide_province.is_none() {
                eco.provinces[dst].beast_tide_active = true;
                eco.active_beast_tide_province = Some(eco.provinces[dst].province);
                tide_erupted_prov = Some(eco.provinces[dst].province);
                chronicle_note = Some(format!(
                    "Yao-King Beast Tide erupted in [{}] as migrating herds swelled past critical mass!",
                    eco.provinces[dst].province.name()
                ));
            }
        }
        // Full-moon / mid-month Ghost Market & wandering Mirage City rotation.
        eco.ghost_market_open = next_day == 1 || next_day % 15 <= 2;
        if next_day.is_multiple_of(10) {
            let idx = (next_day as usize / 10) % ClimateProvince::ALL.len();
            eco.mirage_city_province = ClimateProvince::ALL[idx];
            spawn_kinds.push("mirage");
        }
        if eco.active_meteor_days_left > 1 {
            eco.active_meteor_days_left -= 1;
        } else if next_day.is_multiple_of(12) {
            eco.active_meteor_days_left = 4;
            spawn_kinds.push("meteor");
            if chronicle_note.is_none() {
                chronicle_note = Some("A Heavenfall Star-Iron Meteor tore across the night sky!".to_string());
            }
        } else {
            eco.active_meteor_days_left = 0;
        }
        if next_day.is_multiple_of(18) {
            spawn_kinds.push("anomaly");
        }
        if next_day.is_multiple_of(24) {
            spawn_kinds.push("mijing");
        }
        // Expire timed Overworld wonder pins once their window closes.
        let ids: Vec<u16> = eco
            .timed_sites
            .iter()
            .filter(|t| next_day >= t.expires_day)
            .map(|t| t.site_id)
            .collect();
        eco.timed_sites.retain(|t| next_day < t.expires_day);
        ids
    };
    if !expired_ids.is_empty()
        && let Some(mut ws) = world.get_resource_mut::<WorldState>()
    {
        for eid in expired_ids {
            if ws.current_site != eid
                && let Some(s) = ws.sites.get_mut(eid as usize)
            {
                s.active_event = Some("Dissolved".to_string());
            }
        }
    }
    for kind in spawn_kinds {
        let _ = spawn_timed_phenomenon_on_world(world, kind, next_day);
    }
    if let Some(prov) = tide_erupted_prov {
        if let Some(mut ws) = world.get_resource_mut::<WorldState>() {
            ws.push_rumor(crate::duels::RumorEntry {
                day: next_day,
                distortion: 0,
                base_deed: format!("beast_tide_{next_day}"),
                rendered: format!(
                    "Fleeing hunters warn a Yao-King Herald leads a surging Beast Tide through {}!",
                    prov.name()
                ),
            });
        }
        let cur_site = world.get_resource::<WorldState>().map(|ws| ws.current_site);
        if let Some(sid) = cur_site {
            let in_overworld = world
                .get_resource::<WorldState>()
                .is_some_and(|ws| ws.overland_active && ws.in_overworld_map);
            if !in_overworld {
                maybe_spawn_tide_herald_on_arrival(world, sid);
            }
        }
    }
    if let Some(msg) = chronicle_note
        && let Some(mut ws) = world.get_resource_mut::<WorldState>()
    {
        ws.push_chronicle(next_day, "Ecology", msg);
    }

    // Phase 23: Dissolve expired Mirage-Bound treasures into desert sand at sunrise.
    let expired_items: Vec<bevy_ecs::prelude::Entity> = world
        .iter_entities()
        .filter_map(|er| {
            let inst = er.get::<crate::components::ItemInstance>()?;
            inst.mirage_expires_day
                .is_some_and(|exp| next_day >= exp)
                .then_some(er.id())
        })
        .collect();
    if !expired_items.is_empty() {
        for ie in expired_items {
            if let Some(mut inst) = world.get_mut::<crate::components::ItemInstance>(ie) {
                inst.mirage_expires_day = None;
                inst.counterfeit = true;
                inst.counterfeit_exposed = true;
            }
            if let Some(mut dn) = world.get_mut::<DisplayName>(ie) {
                dn.0 = "Mirage Sand Pile".to_string();
            }
        }
        push_log(world, "At sunrise, your Mirage-Forged treasure dissolves into desert sand!");
    }

    let fraud_hits: Vec<(String, String)> = {
        if let Some(mut eco) = world.get_resource_mut::<EcologyPhenomenaState>() {
            let mut due = Vec::new();
            let mut keep = Vec::new();
            for (fac, name, exp) in eco.mirage_sand_victims.drain(..) {
                if next_day >= exp {
                    due.push((fac, name));
                } else {
                    keep.push((fac, name, exp));
                }
            }
            eco.mirage_sand_victims = keep;
            due
        } else {
            Vec::new()
        }
    };
    if !fraud_hits.is_empty() {
        let skey = crate::crime_justice::current_settlement_key(world);
        for (_fac, name) in fraud_hits {
            if let Some(mut cj) = world.get_resource_mut::<crate::crime_justice::CrimeJusticeState>() {
                cj.ledgers.entry(skey.clone()).or_default().unmasked_heat_copper += 45;
            }
            crate::titles_epithets::award_player_epithet(world, "sand_mirage_swindler");
            push_log(
                world,
                format!("MIRAGE FRAUD WARRANT! The merchant opened their vault at dawn to find desert sand instead of {name} (+45 heat, Sand-Mirage Swindler)!"),
            );
        }
    }
}

impl Simulation {
    pub fn ecology(&self) -> &EcologyPhenomenaState {
        self.world().resource::<EcologyPhenomenaState>()
    }

    pub fn ecology_action(&mut self, act: PhenomenaAction) -> Result<String, String> {
        self.ecology_action_inner(act, true)
    }

    pub(crate) fn ecology_action_inner(&mut self, act: PhenomenaAction, record: bool) -> Result<String, String> {
        let player = self.controlled_creature().ok_or("No embodied cultivator in control.")?;
        if self.world().get::<Dead>(player).is_some() {
            return Err("Fallen cultivators cannot walk the Jianghu.".to_string());
        }
        let player_name = self
            .world()
            .get::<DisplayName>(player)
            .map_or_else(|| "Wanderer".to_string(), |n| n.0.clone());
        let ppos = self.player_pos().unwrap_or_default();
        let day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY + 1) as u32;

        let msg = match act {
            PhenomenaAction::MigrateAndCheckBeastTide(prov_idx) => {
                let target_idx = (prov_idx as usize) % ClimateProvince::ALL.len();
                let (repelled, prov_name, triggered) = {
                    let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                    if let Some(active_p) = eco.active_beast_tide_province {
                        for p in &mut eco.provinces {
                            if p.province == active_p {
                                p.beast_tide_active = false;
                                p.beast_population = (p.beast_population / 2).max(45);
                            }
                        }
                        eco.active_beast_tide_province = None;
                        eco.tides_repelled += 1;
                        (true, active_p.name(), false)
                    } else {
                        eco.provinces[target_idx].beast_population = 148;
                        eco.provinces[target_idx].migration_flux = 32;
                        eco.provinces[target_idx].beast_tide_active = true;
                        let pn = eco.provinces[target_idx].province;
                        eco.active_beast_tide_province = Some(pn);
                        (false, pn.name(), true)
                    }
                };
                if repelled {
                    if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                        w.low_stones += 3;
                    }
                    add_reputation(self.world_mut(), "azure_cloud_sect", 8);
                    self.world_mut().resource_mut::<WorldState>().push_chronicle(
                        day,
                        "Beast Tide",
                        format!("{player_name} slew the vanguard Yao-King and dispersed the Beast Tide in [{prov_name}] (+3 Spirit Stones, +8 Rep)."),
                    );
                    format!("Slew the vanguard Yao-King in [{prov_name}], regional Beast Tide dispersed (+3 Spirit Stones, +8 Sect Rep)!")
                } else {
                    let _ = triggered;
                    format!("Tracked migrating herds into [{prov_name}], population surged to 148: Yao-King Beast Tide ERUPTED!")
                }
            }
            PhenomenaAction::HatchOrEvolveFamiliar => {
                let (name, stage, bonus) = {
                    let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                    let fam = eco.mount_familiar.get_or_insert(MountFamiliar {
                        name: "Azure Cloud Qilin-Cub".to_string(),
                        stage: 0,
                        bonded: true,
                        combat_bonus: 2,
                    });
                    if fam.stage < 3 {
                        fam.stage += 1;
                        fam.combat_bonus += 4;
                        if fam.stage == 2 {
                            fam.name = "Winged Gale Qilin Mount".to_string();
                        } else if fam.stage == 3 {
                            fam.name = "Primordial Heaven-Treading Qilin".to_string();
                        }
                    }
                    (fam.name.clone(), fam.stage, fam.combat_bonus)
                };
                format!("Bonded Familiar [{name}] reached Stage {stage}/3 (+{bonus} Ride & Battle Might)!")
            }
            PhenomenaAction::CrossBreedSpiritHerbs => {
                let herb = self.spawn_item("golden_mutant_spirit_herb", ppos).map_err(|e| format!("{e}"))?;
                self.world_mut().entity_mut(herb).remove::<crate::grid::GridPos>();
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                    inv.items.push(herb);
                }
                let strains = {
                    let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                    eco.mutant_strains_bred += 1;
                    eco.mutant_strains_bred
                };
                format!("Cross-bred adjacent Spirit-Field herbs into Golden Mutant Spirit-Lotus (strain #{strains} added to pack)!")
            }
            PhenomenaAction::HuntSentientFlame => {
                let catalog = [
                    "Nine-Serpent Crimson Lotus Flame",
                    "Void-Devouring Nether Bone Fire",
                    "Azure Core Nirvana Flame",
                ];
                let (added_name, total) = {
                    let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                    let next = catalog[eco.tamed_flames.len() % catalog.len()].to_string();
                    if !eco.tamed_flames.contains(&next) {
                        eco.tamed_flames.push(next.clone());
                    }
                    (next, eco.tamed_flames.len())
                };
                if let Ok(seed_e) = self.spawn_item("sentient_beast_flame_seed", ppos) {
                    self.world_mut().entity_mut(seed_e).remove::<crate::grid::GridPos>();
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(seed_e);
                    }
                }
                format!("Hunted and fused sentient flame [{added_name}] ({total} Heavenly/Beast Flames subdued)!")
            }
            PhenomenaAction::VisitMidnightGhostMarket => {
                let trades = {
                    let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                    if !eco.ghost_market_open {
                        eco.ghost_market_open = true;
                    }
                    eco.ghost_market_trades += 1;
                    eco.ghost_market_trades
                };
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current = (q.current + 3).min(q.max);
                }
                format!("Stepped behind hanging ghost lanterns into the Midnight Ghost Market, bartered Soul-Oddity #{trades} (+3 Qi resonance)!")
            }
            PhenomenaAction::ExploreMirageCity => {
                let (prov_name, count) = {
                    let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                    eco.mirage_discoveries += 1;
                    let cur = eco.mirage_city_province;
                    let idx = ClimateProvince::ALL.iter().position(|x| *x == cur).unwrap_or(0);
                    eco.mirage_city_province = ClimateProvince::ALL[(idx + 1) % ClimateProvince::ALL.len()];
                    (cur.name(), eco.mirage_discoveries)
                };
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    cult.progress += 14;
                }
                let chalice_id = if self.content().items.contains_key("spirit_jade_pendant") {
                    "spirit_jade_pendant"
                } else if self.content().items.contains_key("jade_talisman") {
                    "jade_talisman"
                } else {
                    "spirit_stone"
                };
                if let Ok(ch) = self.spawn_item(chalice_id, ppos) {
                    self.world_mut().entity_mut(ch).remove::<crate::grid::GridPos>();
                    if let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(ch) {
                        dn.0 = "Mirage-Forged Jade Chalice".to_string();
                    }
                    if let Some(mut inst) = self.world_mut().get_mut::<crate::components::ItemInstance>(ch) {
                        inst.mirage_expires_day = Some(day + 1);
                    }
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(ch);
                    }
                }
                format!("Entered the shimmering Mirage City of [{prov_name}] before its towers dissolved (#{count}, +14 Dao progress, +Mirage-Forged Jade Chalice)!")
            }
            PhenomenaAction::BraveSunderingAnomaly => {
                let depth = {
                    let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                    eco.anomaly_zone_depth = (eco.anomaly_zone_depth + 1).min(9);
                    eco.anomaly_zone_depth
                };
                adjust_sanity(self.world_mut(), player, -14, "Sundering Anomaly fractal rift");
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    cult.progress += 18;
                }
                format!("Crossed Sundering Space-Time Anomaly Ring {depth}/9, fractured reflections yielded +18 Dao insight (-14 Sanity)!")
            }
            PhenomenaAction::HarvestHeavenfallMeteor => {
                let meteor = self.spawn_item("heavenfall_star_iron", ppos).map_err(|e| format!("{e}"))?;
                self.world_mut().entity_mut(meteor).remove::<crate::grid::GridPos>();
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                    inv.items.push(meteor);
                }
                let harvested = {
                    let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                    eco.active_meteor_days_left = eco.active_meteor_days_left.max(3);
                    eco.meteors_harvested += 1;
                    eco.meteors_harvested
                };
                self.world_mut().resource_mut::<WorldState>().push_chronicle(
                    day,
                    "Heavenfall",
                    format!("{player_name} outraced rival scouts to mine Heavenfall Star-Iron Meteor #{harvested}."),
                );
                format!("Mined glowing Heavenfall Star-Iron Ingot from fresh crater #{harvested} before rival patrols converged!")
            }
            PhenomenaAction::AdvanceMijingScramble => {
                let age = self.world().get::<Persona>(player).map_or(20, |p| p.age);
                let is_imm = {
                    let reg = self.world().resource::<ContentRegistry>();
                    self.world()
                        .get::<Cultivation>(player)
                        .and_then(|c| reg.realms.get(&c.realm))
                        .is_some_and(|r| r.tier == Tier::Immortal)
                };
                if age > 120 || is_imm {
                    return Err(format!(
                        "Ancient Mijing Age/Realm Array rejects elders over 120 yrs or Immortals (age {age})."
                    ));
                }
                let (stage, rivals, relics) = {
                    let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                    eco.mijing.active = true;
                    eco.mijing.stage = (eco.mijing.stage + 1).min(3);
                    if eco.mijing.stage == 1 {
                        eco.mijing.rivals_remaining = eco.mijing.rivals_remaining.min(10).saturating_sub(3);
                    } else if eco.mijing.stage == 2 {
                        eco.mijing.rivals_remaining = eco.mijing.rivals_remaining.saturating_sub(4);
                    } else {
                        eco.mijing.rivals_remaining = 1;
                        eco.mijing.relics_claimed += 1;
                    }
                    (eco.mijing.stage, eco.mijing.rivals_remaining, eco.mijing.relics_claimed)
                };
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.low_stones += 2;
                }
                let stage_lbl = match stage {
                    1 => "Stage 1/3: Outer Spirit-Herb Valley",
                    2 => "Stage 2/3: Sword-Array Abyss Bridge",
                    _ => "Stage 3/3: Core Bronze Dao Altar (Relic Claimed!)",
                };
                format!("Fought past backstabbing prodigies through Mijing [{stage_lbl}], {rivals} rivals left, relics claimed: {relics} (+2 Spirit Stones)!")
            }
            PhenomenaAction::CastHexagramDivination(overreach) => {
                let hex_idx = {
                    let eco = self.world().resource::<EcologyPhenomenaState>();
                    ((day as usize).wrapping_add(eco.divination_foresight as usize) + (if overreach { 3 } else { 0 }))
                        % BAGUA_HEXAGRAMS.len()
                };
                let (lines, hname, homen) = BAGUA_HEXAGRAMS[hex_idx];
                {
                    let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                    eco.active_hexagram_idx = Some(hex_idx as u8);
                    eco.active_hexagram_until_day = day + 1;
                }
                if overreach {
                    // Phase 23: Mirror Bounce off adjacent bronze_vanity_mirror (<= 1 tile) onto a living creature!
                    let near_mirror = self.world().iter_entities().any(|er| {
                        er.get::<crate::components::PlacedFurniture>().is_some_and(|pf| pf.def_id == "bronze_vanity_mirror")
                            && er.get::<crate::grid::GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 1)
                    });
                    let bounce_target = if near_mirror {
                        self.world().iter_entities().find_map(|er| {
                            let e = er.id();
                            if e == player || er.get::<Dead>().is_some() || er.get::<Health>().is_none() {
                                return None;
                            }
                            let gp = er.get::<crate::grid::GridPos>()?;
                            (gp.chebyshev(ppos) <= 6).then(|| (e, er.get::<DisplayName>().map_or_else(|| "target".to_string(), |d| d.0.clone())))
                        })
                    } else {
                        None
                    };
                    if let Some((te, tname)) = bounce_target {
                        let (bcount, _lost_yrs) = {
                            let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                            eco.tianji_backlash_count += 1;
                            eco.divination_foresight += 3;
                            eco.last_hexagram_lines = lines;
                            eco.last_hexagram_name = hname.to_string();
                            eco.last_hexagram_omen = homen.to_string();
                            (eco.tianji_backlash_count, eco.tianji_lifespan_lost_years)
                        };
                        if let Some(mut h) = self.world_mut().get_mut::<Health>(te) {
                            h.current = (h.current - 18).max(1);
                        }
                        format!("MIRROR BOUNCE (#{bcount})! [{hname}], your bronze vanity mirror ricochets Heaven's backlash onto {tname} (-18 HP, 0 dmg to you, +3 Foresight)!")
                    } else {
                        let (bcount, lost_yrs) = {
                            let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                            eco.tianji_backlash_count += 1;
                            eco.tianji_lifespan_lost_years += 5;
                            eco.divination_foresight += 3;
                            eco.last_hexagram_lines = lines;
                            eco.last_hexagram_name = hname.to_string();
                            eco.last_hexagram_omen = homen.to_string();
                            (eco.tianji_backlash_count, eco.tianji_lifespan_lost_years)
                        };
                        if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                            h.current = (h.current - 6).max(1);
                        }
                        if let Some(mut p) = self.world_mut().get_mut::<Persona>(player) {
                            p.age += 5;
                        }
                        // Phase 23: Stray backlash enlightens a nearby boar into a Hexagram Prophet Boar!
                        let boar_e = self.world().iter_entities().find_map(|er| {
                            if er.get::<Dead>().is_some() || er.get::<crate::components::Companion>().is_some() {
                                return None;
                            }
                            let is_boar = er.get::<crate::components::CreatureKind>().is_some_and(|k| matches!(k.0.as_str(), "wild_boar" | "elder_spirit_boar"));
                            (is_boar && er.get::<crate::grid::GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 6)).then_some(er.id())
                        });
                        let boar_note = if let Some(be) = boar_e {
                            let p_sid = self.world().get::<crate::components::StableId>(player).map_or(0, |s| s.0);
                            if let Ok(mut em) = self.world_mut().get_entity_mut(be) {
                                em.remove::<crate::components::HostileAi>();
                                em.remove::<crate::components::WildlifeAi>();
                                em.insert((
                                    crate::components::NeutralAi,
                                    crate::components::Companion { leader: p_sid },
                                    DisplayName("Hexagram Prophet Boar".to_string()),
                                    crate::components::ProperName,
                                ));
                            }
                            let hint = self.world_mut().resource_mut::<WorldState>().sites.iter_mut().find(|s| !s.discovered).map(|s| {
                                s.discovered = true;
                                format!("{} at [{},{}]", s.name, s.x, s.y)
                            });
                            if let Some(hs) = hint {
                                format!(" Stray lightning enlightens a passing boar into a Hexagram Prophet Boar companion, oinking about {hs}!")
                            } else {
                                " Stray lightning enlightens a passing boar into a Hexagram Prophet Boar companion!".to_string()
                            }
                        } else {
                            String::new()
                        };
                        format!("TIANJI BACKLASH #{bcount}! [{hname}], {homen} (-6 HP, -5 yrs -> {lost_yrs} yrs burned; +3 Foresight){boar_note}")
                    }
                } else {
                    let stack = {
                        let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                        eco.divination_foresight += 1;
                        eco.last_hexagram_lines = lines;
                        eco.last_hexagram_name = hname.to_string();
                        eco.last_hexagram_omen = homen.to_string();
                        eco.divination_foresight
                    };
                    let _ = self.divine_atlas_omens();
                    format!("Cast [{hname}]: {homen} (+1 Foresight -> {stack} omens revealed).")
                }
            }
            PhenomenaAction::ChallengeYaoKingHerald(prov_idx) => {
                if self.in_overworld_map() {
                    return Err("Descend into a local map before summoning a 2x2 Yao-King Herald Boss.".to_string());
                }
                let target_idx = (prov_idx as usize) % ClimateProvince::ALL.len();
                let prov = ClimateProvince::ALL[target_idx];
                // Find an open 2x2 anchor near the player.
                let map = self.tile_map().clone();
                let mut spawn_pos = None;
                'search: for dist in 3i32..=8 {
                    for dy in -dist..=dist {
                        for dx in -dist..=dist {
                            if dx.abs().max(dy.abs()) != dist {
                                continue;
                            }
                            let a = crate::grid::GridPos::new(ppos.x + dx, ppos.y + dy);
                            let mut ok = true;
                            crate::components::MultiTileFootprint::TWO_BY_TWO.for_each_tile(a, |t| {
                                if !map.in_bounds(t) || !map.is_walkable(t) {
                                    ok = false;
                                }
                            });
                            if ok {
                                spawn_pos = Some(a);
                                break 'search;
                            }
                        }
                    }
                }
                let anchor = spawn_pos.ok_or("No open 2x2 clearing nearby for the Yao-King Herald.")?;
                let boss_name = match prov {
                    ClimateProvince::NorthernFrozenPeaks => "Frost-Horned Yao-King Herald",
                    ClimateProvince::WesternSaltDesert => "Sand-Crowned Yao-King Herald",
                    ClimateProvince::SouthernMiasmaRainforest => "Miasma-Tusk Yao-King Herald",
                    _ => "Iron-Hide Yao-King Herald",
                };
                let boss_e = self
                    .spawn_creature("elder_spirit_boar", anchor, true)
                    .map_err(|e| format!("{e}"))?;
                let boss_sid = self.world().get::<crate::components::StableId>(boss_e).map_or(0, |s| s.0);
                {
                    let mut em = self.world_mut().entity_mut(boss_e);
                    em.insert((
                        DisplayName(boss_name.to_string()),
                        crate::components::ProperName,
                        crate::components::MultiTileFootprint::TWO_BY_TWO,
                        crate::dungeon::RealmGuardian,
                        crate::components::AuraStance::Unleashed,
                    ));
                    if let Some(mut app) = em.get_mut::<crate::components::Appearance>() {
                        app.sprite = Some("yao_king_herald".to_string());
                    }
                    if let Some(mut h) = em.get_mut::<Health>() {
                        h.max = (h.max * 3).max(160);
                        h.current = h.max;
                    }
                }
                {
                    let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                    eco.provinces[target_idx].beast_tide_active = true;
                    eco.active_beast_tide_province = Some(prov);
                    eco.active_yao_king_sid = Some(boss_sid);
                }
                self.world_mut().resource_mut::<WorldState>().push_chronicle(
                    day,
                    "Yao-King Herald",
                    format!("A colossal 2x2 {boss_name} shook the ground near ({}, {})!", anchor.x, anchor.y),
                );
                format!("A colossal 2x2 [{boss_name}] crashed down at ({}, {})! Strike any of its 4 occupied tiles to duel it!", anchor.x, anchor.y)
            }
        };

        if record {
            self.push_replay(crate::save::ReplayCommand::EcologyPhenomena(act));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Phase 7.5: Chart a timed Overworld phenomenon site (`meteor`, `mirage`, `anomaly`, `mijing`)
    /// so players physically travel there on the Atlas instead of spawning loot from a menu.
    pub fn chart_timed_phenomenon(&mut self, kind: &str) -> Result<String, String> {
        self.chart_timed_phenomenon_inner(kind, true)
    }

    pub(crate) fn chart_timed_phenomenon_inner(&mut self, kind: &str, record: bool) -> Result<String, String> {
        let day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32 + 1;
        if let Some(existing) = self.ecology().timed_sites.iter().find(|t| t.kind == kind && day < t.expires_day) {
            return Ok(format!("SPOTLIGHT:{},{}:{}", existing.x, existing.y, existing.title));
        }
        let (title, tag, biome_id, prov, danger) = match kind {
            "meteor" => ("Heavenfall Star Iron Crater", "heavenfall_crater", "wilds", ClimateProvince::SunderedHeavenfallBadlands, 3),
            "mirage" => ("Wandering Mirage City", "mirage_city", "market_town", ClimateProvince::WesternSaltDesert, 3),
            "anomaly" => ("Sundering Anomaly Rift", "sundering_anomaly", "wilds", ClimateProvince::SunderedHeavenfallBadlands, 4),
            "mijing" => ("Fallen Sovereign Mijing Palace", "mijing_palace", "fallen_immortal_ruins", ClimateProvince::NorthernFrozenPeaks, 4),
            _ => return Err(format!("Unknown timed phenomenon: {kind}")),
        };
        let seed_val = self.seed();
        let (site_id, tx, ty) = {
            let ws = self.world_mut().resource::<WorldState>();
            let w = ws.grid.width().max(20);
            let h = ws.grid.height().max(16);
            let hash = crate::rng::splitmix64(seed_val ^ (day as u64).wrapping_mul(17) ^ kind.bytes().fold(0u64, |a, b| a.wrapping_mul(31).wrapping_add(b as u64)));
            let mut tx = (4 + (hash as i32).rem_euclid((w - 8).max(1))).clamp(2, w - 3);
            let mut ty = (4 + ((hash >> 16) as i32).rem_euclid((h - 8).max(1))).clamp(2, h - 3);
            for off in 0..12 {
                let cx = (tx + off).clamp(2, w - 3);
                let cy = (ty + (off % 5)).clamp(2, h - 3);
                if !ws.sites.iter().any(|s| (s.x - cx).abs().max((s.y - cy).abs()) < 3) {
                    tx = cx;
                    ty = cy;
                    break;
                }
            }
            (ws.sites.len() as u16, tx, ty)
        };
        let expires_day = day + 14;
        {
            let mut ws = self.world_mut().resource_mut::<WorldState>();
            ws.sites.push(crate::world_sim::OverworldSite {
                id: site_id,
                name: title.to_string(),
                kind: crate::world_sim::SiteKind::SecretRealm,
                faction: "beasts".to_string(),
                biome_id: biome_id.to_string(),
                realm_biome: None,
                x: tx,
                y: ty,
                danger,
                prosperity: 50,
                cleared: false,
                active_event: Some(format!("Timed Phenomenon (until Day {expires_day})")),
                snapshot: None,
                discovered: true,
                procedural_tag: Some(tag.to_string()),
                gate_rung_cleared: 0,
                footprint: Vec::new(),
            });
            ws.push_chronicle(day, "Wonder", format!("Rumor pinned: {title} appeared at [{tx},{ty}] until Day {expires_day}!"));
        }
        if let Some(mut intel) = self.world_mut().get_resource_mut::<crate::atlas_intel::AtlasIntelState>() {
            intel.pinpointed_keys.insert(format!("wonder_{tag}"));
        }
        self.world_mut().resource_mut::<EcologyPhenomenaState>().timed_sites.push(TimedPhenomenonSite {
            site_id,
            kind: kind.to_string(),
            title: title.to_string(),
            province: prov,
            x: tx,
            y: ty,
            expires_day,
        });
        if record {
            self.push_replay(crate::save::ReplayCommand::ChartTimedPhenomenon(kind.to_string()));
        }
        let log_msg = format!("Charted {title} at [{tx},{ty}] on the Continental Atlas (active until Day {expires_day}). Travel there on foot to contest it.");
        push_log(self.world_mut(), log_msg);
        Ok(format!("SPOTLIGHT:{tx},{ty}:{title}"))
    }

    /// Grounded herb cross-breeding near a planted Herb Plot / Spirit Crop consuming 2 real herbs.
    pub fn studio_cross_breed_herbs(&mut self) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        let near_plot = self.world().iter_entities().any(|e| {
            e.get::<crate::grid::GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 2)
                && (e.contains::<crate::components::SpiritCrop>()
                    || e.get::<crate::components::PlacedStructure>().is_some_and(|ps| ps.kind == crate::components::BuildKind::HerbPlot))
        });
        if !near_plot {
            return Err("Stand within 2 tiles of a planted Herb Plot or Spirit Crop to cross-breed herbs.".to_string());
        }
        let herbs: Vec<bevy_ecs::entity::Entity> = self
            .world()
            .get::<Inventory>(player)
            .map(|inv| {
                inv.items
                    .iter()
                    .copied()
                    .filter(|&e| {
                        !crate::storage_stacking::item_locked(self.world(), e)
                            && self.world().get::<crate::components::ItemKind>(e).is_some_and(|k| {
                                matches!(k.0.as_str(), "lingzhi" | "frost_lotus" | "blood_ginseng" | "wild_spirit_moss")
                            })
                    })
                    .take(2)
                    .collect()
            })
            .unwrap_or_default();
        if herbs.len() < 2 {
            return Err("Need 2 carried herbs (lingzhi, frost lotus, blood ginseng, or wild spirit moss) to cross-breed.".to_string());
        }
        for he in herbs {
            if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                inv.items.retain(|&x| x != he);
            }
            self.world_mut().despawn(he);
        }
        let herb = self.spawn_item("golden_mutant_spirit_herb", ppos).map_err(|e| format!("{e}"))?;
        self.world_mut().entity_mut(herb).remove::<crate::grid::GridPos>();
        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
            inv.items.push(herb);
        }
        let strains = {
            let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
            eco.mutant_strains_bred += 1;
            eco.mutant_strains_bred
        };
        let msg = format!("Cross-bred 2 herbs into Golden Mutant Spirit Lotus (strain #{strains}).");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Grounded Familiar evolution consuming `1 + stage` real beast cores.
    pub fn studio_evolve_familiar(&mut self) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let cur_stage = self.ecology().mount_familiar.as_ref().map_or(0, |f| f.stage);
        if cur_stage >= 3 {
            return Err("Your bonded Qilin mount has already reached peak Stage 3.".to_string());
        }
        let need = (1 + cur_stage) as usize;
        let cores: Vec<bevy_ecs::entity::Entity> = self
            .world()
            .get::<Inventory>(player)
            .map(|inv| {
                inv.items
                    .iter()
                    .copied()
                    .filter(|&e| {
                        !crate::storage_stacking::item_locked(self.world(), e)
                            && self.world().get::<crate::components::ItemKind>(e).is_some_and(|k| k.0 == "beast_core")
                    })
                    .take(need)
                    .collect()
            })
            .unwrap_or_default();
        if cores.len() < need {
            return Err(format!("Need {need} beast core(s) to hatch or evolve your familiar."));
        }
        for ce in cores {
            if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                inv.items.retain(|&x| x != ce);
            }
            self.world_mut().despawn(ce);
        }
        let res = self.ecology_action(PhenomenaAction::HatchOrEvolveFamiliar);
        if res.is_ok() {
            let fname = self
                .ecology()
                .mount_familiar
                .as_ref()
                .map_or_else(|| "Spirit Qilin".to_string(), |f| f.name.clone());
            crate::world_depth::register_tamed_mount(self.world_mut(), "thunder_qilin", &fname);
        }
        res
    }

    /// Grounded Sentient Flame fusion requiring a real `sentient_beast_flame_seed`.
    pub fn studio_fuse_flame(&mut self) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let seed_e = self
            .world()
            .get::<Inventory>(player)
            .and_then(|inv| {
                inv.items.iter().copied().find(|&e| {
                    !crate::storage_stacking::item_locked(self.world(), e)
                        && self.world().get::<crate::components::ItemKind>(e).is_some_and(|k| k.0 == "sentient_beast_flame_seed")
                })
            })
            .ok_or("Find a sentient beast flame seed inside a Sundering Anomaly Rift first.")?;
        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
            inv.items.retain(|&x| x != seed_e);
        }
        self.world_mut().despawn(seed_e);
        if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
            h.current = (h.current - 10).max(1);
        }
        let catalog = ["Nine Serpent Crimson Lotus Flame", "Void Devouring Nether Bone Fire", "Azure Core Nirvana Flame"];
        let (added_name, total) = {
            let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
            let next = catalog[eco.tamed_flames.len() % catalog.len()].to_string();
            if !eco.tamed_flames.contains(&next) {
                eco.tamed_flames.push(next.clone());
            }
            (next, eco.tamed_flames.len())
        };
        let msg = format!("Endured scorching recoil (-10 HP) and fused {added_name} ({total} flame(s) subdued).");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Nighttime Midnight Ghost Market vendor for disguises, Gu jars, venom brood, and Mirage Silk.
    pub fn studio_buy_ghost_market_ware(&mut self, ware: &str) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        if !is_ghost_market_open_now(self.world()) {
            return Err("The Midnight Ghost Market only opens its hanging lanterns at Night.".to_string());
        }
        let (item_id, cost) = match ware {
            "fox_mask" => ("porcelain_fox_mask", 45u64),
            "gu_jar" => ("hundred_venom_gu_jar", 50u64),
            "venom_larva" => ("venom_insect_larva", 16u64),
            "mirage_silk" => ("face_changing_mirage_silk", 95u64),
            _ => return Err("Unknown Ghost Market ware.".to_string()),
        };
        let paid = self
            .world_mut()
            .get_mut::<Wallet>(player)
            .is_some_and(|mut w| w.pay_copper_value(cost));
        if !paid {
            return Err(format!("Need {cost}c to buy {} at the Ghost Market.", item_id.replace('_', " ")));
        }
        let ppos = self.player_pos().unwrap_or_default();
        let ie = self.spawn_item(item_id, ppos).map_err(|e| format!("{e}"))?;
        self.world_mut().entity_mut(ie).remove::<crate::grid::GridPos>();
        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
            inv.items.push(ie);
        }
        let trades = {
            let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
            eco.ghost_market_trades += 1;
            eco.ghost_market_trades
        };
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_AUCTION_BID);
        let msg = format!("Bought {} (-{cost}c) under the ghost lanterns (deal #{trades}).", item_id.replace('_', " "));
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Select which tamed Heavenly Flame fuels your hearth (stoking jealousy among other flames!).
    pub fn select_active_flame(&mut self, idx: usize) -> Result<String, String> {
        let (fname, jealousy, multi) = {
            let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
            if eco.tamed_flames.is_empty() {
                return Err("Subdue a sentient Heavenly Flame first.".to_string());
            }
            let clamped = idx % eco.tamed_flames.len();
            eco.active_flame_idx = clamped;
            let multi = eco.tamed_flames.len() >= 2;
            if multi {
                eco.flame_jealousy = eco.flame_jealousy.saturating_add(25).min(100);
            }
            (eco.tamed_flames[clamped].clone(), eco.flame_jealousy, multi)
        };
        let msg = if multi {
            format!("Selected [{fname}] as your hearth flame (rival flame jealousy rose to {jealousy}%).")
        } else {
            format!("Selected [{fname}] as your hearth flame.")
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Cook rations with your active Heavenly Flame. Jealous runner-up flames hijack the hearth!
    pub fn cook_with_heavenly_flame(&mut self) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        let (has_flame, hijacked, rival_name) = {
            let eco = self.world().resource::<EcologyPhenomenaState>();
            if eco.tamed_flames.is_empty() {
                return Err("Subdue at least one Heavenly Flame before cooking with spirit fire.".to_string());
            }
            let multi = eco.tamed_flames.len() >= 2;
            let rival_idx = (eco.active_flame_idx + 1) % eco.tamed_flames.len();
            (true, multi && eco.flame_jealousy >= 40, eco.tamed_flames[rival_idx].clone())
        };
        let _ = has_flame;
        let raw_bun = self.world().get::<Inventory>(player).and_then(|inv| {
            inv.items.iter().copied().find(|&e| {
                !crate::storage_stacking::item_locked(self.world(), e)
                    && self.world().get::<crate::components::ItemKind>(e).is_some_and(|k| k.0 == "meat_bun")
                    && !self.world().get::<crate::components::ItemInstance>(e).is_some_and(|i| i.nether_glazed)
            })
        });
        if let Some(be) = raw_bun {
            if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                inv.items.retain(|&x| x != be);
            }
            self.world_mut().despawn(be);
        } else {
            let paid = self.world_mut().get_mut::<Wallet>(player).is_some_and(|mut w| w.pay_copper_value(5));
            if !paid {
                return Err("Carry a meat bun or 5c for hearth rations.".to_string());
            }
        }
        let bun_e = self.spawn_item("meat_bun", ppos).map_err(|e| format!("{e}"))?;
        self.world_mut().entity_mut(bun_e).remove::<crate::grid::GridPos>();
        if hijacked {
            if let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(bun_e) {
                dn.0 = "Screaming Nether-Glazed Bun".to_string();
            }
            if let Some(mut inst) = self.world_mut().get_mut::<crate::components::ItemInstance>(bun_e) {
                inst.nether_glazed = true;
            }
            let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
            eco.flame_jealousy = 0;
            eco.hearth_hijacks += 1;
            let hijacks = eco.hearth_hijacks;
            if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                inv.items.push(bun_e);
            }
            let msg = format!(
                "HEARTH HIJACK #{hijacks}! Jealous [{rival_name}] blasts your bun into a Screaming Nether-Glazed Bun (+35 Qi, belches fire)!"
            );
            push_log(self.world_mut(), msg.clone());
            Ok(msg)
        } else {
            if let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(bun_e) {
                dn.0 = "Flame-Seared Spirit Bun".to_string();
            }
            if let Some(mut qi) = self.world_mut().get_mut::<Qi>(player) {
                qi.current = (qi.current + 15).min(qi.max.max(qi.current + 15));
            }
            let j_now = {
                let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                if eco.tamed_flames.len() >= 2 {
                    eco.flame_jealousy = eco.flame_jealousy.saturating_add(20).min(100);
                }
                eco.flame_jealousy
            };
            if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                inv.items.push(bun_e);
            }
            let msg = format!("Cooked a fragrant Flame-Seared Spirit Bun (+15 Qi, rival jealousy {j_now}%).");
            push_log(self.world_mut(), msg.clone());
            Ok(msg)
        }
    }

    /// Ontological Ghost Market barters using weird non-copper currencies (lifespan, Biaoju merit, shadow mortgage, mirage chalice).
    pub fn ghost_market_weird_barter(&mut self, deal: &str) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or_default();
        let day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32 + 1;
        let is_night = self.world().resource::<GameTime>().time_of_day() == crate::systems::TimeOfDay::Night;
        if !is_night && !self.ecology().ghost_market_open {
            return Err("Ghost Market weird stalls only open at Night or during the full-moon window.".to_string());
        }
        let msg = match deal {
            "lifespan_relic" => {
                if let Some(mut p) = self.world_mut().get_mut::<Persona>(player) {
                    p.age += 3;
                }
                let item_id = if self.content().items.contains_key("tribulation_ward_jade") {
                    "tribulation_ward_jade"
                } else {
                    "high_spirit_stone"
                };
                if let Ok(ie) = self.spawn_item(item_id, ppos) {
                    self.world_mut().entity_mut(ie).remove::<crate::grid::GridPos>();
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(ie);
                    }
                }
                "You shave 3 years off your lifespan and trade them for a spectral ward relic!".to_string()
            }
            "biaoju_merit_mask" => {
                let merit = self.world().resource::<crate::biaoju_caravan::BiaojuState>().tally_merit;
                if merit < 15 {
                    return Err(format!("Need 15 Biaoju tally merit (you hold {merit})."));
                }
                self.world_mut().resource_mut::<crate::biaoju_caravan::BiaojuState>().tally_merit -= 15;
                let item_id = if self.content().items.contains_key("face_changing_mirage_silk") {
                    "face_changing_mirage_silk"
                } else {
                    "porcelain_fox_mask"
                };
                if let Ok(ie) = self.spawn_item(item_id, ppos) {
                    self.world_mut().entity_mut(ie).remove::<crate::grid::GridPos>();
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(ie);
                    }
                }
                "Traded 15 Biaoju Escort Merit for a sheet of Face-Changing Mirage Silk!".to_string()
            }
            "mortgage_shadow" => {
                self.world_mut().resource_mut::<EcologyPhenomenaState>().shadow_mortgaged_until_day = day + 7;
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.receive_copper_value(180);
                }
                "You pawn your shadow under the ghost lanterns (+180c, +20 stealth for 7 days, avoid Orthodox Heart-Mirrors!)".to_string()
            }
            "mirage_chalice" => {
                let paid = self.world_mut().get_mut::<Wallet>(player).is_some_and(|mut w| w.pay_copper_value(25));
                if !paid {
                    return Err("Need 25c to buy a Mirage-Forged Jade Chalice.".to_string());
                }
                let chalice_id = if self.content().items.contains_key("spirit_jade_pendant") {
                    "spirit_jade_pendant"
                } else if self.content().items.contains_key("jade_talisman") {
                    "jade_talisman"
                } else {
                    "spirit_stone"
                };
                let ch = self.spawn_item(chalice_id, ppos).map_err(|e| format!("{e}"))?;
                self.world_mut().entity_mut(ch).remove::<crate::grid::GridPos>();
                if let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(ch) {
                    dn.0 = "Mirage-Forged Jade Chalice".to_string();
                }
                if let Some(mut inst) = self.world_mut().get_mut::<crate::components::ItemInstance>(ch) {
                    inst.mirage_expires_day = Some(day + 1);
                }
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                    inv.items.push(ch);
                }
                "Bought a Mirage-Forged Jade Chalice (-25c). Flip it to mortals before dawn or watch it turn to sand!".to_string()
            }
            _ => return Err(format!("Unknown Ghost Market ontological deal: {deal}")),
        };
        self.world_mut().resource_mut::<EcologyPhenomenaState>().ghost_market_trades += 1;
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_AUCTION_BID);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
