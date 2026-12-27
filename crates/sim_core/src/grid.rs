//! The 2D tile grid of the active chunk, plus spatial helpers (line of sight, pathfinding).

use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Position on the active chunk's grid.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub struct GridPos {
    pub x: i32,
    pub y: i32,
}

impl GridPos {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub fn step(self, dir: Direction) -> Self {
        let (dx, dy) = dir.delta();
        Self::new(self.x + dx, self.y + dy)
    }

    /// King-move distance (diagonals cost the same as orthogonals).
    pub fn chebyshev(self, other: Self) -> i32 {
        (self.x - other.x).abs().max((self.y - other.y).abs())
    }

    pub fn distance_sq(self, other: Self) -> i32 {
        let (dx, dy) = (self.x - other.x, self.y - other.y);
        dx * dx + dy * dy
    }
}

/// Eight-way movement direction. `y` grows downward (south).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Direction {
    N,
    NE,
    E,
    SE,
    S,
    SW,
    W,
    NW,
}

impl Direction {
    /// Fixed iteration order; relied upon for deterministic pathfinding and AI.
    pub const ALL: [Direction; 8] = [
        Direction::N,
        Direction::NE,
        Direction::E,
        Direction::SE,
        Direction::S,
        Direction::SW,
        Direction::W,
        Direction::NW,
    ];

    pub fn delta(self) -> (i32, i32) {
        match self {
            Direction::N => (0, -1),
            Direction::NE => (1, -1),
            Direction::E => (1, 0),
            Direction::SE => (1, 1),
            Direction::S => (0, 1),
            Direction::SW => (-1, 1),
            Direction::W => (-1, 0),
            Direction::NW => (-1, -1),
        }
    }

    /// Direction matching the sign of a delta; `None` for (0, 0).
    pub fn from_delta(dx: i32, dy: i32) -> Option<Self> {
        let d = (dx.signum(), dy.signum());
        Direction::ALL.into_iter().find(|dir| dir.delta() == d)
    }

    /// Exact opposite direction (`N <-> S`, `NE <-> SW`, etc.).
    pub fn opposite(self) -> Self {
        let (dx, dy) = self.delta();
        Self::from_delta(-dx, -dy).unwrap_or(self)
    }

    /// Direction of a single step from `from` toward `to`.
    pub fn toward(from: GridPos, to: GridPos) -> Option<Self> {
        Self::from_delta(to.x - from.x, to.y - from.y)
    }
}

/// Terrain of a single cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Tile {
    Wall,
    Floor,
    StairsDown,
    StairsUp,
    /// Lattice window in a building wall: blocks walking, passes line-of-sight cleanly.
    Window,
    /// Flagstone cobble avenue or settlement plaza.
    PavedRoad,
    /// Indoor planked floor or courtyard veranda.
    WoodFloor,
    /// Polished spirit-jade hall or palace floor.
    JadeFloor,
    /// Stone arch bridge or wooden boardwalk spanning water.
    Bridge,
    /// Calm settlement canal or stream water (swimmable; sweep/breath hazard without Qinggong).
    CanalWater,
    /// Swift wilderness river rapids (strong downstream sweep & drowning hazard without Qinggong).
    SwiftRiver,
    /// Steaming mineral bathhouse / hot spring (restorative warmth & buffs).
    HotSpring,
    /// Dense bamboo thicket or mountain pine canopy (blocks walking & sight).
    BambooGrove,
    /// Lush swaying meadow or spirit grass (walkable outdoor cover).
    TallGrass,
    /// Irrigated terraced herb/rice paddy (walkable cultivation plot).
    SpiritPaddy,
    /// Ornamental courtyard pond with lily pads and koi (blocks walking, passes sight).
    LotusPond,
    /// Sheer mountain drop or floating-isle cloud chasm (blocks walking, passes sight).
    CliffEdge,
    /// Organic packed-earth wilderness footpath (walkable).
    DirtTrail,
    /// Low Chinese courtyard timber fence or ward railing (blocks walking, passes sight).
    TimberFence,
    /// Carved temple/terrace stone steps linking elevation tiers (walkable).
    StoneSteps,
}

impl Tile {
    pub fn is_walkable(self) -> bool {
        !matches!(
            self,
            Tile::Wall | Tile::Window | Tile::BambooGrove | Tile::LotusPond | Tile::CliffEdge | Tile::TimberFence
        )
    }

    pub fn blocks_sight(self) -> bool {
        matches!(self, Tile::Wall | Tile::BambooGrove)
    }

    pub fn is_water(self) -> bool {
        matches!(self, Tile::CanalWater | Tile::SwiftRiver)
    }

    pub fn is_floor_like(self) -> bool {
        matches!(
            self,
            Tile::Floor
                | Tile::PavedRoad
                | Tile::WoodFloor
                | Tile::JadeFloor
                | Tile::Bridge
                | Tile::TallGrass
                | Tile::SpiritPaddy
                | Tile::DirtTrail
                | Tile::StoneSteps
        )
    }

    pub fn ascii_char(self) -> char {
        match self {
            Tile::Wall => '#',
            Tile::Floor => '.',
            Tile::StairsDown => '>',
            Tile::StairsUp => '<',
            Tile::Window => '"',
            Tile::PavedRoad => ':',
            Tile::WoodFloor => ',',
            Tile::JadeFloor => ';',
            Tile::Bridge => '=',
            Tile::CanalWater => '~',
            Tile::SwiftRiver => '%',
            Tile::HotSpring => 'h',
            Tile::BambooGrove => 'T',
            Tile::TallGrass => 'g',
            Tile::SpiritPaddy => 'p',
            Tile::LotusPond => 'L',
            Tile::CliffEdge => '^',
            Tile::DirtTrail => 'd',
            Tile::TimberFence => 'f',
            Tile::StoneSteps => 's',
        }
    }

    pub fn from_ascii_char(ch: char) -> Self {
        match ch {
            '.' => Tile::Floor,
            '>' => Tile::StairsDown,
            '<' => Tile::StairsUp,
            '"' => Tile::Window,
            ':' => Tile::PavedRoad,
            ',' => Tile::WoodFloor,
            ';' => Tile::JadeFloor,
            '=' => Tile::Bridge,
            '~' => Tile::CanalWater,
            '%' => Tile::SwiftRiver,
            'h' => Tile::HotSpring,
            'T' => Tile::BambooGrove,
            'g' => Tile::TallGrass,
            'p' => Tile::SpiritPaddy,
            'L' => Tile::LotusPond,
            '^' => Tile::CliffEdge,
            'd' => Tile::DirtTrail,
            'f' => Tile::TimberFence,
            's' => Tile::StoneSteps,
            _ => Tile::Wall,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Tile::Wall => "wall",
            Tile::Floor => "floor",
            Tile::StairsDown => "stairs leading down",
            Tile::StairsUp => "stairs leading up",
            Tile::Window => "lattice window",
            Tile::PavedRoad => "paved stone avenue",
            Tile::WoodFloor => "planked timber floor",
            Tile::JadeFloor => "polished jade floor",
            Tile::Bridge => "stone arch bridge",
            Tile::CanalWater => "jade canal water",
            Tile::SwiftRiver => "swift river rapids",
            Tile::HotSpring => "steaming hot spring",
            Tile::BambooGrove => "dense bamboo grove",
            Tile::TallGrass => "swaying spirit grass",
            Tile::SpiritPaddy => "irrigated spirit paddy",
            Tile::LotusPond => "ornamental lotus pond",
            Tile::CliffEdge => "sheer mountain chasm",
            Tile::DirtTrail => "winding dirt trail",
            Tile::TimberFence => "courtyard timber fence",
            Tile::StoneSteps => "carved stone steps",
        }
    }
}

/// Terrain of the active chunk.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct TileMap {
    width: i32,
    height: i32,
    tiles: Vec<Tile>,
}

impl TileMap {
    pub fn new(width: i32, height: i32, fill: Tile) -> Self {
        assert!(width > 0 && height > 0, "TileMap dimensions must be positive");
        Self { width, height, tiles: vec![fill; (width * height) as usize] }
    }

    /// Build a map from rows of ASCII: `#` wall, `.` floor, `>` stairs down, `<` stairs up. Handy for tests.
    pub fn from_ascii(rows: &[&str]) -> Self {
        let height = rows.len() as i32;
        let width = rows.iter().map(|r| r.chars().count()).max().unwrap_or(0) as i32;
        let mut map = Self::new(width.max(1), height.max(1), Tile::Wall);
        for (y, row) in rows.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                map.set(GridPos::new(x as i32, y as i32), Tile::from_ascii_char(ch));
            }
        }
        map
    }

    /// First cell holding `tile`, in row-major order.
    pub fn find(&self, tile: Tile) -> Option<GridPos> {
        self.iter().find(|(_, t)| *t == tile).map(|(p, _)| p)
    }

    /// Fast linear check for whether any cell on this map holds `tile`.
    pub fn contains_tile(&self, tile: Tile) -> bool {
        self.tiles.contains(&tile)
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    /// Rows of ASCII (`#` wall, `.` floor, `>`/`<` stairs, `"` window, `:`/`, `/`;`/`=` floors/bridges,
    /// `~`/`%`/`h` water/springs); inverse of [`from_ascii`](Self::from_ascii).
    pub fn to_ascii(&self) -> Vec<String> {
        (0..self.height)
            .map(|y| (0..self.width).map(|x| self.get(GridPos::new(x, y)).ascii_char()).collect())
            .collect()
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn in_bounds(&self, pos: GridPos) -> bool {
        pos.x >= 0 && pos.y >= 0 && pos.x < self.width && pos.y < self.height
    }

    fn index(&self, pos: GridPos) -> usize {
        (pos.y * self.width + pos.x) as usize
    }

    /// Tile at `pos`; out-of-bounds reads as [`Tile::Wall`].
    pub fn get(&self, pos: GridPos) -> Tile {
        if self.in_bounds(pos) { self.tiles[self.index(pos)] } else { Tile::Wall }
    }

    pub fn set(&mut self, pos: GridPos, tile: Tile) {
        if self.in_bounds(pos) {
            let i = self.index(pos);
            self.tiles[i] = tile;
        }
    }

    pub fn is_walkable(&self, pos: GridPos) -> bool {
        self.get(pos).is_walkable()
    }

    /// Iterate all cells in row-major order.
    pub fn iter(&self) -> impl Iterator<Item = (GridPos, Tile)> + '_ {
        self.tiles
            .iter()
            .enumerate()
            .map(|(i, t)| (GridPos::new(i as i32 % self.width, i as i32 / self.width), *t))
    }

    /// Bresenham line of sight; only intermediate cells can block.
    pub fn line_of_sight(&self, from: GridPos, to: GridPos) -> bool {
        self.line_of_sight_with(from, to, |_| false)
    }

    /// Bresenham line of sight with custom extra opaque cells (e.g. closed doors).
    pub fn line_of_sight_with(&self, from: GridPos, to: GridPos, extra_blocks: impl Fn(GridPos) -> bool) -> bool {
        let (mut x, mut y) = (from.x, from.y);
        let dx = (to.x - from.x).abs();
        let dy = -(to.y - from.y).abs();
        let sx = if from.x < to.x { 1 } else { -1 };
        let sy = if from.y < to.y { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            if x == to.x && y == to.y {
                return true;
            }
            let cur = GridPos::new(x, y);
            if (x, y) != (from.x, from.y) && (self.get(cur).blocks_sight() || extra_blocks(cur)) {
                return false;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    /// Cells on the Bresenham line from `from` to `to`, excluding `from`, including `to`.
    pub fn line(from: GridPos, to: GridPos) -> Vec<GridPos> {
        let mut cells = Vec::new();
        let (mut x, mut y) = (from.x, from.y);
        let dx = (to.x - from.x).abs();
        let dy = -(to.y - from.y).abs();
        let sx = if from.x < to.x { 1 } else { -1 };
        let sy = if from.y < to.y { 1 } else { -1 };
        let mut err = dx + dy;
        while (x, y) != (to.x, to.y) {
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
            cells.push(GridPos::new(x, y));
        }
        cells
    }

    /// Prefer dry land & bridges first, falling back to swimming through water only if required.
    pub fn find_dry_preferred_path(&self, start: GridPos, goal: GridPos, is_blocked: impl Fn(GridPos) -> bool) -> Option<Vec<GridPos>> {
        if !self.get(start).is_water()
            && !self.get(goal).is_water()
            && let Some(dry) = self.find_path(start, goal, |p| self.get(p).is_water() || is_blocked(p))
        {
            return Some(dry);
        }
        self.find_path(start, goal, is_blocked)
    }

    /// Breadth-first 8-way path from `start` to `goal`, excluding `start`, including `goal`.
    /// `is_blocked` marks dynamic obstacles (creatures); the goal itself is always enterable
    /// if its terrain is walkable. Returns `None` when unreachable.
    pub fn find_path(&self, start: GridPos, goal: GridPos, is_blocked: impl Fn(GridPos) -> bool) -> Option<Vec<GridPos>> {
        if start == goal {
            return Some(Vec::new());
        }
        if !self.in_bounds(start) || !self.is_walkable(goal) {
            return None;
        }
        let mut came_from: Vec<Option<GridPos>> = vec![None; self.tiles.len()];
        let mut visited = vec![false; self.tiles.len()];
        let mut frontier = VecDeque::new();
        visited[self.index(start)] = true;
        frontier.push_back(start);

        while let Some(cur) = frontier.pop_front() {
            if cur == goal {
                let mut path = vec![goal];
                let mut node = goal;
                while let Some(prev) = came_from[self.index(node)] {
                    if prev == start {
                        break;
                    }
                    path.push(prev);
                    node = prev;
                }
                path.reverse();
                return Some(path);
            }
            for dir in Direction::ALL {
                let next = cur.step(dir);
                if !self.in_bounds(next) || visited[self.index(next)] || !self.is_walkable(next) {
                    continue;
                }
                if next != goal && is_blocked(next) {
                    continue;
                }
                let ni = self.index(next);
                visited[ni] = true;
                came_from[ni] = Some(cur);
                frontier.push_back(next);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walls_block_line_of_sight() {
        let map = TileMap::from_ascii(&["#######", "#..#..#", "#######"]);
        assert!(map.line_of_sight(GridPos::new(1, 1), GridPos::new(2, 1)));
        assert!(!map.line_of_sight(GridPos::new(1, 1), GridPos::new(5, 1)));
    }

    #[test]
    fn path_goes_around_obstacles() {
        let map = TileMap::from_ascii(&["#######", "#.....#", "#.###.#", "#.....#", "#######"]);
        let path = map.find_path(GridPos::new(1, 2), GridPos::new(5, 2), |_| false).unwrap();
        assert_eq!(*path.last().unwrap(), GridPos::new(5, 2));
        assert!(path.iter().all(|p| map.is_walkable(*p)));
        assert_eq!(path.len(), 4);
    }

    #[test]
    fn unreachable_goal_returns_none() {
        let map = TileMap::from_ascii(&["#####", "#.#.#", "#####"]);
        assert!(map.find_path(GridPos::new(1, 1), GridPos::new(3, 1), |_| false).is_none());
    }
}
