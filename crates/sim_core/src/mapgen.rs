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
/// so the whole map is reachable. Stairs down are placed in the last room.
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

    if rooms.len() > 1 {
        map.set(rooms[rooms.len() - 1].center(), Tile::StairsDown);
    }

    GeneratedMap { map, rooms }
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
        MapParams { width: 60, height: 36, max_rooms: 12, room_min_size: 4, room_max_size: 9 }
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
