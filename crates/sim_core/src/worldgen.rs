//! Configurable Continental Overworld generator (`80x50` Compact, `220x140` Continental default,
//! `300x180` Grand Continent, `420x260` Mythic Continent) with 6 Climate Macro-Provinces, bounded
//! A* highway carving (`< 80 ms`), multi-tile Sects & Capitals, 6 Provincial Teleport Arrays, and
//! `1★-9★` scaled procedural exploration sites.

use crate::content::{ContentRegistry, SiteAnchorDef};
use crate::fov::TileSet;
use crate::grid::{GridPos, TileMap};
use crate::rng::{SimRng, streams};
use crate::world_sim::{OverworldSite, SiteKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const OVERWORLD_W: i32 = 220;
pub const OVERWORLD_H: i32 = 140;

/// Selectable continent dimensions at world creation (`Compact` keeps quick V2 scale).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContinentSize {
    Compact,
    #[default]
    Continental,
    Grand,
    Mythic,
}

impl ContinentSize {
    pub fn dimensions(self) -> (i32, i32) {
        match self {
            Self::Compact => (80, 50),
            Self::Continental => (220, 140),
            Self::Grand => (300, 180),
            Self::Mythic => (420, 260),
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Compact => "compact",
            Self::Continental => "continental",
            Self::Grand => "grand",
            Self::Mythic => "mythic",
        }
    }

    pub fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "compact" | "small" | "80x50" => Self::Compact,
            "grand" | "large" | "huge" | "300x180" => Self::Grand,
            "mythic" | "vast" | "420x260" => Self::Mythic,
            _ => Self::Continental,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Compact => "Compact (80x50)",
            Self::Continental => "Continental (220x140)",
            Self::Grand => "Grand Continent (300x180)",
            Self::Mythic => "Mythic Continent (420x260)",
        }
    }
}

/// World-generation density sliders (`60..=220%`). All `100` preserves exact deterministic defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorldGenDensity {
    pub settlement_pct: u16,
    pub liveliness_pct: u16,
    pub realms_pct: u16,
}

impl Default for WorldGenDensity {
    fn default() -> Self {
        Self {
            settlement_pct: 100,
            liveliness_pct: 100,
            realms_pct: 100,
        }
    }
}

impl WorldGenDensity {
    pub fn clamped(self) -> Self {
        Self {
            settlement_pct: self.settlement_pct.clamp(60, 220),
            liveliness_pct: self.liveliness_pct.clamp(60, 220),
            realms_pct: self.realms_pct.clamp(60, 220),
        }
    }

    pub fn is_default(self) -> bool {
        self.settlement_pct == 100 && self.liveliness_pct == 100 && self.realms_pct == 100
    }
}

/// Six distinct Climate Macro-Provinces shaping biomes, hazards, herds, and ruins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClimateProvince {
    CentralJadePlains,
    WesternSaltDesert,
    NorthernFrozenPeaks,
    SouthernMiasmaRainforest,
    SunderedHeavenfallBadlands,
    EasternDragonSea,
}

impl ClimateProvince {
    pub const ALL: [Self; 6] = [
        Self::CentralJadePlains,
        Self::WesternSaltDesert,
        Self::NorthernFrozenPeaks,
        Self::SouthernMiasmaRainforest,
        Self::SunderedHeavenfallBadlands,
        Self::EasternDragonSea,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::CentralJadePlains => "central_jade_plains",
            Self::WesternSaltDesert => "western_salt_desert",
            Self::NorthernFrozenPeaks => "northern_frozen_peaks",
            Self::SouthernMiasmaRainforest => "southern_miasma_rainforest",
            Self::SunderedHeavenfallBadlands => "sundered_heavenfall_badlands",
            Self::EasternDragonSea => "eastern_dragon_sea",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::CentralJadePlains => "Central Jade Plains",
            Self::WesternSaltDesert => "Western Salt Desert",
            Self::NorthernFrozenPeaks => "Northern Frozen Peaks",
            Self::SouthernMiasmaRainforest => "Southern Miasma Rainforests",
            Self::SunderedHeavenfallBadlands => "Sundered Heavenfall Badlands",
            Self::EasternDragonSea => "Eastern Dragon-Sea Archipelago",
        }
    }

    pub fn cavern_name(self) -> &'static str {
        match self {
            Self::CentralJadePlains => "Jade Karst Cavern",
            Self::WesternSaltDesert => "Salt-Crystal Grotto",
            Self::NorthernFrozenPeaks => "Glacial Ice-Fissure",
            Self::SouthernMiasmaRainforest => "Miasma Sinkhole",
            Self::SunderedHeavenfallBadlands => "Heavenfall Magma Rift",
            Self::EasternDragonSea => "Sunken Dragon-Reef Grotto",
        }
    }

    pub fn local_biome_id(self) -> &'static str {
        match self {
            Self::CentralJadePlains => "jade_cloud_terrace",
            Self::WesternSaltDesert => "black_wind_stronghold",
            Self::NorthernFrozenPeaks => "weeping_jade_caverns",
            Self::SouthernMiasmaRainforest => "misty_bamboo_forest",
            Self::SunderedHeavenfallBadlands => "fallen_immortal_ruins",
            Self::EasternDragonSea => "river_village",
        }
    }

    pub fn atlas_rgba(self) -> [u8; 4] {
        match self {
            Self::CentralJadePlains => [68, 152, 88, 255],
            Self::WesternSaltDesert => [216, 178, 98, 255],
            Self::NorthernFrozenPeaks => [184, 220, 242, 255],
            Self::SouthernMiasmaRainforest => [46, 114, 104, 255],
            Self::SunderedHeavenfallBadlands => [158, 72, 62, 255],
            Self::EasternDragonSea => [38, 108, 156, 255],
        }
    }

    pub fn weather_hazard_note(self) -> &'static str {
        match self {
            Self::CentralJadePlains => "Mild spiritual breeze",
            Self::WesternSaltDesert => "Brine-heat & stinging salt gale",
            Self::NorthernFrozenPeaks => "Biting frost-qi chill",
            Self::SouthernMiasmaRainforest => "Sweltering toxic miasma",
            Self::SunderedHeavenfallBadlands => "Cinder ash & chaotic thunder-static",
            Self::EasternDragonSea => "Salt spray & dragon-current mist",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OverworldTerrain {
    Plains,
    BambooForest,
    SpiritMarsh,
    River,
    DeepWater,
    Hills,
    HighPeaks,
    SnowPeaks,
    SpiritValley,
    Road,
}

impl OverworldTerrain {
    pub fn code(self) -> char {
        match self {
            Self::Plains => '.',
            Self::BambooForest => 'T',
            Self::SpiritMarsh => '~',
            Self::River => '=',
            Self::DeepWater => 'W',
            Self::Hills => 'n',
            Self::HighPeaks => '^',
            Self::SnowPeaks => '*',
            Self::SpiritValley => 'Q',
            Self::Road => '#',
        }
    }

    pub fn from_code(c: char) -> Self {
        match c {
            'T' => Self::BambooForest,
            '~' => Self::SpiritMarsh,
            '=' => Self::River,
            'W' => Self::DeepWater,
            'n' => Self::Hills,
            '^' => Self::HighPeaks,
            '*' => Self::SnowPeaks,
            'Q' => Self::SpiritValley,
            '#' => Self::Road,
            _ => Self::Plains,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Plains => "plains",
            Self::BambooForest => "bamboo_forest",
            Self::SpiritMarsh => "spirit_marsh",
            Self::River => "river",
            Self::DeepWater => "deep_water",
            Self::Hills => "hills",
            Self::HighPeaks => "high_peaks",
            Self::SnowPeaks => "snow_peaks",
            Self::SpiritValley => "spirit_valley",
            Self::Road => "road",
        }
    }

    pub fn tile_code(self) -> u8 {
        match self {
            Self::Plains => 10,
            Self::BambooForest => 11,
            Self::SpiritMarsh => 12,
            Self::River => 13,
            Self::DeepWater => 14,
            Self::Hills => 15,
            Self::HighPeaks => 16,
            Self::SnowPeaks => 17,
            Self::SpiritValley => 18,
            Self::Road => 19,
        }
    }

    pub fn sprite(self) -> &'static str {
        match self {
            Self::Plains => "ow_plains",
            Self::BambooForest => "ow_bamboo_forest",
            Self::SpiritMarsh => "ow_spirit_marsh",
            Self::River => "ow_river",
            Self::DeepWater => "ow_deep_water",
            Self::Hills => "ow_hills",
            Self::HighPeaks => "ow_high_peaks",
            Self::SnowPeaks => "ow_snow_peaks",
            Self::SpiritValley => "ow_spirit_valley",
            Self::Road => "ow_road",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Plains => "Verdant Plains",
            Self::BambooForest => "Bamboo Sea",
            Self::SpiritMarsh => "Misty Spirit Marsh",
            Self::River => "Jade River (Flight/Boat)",
            Self::DeepWater => "Deep Sea (Flight/Boat)",
            Self::Hills => "Jade Foothills",
            Self::HighPeaks => "Cloud-Piercing Peaks (Sword-Flight)",
            Self::SnowPeaks => "Frozen Ridge (Sword-Flight)",
            Self::SpiritValley => "Luminous Spirit Valley",
            Self::Road => "Imperial Post Road",
        }
    }

    pub fn palette_index(self) -> u8 {
        match self {
            Self::Plains => 20,
            Self::BambooForest => 21,
            Self::SpiritMarsh => 19,
            Self::River => 30,
            Self::DeepWater => 25,
            Self::Hills => 14,
            Self::HighPeaks => 12,
            Self::SnowPeaks => 23,
            Self::SpiritValley => 31,
            Self::Road => 29,
        }
    }

    pub fn walkable_on_foot(self) -> bool {
        !matches!(self, Self::River | Self::DeepWater | Self::HighPeaks | Self::SnowPeaks)
    }

    pub fn is_water(self) -> bool {
        matches!(self, Self::River | Self::DeepWater)
    }

    pub fn walkable_with(self, sword_flight: bool, has_skiff: bool) -> bool {
        sword_flight || (has_skiff && self.is_water()) || self.walkable_on_foot()
    }

    pub fn flyable(self) -> bool {
        true
    }

    pub fn local_biome(self, is_immortal: bool) -> &'static str {
        if is_immortal {
            return "star_ruin_abyss";
        }
        match self {
            Self::BambooForest | Self::SpiritMarsh => "misty_bamboo_forest",
            Self::Hills | Self::HighPeaks | Self::SnowPeaks => "weeping_jade_caverns",
            Self::SpiritValley => "jade_cloud_terrace",
            _ => "misty_bamboo_forest",
        }
    }

    pub fn local_biome_for_world(self, world_id: &str) -> &'static str {
        match world_id {
            "jade_cloud_heaven" => match self {
                Self::HighPeaks | Self::SnowPeaks | Self::Hills => "star_ruin_abyss",
                _ => "jade_cloud_terrace",
            },
            "star_iron_battlefield" => match self {
                Self::DeepWater | Self::HighPeaks => "star_ruin_abyss",
                _ => "star_iron_warfront",
            },
            "eternal_night_nether_heaven" => match self {
                Self::HighPeaks | Self::SnowPeaks => "star_ruin_abyss",
                _ => "nether_moon_dominion",
            },
            "empyrean_court_capital" => match self {
                Self::HighPeaks | Self::SnowPeaks | Self::DeepWater => "star_ruin_abyss",
                _ => "empyrean_palace",
            },
            "mortal_jianghu" => self.local_biome(false),
            _ => self.local_biome(true),
        }
    }

    /// Extra Overworld travel ticks when stepping onto this terrain on foot (`55..=180`).
    pub fn move_ticks(self) -> u64 {
        match self {
            Self::Road => 55,
            Self::Plains | Self::SpiritValley => 120,
            Self::BambooForest => 150,
            Self::SpiritMarsh | Self::Hills => 180,
            Self::River | Self::DeepWater | Self::HighPeaks | Self::SnowPeaks => 90,
        }
    }
}

/// Compact string-encoded terrain grid (`H` rows of `W` ASCII terrain codes).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OverworldGrid {
    pub rows: Vec<String>,
}

impl OverworldGrid {
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn width(&self) -> i32 {
        self.rows.first().map_or(0, |r| r.len() as i32)
    }

    pub fn height(&self) -> i32 {
        self.rows.len() as i32
    }

    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        (0..self.width()).contains(&x) && (0..self.height()).contains(&y)
    }

    pub fn get(&self, x: i32, y: i32) -> OverworldTerrain {
        self.rows
            .get(y as usize)
            .and_then(|r| r.as_bytes().get(x as usize))
            .map_or(OverworldTerrain::Plains, |&b| OverworldTerrain::from_code(b as char))
    }

    pub fn set(&mut self, x: i32, y: i32, terrain: OverworldTerrain) {
        if !self.in_bounds(x, y) {
            return;
        }
        let mut bytes = std::mem::take(&mut self.rows[y as usize]).into_bytes();
        if let Some(b) = bytes.get_mut(x as usize) {
            *b = terrain.code() as u8;
        }
        self.rows[y as usize] = String::from_utf8(bytes).expect("overworld terrain codes are ascii");
    }

    /// 8-way road-preferring A* path across the Overworld grid, excluding `start`, including `goal`.
    pub fn find_road_preferred_path(
        &self,
        start: GridPos,
        goal: GridPos,
        passable_map: &TileMap,
        is_blocked: impl Fn(GridPos) -> bool,
    ) -> Option<Vec<GridPos>> {
        use std::cmp::Reverse;
        use std::collections::BinaryHeap;

        if start == goal {
            return Some(Vec::new());
        }
        let (w, h) = (self.width(), self.height());
        if w <= 0 || h <= 0 || !self.in_bounds(start.x, start.y) || !self.in_bounds(goal.x, goal.y) {
            return None;
        }
        if !passable_map.in_bounds(start) || !passable_map.is_walkable(goal) {
            return None;
        }
        let n = (w * h) as usize;
        let mut dist = vec![i32::MAX; n];
        let mut prev = vec![-1i32; n];
        let s_idx = (start.y * w + start.x) as usize;
        let g_idx = (goal.y * w + goal.x) as usize;
        dist[s_idx] = 0;

        let octile = |ax: i32, ay: i32, bx: i32, by: i32| -> i32 {
            let dx = (ax - bx).abs();
            let dy = (ay - by).abs();
            dx.max(dy) * 10 + dx.min(dy) * 4
        };

        let mut heap = BinaryHeap::new();
        heap.push((Reverse(octile(start.x, start.y, goal.x, goal.y)), 0i32, start.x, start.y));
        let mut found = false;

        while let Some((_, g, x, y)) = heap.pop() {
            let ci = (y * w + x) as usize;
            if g > dist[ci] {
                continue;
            }
            if ci == g_idx {
                found = true;
                break;
            }
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w || ny >= h {
                        continue;
                    }
                    let np = GridPos::new(nx, ny);
                    if !passable_map.is_walkable(np) || (np != goal && is_blocked(np)) {
                        continue;
                    }
                    let diag = dx != 0 && dy != 0;
                    let step_cost = match (self.get(nx, ny), diag) {
                        (OverworldTerrain::Road, false) => 10,
                        (OverworldTerrain::Road, true) => 14,
                        (OverworldTerrain::Plains | OverworldTerrain::SpiritValley, false) => 22,
                        (OverworldTerrain::Plains | OverworldTerrain::SpiritValley, true) => 31,
                        (OverworldTerrain::BambooForest, false) => 28,
                        (OverworldTerrain::BambooForest, true) => 39,
                        (OverworldTerrain::Hills | OverworldTerrain::SpiritMarsh, false) => 36,
                        (OverworldTerrain::Hills | OverworldTerrain::SpiritMarsh, true) => 50,
                        (OverworldTerrain::River, false) => 52,
                        (OverworldTerrain::River, true) => 73,
                        (OverworldTerrain::DeepWater | OverworldTerrain::HighPeaks | OverworldTerrain::SnowPeaks, false) => 65,
                        (OverworldTerrain::DeepWater | OverworldTerrain::HighPeaks | OverworldTerrain::SnowPeaks, true) => 91,
                    };
                    let ni = (ny * w + nx) as usize;
                    let ng = g + step_cost;
                    if ng < dist[ni] {
                        dist[ni] = ng;
                        prev[ni] = ci as i32;
                        heap.push((Reverse(ng + octile(nx, ny, goal.x, goal.y)), ng, nx, ny));
                    }
                }
            }
        }
        if !found {
            return None;
        }
        let mut path = Vec::new();
        let mut cur = g_idx as i32;
        while cur >= 0 && cur != s_idx as i32 {
            path.push(GridPos::new(cur % w, cur / w));
            cur = prev[cur as usize];
        }
        path.reverse();
        Some(path)
    }

    /// Classify any continental coordinate into one of 6 organic Climate Macro-Provinces.
    pub fn province_at(&self, x: i32, y: i32) -> ClimateProvince {
        let w = self.width().max(1) as f32;
        let h = self.height().max(1) as f32;
        let nx = x as f32 / w;
        let ny = y as f32 / h;
        // Deterministic spatial warp so provincial borders feel geographic rather than grid-straight.
        let warp_x = (((y as f32 * 0.14).sin()) * 0.04).clamp(-0.05, 0.05);
        let warp_y = (((x as f32 * 0.11).cos()) * 0.04).clamp(-0.05, 0.05);
        let ux = nx + warp_x;
        let uy = ny + warp_y;

        if uy < 0.23 {
            if ux < 0.30 {
                ClimateProvince::SunderedHeavenfallBadlands
            } else {
                ClimateProvince::NorthernFrozenPeaks
            }
        } else if uy > 0.74 {
            if ux > 0.78 {
                ClimateProvince::EasternDragonSea
            } else {
                ClimateProvince::SouthernMiasmaRainforest
            }
        } else if ux < 0.25 {
            if uy < 0.38 {
                ClimateProvince::SunderedHeavenfallBadlands
            } else {
                ClimateProvince::WesternSaltDesert
            }
        } else if ux > 0.76 {
            ClimateProvince::EasternDragonSea
        } else if (ux - 0.33).powi(2) + (uy - 0.34).powi(2) < 0.011 {
            ClimateProvince::SunderedHeavenfallBadlands
        } else {
            ClimateProvince::CentralJadePlains
        }
    }

    pub fn to_tile_map(&self, sites: &[OverworldSite], sword_flight: bool) -> TileMap {
        self.to_tile_map_passable(sites, sword_flight, false)
    }

    /// Build a live Bevy `TileMap` matching foot, Spirit-Skiff, or Sword-Flight passability.
    pub fn to_tile_map_passable(&self, sites: &[OverworldSite], sword_flight: bool, has_skiff: bool) -> TileMap {
        let w = self.width();
        let h = self.height();
        let mut discovered_xy: BTreeSet<(i32, i32)> = BTreeSet::new();
        for s in sites.iter().filter(|s| s.discovered) {
            discovered_xy.insert((s.x, s.y));
            for &(fx, fy) in &s.footprint {
                discovered_xy.insert((fx, fy));
            }
        }
        let mut ascii = Vec::with_capacity(h as usize);
        for y in 0..h {
            let mut row = String::with_capacity(w as usize);
            for x in 0..w {
                let border = x == 0 || y == 0 || x == w - 1 || y == h - 1;
                let t = self.get(x, y);
                let ch = if border {
                    '#'
                } else if discovered_xy.contains(&(x, y)) {
                    '>'
                } else if t.walkable_with(sword_flight, has_skiff) {
                    '.'
                } else {
                    '#'
                };
                row.push(ch);
            }
            ascii.push(row);
        }
        let refs: Vec<&str> = ascii.iter().map(String::as_str).collect();
        TileMap::from_ascii(&refs)
    }

    /// Default initial fog-of-war: reveals only the starting site's immediate surroundings
    /// so distant unvisited landmarks do not punch unexplained holes in Overworld fog-of-war.
    pub fn initial_explored(&self, sites: &[OverworldSite]) -> Vec<String> {
        let map = self.to_tile_map(sites, false);
        let mut set = TileSet::for_map(&map);
        if let Some(s) = sites.iter().find(|s| s.id == 0).or_else(|| sites.first()) {
            let rad = 6i32;
            for &(cx, cy) in std::iter::once(&(s.x, s.y)).chain(s.footprint.iter()) {
                for dy in -rad..=rad {
                    for dx in -rad..=rad {
                        let p = GridPos::new(cx + dx, cy + dy);
                        if map.in_bounds(p) && dx * dx + dy * dy <= rad * rad + 2 {
                            set.insert(p);
                        }
                    }
                }
            }
        }
        crate::dungeon::tileset_rows(&set, &map)
    }

    /// Check whether `(from_x, from_y)` can reach `(to_x, to_y)` on foot across walkable tiles & roads.
    pub fn reachable_on_foot(&self, from: (i32, i32), to: (i32, i32)) -> bool {
        let (w, h) = (self.width(), self.height());
        if !self.in_bounds(from.0, from.1) || !self.in_bounds(to.0, to.1) {
            return false;
        }
        let mut visited = vec![false; (w * h) as usize];
        let mut q = std::collections::VecDeque::from([from]);
        visited[(from.1 * w + from.0) as usize] = true;
        while let Some((x, y)) = q.pop_front() {
            if (x, y) == to {
                return true;
            }
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx <= 0 || ny <= 0 || nx >= w - 1 || ny >= h - 1 {
                    continue;
                }
                let idx = (ny * w + nx) as usize;
                if visited[idx] {
                    continue;
                }
                if (nx, ny) == to || self.get(nx, ny).walkable_on_foot() {
                    visited[idx] = true;
                    q.push_back((nx, ny));
                }
            }
        }
        false
    }
}

fn hash2(seed: u64, x: i32, y: i32) -> f32 {
    let mut z = seed
        ^ (x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as i64 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    ((z >> 40) as f32) / 16_777_215.0
}

fn value_noise(seed: u64, x: f32, y: f32) -> f32 {
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);
    let a = hash2(seed, x0, y0);
    let b = hash2(seed, x0 + 1, y0);
    let c = hash2(seed, x0, y0 + 1);
    let d = hash2(seed, x0 + 1, y0 + 1);
    let top = a + (b - a) * sx;
    let bot = c + (d - c) * sx;
    top + (bot - top) * sy
}

fn fbm(seed: u64, x: i32, y: i32, scale: f32) -> f32 {
    let fx = x as f32 / scale;
    let fy = y as f32 / scale;
    0.6 * value_noise(seed, fx, fy)
        + 0.28 * value_noise(seed ^ 0x1234_5678, fx * 2.0, fy * 2.0)
        + 0.12 * value_noise(seed ^ 0x8765_4321, fx * 4.0, fy * 4.0)
}

fn parse_site_kind(s: &str) -> SiteKind {
    match s {
        "village" => SiteKind::Village,
        "market_town" => SiteKind::MarketTown,
        "imperial_capital" => SiteKind::ImperialCapital,
        "sect" => SiteKind::Sect,
        "bandit_fortress" => SiteKind::BanditFortress,
        "secret_realm" => SiteKind::SecretRealm,
        _ => SiteKind::Wilds,
    }
}

/// Generate the Overworld at the Continental (`220x140`) default preset.
pub fn generate_world_map(
    seed: u64,
    start_name: &str,
    start_kind: SiteKind,
    start_faction: &str,
    start_biome: &str,
    start_realm_biome: Option<String>,
    reg: &ContentRegistry,
) -> (OverworldGrid, Vec<OverworldSite>) {
    generate_world_map_sized(
        seed,
        start_name,
        start_kind,
        start_faction,
        start_biome,
        start_realm_biome,
        reg,
        ContinentSize::Continental,
    )
}

/// Generate a configurable Overworld grid with 6 Climate Macro-Provinces, bounded A* highways,
/// 6 Provincial Teleport Arrays, and scaled procedural exploration landmarks.
#[allow(clippy::too_many_arguments)]
pub fn generate_world_map_sized(
    seed: u64,
    start_name: &str,
    start_kind: SiteKind,
    start_faction: &str,
    start_biome: &str,
    start_realm_biome: Option<String>,
    reg: &ContentRegistry,
    size: ContinentSize,
) -> (OverworldGrid, Vec<OverworldSite>) {
    generate_world_map_configured(
        seed,
        start_name,
        start_kind,
        start_faction,
        start_biome,
        start_realm_biome,
        reg,
        size,
        WorldGenDensity::default(),
    )
}

/// Density-aware Overworld generator. When `density.is_default()`, output & RNG draws are
/// bit-identical to [`generate_world_map_sized`].
#[allow(clippy::too_many_arguments)]
pub fn generate_world_map_configured(
    seed: u64,
    start_name: &str,
    start_kind: SiteKind,
    start_faction: &str,
    start_biome: &str,
    start_realm_biome: Option<String>,
    reg: &ContentRegistry,
    size: ContinentSize,
    raw_density: WorldGenDensity,
) -> (OverworldGrid, Vec<OverworldSite>) {
    let density = raw_density.clamped();
    let mut rng = SimRng::derive(seed, streams::WORLD_SIM + 77);
    let (w, h) = size.dimensions();

    // 1. Multi-octave elevation, moisture, qi density modulated cleanly across 6 Climate Macro-Provinces.
    let mut grid = OverworldGrid {
        rows: vec![".".repeat(w as usize); h as usize],
    };

    for y in 0..h {
        for x in 0..w {
            let border = x == 0 || y == 0 || x == w - 1 || y == h - 1;
            if border {
                grid.set(x, y, if y < h / 4 { OverworldTerrain::SnowPeaks } else { OverworldTerrain::HighPeaks });
                continue;
            }
            let edge_x = (x.min(w - 1 - x) as f32 / 8.0).min(1.0);
            let edge_y = (y.min(h - 1 - y) as f32 / 6.0).min(1.0);
            let e = fbm(seed ^ 0x1111, x, y, 16.0) * 0.76 + (1.0 - edge_x * edge_y) * 0.24;
            let m = fbm(seed ^ 0x2222, x + 31, y + 17, 15.0);
            let q = fbm(seed ^ 0x3333, x + 91, y + 53, 13.0);
            let prov = grid.province_at(x, y);

            let terrain = match prov {
                ClimateProvince::NorthernFrozenPeaks => {
                    if e >= 0.66 || y < 5 {
                        OverworldTerrain::SnowPeaks
                    } else if q >= 0.66 {
                        OverworldTerrain::SpiritValley
                    } else if e >= 0.50 {
                        OverworldTerrain::Hills
                    } else {
                        OverworldTerrain::Plains
                    }
                }
                ClimateProvince::WesternSaltDesert => {
                    if e >= 0.80 {
                        OverworldTerrain::HighPeaks
                    } else if q >= 0.70 {
                        OverworldTerrain::SpiritValley
                    } else if e >= 0.62 {
                        OverworldTerrain::Hills
                    } else {
                        OverworldTerrain::Plains
                    }
                }
                ClimateProvince::SouthernMiasmaRainforest => {
                    if e >= 0.82 {
                        OverworldTerrain::HighPeaks
                    } else if q >= 0.69 {
                        OverworldTerrain::SpiritValley
                    } else if m >= 0.52 {
                        OverworldTerrain::SpiritMarsh
                    } else {
                        OverworldTerrain::BambooForest
                    }
                }
                ClimateProvince::SunderedHeavenfallBadlands => {
                    if e >= 0.76 {
                        OverworldTerrain::HighPeaks
                    } else if q >= 0.64 {
                        OverworldTerrain::SpiritValley
                    } else if e >= 0.54 {
                        OverworldTerrain::Hills
                    } else {
                        OverworldTerrain::Plains
                    }
                }
                ClimateProvince::EasternDragonSea => {
                    if e >= 0.66 {
                        OverworldTerrain::Hills
                    } else if e >= 0.57 {
                        if q >= 0.62 { OverworldTerrain::SpiritValley } else { OverworldTerrain::Plains }
                    } else {
                        OverworldTerrain::DeepWater
                    }
                }
                ClimateProvince::CentralJadePlains => {
                    if e >= 0.81 {
                        OverworldTerrain::HighPeaks
                    } else if e <= 0.20 {
                        OverworldTerrain::DeepWater
                    } else if e >= 0.66 {
                        OverworldTerrain::Hills
                    } else if q >= 0.68 {
                        OverworldTerrain::SpiritValley
                    } else if m >= 0.67 {
                        OverworldTerrain::SpiritMarsh
                    } else if m >= 0.47 {
                        OverworldTerrain::BambooForest
                    } else {
                        OverworldTerrain::Plains
                    }
                }
            };
            grid.set(x, y, terrain);
        }
    }

    // 2. Flow rivers proportional to continent width.
    let river_count = match size {
        ContinentSize::Compact => 3,
        ContinentSize::Continental => 6,
        ContinentSize::Grand => 8,
        ContinentSize::Mythic => 11,
    };
    for r in 0..river_count {
        let mut rx = (w * (r + 1) / (river_count + 1)) + rng.range_inclusive(-4, 4);
        let ry_start = (h / 8) + rng.below((h / 10).max(2) as u32) as i32;
        for ry in ry_start..(h - 4) {
            if rx <= 1 || ry <= 1 || rx >= w - 2 || ry >= h - 2 {
                break;
            }
            if !matches!(grid.get(rx, ry), OverworldTerrain::HighPeaks | OverworldTerrain::SnowPeaks) {
                grid.set(rx, ry, OverworldTerrain::River);
            }
            rx = (rx + rng.range_inclusive(-1, 1)).clamp(3, w - 4);
        }
    }

    // 3. Place Start Site (`id = 0`) cleanly inside the Central Jade Plains heartland.
    let center = (w / 2, h / 2);
    let mut start_pos = center;
    'start_find: for radius in 0..24i32 {
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                let (x, y) = (center.0 + dx, center.1 + dy);
                if (6..(w - 6)).contains(&x)
                    && (6..(h - 6)).contains(&y)
                    && grid.province_at(x, y) == ClimateProvince::CentralJadePlains
                    && grid.get(x, y).walkable_on_foot()
                {
                    start_pos = (x, y);
                    break 'start_find;
                }
            }
        }
    }
    if !grid.get(start_pos.0, start_pos.1).walkable_on_foot() {
        grid.set(start_pos.0, start_pos.1, OverworldTerrain::Plains);
    }

    let mut sites = vec![OverworldSite {
        id: 0,
        name: start_name.to_string(),
        kind: start_kind,
        faction: start_faction.to_string(),
        biome_id: start_biome.to_string(),
        realm_biome: start_realm_biome,
        x: start_pos.0,
        y: start_pos.1,
        danger: if start_kind == SiteKind::SecretRealm { 3 } else { 1 },
        prosperity: 55,
        cleared: false,
        active_event: None,
        snapshot: None,
        discovered: true,
        procedural_tag: None,
        gate_rung_cleared: 0,
        footprint: Vec::new(),
    }];

    // 4. Solve constrained `[[site_anchor]]` placements in bounded search windows.
    let mut anchors: Vec<&SiteAnchorDef> = reg.site_anchors.values().collect();
    anchors.sort_by_key(|a| (a.order, a.id.clone()));

    let mut road_targets: Vec<(i32, i32)> = Vec::new();
    for anc in anchors {
        let mut best_cell: Option<(i32, (i32, i32))> = None;
        let scan_r = (anc.max_dist_from_start + 6).max(16);
        let y0 = (start_pos.1 - scan_r).max(4);
        let y1 = (start_pos.1 + scan_r).min(h - 4);
        let x0 = (start_pos.0 - scan_r).max(4);
        let x1 = (start_pos.0 + scan_r).min(w - 4);
        for pass in 0..3 {
            let relax_dist = pass >= 1;
            let relax_terrain = pass >= 2;
            let (sy0, sy1, sx0, sx1) = if pass < 2 { (y0, y1, x0, x1) } else { (4, h - 4, 4, w - 4) };
            for y in sy0..sy1 {
                for x in sx0..sx1 {
                    let t = grid.get(x, y);
                    if !relax_terrain && !t.walkable_on_foot() {
                        continue;
                    }
                    let d_start = (x - start_pos.0).abs().max((y - start_pos.1).abs());
                    if !relax_dist && (d_start < anc.min_dist_from_start || d_start > anc.max_dist_from_start) {
                        continue;
                    }
                    let min_sep = if relax_dist { 3 } else { anc.min_dist_any.max(4) };
                    if sites.iter().any(|s| (x - s.x).abs().max((y - s.y).abs()) < min_sep) {
                        continue;
                    }
                    let terrain_bonus = if anc.preferred_terrains.iter().any(|pt| pt == t.id()) { 25 } else { 0 };
                    let jitter = rng.below(20) as i32;
                    let score = terrain_bonus + jitter - (d_start - ((anc.min_dist_from_start + anc.max_dist_from_start) / 2)).abs();
                    if best_cell.is_none_or(|(bscore, _)| score > bscore) {
                        best_cell = Some((score, (x, y)));
                    }
                }
            }
            if best_cell.is_some() {
                break;
            }
        }
        let pos = best_cell.map_or(((start_pos.0 + 6).min(w - 5), start_pos.1), |(_, p)| p);
        if !grid.get(pos.0, pos.1).walkable_on_foot() {
            grid.set(pos.0, pos.1, OverworldTerrain::Plains);
        }
        let sid = sites.len() as u16;
        sites.push(OverworldSite {
            id: sid,
            name: anc.name.clone(),
            kind: parse_site_kind(&anc.kind),
            faction: anc.faction.clone(),
            biome_id: anc.biome_id.clone(),
            realm_biome: anc.realm_biome.clone(),
            x: pos.0,
            y: pos.1,
            danger: anc.danger,
            prosperity: anc.prosperity,
            cleared: false,
            active_event: None,
            snapshot: None,
            discovered: true,
            procedural_tag: None,
            gate_rung_cleared: 0,
            footprint: Vec::new(),
        });
        if anc.connect_road {
            road_targets.push(pos);
        }
    }

    // Fallback when minimal mod sources omit `site_anchors`.
    if sites.len() == 1 && reg.biomes.contains_key("market_town") {
        let pos = ((start_pos.0 + 8).min(w - 4), start_pos.1);
        grid.set(pos.0, pos.1, OverworldTerrain::Plains);
        sites.push(OverworldSite {
            id: 1,
            name: "Green Bamboo Market".into(),
            kind: SiteKind::MarketTown,
            faction: "emerald_market".into(),
            biome_id: "market_town".into(),
            realm_biome: None,
            x: pos.0,
            y: pos.1,
            danger: 1,
            prosperity: 75,
            cleared: false,
            active_event: None,
            snapshot: None,
            discovered: true,
            procedural_tag: None,
            gate_rung_cleared: 0,
            footprint: Vec::new(),
        });
        road_targets.push(pos);
    }

    // 5. Carve bounded A* Imperial Highways (< 20 ms even on 300x180).
    let mut path_buf = RoadPathScratch::new(w, h);
    for target in road_targets {
        carve_overworld_road(&mut grid, start_pos, target, &mut path_buf);
    }

    // 6. Seed 6 Provincial Ancient Teleport Arrays (one hub per ClimateProvince).
    let array_defs: [(ClimateProvince, &str, bool); 6] = [
        (ClimateProvince::CentralJadePlains, "Central Jade Teleport Array", true),
        (ClimateProvince::WesternSaltDesert, "Western Salt-Sea Gate Array", true),
        (ClimateProvince::NorthernFrozenPeaks, "Northern Frost-Crown Array", false),
        (ClimateProvince::SouthernMiasmaRainforest, "Southern Miasma Gate Array", false),
        (ClimateProvince::SunderedHeavenfallBadlands, "Heavenfall Rift Array", false),
        (ClimateProvince::EasternDragonSea, "Dragon-Sea Isle Array", false),
    ];
    let array_anchors = [
        (w * 48 / 100, h * 46 / 100),
        (w * 14 / 100, h * 50 / 100),
        (w * 54 / 100, h * 13 / 100),
        (w * 46 / 100, h * 84 / 100),
        (w * 16 / 100, h * 16 / 100),
        (w * 85 / 100, h * 50 / 100),
    ];
    for ((prov, label_s, disc), (ax, ay)) in array_defs.into_iter().zip(array_anchors) {
        let mut chosen = (ax.clamp(4, w - 5), ay.clamp(4, h - 5));
        for rad in 0..10i32 {
            let mut found = false;
            for dy in -rad..=rad {
                for dx in -rad..=rad {
                    let (cx, cy) = ((ax + dx).clamp(4, w - 5), (ay + dy).clamp(4, h - 5));
                    if !sites.iter().any(|s| (s.x - cx).abs().max((s.y - cy).abs()) < 4)
                        && (prov == ClimateProvince::EasternDragonSea || grid.get(cx, cy).walkable_on_foot())
                    {
                        chosen = (cx, cy);
                        found = true;
                        break;
                    }
                }
                if found {
                    break;
                }
            }
            if found {
                break;
            }
        }
        if !grid.get(chosen.0, chosen.1).walkable_on_foot() {
            grid.set(chosen.0, chosen.1, OverworldTerrain::SpiritValley);
        }
        let sid = sites.len() as u16;
        let biome_id = reg
            .biomes
            .get(prov.local_biome_id())
            .or_else(|| reg.biomes.values().next())
            .map_or_else(|| "jade_cloud_terrace".to_string(), |b| b.id.clone());
        sites.push(OverworldSite {
            id: sid,
            name: label_s.to_string(),
            kind: SiteKind::SecretRealm,
            faction: "jianghu".to_string(),
            biome_id,
            realm_biome: None,
            x: chosen.0,
            y: chosen.1,
            danger: 2,
            prosperity: 60,
            cleared: false,
            active_event: None,
            snapshot: None,
            discovered: disc,
            procedural_tag: Some("provincial_teleport_array".to_string()),
            gate_rung_cleared: 0,
            footprint: Vec::new(),
        });
    }

    // 7. Scatter scaled procedural POIs (20 Compact / 48 Continental / 70 Grand / 105 Mythic).
    let base_proc_target = match size {
        ContinentSize::Compact => 20usize,
        ContinentSize::Continental => 48usize,
        ContinentSize::Grand => 70usize,
        ContinentSize::Mythic => 105usize,
    };
    let proc_target = if density.realms_pct == 100 {
        base_proc_target
    } else {
        ((base_proc_target * density.realms_pct as usize) / 100).clamp(8, 220)
    };
    let themes: [(&str, SiteKind, &str, &str, &str, u8); 10] = [
        ("Ancient Sword-Scar Bluff", SiteKind::Wilds, "jianghu", "jade_cloud_terrace", "qiyu_stele", 2),
        ("Emerald Herb Valley", SiteKind::Wilds, "beasts", "misty_bamboo_forest", "herb_valley", 2),
        ("Dormant Dragon Vein", SiteKind::Wilds, "beasts", "weeping_jade_caverns", "dragon_vein", 3),
        ("Mossy Cultivator Tomb", SiteKind::SecretRealm, "undead", "weeping_jade_caverns", "ancient_tomb", 4),
        ("Nine-Chain Sealed Vault", SiteKind::SecretRealm, "undead", "fallen_immortal_ruins", "sealed_ruin", 5),
        ("Cloud-Hidden Spirit Cave", SiteKind::Wilds, "beasts", "weeping_jade_caverns", "spirit_cave", 3),
        ("Sundered Demon-General Pagoda", SiteKind::SecretRealm, "undead", "fallen_immortal_ruins", "demon_pagoda", 6),
        ("Blood-Moon Asura Catacomb", SiteKind::SecretRealm, "undead", "fallen_immortal_ruins", "asura_catacomb", 7),
        ("Void-Shattered Immortal Abyss", SiteKind::SecretRealm, "undead", "star_ruin_abyss", "void_abyss", 8),
        ("Primordial Chaos Heaven-Tomb", SiteKind::SecretRealm, "undead", "star_ruin_abyss", "chaos_tomb", 9),
    ];
    let prefixes = ["Mist", "Jade", "Whispering", "Crimson", "Broken", "Star", "Bamboo", "Frost", "Dusk", "Lotus", "Brine", "Cinder"];
    let mut created_proc = 0usize;
    let mut attempts = 0usize;
    let mut occupied_coords: BTreeSet<(i32, i32)> = sites.iter().map(|s| (s.x, s.y)).collect();
    while created_proc < proc_target && attempts < proc_target * 80 {
        attempts += 1;
        let x = rng.range_inclusive(4, w - 5);
        let y = rng.range_inclusive(4, h - 5);
        if occupied_coords.contains(&(x, y))
            || sites.iter().any(|s| (x - s.x).abs().max((y - s.y).abs()) < 5)
            || !grid.get(x, y).walkable_on_foot()
        {
            continue;
        }
        let theme_idx = if density.realms_pct >= 140 && created_proc.is_multiple_of(3) {
            7 + (created_proc % 3)
        } else {
            created_proc % themes.len()
        };
        let (title, kind, fac, default_biome, tag, danger) = themes[theme_idx];
        let prov = grid.province_at(x, y);
        let biome_id = reg
            .biomes
            .get(prov.local_biome_id())
            .or_else(|| reg.biomes.get(default_biome))
            .or_else(|| reg.biomes.values().next())
            .map(|b| b.id.clone());
        let Some(biome_id) = biome_id else { break };
        let prefix = prefixes[(created_proc + rng.below(prefixes.len() as u32) as usize) % prefixes.len()];
        let discovered = created_proc < proc_target / 2;
        let sid = sites.len() as u16;
        sites.push(OverworldSite {
            id: sid,
            name: format!("{prefix} {title}"),
            kind,
            faction: fac.to_string(),
            biome_id,
            realm_biome: None,
            x,
            y,
            danger,
            prosperity: 20 + (created_proc as i32 * 2) % 30,
            cleared: false,
            active_event: None,
            snapshot: None,
            discovered,
            procedural_tag: Some(tag.to_string()),
            gate_rung_cleared: 0,
            footprint: Vec::new(),
        });
        occupied_coords.insert((x, y));
        created_proc += 1;
    }

    // 8. Optional World Density settlement adjustments on an isolated RNG sub-stream (zero drift when default).
    if density.settlement_pct != 100 {
        let mut drng = SimRng::derive(seed, streams::WORLD_SIM + 331);
        if density.settlement_pct > 100 {
            let extra_settlements = (((density.settlement_pct - 100) as usize) / 15).clamp(1, 8);
            let templates: [(&str, SiteKind, &str, &str, i32); 4] = [
                ("Willow-Cross Market", SiteKind::MarketTown, "emerald_market", "market_town", 68),
                ("Golden Bell Branch Temple", SiteKind::Sect, "golden_bell_monastery", "azure_cloud_sect", 62),
                ("Nine-Knot Beggar Camp", SiteKind::Sect, "beggars_sect", "market_town", 55),
                ("Reed-Bank River Village", SiteKind::Village, "willow_ford", "river_village", 48),
            ];
            let prefixes = ["East", "West", "Mist", "Silver", "Red", "Pine", "Cloud", "Lotus"];
            let mut added = 0usize;
            let mut tries = 0usize;
            while added < extra_settlements && tries < extra_settlements * 80 {
                tries += 1;
                let x = drng.range_inclusive(5, (w - 6).max(6));
                let y = drng.range_inclusive(5, (h - 6).max(6));
                if sites.iter().any(|s| (x - s.x).abs().max((y - s.y).abs()) < 6)
                    || !grid.get(x, y).walkable_on_foot()
                {
                    continue;
                }
                let (base_nm, kind, fac, biome_id, prosp) = templates[added % templates.len()];
                let pfx = prefixes[(added + drng.below(prefixes.len() as u32) as usize) % prefixes.len()];
                let sid = sites.len() as u16;
                let use_biome = if reg.biomes.contains_key(biome_id) {
                    biome_id.to_string()
                } else {
                    start_biome.to_string()
                };
                sites.push(OverworldSite {
                    id: sid,
                    name: format!("{pfx} {base_nm}"),
                    kind,
                    faction: fac.to_string(),
                    biome_id: use_biome,
                    realm_biome: None,
                    x,
                    y,
                    danger: 2,
                    prosperity: prosp,
                    cleared: false,
                    active_event: None,
                    snapshot: None,
                    discovered: true,
                    procedural_tag: Some("density_settlement".to_string()),
                    gate_rung_cleared: 0,
                    footprint: Vec::new(),
                });
                carve_overworld_road(&mut grid, start_pos, (x, y), &mut path_buf);
                added += 1;
            }
        } else {
            let mut trimmed = 0usize;
            for s in sites.iter_mut() {
                if s.id != 0
                    && matches!(s.kind, SiteKind::MarketTown | SiteKind::Village)
                    && trimmed < 2
                {
                    s.prosperity = (s.prosperity * density.settlement_pct as i32 / 100).max(20);
                    trimmed += 1;
                }
            }
        }
    }

    crate::regional_factions::place_regional_minor_faction_sites(
        seed,
        &mut grid,
        &mut sites,
        reg,
        size,
        density,
    );
    refresh_site_footprints(&mut grid, &mut sites, None, size, Some(reg));
    (grid, sites)
}

/// Assign and flatten proportional multi-tile overworld footprints for Imperial Capitals (`1` / `2x2` / `3x3`)
/// and growing Sects (`1–4` tiles based on faction power or prosperity & continent size).
pub fn refresh_site_footprints(
    grid: &mut OverworldGrid,
    sites: &mut [OverworldSite],
    factions: Option<&std::collections::BTreeMap<String, crate::world_sim::FactionState>>,
    size: ContinentSize,
    reg: Option<&ContentRegistry>,
) {
    let (w, h) = (grid.width(), grid.height());
    if w < 6 || h < 6 {
        return;
    }
    let core_cells: BTreeSet<(i32, i32)> = sites.iter().map(|s| (s.x, s.y)).collect();
    let mut claimed: BTreeSet<(i32, i32)> = core_cells.clone();

    for s in sites.iter_mut() {
        let mut extra = Vec::new();
        let target_total = match s.kind {
            SiteKind::ImperialCapital => match size {
                ContinentSize::Compact => 1usize,
                ContinentSize::Continental | ContinentSize::Grand => 4,
                ContinentSize::Mythic => 9,
            },
            SiteKind::Sect | SiteKind::BanditFortress => {
                let pwr = factions
                    .and_then(|m| m.get(&s.faction))
                    .map(|f| f.power)
                    .or_else(|| reg.and_then(|r| r.factions.get(&s.faction)).map(|f| f.initial_power))
                    .unwrap_or(s.prosperity);
                let is_custom = crate::regional_factions::is_custom_sect_faction(&s.faction);
                match size {
                    ContinentSize::Compact => if pwr >= 110 { 2 } else { 1 },
                    ContinentSize::Continental => {
                        if is_custom && pwr >= 115 {
                            4
                        } else {
                            match pwr {
                                150.. => 4,
                                105..=149 => 3,
                                65..=104 => 2,
                                _ => 1,
                            }
                        }
                    }
                    ContinentSize::Grand | ContinentSize::Mythic => {
                        if is_custom && pwr >= 115 {
                            4
                        } else {
                            match pwr {
                                110.. => 4,
                                80..=109 => 3,
                                55..=79 => 2,
                                _ => 1,
                            }
                        }
                    }
                }
            }
            _ => 1,
        };
        if target_total > 1 {
            grid.set(s.x, s.y, OverworldTerrain::Road);
            let offsets: &[(i32, i32)] =
                &[(1, 0), (0, 1), (1, 1), (-1, 0), (0, -1), (-1, -1), (1, -1), (-1, 1)];
            for &(dx, dy) in offsets {
                if 1 + extra.len() >= target_total {
                    break;
                }
                let (nx, ny) = (s.x + dx, s.y + dy);
                if nx <= 1 || ny <= 1 || nx >= w - 2 || ny >= h - 2 {
                    continue;
                }
                if claimed.contains(&(nx, ny)) {
                    continue;
                }
                grid.set(nx, ny, OverworldTerrain::Road);
                claimed.insert((nx, ny));
                extra.push((nx, ny));
            }
        }
        s.footprint = extra;
    }
}

pub(crate) struct RoadPathScratch {
    w: i32,
    h: i32,
    dist: Vec<i32>,
    prev: Vec<i32>,
    stamp: Vec<u32>,
    cur_stamp: u32,
}

impl RoadPathScratch {
    pub(crate) fn new(w: i32, h: i32) -> Self {
        let n = (w * h) as usize;
        Self { w, h, dist: vec![i32::MAX; n], prev: vec![-1; n], stamp: vec![0; n], cur_stamp: 0 }
    }
}

pub(crate) fn carve_overworld_road(grid: &mut OverworldGrid, from: (i32, i32), to: (i32, i32), sc: &mut RoadPathScratch) {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;

    let (w, h) = (sc.w, sc.h);
    let pad = 45;
    let bx0 = (from.0.min(to.0) - pad).max(1);
    let bx1 = (from.0.max(to.0) + pad).min(w - 2);
    let by0 = (from.1.min(to.1) - pad).max(1);
    let by1 = (from.1.max(to.1) + pad).min(h - 2);

    sc.cur_stamp += 1;
    let st = sc.cur_stamp;
    let start_idx = from.1 * w + from.0;
    let goal_idx = to.1 * w + to.0;
    sc.stamp[start_idx as usize] = st;
    sc.dist[start_idx as usize] = 0;
    sc.prev[start_idx as usize] = -1;

    let mut heap = BinaryHeap::new();
    let h0 = (from.0 - to.0).abs() + (from.1 - to.1).abs();
    heap.push((Reverse(h0), 0i32, from.0, from.1));
    let mut found = false;

    while let Some((_, g, x, y)) = heap.pop() {
        let cur_idx = (y * w + x) as usize;
        if sc.stamp[cur_idx] == st && g > sc.dist[cur_idx] {
            continue;
        }
        if x == to.0 && y == to.1 {
            found = true;
            break;
        }
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let (nx, ny) = (x + dx, y + dy);
            if nx < bx0 || ny < by0 || nx > bx1 || ny > by1 {
                continue;
            }
            let step_cost = match grid.get(nx, ny) {
                OverworldTerrain::Road => 1,
                OverworldTerrain::Plains | OverworldTerrain::SpiritValley => 3,
                OverworldTerrain::BambooForest => 5,
                OverworldTerrain::Hills | OverworldTerrain::SpiritMarsh => 7,
                OverworldTerrain::River => 15,
                OverworldTerrain::HighPeaks | OverworldTerrain::SnowPeaks => 28,
                OverworldTerrain::DeepWater => 260,
            };
            let nidx = (ny * w + nx) as usize;
            let ng = g + step_cost;
            let old_g = if sc.stamp[nidx] == st { sc.dist[nidx] } else { i32::MAX };
            if ng < old_g {
                sc.stamp[nidx] = st;
                sc.dist[nidx] = ng;
                sc.prev[nidx] = y * w + x;
                let h_est = (nx - to.0).abs() + (ny - to.1).abs();
                heap.push((Reverse(ng + h_est), ng, nx, ny));
            }
        }
    }

    if !found {
        return;
    }
    let mut cur = goal_idx;
    let max_steps = (w + h) * 4;
    for _ in 0..max_steps {
        if cur < 0 || cur == start_idx {
            break;
        }
        let cx = cur % w;
        let cy = cur / w;
        if grid.get(cx, cy) != OverworldTerrain::DeepWater {
            grid.set(cx, cy, OverworldTerrain::Road);
        }
        cur = sc.prev[cur as usize];
    }
    if grid.get(from.0, from.1) != OverworldTerrain::DeepWater {
        grid.set(from.0, from.1, OverworldTerrain::Road);
    }
    if grid.get(to.0, to.1) != OverworldTerrain::DeepWater {
        grid.set(to.0, to.1, OverworldTerrain::Road);
    }
}

/// Bounded land-only A* road carver (`DeepWater` is impassable; bridges/fords `River` at cost `15`).
/// Returns `true` iff a path was found and at least one non-`Road` cell was converted to `Road`.
pub(crate) fn carve_land_road(
    grid: &mut OverworldGrid,
    from: (i32, i32),
    to: (i32, i32),
    sc: &mut RoadPathScratch,
) -> bool {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;

    let (w, h) = (sc.w, sc.h);
    if w <= 0 || h <= 0 || !grid.in_bounds(from.0, from.1) || !grid.in_bounds(to.0, to.1) {
        return false;
    }
    let pad = 45;
    let bx0 = (from.0.min(to.0) - pad).max(1);
    let bx1 = (from.0.max(to.0) + pad).min(w - 2);
    let by0 = (from.1.min(to.1) - pad).max(1);
    let by1 = (from.1.max(to.1) + pad).min(h - 2);

    sc.cur_stamp += 1;
    let st = sc.cur_stamp;
    let start_idx = from.1 * w + from.0;
    let goal_idx = to.1 * w + to.0;
    sc.stamp[start_idx as usize] = st;
    sc.dist[start_idx as usize] = 0;
    sc.prev[start_idx as usize] = -1;

    let mut heap = BinaryHeap::new();
    let h0 = (from.0 - to.0).abs() + (from.1 - to.1).abs();
    heap.push((Reverse(h0), 0i32, from.0, from.1));
    let mut found = false;

    while let Some((_, g, x, y)) = heap.pop() {
        let cur_idx = (y * w + x) as usize;
        if sc.stamp[cur_idx] == st && g > sc.dist[cur_idx] {
            continue;
        }
        if x == to.0 && y == to.1 {
            found = true;
            break;
        }
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let (nx, ny) = (x + dx, y + dy);
            if nx < bx0 || ny < by0 || nx > bx1 || ny > by1 {
                continue;
            }
            let step_cost = match grid.get(nx, ny) {
                OverworldTerrain::Road => 1,
                OverworldTerrain::Plains | OverworldTerrain::SpiritValley => 3,
                OverworldTerrain::BambooForest => 5,
                OverworldTerrain::Hills | OverworldTerrain::SpiritMarsh => 7,
                OverworldTerrain::River => 15,
                OverworldTerrain::HighPeaks | OverworldTerrain::SnowPeaks => 28,
                OverworldTerrain::DeepWater => continue,
            };
            let nidx = (ny * w + nx) as usize;
            let ng = g + step_cost;
            let old_g = if sc.stamp[nidx] == st { sc.dist[nidx] } else { i32::MAX };
            if ng < old_g {
                sc.stamp[nidx] = st;
                sc.dist[nidx] = ng;
                sc.prev[nidx] = y * w + x;
                let h_est = (nx - to.0).abs() + (ny - to.1).abs();
                heap.push((Reverse(ng + h_est), ng, nx, ny));
            }
        }
    }

    if !found {
        return false;
    }
    let mut changed = false;
    let mut cur = goal_idx;
    let max_steps = (w + h) * 4;
    for _ in 0..max_steps {
        if cur < 0 || cur == start_idx {
            break;
        }
        let cx = cur % w;
        let cy = cur / w;
        let t = grid.get(cx, cy);
        if t != OverworldTerrain::DeepWater && t != OverworldTerrain::Road {
            grid.set(cx, cy, OverworldTerrain::Road);
            changed = true;
        }
        cur = sc.prev[cur as usize];
    }
    for (ex, ey) in [from, to] {
        let t = grid.get(ex, ey);
        if t != OverworldTerrain::DeepWater && t != OverworldTerrain::Road {
            grid.set(ex, ey, OverworldTerrain::Road);
            changed = true;
        }
    }
    changed
}

/// 4-way BFS strictly over `OverworldTerrain::Road` tiles within a padded bounding box.
pub(crate) fn is_road_connected_in_box(
    grid: &OverworldGrid,
    from: (i32, i32),
    to: (i32, i32),
    pad: i32,
) -> bool {
    use std::collections::VecDeque;

    let (w, h) = (grid.width(), grid.height());
    if w <= 0 || h <= 0 || !grid.in_bounds(from.0, from.1) || !grid.in_bounds(to.0, to.1) {
        return false;
    }
    if from == to {
        return true;
    }
    if grid.get(from.0, from.1) != OverworldTerrain::Road
        || grid.get(to.0, to.1) != OverworldTerrain::Road
    {
        return false;
    }
    let bx0 = (from.0.min(to.0) - pad).max(0);
    let bx1 = (from.0.max(to.0) + pad).min(w - 1);
    let by0 = (from.1.min(to.1) - pad).max(0);
    let by1 = (from.1.max(to.1) + pad).min(h - 1);
    let bw = (bx1 - bx0 + 1) as usize;
    let bh = (by1 - by0 + 1) as usize;
    let mut visited = vec![false; bw * bh];
    let idx = |x: i32, y: i32| (y - by0) as usize * bw + (x - bx0) as usize;
    let mut q = VecDeque::new();
    visited[idx(from.0, from.1)] = true;
    q.push_back(from);
    while let Some((cx, cy)) = q.pop_front() {
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let (nx, ny) = (cx + dx, cy + dy);
            if nx < bx0 || ny < by0 || nx > bx1 || ny > by1 {
                continue;
            }
            if grid.get(nx, ny) != OverworldTerrain::Road {
                continue;
            }
            let ni = idx(nx, ny);
            if visited[ni] {
                continue;
            }
            if (nx, ny) == to {
                return true;
            }
            visited[ni] = true;
            q.push_back((nx, ny));
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_explored_only_reveals_starting_site_radius() {
        let rows = vec![".".repeat(40); 30];
        let grid = OverworldGrid { rows };
        let sites = vec![
            OverworldSite {
                id: 0,
                name: "Start Village".to_string(),
                kind: SiteKind::Village,
                faction: "willow_ford".to_string(),
                biome_id: "river_village".to_string(),
                realm_biome: None,
                x: 8,
                y: 8,
                danger: 1,
                prosperity: 50,
                cleared: false,
                active_event: None,
                snapshot: None,
                discovered: true,
                procedural_tag: None,
                gate_rung_cleared: 0,
                footprint: Vec::new(),
            },
            OverworldSite {
                id: 1,
                name: "Distant Sect".to_string(),
                kind: SiteKind::Sect,
                faction: "azure_cloud_sect".to_string(),
                biome_id: "azure_cloud_sect".to_string(),
                realm_biome: None,
                x: 30,
                y: 22,
                danger: 3,
                prosperity: 80,
                cleared: false,
                active_event: None,
                snapshot: None,
                discovered: true,
                procedural_tag: None,
                gate_rung_cleared: 0,
                footprint: Vec::new(),
            },
        ];

        let explored = grid.initial_explored(&sites);
        assert_eq!(explored[8].as_bytes()[8], b'1', "starting site must be explored");
        assert_eq!(explored[22].as_bytes()[30], b'0', "distant unvisited site must stay fogged");
        for (y, row) in explored.iter().enumerate() {
            for (x, &b) in row.as_bytes().iter().enumerate() {
                if b == b'1' {
                    let dx = x as i32 - 8;
                    let dy = y as i32 - 8;
                    assert!(
                        dx * dx + dy * dy <= 7 * 7,
                        "unexpected explored cell ({x}, {y}) far from starting site (8, 8)"
                    );
                }
            }
        }
    }
}
