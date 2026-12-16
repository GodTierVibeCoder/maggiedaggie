//! maggiedaggie client: Bevy presentation layer over the headless `sim_core` simulation.
//!
//! Usage: `cargo run -p client -- [--seed <u64>] [--biome <id>] [--mods <dir>]`

mod game;
mod input;
mod render;
mod ui;

use bevy::prelude::*;
use game::{Game, LaunchOptions};

fn main() {
    let options = match LaunchOptions::from_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(2);
        }
    };
    let content = match sim_core::load_mods_dir(&options.mods_dir) {
        Ok(c) => c,
        Err(errors) => {
            eprintln!("{errors}");
            std::process::exit(1);
        }
    };
    for note in &content.overrides {
        println!("mod override: {note}");
    }
    let game = match Game::new(content, options.seed, options.biome) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };

    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "maggiedaggie".to_string(),
                resolution: (1280u32, 800u32).into(),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(game)
        .insert_resource(ui::UiState::default())
        .insert_resource(ClearColor(Color::BLACK))
        .add_systems(Startup, (render::setup_camera, ui::setup_ui))
        .add_systems(
            Update,
            (
                input::keyboard_input,
                input::mouse_input,
                render::rebuild_terrain,
                render::update_fog,
                render::sync_entities,
                render::follow_player,
                render::update_tile_cursor,
                ui::update_hud,
                ui::update_inventory_panel,
                ui::update_menu,
            )
                .chain(),
        )
        .run();
}
