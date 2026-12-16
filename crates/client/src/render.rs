//! Top-down tile rendering. Terrain, creatures and items are drawn exclusively with the
//! active biome's 32-color palette: sprites come from the palette-indexed [`SpriteLibrary`],
//! and anything without a sprite falls back to its glyph.

use crate::game::{Game, Palette};
use crate::sprites::SpriteLibrary;
use crate::ui::{InputMode, UiState};
use bevy::prelude::*;
use sim_core::{GridPos, Tile};

/// World-space size of one grid cell, in pixels (16-pixel sprites drawn at 2x).
pub const TILE: f32 = 32.0;
const GLYPH_SIZE: f32 = 26.0;

const Z_TERRAIN: f32 = 0.0;
const Z_TERRAIN_GLYPH: f32 = 1.0;
const Z_ITEM: f32 = 2.0;
const Z_CREATURE: f32 = 3.0;
const Z_CURSOR: f32 = 5.0;

#[derive(Component)]
pub struct TerrainVisual;

/// A drawn terrain cell. `texture` is used while the cell is visible; remembered cells are
/// drawn flat in the palette's "remembered" role colors.
#[derive(Component, Clone)]
pub struct TerrainCell {
    pub pos: GridPos,
    pub tile: Tile,
    pub alt: bool,
    pub texture: Option<Handle<Image>>,
}

/// Glyph drawn on top of terrain (e.g. stairs) when no overlay sprite exists.
#[derive(Component)]
pub struct TerrainGlyph;

/// Sprite drawn on top of terrain (e.g. stairs), shown once explored.
#[derive(Component)]
pub struct TerrainOverlay;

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

fn sized_sprite(image: Handle<Image>) -> Sprite {
    Sprite { image, custom_size: Some(Vec2::splat(TILE)), ..default() }
}

/// Rebuild terrain whenever a new world is generated.
pub fn rebuild_terrain(
    mut commands: Commands,
    game: Res<Game>,
    library: Res<SpriteLibrary>,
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
    let biome = game.sim.biome().id.clone();
    let floor_tex = library.first(&[&format!("{biome}_floor"), "floor"]);
    let wall_tex = library.first(&[&format!("{biome}_wall"), "wall"]);
    let stairs_tex = library.first(&[&format!("{biome}_stairs_down"), "stairs_down"]);
    let stairs_up_tex = library.first(&[&format!("{biome}_stairs_up"), "stairs_up"]);

    let map = game.sim.tile_map();
    for (pos, tile) in map.iter() {
        if tile == Tile::Wall {
            // Only draw walls that touch walkable ground; solid rock stays background.
            let exposed = sim_core::Direction::ALL.iter().any(|d| map.is_walkable(pos.step(*d)));
            if !exposed {
                continue;
            }
        }
        // Cheap deterministic speckle so untextured floors aren't flat.
        let alt = (pos.x * 7 + pos.y * 13 + pos.x * pos.y) % 9 == 0;
        let texture = if tile == Tile::Wall { wall_tex.clone() } else { floor_tex.clone() };
        let cell = TerrainCell { pos, tile, alt, texture };
        // Colors, textures and visibility are assigned by `update_fog`.
        commands.spawn((
            TerrainVisual,
            cell.clone(),
            Sprite::from_color(Color::NONE, Vec2::splat(TILE)),
            Transform::from_translation(grid_to_world(pos, Z_TERRAIN)),
            Visibility::Hidden,
        ));
        if matches!(tile, Tile::StairsDown | Tile::StairsUp) {
            let (texture, glyph) =
                if tile == Tile::StairsDown { (&stairs_tex, ">") } else { (&stairs_up_tex, "<") };
            match texture {
                Some(tex) => commands.spawn((
                    TerrainVisual,
                    TerrainOverlay,
                    cell,
                    sized_sprite(tex.clone()),
                    Transform::from_translation(grid_to_world(pos, Z_TERRAIN_GLYPH)),
                    Visibility::Hidden,
                )),
                None => commands.spawn((
                    TerrainVisual,
                    TerrainGlyph,
                    cell,
                    Text2d(glyph.to_string()),
                    TextFont::from_font_size(GLYPH_SIZE),
                    TextColor(Color::NONE),
                    Transform::from_translation(grid_to_world(pos, Z_TERRAIN_GLYPH)),
                    Visibility::Hidden,
                )),
            };
        }
    }
    commands.insert_resource(palette);
}

/// Fog of war: visible cells show their sprite (or full color), explored cells are drawn flat
/// in the palette's "remembered" roles, unexplored cells are hidden.
pub fn update_fog(
    game: Res<Game>,
    palette: Option<Res<Palette>>,
    mut last: Local<(u64, u64)>,
    mut cells: Query<(&TerrainCell, &mut Sprite, &mut Visibility), (Without<TerrainGlyph>, Without<TerrainOverlay>)>,
    mut glyphs: Query<(&TerrainCell, &mut TextColor, &mut Visibility), With<TerrainGlyph>>,
    mut overlays: Query<(&TerrainCell, &mut Visibility), (With<TerrainOverlay>, Without<TerrainGlyph>)>,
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
        match (&cell.texture, seen) {
            (Some(texture), true) => {
                sprite.image = texture.clone();
                sprite.color = Color::WHITE;
            }
            _ => {
                sprite.image = Handle::default();
                sprite.color = match (cell.tile, seen) {
                    (Tile::Wall, true) => palette.role(|r| r.wall),
                    (Tile::Wall, false) => palette.role(|r| r.wall_remembered),
                    (_, true) if cell.alt => palette.role(|r| r.floor_alt),
                    (_, true) => palette.role(|r| r.floor),
                    (_, false) => palette.role(|r| r.floor_remembered),
                };
            }
        }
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
    for (cell, mut visibility) in &mut overlays {
        *visibility = if vision.is_explored(cell.pos) { Visibility::Visible } else { Visibility::Hidden };
    }
}

/// Respawn creature/item visuals whenever the simulation changed.
pub fn sync_entities(
    mut commands: Commands,
    mut game: ResMut<Game>,
    library: Res<SpriteLibrary>,
    palette: Option<Res<Palette>>,
    mut synced: Local<(u64, u64)>,
    existing: Query<Entity, With<EntityGlyph>>,
) {
    let Some(palette) = palette else { return };
    let key = (game.revision, game.generation);
    if *synced == key && !palette.is_changed() {
        return;
    }
    *synced = key;
    for e in &existing {
        commands.entity(e).despawn();
    }
    for view in game.sim.entity_views() {
        // Fog of war: only what the player can currently see (their own corpse always shows).
        if !view.visible && !view.is_player {
            continue;
        }
        let z = if view.is_creature { Z_CREATURE } else { Z_ITEM };
        let transform = Transform::from_translation(grid_to_world(view.pos, z));
        let sprite_key = view.sprite.clone().or(view.kind.clone());
        let texture = if view.dead { None } else { sprite_key.and_then(|k| library.get(&k)) };
        match texture {
            Some(texture) => {
                commands.spawn((EntityGlyph, sized_sprite(texture), transform));
            }
            None => {
                // Guaranteed fallback: the glyph, in a palette color.
                let (glyph, color) = if view.dead {
                    ('%', palette.role(|r| r.ui_danger))
                } else {
                    (view.glyph, palette.get(view.palette_index))
                };
                commands.spawn((
                    EntityGlyph,
                    Text2d(glyph.to_string()),
                    TextFont::from_font_size(GLYPH_SIZE),
                    TextColor(color),
                    transform,
                ));
            }
        }
    }
}

/// Keep the camera centred on the player.
pub fn follow_player(mut game: ResMut<Game>, mut camera: Single<&mut Transform, With<Camera2d>>) {
    if let Some(pos) = game.sim.player_pos() {
        let target = grid_to_world(pos, camera.translation.z);
        if camera.translation != target {
            camera.translation = target;
        }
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
