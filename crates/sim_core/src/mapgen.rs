//! Procedural generation for the active chunk.

use crate::content::MapParams;
use crate::grid::{GridPos, Tile, TileMap};
use crate::rng::SimRng;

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
        carve_room(&mut map, &room);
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
        // Degenerate parameters: guarantee at least one playable room.
        let w = params.room_min_size.min(params.width - 2);
        let h = params.room_min_size.min(params.height - 2);
        let room = Room { x: (params.width - w) / 2, y: (params.height - h) / 2, w, h };
        carve_room(&mut map, &room);
        rooms.push(room);
    }

    GeneratedMap { map, rooms }
}

/// Open ground inside a solid border with walled houses (one door each). `rooms[0]` is the
/// central square (entry), houses follow, and the last room is a walled cave mouth on the far
/// edge where the caller puts the stairs down into the realm.
pub fn village(params: &MapParams, rng: &mut SimRng) -> GeneratedMap {
    let (w, h) = (params.width, params.height);
    let mut map = TileMap::new(w, h, Tile::Wall);
    carve_room(&mut map, &Room { x: 1, y: 1, w: w - 2, h: h - 2 });

    let square = Room { x: w / 2 - 3, y: h / 2 - 2, w: 7, h: 5 };
    // Cave mouth: a 3x3 alcove walled on three sides, opening west, near the east edge.
    let cave = Room { x: w - 6, y: rng.range_inclusive(3, h - 6), w: 3, h: 3 };
    let mut rooms = vec![square];
    let keep_clear = |r: &Room| {
        let grow = |r: &Room, by: i32| Room { x: r.x - by, y: r.y - by, w: r.w + 2 * by, h: r.h + 2 * by };
        grow(r, 1).intersects(&grow(&square, 1)) || grow(r, 1).intersects(&grow(&cave, 2))
    };
    let mut houses: Vec<Room> = Vec::new();
    for _ in 0..params.max_rooms * 8 {
        if houses.len() as u32 >= params.max_rooms {
            break;
        }
        let iw = rng.range_inclusive(params.room_min_size, params.room_max_size);
        let ih = rng.range_inclusive(params.room_min_size, params.room_max_size.min(params.room_min_size + 2));
        // Interior plus its walls must stay off the border row/column.
        let x = rng.range_inclusive(3, (w - iw - 4).max(3));
        let y = rng.range_inclusive(3, (h - ih - 4).max(3));
        let interior = Room { x, y, w: iw, h: ih };
        // Houses keep a lane of open ground between them.
        let spaced = Room { x: x - 2, y: y - 2, w: iw + 4, h: ih + 4 };
        if keep_clear(&interior) || houses.iter().any(|o| o.intersects(&spaced)) {
            continue;
        }
        build_house(&mut map, &interior, rng);
        houses.push(interior);
    }
    rooms.extend(houses);

    // The cave mouth.
    for y in cave.y - 1..=cave.y + cave.h {
        for x in cave.x - 1..=cave.x + cave.w {
            map.set(GridPos::new(x, y), Tile::Wall);
        }
    }
    carve_room(&mut map, &cave);
    map.set(GridPos::new(cave.x - 1, cave.y + 1), Tile::Floor);
    rooms.push(cave);
    GeneratedMap { map, rooms }
}

/// Bustling bazaar town: a central market plaza (`rooms[0]`), open-front market stall booths
/// along an east-west avenue, walled shopfronts/teahouses north and south, and a far-east realm gate.
pub fn market(params: &MapParams, rng: &mut SimRng) -> GeneratedMap {
    let (w, h) = (params.width, params.height);
    let mut map = TileMap::new(w, h, Tile::Wall);
    carve_room(&mut map, &Room { x: 1, y: 1, w: w - 2, h: h - 2 });

    let sq_w = 9.min((w - 12).max(5));
    let sq_h = 7.min((h - 10).max(5));
    let square = Room { x: (w - sq_w) / 2 - 2, y: (h - sq_h) / 2, w: sq_w, h: sq_h };
    if sq_w >= 9 && sq_h >= 7 {
        for (px, py) in [
            (square.x, square.y),
            (square.x + sq_w - 1, square.y),
            (square.x, square.y + sq_h - 1),
            (square.x + sq_w - 1, square.y + sq_h - 1),
        ] {
            map.set(GridPos::new(px, py), Tile::Wall);
        }
    }

    let cave = Room { x: w - 6, y: rng.range_inclusive(3, (h - 6).max(3)), w: 3, h: 3 };
    let grow = |r: &Room, by: i32| Room { x: r.x - by, y: r.y - by, w: r.w + 2 * by, h: r.h + 2 * by };
    let ave_mid = square.center().y;
    let avenue = Room { x: 2, y: ave_mid - 2, w: (w - 4).max(1), h: 5 };

    let mut stalls: Vec<Room> = Vec::new();
    let stall_candidates = [
        square.x - 11,
        square.x - 6,
        square.x + square.w + 3,
        square.x + square.w + 8,
    ];
    for sx in stall_candidates {
        if sx < 4 || sx + 3 >= w - 9 {
            continue;
        }
        // North-row booth (open south toward avenue).
        let n_stall = Room { x: sx, y: ave_mid - 4, w: 3, h: 2 };
        if n_stall.y >= 3 && !grow(&n_stall, 1).intersects(&grow(&cave, 2)) {
            build_open_stall(&mut map, &n_stall, true);
            stalls.push(n_stall);
        }
        // South-row booth (open north toward avenue).
        let s_stall = Room { x: sx, y: ave_mid + 3, w: 3, h: 2 };
        if s_stall.y + s_stall.h <= h - 3 && !grow(&s_stall, 1).intersects(&grow(&cave, 2)) {
            build_open_stall(&mut map, &s_stall, false);
            stalls.push(s_stall);
        }
    }

    let mut houses: Vec<Room> = Vec::new();
    let shop_cap = params.max_rooms.saturating_sub(2);
    for _ in 0..params.max_rooms * 10 {
        if houses.len() as u32 >= shop_cap {
            break;
        }
        let iw = rng.range_inclusive(params.room_min_size, params.room_max_size);
        let ih = rng.range_inclusive(params.room_min_size, params.room_max_size.min(params.room_min_size + 2));
        let x = rng.range_inclusive(3, (w - iw - 4).max(3));
        let y = rng.range_inclusive(3, (h - ih - 4).max(3));
        let interior = Room { x, y, w: iw, h: ih };
        let spaced = grow(&interior, 2);
        let blocked = grow(&interior, 1).intersects(&grow(&square, 1))
            || grow(&interior, 1).intersects(&grow(&cave, 2))
            || grow(&interior, 1).intersects(&avenue)
            || stalls.iter().any(|s| grow(s, 2).intersects(&interior))
            || houses.iter().any(|o| o.intersects(&spaced));
        if blocked {
            continue;
        }
        let door_dir = if interior.center().y < ave_mid { 1 } else { 0 };
        build_house_facing(&mut map, &interior, door_dir, rng);
        houses.push(interior);
    }

    carve_cave_alcove(&mut map, &cave);
    let mut rooms = vec![square];
    rooms.extend(stalls);
    rooms.extend(houses);
    rooms.push(cave);
    GeneratedMap { map, rooms }
}

/// Symmetric Daoist sect or Celestial Palace compound: western gate screen, grand central sword
/// courtyard (`rooms[0]`), flanked north/south discipline halls, eastern Patriarch Hall, and inner grotto.
pub fn sect_courtyard(params: &MapParams, rng: &mut SimRng) -> GeneratedMap {
    let (w, h) = (params.width, params.height);
    let mut map = TileMap::new(w, h, Tile::Wall);
    carve_room(&mut map, &Room { x: 1, y: 1, w: w - 2, h: h - 2 });

    let mid_y = h / 2;
    let cy_w = 9.min((w - 20).max(5));
    let cy_h = 7.min((h - 14).max(5));
    let courtyard = Room { x: (w / 2 - cy_w / 2 - 4).max(8), y: mid_y - cy_h / 2, w: cy_w, h: cy_h };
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
    let gate_x = courtyard.x - 4;
    if gate_x >= 4 {
        for y in 2..h - 2 {
            map.set(GridPos::new(gate_x, y), Tile::Wall);
        }
        for y in (mid_y - 1)..=(mid_y + 1) {
            map.set(GridPos::new(gate_x, y), Tile::Floor);
        }
    }

    let mut halls: Vec<Room> = Vec::new();
    let hall_w = params.room_min_size.clamp(5, 6);
    let hall_h = params.room_min_size.clamp(4, 5);
    let x1 = courtyard.x - 2;
    let x2 = courtyard.x + courtyard.w - hall_w + 3;
    let ny = (courtyard.y - hall_h - 3).max(3);
    let sy = (courtyard.y + courtyard.h + 3).min(h - hall_h - 3);
    for hx in [x1, x2] {
        if hx >= gate_x + 2 && hx + hall_w <= w - 10 {
            if ny + hall_h + 1 < courtyard.y {
                let nh = Room { x: hx, y: ny, w: hall_w, h: hall_h };
                build_sect_hall(&mut map, &nh, true);
                halls.push(nh);
            }
            if sy > courtyard.y + courtyard.h + 1 {
                let sh = Room { x: hx, y: sy, w: hall_w, h: hall_h };
                build_sect_hall(&mut map, &sh, false);
                halls.push(sh);
            }
        }
    }

    // Eastern Grand Patriarch / Celestial Sanctuary Hall facing the courtyard.
    let gh_x = courtyard.x + courtyard.w + 4;
    let gh_w = 7.min(w - gh_x - 10);
    let gh_h = 5.min(h - 10);
    if gh_w >= 4 && gh_h >= 4 {
        let grand_hall = Room { x: gh_x, y: mid_y - gh_h / 2, w: gh_w, h: gh_h };
        let (x0, y0, x1w, y1w) = (grand_hall.x - 1, grand_hall.y - 1, grand_hall.x + grand_hall.w, grand_hall.y + grand_hall.h);
        for x in x0..=x1w {
            map.set(GridPos::new(x, y0), Tile::Wall);
            map.set(GridPos::new(x, y1w), Tile::Wall);
        }
        for y in y0..=y1w {
            map.set(GridPos::new(x0, y), Tile::Wall);
            map.set(GridPos::new(x1w, y), Tile::Wall);
        }
        for y in (mid_y - 1)..=(mid_y + 1) {
            map.set(GridPos::new(x0, y), Tile::Floor);
        }
        map.set(GridPos::new(x1w, mid_y), Tile::Floor);
        halls.push(grand_hall);
    }

    let _ = rng.below(1);
    let cave = Room { x: w - 6, y: (mid_y - 1).clamp(3, (h - 6).max(3)), w: 3, h: 3 };
    carve_cave_alcove(&mut map, &cave);

    let mut rooms = vec![courtyard];
    rooms.extend(halls);
    rooms.push(cave);
    GeneratedMap { map, rooms }
}

fn carve_cave_alcove(map: &mut TileMap, cave: &Room) {
    for y in cave.y - 1..=cave.y + cave.h {
        for x in cave.x - 1..=cave.x + cave.w {
            map.set(GridPos::new(x, y), Tile::Wall);
        }
    }
    carve_room(map, cave);
    map.set(GridPos::new(cave.x - 1, cave.y + 1), Tile::Floor);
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
}

fn build_sect_hall(map: &mut TileMap, interior: &Room, open_south: bool) {
    let (x0, y0, x1, y1) = (interior.x - 1, interior.y - 1, interior.x + interior.w, interior.y + interior.h);
    for x in x0..=x1 {
        map.set(GridPos::new(x, y0), Tile::Wall);
        map.set(GridPos::new(x, y1), Tile::Wall);
    }
    for y in y0..=y1 {
        map.set(GridPos::new(x0, y), Tile::Wall);
        map.set(GridPos::new(x1, y), Tile::Wall);
    }
    let door_y = if open_south { y1 } else { y0 };
    let mid_x = interior.x + interior.w / 2;
    map.set(GridPos::new(mid_x - 1, door_y), Tile::Floor);
    map.set(GridPos::new(mid_x, door_y), Tile::Floor);
}

fn build_house_facing(map: &mut TileMap, interior: &Room, side: u32, rng: &mut SimRng) {
    let (x0, y0, x1, y1) = (interior.x - 1, interior.y - 1, interior.x + interior.w, interior.y + interior.h);
    for x in x0..=x1 {
        map.set(GridPos::new(x, y0), Tile::Wall);
        map.set(GridPos::new(x, y1), Tile::Wall);
    }
    for y in y0..=y1 {
        map.set(GridPos::new(x0, y), Tile::Wall);
        map.set(GridPos::new(x1, y), Tile::Wall);
    }
    let door = match side {
        0 => GridPos::new(rng.range_inclusive(interior.x, x1 - 1), y0),
        1 => GridPos::new(rng.range_inclusive(interior.x, x1 - 1), y1),
        2 => GridPos::new(x0, rng.range_inclusive(interior.y, y1 - 1)),
        _ => GridPos::new(x1, rng.range_inclusive(interior.y, y1 - 1)),
    };
    map.set(door, Tile::Floor);
}

/// Walls around `interior`, with one door in a random wall.
fn build_house(map: &mut TileMap, interior: &Room, rng: &mut SimRng) {
    let (x0, y0, x1, y1) = (interior.x - 1, interior.y - 1, interior.x + interior.w, interior.y + interior.h);
    for x in x0..=x1 {
        map.set(GridPos::new(x, y0), Tile::Wall);
        map.set(GridPos::new(x, y1), Tile::Wall);
    }
    for y in y0..=y1 {
        map.set(GridPos::new(x0, y), Tile::Wall);
        map.set(GridPos::new(x1, y), Tile::Wall);
    }
    let door = match rng.below(4) {
        0 => GridPos::new(rng.range_inclusive(interior.x, x1 - 1), y0),
        1 => GridPos::new(rng.range_inclusive(interior.x, x1 - 1), y1),
        2 => GridPos::new(x0, rng.range_inclusive(interior.y, y1 - 1)),
        _ => GridPos::new(x1, rng.range_inclusive(interior.y, y1 - 1)),
    };
    map.set(door, Tile::Floor);
}

fn carve_room(map: &mut TileMap, room: &Room) {
    for y in room.y..room.y + room.h {
        for x in room.x..room.x + room.w {
            map.set(GridPos::new(x, y), Tile::Floor);
        }
    }
}

fn carve_h(map: &mut TileMap, x1: i32, x2: i32, y: i32) {
    for x in x1.min(x2)..=x1.max(x2) {
        map.set(GridPos::new(x, y), Tile::Floor);
    }
}

fn carve_v(map: &mut TileMap, y1: i32, y2: i32, x: i32) {
    for y in y1.min(y2)..=y1.max(y2) {
        map.set(GridPos::new(x, y), Tile::Floor);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::streams;

    fn params() -> MapParams {
        MapParams { width: 60, height: 36, max_rooms: 12, room_min_size: 4, room_max_size: 9, style: Default::default() }
    }

    #[test]
    fn villages_are_open_and_fully_reachable() {
        let p = MapParams { width: 56, height: 34, max_rooms: 7, room_min_size: 3, room_max_size: 6, style: Default::default() };
        for seed in 0..20 {
            let g = village(&p, &mut SimRng::derive(seed, streams::MAPGEN));
            assert!(g.rooms.len() >= 4, "seed {seed}: only {} rooms", g.rooms.len());
            let start = g.rooms[0].center();
            for room in &g.rooms {
                assert!(g.map.find_path(start, room.center(), |_| false).is_some(), "seed {seed}: {room:?} unreachable");
            }
        }
    }

    #[test]
    fn markets_are_open_and_fully_reachable() {
        let p = MapParams { width: 58, height: 36, max_rooms: 8, room_min_size: 4, room_max_size: 6, style: crate::content::MapStyle::Market };
        for seed in 0..20 {
            let g = market(&p, &mut SimRng::derive(seed, streams::MAPGEN));
            assert!(g.rooms.len() >= 6, "seed {seed}: only {} rooms", g.rooms.len());
            let start = g.rooms[0].center();
            for room in &g.rooms {
                assert!(g.map.find_path(start, room.center(), |_| false).is_some(), "seed {seed}: {room:?} unreachable");
            }
            for (pos, tile) in g.map.iter() {
                if pos.x == 0 || pos.y == 0 || pos.x == g.map.width() - 1 || pos.y == g.map.height() - 1 {
                    assert_eq!(tile, Tile::Wall, "seed {seed}: open border at {pos:?}");
                }
            }
        }
    }

    #[test]
    fn sect_courtyards_are_open_and_fully_reachable() {
        let p = MapParams { width: 58, height: 36, max_rooms: 8, room_min_size: 4, room_max_size: 6, style: crate::content::MapStyle::Sect };
        for seed in 0..20 {
            let g = sect_courtyard(&p, &mut SimRng::derive(seed, streams::MAPGEN));
            assert!(g.rooms.len() >= 6, "seed {seed}: only {} rooms", g.rooms.len());
            let start = g.rooms[0].center();
            for room in &g.rooms {
                assert!(g.map.find_path(start, room.center(), |_| false).is_some(), "seed {seed}: {room:?} unreachable");
            }
            for (pos, tile) in g.map.iter() {
                if pos.x == 0 || pos.y == 0 || pos.x == g.map.width() - 1 || pos.y == g.map.height() - 1 {
                    assert_eq!(tile, Tile::Wall, "seed {seed}: open border at {pos:?}");
                }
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
        for seed in 0..20 {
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
