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
