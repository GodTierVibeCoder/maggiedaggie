//! Top-down tile rendering. Terrain, creatures and items are drawn exclusively with the
//! active biome's 32-color palette. Until sprite art exists, entities fall back to glyphs.

use crate::game::{Game, Palette};
use crate::ui::{InputMode, UiState};
use bevy::prelude::*;
use sim_core::{GridPos, Tile};

/// World-space size of one grid cell, in pixels.
pub const TILE: f32 = 20.0;
const GLYPH_SIZE: f32 = 18.0;

const Z_TERRAIN: f32 = 0.0;
const Z_TERRAIN_GLYPH: f32 = 1.0;
const Z_ITEM: f32 = 2.0;
const Z_CREATURE: f32 = 3.0;
const Z_CURSOR: f32 = 5.0;

#[derive(Component)]
pub struct TerrainVisual;

/// A drawn terrain cell; `alt` selects the speckled floor color.
#[derive(Component, Clone, Copy)]
pub struct TerrainCell {
    pub pos: GridPos,
    pub tile: Tile,
    pub alt: bool,
}

/// Glyph drawn on top of terrain (e.g. stairs).
#[derive(Component)]
pub struct TerrainGlyph;

#[derive(Component)]
pub struct EntityGlyph;

#[derive(Component)]
pub struct TileCursor;

pub fn grid_to_world(pos: GridPos, z: f32) -> Vec3 {
    Vec3::new(pos.x as f32 * TILE, -(pos.y as f32) * TILE, z)
}

pub fn tile_at_world(world: Vec2) -> GridPos {
    GridPos::new((world.x / TILE).round() as i32, (-world.y / TILE).round() as i32)
}

pub fn setup_camera(mut commands: Commands) {
    commands.spawn(Camera2d);
    commands.spawn((
        TileCursor,
        Sprite::from_color(Color::NONE, Vec2::splat(TILE)),
        Transform::from_translation(Vec3::new(0.0, 0.0, Z_CURSOR)),
        Visibility::Hidden,
    ));
}

/// Rebuild terrain whenever a new world is generated.
pub fn rebuild_terrain(
    mut commands: Commands,
    game: Res<Game>,
    mut built_generation: Local<u64>,
    existing: Query<Entity, With<TerrainVisual>>,
    mut clear: ResMut<ClearColor>,
) {
    if *built_generation == game.generation {
        return;
    }
    *built_generation = game.generation;
    for e in &existing {
        commands.entity(e).despawn();
    }

    let palette = game.palette();
    clear.0 = palette.role(|r| r.ui_background);
    let map = game.sim.tile_map();
    for (pos, tile) in map.iter() {
        if tile == Tile::Wall {
            // Only draw walls that touch walkable ground; solid rock stays background.
            let exposed = sim_core::Direction::ALL.iter().any(|d| map.is_walkable(pos.step(*d)));
            if !exposed {
                continue;
            }
        }
        // Cheap deterministic speckle so floors aren't flat.
        let alt = (pos.x * 7 + pos.y * 13 + pos.x * pos.y) % 9 == 0;
        let cell = TerrainCell { pos, tile, alt };
        // Colors and visibility are assigned by `update_fog`.
        commands.spawn((
            TerrainVisual,
            cell,
            Sprite::from_color(Color::NONE, Vec2::splat(TILE)),
            Transform::from_translation(grid_to_world(pos, Z_TERRAIN)),
            Visibility::Hidden,
        ));
        if tile == Tile::StairsDown {
            commands.spawn((
                TerrainVisual,
                TerrainGlyph,
                cell,
                Text2d(">".to_string()),
                TextFont::from_font_size(GLYPH_SIZE),
                TextColor(Color::NONE),
                Transform::from_translation(grid_to_world(pos, Z_TERRAIN_GLYPH)),
                Visibility::Hidden,
            ));
        }
    }
    commands.insert_resource(palette);
}

/// Fog of war: visible cells in full color, explored cells in the palette's "remembered"
/// roles, unexplored cells hidden.
pub fn update_fog(
    game: Res<Game>,
    palette: Option<Res<Palette>>,
    mut last: Local<(u64, u64)>,
    mut cells: Query<(&TerrainCell, &mut Sprite, &mut Visibility), Without<TerrainGlyph>>,
    mut glyphs: Query<(&TerrainCell, &mut TextColor, &mut Visibility), With<TerrainGlyph>>,
) {
    let Some(palette) = palette else { return };
    let key = (game.generation, game.revision);
    if *last == key && !palette.is_changed() {
        return;
    }
    *last = key;
    let vision = game.sim.player_vision();

    for (cell, mut sprite, mut visibility) in &mut cells {
        let seen = vision.is_visible(cell.pos);
        if !seen && !vision.is_explored(cell.pos) {
            *visibility = Visibility::Hidden;
            continue;
        }
        sprite.color = match (cell.tile, seen) {
            (Tile::Wall, true) => palette.role(|r| r.wall),
            (Tile::Wall, false) => palette.role(|r| r.wall_remembered),
            (_, true) if cell.alt => palette.role(|r| r.floor_alt),
            (_, true) => palette.role(|r| r.floor),
            (_, false) => palette.role(|r| r.floor_remembered),
        };
        *visibility = Visibility::Visible;
    }
    for (cell, mut color, mut visibility) in &mut glyphs {
        let seen = vision.is_visible(cell.pos);
        if !seen && !vision.is_explored(cell.pos) {
            *visibility = Visibility::Hidden;
            continue;
        }
        color.0 = if seen { palette.role(|r| r.stairs_down) } else { palette.role(|r| r.ui_text_dim) };
        *visibility = Visibility::Visible;
    }
}

/// Respawn creature/item glyphs whenever the simulation changed.
pub fn sync_entities(
    mut commands: Commands,
    mut game: ResMut<Game>,
    palette: Option<Res<Palette>>,
    mut synced_revision: Local<u64>,
    existing: Query<Entity, With<EntityGlyph>>,
) {
    let Some(palette) = palette else { return };
    if *synced_revision == game.revision && !palette.is_changed() {
        return;
    }
    *synced_revision = game.revision;
    for e in &existing {
        commands.entity(e).despawn();
    }
    for view in game.sim.entity_views() {
        // Fog of war: only what the player can currently see (their own corpse always shows).
        if !view.visible && !view.is_player {
            continue;
        }
        let (glyph, color) = if view.dead {
            ('%', palette.role(|r| r.ui_danger))
        } else {
            (view.glyph, palette.get(view.palette_index))
        };
        let z = if view.is_creature { Z_CREATURE } else { Z_ITEM };
        // Sprite keys (view.sprite) will be honoured once art is registered; glyph is the guaranteed fallback.
        commands.spawn((
            EntityGlyph,
            Text2d(glyph.to_string()),
            TextFont::from_font_size(GLYPH_SIZE),
            TextColor(color),
            Transform::from_translation(grid_to_world(view.pos, z)),
        ));
    }
}

/// Keep the camera centred on the player.
pub fn follow_player(mut game: ResMut<Game>, mut camera: Single<&mut Transform, With<Camera2d>>) {
    if let Some(player) = game.sim.entity_views().into_iter().find(|v| v.is_player) {
        let target = grid_to_world(player.pos, camera.translation.z);
        camera.translation = target;
    }
}

/// Highlight the look-mode cursor or the tile a context menu belongs to.
pub fn update_tile_cursor(
    ui: Res<UiState>,
    palette: Option<Res<Palette>>,
    mut cursor: Single<(&mut Transform, &mut Sprite, &mut Visibility), With<TileCursor>>,
) {
    let Some(palette) = palette else { return };
    let (transform, sprite, visibility) = &mut *cursor;
    let tile = match (&ui.menu, ui.mode) {
        (Some(menu), _) => menu.tile,
        (None, InputMode::Look | InputMode::Targeting(_)) => Some(ui.look_cursor),
        _ => None,
    };
    let role_color = if matches!(ui.mode, InputMode::Targeting(_)) {
        palette.role(|r| r.ui_danger)
    } else {
        palette.role(|r| r.ui_highlight)
    };
    match tile {
        Some(tile) => {
            transform.translation = grid_to_world(tile, Z_CURSOR);
            sprite.color = role_color.with_alpha(0.45);
            **visibility = Visibility::Visible;
        }
        None => **visibility = Visibility::Hidden,
    }
}
