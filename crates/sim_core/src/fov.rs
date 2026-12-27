//! Field of view: symmetric shadowcasting (after Albert Ford's algorithm).
//!
//! Properties: if A can see B then B can see A (for floor cells, equal radius), walls bounding
//! a visible area are themselves visible, and there are no blind corners. All slope math uses
//! exact integer rationals, so results are identical on every platform.

use crate::grid::{GridPos, TileMap};

/// A set of cells on a map-sized grid (packed u64 bitset; cheap to test and union).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TileSet {
    width: i32,
    height: i32,
    words: Vec<u64>,
    count: usize,
}

impl TileSet {
    pub fn new(width: i32, height: i32) -> Self {
        let cells = (width.max(0) as usize).saturating_mul(height.max(0) as usize);
        Self { width, height, words: vec![0u64; cells.div_ceil(64)], count: 0 }
    }

    pub fn for_map(map: &TileMap) -> Self {
        Self::new(map.width(), map.height())
    }

    pub fn dims(&self) -> (i32, i32) {
        (self.width, self.height)
    }

    fn index(&self, pos: GridPos) -> Option<usize> {
        (pos.x >= 0 && pos.y >= 0 && pos.x < self.width && pos.y < self.height)
            .then(|| (pos.y * self.width + pos.x) as usize)
    }

    pub fn contains(&self, pos: GridPos) -> bool {
        self.index(pos)
            .is_some_and(|i| (self.words[i >> 6] & (1u64 << (i & 63))) != 0)
    }

    /// Returns true if the cell was newly inserted.
    pub fn insert(&mut self, pos: GridPos) -> bool {
        let Some(i) = self.index(pos) else { return false };
        let word = &mut self.words[i >> 6];
        let mask = 1u64 << (i & 63);
        if (*word & mask) != 0 {
            return false;
        }
        *word |= mask;
        self.count += 1;
        true
    }

    pub fn clear(&mut self) {
        self.words.fill(0);
        self.count = 0;
    }

    /// Add every cell of `other` (must have the same dimensions). Returns cells newly added.
    pub fn union_with(&mut self, other: &TileSet) -> usize {
        debug_assert_eq!((self.width, self.height), (other.width, other.height));
        let mut added = 0usize;
        for (mine, &theirs) in self.words.iter_mut().zip(&other.words) {
            let added_bits = theirs & !*mine;
            *mine |= theirs;
            added += added_bits.count_ones() as usize;
        }
        self.count += added;
        added
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Cells in row-major order.
    pub fn iter(&self) -> impl Iterator<Item = GridPos> + '_ {
        let w = self.width;
        let max_cells = (self.width.max(0) as usize).saturating_mul(self.height.max(0) as usize);
        self.words.iter().enumerate().flat_map(move |(word_idx, &word)| {
            TileWordIter { base: word_idx * 64, word, width: w, max_cells }
        })
    }
}

struct TileWordIter {
    base: usize,
    word: u64,
    width: i32,
    max_cells: usize,
}

impl Iterator for TileWordIter {
    type Item = GridPos;

    fn next(&mut self) -> Option<Self::Item> {
        if self.word == 0 || self.width <= 0 {
            return None;
        }
        let bit = self.word.trailing_zeros() as usize;
        self.word &= self.word - 1;
        let idx = self.base + bit;
        if idx >= self.max_cells {
            self.word = 0;
            return None;
        }
        Some(GridPos::new(idx as i32 % self.width, idx as i32 / self.width))
    }
}

/// Whether `offset` lies within a circular radius (the `+ r` softens the circle's flat sides).
pub fn within_radius(dx: i32, dy: i32, radius: i32) -> bool {
    dx * dx + dy * dy <= radius * radius + radius
}

/// Compute the cells visible from `origin` within `radius`.
pub fn compute_fov(map: &TileMap, origin: GridPos, radius: i32) -> TileSet {
    compute_fov_with(map, origin, radius, |_| false)
}

/// Compute the cells visible from `origin` within `radius`, treating cells where `blocks_extra(pos)`
/// returns `true` (e.g. closed doors) as opaque.
pub fn compute_fov_with<F: Fn(GridPos) -> bool>(
    map: &TileMap,
    origin: GridPos,
    radius: i32,
    blocks_extra: F,
) -> TileSet {
    let mut visible = TileSet::for_map(map);
    if !map.in_bounds(origin) || radius < 0 {
        return visible;
    }
    visible.insert(origin);
    for quadrant in [Quadrant::North, Quadrant::East, Quadrant::South, Quadrant::West] {
        let mut ctx = ScanCtx {
            map,
            origin,
            radius,
            quadrant,
            visible: &mut visible,
            blocks_extra: &blocks_extra,
        };
        ctx.scan(Row { depth: 1, start: Slope::new(-1, 1), end: Slope::new(1, 1) });
    }
    visible
}

#[derive(Clone, Copy)]
enum Quadrant {
    North,
    East,
    South,
    West,
}

/// Exact rational slope `num / den`, `den > 0`.
#[derive(Clone, Copy)]
struct Slope {
    num: i32,
    den: i32,
}

impl Slope {
    fn new(num: i32, den: i32) -> Self {
        Self { num, den }
    }
}

#[derive(Clone, Copy)]
struct Row {
    depth: i32,
    start: Slope,
    end: Slope,
}

impl Row {
    /// `round_ties_up(depth * start)`.
    fn min_col(&self) -> i32 {
        (2 * self.depth * self.start.num + self.start.den).div_euclid(2 * self.start.den)
    }

    /// `round_ties_down(depth * end)`.
    fn max_col(&self) -> i32 {
        -(self.end.den - 2 * self.depth * self.end.num).div_euclid(2 * self.end.den)
    }

    fn next(&self) -> Row {
        Row { depth: self.depth + 1, ..*self }
    }

    /// Cell lies within the row's slopes measured at its centre (keeps FOV symmetric).
    fn is_symmetric(&self, col: i32) -> bool {
        col * self.start.den >= self.depth * self.start.num && col * self.end.den <= self.depth * self.end.num
    }
}

/// Slope through the left edge of a cell: `(2*col - 1) / (2*depth)`.
fn slope_of(depth: i32, col: i32) -> Slope {
    Slope::new(2 * col - 1, 2 * depth)
}

struct ScanCtx<'a, F: Fn(GridPos) -> bool> {
    map: &'a TileMap,
    origin: GridPos,
    radius: i32,
    quadrant: Quadrant,
    visible: &'a mut TileSet,
    blocks_extra: &'a F,
}

impl<F: Fn(GridPos) -> bool> ScanCtx<'_, F> {
    fn transform(&self, depth: i32, col: i32) -> GridPos {
        let o = self.origin;
        match self.quadrant {
            Quadrant::North => GridPos::new(o.x + col, o.y - depth),
            Quadrant::South => GridPos::new(o.x + col, o.y + depth),
            Quadrant::East => GridPos::new(o.x + depth, o.y + col),
            Quadrant::West => GridPos::new(o.x - depth, o.y + col),
        }
    }

    fn is_wall(&self, depth: i32, col: i32) -> bool {
        let p = self.transform(depth, col);
        self.map.get(p).blocks_sight() || (self.blocks_extra)(p)
    }

    fn reveal(&mut self, depth: i32, col: i32) {
        if within_radius(depth, col, self.radius) {
            let pos = self.transform(depth, col);
            self.visible.insert(pos);
        }
    }

    fn scan(&mut self, mut row: Row) {
        if row.depth > self.radius {
            return;
        }
        // `None` = no previous cell in this row; `Some(true)` = wall; `Some(false)` = floor.
        let mut prev_wall: Option<bool> = None;
        for col in row.min_col()..=row.max_col() {
            let wall = self.is_wall(row.depth, col);
            if wall || row.is_symmetric(col) {
                self.reveal(row.depth, col);
            }
            if prev_wall == Some(true) && !wall {
                row.start = slope_of(row.depth, col);
            }
            if prev_wall == Some(false) && wall {
                let mut next = row.next();
                next.end = slope_of(row.depth, col);
                self.scan(next);
            }
            prev_wall = Some(wall);
        }
        if prev_wall == Some(false) {
            self.scan(row.next());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::MapParams;
    use crate::grid::Tile;
    use crate::mapgen::rooms_and_corridors;
    use crate::rng::{SimRng, streams};

    #[test]
    fn open_room_is_fully_visible_including_walls() {
        let map = TileMap::from_ascii(&["#######", "#.....#", "#.....#", "#.....#", "#######"]);
        let fov = compute_fov(&map, GridPos::new(3, 2), 10);
        for (pos, _) in map.iter() {
            assert!(fov.contains(pos), "{pos:?} should be visible");
        }
    }

    #[test]
    fn walls_hide_what_is_behind_them() {
        let map = TileMap::from_ascii(&["#########", "#...#...#", "#...#...#", "#...#...#", "#########"]);
        let fov = compute_fov(&map, GridPos::new(2, 2), 10);
        assert!(fov.contains(GridPos::new(4, 2)), "the wall itself is visible");
        assert!(!fov.contains(GridPos::new(6, 2)), "the room behind the wall is not");
    }

    #[test]
    fn radius_limits_vision() {
        let map = TileMap::new(41, 41, Tile::Floor);
        let fov = compute_fov(&map, GridPos::new(20, 20), 5);
        assert!(fov.contains(GridPos::new(25, 20)));
        assert!(!fov.contains(GridPos::new(26, 20)));
        assert!(!fov.contains(GridPos::new(25, 25)), "corners are outside the circle");
        assert!(fov.iter().all(|p| within_radius(p.x - 20, p.y - 20, 5)));
    }

    #[test]
    fn visibility_is_symmetric_on_generated_maps() {
        let params = MapParams { width: 40, height: 28, max_rooms: 8, room_min_size: 3, room_max_size: 8, style: Default::default() };
        for seed in 0..4 {
            let map = rooms_and_corridors(&params, &mut SimRng::derive(seed, streams::MAPGEN)).map;
            let floors: Vec<GridPos> = map.iter().filter(|(_, t)| t.is_walkable()).map(|(p, _)| p).collect();
            let fovs: Vec<TileSet> = floors.iter().map(|p| compute_fov(&map, *p, 8)).collect();
            for (i, a) in floors.iter().enumerate() {
                for (j, b) in floors.iter().enumerate() {
                    if fovs[i].contains(*b) {
                        assert!(fovs[j].contains(*a), "seed {seed}: {a:?} sees {b:?} but not vice versa");
                    }
                }
            }
        }
    }

    #[test]
    fn tileset_union_counts_new_cells() {
        let mut a = TileSet::new(4, 4);
        let mut b = TileSet::new(4, 4);
        a.insert(GridPos::new(0, 0));
        b.insert(GridPos::new(0, 0));
        b.insert(GridPos::new(3, 3));
        assert_eq!(a.union_with(&b), 1);
        assert_eq!(a.len(), 2);
        assert!(!a.insert(GridPos::new(3, 3)));
        assert!(!a.insert(GridPos::new(9, 9)), "out of bounds is ignored");
    }
}
