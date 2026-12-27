//! Phase 2.6 (`v0.5.30`): Regional Minor Factions across all 6 Climate Provinces,
//! canonical faction heraldic colors, Fog-of-Intel faction visibility rules, and
//! deterministic terrain-hugging geodesic territory borders.

use crate::content::{ContentRegistry, FactionGoal};
use crate::rng::{SimRng, streams};
use crate::world_sim::{BackgroundNpc, ChronicleEntry, FactionState, OverworldSite, SiteKind};
use crate::worldgen::{
    ClimateProvince, ContinentSize, OverworldGrid, OverworldTerrain, RoadPathScratch,
    WorldGenDensity, carve_overworld_road,
};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

/// Static lore template for a regional minor faction anchored to one of the 6 Climate Provinces.
#[derive(Debug, Clone, Copy)]
pub struct MinorFactionTemplate {
    pub id: &'static str,
    pub name: &'static str,
    pub province: ClimateProvince,
    pub goal: FactionGoal,
    pub hq_kind: SiteKind,
    pub hq_name: &'static str,
    pub hq_biome: &'static str,
    pub satellite_name: Option<&'static str>,
    pub base_power: i32,
    pub base_wealth: i32,
    pub color: [u8; 3],
}

/// 24 regional minor factions (4 per `ClimateProvince`): sects, clans, trade leagues, abbeys,
/// oasis/harbor syndicates, and provincial outlaws.
pub const MINOR_FACTIONS: &[MinorFactionTemplate] = &[
    // --- CentralJadePlains ---
    MinorFactionTemplate {
        id: "minor_jade_sword_clan",
        name: "Lin River-Sword Clan",
        province: ClimateProvince::CentralJadePlains,
        goal: FactionGoal::RighteousOrder,
        hq_kind: SiteKind::Sect,
        hq_name: "Lin Clan Sword Manor",
        hq_biome: "azure_cloud_sect",
        satellite_name: Some("Jade-Ford Market"),
        base_power: 42,
        base_wealth: 62,
        color: [96, 206, 178],
    },
    MinorFactionTemplate {
        id: "minor_lotus_escort_league",
        name: "Jinling River-Escort League",
        province: ClimateProvince::CentralJadePlains,
        goal: FactionGoal::WealthAndTrade,
        hq_kind: SiteKind::MarketTown,
        hq_name: "Lotus-Barge Wharf",
        hq_biome: "market_town",
        satellite_name: Some("Reed-Lantern Crossing"),
        base_power: 36,
        base_wealth: 74,
        color: [120, 214, 152],
    },
    MinorFactionTemplate {
        id: "minor_bamboo_hermitage",
        name: "Seven-Cup Bamboo Hermitage",
        province: ClimateProvince::CentralJadePlains,
        goal: FactionGoal::SecludedDao,
        hq_kind: SiteKind::Sect,
        hq_name: "Seven-Cup Hermitage",
        hq_biome: "misty_bamboo_forest",
        satellite_name: None,
        base_power: 38,
        base_wealth: 44,
        color: [148, 218, 126],
    },
    MinorFactionTemplate {
        id: "minor_black_reed_brigands",
        name: "Black-Reed Marsh Outlaws",
        province: ClimateProvince::CentralJadePlains,
        goal: FactionGoal::Plunder,
        hq_kind: SiteKind::BanditFortress,
        hq_name: "Black-Reed Stockade",
        hq_biome: "black_wind_stronghold",
        satellite_name: None,
        base_power: 31,
        base_wealth: 36,
        color: [196, 98, 92],
    },
    // --- NorthernFrozenPeaks ---
    MinorFactionTemplate {
        id: "minor_frost_bell_pavilion",
        name: "Frost-Bell Sword Pavilion",
        province: ClimateProvince::NorthernFrozenPeaks,
        goal: FactionGoal::RighteousOrder,
        hq_kind: SiteKind::Sect,
        hq_name: "Frost-Bell Peak",
        hq_biome: "azure_cloud_sect",
        satellite_name: Some("Rime-Pine Village"),
        base_power: 46,
        base_wealth: 54,
        color: [132, 206, 246],
    },
    MinorFactionTemplate {
        id: "minor_white_wolf_clan",
        name: "White-Wolf Iron Banner Clan",
        province: ClimateProvince::NorthernFrozenPeaks,
        goal: FactionGoal::Dominate,
        hq_kind: SiteKind::Sect,
        hq_name: "White-Wolf Bastion",
        hq_biome: "black_wind_stronghold",
        satellite_name: Some("Fur-Traders' Post"),
        base_power: 44,
        base_wealth: 52,
        color: [176, 186, 216],
    },
    MinorFactionTemplate {
        id: "minor_snow_lotus_abbey",
        name: "Snow-Lotus Pure Abbey",
        province: ClimateProvince::NorthernFrozenPeaks,
        goal: FactionGoal::SecludedDao,
        hq_kind: SiteKind::Sect,
        hq_name: "Snow-Lotus Abbey",
        hq_biome: "weeping_jade_caverns",
        satellite_name: None,
        base_power: 39,
        base_wealth: 46,
        color: [204, 224, 244],
    },
    MinorFactionTemplate {
        id: "minor_rime_skull_raiders",
        name: "Rime-Skull Glacier Raiders",
        province: ClimateProvince::NorthernFrozenPeaks,
        goal: FactionGoal::Plunder,
        hq_kind: SiteKind::BanditFortress,
        hq_name: "Rime-Skull Stronghold",
        hq_biome: "black_wind_stronghold",
        satellite_name: None,
        base_power: 34,
        base_wealth: 35,
        color: [174, 108, 152],
    },
    // --- WesternSaltDesert ---
    MinorFactionTemplate {
        id: "minor_mirage_saber_sect",
        name: "Mirage-Moon Saber Sect",
        province: ClimateProvince::WesternSaltDesert,
        goal: FactionGoal::Dominate,
        hq_kind: SiteKind::Sect,
        hq_name: "Mirage-Moon Citadel",
        hq_biome: "black_wind_stronghold",
        satellite_name: Some("Salt-Well Oasis"),
        base_power: 45,
        base_wealth: 55,
        color: [232, 162, 74],
    },
    MinorFactionTemplate {
        id: "minor_crimson_oasis_guild",
        name: "Crimson-Camel Oasis League",
        province: ClimateProvince::WesternSaltDesert,
        goal: FactionGoal::WealthAndTrade,
        hq_kind: SiteKind::MarketTown,
        hq_name: "Crimson-Camel Bazaar",
        hq_biome: "market_town",
        satellite_name: Some("Tamarisk Caravanserai"),
        base_power: 37,
        base_wealth: 78,
        color: [238, 198, 92],
    },
    MinorFactionTemplate {
        id: "minor_sun_anvil_clan",
        name: "Sun-Bone Furnace Clan",
        province: ClimateProvince::WesternSaltDesert,
        goal: FactionGoal::SecludedDao,
        hq_kind: SiteKind::Sect,
        hq_name: "Sun-Bone Kiln Hall",
        hq_biome: "fallen_immortal_ruins",
        satellite_name: None,
        base_power: 40,
        base_wealth: 58,
        color: [222, 128, 76],
    },
    MinorFactionTemplate {
        id: "minor_sand_scorpion_corsairs",
        name: "Sand-Scorpion Dune Raiders",
        province: ClimateProvince::WesternSaltDesert,
        goal: FactionGoal::Plunder,
        hq_kind: SiteKind::BanditFortress,
        hq_name: "Scorpion-Rock Keep",
        hq_biome: "black_wind_stronghold",
        satellite_name: None,
        base_power: 35,
        base_wealth: 40,
        color: [198, 86, 62],
    },
    // --- SouthernMiasmaRainforest ---
    MinorFactionTemplate {
        id: "minor_five_venom_covenant",
        name: "Five-Venom Gu Covenant",
        province: ClimateProvince::SouthernMiasmaRainforest,
        goal: FactionGoal::Dominate,
        hq_kind: SiteKind::Sect,
        hq_name: "Five-Venom Cauldron Ridge",
        hq_biome: "misty_bamboo_forest",
        satellite_name: Some("Miasma-Bridge Market"),
        base_power: 46,
        base_wealth: 52,
        color: [162, 92, 212],
    },
    MinorFactionTemplate {
        id: "minor_cloud_tea_clan",
        name: "Cloud-Terrace Herbalist Clan",
        province: ClimateProvince::SouthernMiasmaRainforest,
        goal: FactionGoal::WealthAndTrade,
        hq_kind: SiteKind::MarketTown,
        hq_name: "Cloud-Tea Terrace",
        hq_biome: "market_town",
        satellite_name: Some("Orchid-Mist Hamlet"),
        base_power: 35,
        base_wealth: 72,
        color: [94, 188, 128],
    },
    MinorFactionTemplate {
        id: "minor_vine_totem_valley",
        name: "Emerald-Vine Shaman Valley",
        province: ClimateProvince::SouthernMiasmaRainforest,
        goal: FactionGoal::SecludedDao,
        hq_kind: SiteKind::Sect,
        hq_name: "Vine-Totem Sanctuary",
        hq_biome: "misty_bamboo_forest",
        satellite_name: None,
        base_power: 38,
        base_wealth: 45,
        color: [86, 174, 148],
    },
    MinorFactionTemplate {
        id: "minor_blood_orchid_cult",
        name: "Blood-Orchid Swamp Cult",
        province: ClimateProvince::SouthernMiasmaRainforest,
        goal: FactionGoal::Plunder,
        hq_kind: SiteKind::BanditFortress,
        hq_name: "Blood-Orchid Altar",
        hq_biome: "weeping_jade_caverns",
        satellite_name: None,
        base_power: 34,
        base_wealth: 38,
        color: [212, 74, 146],
    },
    // --- SunderedHeavenfallBadlands ---
    MinorFactionTemplate {
        id: "minor_cinder_anvil_hall",
        name: "Cinder-Anvil Sword Forgers",
        province: ClimateProvince::SunderedHeavenfallBadlands,
        goal: FactionGoal::RighteousOrder,
        hq_kind: SiteKind::Sect,
        hq_name: "Cinder-Anvil Forge Peak",
        hq_biome: "fallen_immortal_ruins",
        satellite_name: Some("Slag-Gate Market"),
        base_power: 45,
        base_wealth: 64,
        color: [236, 118, 66],
    },
    MinorFactionTemplate {
        id: "minor_thunder_scar_cliff",
        name: "Thunder-Scar Canyon Sect",
        province: ClimateProvince::SunderedHeavenfallBadlands,
        goal: FactionGoal::SecludedDao,
        hq_kind: SiteKind::Sect,
        hq_name: "Thunder-Scar Spire",
        hq_biome: "fallen_immortal_ruins",
        satellite_name: None,
        base_power: 43,
        base_wealth: 48,
        color: [212, 168, 232],
    },
    MinorFactionTemplate {
        id: "minor_star_iron_syndicate",
        name: "Star-Iron Crater Syndicate",
        province: ClimateProvince::SunderedHeavenfallBadlands,
        goal: FactionGoal::WealthAndTrade,
        hq_kind: SiteKind::MarketTown,
        hq_name: "Star-Crater Exchange",
        hq_biome: "market_town",
        satellite_name: Some("Meteor-Dust Camp"),
        base_power: 36,
        base_wealth: 76,
        color: [216, 186, 116],
    },
    MinorFactionTemplate {
        id: "minor_ashen_bone_marauders",
        name: "Ashen-Bone Badland Marauders",
        province: ClimateProvince::SunderedHeavenfallBadlands,
        goal: FactionGoal::Plunder,
        hq_kind: SiteKind::BanditFortress,
        hq_name: "Ashen-Bone Gorge",
        hq_biome: "black_wind_stronghold",
        satellite_name: None,
        base_power: 36,
        base_wealth: 38,
        color: [188, 64, 72],
    },
    // --- EasternDragonSea ---
    MinorFactionTemplate {
        id: "minor_tide_pearl_syndicate",
        name: "Tide-Breaker Pearl Syndicate",
        province: ClimateProvince::EasternDragonSea,
        goal: FactionGoal::WealthAndTrade,
        hq_kind: SiteKind::MarketTown,
        hq_name: "Dragon-Pearl Harbor",
        hq_biome: "market_town",
        satellite_name: Some("Salt-Spray Fishing Cove"),
        base_power: 40,
        base_wealth: 80,
        color: [78, 198, 212],
    },
    MinorFactionTemplate {
        id: "minor_driftwood_sword_isle",
        name: "Driftwood Sword Archipelago",
        province: ClimateProvince::EasternDragonSea,
        goal: FactionGoal::RighteousOrder,
        hq_kind: SiteKind::Sect,
        hq_name: "Driftwood Sword Cliff",
        hq_biome: "river_village",
        satellite_name: None,
        base_power: 44,
        base_wealth: 54,
        color: [92, 162, 232],
    },
    MinorFactionTemplate {
        id: "minor_coral_bell_temple",
        name: "Coral-Bell Sea Monastery",
        province: ClimateProvince::EasternDragonSea,
        goal: FactionGoal::SecludedDao,
        hq_kind: SiteKind::Sect,
        hq_name: "Coral-Bell Cloister",
        hq_biome: "azure_cloud_sect",
        satellite_name: None,
        base_power: 38,
        base_wealth: 48,
        color: [236, 146, 168],
    },
    MinorFactionTemplate {
        id: "minor_black_fin_corsairs",
        name: "Black-Fin Sea Corsairs",
        province: ClimateProvince::EasternDragonSea,
        goal: FactionGoal::Plunder,
        hq_kind: SiteKind::BanditFortress,
        hq_name: "Black-Fin Cove Fort",
        hq_biome: "black_wind_stronghold",
        satellite_name: None,
        base_power: 35,
        base_wealth: 44,
        color: [148, 86, 142],
    },
];

pub fn minor_template(fid: &str) -> Option<&'static MinorFactionTemplate> {
    MINOR_FACTIONS.iter().find(|t| t.id == fid)
}

/// Canonical heraldic RGB used consistently by the Atlas map, faction legend, and inspector cards.
pub fn faction_heraldic_rgb(fid: &str) -> [u8; 3] {
    const CUSTOM_PALETTE: [[u8; 3]; 24] = [
        [92, 198, 214],
        [228, 152, 74],
        [168, 118, 232],
        [112, 214, 146],
        [232, 108, 148],
        [218, 206, 98],
        [102, 156, 238],
        [196, 128, 92],
        [144, 212, 186],
        [212, 92, 196],
        [176, 196, 86],
        [122, 134, 224],
        [236, 136, 112],
        [84, 186, 168],
        [226, 178, 134],
        [152, 168, 236],
        [198, 102, 128],
        [126, 218, 196],
        [208, 146, 218],
        [182, 216, 126],
        [242, 164, 92],
        [116, 182, 218],
        [186, 118, 166],
        [148, 204, 148],
    ];
    match fid {
        "azure_cloud_sect" => [72u8, 158, 232],
        "golden_bell_monastery" => [240, 194, 72],
        "beggars_sect" => [156, 196, 92],
        "black_wind_bandits" => [212, 72, 76],
        "mortal_imperial_court" | "orthodox_court" => [178, 112, 224],
        "emerald_market" => [74, 194, 132],
        "willow_ford" | "jianghu" => [206, 156, 84],
        "censorate_clique" => [114, 188, 228],
        "void_rebel_host" | "undead" => [168, 82, 146],
        "beasts" => [124, 174, 78],
        "player_sect" => [64, 218, 196],
        other => {
            if let Some(tpl) = minor_template(other) {
                return tpl.color;
            }
            if let Some(itpl) = crate::heaven_court_depth::immortal_clan_template(other) {
                return itpl.color;
            }
            if let Some(etpl) = crate::non_human_world::enclave_template(other) {
                return etpl.color;
            }
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            for b in other.bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(0x1000_0000_01b3);
            }
            CUSTOM_PALETTE[(h as usize) % CUSTOM_PALETTE.len()]
        }
    }
}

pub fn is_political_faction(fid: &str) -> bool {
    !fid.is_empty() && !matches!(fid, "beasts" | "undead" | "jianghu")
}

pub fn is_regional_minor_faction(fid: &str) -> bool {
    fid.starts_with("minor_")
}

pub fn is_custom_sect_faction(fid: &str) -> bool {
    fid.starts_with("custom_")
}

/// Core Great Powers (+ player's own sect + player-authored Stage-5 custom sects) display rough
/// borders from Turn 1. Bandit strongholds & Regional Minor Factions remain hidden until charted.
pub fn is_great_power_faction(fid: &str, player_fac: &str) -> bool {
    if !is_political_faction(fid) {
        return false;
    }
    if fid.starts_with("imm_clan_") {
        return true;
    }
    if fid == "player_sect" || (!player_fac.is_empty() && fid == player_fac) {
        return true;
    }
    if is_regional_minor_faction(fid)
        || crate::non_human_world::is_non_human_enclave_faction(fid)
        || fid == "black_wind_bandits"
    {
        return false;
    }
    true
}

pub fn faction_tier_label(fid: &str) -> &'static str {
    if fid == "player_sect" {
        "Player Sect"
    } else if fid.starts_with("imm_clan_") {
        "Immortal Clan"
    } else if is_custom_sect_faction(fid) {
        "Custom Sect"
    } else if is_regional_minor_faction(fid) {
        "Regional Power"
    } else {
        "Great Power"
    }
}

/// Isolated-RNG worldgen pass placing smaller regional minor factions across all 6 Climate
/// Provinces without perturbing base site generation or `streams::MAPGEN`.
pub fn place_regional_minor_faction_sites(
    seed: u64,
    grid: &mut OverworldGrid,
    sites: &mut Vec<OverworldSite>,
    reg: &ContentRegistry,
    size: ContinentSize,
    density: WorldGenDensity,
) {
    let (w, h) = (grid.width(), grid.height());
    if w < 18 || h < 14 {
        return;
    }
    let mut rng = SimRng::derive(seed, streams::WORLD_SIM + 773);
    let clamped = density.clamped();
    let per_prov_base: usize = match size {
        ContinentSize::Compact => 1,
        ContinentSize::Continental => 2,
        ContinentSize::Grand => 3,
        ContinentSize::Mythic => 4,
    };
    let min_floor: usize = match size {
        ContinentSize::Compact => 8,
        ContinentSize::Continental => 12,
        ContinentSize::Grand => 18,
        ContinentSize::Mythic => 24,
    };
    let total_target = ((per_prov_base * 6 * clamped.settlement_pct as usize) / 100)
        .max(min_floor)
        .min(MINOR_FACTIONS.len());
    let max_per_prov = total_target.div_ceil(6).clamp(2, 4);
    let min_spacing: i32 = match size {
        ContinentSize::Compact => 5,
        ContinentSize::Continental => 6,
        ContinentSize::Grand | ContinentSize::Mythic => 7,
    };

    // Build deterministic candidate cells per province.
    let mut prov_cells: BTreeMap<ClimateProvince, Vec<(i32, i32)>> = BTreeMap::new();
    let stride = if w >= 240 { 3 } else if w >= 120 { 2 } else { 1 };
    let mut y = 3;
    while y < h - 3 {
        let mut x = 3;
        while x < w - 3 {
            if grid.get(x, y).walkable_on_foot() {
                prov_cells.entry(grid.province_at(x, y)).or_default().push((x, y));
            }
            x += stride;
        }
        y += stride;
    }

    // Round-robin provinces so every biome receives balanced regional presence.
    let mut selected: Vec<&'static MinorFactionTemplate> = Vec::new();
    for slot in 0..max_per_prov {
        for &prov in &ClimateProvince::ALL {
            if selected.len() >= total_target {
                break;
            }
            let matching: Vec<&'static MinorFactionTemplate> =
                MINOR_FACTIONS.iter().filter(|t| t.province == prov).collect();
            if let Some(&tpl) = matching.get(slot) {
                selected.push(tpl);
            }
        }
    }

    let mut scratch = RoadPathScratch::new(w, h);
    let fallback_biome = reg.biomes.values().next().map(|b| b.id.clone()).unwrap_or_default();
    let force_satellites = clamped.settlement_pct >= 150 || size != ContinentSize::Compact;

    for tpl in selected {
        let Some(cells) = prov_cells.get(&tpl.province) else {
            continue;
        };
        if cells.is_empty() {
            continue;
        }
        let mut placed: Option<(i32, i32)> = None;
        for _ in 0..70 {
            let idx = rng.below(cells.len() as u32) as usize;
            let (cx, cy) = cells[idx];
            if sites.iter().all(|s| (cx - s.x).abs().max((cy - s.y).abs()) >= min_spacing) {
                placed = Some((cx, cy));
                break;
            }
        }
        if placed.is_none() {
            for _ in 0..50 {
                let idx = rng.below(cells.len() as u32) as usize;
                let (cx, cy) = cells[idx];
                if sites.iter().all(|s| (cx - s.x).abs().max((cy - s.y).abs()) >= 3) {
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
            .get(tpl.hq_biome)
            .or_else(|| reg.biomes.get(tpl.province.local_biome_id()))
            .map_or_else(|| fallback_biome.clone(), |b| b.id.clone());
        let danger: u8 = match tpl.province {
            ClimateProvince::CentralJadePlains => 2,
            ClimateProvince::NorthernFrozenPeaks | ClimateProvince::WesternSaltDesert => 3,
            ClimateProvince::SouthernMiasmaRainforest | ClimateProvince::EasternDragonSea => 3,
            ClimateProvince::SunderedHeavenfallBadlands => 4,
        } + u8::from(tpl.hq_kind == SiteKind::BanditFortress);
        let hq_id = sites.len() as u16;
        sites.push(OverworldSite {
            id: hq_id,
            name: tpl.hq_name.to_string(),
            kind: tpl.hq_kind,
            faction: tpl.id.to_string(),
            biome_id: biome_id.clone(),
            realm_biome: None,
            x: hx,
            y: hy,
            danger,
            prosperity: (42 + tpl.base_wealth / 3).clamp(35, 78),
            cleared: false,
            active_event: None,
            snapshot: None,
            discovered: tpl.hq_kind != SiteKind::BanditFortress,
            procedural_tag: Some("regional_minor_hq".to_string()),
            gate_rung_cleared: 0,
            footprint: Vec::new(),
        });

        // Optional satellite market/village linked by road to the minor faction HQ.
        if let Some(sat_name) = tpl.satellite_name
            && (force_satellites || rng.chance(60))
        {
            let mut sat_pos: Option<(i32, i32)> = None;
            for _ in 0..45 {
                let dx = rng.range_inclusive(-10, 10);
                let dy = rng.range_inclusive(-10, 10);
                if dx.abs().max(dy.abs()) < 4 {
                    continue;
                }
                let (sx, sy) = (hx + dx, hy + dy);
                if sx <= 3 || sy <= 3 || sx >= w - 4 || sy >= h - 4 {
                    continue;
                }
                if !grid.get(sx, sy).walkable_on_foot() {
                    continue;
                }
                if sites.iter().all(|s| (sx - s.x).abs().max((sy - s.y).abs()) >= 4) {
                    sat_pos = Some((sx, sy));
                    break;
                }
            }
            if let Some((sx, sy)) = sat_pos {
                let sat_id = sites.len() as u16;
                let sat_kind = if sat_name.contains("Market") || sat_name.contains("Oasis") || sat_name.contains("Cove") {
                    SiteKind::MarketTown
                } else {
                    SiteKind::Village
                };
                sites.push(OverworldSite {
                    id: sat_id,
                    name: sat_name.to_string(),
                    kind: sat_kind,
                    faction: tpl.id.to_string(),
                    biome_id,
                    realm_biome: None,
                    x: sx,
                    y: sy,
                    danger: (danger - 1).max(1),
                    prosperity: (44 + tpl.base_wealth / 4).clamp(36, 72),
                    cleared: false,
                    active_event: None,
                    snapshot: None,
                    discovered: false,
                    procedural_tag: Some("regional_minor_satellite".to_string()),
                    gate_rung_cleared: 0,
                    footprint: Vec::new(),
                });
                carve_overworld_road(grid, (hx, hy), (sx, sy), &mut scratch);
            }
        }
    }

    stitch_regional_minor_roads(grid, sites);

    // Extra provincial branch hamlets at very high settlement density (>= 150%) so worlds feel truly crowded.
    if clamped.settlement_pct >= 150 {
        let extra = ((clamped.settlement_pct as usize - 140) / 10).clamp(1, 8);
        let suffixes = ["Watchtower", "Tea-Post", "Ferry-Hamlet", "Outpost", "Shrine-Village", "Timber-Camp"];
        let mut added = 0usize;
        let present_minor: Vec<&'static MinorFactionTemplate> = MINOR_FACTIONS
            .iter()
            .filter(|t| sites.iter().any(|s| s.faction == t.id))
            .collect();
        if !present_minor.is_empty() {
            for tries in 0..(extra * 40) {
                if added >= extra {
                    break;
                }
                let tpl = present_minor[(tries + rng.below(present_minor.len() as u32) as usize) % present_minor.len()];
                let Some(cells) = prov_cells.get(&tpl.province) else { continue };
                if cells.is_empty() { continue; }
                let (cx, cy) = cells[rng.below(cells.len() as u32) as usize];
                if sites.iter().any(|s| (cx - s.x).abs().max((cy - s.y).abs()) < 4) {
                    continue;
                }
                let sid = sites.len() as u16;
                let short_name = tpl.name.split_whitespace().next().unwrap_or("Frontier");
                let suffix = suffixes[(added + rng.below(suffixes.len() as u32) as usize) % suffixes.len()];
                let biome_id = reg
                    .biomes
                    .get(tpl.province.local_biome_id())
                    .map_or_else(|| fallback_biome.clone(), |b| b.id.clone());
                sites.push(OverworldSite {
                    id: sid,
                    name: format!("{short_name} {suffix}"),
                    kind: SiteKind::Village,
                    faction: tpl.id.to_string(),
                    biome_id,
                    realm_biome: None,
                    x: cx,
                    y: cy,
                    danger: 2,
                    prosperity: 42,
                    cleared: false,
                    active_event: None,
                    snapshot: None,
                    discovered: true,
                    procedural_tag: Some("regional_minor_outpost".to_string()),
                    gate_rung_cleared: 0,
                    footprint: Vec::new(),
                });
                added += 1;
            }
        }
    }
}

/// Register every spawned `minor_*` regional faction into `factions`, spawn 1 living cultivator
/// per faction, and weave lightweight pre-game frontier border clashes on an isolated RNG stream.
pub fn register_regional_minor_factions(
    seed: u64,
    history_years: u32,
    reg: &ContentRegistry,
    grid: &OverworldGrid,
    sites: &mut [OverworldSite],
    factions: &mut BTreeMap<String, FactionState>,
    npcs: &mut Vec<BackgroundNpc>,
    next_npc_id: &mut u64,
    chronicles: &mut Vec<ChronicleEntry>,
) {
    let mut rng = SimRng::derive(seed, streams::WORLD_SIM + 779);
    let present_ids: BTreeSet<String> = sites
        .iter()
        .filter(|s| is_regional_minor_faction(&s.faction))
        .map(|s| s.faction.clone())
        .collect();
    if present_ids.is_empty() {
        return;
    }

    let pool = reg.name_pools.get("jianghu_person");
    let mortal_realms: Vec<_> = reg
        .realm_ladder()
        .into_iter()
        .filter(|r| r.tier == crate::content::Tier::Mortal)
        .collect();

    for fid in &present_ids {
        let Some(tpl) = minor_template(fid) else { continue };
        let power = (tpl.base_power + rng.range_inclusive(-5, 9)).max(24);
        let wealth = (tpl.base_wealth + rng.range_inclusive(-8, 12)).max(25);
        factions.entry(fid.clone()).or_insert_with(|| FactionState {
            id: fid.clone(),
            name: tpl.name.to_string(),
            goal: tpl.goal,
            power,
            wealth,
            grudges: BTreeMap::new(),
            wars: BTreeSet::new(),
        });
        if let Some(hq) = sites.iter().find(|s| s.faction == *fid) {
            let name = pool.map_or_else(|| format!("{} Elder", tpl.name), |p| crate::names::generate(p, &mut rng));
            let max_idx = mortal_realms.len().saturating_sub(1).min(3);
            let realm_idx = rng.range_inclusive(1, max_idx.max(1) as i32) as usize;
            let lifespan = mortal_realms.get(realm_idx).map_or(90, |r| r.lifespan);
            let age = rng.range_inclusive(22, (lifespan * 3 / 4).max(26) as i32) as u32;
            npcs.push(BackgroundNpc {
                id: *next_npc_id,
                name,
                faction: fid.clone(),
                site_id: hq.id,
                realm_idx,
                age,
                lifespan,
                spouse: None,
                children: Vec::new(),
                rival: None,
                alive: true,
                titles: vec![format!("{} Representative", tpl.name)],
            });
            *next_npc_id += 1;
        }
    }

    // Seed local provincial grudges between opposing-goal neighbors.
    let present_tpls: Vec<&'static MinorFactionTemplate> = MINOR_FACTIONS
        .iter()
        .filter(|t| present_ids.contains(t.id))
        .collect();
    for i in 0..present_tpls.len() {
        for j in (i + 1)..present_tpls.len() {
            let a = present_tpls[i];
            let b = present_tpls[j];
            if a.province != b.province {
                continue;
            }
            let clash = (matches!(a.goal, FactionGoal::RighteousOrder | FactionGoal::WealthAndTrade)
                && matches!(b.goal, FactionGoal::Plunder | FactionGoal::Dominate))
                || (matches!(b.goal, FactionGoal::RighteousOrder | FactionGoal::WealthAndTrade)
                    && matches!(a.goal, FactionGoal::Plunder | FactionGoal::Dominate));
            if clash {
                let g = rng.range_inclusive(38, 52);
                if let Some(fa) = factions.get_mut(a.id) {
                    fa.grudges.insert(b.id.to_string(), g);
                }
                if let Some(fb) = factions.get_mut(b.id) {
                    fb.grudges.insert(a.id.to_string(), g);
                }
            }
        }
    }

    // Historical frontier border clashes (only shifts outlying satellite towns, keeping HQs intact).
    if history_years >= 100 {
        let clashes = (history_years / 100).clamp(1, 5);
        for c_idx in 0..clashes {
            let candidates: Vec<usize> = sites
                .iter()
                .enumerate()
                .filter(|(_, s)| {
                    is_regional_minor_faction(&s.faction)
                        && matches!(s.kind, SiteKind::Village | SiteKind::MarketTown)
                        && s.procedural_tag.as_deref() == Some("regional_minor_satellite")
                })
                .map(|(i, _)| i)
                .collect();
            if candidates.is_empty() {
                break;
            }
            let s_idx = candidates[rng.below(candidates.len() as u32) as usize];
            let (sx, sy, old_fac, sname) = {
                let s = &sites[s_idx];
                (s.x, s.y, s.faction.clone(), s.name.clone())
            };
            let sprov = grid.province_at(sx, sy);
            // Look for a stronger political neighbor within 32 tiles.
            let neighbor = sites
                .iter()
                .filter(|o| {
                    o.faction != old_fac
                        && is_political_faction(&o.faction)
                        && (o.x - sx).abs().max((o.y - sy).abs()) <= 32
                        && (grid.province_at(o.x, o.y) == sprov || !is_regional_minor_faction(&o.faction))
                })
                .max_by_key(|o| factions.get(&o.faction).map_or(0, |f| f.power))
                .map(|o| o.faction.clone());
            if let Some(att) = neighbor {
                let att_pwr = factions.get(&att).map_or(0, |f| f.power);
                let def_pwr = factions.get(&old_fac).map_or(0, |f| f.power);
                if att_pwr >= def_pwr + 6 {
                    sites[s_idx].faction = att.clone();
                    let yr = ((c_idx + 1) * history_years / (clashes + 1)).max(10);
                    let att_name = factions.get(&att).map_or(att.as_str(), |f| f.name.as_str()).to_string();
                    let def_name = factions.get(&old_fac).map_or(old_fac.as_str(), |f| f.name.as_str()).to_string();
                    chronicles.push(ChronicleEntry {
                        day: 1,
                        category: format!("Yr {yr}"),
                        text: format!("{att_name} wrested frontier town {sname} from {def_name}."),
                    });
                }
            }
        }
    }
}

/// Idempotent Cross-Border Regional Road Web Pass: stitches every lawful minor HQ into up to two
/// external lawful settlements over land (`DeepWater` impassable), skipping links already connected
/// via `OverworldTerrain::Road`. Returns `true` iff any terrain cell changed.
pub fn stitch_regional_minor_roads(grid: &mut OverworldGrid, sites: &[OverworldSite]) -> bool {
    let (w, h) = (grid.width(), grid.height());
    if w <= 0 || h <= 0 {
        return false;
    }
    let mut scratch = RoadPathScratch::new(w, h);
    let max_link = (w.max(h) * 50 / 100).max(65);
    let second_link = (w.max(h) * 28 / 100).max(38);
    let lawful_hqs: Vec<(u16, String, i32, i32)> = sites
        .iter()
        .filter(|s| s.procedural_tag.as_deref() == Some("regional_minor_hq") && s.kind != SiteKind::BanditFortress)
        .map(|s| (s.id, s.faction.clone(), s.x, s.y))
        .collect();
    let mut changed = false;
    for (hq_id, hfac, hx, hy) in lawful_hqs {
        let hprov = grid.province_at(hx, hy);
        let h_is_sea = hprov == ClimateProvince::EasternDragonSea;
        let primary = sites
            .iter()
            .filter(|s| {
                s.id != hq_id
                    && s.faction != hfac
                    && !matches!(s.kind, SiteKind::BanditFortress | SiteKind::SecretRealm)
            })
            .map(|s| {
                let manhattan = (s.x - hx).abs() + (s.y - hy).abs();
                let s_is_sea = grid.province_at(s.x, s.y) == ClimateProvince::EasternDragonSea;
                let sea_pen = if h_is_sea != s_is_sea { 55 } else { 0 };
                (manhattan + sea_pen, manhattan, s.x, s.y, s.faction.as_str())
            })
            .filter(|(_, m, _, _, _)| *m <= max_link)
            .min_by_key(|(score, _, _, _, _)| *score);
        if let Some((_, _, p1x, p1y, p1_fac)) = primary {
            let p1_fac = p1_fac.to_string();
            let p1_dx = p1x - hx;
            let p1_dy = p1y - hy;
            if !crate::worldgen::is_road_connected_in_box(grid, (hx, hy), (p1x, p1y), 45) {
                changed |= crate::worldgen::carve_land_road(grid, (hx, hy), (p1x, p1y), &mut scratch);
            }

            if let Some((_, _, p2x, p2y)) = sites
                .iter()
                .filter(|s| {
                    s.id != hq_id
                        && s.faction != hfac
                        && s.faction != p1_fac
                        && !matches!(s.kind, SiteKind::BanditFortress | SiteKind::SecretRealm)
                })
                .filter(|s| {
                    let sdx = s.x - hx;
                    let sdy = s.y - hy;
                    let dot = p1_dx * sdx + p1_dy * sdy;
                    let sep = (s.x - p1x).abs() + (s.y - p1y).abs();
                    dot <= 0 || sep >= 14
                })
                .map(|s| {
                    let manhattan = (s.x - hx).abs() + (s.y - hy).abs();
                    let s_is_sea = grid.province_at(s.x, s.y) == ClimateProvince::EasternDragonSea;
                    let sea_pen = if h_is_sea != s_is_sea { 55 } else { 0 };
                    (manhattan + sea_pen, manhattan, s.x, s.y)
                })
                .filter(|(_, m, _, _)| *m <= second_link)
                .min_by_key(|(score, _, _, _)| *score)
                && !crate::worldgen::is_road_connected_in_box(grid, (hx, hy), (p2x, p2y), 45)
            {
                changed |= crate::worldgen::carve_land_road(grid, (hx, hy), (p2x, p2y), &mut scratch);
            }
        }
    }
    changed
}

/// Backfill auto-generated regional minor factions into legacy saves that predate Phase 2.6,
/// and idempotently stitch isolated regional minor-HQ roads on existing saves.
pub fn ensure_regional_minor_factions_backfilled(
    ws: &mut crate::world_sim::WorldState,
    seed: u64,
    reg: &ContentRegistry,
) -> bool {
    if ws.grid.is_empty() || ws.sites.len() < 4 {
        return false;
    }
    if ws.factions.keys().any(|k| is_regional_minor_faction(k) || k.starts_with("imm_clan_")) {
        if ws.minor_roads_stitched {
            return false;
        }
        ws.minor_roads_stitched = true;
        return stitch_regional_minor_roads(&mut ws.grid, &ws.sites);
    }
    let size = match ws.grid.width() {
        0..=120 => ContinentSize::Compact,
        121..=250 => ContinentSize::Continental,
        251..=350 => ContinentSize::Grand,
        _ => ContinentSize::Mythic,
    };
    let mut grid = ws.grid.clone();
    let mut sites = std::mem::take(&mut ws.sites);
    place_regional_minor_faction_sites(
        seed,
        &mut grid,
        &mut sites,
        reg,
        size,
        WorldGenDensity::default(),
    );
    let mut minor_chronicles = Vec::new();
    register_regional_minor_factions(
        seed,
        ws.history.target_years.max(100),
        reg,
        &grid,
        &mut sites,
        &mut ws.factions,
        &mut ws.npcs,
        &mut ws.next_npc_id,
        &mut minor_chronicles,
    );
    crate::worldgen::refresh_site_footprints(&mut grid, &mut sites, Some(&ws.factions), size, Some(reg));
    let newly_exp = grid.initial_explored(&sites);
    let mut merged: Vec<String> = if ws.overworld_explored.len() == newly_exp.len() {
        std::mem::take(&mut ws.overworld_explored)
    } else {
        newly_exp.clone()
    };
    for (row, nrow) in merged.iter_mut().zip(newly_exp.iter()) {
        let mut bytes = row.as_bytes().to_vec();
        let nbytes = nrow.as_bytes();
        for (i, &nb) in nbytes.iter().enumerate() {
            if i < bytes.len() && (nb == b'1' || nb == b'#') {
                bytes[i] = nb;
            }
        }
        *row = String::from_utf8(bytes).unwrap_or_else(|_| nrow.clone());
    }
    ws.grid = grid;
    ws.sites = sites;
    ws.overworld_explored = merged;
    ws.chronicles.extend(minor_chronicles);
    ws.minor_roads_stitched = true;
    true
}

/// Source anchor for terrain-hugging geodesic territory computation.
#[derive(Debug, Clone)]
pub struct TerritorySource {
    pub x: i32,
    pub y: i32,
    pub footprint: Vec<(i32, i32)>,
    pub budget: i32,
    pub fac_idx: usize,
}

/// Compute influence budget in hundredths of a plains tile (`100` = `1.0` plains tile).
pub fn site_influence_budget(site: &OverworldSite, faction_power: i32, is_minor: bool) -> i32 {
    let base: i32 = match site.kind {
        SiteKind::ImperialCapital => 2500,
        SiteKind::Sect => {
            let b = if is_minor { 1250 } else { 1950 };
            if site.tile_span() > 1 { b + 200 } else { b }
        }
        SiteKind::MarketTown => if is_minor { 950 } else { 1400 },
        SiteKind::Village | SiteKind::BanditFortress => if is_minor { 720 } else { 950 },
        _ => 650,
    };
    let power_pct = (72 + faction_power * 42 / 100).clamp(58, 155);
    let prosp_pct = (82 + site.prosperity * 26 / 100).clamp(72, 120);
    ((base * power_pct / 100) * prosp_pct / 100).clamp(380, 3200)
}

#[inline]
fn contour_noise_pct(seed: u64, x: i32, y: i32) -> i32 {
    let bx = (x >> 1) as u64;
    let by = (y >> 1) as u64;
    let mut h = seed
        ^ bx.wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ by.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 31;
    // Smooth organic border wobble in 88..=112%.
    88 + ((h % 25) as i32)
}

/// Multi-source terrain-weighted geodesic Voronoi flood fill.
/// Influence flows fastest along Post Roads, slows across Forests/Hills, bends naturally along
/// Rivers and Mountain Ridges, and stops at Deep Water (leaving at most 1 coastal pixel).
pub fn compute_natural_territory_grid(
    grid: &OverworldGrid,
    sources: &[TerritorySource],
    world_seed: u64,
) -> Vec<Option<usize>> {
    let (w, h) = (grid.width(), grid.height());
    let total = (w * h).max(0) as usize;
    let mut owner: Vec<Option<usize>> = vec![None; total];
    if total == 0 || sources.is_empty() {
        return owner;
    }
    let mut best_rem: Vec<i32> = vec![-1; total];
    // (rem_budget, Reverse(fac_idx), x, y, origin_budget)
    let mut heap: BinaryHeap<(i32, Reverse<usize>, i32, i32, i32)> = BinaryHeap::new();

    for s in sources {
        let budget = s.budget.clamp(100, 3200);
        for &(cx, cy) in std::iter::once(&(s.x, s.y)).chain(s.footprint.iter()) {
            if cx < 0 || cy < 0 || cx >= w || cy >= h {
                continue;
            }
            let idx = (cy * w + cx) as usize;
            if budget > best_rem[idx] {
                best_rem[idx] = budget;
                owner[idx] = Some(s.fac_idx);
                heap.push((budget, Reverse(s.fac_idx), cx, cy, budget));
            }
        }
    }

    const DIRS: [(i32, i32, i32); 8] = [
        (1, 0, 100),
        (-1, 0, 100),
        (0, 1, 100),
        (0, -1, 100),
        (1, 1, 141),
        (-1, 1, 141),
        (1, -1, 141),
        (-1, -1, 141),
    ];

    while let Some((rem, Reverse(fidx), x, y, origin_budget)) = heap.pop() {
        let cur_idx = (y * w + x) as usize;
        if rem < best_rem[cur_idx] || owner[cur_idx] != Some(fidx) {
            continue;
        }
        for &(dx, dy, base_step) in &DIRS {
            let nx = x + dx;
            let ny = y + dy;
            if nx < 0 || ny < 0 || nx >= w || ny >= h {
                continue;
            }
            let terr = grid.get(nx, ny);
            let terr_pct = match terr {
                OverworldTerrain::Road => 64,
                OverworldTerrain::Plains | OverworldTerrain::SpiritValley => 100,
                OverworldTerrain::BambooForest | OverworldTerrain::Hills => 148,
                OverworldTerrain::SpiritMarsh => 168,
                OverworldTerrain::River => 275,
                OverworldTerrain::HighPeaks => 300,
                OverworldTerrain::SnowPeaks => 390,
                OverworldTerrain::DeepWater => {
                    // Only hug 1 coastal littoral pixel around island/harbor sites.
                    if rem >= origin_budget - 160 { 220 } else { continue }
                }
            };
            let wobble = contour_noise_pct(world_seed, nx, ny);
            let step_cost = ((base_step * terr_pct / 100) * wobble / 100).max(40);
            let nrem = rem - step_cost;
            if nrem < 0 {
                continue;
            }
            let nidx = (ny * w + nx) as usize;
            if nrem > best_rem[nidx] {
                best_rem[nidx] = nrem;
                owner[nidx] = Some(fidx);
                heap.push((nrem, Reverse(fidx), nx, ny, origin_budget));
            }
        }
    }
    owner
}
