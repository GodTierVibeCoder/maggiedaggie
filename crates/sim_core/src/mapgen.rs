//! Procedural generation for active chunks, 6-province regional settlement architectures,
//! wilderness rivers & groves, and pre-furnished building role plans.

use crate::content::{MapParams, MapStyle};
use crate::grid::{Direction, GridPos, Tile, TileMap};
use crate::rng::SimRng;
use crate::worldgen::ClimateProvince;
use std::collections::{BTreeSet, VecDeque};

/// Functional role of each carved room/building inside a settlement or sect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildingRole {
    Square,
    Teahouse,
    Bathhouse,
    Smithy,
    Apothecary,
    CarpentryWorkshop,
    SilkAtelier,
    ScriptureLibrary,
    GuardBarracks,
    MerchantManor,
    Cottage,
    CaveMouth,
}

/// Axis-aligned room; `x, y` is the top-left floor cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Room {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Room {
    pub fn center(&self) -> GridPos {
        GridPos::new(self.x + self.w / 2, self.y + self.h / 2)
    }

    /// True if the rooms overlap or touch (keeps at least one wall between rooms).
    pub fn intersects(&self, other: &Room) -> bool {
        self.x - 1 <= other.x + other.w
            && self.x + self.w >= other.x - 1
            && self.y - 1 <= other.y + other.h
            && self.y + self.h >= other.y - 1
    }

    pub fn contains(&self, pos: GridPos) -> bool {
        pos.x >= self.x && pos.x < self.x + self.w && pos.y >= self.y && pos.y < self.y + self.h
    }

    /// A uniformly random floor cell inside the room.
    pub fn random_cell(&self, rng: &mut SimRng) -> GridPos {
        GridPos::new(
            rng.range_inclusive(self.x, self.x + self.w - 1),
            rng.range_inclusive(self.y, self.y + self.h - 1),
        )
    }
}

#[derive(Debug, Clone)]
pub struct GeneratedMap {
    pub map: TileMap,
    /// Rooms in carve order; `rooms[0]` is the entry room.
    pub rooms: Vec<Room>,
    /// Semantic building roles aligned to furnished interiors.
    pub buildings: Vec<(Room, BuildingRole)>,
    /// Explicit doorway tiles connecting rooms to streets/courtyards.
    pub doors: Vec<GridPos>,
    /// Open-front bazaar stall interiors generated along market avenues.
    pub stalls: Vec<Room>,
}

/// Classic rooms-and-corridors layout. Every room is connected to the previous one,
/// so the whole map is reachable. Stairs are placed by the caller (see `dungeon`).
pub fn rooms_and_corridors(params: &MapParams, rng: &mut SimRng) -> GeneratedMap {
    let mut map = TileMap::new(params.width, params.height, Tile::Wall);
    let mut rooms: Vec<Room> = Vec::new();
    let attempts = params.max_rooms * 6;

    for _ in 0..attempts {
        if rooms.len() as u32 >= params.max_rooms {
            break;
        }
        let w = rng.range_inclusive(params.room_min_size, params.room_max_size);
        let h = rng.range_inclusive(params.room_min_size, params.room_max_size);
        let x = rng.range_inclusive(1, params.width - w - 1);
        let y = rng.range_inclusive(1, params.height - h - 1);
        let room = Room { x, y, w, h };
        if rooms.iter().any(|r| r.intersects(&room)) {
            continue;
        }
        carve_room_tile(&mut map, &room, Tile::Floor);
        if let Some(prev) = rooms.last() {
            let (a, b) = (prev.center(), room.center());
            if rng.chance(50) {
                carve_h(&mut map, a.x, b.x, a.y);
                carve_v(&mut map, a.y, b.y, b.x);
            } else {
                carve_v(&mut map, a.y, b.y, a.x);
                carve_h(&mut map, a.x, b.x, b.y);
            }
        }
        rooms.push(room);
    }

    if rooms.is_empty() {
        let w = params.room_min_size.min(params.width - 2);
        let h = params.room_min_size.min(params.height - 2);
        let room = Room { x: (params.width - w) / 2, y: (params.height - h) / 2, w, h };
        carve_room_tile(&mut map, &room, Tile::Floor);
        rooms.push(room);
    }

    GeneratedMap { map, rooms, buildings: Vec::new(), doors: Vec::new(), stalls: Vec::new() }
}

/// Default Village layout (delegates to Central Jade Plains canal water-town style).
pub fn village(params: &MapParams, rng: &mut SimRng) -> GeneratedMap {
    settlement_for_province(params, ClimateProvince::CentralJadePlains, MapStyle::Village, rng)
}

/// Default Market layout (delegates to Central Jade Plains or Desert bazaar style).
pub fn market(params: &MapParams, rng: &mut SimRng) -> GeneratedMap {
    settlement_for_province(params, ClimateProvince::WesternSaltDesert, MapStyle::Market, rng)
}

/// Symmetric Daoist sect or Celestial Palace compound (`JadeFloor` courts + disciplined halls).
pub fn sect_courtyard(params: &MapParams, rng: &mut SimRng) -> GeneratedMap {
    let (w, h) = (params.width, params.height);
    let mut map = TileMap::new(w, h, Tile::Wall);
    carve_room_tile(&mut map, &Room { x: 1, y: 1, w: w - 2, h: h - 2 }, Tile::Floor);

    let mid_y = h / 2;
    let cy_w = 13.min((w - 24).max(7));
    let cy_h = 9.min((h - 18).max(7));
    let courtyard = Room { x: (w / 2 - cy_w / 2 - 4).max(8), y: mid_y - cy_h / 2, w: cy_w, h: cy_h };
    carve_room_tile(&mut map, &courtyard, Tile::JadeFloor);
    // Walkways radiating to 4 borders.
    paint_rect(&mut map, 1, mid_y - 1, w - 2, 3, Tile::PavedRoad);
    paint_rect(&mut map, courtyard.center().x - 1, 1, 3, h - 2, Tile::PavedRoad);
    carve_room_tile(&mut map, &courtyard, Tile::JadeFloor);

    if cy_w >= 9 && cy_h >= 7 {
        for (px, py) in [
            (courtyard.x, courtyard.y),
            (courtyard.x + cy_w - 1, courtyard.y),
            (courtyard.x, courtyard.y + cy_h - 1),
            (courtyard.x + cy_w - 1, courtyard.y + cy_h - 1),
        ] {
            map.set(GridPos::new(px, py), Tile::Wall);
        }
    }

    // Western spirit-gate wall with wide 3-tile central archway.
    let gate_x = (courtyard.x - 6).max(6);
    for y in 2..h - 2 {
        map.set(GridPos::new(gate_x, y), Tile::Wall);
    }
    for y in (mid_y - 2)..=(mid_y + 2) {
        map.set(GridPos::new(gate_x, y), Tile::PavedRoad);
    }

    let mut halls: Vec<Room> = Vec::new();
    let mut buildings = vec![(courtyard, BuildingRole::Square)];
    let mut doors = Vec::new();

    let hall_w = params.room_min_size.clamp(6, 9);
    let hall_h = params.room_min_size.clamp(5, 7);
    let x1 = courtyard.x - 2;
    let x2 = courtyard.x + courtyard.w - hall_w + 3;
    let ny = (courtyard.y - hall_h - 4).max(3);
    let sy = (courtyard.y + courtyard.h + 4).min(h - hall_h - 3);
    let sect_roles = [
        BuildingRole::Smithy,
        BuildingRole::Apothecary,
        BuildingRole::ScriptureLibrary,
        BuildingRole::Bathhouse,
    ];
    let mut role_i = 0;
    for hx in [x1, x2] {
        if hx >= gate_x + 2 && hx + hall_w <= w - 12 {
            if ny + hall_h + 1 < courtyard.y {
                let nh = Room { x: hx, y: ny, w: hall_w, h: hall_h };
                let role = sect_roles[role_i % sect_roles.len()];
                role_i += 1;
                build_sect_hall(&mut map, &nh, true, &mut doors, role);
                halls.push(nh);
                buildings.push((nh, role));
            }
            if sy > courtyard.y + courtyard.h + 1 {
                let sh = Room { x: hx, y: sy, w: hall_w, h: hall_h };
                let role = sect_roles[role_i % sect_roles.len()];
                role_i += 1;
                build_sect_hall(&mut map, &sh, false, &mut doors, role);
                halls.push(sh);
                buildings.push((sh, role));
            }
        }
    }

    // Outer courtyard auxiliary rooms (Carpentry, Guard Barracks, Cottages) when large enough.
    if w >= 90 {
        let extra_specs = [
            (Room { x: 8.min(gate_x - 2), y: (mid_y - 12).max(4), w: 6.min((gate_x - 10).max(4)), h: 5 }, BuildingRole::GuardBarracks, 1),
            (Room { x: courtyard.x + 2, y: 4, w: 7, h: 5 }, BuildingRole::CarpentryWorkshop, 1),
            (Room { x: courtyard.x + 2, y: h - 10, w: 7, h: 5 }, BuildingRole::Teahouse, 0),
        ];
        for (er, role, dir) in extra_specs {
            if er.w >= 4 && er.h >= 4 && er.x >= 3 && er.x + er.w < w - 10 && er.y >= 3 && er.y + er.h < h - 3 {
                let clash = halls.iter().any(|r| grow(r, 2).intersects(&er))
                    || grow(&courtyard, 2).intersects(&er)
                    || (er.x..=er.x + er.w).contains(&gate_x);
                if !clash {
                    build_architectural_house(&mut map, &er, dir, Tile::WoodFloor, &mut doors, rng);
                    halls.push(er);
                    buildings.push((er, role));
                }
            }
        }
    }

    // Eastern Grand Patriarch / Celestial Sanctuary Hall facing the courtyard.
    let gh_x = (courtyard.x + courtyard.w + 5).min(w - 19);
    let gh_w = 9.min(w - gh_x - 11);
    let gh_h = 7.min(h - 12);
    if gh_w >= 4 && gh_h >= 4 {
        let grand_hall = Room { x: gh_x, y: mid_y - gh_h / 2, w: gh_w, h: gh_h };
        let (x0, y0, x1w, y1w) = (grand_hall.x - 1, grand_hall.y - 1, grand_hall.x + grand_hall.w, grand_hall.y + grand_hall.h);
        for x in x0..=x1w {
            map.set(GridPos::new(x, y0), if (x - x0) % 3 == 2 { Tile::Window } else { Tile::Wall });
            map.set(GridPos::new(x, y1w), if (x - x0) % 3 == 2 { Tile::Window } else { Tile::Wall });
        }
        for y in y0..=y1w {
            map.set(GridPos::new(x0, y), Tile::Wall);
            map.set(GridPos::new(x1w, y), Tile::Wall);
        }
        carve_room_tile(&mut map, &grand_hall, Tile::JadeFloor);
        for y in (mid_y - 1)..=(mid_y + 1) {
            let d = GridPos::new(x0, y);
            map.set(d, Tile::JadeFloor);
            if y == mid_y {
                doors.push(d);
            }
        }
        map.set(GridPos::new(x1w, mid_y), Tile::JadeFloor);
        halls.push(grand_hall);
        buildings.push((grand_hall, BuildingRole::MerchantManor));
    }

    let _ = rng.below(1);
    let cave = Room { x: w - 6, y: (mid_y - 1).clamp(3, (h - 6).max(3)), w: 3, h: 3 };
    carve_cave_alcove(&mut map, &cave);
    buildings.push((cave, BuildingRole::CaveMouth));

    let mut rooms = vec![courtyard];
    rooms.extend(halls);
    rooms.push(cave);
    ensure_settlement_connected(&mut map, &rooms);
    open_surface_borders(&mut map);
    GeneratedMap { map, rooms, buildings, doors, stalls: Vec::new() }
}

/// Scale sect mountain-peak compounds by overworld footprint (`1..=4` tiles):
/// - `1` tile: Minor outpost (`104x68`)
/// - `2` tiles: Established sect (`sect_courtyard` baseline unchanged)
/// - `3` tiles: Grand 2-Peak sect across a Cloud-Sea chasm (`148x96`)
/// - `4+` tiles: Supreme 5-Peak Great Sect metropolis (`168x108`)
pub fn sect_peaks_for_tier(base_params: &MapParams, tile_span: usize, rng: &mut SimRng) -> GeneratedMap {
    if tile_span <= 1 {
        let mut p = *base_params;
        p.width = 104;
        p.height = 68;
        return sect_courtyard(&p, rng);
    }
    if tile_span == 2 {
        return sect_courtyard(base_params, rng);
    }
    let (w, h) = if tile_span >= 4 { (168, 108) } else { (148, 96) };
    let mut map = TileMap::new(w, h, Tile::Wall);
    carve_room_tile(&mut map, &Room { x: 1, y: 1, w: w - 2, h: h - 2 }, Tile::Floor);

    let mid_y = h / 2;
    let chasm_x = (w * 56 / 100).clamp(60, w - 50);

    // Main East-West Mountain Gate Avenue & Western Gate Wall.
    paint_rect(&mut map, 1, mid_y - 1, w - 2, 3, Tile::PavedRoad);

    // Cloud-Sea Chasm dividing Outer/Side Peaks from Inner Sanctuary Peak!
    paint_rect(&mut map, chasm_x, 2, 3, h - 4, Tile::CanalWater);
    // Twin/Triple White-Jade Cloud Bridges spanning the chasm cleanly over the avenue.
    paint_rect(&mut map, chasm_x, mid_y - 2, 3, 5, Tile::Bridge);
    let upper_by = (h / 4).clamp(14, mid_y - 12);
    paint_rect(&mut map, chasm_x, upper_by, 3, 3, Tile::Bridge);
    if tile_span >= 4 {
        let lower_by = (h * 3 / 4).clamp(mid_y + 10, h - 16);
        paint_rect(&mut map, chasm_x, lower_by, 3, 3, Tile::Bridge);
    }

    let gate_x = 18;
    for y in 2..h - 2 {
        map.set(GridPos::new(gate_x, y), Tile::Wall);
    }
    for y in (mid_y - 2)..=(mid_y + 2) {
        map.set(GridPos::new(gate_x, y), Tile::PavedRoad);
    }

    // Outer Disciple Courtyard & Paved Sparring Ring (rooms[0] landing on West side).
    let outer_sq = Room { x: gate_x + 8, y: mid_y - 6, w: 15, h: 12 };
    carve_room_tile(&mut map, &outer_sq, Tile::PavedRoad);
    paint_rect(&mut map, outer_sq.x + 3, outer_sq.y + 3, outer_sq.w - 6, outer_sq.h - 6, Tile::JadeFloor);
    paint_rect(&mut map, outer_sq.center().x - 1, 8, 3, h - 16, Tile::PavedRoad);

    // Central Jade Assembly Plaza (East side of the Cloud-Sea Chasm).
    let inner_sq = Room { x: chasm_x + 8, y: mid_y - 7, w: 17, h: 14 };
    carve_room_tile(&mut map, &inner_sq, Tile::JadeFloor);
    paint_rect(&mut map, inner_sq.center().x - 1, 10, 3, h - 20, Tile::PavedRoad);
    carve_room_tile(&mut map, &inner_sq, Tile::JadeFloor);

    let mut buildings = vec![(outer_sq, BuildingRole::Square), (inner_sq, BuildingRole::Square)];
    let mut doors = Vec::new();
    let mut halls = vec![inner_sq];

    // West Side Halls: Outer Disciple Barracks, NW Pill/Herb Peak, SW Sword/Forge Peak.
    let west_halls: &[(i32, i32, i32, i32, bool, BuildingRole)] = if tile_span >= 4 {
        &[
            (gate_x + 6, 12, 11, 7, true, BuildingRole::Apothecary),
            (gate_x + 22, 12, 11, 7, true, BuildingRole::Bathhouse),
            (gate_x + 6, h - 20, 11, 7, false, BuildingRole::Smithy),
            (gate_x + 22, h - 20, 11, 7, false, BuildingRole::CarpentryWorkshop),
            (chasm_x - 18, mid_y - 14, 11, 7, true, BuildingRole::GuardBarracks),
            (chasm_x - 18, mid_y + 7, 11, 7, false, BuildingRole::Teahouse),
        ]
    } else {
        &[
            (gate_x + 6, 14, 10, 7, true, BuildingRole::Apothecary),
            (gate_x + 6, h - 22, 10, 7, false, BuildingRole::Smithy),
            (chasm_x - 16, mid_y - 12, 10, 7, true, BuildingRole::GuardBarracks),
            (chasm_x - 16, mid_y + 6, 10, 7, false, BuildingRole::Teahouse),
        ]
    };
    for &(hx, hy, hw, hh, open_south, role) in west_halls {
        let r = Room { x: hx, y: hy, w: hw, h: hh };
        if r.x >= gate_x + 2 && r.x + r.w < chasm_x - 2 && r.y >= 4 && r.y + r.h <= h - 5 {
            build_sect_hall(&mut map, &r, open_south, &mut doors, role);
            halls.push(r);
            buildings.push((r, role));
        }
    }
    // Steaming Hot-Spring Spirit Pool on the Pill/Herb Peak!
    paint_rect(&mut map, gate_x + 36, 14, 4, 4, Tile::HotSpring);

    // East Inner Peak Halls: Scripture Tower, Silk Atelier, Elder/Patriarch Sanctuary.
    let east_halls: &[(i32, i32, i32, i32, bool, BuildingRole)] = if tile_span >= 4 {
        &[
            (inner_sq.x + 2, 12, 12, 8, true, BuildingRole::ScriptureLibrary),
            (inner_sq.x + 2, h - 21, 12, 8, false, BuildingRole::Bathhouse),
            (inner_sq.x + inner_sq.w + 8, 18, 11, 8, true, BuildingRole::SilkAtelier),
            (inner_sq.x + inner_sq.w + 8, h - 26, 11, 8, false, BuildingRole::MerchantManor),
        ]
    } else {
        &[
            (inner_sq.x + 2, 14, 11, 7, true, BuildingRole::ScriptureLibrary),
            (inner_sq.x + 2, h - 22, 11, 7, false, BuildingRole::Bathhouse),
        ]
    };
    for &(hx, hy, hw, hh, open_south, role) in east_halls {
        let r = Room { x: hx, y: hy, w: hw, h: hh };
        if r.x > chasm_x + 4 && r.x + r.w < w - 12 && r.y >= 4 && r.y + r.h <= h - 5 {
            build_sect_hall(&mut map, &r, open_south, &mut doors, role);
            halls.push(r);
            buildings.push((r, role));
        }
    }

    // Grand Patriarch Sanctuary Hall facing the Central Jade Assembly Plaza.
    let ph_x = (inner_sq.x + inner_sq.w + 7).min(w - 26);
    let ph = Room { x: ph_x, y: mid_y - 6, w: 12, h: 12 };
    if ph.x + ph.w < w - 8 {
        let (x0, y0, x1, y1) = (ph.x - 1, ph.y - 1, ph.x + ph.w, ph.y + ph.h);
        for x in x0..=x1 {
            map.set(GridPos::new(x, y0), if (x - x0) % 3 == 2 { Tile::Window } else { Tile::Wall });
            map.set(GridPos::new(x, y1), if (x - x0) % 3 == 2 { Tile::Window } else { Tile::Wall });
        }
        for y in y0..=y1 {
            map.set(GridPos::new(x0, y), Tile::Wall);
            map.set(GridPos::new(x1, y), Tile::Wall);
        }
        carve_room_tile(&mut map, &ph, Tile::JadeFloor);
        for y in (mid_y - 1)..=(mid_y + 1) {
            map.set(GridPos::new(x0, y), Tile::JadeFloor);
        }
        doors.push(GridPos::new(x0, mid_y));
        halls.push(ph);
        buildings.push((ph, BuildingRole::MerchantManor));
    }

    let _ = rng.below(1);
    let cave = Room { x: w - 7, y: (mid_y - 1).clamp(4, h - 8), w: 3, h: 3 };
    carve_cave_alcove(&mut map, &cave);
    buildings.push((cave, BuildingRole::CaveMouth));

    let mut rooms = vec![outer_sq];
    rooms.extend(halls);
    rooms.push(cave);
    ensure_settlement_connected(&mut map, &rooms);
    open_surface_borders(&mut map);
    GeneratedMap { map, rooms, buildings, doors, stalls: Vec::new() }
}

/// Monumental walled Imperial Capital metropolis (`144x96`): double vermilion ramparts,
/// 5-tile Jade-inlaid Dragon Boulevard, Golden Palace Moat with 3 White-Jade Bridges,
/// northern Forbidden Dragon-Throne Palace compound, 12 Bazaar stalls, and 16 ward buildings.
pub fn imperial_capital_metropolis(params: &MapParams, rng: &mut SimRng) -> GeneratedMap {
    let (w, h) = (params.width.max(120), params.height.max(84));
    let mut map = TileMap::new(w, h, Tile::Wall);
    carve_room_tile(&mut map, &Room { x: 1, y: 1, w: w - 2, h: h - 2 }, Tile::Floor);

    let cx = w / 2;
    let cy = (h / 2).clamp(46, h - 20);

    // 1. Double Outer Vermilion City Ramparts spanning x = 5..=w-6, y = 4..=h-5.
    for x in 5..=w - 6 {
        map.set(GridPos::new(x, 4), Tile::Wall);
        map.set(GridPos::new(x, 5), Tile::Wall);
        map.set(GridPos::new(x, h - 6), Tile::Wall);
        map.set(GridPos::new(x, h - 5), Tile::Wall);
    }
    for y in 4..=h - 5 {
        map.set(GridPos::new(5, y), Tile::Wall);
        map.set(GridPos::new(6, y), Tile::Wall);
        map.set(GridPos::new(w - 7, y), Tile::Wall);
        map.set(GridPos::new(w - 6, y), Tile::Wall);
    }

    // 2. Grand Imperial Avenues cutting cardinal gates through the Outer City Walls.
    // 5-tile North-South Dragon-Scale Boulevard with central Jade imperial spine.
    paint_rect(&mut map, cx - 2, 1, 5, h - 2, Tile::PavedRoad);
    paint_rect(&mut map, cx, 7, 1, h - 14, Tile::JadeFloor);
    // 3-tile East-West Grand Commercial Avenue (aligned cleanly with h / 2).
    paint_rect(&mut map, 1, cy - 1, w - 2, 3, Tile::PavedRoad);
    // Symmetrical lateral N-S Ward Boulevards & E-W Southern Ministry Street.
    let wx_l = (cx - 28).max(14);
    let wx_r = (cx + 26).min(w - 16);
    paint_rect(&mut map, wx_l, 36, 2, h - 43, Tile::PavedRoad);
    paint_rect(&mut map, wx_r, 36, 2, h - 43, Tile::PavedRoad);
    let sy_ave = (cy + 18).min(h - 14);
    paint_rect(&mut map, 8, sy_ave, w - 16, 2, Tile::PavedRoad);

    // 3. Golden Palace Moat & Three White-Jade Bridges (y = 32..=34).
    paint_rect(&mut map, 8, 32, w - 16, 3, Tile::CanalWater);
    paint_rect(&mut map, cx - 2, 32, 5, 3, Tile::Bridge);
    paint_rect(&mut map, cx - 20, 32, 3, 3, Tile::Bridge);
    paint_rect(&mut map, cx + 18, 32, 3, 3, Tile::Bridge);

    // 4. Northern Forbidden Palace Compound (x = 18..=w-19, y = 7..=30).
    let px0 = 18;
    let px1 = w - 19;
    for x in px0..=px1 {
        map.set(GridPos::new(x, 7), Tile::Wall);
        let south_tile = if (x - px0) % 4 == 2 { Tile::Window } else { Tile::Wall };
        map.set(GridPos::new(x, 30), south_tile);
    }
    for y in 7..=30 {
        map.set(GridPos::new(px0, y), Tile::Wall);
        map.set(GridPos::new(px1, y), Tile::Wall);
    }
    // Open palace gateways aligned with all 3 Jade Bridges + northern Xuanwu Gate.
    for x in (cx - 2)..=(cx + 2) {
        map.set(GridPos::new(x, 30), Tile::JadeFloor);
    }
    for x in (cx - 20)..=(cx - 18) {
        map.set(GridPos::new(x, 30), Tile::PavedRoad);
    }
    for x in (cx + 18)..=(cx + 20) {
        map.set(GridPos::new(x, 30), Tile::PavedRoad);
    }
    for x in (cx - 1)..=(cx + 1) {
        map.set(GridPos::new(x, 7), Tile::PavedRoad);
    }

    let mut buildings: Vec<(Room, BuildingRole)> = Vec::new();
    let mut doors: Vec<GridPos> = Vec::new();
    let mut extra_rooms: Vec<Room> = Vec::new();

    // Grand Taihe Palace Courtyard.
    let taihe = Room { x: cx - 11, y: 19, w: 23, h: 9 };
    carve_room_tile(&mut map, &taihe, Tile::JadeFloor);
    paint_rect(&mut map, cx - 2, 28, 5, 2, Tile::JadeFloor);
    buildings.push((taihe, BuildingRole::Square));
    extra_rooms.push(taihe);

    // Forbidden Dragon-Throne Hall facing Taihe Courtyard.
    let throne_hall = Room { x: cx - 9, y: 9, w: 19, h: 8 };
    let (tx0, ty0, tx1, ty1) = (
        throne_hall.x - 1,
        throne_hall.y - 1,
        throne_hall.x + throne_hall.w,
        throne_hall.y + throne_hall.h,
    );
    for x in tx0..=tx1 {
        let win = x > tx0 + 1 && x < tx1 - 1 && (x - tx0) % 3 == 0;
        map.set(GridPos::new(x, ty0), if win { Tile::Window } else { Tile::Wall });
        map.set(GridPos::new(x, ty1), if win { Tile::Window } else { Tile::Wall });
    }
    for y in ty0..=ty1 {
        map.set(GridPos::new(tx0, y), Tile::Wall);
        map.set(GridPos::new(tx1, y), Tile::Wall);
    }
    carve_room_tile(&mut map, &throne_hall, Tile::JadeFloor);
    for dx in (cx - 1)..=(cx + 1) {
        map.set(GridPos::new(dx, ty1), Tile::JadeFloor);
    }
    doors.push(GridPos::new(cx, ty1));
    buildings.push((throne_hall, BuildingRole::MerchantManor));
    extra_rooms.push(throne_hall);

    // 4 Forbidden Palace Wing Halls + Royal Hot-Spring Garden Pool.
    let wing_specs = [
        (Room { x: 22, y: 9, w: 9, h: 6 }, true, BuildingRole::ScriptureLibrary),
        (Room { x: w - 31, y: 9, w: 9, h: 6 }, true, BuildingRole::Apothecary),
        (Room { x: 22, y: 20, w: 8, h: 6 }, false, BuildingRole::Smithy),
        (Room { x: w - 30, y: 20, w: 8, h: 6 }, false, BuildingRole::Bathhouse),
    ];
    for (wr, open_south, role) in wing_specs {
        build_sect_hall(&mut map, &wr, open_south, &mut doors, role);
        buildings.push((wr, role));
        extra_rooms.push(wr);
    }
    paint_rect(&mut map, w - 35, 21, 3, 3, Tile::HotSpring);

    // 5. Bridgehead Imperial Plaza (rooms[0] landing: sees Moat, White-Jade Bridge, Palace & Bazaar).
    let plaza = Room { x: cx - 6, y: 36, w: 13, h: 7 };
    carve_room_tile(&mut map, &plaza, Tile::PavedRoad);
    paint_rect(&mut map, cx - 1, 36, 3, 7, Tile::JadeFloor);
    buildings.push((plaza, BuildingRole::Square));

    // 6. 12 Open-Front Grand Imperial Bazaar Stalls along the East-West Commercial Avenue.
    let mut stalls: Vec<Room> = Vec::new();
    let stall_xs = [cx - 22, cx - 17, cx - 12, cx + 10, cx + 15, cx + 20];
    for sx in stall_xs {
        for (open_south, sy) in [(true, cy - 4), (false, cy + 3)] {
            let st = Room { x: sx, y: sy, w: 3, h: 2 };
            if st.x > 8 && st.x + st.w < w - 12 && st.y > 35 && st.y + st.h < h - 8 {
                build_open_stall(&mut map, &st, open_south);
                stalls.push(st);
            }
        }
    }

    // 7. Ordered Six-Ministries Yamens, Guilds & Noble Manors across the 4 city wards + 2 Gatehouse Barracks.
    let ward_specs: &[(i32, i32, i32, i32, u32, Tile, BuildingRole)] = &[
        // NW & SW outer-west wards (x = 12..=38)
        (12, 54, 10, 6, 0, Tile::WoodFloor, BuildingRole::GuardBarracks),
        (26, 54, 10, 6, 0, Tile::JadeFloor, BuildingRole::ScriptureLibrary),
        (12, 70, 10, 6, 0, Tile::WoodFloor, BuildingRole::Teahouse),
        (26, 70, 10, 6, 0, Tile::WoodFloor, BuildingRole::SilkAtelier),
        // Mid-west ward (x = 48..=66)
        (49, 54, 8, 6, 0, Tile::WoodFloor, BuildingRole::CarpentryWorkshop),
        (59, 54, 7, 6, 0, Tile::WoodFloor, BuildingRole::Smithy),
        (49, 70, 8, 6, 0, Tile::WoodFloor, BuildingRole::Apothecary),
        (59, 70, 7, 6, 0, Tile::JadeFloor, BuildingRole::Bathhouse),
        // Mid-east ward (x = 78..=96)
        (78, 54, 8, 6, 0, Tile::JadeFloor, BuildingRole::MerchantManor),
        (88, 54, 7, 6, 0, Tile::WoodFloor, BuildingRole::Teahouse),
        (78, 70, 8, 6, 0, Tile::WoodFloor, BuildingRole::Cottage),
        (88, 70, 7, 6, 0, Tile::WoodFloor, BuildingRole::CarpentryWorkshop),
        // NE & SE outer-east wards (x = 104..=130)
        (104, 54, 10, 6, 0, Tile::WoodFloor, BuildingRole::SilkAtelier),
        (118, 54, 10, 6, 0, Tile::WoodFloor, BuildingRole::Smithy),
        (104, 70, 10, 6, 0, Tile::JadeFloor, BuildingRole::MerchantManor),
        (118, 70, 10, 6, 0, Tile::WoodFloor, BuildingRole::Cottage),
        // Flanking South Vermilion Gatehouse Barracks.
        (cx - 12, h - 14, 7, 5, 1, Tile::WoodFloor, BuildingRole::GuardBarracks),
        (cx + 6, h - 14, 7, 5, 1, Tile::WoodFloor, BuildingRole::GuardBarracks),
    ];
    for &(bx, by, bw, bh, dir, ft, role) in ward_specs {
        let r = Room { x: bx, y: by, w: bw, h: bh };
        if r.x >= 8 && r.x + r.w <= w - 8 && r.y >= 36 && r.y + r.h <= h - 7 {
            build_architectural_house(&mut map, &r, dir, ft, &mut doors, rng);
            buildings.push((r, role));
            extra_rooms.push(r);
        }
    }

    // 8. Eastern Undercity Catacombs Alcove inside the outer wall (pushed last for StairsDown).
    let cave = Room { x: w - 11, y: (cy - 6).clamp(36, h - 12), w: 3, h: 3 };
    carve_cave_alcove(&mut map, &cave);
    buildings.push((cave, BuildingRole::CaveMouth));

    let mut rooms = vec![plaza];
    rooms.extend(extra_rooms);
    rooms.extend(stalls.clone());
    rooms.push(cave);
    ensure_settlement_connected(&mut map, &rooms);
    open_surface_borders(&mut map);
    GeneratedMap { map, rooms, buildings, doors, stalls }
}

/// Generate a province-unique settlement (`CentralJadePlains`, `WesternSaltDesert`,
/// `NorthernFrozenPeaks`, `SouthernMiasmaRainforest`, `SunderedHeavenfallBadlands`, `EasternDragonSea`).
pub fn settlement_for_province(
    params: &MapParams,
    province: ClimateProvince,
    style: MapStyle,
    rng: &mut SimRng,
) -> GeneratedMap {
    let (w, h) = (params.width, params.height);
    let mut map = TileMap::new(w, h, Tile::Wall);
    carve_room_tile(&mut map, &Room { x: 1, y: 1, w: w - 2, h: h - 2 }, Tile::Floor);

    let cx = w / 2 - 2;
    let cy = h / 2;
    let sq_w = if style == MapStyle::Market { 11 } else { 9 }.min((w - 16).max(5));
    let sq_h = if style == MapStyle::Market { 9 } else { 7 }.min((h - 14).max(5));
    let square = Room { x: (cx - sq_w / 2).max(6), y: (cy - sq_h / 2).max(5), w: sq_w, h: sq_h };
    carve_room_tile(&mut map, &square, Tile::PavedRoad);

    // Main north-south and east-west avenues.
    paint_rect(&mut map, 1, cy - 1, w - 2, 3, Tile::PavedRoad);
    paint_rect(&mut map, square.center().x - 1, 1, 3, h - 2, Tile::PavedRoad);

    let cave = Room { x: w - 6, y: rng.range_inclusive(4, (h - 7).max(4)), w: 3, h: 3 };
    let mut buildings = vec![(square, BuildingRole::Square)];
    let mut doors = Vec::new();
    let mut water_or_reserve: Vec<Room> = Vec::new();

    // Regional landscape signature!
    match province {
        ClimateProvince::CentralJadePlains => {
            // Jiangnan Canal Water-Town: shimmering canals bisected by stone Bridges.
            let canal_x = (square.x + square.w + 6).min(w - 14);
            if canal_x > square.x + square.w + 2 {
                paint_rect(&mut map, canal_x, 2, 3, h - 4, Tile::CanalWater);
                // Bridges across the canal cleanly linking road & houses!
                for by in [cy - 1, cy, cy + 1, (h / 4).max(4), (h * 3 / 4).min(h - 5)] {
                    paint_rect(&mut map, canal_x, by, 3, 1, Tile::Bridge);
                }
                water_or_reserve.push(Room { x: canal_x - 1, y: 1, w: 5, h: h - 2 });
            }
            if h >= 50 {
                let sc_y = (cy + 12).min(h - 10);
                paint_rect(&mut map, 3, sc_y, w - 12, 2, Tile::CanalWater);
                for bx in [square.center().x - 1, square.center().x, square.center().x + 1, w / 4, w * 3 / 4] {
                    if bx > 1 && bx < w - 10 {
                        paint_rect(&mut map, bx, sc_y, 2, 2, Tile::Bridge);
                    }
                }
                water_or_reserve.push(Room { x: 2, y: sc_y - 1, w: w - 10, h: 4 });
            }
        }
        ClimateProvince::WesternSaltDesert => {
            // Oasis Caravanserai: outer mud-brick rampart with 4 gates & central desert Oasis spring!
            if w >= 60 && h >= 40 {
                for x in 5..w - 5 {
                    if (x - cx).abs() > 2 {
                        map.set(GridPos::new(x, 4), Tile::Wall);
                        map.set(GridPos::new(x, h - 5), Tile::Wall);
                    }
                }
                for y in 4..h - 4 {
                    if (y - cy).abs() > 2 {
                        map.set(GridPos::new(5, y), Tile::Wall);
                        map.set(GridPos::new(w - 6, y), Tile::Wall);
                    }
                }
                water_or_reserve.push(Room { x: 4, y: 3, w: w - 8, h: 3 });
                water_or_reserve.push(Room { x: 4, y: h - 6, w: w - 8, h: 3 });
            }
            let oasis = Room { x: square.x + 2, y: square.y + 2, w: 3, h: 2 };
            paint_rect(&mut map, oasis.x, oasis.y, oasis.w, oasis.h, Tile::HotSpring);
        }
        ClimateProvince::NorthernFrozenPeaks => {
            // Frozen-Peak Hot-Spring Stronghold: steaming outdoor geothermal spring lake beside stone bridge.
            let pool = Room { x: (square.x - 10).max(5), y: (cy + 5).min(h - 14), w: 7, h: 5 };
            paint_rect(&mut map, pool.x, pool.y, pool.w, pool.h, Tile::HotSpring);
            paint_rect(&mut map, pool.x - 1, pool.y - 1, pool.w + 2, 1, Tile::PavedRoad);
            water_or_reserve.push(Room { x: pool.x - 2, y: pool.y - 2, w: pool.w + 4, h: pool.h + 4 });
        }
        ClimateProvince::SouthernMiasmaRainforest => {
            // Stilt-Walk Rainforest Village: twin marsh pools crisscrossed by elevated bamboo boardwalks!
            for (mx, my) in [(square.x - 11, 6), (square.x + square.w + 4, h - 18)] {
                if mx >= 4 && mx + 9 < w - 10 && my >= 4 && my + 8 < h - 4 {
                    paint_rect(&mut map, mx, my, 9, 8, Tile::CanalWater);
                    paint_rect(&mut map, mx, my + 3, 9, 2, Tile::Bridge);
                    paint_rect(&mut map, mx + 4, my, 2, 8, Tile::Bridge);
                    water_or_reserve.push(Room { x: mx - 1, y: my - 1, w: 11, h: 10 });
                }
            }
        }
        ClimateProvince::SunderedHeavenfallBadlands => {
            // Cliff-Carved Quarry & Crater Town: basalt outcrop ridges & deep quarry plaza.
            for idx in 0..8 {
                let rx = rng.range_inclusive(6, (w - 16).max(6));
                let ry = rng.range_inclusive(5, (h - 10).max(5));
                let rock = Room { x: rx, y: ry, w: 3, h: 2 };
                if !grow(&rock, 2).intersects(&square) && (ry - cy).abs() > 3 && (rx - square.center().x).abs() > 3 {
                    paint_rect(&mut map, rock.x, rock.y, rock.w, rock.h, Tile::Wall);
                    water_or_reserve.push(grow(&rock, 1));
                }
                let _ = idx;
            }
        }
        ClimateProvince::EasternDragonSea => {
            // Coastal Harbor & Floating-Dock Port: eastern sea bay with 2 wooden piers projecting out!
            let sea_x = (w - 18).max(square.x + square.w + 6);
            if sea_x < w - 10 {
                paint_rect(&mut map, sea_x, 2, w - 9 - sea_x, h - 4, Tile::CanalWater);
                // Keep cave mouth corridor & main east road head dry!
                paint_rect(&mut map, sea_x, cy - 1, w - 2 - sea_x, 3, Tile::Bridge);
                let pier2_y = (cy - 10).max(5);
                paint_rect(&mut map, sea_x, pier2_y, w - 11 - sea_x, 2, Tile::Bridge);
                // Moored junk ship wooden deck floating in harbor!
                let deck = Room { x: sea_x + 2, y: (cy + 5).min(h - 10), w: 5.min((w - sea_x - 11).max(3)), h: 4 };
                if deck.w >= 3 {
                    carve_room_tile(&mut map, &deck, Tile::WoodFloor);
                    paint_rect(&mut map, sea_x, deck.y + 1, 2, 1, Tile::Bridge);
                }
                water_or_reserve.push(Room { x: sea_x - 1, y: 1, w: w - sea_x - 5, h: h - 2 });
            }
        }
    }

    // Open-front market stalls along east-west avenue when Market or central plains/desert/sea.
    let mut stalls: Vec<Room> = Vec::new();
    if style == MapStyle::Market || matches!(province, ClimateProvince::WesternSaltDesert | ClimateProvince::EasternDragonSea) {
        let candidates = [
            square.x - 10,
            square.x - 5,
            square.x + square.w + 2,
            square.x + square.w + 7,
        ];
        for sx in candidates {
            if sx < 7 || sx + 4 >= w - 12 {
                continue;
            }
            for (open_south, sy) in [(true, cy - 4), (false, cy + 3)] {
                let st = Room { x: sx, y: sy, w: 3, h: 2 };
                if st.y >= 5
                    && st.y + st.h <= h - 5
                    && !grow(&st, 1).intersects(&grow(&cave, 2))
                    && !water_or_reserve.iter().any(|r| grow(&st, 1).intersects(r))
                {
                    build_open_stall(&mut map, &st, open_south);
                    stalls.push(st);
                }
            }
        }
    }

    // Houses & Workshops cleanly laid out with regional flooring & role diversity.
    let roles_cycle: &[BuildingRole] = match province {
        ClimateProvince::NorthernFrozenPeaks => &[
            BuildingRole::Bathhouse,
            BuildingRole::Teahouse,
            BuildingRole::Smithy,
            BuildingRole::CarpentryWorkshop,
            BuildingRole::GuardBarracks,
            BuildingRole::MerchantManor,
            BuildingRole::Apothecary,
            BuildingRole::Cottage,
        ],
        ClimateProvince::SunderedHeavenfallBadlands => &[
            BuildingRole::Smithy,
            BuildingRole::CarpentryWorkshop,
            BuildingRole::GuardBarracks,
            BuildingRole::Teahouse,
            BuildingRole::Smithy,
            BuildingRole::MerchantManor,
            BuildingRole::Apothecary,
            BuildingRole::Cottage,
        ],
        _ => &[
            BuildingRole::Teahouse,
            BuildingRole::Smithy,
            BuildingRole::Apothecary,
            BuildingRole::CarpentryWorkshop,
            BuildingRole::SilkAtelier,
            BuildingRole::Bathhouse,
            BuildingRole::ScriptureLibrary,
            BuildingRole::GuardBarracks,
            BuildingRole::MerchantManor,
            BuildingRole::Cottage,
        ],
    };

    let mut houses: Vec<Room> = Vec::new();
    let ave_band = Room { x: 1, y: cy - 2, w: w - 2, h: 5 };
    let vroad_band = Room { x: square.center().x - 2, y: 1, w: 5, h: h - 2 };
    for attempt in 0..(params.max_rooms * 24) {
        if houses.len() as u32 >= params.max_rooms {
            break;
        }
        let iw = rng.range_inclusive(params.room_min_size.max(4), params.room_max_size.max(5));
        let ih = rng.range_inclusive(params.room_min_size.max(4), params.room_max_size.min(params.room_min_size + 3).max(4));
        let x = rng.range_inclusive(7, (w - iw - 12).max(7));
        let y = rng.range_inclusive(6, (h - ih - 7).max(6));
        let interior = Room { x, y, w: iw, h: ih };
        let spaced = grow(&interior, 2);
        let blocked = grow(&interior, 1).intersects(&grow(&square, 2))
            || grow(&interior, 1).intersects(&grow(&cave, 3))
            || grow(&interior, 1).intersects(&ave_band)
            || grow(&interior, 1).intersects(&vroad_band)
            || stalls.iter().any(|s| grow(s, 2).intersects(&interior))
            || water_or_reserve.iter().any(|r| grow(&interior, 1).intersects(r))
            || houses.iter().any(|o| o.intersects(&spaced));
        if blocked {
            continue;
        }
        let role = roles_cycle[houses.len() % roles_cycle.len()];
        let floor_tile = if matches!(role, BuildingRole::Bathhouse | BuildingRole::ScriptureLibrary | BuildingRole::MerchantManor) {
            Tile::JadeFloor
        } else {
            Tile::WoodFloor
        };
        let door_dir = if interior.center().y < cy { 1 } else { 0 };
        if role == BuildingRole::ScriptureLibrary && interior.w >= 5 && interior.h >= 5 {
            build_octagonal_pavilion(&mut map, &interior, door_dir == 1, floor_tile, &mut doors);
        } else {
            build_architectural_house(&mut map, &interior, door_dir, floor_tile, &mut doors, rng);
        }
        if matches!(role, BuildingRole::MerchantManor | BuildingRole::Teahouse) && interior.w >= 5 && interior.h >= 5 {
            add_siheyuan_courtyard_accent(&mut map, &interior, door_dir == 1);
        } else if matches!(role, BuildingRole::Cottage | BuildingRole::Apothecary) {
            add_fenced_yard_beside(&mut map, &interior, role == BuildingRole::Apothecary, &water_or_reserve, &square, &cave);
        }
        houses.push(interior);
        buildings.push((interior, role));
        let _ = attempt;
    }

    // Phase 10 town topology flair (4 distinct organic town characters).
    let topo = ((province as u32).wrapping_mul(3) + rng.range_inclusive(0, 3) as u32) % 4;
    match topo {
        0 => apply_river_bend_canal_flair(&mut map, w, h, cy, &square, &houses, &cave),
        1 => apply_ring_plaza_flair(&mut map, &square, &houses),
        2 => apply_terraced_hillside_flair(&mut map, w, h, cy, &square, &houses, &cave),
        _ => apply_crooked_post_road_flair(&mut map, w, h, cy, &square, &houses, &cave),
    }

    carve_cave_alcove(&mut map, &cave);
    buildings.push((cave, BuildingRole::CaveMouth));

    let mut rooms = vec![square];
    let stalls_out = stalls.clone();
    rooms.extend(stalls);
    rooms.extend(houses);
    rooms.push(cave);
    ensure_settlement_connected(&mut map, &rooms);
    open_surface_borders(&mut map);
    GeneratedMap { map, rooms, buildings, doors, stalls: stalls_out }
}

/// Phase 10: Town layout topology archetype.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TownTopology {
    RiverBendCanal,
    RingPlazaMarket,
    TerracedHillside,
    CrookedPostRoad,
}

impl TownTopology {
    pub const ALL: [Self; 4] = [
        Self::RiverBendCanal,
        Self::RingPlazaMarket,
        Self::TerracedHillside,
        Self::CrookedPostRoad,
    ];
}

/// Apply a chosen `TownTopology` pass cleanly on an already-laid-out settlement map.
pub fn apply_town_topology_for_test(
    params: &MapParams,
    province: ClimateProvince,
    style: MapStyle,
    topo: TownTopology,
    rng: &mut SimRng,
) -> GeneratedMap {
    let mut g = settlement_for_province(params, province, style, rng);
    let (w, h) = (g.map.width(), g.map.height());
    let square = g.rooms[0];
    let cave = g.rooms.last().copied().unwrap_or(square);
    let houses: Vec<Room> = g.buildings.iter().filter(|(_, r)| *r != BuildingRole::Square && *r != BuildingRole::CaveMouth).map(|(r, _)| *r).collect();
    match topo {
        TownTopology::RiverBendCanal => apply_river_bend_canal_flair(&mut g.map, w, h, h / 2, &square, &houses, &cave),
        TownTopology::RingPlazaMarket => apply_ring_plaza_flair(&mut g.map, &square, &houses),
        TownTopology::TerracedHillside => apply_terraced_hillside_flair(&mut g.map, w, h, h / 2, &square, &houses, &cave),
        TownTopology::CrookedPostRoad => apply_crooked_post_road_flair(&mut g.map, w, h, h / 2, &square, &houses, &cave),
    }
    ensure_settlement_connected(&mut g.map, &g.rooms);
    open_surface_borders(&mut g.map);
    g
}

fn touches_any_room(p: GridPos, rooms: &[Room], pad: i32) -> bool {
    rooms.iter().any(|r| grow(r, pad).contains(p))
}

fn apply_river_bend_canal_flair(map: &mut TileMap, w: i32, h: i32, cy: i32, square: &Room, houses: &[Room], cave: &Room) {
    // Sweeping S-curve canal along the far west/south edge with lotus pockets & bridges.
    for y in 3..h - 3 {
        let sway = (((y as f32) * 0.14).sin() * 2.4).round() as i32;
        let rx = (w / 5 + sway).clamp(4, w - 10);
        for dx in 0..2 {
            let p = GridPos::new(rx + dx, y);
            if grow(square, 1).contains(p) || grow(cave, 2).contains(p) || touches_any_room(p, houses, 1) {
                continue;
            }
            if map.get(p) == Tile::PavedRoad || (y - cy).abs() <= 1 || y % 12 == 0 {
                map.set(p, Tile::Bridge);
            } else if map.get(p) == Tile::Floor {
                map.set(p, if (y + dx) % 7 == 0 { Tile::LotusPond } else { Tile::CanalWater });
            }
        }
    }
    // Ornamental spirit grass on empty corners.
    for y in 3..h - 3 {
        for x in 3..w - 3 {
            let p = GridPos::new(x, y);
            if map.get(p) == Tile::Floor && !touches_any_room(p, houses, 2) && (x * 7 + y * 13) % 19 == 0 {
                map.set(p, Tile::TallGrass);
            }
        }
    }
}

fn apply_ring_plaza_flair(map: &mut TileMap, square: &Room, houses: &[Room]) {
    let c = square.center();
    // Clip outer corners of square into an octagonal ring plaza around a central lotus pond.
    for (cx, cy) in [
        (square.x, square.y),
        (square.x + square.w - 1, square.y),
        (square.x, square.y + square.h - 1),
        (square.x + square.w - 1, square.y + square.h - 1),
    ] {
        if map.get(GridPos::new(cx, cy)) == Tile::PavedRoad {
            map.set(GridPos::new(cx, cy), Tile::TimberFence);
        }
    }
    if square.w >= 7 && square.h >= 7 {
        for dy in -1..=0 {
            for dx in -1..=0 {
                let lp = GridPos::new(c.x + dx, c.y + dy);
                if lp != c && map.get(lp) == Tile::PavedRoad {
                    map.set(lp, Tile::LotusPond);
                }
            }
        }
    }
    // Radial dirt-trail footpaths connecting corners outward.
    let (w, h) = (map.width(), map.height());
    for (sx, sy) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
        for step in 5..18 {
            let p = GridPos::new(c.x + sx * step, c.y + sy * (step * 2 / 3));
            if p.x <= 2 || p.x >= w - 3 || p.y <= 2 || p.y >= h - 3 {
                break;
            }
            if map.get(p) == Tile::Floor && !touches_any_room(p, houses, 1) {
                map.set(p, Tile::DirtTrail);
            }
        }
    }
}

fn apply_terraced_hillside_flair(map: &mut TileMap, w: i32, h: i32, cy: i32, square: &Room, houses: &[Room], cave: &Room) {
    // Upper/lower retaining cliff terrace line bisected by wide StoneSteps.
    let ridge_y = (cy - 10).clamp(6, h / 2 - 4);
    for x in 4..w - 6 {
        let p = GridPos::new(x, ridge_y);
        if grow(square, 1).contains(p) || grow(cave, 2).contains(p) || touches_any_room(p, houses, 1) {
            continue;
        }
        if (x - square.center().x).abs() <= 2 || (x % 18) < 3 {
            map.set(p, Tile::StoneSteps);
        } else if map.get(p) == Tile::Floor {
            map.set(p, Tile::CliffEdge);
        }
    }
    // Lower terraced SpiritPaddy plots.
    for px in (6..w - 14).step_by(14) {
        let py = (h - 11).max(cy + 8);
        for dy in 0..3 {
            for dx in 0..5 {
                let p = GridPos::new(px + dx, py + dy);
                if p.x > 2 && p.x < w - 3 && p.y > 2 && p.y < h - 3
                    && map.get(p) == Tile::Floor
                    && !touches_any_room(p, houses, 1)
                    && !grow(cave, 2).contains(p)
                {
                    map.set(p, Tile::SpiritPaddy);
                }
            }
        }
    }
}

fn apply_crooked_post_road_flair(map: &mut TileMap, w: i32, h: i32, cy: i32, square: &Room, houses: &[Room], cave: &Room) {
    // Organic winding dirt trail ribbon plus outer bamboo thickets & spirit paddy yards.
    for x in 3..w - 3 {
        let off = (((x as f32) * 0.16).sin() * 3.0).round() as i32;
        let py = (cy + 9 + off).clamp(4, h - 5);
        let p = GridPos::new(x, py);
        if map.get(p) == Tile::Floor && !touches_any_room(p, houses, 1) && !grow(cave, 2).contains(p) {
            map.set(p, Tile::DirtTrail);
        }
    }
    for y in 4..h - 4 {
        for x in 4..w - 4 {
            let p = GridPos::new(x, y);
            let near_edge = x < 9 || x > w - 11 || y < 8 || y > h - 8;
            if near_edge
                && map.get(p) == Tile::Floor
                && !grow(square, 2).contains(p)
                && !grow(cave, 3).contains(p)
                && !touches_any_room(p, houses, 2)
                && (x * 11 + y * 23) % 7 == 0
            {
                map.set(p, if (x + y) % 3 == 0 { Tile::BambooGrove } else { Tile::TallGrass });
            }
        }
    }
}

fn build_octagonal_pavilion(
    map: &mut TileMap,
    interior: &Room,
    open_south: bool,
    floor_tile: Tile,
    doors: &mut Vec<GridPos>,
) {
    let (x0, y0, x1, y1) = (interior.x - 1, interior.y - 1, interior.x + interior.w, interior.y + interior.h);
    for x in x0..=x1 {
        let win = x > x0 + 1 && x < x1 - 1;
        map.set(GridPos::new(x, y0), if win && !open_south { Tile::Window } else { Tile::Wall });
        map.set(GridPos::new(x, y1), if win && open_south { Tile::Window } else { Tile::Wall });
    }
    for y in y0..=y1 {
        let win = y > y0 + 1 && y < y1 - 1;
        map.set(GridPos::new(x0, y), if win { Tile::Window } else { Tile::Wall });
        map.set(GridPos::new(x1, y), if win { Tile::Window } else { Tile::Wall });
    }
    carve_room_tile(map, interior, floor_tile);
    // Clipped octagonal corner eaves (turn corners to open Lotus/Floor or TimberFence).
    for (cx, cy) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
        map.set(GridPos::new(cx, cy), Tile::TimberFence);
    }
    let door_y = if open_south { y1 } else { y0 };
    let door = GridPos::new(interior.x + interior.w / 2, door_y);
    map.set(door, floor_tile);
    doors.push(door);
}

fn add_siheyuan_courtyard_accent(map: &mut TileMap, interior: &Room, open_south: bool) {
    // Classic Chinese Yingbi spirit-screen fence flanking the doorway outside the hall.
    let screen_y = if open_south { interior.y + interior.h + 2 } else { interior.y - 3 };
    if screen_y <= 2 || screen_y >= map.height() - 3 {
        return;
    }
    let mx = interior.x + interior.w / 2;
    for dx in [-1, 0, 1] {
        let p = GridPos::new(mx + dx, screen_y);
        if map.get(p) == Tile::Floor {
            map.set(p, Tile::TimberFence);
        }
    }
    // Ornamental corner lotus basin if clear.
    let pond_p = GridPos::new(mx + 2, screen_y);
    if pond_p.x < map.width() - 3 && map.get(pond_p) == Tile::Floor {
        map.set(pond_p, Tile::LotusPond);
    }
}

fn add_fenced_yard_beside(
    map: &mut TileMap,
    interior: &Room,
    is_herb: bool,
    water_or_reserve: &[Room],
    square: &Room,
    cave: &Room,
) {
    let yard = Room { x: interior.x + interior.w + 2, y: interior.y, w: 3, h: 3.min(interior.h) };
    if yard.x + yard.w >= map.width() - 4 || yard.y + yard.h >= map.height() - 4 {
        return;
    }
    if grow(&yard, 1).intersects(square) || grow(&yard, 1).intersects(cave) || water_or_reserve.iter().any(|r| r.intersects(&yard)) {
        return;
    }
    for y in yard.y..yard.y + yard.h {
        for x in yard.x..yard.x + yard.w {
            let p = GridPos::new(x, y);
            if map.get(p) != Tile::Floor {
                return;
            }
        }
    }
    for y in yard.y..yard.y + yard.h {
        for x in yard.x..yard.x + yard.w {
            let p = GridPos::new(x, y);
            map.set(p, if is_herb { Tile::SpiritPaddy } else { Tile::DirtTrail });
        }
    }
    // Light timber fence posts on the outer border, leaving west side open to the house.
    let rx = yard.x + yard.w;
    for y in yard.y..yard.y + yard.h {
        let p = GridPos::new(rx, y);
        if map.get(p) == Tile::Floor {
            map.set(p, Tile::TimberFence);
        }
    }
}

fn grow(r: &Room, by: i32) -> Room {
    Room { x: r.x - by, y: r.y - by, w: r.w + 2 * by, h: r.h + 2 * by }
}

fn build_open_stall(map: &mut TileMap, interior: &Room, open_south: bool) {
    let (x0, y0, x1, y1) = (interior.x - 1, interior.y - 1, interior.x + interior.w, interior.y + interior.h);
    let back_y = if open_south { y0 } else { y1 };
    for x in x0..=x1 {
        map.set(GridPos::new(x, back_y), Tile::Wall);
    }
    for y in y0..=y1 {
        map.set(GridPos::new(x0, y), Tile::Wall);
        map.set(GridPos::new(x1, y), Tile::Wall);
    }
    carve_room_tile(map, interior, Tile::WoodFloor);
}

fn build_sect_hall(
    map: &mut TileMap,
    interior: &Room,
    open_south: bool,
    doors: &mut Vec<GridPos>,
    role: BuildingRole,
) {
    let (x0, y0, x1, y1) = (interior.x - 1, interior.y - 1, interior.x + interior.w, interior.y + interior.h);
    for x in x0..=x1 {
        let win = x > x0 + 1 && x < x1 - 1 && (x - x0) % 2 == 0;
        map.set(GridPos::new(x, y0), if win && open_south { Tile::Window } else { Tile::Wall });
        map.set(GridPos::new(x, y1), if win && !open_south { Tile::Window } else { Tile::Wall });
    }
    for y in y0..=y1 {
        map.set(GridPos::new(x0, y), Tile::Wall);
        map.set(GridPos::new(x1, y), Tile::Wall);
    }
    let ft = if matches!(role, BuildingRole::Bathhouse | BuildingRole::ScriptureLibrary) {
        Tile::JadeFloor
    } else {
        Tile::WoodFloor
    };
    carve_room_tile(map, interior, ft);
    let door_y = if open_south { y1 } else { y0 };
    let mid_x = interior.x + interior.w / 2;
    for dx in [mid_x - 1, mid_x] {
        let d = GridPos::new(dx, door_y);
        map.set(d, ft);
    }
    doors.push(GridPos::new(mid_x, door_y));
}

fn build_architectural_house(
    map: &mut TileMap,
    interior: &Room,
    side: u32,
    floor_tile: Tile,
    doors: &mut Vec<GridPos>,
    rng: &mut SimRng,
) {
    let (x0, y0, x1, y1) = (interior.x - 1, interior.y - 1, interior.x + interior.w, interior.y + interior.h);
    for x in x0..=x1 {
        map.set(GridPos::new(x, y0), Tile::Wall);
        map.set(GridPos::new(x, y1), Tile::Wall);
    }
    for y in y0..=y1 {
        map.set(GridPos::new(x0, y), Tile::Wall);
        map.set(GridPos::new(x1, y), Tile::Wall);
    }
    carve_room_tile(map, interior, floor_tile);

    // Add lattice windows on facing wall so line-of-sight reveals furnished interiors from street!
    if interior.w >= 4 {
        let wy = if side == 0 { y0 } else if side == 1 { y1 } else { y0 };
        map.set(GridPos::new(interior.x, wy), Tile::Window);
        map.set(GridPos::new(interior.x + interior.w - 1, wy), Tile::Window);
    }
    let door = match side {
        0 => GridPos::new(interior.x + interior.w / 2, y0),
        1 => GridPos::new(interior.x + interior.w / 2, y1),
        2 => GridPos::new(x0, interior.y + interior.h / 2),
        _ => GridPos::new(x1, rng.range_inclusive(interior.y, y1 - 1)),
    };
    map.set(door, floor_tile);
    doors.push(door);
}

fn carve_cave_alcove(map: &mut TileMap, cave: &Room) {
    for y in cave.y - 1..=cave.y + cave.h {
        for x in cave.x - 1..=cave.x + cave.w {
            map.set(GridPos::new(x, y), Tile::Wall);
        }
    }
    carve_room_tile(map, cave, Tile::Floor);
    map.set(GridPos::new(cave.x - 1, cave.y + 1), Tile::PavedRoad);
}

/// Guarantee the outer perimeter stays `Tile::Wall`, the 4 cardinal exit road-heads are dry &
/// walkable, and every carved room reaches `rooms[0]` via walkable paths.
fn ensure_settlement_connected(map: &mut TileMap, rooms: &[Room]) {
    let (w, h) = (map.width(), map.height());
    // Solid outer perimeter.
    for x in 0..w {
        map.set(GridPos::new(x, 0), Tile::Wall);
        map.set(GridPos::new(x, h - 1), Tile::Wall);
    }
    for y in 0..h {
        map.set(GridPos::new(0, y), Tile::Wall);
        map.set(GridPos::new(w - 1, y), Tile::Wall);
    }
    for head in [
        GridPos::new(1, h / 2),
        GridPos::new(w - 2, h / 2),
        GridPos::new(w / 2, 1),
        GridPos::new(w / 2, h - 2),
    ] {
        if !map.is_walkable(head) || map.get(head).is_water() {
            map.set(head, Tile::PavedRoad);
        }
    }
    let Some(root) = rooms.first().map(|r| r.center()) else { return };
    for r in rooms.iter().skip(1) {
        let c = r.center();
        if map.find_path(root, c, |_| false).is_none() {
            carve_h(map, root.x, c.x, root.y);
            carve_v(map, root.y, c.y, c.x);
        }
    }
    // Check dry connectivity to the 4 cardinal exits too.
    let mut visited = BTreeSet::from([root]);
    let mut q = VecDeque::from([root]);
    while let Some(p) = q.pop_front() {
        for d in Direction::ALL {
            let n = p.step(d);
            if map.in_bounds(n) && map.is_walkable(n) && !map.get(n).is_water() && visited.insert(n) {
                q.push_back(n);
            }
        }
    }
    for head in [
        GridPos::new(1, h / 2),
        GridPos::new(w - 2, h / 2),
        GridPos::new(w / 2, 1),
        GridPos::new(w / 2, h - 2),
    ] {
        if !visited.contains(&head) {
            carve_h_bridge_over_water(map, root.x, head.x, head.y);
            carve_v_bridge_over_water(map, root.y, head.y, root.x);
        }
    }
}

fn carve_h_bridge_over_water(map: &mut TileMap, x1: i32, x2: i32, y: i32) {
    for x in x1.min(x2)..=x1.max(x2) {
        let p = GridPos::new(x, y);
        if map.get(p).is_water() {
            map.set(p, Tile::Bridge);
        } else if !map.is_walkable(p) {
            map.set(p, Tile::PavedRoad);
        }
    }
}

fn carve_v_bridge_over_water(map: &mut TileMap, y1: i32, y2: i32, x: i32) {
    for y in y1.min(y2)..=y1.max(y2) {
        let p = GridPos::new(x, y);
        if map.get(p).is_water() {
            map.set(p, Tile::Bridge);
        } else if !map.is_walkable(p) {
            map.set(p, Tile::PavedRoad);
        }
    }
}

/// Open overland wilderness tile with perimeter trails, cross-roads, glades, boulders, and (when
/// spacious) a meandering `SwiftRiver` rapids channel crossed by a wooden `Bridge`.
pub fn wilderness(params: &MapParams, rng: &mut SimRng) -> GeneratedMap {
    let (w, h) = (params.width.max(24), params.height.max(18));
    let mut map = TileMap::new(w, h, Tile::Wall);
    carve_room_tile(&mut map, &Room { x: 1, y: 1, w: w - 2, h: h - 2 }, Tile::Floor);

    let (cx, cy) = (w / 2, h / 2);
    let rooms = vec![
        Room { x: cx - 2, y: cy - 2, w: 5, h: 5 },
        Room { x: (w / 4 - 2).max(4), y: (h / 4 - 2).max(4), w: 5, h: 5 },
        Room { x: (w * 3 / 4 - 2).min(w - 9), y: (h / 4 - 2).max(4), w: 5, h: 5 },
        Room { x: (w / 4 - 2).max(4), y: (h * 3 / 4 - 2).min(h - 9), w: 5, h: 5 },
        Room { x: (w * 3 / 4 - 2).min(w - 9), y: (h * 3 / 4 - 2).min(h - 9), w: 5, h: 5 },
    ];

    if w >= 60 && h >= 40 {
        let mut rx = w * 2 / 3;
        for ry in 2..h - 2 {
            let sway = rng.range_inclusive(-1, 1);
            rx = (rx + sway).clamp(w / 2 + 6, w - 7);
            for dx in 0..3 {
                let p = GridPos::new(rx + dx, ry);
                if (ry - cy).abs() <= 1 {
                    map.set(p, Tile::Bridge);
                } else if !rooms.iter().any(|r| r.contains(p)) {
                    map.set(p, Tile::SwiftRiver);
                }
            }
        }
        // Bridge across the north-south quarter as well.
        let bridge_y = (h / 4).max(4);
        for x in w / 2 + 4..w - 4 {
            let p = GridPos::new(x, bridge_y);
            if map.get(p) == Tile::SwiftRiver {
                map.set(p, Tile::Bridge);
            }
        }
    }

    let clusters = rng.range_inclusive(14, 24);
    for _ in 0..clusters {
        let cw = rng.range_inclusive(2, 4);
        let ch = rng.range_inclusive(2, 3);
        let bx = rng.range_inclusive(4, (w - cw - 4).max(4));
        let by = rng.range_inclusive(4, (h - ch - 4).max(4));
        let block = Room { x: bx, y: by, w: cw, h: ch };
        let padded = Room { x: bx - 1, y: by - 1, w: cw + 2, h: ch + 2 };
        let hits_trail = padded.intersects(&Room { x: cx - 1, y: 1, w: 3, h: h - 2 })
            || padded.intersects(&Room { x: 1, y: cy - 1, w: w - 2, h: 3 });
        let hits_water = (padded.y..padded.y + padded.h)
            .any(|py| (padded.x..padded.x + padded.w).any(|px| map.get(GridPos::new(px, py)).is_water()));
        if hits_trail || hits_water || rooms.iter().any(|r| r.intersects(&padded)) {
            continue;
        }
        for py in block.y..block.y + block.h {
            for px in block.x..block.x + block.w {
                map.set(GridPos::new(px, py), Tile::Wall);
            }
        }
    }
    open_surface_borders(&mut map);
    GeneratedMap { map, rooms, buildings: Vec::new(), doors: Vec::new(), stalls: Vec::new() }
}

/// Neighboring Overworld road/river connectivity passed into [`wilderness_for_terrain`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WildernessNeighbors {
    pub road_n: bool,
    pub road_s: bool,
    pub road_e: bool,
    pub road_w: bool,
    pub river_n: bool,
    pub river_s: bool,
    pub river_e: bool,
    pub river_w: bool,
}

/// Phase 10: Overworld-terrain-driven organic wilderness generator using 2-pass cellular automata,
/// neighbor-aligned roads & rivers, and 1-2 wilderness micro-landmarks per tile.
pub fn wilderness_for_terrain(
    params: &MapParams,
    terrain: crate::worldgen::OverworldTerrain,
    province: ClimateProvince,
    neighbors: WildernessNeighbors,
    rng: &mut SimRng,
) -> GeneratedMap {
    use crate::worldgen::OverworldTerrain as T;
    let (w, h) = (params.width.max(32), params.height.max(22));
    let mut map = TileMap::new(w, h, Tile::Floor);
    let (cx, cy) = (w / 2, h / 2);
    let rooms = vec![
        Room { x: cx - 2, y: cy - 2, w: 5, h: 5 },
        Room { x: (w / 4 - 2).max(4), y: (h / 4 - 2).max(4), w: 5, h: 5 },
        Room { x: (w * 3 / 4 - 2).min(w - 9), y: (h / 4 - 2).max(4), w: 5, h: 5 },
        Room { x: (w / 4 - 2).max(4), y: (h * 3 / 4 - 2).min(h - 9), w: 5, h: 5 },
        Room { x: (w * 3 / 4 - 2).min(w - 9), y: (h * 3 / 4 - 2).min(h - 9), w: 5, h: 5 },
    ];

    // 1. Seed noise grid for 2-pass cellular automata clusters.
    let density = match terrain {
        T::BambooForest => 46,
        T::SpiritMarsh => 40,
        T::Hills => 34,
        T::HighPeaks | T::SnowPeaks => 42,
        T::SpiritValley => 28,
        _ => 24,
    };
    let mut grid_buf = vec![false; (w * h) as usize];
    for y in 2..h - 2 {
        for x in 2..w - 2 {
            grid_buf[(y * w + x) as usize] = rng.chance(density);
        }
    }
    for _ in 0..2 {
        let mut next = grid_buf.clone();
        for y in 2..h - 2 {
            for x in 2..w - 2 {
                let mut cnt = 0u8;
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        if grid_buf[((y + dy) * w + (x + dx)) as usize] {
                            cnt += 1;
                        }
                    }
                }
                next[(y * w + x) as usize] = if grid_buf[(y * w + x) as usize] { cnt >= 4 } else { cnt >= 5 };
            }
        }
        grid_buf = next;
    }

    // 2. Paint terrain-authentic organic tiles from the CA mask.
    for y in 2..h - 2 {
        for x in 2..w - 2 {
            let p = GridPos::new(x, y);
            if rooms.iter().any(|r| grow(r, 1).contains(p)) {
                continue;
            }
            let solid = grid_buf[(y * w + x) as usize];
            match terrain {
                T::BambooForest => {
                    if solid {
                        map.set(p, Tile::BambooGrove);
                    } else if rng.chance(28) {
                        map.set(p, Tile::TallGrass);
                    }
                }
                T::SpiritMarsh => {
                    if solid {
                        map.set(p, if rng.chance(30) { Tile::LotusPond } else { Tile::CanalWater });
                    } else if rng.chance(35) {
                        map.set(p, Tile::TallGrass);
                    }
                }
                T::Hills | T::HighPeaks | T::SnowPeaks => {
                    if solid {
                        map.set(p, if rng.chance(55) { Tile::CliffEdge } else { Tile::Wall });
                    } else if rng.chance(14) {
                        map.set(p, Tile::BambooGrove);
                    } else if rng.chance(18) {
                        map.set(p, Tile::TallGrass);
                    }
                }
                T::SpiritValley => {
                    if solid {
                        map.set(p, if rng.chance(45) { Tile::SpiritPaddy } else { Tile::BambooGrove });
                    } else if rng.chance(32) {
                        map.set(p, Tile::TallGrass);
                    }
                }
                _ => {
                    if solid {
                        map.set(p, if province == ClimateProvince::NorthernFrozenPeaks { Tile::Wall } else { Tile::BambooGrove });
                    } else if rng.chance(24) {
                        map.set(p, Tile::TallGrass);
                    }
                }
            }
        }
    }

    // 3. Neighbor-aligned river channel (or organic river when cell itself is River/Marsh).
    let has_river_ns = neighbors.river_n || neighbors.river_s || terrain == T::River;
    let has_river_ew = neighbors.river_e || neighbors.river_w;
    if has_river_ns && w >= 48 {
        let mut rx = (w * 2 / 3).clamp(10, w - 10);
        for ry in 1..h - 1 {
            rx = (rx + rng.range_inclusive(-1, 1)).clamp(w / 2 + 4, w - 7);
            for dx in 0..3 {
                let p = GridPos::new(rx + dx, ry);
                if (ry - cy).abs() <= 1 || (ry == h / 4) {
                    map.set(p, Tile::Bridge);
                } else if !rooms.iter().any(|r| r.contains(p)) {
                    map.set(p, Tile::SwiftRiver);
                }
            }
        }
    }
    if has_river_ew && h >= 32 {
        let mut ry = (h * 2 / 3).clamp(8, h - 8);
        for rx in 1..w - 1 {
            ry = (ry + rng.range_inclusive(-1, 1)).clamp(h / 2 + 3, h - 6);
            for dy in 0..2 {
                let p = GridPos::new(rx, ry + dy);
                if (rx - cx).abs() <= 1 {
                    map.set(p, Tile::Bridge);
                } else if !rooms.iter().any(|r| r.contains(p)) {
                    map.set(p, Tile::SwiftRiver);
                }
            }
        }
    }

    // 4. Neighbor-aligned roads / organic dirt trails.
    let road_tile = if terrain == T::Road || neighbors.road_n || neighbors.road_s || neighbors.road_e || neighbors.road_w {
        Tile::PavedRoad
    } else {
        Tile::DirtTrail
    };
    let draw_road = |m: &mut TileMap, from: GridPos, to: GridPos, rt: Tile| {
        let mut cur = from;
        loop {
            let t = if m.get(cur).is_water() || m.get(cur) == Tile::LotusPond {
                Tile::Bridge
            } else if m.get(cur) == Tile::CliffEdge {
                Tile::StoneSteps
            } else {
                rt
            };
            m.set(cur, t);
            if cur == to {
                break;
            }
            if cur.x != to.x {
                cur.x += (to.x - cur.x).signum();
            } else if cur.y != to.y {
                cur.y += (to.y - cur.y).signum();
            }
        }
    };
    let mid = GridPos::new(cx, cy);
    if neighbors.road_n || terrain == T::Road {
        draw_road(&mut map, mid, GridPos::new(cx, 1), road_tile);
    } else {
        draw_road(&mut map, mid, GridPos::new(cx, 1), Tile::DirtTrail);
    }
    if neighbors.road_s || terrain == T::Road {
        draw_road(&mut map, mid, GridPos::new(cx, h - 2), road_tile);
    } else {
        draw_road(&mut map, mid, GridPos::new(cx, h - 2), Tile::DirtTrail);
    }
    if neighbors.road_w || terrain == T::Road {
        draw_road(&mut map, mid, GridPos::new(1, cy), road_tile);
    } else {
        draw_road(&mut map, mid, GridPos::new(1, cy), Tile::DirtTrail);
    }
    if neighbors.road_e || terrain == T::Road {
        draw_road(&mut map, mid, GridPos::new(w - 2, cy), road_tile);
    } else {
        draw_road(&mut map, mid, GridPos::new(w - 2, cy), Tile::DirtTrail);
    }

    // 5. Place 1-2 wilderness micro-landmarks (Earth-God Shrine, Duel Clearing, Herb Terrace, or Lotus Hermitage).
    let landmark_kind = rng.range_inclusive(0, 3);
    let lm_room = rooms[1 + (rng.range_inclusive(0, 3) as usize) % 4];
    let lc = lm_room.center();
    match landmark_kind {
        0 => {
            // Earth-God (Tudigong) wayside shrine.
            carve_room_tile(&mut map, &lm_room, Tile::JadeFloor);
            map.set(GridPos::new(lc.x, lm_room.y + lm_room.h), Tile::StoneSteps);
            for dx in [-2, 2] {
                let fp = GridPos::new(lc.x + dx, lm_room.y - 1);
                if map.in_bounds(fp) {
                    map.set(fp, Tile::TimberFence);
                }
            }
        }
        1 => {
            // Sword-duel clearing ringed by spirit grass.
            carve_room_tile(&mut map, &lm_room, Tile::PavedRoad);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let p = GridPos::new(lc.x + dx, lc.y + dy);
                    if map.in_bounds(p) && (dx == 0 || dy == 0) {
                        map.set(p, Tile::JadeFloor);
                    }
                }
            }
        }
        2 => {
            // Wild SpiritPaddy terrace.
            carve_room_tile(&mut map, &lm_room, Tile::SpiritPaddy);
            for x in lm_room.x..lm_room.x + lm_room.w {
                let fp = GridPos::new(x, lm_room.y - 1);
                if map.in_bounds(fp) {
                    map.set(fp, Tile::TimberFence);
                }
            }
        }
        _ => {
            // Secluded Lotus Pond oasis with stone stepping rim.
            carve_room_tile(&mut map, &lm_room, Tile::JadeFloor);
            map.set(lc, Tile::LotusPond);
            map.set(GridPos::new(lc.x + 1, lc.y), Tile::HotSpring);
        }
    }

    ensure_settlement_connected(&mut map, &rooms);
    open_surface_borders(&mut map);
    GeneratedMap { map, rooms, buildings: Vec::new(), doors: Vec::new(), stalls: Vec::new() }
}

/// Phase 10: Doctrine-driven Sect Architecture archetypes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectArchetype {
    CloudPeakSword,
    MonasticCloister,
    AlchemyHerbValley,
    BanditCragFortress,
    ImmortalCelestialIsle,
}

impl SectArchetype {
    pub const ALL: [Self; 5] = [
        Self::CloudPeakSword,
        Self::MonasticCloister,
        Self::AlchemyHerbValley,
        Self::BanditCragFortress,
        Self::ImmortalCelestialIsle,
    ];
}

pub fn sect_archetype_for(biome_id: &str, province: ClimateProvince, seed: u64) -> SectArchetype {
    if matches!(
        biome_id,
        "jade_cloud_terrace"
            | "empyrean_palace"
            | "star_ruin_abyss"
            | "star_iron_warfront"
            | "nether_moon_dominion"
    ) {
        SectArchetype::ImmortalCelestialIsle
    } else if biome_id == "black_wind_stronghold" || province == ClimateProvince::SunderedHeavenfallBadlands {
        SectArchetype::BanditCragFortress
    } else if province == ClimateProvince::SouthernMiasmaRainforest || province == ClimateProvince::EasternDragonSea {
        if seed.is_multiple_of(2) {
            SectArchetype::AlchemyHerbValley
        } else {
            SectArchetype::MonasticCloister
        }
    } else if seed.is_multiple_of(3) {
        SectArchetype::MonasticCloister
    } else {
        SectArchetype::CloudPeakSword
    }
}

/// Build a full sect compound decorated with archetype-specific tiles & landmarks.
pub fn sect_layout_for_archetype(
    base_params: &MapParams,
    tile_span: usize,
    archetype: SectArchetype,
    rng: &mut SimRng,
) -> GeneratedMap {
    let mut g = sect_peaks_for_tier(base_params, tile_span, rng);
    let (w, h) = (g.map.width(), g.map.height());
    let cy = h / 2;
    let protected: Vec<Room> = g.buildings.iter().map(|(r, _)| *r).collect();
    match archetype {
        SectArchetype::CloudPeakSword => {
            // Dramatic mountain chasms on north/south flanks + grand StoneSteps spine.
            for x in 10..w - 10 {
                for y in [3, 4, h - 5, h - 4] {
                    let p = GridPos::new(x, y);
                    if g.map.get(p) == Tile::Floor && !touches_any_room(p, &protected, 1) {
                        g.map.set(p, Tile::CliffEdge);
                    }
                }
            }
            for x in (14..w - 14).step_by(14) {
                for dy in -1..=1 {
                    let p = GridPos::new(x, cy + dy);
                    if g.map.get(p) == Tile::PavedRoad {
                        g.map.set(p, Tile::StoneSteps);
                    }
                }
            }
        }
        SectArchetype::MonasticCloister => {
            // Twin reflection LotusPonds flanking the central court + BambooGrove meditation rings.
            for (px, py) in [(w / 3 - 4, cy - 12), (w / 3 - 4, cy + 8), (w * 2 / 3 + 2, cy - 12), (w * 2 / 3 + 2, cy + 8)] {
                for dy in 0..4 {
                    for dx in 0..5 {
                        let p = GridPos::new(px + dx, py + dy);
                        if p.x > 2 && p.x < w - 3 && p.y > 2 && p.y < h - 3
                            && g.map.get(p) == Tile::Floor
                            && !touches_any_room(p, &protected, 1)
                        {
                            g.map.set(p, if dx == 0 || dx == 4 || dy == 0 || dy == 3 { Tile::TimberFence } else { Tile::LotusPond });
                        }
                    }
                }
            }
            for x in 6..w - 6 {
                for y in [5, h - 6] {
                    let p = GridPos::new(x, y);
                    if g.map.get(p) == Tile::Floor && !touches_any_room(p, &protected, 2) && x % 3 != 0 {
                        g.map.set(p, Tile::BambooGrove);
                    }
                }
            }
        }
        SectArchetype::AlchemyHerbValley => {
            // Concentric SpiritPaddy herb gardens & steaming geothermal pools.
            for y in 6..h - 6 {
                for x in 8..w - 8 {
                    let p = GridPos::new(x, y);
                    let dist = (x - w / 2).abs().max((y - cy).abs());
                    if (14..=26).contains(&dist) && dist % 6 == 0
                        && g.map.get(p) == Tile::Floor
                        && !touches_any_room(p, &protected, 1)
                    {
                        g.map.set(p, Tile::SpiritPaddy);
                    }
                }
            }
            for (hx, hy) in [(w / 3, 12), (w * 2 / 3, h - 15)] {
                let p = GridPos::new(hx, hy);
                if g.map.get(p) == Tile::Floor && !touches_any_room(p, &protected, 1) {
                    g.map.set(p, Tile::HotSpring);
                }
            }
        }
        SectArchetype::BanditCragFortress => {
            // Jagged CliffEdge ravines & TimberFence spike barricades.
            for y in 4..h - 4 {
                for x in 4..w - 4 {
                    let p = GridPos::new(x, y);
                    let border = x < 9 || x > w - 10 || y < 7 || y > h - 8;
                    if border && g.map.get(p) == Tile::Floor && !touches_any_room(p, &protected, 1) {
                        g.map.set(p, if (x + y) % 3 == 0 { Tile::CliffEdge } else { Tile::TimberFence });
                    }
                }
            }
            for x in (16..w - 16).step_by(12) {
                let p = GridPos::new(x, cy - 3);
                if g.map.get(p) == Tile::Floor {
                    g.map.set(p, Tile::DirtTrail);
                }
            }
        }
        SectArchetype::ImmortalCelestialIsle => {
            // Floating jade island edge chasms (`CliffEdge`) + sky-bridges & lotus pools!
            for y in 2..h - 2 {
                for x in 2..w - 2 {
                    let p = GridPos::new(x, y);
                    let rim = x < 7 || x > w - 8 || y < 6 || y > h - 7;
                    if rim && g.map.get(p) == Tile::Floor && !touches_any_room(p, &protected, 1) {
                        g.map.set(p, Tile::CliffEdge);
                    }
                }
            }
            for x in 1..w - 1 {
                if g.map.get(GridPos::new(x, cy)) == Tile::CliffEdge {
                    g.map.set(GridPos::new(x, cy), Tile::Bridge);
                }
            }
            for y in 1..h - 1 {
                if g.map.get(GridPos::new(w / 2, y)) == Tile::CliffEdge {
                    g.map.set(GridPos::new(w / 2, y), Tile::Bridge);
                }
            }
        }
    }
    ensure_settlement_connected(&mut g.map, &g.rooms);
    open_surface_borders(&mut g.map);
    g
}

/// Remove the 1-tile outer perimeter wall ring on surface/overland maps so players can walk
/// seamlessly off any edge to transition onto the adjacent overworld tile.
pub fn open_surface_borders(map: &mut TileMap) {
    let (w, h) = (map.width(), map.height());
    if w < 3 || h < 3 {
        return;
    }
    for x in 0..w {
        let ix = x.clamp(1, w - 2);
        let top_in = map.get(GridPos::new(ix, 1));
        map.set(GridPos::new(x, 0), if top_in.is_walkable() { top_in } else { Tile::Floor });
        let bot_in = map.get(GridPos::new(ix, h - 2));
        map.set(GridPos::new(x, h - 1), if bot_in.is_walkable() { bot_in } else { Tile::Floor });
    }
    for y in 0..h {
        let iy = y.clamp(1, h - 2);
        let left_in = map.get(GridPos::new(1, iy));
        map.set(GridPos::new(0, y), if left_in.is_walkable() { left_in } else { Tile::Floor });
        let right_in = map.get(GridPos::new(w - 2, iy));
        map.set(GridPos::new(w - 1, y), if right_in.is_walkable() { right_in } else { Tile::Floor });
    }
}

/// Generate a full `104x68` themed surface compound for a secondary district tile belonging to
/// a multi-tile Sect, Imperial Capital, or Bandit Fortress.
pub fn district_layout_for_cell(
    sprite_key: &str,
    province: ClimateProvince,
    label: &str,
    seed: u64,
) -> GeneratedMap {
    let mut rng = SimRng::derive(seed, crate::rng::streams::MAPGEN + 409);
    let (w, h) = (104i32, 68i32);
    let mut map = TileMap::new(w, h, Tile::Wall);
    carve_room_tile(&mut map, &Room { x: 1, y: 1, w: w - 2, h: h - 2 }, Tile::Floor);
    let cx = w / 2;
    let cy = h / 2;

    // Cross avenues connecting all four open borders.
    paint_rect(&mut map, 1, cy - 1, w - 2, 3, Tile::PavedRoad);
    paint_rect(&mut map, cx - 1, 1, 3, h - 2, Tile::PavedRoad);

    let mut buildings: Vec<(Room, BuildingRole)> = Vec::new();
    let mut doors: Vec<GridPos> = Vec::new();
    let mut stalls: Vec<Room> = Vec::new();

    match sprite_key {
        "ow_sect_hall" => {
            let plaza = Room { x: cx - 9, y: cy - 7, w: 18, h: 14 };
            carve_room_tile(&mut map, &plaza, Tile::JadeFloor);
            buildings.push((plaza, BuildingRole::Square));
            let specs = [
                (Room { x: cx - 26, y: cy - 18, w: 14, h: 9 }, true, BuildingRole::ScriptureLibrary),
                (Room { x: cx + 12, y: cy - 18, w: 14, h: 9 }, true, BuildingRole::ScriptureLibrary),
                (Room { x: cx - 26, y: cy + 9, w: 14, h: 9 }, false, BuildingRole::MerchantManor),
                (Room { x: cx + 12, y: cy + 9, w: 14, h: 9 }, false, BuildingRole::Teahouse),
            ];
            for (r, south, role) in specs {
                build_sect_hall(&mut map, &r, south, &mut doors, role);
                buildings.push((r, role));
            }
        }
        "ow_sect_forge_pill" => {
            let plaza = Room { x: cx - 7, y: cy - 6, w: 14, h: 12 };
            carve_room_tile(&mut map, &plaza, Tile::PavedRoad);
            buildings.push((plaza, BuildingRole::Square));
            // Steaming mineral spring beside the alchemy pavilions.
            paint_rect(&mut map, cx + 14, cy - 22, 6, 5, Tile::HotSpring);
            let specs = [
                (Room { x: cx - 25, y: cy - 18, w: 13, h: 8 }, true, BuildingRole::Apothecary),
                (Room { x: cx - 25, y: cy + 10, w: 13, h: 8 }, false, BuildingRole::Smithy),
                (Room { x: cx + 12, y: cy - 14, w: 13, h: 8 }, true, BuildingRole::Apothecary),
                (Room { x: cx + 12, y: cy + 10, w: 13, h: 8 }, false, BuildingRole::CarpentryWorkshop),
            ];
            for (r, south, role) in specs {
                build_sect_hall(&mut map, &r, south, &mut doors, role);
                buildings.push((r, role));
            }
        }
        "ow_sect_quarters" => {
            let plaza = Room { x: cx - 7, y: cy - 6, w: 14, h: 12 };
            carve_room_tile(&mut map, &plaza, Tile::JadeFloor);
            buildings.push((plaza, BuildingRole::Square));
            let specs = [
                (Room { x: cx - 28, y: cy - 17, w: 11, h: 7 }, true, BuildingRole::Cottage),
                (Room { x: cx - 13, y: cy - 17, w: 11, h: 7 }, true, BuildingRole::Cottage),
                (Room { x: cx + 12, y: cy - 17, w: 11, h: 7 }, true, BuildingRole::Bathhouse),
                (Room { x: cx - 28, y: cy + 10, w: 11, h: 7 }, false, BuildingRole::Teahouse),
                (Room { x: cx - 13, y: cy + 10, w: 11, h: 7 }, false, BuildingRole::GuardBarracks),
                (Room { x: cx + 12, y: cy + 10, w: 11, h: 7 }, false, BuildingRole::Cottage),
            ];
            for (r, south, role) in specs {
                build_sect_hall(&mut map, &r, south, &mut doors, role);
                buildings.push((r, role));
            }
        }
        "ow_bandit_bastion" => {
            let plaza = Room { x: cx - 7, y: cy - 6, w: 14, h: 12 };
            carve_room_tile(&mut map, &plaza, Tile::PavedRoad);
            buildings.push((plaza, BuildingRole::Square));
            // Inner palisade ring with open road gates on all 4 sides.
            for x in 14..=w - 15 {
                if (x - cx).abs() > 2 {
                    map.set(GridPos::new(x, 10), Tile::Wall);
                    map.set(GridPos::new(x, h - 11), Tile::Wall);
                }
            }
            for y in 10..=h - 11 {
                if (y - cy).abs() > 2 {
                    map.set(GridPos::new(14, y), Tile::Wall);
                    map.set(GridPos::new(w - 15, y), Tile::Wall);
                }
            }
            let specs = [
                (Room { x: cx - 24, y: cy - 16, w: 12, h: 7 }, true, BuildingRole::GuardBarracks),
                (Room { x: cx + 12, y: cy - 16, w: 12, h: 7 }, true, BuildingRole::Smithy),
                (Room { x: cx - 24, y: cy + 9, w: 12, h: 7 }, false, BuildingRole::Cottage),
                (Room { x: cx + 12, y: cy + 9, w: 12, h: 7 }, false, BuildingRole::MerchantManor),
            ];
            for (r, south, role) in specs {
                build_sect_hall(&mut map, &r, south, &mut doors, role);
                buildings.push((r, role));
            }
        }
        "ow_capital_ministry" => {
            let is_bazaar = label.contains("Bazaar");
            let plaza = Room { x: cx - 9, y: cy - 6, w: 18, h: 12 };
            carve_room_tile(&mut map, &plaza, if is_bazaar { Tile::PavedRoad } else { Tile::JadeFloor });
            buildings.push((plaza, BuildingRole::Square));
            if is_bazaar {
                for sx in [cx - 26, cx - 18, cx - 10, cx + 6, cx + 14, cx + 22] {
                    let sr_n = Room { x: sx, y: cy - 6, w: 5, h: 4 };
                    let sr_s = Room { x: sx, y: cy + 2, w: 5, h: 4 };
                    carve_room_tile(&mut map, &sr_n, Tile::WoodFloor);
                    carve_room_tile(&mut map, &sr_s, Tile::WoodFloor);
                    stalls.push(sr_n);
                    stalls.push(sr_s);
                }
            }
            let specs = if is_bazaar {
                [
                    (Room { x: cx - 25, y: cy - 19, w: 13, h: 8 }, true, BuildingRole::SilkAtelier),
                    (Room { x: cx + 12, y: cy - 19, w: 13, h: 8 }, true, BuildingRole::Teahouse),
                    (Room { x: cx - 25, y: cy + 11, w: 13, h: 8 }, false, BuildingRole::Cottage),
                    (Room { x: cx + 12, y: cy + 11, w: 13, h: 8 }, false, BuildingRole::MerchantManor),
                ]
            } else {
                [
                    (Room { x: cx - 25, y: cy - 19, w: 13, h: 8 }, true, BuildingRole::ScriptureLibrary),
                    (Room { x: cx + 12, y: cy - 19, w: 13, h: 8 }, true, BuildingRole::GuardBarracks),
                    (Room { x: cx - 25, y: cy + 11, w: 13, h: 8 }, false, BuildingRole::MerchantManor),
                    (Room { x: cx + 12, y: cy + 11, w: 13, h: 8 }, false, BuildingRole::Teahouse),
                ]
            };
            for (r, south, role) in specs {
                build_sect_hall(&mut map, &r, south, &mut doors, role);
                buildings.push((r, role));
            }
        }
        "ow_capital_tower" | "ow_capital_gate" => {
            let plaza = Room { x: cx - 7, y: cy - 6, w: 14, h: 12 };
            carve_room_tile(&mut map, &plaza, Tile::PavedRoad);
            buildings.push((plaza, BuildingRole::Square));
            let specs = [
                (Room { x: cx - 24, y: cy - 16, w: 12, h: 8 }, true, BuildingRole::GuardBarracks),
                (Room { x: cx + 12, y: cy - 16, w: 12, h: 8 }, true, BuildingRole::GuardBarracks),
                (Room { x: cx - 24, y: cy + 9, w: 12, h: 7 }, false, BuildingRole::Smithy),
                (Room { x: cx + 12, y: cy + 9, w: 12, h: 7 }, false, BuildingRole::Cottage),
            ];
            for (r, south, role) in specs {
                build_sect_hall(&mut map, &r, south, &mut doors, role);
                buildings.push((r, role));
            }
        }
        _ => {
            let p = MapParams { width: w, height: h, max_rooms: 12, room_min_size: 4, room_max_size: 7, style: MapStyle::Market };
            return settlement_for_province(&p, province, MapStyle::Market, &mut rng);
        }
    }

    // Decorate secondary district grounds with authentic bamboo, lotus ponds, paddies, and steps.
    match sprite_key {
        "ow_sect_hall" => {
            for (px, py) in [(cx - 32, cy - 4), (cx + 28, cy - 4)] {
                for dy in 0..3 {
                    for dx in 0..3 {
                        let p = GridPos::new(px + dx, py + dy);
                        if map.in_bounds(p) && map.get(p) == Tile::Floor {
                            map.set(p, Tile::LotusPond);
                        }
                    }
                }
            }
            for x in [cx - 1, cx, cx + 1] {
                map.set(GridPos::new(x, cy - 8), Tile::StoneSteps);
                map.set(GridPos::new(x, cy + 8), Tile::StoneSteps);
            }
        }
        "ow_sect_forge_pill" => {
            for px in [cx - 32, cx + 22] {
                for dy in 0..4 {
                    for dx in 0..6 {
                        let p = GridPos::new(px + dx, cy - 2 + dy);
                        if map.in_bounds(p) && map.get(p) == Tile::Floor {
                            map.set(p, Tile::SpiritPaddy);
                        }
                    }
                }
            }
        }
        "ow_sect_quarters" => {
            for y in 4..h - 4 {
                for x in [4, 5, w - 6, w - 5] {
                    let p = GridPos::new(x, y);
                    if map.get(p) == Tile::Floor && (y % 4 != 0) {
                        map.set(p, Tile::BambooGrove);
                    }
                }
            }
        }
        "ow_bandit_bastion" => {
            for x in 14..=w - 15 {
                for y in [9, h - 10] {
                    let p = GridPos::new(x, y);
                    if map.get(p) == Tile::Floor && (x - cx).abs() > 2 {
                        map.set(p, Tile::TimberFence);
                    }
                }
            }
        }
        _ => {}
    }

    let mut rooms: Vec<Room> = buildings.iter().map(|(r, _)| *r).collect();
    if rooms.is_empty() {
        rooms.push(Room { x: cx - 5, y: cy - 4, w: 10, h: 8 });
    }
    ensure_settlement_connected(&mut map, &rooms);
    open_surface_borders(&mut map);
    GeneratedMap { map, rooms, buildings, doors, stalls }
}

/// Carve narrow footpaths from existing interior rooms out to the 4 cardinal interior road heads
/// so even enclosed ruins or strongholds can be exited on foot across the overland border.
pub fn carve_surface_edge_trails(map: &mut TileMap) {
    let (w, h) = (map.width(), map.height());
    if w < 5 || h < 5 {
        return;
    }
    let road_heads = [
        GridPos::new(1, h / 2),
        GridPos::new(w - 2, h / 2),
        GridPos::new(w / 2, 1),
        GridPos::new(w / 2, h - 2),
    ];
    for head in road_heads {
        if map.is_walkable(head) {
            continue;
        }
        let nearest = map
            .iter()
            .filter(|(p, t)| t.is_walkable() && p.x > 0 && p.x < w - 1 && p.y > 0 && p.y < h - 1)
            .min_by_key(|(p, _)| (p.distance_sq(head), p.y, p.x))
            .map(|(p, _)| p);
        if let Some(src) = nearest {
            carve_h(map, src.x, head.x, src.y);
            carve_v(map, src.y, head.y, head.x);
        }
    }
    for edge in [
        GridPos::new(0, h / 2),
        GridPos::new(w - 1, h / 2),
        GridPos::new(w / 2, 0),
        GridPos::new(w / 2, h - 1),
    ] {
        map.set(edge, Tile::Floor);
    }
}

fn carve_room_tile(map: &mut TileMap, room: &Room, tile: Tile) {
    for y in room.y..room.y + room.h {
        for x in room.x..room.x + room.w {
            map.set(GridPos::new(x, y), tile);
        }
    }
}

fn paint_rect(map: &mut TileMap, rx: i32, ry: i32, rw: i32, rh: i32, tile: Tile) {
    let (w, h) = (map.width(), map.height());
    for y in ry.max(1)..(ry + rh).min(h - 1) {
        for x in rx.max(1)..(rx + rw).min(w - 1) {
            map.set(GridPos::new(x, y), tile);
        }
    }
}

fn carve_h(map: &mut TileMap, x1: i32, x2: i32, y: i32) {
    for x in x1.min(x2)..=x1.max(x2) {
        if !map.get(GridPos::new(x, y)).is_walkable() {
            map.set(GridPos::new(x, y), Tile::Floor);
        }
    }
}

fn carve_v(map: &mut TileMap, y1: i32, y2: i32, x: i32) {
    for y in y1.min(y2)..=y1.max(y2) {
        if !map.get(GridPos::new(x, y)).is_walkable() {
            map.set(GridPos::new(x, y), Tile::Floor);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::streams;

    fn params() -> MapParams {
        MapParams { width: 104, height: 68, max_rooms: 14, room_min_size: 4, room_max_size: 8, style: Default::default() }
    }

    #[test]
    fn villages_are_open_and_fully_reachable() {
        let p = MapParams { width: 104, height: 68, max_rooms: 14, room_min_size: 4, room_max_size: 8, style: Default::default() };
        for seed in 0..10 {
            let g = village(&p, &mut SimRng::derive(seed, streams::MAPGEN));
            assert!(g.rooms.len() >= 4, "seed {seed}: only {} rooms", g.rooms.len());
            let start = g.rooms[0].center();
            for room in &g.rooms {
                assert!(g.map.find_path(start, room.center(), |_| false).is_some(), "seed {seed}: {room:?} unreachable");
            }
        }
    }

    #[test]
    fn all_six_regional_towns_generate_distinct_architectures_and_stay_connected() {
        let p = MapParams { width: 112, height: 74, max_rooms: 14, room_min_size: 4, room_max_size: 7, style: MapStyle::Market };
        for prov in ClimateProvince::ALL {
            let g = settlement_for_province(&p, prov, MapStyle::Market, &mut SimRng::derive(42, streams::MAPGEN));
            assert!(g.rooms.len() >= 5, "{prov:?}: only {} rooms", g.rooms.len());
            let start = g.rooms[0].center();
            for room in &g.rooms {
                assert!(g.map.find_path(start, room.center(), |_| false).is_some(), "{prov:?}: {room:?} unreachable");
            }
            for head in [
                GridPos::new(0, g.map.height() / 2),
                GridPos::new(g.map.width() - 1, g.map.height() / 2),
                GridPos::new(g.map.width() / 2, 0),
                GridPos::new(g.map.width() / 2, g.map.height() - 1),
            ] {
                assert!(g.map.is_walkable(head), "{prov:?}: closed cardinal border at {head:?}");
            }
        }
    }

    #[test]
    fn markets_are_open_and_fully_reachable() {
        let p = MapParams { width: 128, height: 84, max_rooms: 18, room_min_size: 5, room_max_size: 8, style: MapStyle::Market };
        for seed in 0..8 {
            let g = market(&p, &mut SimRng::derive(seed, streams::MAPGEN));
            assert!(g.rooms.len() >= 6, "seed {seed}: only {} rooms", g.rooms.len());
            let start = g.rooms[0].center();
            for room in &g.rooms {
                assert!(g.map.find_path(start, room.center(), |_| false).is_some(), "seed {seed}: {room:?} unreachable");
            }
            for head in [
                GridPos::new(0, g.map.height() / 2),
                GridPos::new(g.map.width() - 1, g.map.height() / 2),
                GridPos::new(g.map.width() / 2, 0),
                GridPos::new(g.map.width() / 2, g.map.height() - 1),
            ] {
                assert!(g.map.is_walkable(head), "seed {seed}: closed cardinal border at {head:?}");
            }
        }
    }

    #[test]
    fn sect_courtyards_are_open_and_fully_reachable() {
        let p = MapParams { width: 128, height: 84, max_rooms: 16, room_min_size: 5, room_max_size: 8, style: MapStyle::Sect };
        for seed in 0..8 {
            let g = sect_courtyard(&p, &mut SimRng::derive(seed, streams::MAPGEN));
            assert!(g.rooms.len() >= 6, "seed {seed}: only {} rooms", g.rooms.len());
            let start = g.rooms[0].center();
            for room in &g.rooms {
                assert!(g.map.find_path(start, room.center(), |_| false).is_some(), "seed {seed}: {room:?} unreachable");
            }
            for head in [
                GridPos::new(0, g.map.height() / 2),
                GridPos::new(g.map.width() - 1, g.map.height() / 2),
                GridPos::new(g.map.width() / 2, 0),
                GridPos::new(g.map.width() / 2, g.map.height() - 1),
            ] {
                assert!(g.map.is_walkable(head), "seed {seed}: closed cardinal border at {head:?}");
            }
        }
    }

    #[test]
    fn wilderness_and_surface_edge_trails_connect_all_four_borders() {
        let p = MapParams { width: 104, height: 68, max_rooms: 14, room_min_size: 4, room_max_size: 9, style: Default::default() };
        for seed in 0..6 {
            let g = wilderness(&p, &mut SimRng::derive(seed, streams::MAPGEN));
            assert_eq!(g.rooms.len(), 5);
            let start = g.rooms[0].center();
            for head in [
                GridPos::new(1, g.map.height() / 2),
                GridPos::new(g.map.width() - 2, g.map.height() / 2),
                GridPos::new(g.map.width() / 2, 1),
                GridPos::new(g.map.width() / 2, g.map.height() - 2),
            ] {
                assert!(g.map.is_walkable(head), "wilderness head {head:?} blocked");
                assert!(g.map.find_path(start, head, |_| false).is_some());
            }

            let mut dun = rooms_and_corridors(&p, &mut SimRng::derive(seed + 100, streams::MAPGEN));
            carve_surface_edge_trails(&mut dun.map);
            let dstart = dun.rooms[0].center();
            for head in [
                GridPos::new(1, dun.map.height() / 2),
                GridPos::new(dun.map.width() - 2, dun.map.height() / 2),
                GridPos::new(dun.map.width() / 2, 1),
                GridPos::new(dun.map.width() / 2, dun.map.height() - 2),
            ] {
                assert!(dun.map.is_walkable(head), "carved trail head {head:?} blocked");
                assert!(dun.map.find_path(dstart, head, |_| false).is_some());
            }
        }
    }

    #[test]
    fn generation_is_deterministic() {
        let a = rooms_and_corridors(&params(), &mut SimRng::derive(99, streams::MAPGEN));
        let b = rooms_and_corridors(&params(), &mut SimRng::derive(99, streams::MAPGEN));
        assert_eq!(a.map, b.map);
        assert_eq!(a.rooms, b.rooms);
    }

    #[test]
    fn all_rooms_are_reachable_and_border_is_solid() {
        for seed in 0..10 {
            let g = rooms_and_corridors(&params(), &mut SimRng::derive(seed, streams::MAPGEN));
            let start = g.rooms[0].center();
            for room in &g.rooms {
                assert!(g.map.find_path(start, room.center(), |_| false).is_some(), "seed {seed}: room unreachable");
            }
            for (pos, tile) in g.map.iter() {
                let edge = pos.x == 0 || pos.y == 0 || pos.x == g.map.width() - 1 || pos.y == g.map.height() - 1;
                if edge {
                    assert_eq!(tile, Tile::Wall, "seed {seed}: open border at {pos:?}");
                }
            }
        }
    }
}
