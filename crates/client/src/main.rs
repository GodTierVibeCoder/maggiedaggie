//! maggiedaggie client: Bevy presentation layer over the headless `sim_core` simulation.
//!
//! Usage: `cargo run -p client -- [--seed <u64>] [--biome <id>] [--mods <dir>] [--screenshot <png>]
//! [--permadeath] [--load]`
//!
//! `--screenshot` renders a few frames, saves the window to the given PNG and exits
//! (used for automated visual checks).

// Release builds are a windowed application (no console window).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod game;
mod input;
mod render;
mod sprites;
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
    let library = match content.palettes.get(sim_core::content::REFERENCE_PALETTE) {
        Some(reference) => sprites::SpriteLibrary::load(&options.mods_dir, &reference.colors),
        None => {
            eprintln!("warning: no `reference` palette; sprites disabled, using glyphs");
            sprites::SpriteLibrary::default()
        }
    };
    for problem in &library.problems {
        eprintln!("sprite warning: {problem}");
    }
    println!("loaded {} sprites", library.len());
    let game = match Game::new(content, options.seed, options.biome.clone(), options.save_path(), options.permadeath) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };
    let mut game = game;
    if options.load {
        match game.load() {
            Ok(msg) => println!("{msg}"),
            Err(e) => eprintln!("could not load quicksave: {e}"),
        }
    }

    // Start with the biome's own colors so no default white/black ever flashes on screen.
    let palette = game.palette();
    let clear = palette.role(|r| r.ui_background);
    let mut ui_state = ui::UiState::default();
    if options.profile
        && let Some(player) = game.sim.player()
    {
        ui_state.mode = ui::InputMode::Profile(player);
    }

    let mut app = App::new();
    if let Some(path) = options.screenshot.clone() {
        app.insert_resource(ScreenshotRequest { path, frame: 0 }).add_systems(Update, screenshot_and_exit);
    }
    app
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: match option_env!("MAGGIEDAGGIE_BUILD") {
                    Some(build) => format!("maggiedaggie - build {build}"),
                    None => "maggiedaggie (dev)".to_string(),
                },
                resolution: (1280u32, 800u32).into(),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(game)
        .insert_resource(library)
        .insert_resource(ui_state)
        .insert_resource(palette)
        .insert_resource(ClearColor(clear))
        .add_systems(Startup, (render::setup_camera, ui::setup_ui))
        .add_systems(
            Update,
            (
                input::keyboard_input,
                input::mouse_input,
                sprites::rebuild_sprite_textures,
                render::rebuild_terrain,
                render::update_fog,
                render::sync_entities,
                render::follow_player,
                render::update_tile_cursor,
                ui::update_hud,
                ui::update_inventory_panel,
                ui::update_profile_panel,
                ui::update_menu,
                ui::update_end_screen,
            )
                .chain(),
        )
        .run();
}

#[derive(Resource)]
struct ScreenshotRequest {
    path: std::path::PathBuf,
    frame: u32,
}

/// Let a few frames render, capture the primary window, then exit.
fn screenshot_and_exit(mut commands: Commands, mut request: ResMut<ScreenshotRequest>, mut exit: MessageWriter<AppExit>) {
    use bevy::render::view::window::screenshot::{Screenshot, save_to_disk};
    request.frame += 1;
    if request.frame == 90 {
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(request.path.clone()));
    }
    if request.frame == 150 {
        exit.write(AppExit::Success);
    }
}
