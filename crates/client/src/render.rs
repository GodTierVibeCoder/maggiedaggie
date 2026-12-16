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
        let color = match tile {
            Tile::Wall => {
                // Only draw walls that touch walkable ground; solid rock stays background.
                let exposed = sim_core::Direction::ALL.iter().any(|d| map.is_walkable(pos.step(*d)));
                if !exposed {
                    continue;
                }
                palette.role(|r| r.wall)
            }
            Tile::Floor | Tile::StairsDown => {
                // Cheap deterministic speckle so floors aren't flat.
                let speckle = (pos.x * 7 + pos.y * 13 + pos.x * pos.y) % 9 == 0;
                if speckle { palette.role(|r| r.floor_alt) } else { palette.role(|r| r.floor) }
            }
        };
        commands.spawn((
            TerrainVisual,
            Sprite::from_color(color, Vec2::splat(TILE)),
            Transform::from_translation(grid_to_world(pos, Z_TERRAIN)),
        ));
        if tile == Tile::StairsDown {
            commands.spawn((
                TerrainVisual,
                Text2d(">".to_string()),
                TextFont::from_font_size(GLYPH_SIZE),
                TextColor(palette.role(|r| r.stairs_down)),
                Transform::from_translation(grid_to_world(pos, Z_TERRAIN_GLYPH)),
            ));
        }
    }
    commands.insert_resource(palette);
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
        (Some(menu), _) => Some(menu.tile),
        (None, InputMode::Look) => Some(ui.look_cursor),
        _ => None,
    };
    match tile {
        Some(tile) => {
            transform.translation = grid_to_world(tile, Z_CURSOR);
            sprite.color = palette.role(|r| r.ui_highlight).with_alpha(0.45);
            **visibility = Visibility::Visible;
        }
        None => **visibility = Visibility::Hidden,
    }
}
