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
    AuctionHall,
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
        (78, 54, 8, 6, 0, Tile::JadeFloor, BuildingRole::AuctionHall),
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
    let idx = ((province as usize) * 3 + rng.range_inclusive(0, 3) as usize) % TownTopology::ALL.len();
    let topo = TownTopology::ALL[idx];
    settlement_for_province_with_topology(params, province, style, topo, rng)
}

/// Splitmix64-style deterministic integer hash mapped into `[0.0, 1.0]` (zero diagonal banding).
fn hash_grid(gx: i32, gy: i32, seed: u64) -> f32 {
    let mut z = seed
        ^ (gx as i64 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (gy as i64 as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    ((z >> 40) as f32) / ((1u64 << 24) as f32)
}

/// Smoothstep bilinear value noise on a coarse `cell_size` lattice for natural meadow/grove patches.
fn organic_noise(x: i32, y: i32, cell_size: i32, seed: u64) -> f32 {
    let cs = cell_size.max(1) as f32;
    let fx = x as f32 / cs;
    let fy = y as f32 / cs;
    let x0 = fx.floor() as i32;
    let y0 = fy.floor() as i32;
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let sx = tx * tx * (3.0 - 2.0 * tx);
    let sy = ty * ty * (3.0 - 2.0 * ty);
    let n00 = hash_grid(x0, y0, seed);
    let n10 = hash_grid(x0 + 1, y0, seed);
    let n01 = hash_grid(x0, y0 + 1, seed);
    let n11 = hash_grid(x0 + 1, y0 + 1, seed);
    let nx0 = n00 + (n10 - n00) * sx;
    let nx1 = n01 + (n11 - n01) * sx;
    nx0 + (nx1 - nx0) * sy
}

/// Strict dry build-lot check: every cell inside `grow(interior, pad)` stays inside inner map
/// margins and sits strictly on clean dry open terrain (never water, bridges, walls, roads, cliffs,
/// paddies, groves, or fences).
fn rect_is_clean_build_lot(map: &TileMap, interior: &Room, pad: i32) -> bool {
    let (w, h) = (map.width(), map.height());
    let g = grow(interior, pad);
    if g.x < 2 || g.y < 2 || g.x + g.w > w - 2 || g.y + g.h > h - 2 {
        return false;
    }
    for y in g.y..g.y + g.h {
        for x in g.x..g.x + g.w {
            if !matches!(map.get(GridPos::new(x, y)), Tile::Floor | Tile::TallGrass | Tile::DirtTrail) {
                return false;
            }
        }
    }
    true
}

fn tile_is_any_water(t: Tile) -> bool {
    t.is_water() || matches!(t, Tile::LotusPond | Tile::HotSpring)
}

fn near_water(map: &TileMap, p: GridPos, radius: i32) -> bool {
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            let np = GridPos::new(p.x + dx, p.y + dy);
            if map.in_bounds(np) && tile_is_any_water(map.get(np)) {
                return true;
            }
        }
    }
    false
}

/// Carve a graceful meandering N-S canal with wide 3-tile bridges and optional lotus pond coves.
#[allow(clippy::too_many_arguments)]
fn carve_smooth_canal_ns(
    map: &mut TileMap,
    base_x: i32,
    amp: f32,
    freq: f32,
    phase: f32,
    width: i32,
    cy: i32,
    bridge_ys: &[i32],
    add_lotus_coves: bool,
) {
    let (w, h) = (map.width(), map.height());
    let mut prev_cx: Option<i32> = None;
    for y in 2..h - 2 {
        let wave = (y as f32 * freq + phase).sin();
        let cx = (base_x as f32 + wave * amp).round() as i32;
        let cx = cx.clamp(4, (w - width - 6).max(4));
        let is_bridge = (y - cy).abs() <= 1 || bridge_ys.iter().any(|&by| (y - by).abs() <= 1);
        let fill_tile = if is_bridge { Tile::Bridge } else { Tile::CanalWater };
        // Ensure zero diagonal gap when center shifts by 1 across rows.
        let (x_min, x_max) = match prev_cx {
            Some(px) => (cx.min(px), cx.max(px) + width - 1),
            None => (cx, cx + width - 1),
        };
        for x in x_min..=x_max {
            let p = GridPos::new(x, y);
            if map.in_bounds(p) {
                let cur = map.get(p);
                if is_bridge || cur == Tile::PavedRoad || cur == Tile::DirtTrail {
                    map.set(p, Tile::Bridge);
                } else {
                    map.set(p, fill_tile);
                }
            }
        }
        if add_lotus_coves && !is_bridge && y > 6 && y < h - 7 {
            let bend = (y as f32 * freq + phase).sin();
            if bend.abs() > 0.86 {
                let cove_x = if bend > 0.0 { cx + width } else { cx - 1 };
                let cp = GridPos::new(cove_x, y);
                if map.in_bounds(cp) && map.get(cp) == Tile::Floor {
                    map.set(cp, Tile::LotusPond);
                }
            }
        }
        prev_cx = Some(cx);
    }
}

/// Remove isolated 1-tile `TallGrass` specks so village meadows always read as coherent patches.
fn prune_isolated_grass(map: &mut TileMap) {
    let (w, h) = (map.width(), map.height());
    let mut to_clear = Vec::new();
    for y in 2..h - 2 {
        for x in 2..w - 2 {
            let p = GridPos::new(x, y);
            if map.get(p) != Tile::TallGrass {
                continue;
            }
            let orth = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .filter(|&&(dx, dy)| map.get(GridPos::new(x + dx, y + dy)) == Tile::TallGrass)
                .count();
            if orth == 0 {
                to_clear.push(p);
            }
        }
    }
    for p in to_clear {
        map.set(p, Tile::Floor);
    }
}

/// Remove any isolated 1-tile `BambooGrove` specks on outskirts so groves cluster naturally.
fn prune_isolated_bamboo(map: &mut TileMap) {
    let (w, h) = (map.width(), map.height());
    let mut to_clear = Vec::new();
    for y in 2..h - 2 {
        for x in 2..w - 2 {
            let p = GridPos::new(x, y);
            if map.get(p) != Tile::BambooGrove {
                continue;
            }
            let orth = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .filter(|&&(dx, dy)| map.get(GridPos::new(x + dx, y + dy)) == Tile::BambooGrove)
                .count();
            if orth == 0 {
                to_clear.push(p);
            }
        }
    }
    for p in to_clear {
        map.set(p, Tile::Floor);
    }
}

/// Connect a newly placed building doorway cleanly to the nearest street/avenue without crossing
/// walls, fences, or water.
fn connect_doorway_to_road(map: &mut TileMap, door: GridPos, door_dir: u32, road_tile: Tile) {
    let (dx, dy) = match door_dir {
        0 => (0, -1),
        1 => (0, 1),
        2 => (-1, 0),
        _ => (1, 0),
    };
    let mut cur = GridPos::new(door.x + dx, door.y + dy);
    for _ in 0..10 {
        if !map.in_bounds(cur) {
            break;
        }
        let t = map.get(cur);
        if matches!(t, Tile::PavedRoad | Tile::Bridge | Tile::StoneSteps) {
            break;
        }
        if t == Tile::DirtTrail && road_tile == Tile::DirtTrail {
            break;
        }
        if !matches!(t, Tile::Floor | Tile::TallGrass | Tile::DirtTrail) {
            break;
        }
        map.set(cur, road_tile);
        cur = GridPos::new(cur.x + dx, cur.y + dy);
    }
}

/// Water-first, roads-second, street-facing lots-third, organic outskirts-fourth settlement builder.
pub fn settlement_for_province_with_topology(
    params: &MapParams,
    province: ClimateProvince,
    style: MapStyle,
    topo: TownTopology,
    rng: &mut SimRng,
) -> GeneratedMap {
    let (w, h) = (params.width, params.height);
    let mut map = TileMap::new(w, h, Tile::Wall);
    carve_room_tile(&mut map, &Room { x: 1, y: 1, w: w - 2, h: h - 2 }, Tile::Floor);

    let cx = w / 2 - 2;
    let cy = h / 2;
    let sq_w = if style == MapStyle::Market || topo == TownTopology::RingPlazaMarket { 11 } else { 9 }
        .min((w - 16).max(7));
    let sq_h = if style == MapStyle::Market || topo == TownTopology::RingPlazaMarket { 9 } else { 7 }
        .min((h - 14).max(5));
    let square = Room { x: (cx - sq_w / 2).max(6), y: (cy - sq_h / 2).max(5), w: sq_w, h: sq_h };
    let scx = square.center().x;
    carve_room_tile(&mut map, &square, Tile::PavedRoad);

    // Main north-south and east-west 3-tile paved avenues.
    paint_rect(&mut map, 1, cy - 1, w - 2, 3, Tile::PavedRoad);
    paint_rect(&mut map, scx - 1, 1, 3, h - 2, Tile::PavedRoad);

    // Reserve cave entrance cleanly away from the eastern highway band (cy - 6..=cy + 6).
    let cave_y = if rng.chance(50) {
        rng.range_inclusive(4, (cy - 9).max(4))
    } else {
        rng.range_inclusive((cy + 7).min((h - 7).max(4)), (h - 7).max(4))
    };
    let cave = Room { x: w - 6, y: cave_y, w: 3, h: 3 };
    let mut buildings = vec![(square, BuildingRole::Square)];
    let mut doors = Vec::new();
    let mut water_or_reserve: Vec<Room> = Vec::new();

    // STAGE 1: Regional landscape signatures & topology waterways/terraces BEFORE placing buildings.
    match province {
        ClimateProvince::CentralJadePlains => {
            let bridge_ys = [(h / 4).max(5), (h * 3 / 4).min(h - 6)];
            if topo == TownTopology::RiverBendCanal {
                // Single graceful meandering Jiangnan canal (never double-stacked with a second canal).
                let base_x = (square.x + square.w + 8).min(w - 16);
                if base_x > square.x + square.w + 3 {
                    carve_smooth_canal_ns(&mut map, base_x, 2.4, 0.09, 0.4, 3, cy, &bridge_ys, true);
                    water_or_reserve.push(Room { x: base_x - 4, y: 1, w: 11, h: h - 2 });
                }
            } else {
                // Straight Jiangnan canal with arched bridges.
                let canal_x = (square.x + square.w + 7).min(w - 15);
                if canal_x > square.x + square.w + 2 {
                    paint_rect(&mut map, canal_x, 2, 3, h - 4, Tile::CanalWater);
                    for by in [cy - 1, cy, cy + 1, bridge_ys[0], bridge_ys[1]] {
                        paint_rect(&mut map, canal_x, by, 3, 1, Tile::Bridge);
                    }
                    water_or_reserve.push(Room { x: canal_x - 2, y: 1, w: 7, h: h - 2 });
                }
                if h >= 58 && topo != TownTopology::CrookedPostRoad && topo != TownTopology::TerracedHillside {
                    let sc_y = (h - 14).max(cy + 14);
                    paint_rect(&mut map, 3, sc_y, w - 12, 2, Tile::CanalWater);
                    for bx in [scx - 1, scx, scx + 1, w / 4, w * 3 / 4] {
                        if bx > 2 && bx + 2 < w - 10 {
                            paint_rect(&mut map, bx, sc_y, 2, 2, Tile::Bridge);
                        }
                    }
                    water_or_reserve.push(Room { x: 2, y: sc_y - 2, w: w - 10, h: 6 });
                }
            }
        }
        ClimateProvince::WesternSaltDesert => {
            if w >= 60 && h >= 40 {
                for x in 5..w - 5 {
                    if (x - scx).abs() > 2 {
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
            // Keep oasis tucked in the NW corner of the plaza so square.center() stays dry PavedRoad.
            paint_rect(&mut map, square.x + 1, square.y + 1, 2, 2, Tile::HotSpring);
        }
        ClimateProvince::NorthernFrozenPeaks => {
            let pool = Room { x: (square.x - 12).max(5), y: (cy + 5).min(h - 14), w: 7, h: 5 };
            paint_rect(&mut map, pool.x, pool.y, pool.w, pool.h, Tile::HotSpring);
            paint_rect(&mut map, pool.x - 1, pool.y - 1, pool.w + 2, 1, Tile::PavedRoad);
            water_or_reserve.push(Room { x: pool.x - 2, y: pool.y - 2, w: pool.w + 4, h: pool.h + 4 });
        }
        ClimateProvince::SouthernMiasmaRainforest => {
            for (mx, my) in [(square.x - 12, 6), (square.x + square.w + 4, h - 18)] {
                if mx >= 4 && mx + 9 < w - 10 && my >= 4 && my + 8 < h - 4 {
                    paint_rect(&mut map, mx, my, 9, 8, Tile::CanalWater);
                    paint_rect(&mut map, mx, my + 3, 9, 2, Tile::Bridge);
                    paint_rect(&mut map, mx + 4, my, 2, 8, Tile::Bridge);
                    water_or_reserve.push(Room { x: mx - 2, y: my - 2, w: 13, h: 12 });
                }
            }
        }
        ClimateProvince::SunderedHeavenfallBadlands => {
            for _ in 0..6 {
                let rx = rng.range_inclusive(8, (w - 18).max(8));
                let ry = rng.range_inclusive(6, (h - 12).max(6));
                let rock = Room { x: rx, y: ry, w: 3, h: 2 };
                if !grow(&rock, 3).intersects(&square)
                    && (ry - cy).abs() > 5
                    && (rx - scx).abs() > 5
                    && !grow(&rock, 3).intersects(&cave)
                {
                    paint_rect(&mut map, rock.x, rock.y, rock.w, rock.h, Tile::Wall);
                    water_or_reserve.push(grow(&rock, 1));
                }
            }
        }
        ClimateProvince::EasternDragonSea => {
            let sea_x = (w - 18).max(square.x + square.w + 6);
            if sea_x < w - 10 {
                paint_rect(&mut map, sea_x, 2, w - 9 - sea_x, h - 4, Tile::CanalWater);
                paint_rect(&mut map, sea_x, cy - 1, w - 2 - sea_x, 3, Tile::Bridge);
                let pier2_y = (cy - 10).max(5);
                paint_rect(&mut map, sea_x, pier2_y, w - 11 - sea_x, 2, Tile::Bridge);
                let deck = Room { x: sea_x + 2, y: (cy + 5).min(h - 10), w: 5.min((w - sea_x - 11).max(3)), h: 4 };
                if deck.w >= 3 {
                    carve_room_tile(&mut map, &deck, Tile::WoodFloor);
                    paint_rect(&mut map, sea_x, deck.y + 1, 2, 1, Tile::Bridge);
                }
                water_or_reserve.push(Room { x: sea_x - 2, y: 1, w: w - sea_x - 4, h: h - 2 });
            }
        }
    }

    // Topology-specific structural features (all laid BEFORE building placement).
    if topo == TownTopology::RiverBendCanal && province != ClimateProvince::CentralJadePlains {
        let base_x = (w / 5).clamp(10, (square.x - 11).max(10));
        if base_x + 5 < square.x {
            let bridge_ys = [(h / 4).max(5), (h * 3 / 4).min(h - 6)];
            carve_smooth_canal_ns(&mut map, base_x, 2.0, 0.09, 1.1, 2, cy, &bridge_ys, true);
            water_or_reserve.push(Room { x: base_x - 3, y: 1, w: 9, h: h - 2 });
        }
    }
    match topo {
        TownTopology::RiverBendCanal => {}
        TownTopology::RingPlazaMarket => {
            // Chamfer outer square corners cleanly to Floor (zero isolated TimberFence posts).
            for (ox, oy) in [
                (square.x, square.y),
                (square.x + square.w - 1, square.y),
                (square.x, square.y + square.h - 1),
                (square.x + square.w - 1, square.y + square.h - 1),
            ] {
                map.set(GridPos::new(ox, oy), Tile::Floor);
            }
            // Decorative inner JadeFloor inlay + tucked 2x2 LotusPond away from center & signpost.
            if square.w >= 9 && square.h >= 7 {
                paint_rect(&mut map, square.x + 2, square.y + 2, square.w - 4, square.h - 4, Tile::JadeFloor);
                map.set(square.center(), Tile::PavedRoad);
                let px = square.x + square.w - 3;
                let py = square.y + 1;
                if province != ClimateProvince::WesternSaltDesert {
                    paint_rect(&mut map, px, py, 2, 2, Tile::LotusPond);
                }
            }
            // Continuous 2-tile-wide outer DirtTrail loop lane around the town center.
            let lx0 = (square.x - 16).max(9);
            let lx1 = (square.x + square.w + 15).min(w - 14);
            let ly0 = (square.y - 12).max(8);
            let ly1 = (square.y + square.h + 11).min(h - 10);
            if lx1 > lx0 + 12 && ly1 > ly0 + 10 {
                let paint_lane = |m: &mut TileMap, x: i32, y: i32| {
                    let p = GridPos::new(x, y);
                    if !m.in_bounds(p) {
                        return;
                    }
                    let t = m.get(p);
                    if t == Tile::Floor {
                        m.set(p, Tile::DirtTrail);
                    } else if tile_is_any_water(t) {
                        m.set(p, Tile::Bridge);
                    }
                };
                for x in lx0..=lx1 {
                    paint_lane(&mut map, x, ly0);
                    paint_lane(&mut map, x, ly0 + 1);
                    paint_lane(&mut map, x, ly1 - 1);
                    paint_lane(&mut map, x, ly1);
                }
                for y in ly0..=ly1 {
                    paint_lane(&mut map, lx0, y);
                    paint_lane(&mut map, lx0 + 1, y);
                    paint_lane(&mut map, lx1 - 1, y);
                    paint_lane(&mut map, lx1, y);
                }
            }
        }
        TownTopology::TerracedHillside => {
            // Wide StoneSteps staircases stepping into northern terrace (NO bisecting fence wall, NO CliffEdge).
            let step_y = (square.y - 3).max(5);
            for dx in -1..=1 {
                let p = GridPos::new(scx + dx, step_y);
                if map.get(p) == Tile::PavedRoad {
                    map.set(p, Tile::StoneSteps);
                }
            }
            for sx in [scx - 16, scx + 16] {
                if sx > 8 && sx < w - 12 {
                    let base_y = (cy - 12).max(7);
                    for dx in 0..3 {
                        let p = GridPos::new(sx + dx, base_y);
                        if map.get(p) == Tile::Floor {
                            map.set(p, Tile::StoneSteps);
                        }
                    }
                }
            }
            // Tidy rectangular valley SpiritPaddy terraces in southern/western outskirts with 1-tile DirtTrail dividers.
            let paddy_y = (h - 11).max(cy + 12);
            let paddy_xs = [8, 17, 26];
            for px in paddy_xs {
                let terrace = Room { x: px, y: paddy_y, w: 6, h: 3 };
                if terrace.x + terrace.w < w - 12
                    && terrace.y + terrace.h < h - 3
                    && !grow(&terrace, 2).intersects(&square)
                    && !grow(&terrace, 2).intersects(&cave)
                    && !water_or_reserve.iter().any(|r| grow(&terrace, 1).intersects(r))
                {
                    let all_dry = (terrace.y..terrace.y + terrace.h)
                        .all(|y| (terrace.x..terrace.x + terrace.w).all(|x| map.get(GridPos::new(x, y)) == Tile::Floor));
                    if all_dry {
                        paint_rect(&mut map, terrace.x, terrace.y, terrace.w, terrace.h, Tile::SpiritPaddy);
                        // 1-tile DirtTrail path along the north rim of each terrace.
                        for x in terrace.x - 1..=terrace.x + terrace.w {
                            let dp = GridPos::new(x, terrace.y - 1);
                            if map.in_bounds(dp) && map.get(dp) == Tile::Floor {
                                map.set(dp, Tile::DirtTrail);
                            }
                        }
                    }
                }
            }
        }
        TownTopology::CrookedPostRoad => {
            // Continuous gently curved 2-tile-wide DirtTrail loop road south of the town center.
            let mut prev_py: Option<i32> = None;
            let start_x = 6;
            let end_x = (w - 10).max(start_x + 12);
            for x in start_x..=end_x {
                let t = (x - start_x) as f32 / (end_x - start_x) as f32;
                let arch = (t * std::f32::consts::PI).sin();
                let target_y = cy as f32 + arch * 12.0 + (x as f32 * 0.14).sin() * 2.0;
                let py = (target_y.round() as i32).clamp(cy + 2, h - 6);
                let (y0, y1) = match prev_py {
                    Some(old) => (py.min(old), py.max(old) + 1),
                    None => (py, py + 1),
                };
                for y in y0..=y1 {
                    let p = GridPos::new(x, y);
                    if !map.in_bounds(p) || grow(&cave, 2).contains(p) || grow(&square, 1).contains(p) {
                        continue;
                    }
                    let cur = map.get(p);
                    if cur == Tile::Floor {
                        map.set(p, Tile::DirtTrail);
                    } else if tile_is_any_water(cur) {
                        map.set(p, Tile::Bridge);
                    }
                }
                prev_py = Some(py);
            }
        }
    }

    // Reserve cave alcove before stalls/houses so nothing blocks it.
    carve_cave_alcove(&mut map, &cave);
    buildings.push((cave, BuildingRole::CaveMouth));

    // STAGE 2: Open-front market stalls along east-west avenue (strict dry buffer).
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
                let clear = st.y >= 5
                    && st.y + st.h <= h - 5
                    && !grow(&st, 1).intersects(&grow(&cave, 2))
                    && !water_or_reserve.iter().any(|r| grow(&st, 1).intersects(r))
                    && (st.y - 1..=st.y + st.h).all(|y| {
                        (st.x - 1..=st.x + st.w).all(|x| {
                            let p = GridPos::new(x, y);
                            map.in_bounds(p) && !tile_is_any_water(map.get(p)) && map.get(p) != Tile::Bridge
                        })
                    });
                if clear {
                    build_open_stall(&mut map, &st, open_south);
                    stalls.push(st);
                }
            }
        }
    }

    // STAGE 3: Street-facing neighborhood building lots (strict dry lot check, pad = 2).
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
    let try_place_house = |map: &mut TileMap,
                               interior: Room,
                               door_dir: u32,
                               houses: &mut Vec<Room>,
                               buildings: &mut Vec<(Room, BuildingRole)>,
                               doors: &mut Vec<GridPos>,
                               rng: &mut SimRng,
                               walkway_tile: Tile|
     -> bool {
        if houses.len() as u32 >= params.max_rooms {
            return false;
        }
        if interior.w < 4 || interior.h < 4 {
            return false;
        }
        if grow(&interior, 1).intersects(&grow(&square, 2))
            || grow(&interior, 1).intersects(&grow(&cave, 3))
            || stalls.iter().any(|s| grow(s, 2).intersects(&interior))
            || water_or_reserve.iter().any(|r| grow(&interior, 1).intersects(r))
            || houses.iter().any(|o| o.intersects(&grow(&interior, 2)))
            || !rect_is_clean_build_lot(map, &interior, 2)
        {
            return false;
        }
        // Confirm doorway frontage (2 tiles outside door wall) is dry and clear of water/walls.
        let door_preview = match door_dir {
            0 => GridPos::new(interior.x + interior.w / 2, interior.y - 1),
            1 => GridPos::new(interior.x + interior.w / 2, interior.y + interior.h),
            2 => GridPos::new(interior.x - 1, interior.y + interior.h / 2),
            _ => GridPos::new(interior.x + interior.w, interior.y + interior.h / 2),
        };
        let (dx, dy) = match door_dir {
            0 => (0, -1),
            1 => (0, 1),
            2 => (-1, 0),
            _ => (1, 0),
        };
        for step in 1..=2 {
            let fp = GridPos::new(door_preview.x + dx * step, door_preview.y + dy * step);
            if !map.in_bounds(fp) || !map.is_walkable(fp) || tile_is_any_water(map.get(fp)) {
                return false;
            }
        }
        let role = if style == MapStyle::Market && houses.is_empty() {
            BuildingRole::AuctionHall
        } else {
            roles_cycle[houses.len() % roles_cycle.len()]
        };
        let floor_tile = if matches!(
            role,
            BuildingRole::Bathhouse | BuildingRole::ScriptureLibrary | BuildingRole::MerchantManor | BuildingRole::AuctionHall
        ) {
            Tile::JadeFloor
        } else {
            Tile::WoodFloor
        };
        if matches!(role, BuildingRole::ScriptureLibrary | BuildingRole::AuctionHall) && interior.w >= 5 && interior.h >= 5 {
            build_octagonal_pavilion(map, &interior, door_dir == 1, floor_tile, doors);
        } else {
            build_architectural_house(map, &interior, door_dir, floor_tile, doors, rng);
        }
        let placed_door = doors.last().copied().unwrap_or(door_preview);
        connect_doorway_to_road(map, placed_door, door_dir, walkway_tile);
        if matches!(role, BuildingRole::MerchantManor | BuildingRole::Teahouse | BuildingRole::AuctionHall)
            && interior.w >= 5
            && interior.h >= 5
            && door_dir <= 1
        {
            add_siheyuan_courtyard_accent(map, &interior, door_dir == 1);
        } else if matches!(role, BuildingRole::Cottage | BuildingRole::Apothecary) {
            add_fenced_yard_beside(map, &interior, role == BuildingRole::Apothecary, &water_or_reserve, &square, &cave);
        }
        houses.push(interior);
        buildings.push((interior, role));
        true
    };

    let lo_w = params.room_min_size.max(4);
    let hi_w = params.room_max_size.clamp(5, 8);
    let lo_h = params.room_min_size.clamp(4, 5);
    let hi_h = params.room_max_size.min(params.room_min_size + 2).clamp(lo_h, 6);

    // 3a. Primary E-W avenue frontages (west & east of square, north facing south & south facing north).
    let ew_xs = [
        square.x - 10,
        square.x - 20,
        square.x - 30,
        square.x + square.w + 4,
        square.x + square.w + 15,
        square.x + square.w + 26,
        10,
    ];
    for &bx in &ew_xs {
        let bw = rng.range_inclusive(lo_w, hi_w);
        let bh = rng.range_inclusive(lo_h, hi_h);
        // North side facing South onto E-W avenue.
        let _ = try_place_house(
            &mut map,
            Room { x: bx, y: cy - 4 - bh, w: bw, h: bh },
            1,
            &mut houses,
            &mut buildings,
            &mut doors,
            rng,
            Tile::PavedRoad,
        );
        // South side facing North onto E-W avenue.
        let _ = try_place_house(
            &mut map,
            Room { x: bx, y: cy + 4, w: bw, h: bh },
            0,
            &mut houses,
            &mut buildings,
            &mut doors,
            rng,
            Tile::PavedRoad,
        );
    }

    // 3b. Primary N-S avenue flanks (west facing east, east facing west).
    for by in [square.y - 10, square.y - 19, square.y + square.h + 5, square.y + square.h + 14] {
        let bw = rng.range_inclusive(lo_w, hi_w);
        let bh = rng.range_inclusive(lo_h, hi_h);
        let _ = try_place_house(
            &mut map,
            Room { x: scx - 4 - bw, y: by, w: bw, h: bh },
            3,
            &mut houses,
            &mut buildings,
            &mut doors,
            rng,
            Tile::PavedRoad,
        );
        let _ = try_place_house(
            &mut map,
            Room { x: scx + 4, y: by, w: bw, h: bh },
            2,
            &mut houses,
            &mut buildings,
            &mut doors,
            rng,
            Tile::PavedRoad,
        );
    }

    // 3c. Secondary outer neighborhood rows (orderly lanes facing inward toward the town).
    let mut ox = 9;
    while ox < w - 16 && (houses.len() as u32) < params.max_rooms {
        let bw = rng.range_inclusive(lo_w, hi_w.min(7));
        let bh = rng.range_inclusive(lo_h, hi_h.min(5));
        let _ = try_place_house(
            &mut map,
            Room { x: ox, y: 8, w: bw, h: bh },
            1,
            &mut houses,
            &mut buildings,
            &mut doors,
            rng,
            Tile::DirtTrail,
        );
        let _ = try_place_house(
            &mut map,
            Room { x: ox, y: (h - 9 - bh).max(cy + 10), w: bw, h: bh },
            0,
            &mut houses,
            &mut buildings,
            &mut doors,
            rng,
            Tile::DirtTrail,
        );
        ox += bw + 6;
    }

    // 3d. Gentle seeded fallback if a compact map still wants more houses.
    for _ in 0..(params.max_rooms * 16) {
        if houses.len() as u32 >= params.max_rooms {
            break;
        }
        let bw = rng.range_inclusive(lo_w, hi_w.min(6));
        let bh = rng.range_inclusive(lo_h, hi_h.min(5));
        let x = rng.range_inclusive(8, (w - bw - 12).max(8));
        let y = rng.range_inclusive(7, (h - bh - 8).max(7));
        let door_dir = if y + bh / 2 < cy { 1 } else { 0 };
        let _ = try_place_house(
            &mut map,
            Room { x, y, w: bw, h: bh },
            door_dir,
            &mut houses,
            &mut buildings,
            &mut doors,
            rng,
            Tile::DirtTrail,
        );
    }

    // STAGE 4: Coherent organic outskirts meadows & bamboo clusters (zero diagonal congruences!).
    let meadow_seed = rng.range_inclusive(1, 100_000) as u64 ^ (province as u64).wrapping_mul(0x9e37);
    let grove_seed = meadow_seed ^ 0x51a7_2b9d;
    let lush_province = matches!(
        province,
        ClimateProvince::CentralJadePlains | ClimateProvince::SouthernMiasmaRainforest | ClimateProvince::EasternDragonSea
    );
    let allow_bamboo = lush_province || topo == TownTopology::CrookedPostRoad;

    for y in 2..h - 2 {
        for x in 2..w - 2 {
            let p = GridPos::new(x, y);
            if map.get(p) != Tile::Floor {
                continue;
            }
            if grow(&square, 2).contains(p)
                || grow(&cave, 3).contains(p)
                || stalls.iter().any(|s| grow(s, 2).contains(p))
                || touches_any_room(p, &houses, 2)
            {
                continue;
            }
            let near_edge = x < 9 || x > w - 11 || y < 7 || y > h - 8;
            let bank = near_water(&map, p, 2);
            let mn = organic_noise(x, y, 4, meadow_seed);
            let gn = organic_noise(x, y, 4, grove_seed);
            if allow_bamboo
                && near_edge
                && !touches_any_room(p, &houses, 3)
                && !bank
                && gn > 0.70
            {
                map.set(p, Tile::BambooGrove);
            } else if (near_edge || bank) && mn > 0.56 || mn > 0.74 {
                map.set(p, Tile::TallGrass);
            }
        }
    }
    prune_isolated_grass(&mut map);
    prune_isolated_bamboo(&mut map);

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

/// Apply a chosen `TownTopology` cleanly using the water-first settlement pipeline.
pub fn apply_town_topology_for_test(
    params: &MapParams,
    province: ClimateProvince,
    style: MapStyle,
    topo: TownTopology,
    rng: &mut SimRng,
) -> GeneratedMap {
    settlement_for_province_with_topology(params, province, style, topo, rng)
}

fn touches_any_room(p: GridPos, rooms: &[Room], pad: i32) -> bool {
    rooms.iter().any(|r| grow(r, pad).contains(p))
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
    let door_y = if open_south { y1 } else { y0 };
    let door = GridPos::new(interior.x + interior.w / 2, door_y);
    map.set(door, floor_tile);
    doors.push(door);
}

fn add_siheyuan_courtyard_accent(map: &mut TileMap, interior: &Room, open_south: bool) {
    // Neat 3x2 JadeFloor entrance patio outside the door (no floating TimberFence bars).
    let py0 = if open_south { interior.y + interior.h + 1 } else { interior.y - 3 };
    let mx = interior.x + interior.w / 2;
    let patio = Room { x: mx - 1, y: py0, w: 3, h: 2 };
    if patio.x < 2 || patio.y < 2 || patio.x + patio.w > map.width() - 2 || patio.y + patio.h > map.height() - 2 {
        return;
    }
    let clear = (patio.y..patio.y + patio.h)
        .all(|y| (patio.x..patio.x + patio.w).all(|x| matches!(map.get(GridPos::new(x, y)), Tile::Floor | Tile::TallGrass)));
    if clear {
        carve_room_tile(map, &patio, Tile::JadeFloor);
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
    // Attach a tidy 4x3 yard flush against the building's east wall with a continuous 3-sided fence.
    let yard = Room { x: interior.x + interior.w + 1, y: interior.y, w: 4, h: 3.min(interior.h) };
    let outer = Room { x: yard.x, y: yard.y - 1, w: yard.w + 1, h: yard.h + 2 };
    if outer.x < 2 || outer.y < 2 || outer.x + outer.w > map.width() - 3 || outer.y + outer.h > map.height() - 3 {
        return;
    }
    if grow(&outer, 1).intersects(square)
        || grow(&outer, 1).intersects(cave)
        || water_or_reserve.iter().any(|r| r.intersects(&outer))
    {
        return;
    }
    // Verify the entire yard footprint + fence perimeter + 1-tile outer margin (except west building wall) is dry Floor.
    for y in (outer.y - 1)..=(outer.y + outer.h) {
        for x in outer.x..=(outer.x + outer.w) {
            let p = GridPos::new(x, y);
            if map.get(p) != Tile::Floor {
                return;
            }
        }
    }
    for y in yard.y..yard.y + yard.h {
        for x in yard.x..yard.x + yard.w {
            map.set(GridPos::new(x, y), if is_herb { Tile::SpiritPaddy } else { Tile::DirtTrail });
        }
    }
    // Continuous 3-sided TimberFence enclosing top, outer east edge, and bottom (leaving gate on street-side corner).
    let top_y = yard.y - 1;
    let bot_y = yard.y + yard.h;
    let east_x = yard.x + yard.w;
    for x in yard.x..=east_x {
        map.set(GridPos::new(x, top_y), Tile::TimberFence);
        map.set(GridPos::new(x, bot_y), Tile::TimberFence);
    }
    for y in yard.y..yard.y + yard.h {
        map.set(GridPos::new(east_x, y), Tile::TimberFence);
    }
    // Clean 1-tile entrance gap on the east wall (keeps all remaining fence tiles orthogonally connected).
    if yard.h >= 3 {
        map.set(GridPos::new(east_x, yard.y + 1), if is_herb { Tile::DirtTrail } else { Tile::Floor });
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

    // 2. Paint terrain-authentic organic tiles from the CA mask + smooth noise meadows.
    let meadow_seed = rng.range_inclusive(1, 100_000) as u64 ^ (province as u64).wrapping_mul(0x51a7);
    for y in 2..h - 2 {
        for x in 2..w - 2 {
            let p = GridPos::new(x, y);
            if rooms.iter().any(|r| grow(r, 1).contains(p)) {
                continue;
            }
            let solid = grid_buf[(y * w + x) as usize];
            let mn = organic_noise(x, y, 5, meadow_seed);
            match terrain {
                T::BambooForest => {
                    if solid {
                        map.set(p, Tile::BambooGrove);
                    } else if mn > 0.56 {
                        map.set(p, Tile::TallGrass);
                    }
                }
                T::SpiritMarsh => {
                    if solid {
                        map.set(p, if organic_noise(x, y, 4, meadow_seed ^ 0x33) > 0.62 { Tile::LotusPond } else { Tile::CanalWater });
                    } else if mn > 0.52 {
                        map.set(p, Tile::TallGrass);
                    }
                }
                T::Hills | T::HighPeaks | T::SnowPeaks => {
                    if solid {
                        map.set(p, if organic_noise(x, y, 4, meadow_seed ^ 0x77) > 0.44 { Tile::CliffEdge } else { Tile::Wall });
                    } else if mn > 0.78 {
                        map.set(p, Tile::BambooGrove);
                    } else if mn > 0.55 {
                        map.set(p, Tile::TallGrass);
                    }
                }
                T::SpiritValley => {
                    if solid {
                        map.set(p, if organic_noise(x, y, 4, meadow_seed ^ 0xaa) > 0.52 { Tile::SpiritPaddy } else { Tile::BambooGrove });
                    } else if mn > 0.54 {
                        map.set(p, Tile::TallGrass);
                    }
                }
                _ => {
                    if solid {
                        map.set(p, if province == ClimateProvince::NorthernFrozenPeaks { Tile::Wall } else { Tile::BambooGrove });
                    } else if mn > 0.57 {
                        map.set(p, Tile::TallGrass);
                    }
                }
            }
        }
    }
    prune_isolated_grass(&mut map);

    // 3. Neighbor-aligned smooth meandering river channel (or organic river when cell itself is River/Marsh).
    let has_river_ns = neighbors.river_n || neighbors.river_s || terrain == T::River;
    let has_river_ew = neighbors.river_e || neighbors.river_w;
    let river_phase = (rng.range_inclusive(0, 628) as f32) * 0.01;
    if has_river_ns && w >= 48 {
        let base_rx = (w * 2 / 3).clamp(10, w - 10);
        let mut prev_rx: Option<i32> = None;
        for ry in 1..h - 1 {
            let sway = ((ry as f32) * 0.11 + river_phase).sin() * 2.5;
            let rx = (base_rx as f32 + sway).round() as i32;
            let rx = rx.clamp(w / 2 + 4, w - 7);
            let (x0, x1) = match prev_rx {
                Some(old) => (rx.min(old), rx.max(old) + 2),
                None => (rx, rx + 2),
            };
            for x in x0..=x1 {
                let p = GridPos::new(x, ry);
                if (ry - cy).abs() <= 1 || ry == h / 4 {
                    map.set(p, Tile::Bridge);
                } else if !rooms.iter().any(|r| r.contains(p)) {
                    map.set(p, Tile::SwiftRiver);
                }
            }
            prev_rx = Some(rx);
        }
    }
    if has_river_ew && h >= 32 {
        let base_ry = (h * 2 / 3).clamp(8, h - 8);
        let mut prev_ry: Option<i32> = None;
        for rx in 1..w - 1 {
            let sway = ((rx as f32) * 0.09 + river_phase).sin() * 2.2;
            let ry = (base_ry as f32 + sway).round() as i32;
            let ry = ry.clamp(h / 2 + 3, h - 6);
            let (y0, y1) = match prev_ry {
                Some(old) => (ry.min(old), ry.max(old) + 1),
                None => (ry, ry + 1),
            };
            for y in y0..=y1 {
                let p = GridPos::new(rx, y);
                if (rx - cx).abs() <= 1 {
                    map.set(p, Tile::Bridge);
                } else if !rooms.iter().any(|r| r.contains(p)) {
                    map.set(p, Tile::SwiftRiver);
                }
            }
            prev_ry = Some(ry);
        }
    }

    // 4. Neighbor-aligned roads / smooth dirt trails (2-tile wide on paved roads).
    let road_tile = if terrain == T::Road || neighbors.road_n || neighbors.road_s || neighbors.road_e || neighbors.road_w {
        Tile::PavedRoad
    } else {
        Tile::DirtTrail
    };
    let paint_road_cell = |m: &mut TileMap, p: GridPos, rt: Tile| {
        if !m.in_bounds(p) {
            return;
        }
        let t = if m.get(p).is_water() || m.get(p) == Tile::LotusPond {
            Tile::Bridge
        } else if m.get(p) == Tile::CliffEdge {
            Tile::StoneSteps
        } else {
            rt
        };
        m.set(p, t);
    };
    let draw_road = |m: &mut TileMap, from: GridPos, to: GridPos, rt: Tile| {
        let mut cur = from;
        let vertical = from.x == to.x;
        let wide = rt == Tile::PavedRoad;
        loop {
            paint_road_cell(m, cur, rt);
            if wide {
                let side = if vertical {
                    GridPos::new(cur.x + 1, cur.y)
                } else {
                    GridPos::new(cur.x, cur.y + 1)
                };
                paint_road_cell(m, side, rt);
            }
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
            // Twin reflection LotusPonds with JadeFloor coping + organic outer BambooGrove clusters.
            for (px, py) in [(w / 3 - 4, cy - 12), (w / 3 - 4, cy + 8), (w * 2 / 3 + 2, cy - 12), (w * 2 / 3 + 2, cy + 8)] {
                for dy in 0..4 {
                    for dx in 0..5 {
                        let p = GridPos::new(px + dx, py + dy);
                        if p.x > 2 && p.x < w - 3 && p.y > 2 && p.y < h - 3
                            && g.map.get(p) == Tile::Floor
                            && !touches_any_room(p, &protected, 1)
                        {
                            let rim = dx == 0 || dx == 4 || dy == 0 || dy == 3;
                            g.map.set(p, if rim { Tile::JadeFloor } else { Tile::LotusPond });
                        }
                    }
                }
            }
            let bseed = rng.range_inclusive(1, 100_000) as u64 ^ 0x41b7;
            for y in 4..h - 4 {
                for x in 4..w - 4 {
                    let p = GridPos::new(x, y);
                    let outer = y < 10 || y > h - 11 || x < 10 || x > w - 11;
                    if outer
                        && g.map.get(p) == Tile::Floor
                        && !touches_any_room(p, &protected, 2)
                        && organic_noise(x, y, 4, bseed) > 0.56
                    {
                        g.map.set(p, Tile::BambooGrove);
                    }
                }
            }
            prune_isolated_bamboo(&mut g.map);
        }
        SectArchetype::AlchemyHerbValley => {
            // Four tidy rectangular SpiritPaddy herb-garden terraces + twin steaming HotSpring pools.
            let terraces = [
                (w / 4 - 6, 10, 8, 4),
                (w / 4 - 6, h - 15, 8, 4),
                (w * 3 / 4 - 4, 10, 8, 4),
                (w * 3 / 4 - 4, h - 15, 8, 4),
            ];
            for (tx, ty, tw, th) in terraces {
                for dy in 0..th {
                    for dx in 0..tw {
                        let p = GridPos::new(tx + dx, ty + dy);
                        if p.x > 2 && p.x < w - 3 && p.y > 2 && p.y < h - 3
                            && g.map.get(p) == Tile::Floor
                            && !touches_any_room(p, &protected, 1)
                        {
                            g.map.set(p, Tile::SpiritPaddy);
                        }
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
            // Outer CliffEdge crag rim, 2-tile patrol walk, and continuous TimberFence stockade with wide gates.
            for y in 2..h - 2 {
                for x in 2..w - 2 {
                    let p = GridPos::new(x, y);
                    let cliff_rim = x < 5 || x > w - 6 || y < 4 || y > h - 5;
                    if cliff_rim && g.map.get(p) == Tile::Floor && !touches_any_room(p, &protected, 1) {
                        g.map.set(p, Tile::CliffEdge);
                    }
                }
            }
            let (fx0, fx1, fy0, fy1) = (8, w - 9, 7, h - 8);
            for x in fx0..=fx1 {
                if (x - w / 2).abs() <= 2 {
                    continue;
                }
                for y in [fy0, fy1] {
                    let p = GridPos::new(x, y);
                    if g.map.get(p) == Tile::Floor && !touches_any_room(p, &protected, 1) {
                        g.map.set(p, Tile::TimberFence);
                    }
                }
            }
            for y in fy0..=fy1 {
                if (y - cy).abs() <= 2 {
                    continue;
                }
                for x in [fx0, fx1] {
                    let p = GridPos::new(x, y);
                    if g.map.get(p) == Tile::Floor && !touches_any_room(p, &protected, 1) {
                        g.map.set(p, Tile::TimberFence);
                    }
                }
            }
            // Dirt patrol track inside the stockade along the main avenue edge.
            for x in (fx0 + 2)..=(fx1 - 2) {
                let p = GridPos::new(x, cy - 3);
                if g.map.get(p) == Tile::Floor && !touches_any_room(p, &protected, 1) {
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
            // Phase 19: Signature peak features based on district label.
            let ll = label.to_ascii_lowercase();
            if ll.contains("sword") || ll.contains("peak") {
                paint_rect(&mut map, cx - 5, cy - 4, 10, 8, Tile::StoneSteps);
                paint_rect(&mut map, cx - 3, cy - 2, 6, 4, Tile::JadeFloor);
            } else if ll.contains("punish") || ll.contains("cliff") {
                paint_rect(&mut map, cx - 18, cy - 24, 12, 3, Tile::CliffEdge);
                paint_rect(&mut map, cx + 6, cy - 24, 12, 3, Tile::CliffEdge);
            } else {
                // Scripture Pavilion lotus pool flank.
                paint_rect(&mut map, cx - 16, cy - 5, 5, 4, Tile::LotusPond);
                paint_rect(&mut map, cx + 11, cy - 5, 5, 4, Tile::LotusPond);
            }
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
