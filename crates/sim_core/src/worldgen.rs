//! Constrained 80x50 procedural Jianghu Overworld generator.
//!
//! Generates deterministic elevation/moisture/temperature noise maps, flows rivers,
//! solves constrained `[[site_anchor]]` placements under min/max distance and terrain rules,
//! carves A* roads bridging rivers so major landmarks stay 100% reachable on foot, and
//! scatters ~20 Poisson-disc procedural caves, tombs, herb valleys, dragon veins, and ruins
//! (half discovered, half hidden until explored, sensed, or uncovered via teahouse rumors).

use crate::content::{ContentRegistry, SiteAnchorDef};
use crate::fov::TileSet;
use crate::grid::{GridPos, TileMap};
use crate::rng::{SimRng, streams};
use crate::world_sim::{OverworldSite, SiteKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const OVERWORLD_W: i32 = 80;
pub const OVERWORLD_H: i32 = 50;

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
            Self::DeepWater => "Deep Lake (Sword-Flight)",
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

    /// Extra Overworld travel ticks when stepping onto this terrain on foot (`120..=220`).
    pub fn move_ticks(self) -> u64 {
        match self {
            Self::Road => 80,
            Self::Plains | Self::SpiritValley => 120,
            Self::BambooForest => 150,
            Self::SpiritMarsh | Self::Hills => 180,
            Self::River | Self::DeepWater | Self::HighPeaks | Self::SnowPeaks => 90,
        }
    }
}

/// Compact 80x50 terrain grid (`50` strings of `80` char codes so JSON saves remain tiny).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OverworldGrid {
    pub rows: Vec<String>,
}

impl OverworldGrid {
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        (0..OVERWORLD_W).contains(&x) && (0..OVERWORLD_H).contains(&y)
    }

    pub fn get(&self, x: i32, y: i32) -> OverworldTerrain {
        self.rows
            .get(y as usize)
            .and_then(|r| r.as_bytes().get(x as usize))
            .map_or(OverworldTerrain::Plains, |&b| OverworldTerrain::from_code(b as char))
    }

    pub fn set(&mut self, x: i32, y: i32, terrain: OverworldTerrain) {
        if !self.in_bounds(x, y) || self.rows.len() != OVERWORLD_H as usize {
            return;
        }
        let mut bytes = std::mem::take(&mut self.rows[y as usize]).into_bytes();
        if let Some(b) = bytes.get_mut(x as usize) {
            *b = terrain.code() as u8;
        }
        self.rows[y as usize] = String::from_utf8(bytes).expect("overworld terrain codes are ascii");
    }

    /// Build a live 80x50 Bevy `TileMap` matching foot or Sword-Flight passability, placing
    /// `StairsDown` on every discovered `OverworldSite` so players can descend right into them.
    pub fn to_tile_map(&self, sites: &[OverworldSite], sword_flight: bool) -> TileMap {
        let mut ascii = Vec::with_capacity(OVERWORLD_H as usize);
        for y in 0..OVERWORLD_H {
            let mut row = String::with_capacity(OVERWORLD_W as usize);
            for x in 0..OVERWORLD_W {
                let border = x == 0 || y == 0 || x == OVERWORLD_W - 1 || y == OVERWORLD_H - 1;
                let t = self.get(x, y);
                let ch = if border {
                    '#'
                } else if sites.iter().any(|s| s.discovered && s.x == x && s.y == y) {
                    '>'
                } else if sword_flight || t.walkable_on_foot() {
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

    /// Default initial fog-of-war on the 80x50 map: reveals starting radius + anchored starting sites.
    pub fn initial_explored(&self, sites: &[OverworldSite]) -> Vec<String> {
        let map = self.to_tile_map(sites, false);
        let mut set = TileSet::for_map(&map);
        for s in sites.iter().filter(|s| s.discovered) {
            let rad = if s.id == 0 { 6 } else { 2 };
            for dy in -rad..=rad {
                for dx in -rad..=rad {
                    let p = GridPos::new(s.x + dx, s.y + dy);
                    if map.in_bounds(p) && dx * dx + dy * dy <= rad * rad + 2 {
                        set.insert(p);
                    }
                }
            }
        }
        crate::dungeon::tileset_rows(&set, &map)
    }

    /// Check whether `(from_x, from_y)` can reach `(to_x, to_y)` on foot across walkable tiles & roads.
    pub fn reachable_on_foot(&self, from: (i32, i32), to: (i32, i32)) -> bool {
        if !self.in_bounds(from.0, from.1) || !self.in_bounds(to.0, to.1) {
            return false;
        }
        let mut visited = vec![false; (OVERWORLD_W * OVERWORLD_H) as usize];
        let mut q = std::collections::VecDeque::from([from]);
        visited[(from.1 * OVERWORLD_W + from.0) as usize] = true;
        while let Some((x, y)) = q.pop_front() {
            if (x, y) == to {
                return true;
            }
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx <= 0 || ny <= 0 || nx >= OVERWORLD_W - 1 || ny >= OVERWORLD_H - 1 {
                    continue;
                }
                let idx = (ny * OVERWORLD_W + nx) as usize;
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
        "sect" => SiteKind::Sect,
        "bandit_fortress" => SiteKind::BanditFortress,
        "secret_realm" => SiteKind::SecretRealm,
        _ => SiteKind::Wilds,
    }
}

/// Generate the constrained 80x50 Overworld terrain grid, anchored landmarks, A* post roads,
/// and 20 Poisson-disc procedural sites (half visible, half hidden).
pub fn generate_world_map(
    seed: u64,
    start_name: &str,
    start_kind: SiteKind,
    start_faction: &str,
    start_biome: &str,
    start_realm_biome: Option<String>,
    reg: &ContentRegistry,
) -> (OverworldGrid, Vec<OverworldSite>) {
    let mut rng = SimRng::derive(seed, streams::WORLD_SIM + 77);

    // 1. Multi-octave elevation, moisture, qi density, and mountain/river bands.
    let mut grid = OverworldGrid {
        rows: vec![".".repeat(OVERWORLD_W as usize); OVERWORLD_H as usize],
    };

    for y in 0..OVERWORLD_H {
        for x in 0..OVERWORLD_W {
            let edge_x = (x.min(OVERWORLD_W - 1 - x) as f32 / 8.0).min(1.0);
            let edge_y = (y.min(OVERWORLD_H - 1 - y) as f32 / 6.0).min(1.0);
            let e = fbm(seed ^ 0x1111, x, y, 14.0) * 0.72
                + (1.0 - edge_x * edge_y) * 0.28
                + if y < 6 { 0.14 } else { 0.0 };
            let m = fbm(seed ^ 0x2222, x + 31, y + 17, 13.0);
            let q = fbm(seed ^ 0x3333, x + 91, y + 53, 11.0);

            let border = x == 0 || y == 0 || x == OVERWORLD_W - 1 || y == OVERWORLD_H - 1;
            let terrain = if border || e >= 0.80 {
                if y < 14 { OverworldTerrain::SnowPeaks } else { OverworldTerrain::HighPeaks }
            } else if e <= 0.23 {
                OverworldTerrain::DeepWater
            } else if e >= 0.65 {
                OverworldTerrain::Hills
            } else if q >= 0.68 {
                OverworldTerrain::SpiritValley
            } else if m >= 0.66 {
                OverworldTerrain::SpiritMarsh
            } else if m >= 0.48 {
                OverworldTerrain::BambooForest
            } else {
                OverworldTerrain::Plains
            };
            grid.set(x, y, terrain);
        }
    }

    // 2. Flow 3 deterministic rivers across midlands without boxing everything off.
    for r in 0..3i32 {
        let mut rx = 14 + r * 22 + rng.range_inclusive(-4, 4);
        let ry_start = 5 + rng.below(6) as i32;
        for ry in (ry_start..).take(42) {
            if rx <= 1 || ry <= 1 || rx >= OVERWORLD_W - 2 || ry >= OVERWORLD_H - 2 {
                break;
            }
            if !matches!(grid.get(rx, ry), OverworldTerrain::HighPeaks | OverworldTerrain::SnowPeaks) {
                grid.set(rx, ry, OverworldTerrain::River);
            }
            rx = (rx + rng.range_inclusive(-1, 1)).clamp(3, OVERWORLD_W - 4);
        }
    }

    // 3. Place Start Site (`id = 0`) cleanly on an open interior plains/forest cell.
    let mut start_pos = (24, 24);
    'start_find: for radius in 0..25i32 {
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                let (x, y) = (26 + dx, 24 + dy);
                if (10..68).contains(&x)
                    && (10..40).contains(&y)
                    && matches!(
                        grid.get(x, y),
                        OverworldTerrain::Plains | OverworldTerrain::BambooForest | OverworldTerrain::Hills
                    )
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
    }];

    // 4. Solve constrained `[[site_anchor]]` placements in deterministic order.
    let mut anchors: Vec<&SiteAnchorDef> = reg.site_anchors.values().collect();
    anchors.sort_by_key(|a| (a.order, a.id.clone()));

    let mut road_targets: Vec<(i32, i32)> = Vec::new();
    for anc in anchors {
        let mut best_cell: Option<(i32, (i32, i32))> = None;
        for pass in 0..3 {
            let relax_dist = pass >= 1;
            let relax_terrain = pass >= 2;
            for y in 4..(OVERWORLD_H - 4) {
                for x in 4..(OVERWORLD_W - 4) {
                    let t = grid.get(x, y);
                    if !relax_terrain && matches!(t, OverworldTerrain::HighPeaks | OverworldTerrain::SnowPeaks | OverworldTerrain::DeepWater | OverworldTerrain::River) {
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
        let pos = best_cell.map_or((30, 24), |(_, p)| p);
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
        });
        if anc.connect_road {
            road_targets.push(pos);
        }
    }

    // Fallback when minimal mod sources omit `site_anchors` (unit test harnesses!).
    if sites.len() == 1 && reg.biomes.contains_key("market_town") {
        let pos = (start_pos.0 + 8, start_pos.1);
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
        });
        road_targets.push(pos);
    }

    // 5. Carve Dijkstra / A* Imperial Roads from Start to every `connect_road` settlement (bridging rivers).
    for target in road_targets {
        carve_overworld_road(&mut grid, start_pos, target);
    }

    // 6. Scatter ~20 Poisson-disc procedural sites (first half visible, second half hidden).
    let themes: [(&str, SiteKind, &str, &str, &str, u8); 6] = [
        ("Ancient Sword-Scar Bluff", SiteKind::Wilds, "jianghu", "jade_cloud_terrace", "qiyu_stele", 2),
        ("Emerald Herb Valley", SiteKind::Wilds, "beasts", "misty_bamboo_forest", "herb_valley", 2),
        ("Dormant Dragon Vein", SiteKind::Wilds, "beasts", "weeping_jade_caverns", "dragon_vein", 3),
        ("Mossy Cultivator Tomb", SiteKind::SecretRealm, "undead", "weeping_jade_caverns", "ancient_tomb", 4),
        ("Nine-Chain Sealed Vault", SiteKind::SecretRealm, "undead", "fallen_immortal_ruins", "sealed_ruin", 5),
        ("Cloud-Hidden Spirit Cave", SiteKind::Wilds, "beasts", "weeping_jade_caverns", "spirit_cave", 3),
    ];
    let prefixes = ["Mist", "Jade", "Whispering", "Crimson", "Broken", "Star", "Bamboo", "Frost", "Dusk", "Lotus"];
    let mut created_proc = 0usize;
    let mut attempts = 0usize;
    let mut occupied_coords: BTreeSet<(i32, i32)> = sites.iter().map(|s| (s.x, s.y)).collect();
    while created_proc < 20 && attempts < 1400 {
        attempts += 1;
        let x = rng.range_inclusive(4, OVERWORLD_W - 5);
        let y = rng.range_inclusive(4, OVERWORLD_H - 5);
        if occupied_coords.contains(&(x, y))
            || sites.iter().any(|s| (x - s.x).abs().max((y - s.y).abs()) < 5)
            || matches!(grid.get(x, y), OverworldTerrain::DeepWater | OverworldTerrain::HighPeaks | OverworldTerrain::SnowPeaks | OverworldTerrain::River)
        {
            continue;
        }
        let (title, kind, fac, default_biome, tag, danger) = themes[created_proc % themes.len()];
        let biome_id = if reg.biomes.contains_key(default_biome) {
            default_biome.to_string()
        } else if let Some(any_b) = reg.biomes.keys().next() {
            any_b.clone()
        } else {
            break;
        };
        let prefix = prefixes[(created_proc + rng.below(prefixes.len() as u32) as usize) % prefixes.len()];
        let discovered = created_proc < 10;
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
        });
        occupied_coords.insert((x, y));
        created_proc += 1;
    }

    (grid, sites)
}

fn carve_overworld_road(grid: &mut OverworldGrid, from: (i32, i32), to: (i32, i32)) {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;

    let n = (OVERWORLD_W * OVERWORLD_H) as usize;
    let mut dist = vec![i32::MAX; n];
    let mut prev = vec![-1i32; n];
    let start_idx = from.1 * OVERWORLD_W + from.0;
    let goal_idx = to.1 * OVERWORLD_W + to.0;
    dist[start_idx as usize] = 0;

    let mut heap = BinaryHeap::new();
    heap.push((Reverse(0i32), from.0, from.1));
    while let Some((Reverse(cost), x, y)) = heap.pop() {
        let cur_idx = (y * OVERWORLD_W + x) as usize;
        if cost > dist[cur_idx] {
            continue;
        }
        if x == to.0 && y == to.1 {
            break;
        }
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let (nx, ny) = (x + dx, y + dy);
            if nx <= 1 || ny <= 1 || nx >= OVERWORLD_W - 2 || ny >= OVERWORLD_H - 2 {
                continue;
            }
            let step_cost = match grid.get(nx, ny) {
                OverworldTerrain::Road => 1,
                OverworldTerrain::Plains => 2,
                OverworldTerrain::BambooForest | OverworldTerrain::SpiritValley => 3,
                OverworldTerrain::Hills | OverworldTerrain::SpiritMarsh => 4,
                OverworldTerrain::River => 8, // bridge when needed
                OverworldTerrain::DeepWater | OverworldTerrain::HighPeaks | OverworldTerrain::SnowPeaks => 40,
            };
            let nidx = (ny * OVERWORLD_W + nx) as usize;
            let ncost = cost + step_cost;
            if ncost < dist[nidx] {
                dist[nidx] = ncost;
                prev[nidx] = y * OVERWORLD_W + x;
                heap.push((Reverse(ncost), nx, ny));
            }
        }
    }

    let mut cur = goal_idx;
    for _ in 0..400 {
        if cur < 0 || cur == start_idx {
            break;
        }
        let cx = cur % OVERWORLD_W;
        let cy = cur / OVERWORLD_W;
        grid.set(cx, cy, OverworldTerrain::Road);
        cur = prev[cur as usize];
    }
    grid.set(from.0, from.1, OverworldTerrain::Road);
    grid.set(to.0, to.1, OverworldTerrain::Road);
}
