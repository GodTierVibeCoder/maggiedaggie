//! Keyboard-first input plus right-click context menus. Every action reachable with the
//! mouse is also reachable from the keyboard (look mode + Enter opens the tile menu; the
//! inventory's letter keys open item menus).

use crate::game::Game;
use crate::render::tile_at_world;
use crate::ui::{
    ContextMenu, InputMode, MenuCommand, MenuItem, TargetPurpose, UiState, inventory_row_at, menu_contains, menu_row_at,
};
use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use sim_core::content::TechniqueEffect;
use sim_core::{Action, AdvanceOutcome, Direction, Entity, GridPos};

const REPEAT_DELAY: f32 = 0.28;
const REPEAT_INTERVAL: f32 = 0.075;

const DIRECTION_KEYS: [(Direction, [KeyCode; 4]); 8] = [
    (Direction::N, [KeyCode::KeyW, KeyCode::ArrowUp, KeyCode::KeyK, KeyCode::Numpad8]),
    (Direction::S, [KeyCode::KeyS, KeyCode::ArrowDown, KeyCode::KeyJ, KeyCode::Numpad2]),
    (Direction::W, [KeyCode::KeyA, KeyCode::ArrowLeft, KeyCode::KeyH, KeyCode::Numpad4]),
    (Direction::E, [KeyCode::KeyD, KeyCode::ArrowRight, KeyCode::KeyL, KeyCode::Numpad6]),
    (Direction::NW, [KeyCode::KeyQ, KeyCode::KeyY, KeyCode::Numpad7, KeyCode::Numpad7]),
    (Direction::NE, [KeyCode::KeyE, KeyCode::KeyU, KeyCode::Numpad9, KeyCode::Numpad9]),
    (Direction::SW, [KeyCode::KeyZ, KeyCode::KeyB, KeyCode::Numpad1, KeyCode::Numpad1]),
    (Direction::SE, [KeyCode::KeyC, KeyCode::KeyN, KeyCode::Numpad3, KeyCode::Numpad3]),
];

const WAIT_KEYS: [KeyCode; 3] = [KeyCode::Period, KeyCode::Numpad5, KeyCode::Space];
const PICKUP_KEYS: [KeyCode; 2] = [KeyCode::KeyG, KeyCode::Comma];

const MENU_KEYS: [KeyCode; 10] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
    KeyCode::Digit0,
];

/// Inventory selection letters, `a` to `z`.
pub const LETTER_KEYS: [KeyCode; 26] = [
    KeyCode::KeyA,
    KeyCode::KeyB,
    KeyCode::KeyC,
    KeyCode::KeyD,
    KeyCode::KeyE,
    KeyCode::KeyF,
    KeyCode::KeyG,
    KeyCode::KeyH,
    KeyCode::KeyI,
    KeyCode::KeyJ,
    KeyCode::KeyK,
    KeyCode::KeyL,
    KeyCode::KeyM,
    KeyCode::KeyN,
    KeyCode::KeyO,
    KeyCode::KeyP,
    KeyCode::KeyQ,
    KeyCode::KeyR,
    KeyCode::KeyS,
    KeyCode::KeyT,
    KeyCode::KeyU,
    KeyCode::KeyV,
    KeyCode::KeyW,
    KeyCode::KeyX,
    KeyCode::KeyY,
    KeyCode::KeyZ,
];

/// Direction just pressed, or held long enough to auto-repeat.
fn direction_input(keys: &ButtonInput<KeyCode>, time: &Time, held: &mut f32, repeat: &mut f32) -> Option<Direction> {
    for (dir, codes) in DIRECTION_KEYS {
        if keys.any_just_pressed(codes) {
            *held = 0.0;
            *repeat = 0.0;
            return Some(dir);
        }
    }
    let held_dir = DIRECTION_KEYS.iter().find(|(_, codes)| keys.any_pressed(*codes)).map(|(d, _)| *d);
    match held_dir {
        Some(dir) => {
            *held += time.delta_secs();
            if *held >= REPEAT_DELAY {
                *repeat += time.delta_secs();
                if *repeat >= REPEAT_INTERVAL {
                    *repeat = 0.0;
                    return Some(dir);
                }
            }
            None
        }
        None => {
            *held = 0.0;
            None
        }
    }
}

pub fn keyboard_input(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut game: ResMut<Game>,
    mut ui: ResMut<UiState>,
    mut held: Local<f32>,
    mut repeat: Local<f32>,
    mut seen_generation: Local<u64>,
) {
    // A new world or floor: drop any mode or menu that referred to the old one.
    if *seen_generation != game.generation {
        if *seen_generation != 0 {
            ui.mode = InputMode::Normal;
            ui.menu = None;
        }
        *seen_generation = game.generation;
    }
    if keys.just_pressed(KeyCode::F5) {
        execute(&mut game, &mut ui, MenuCommand::NewWorld);
        return;
    }
    // The victory banner is dismissed by any key.
    if game.sim.realm_cleared() && !ui.victory_dismissed && keys.get_just_pressed().next().is_some() {
        ui.victory_dismissed = true;
        return;
    }
    if keys.just_pressed(KeyCode::F2) {
        execute(&mut game, &mut ui, MenuCommand::Save);
        return;
    }
    if keys.just_pressed(KeyCode::F3) {
        execute(&mut game, &mut ui, MenuCommand::Load);
        return;
    }

    // Context menu: number keys pick a visible entry, arrows + Enter select, Escape closes.
    if let Some(menu) = ui.menu.as_mut() {
        // Held movement keys must not auto-repeat the moment the menu closes.
        *held = 0.0;
        *repeat = 0.0;
        if keys.just_pressed(KeyCode::Escape) {
            ui.menu = None;
            return;
        }
        if keys.any_just_pressed([KeyCode::ArrowDown, KeyCode::Numpad2]) {
            menu.move_selection(1);
        } else if keys.any_just_pressed([KeyCode::ArrowUp, KeyCode::Numpad8]) {
            menu.move_selection(-1);
        } else if keys.just_pressed(KeyCode::PageDown) {
            menu.scroll_by(crate::ui::MENU_MAX_ROWS as i32);
        } else if keys.just_pressed(KeyCode::PageUp) {
            menu.scroll_by(-(crate::ui::MENU_MAX_ROWS as i32));
        }
        let picked = if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) {
            menu.hovered.and_then(|i| menu.items.get(i).cloned())
        } else {
            let scroll = menu.scroll;
            MENU_KEYS
                .iter()
                .position(|k| keys.just_pressed(*k))
                .filter(|i| scroll + i < menu.visible().end)
                .and_then(|i| menu.items.get(scroll + i).cloned())
        };
        if let Some(item) = picked {
            ui.menu = None;
            execute(&mut game, &mut ui, item.command);
        }
        return;
    }

    // Inventory: letters open an item's action menu; Escape closes (`i` is an item letter).
    if let InputMode::Profile(_) = ui.mode {
        *held = 0.0;
        *repeat = 0.0;
        if keys.any_just_pressed([KeyCode::Escape, KeyCode::KeyF]) {
            ui.mode = InputMode::Normal;
        }
        return;
    }
    if ui.mode == InputMode::Inventory {
        *held = 0.0;
        *repeat = 0.0;
        if keys.just_pressed(KeyCode::Escape) {
            ui.mode = InputMode::Normal;
            return;
        }
        let pages = ui.inventory_pages.max(1);
        if keys.any_just_pressed([KeyCode::PageDown, KeyCode::BracketRight]) {
            ui.inventory_page = (ui.inventory_page + 1) % pages;
            return;
        }
        if keys.any_just_pressed([KeyCode::PageUp, KeyCode::BracketLeft]) {
            ui.inventory_page = (ui.inventory_page + pages - 1) % pages;
            return;
        }
        let picked = LETTER_KEYS.iter().position(|k| keys.just_pressed(*k)).and_then(|i| ui.inventory_letters.get(i).copied());
        if let Some(item) = picked {
            let items = build_item_menu(&mut game, item);
            ui.menu = Some(ContextMenu::new(None, None, items));
        }
        return;
    }

    let dir = direction_input(&keys, &time, &mut held, &mut repeat);
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);

    match ui.mode {
        InputMode::Look => {
            if keys.just_pressed(KeyCode::Escape) {
                ui.mode = InputMode::Normal;
            } else if let Some(dir) = dir {
                let next = ui.look_cursor.step(dir);
                if game.sim.tile_map().in_bounds(next) {
                    ui.look_cursor = next;
                    ui.info = game.sim.describe_tile(next);
                }
            } else if keys.just_pressed(KeyCode::KeyX) {
                ui.info = game.sim.describe_tile(ui.look_cursor);
            } else if keys.just_pressed(KeyCode::KeyT) {
                let goal = ui.look_cursor;
                ui.mode = InputMode::Normal;
                execute(&mut game, &mut ui, MenuCommand::Act(Action::TravelTo(goal)));
            } else if keys.just_pressed(KeyCode::Enter) {
                let tile = ui.look_cursor;
                let items = build_tile_menu(&mut game, tile);
                ui.menu = Some(ContextMenu::new(Some(tile), None, items));
            }
        }
        InputMode::Normal => {
            if shift && keys.just_pressed(KeyCode::Period) {
                execute(&mut game, &mut ui, MenuCommand::Act(Action::Descend));
            } else if shift && keys.just_pressed(KeyCode::Comma) {
                execute(&mut game, &mut ui, MenuCommand::Act(Action::Ascend));
            } else if let Some(dir) = dir {
                execute(&mut game, &mut ui, MenuCommand::Act(Action::Move(dir)));
            } else if keys.any_just_pressed(WAIT_KEYS) {
                execute(&mut game, &mut ui, MenuCommand::Act(Action::Wait));
            } else if keys.any_just_pressed(PICKUP_KEYS) {
                pick_up_here(&mut game, &mut ui);
            } else if keys.just_pressed(KeyCode::Escape) {
                execute(&mut game, &mut ui, MenuCommand::OpenSystem);
            } else if keys.just_pressed(KeyCode::KeyI) {
                execute(&mut game, &mut ui, MenuCommand::OpenInventory);
            } else if keys.just_pressed(KeyCode::KeyM) {
                execute(&mut game, &mut ui, MenuCommand::Act(Action::Meditate));
            } else if keys.just_pressed(KeyCode::KeyO) {
                execute(&mut game, &mut ui, MenuCommand::Act(Action::Explore));
            } else if keys.just_pressed(KeyCode::KeyP) {
                execute(&mut game, &mut ui, MenuCommand::OpenCollectSettings);
            } else if keys.just_pressed(KeyCode::KeyV) {
                execute(&mut game, &mut ui, MenuCommand::OpenCultivation);
            } else if keys.just_pressed(KeyCode::KeyF)
                && let Some(player) = game.sim.player()
            {
                execute(&mut game, &mut ui, MenuCommand::OpenProfile(player));
            } else if let Some(slot) = MENU_KEYS.iter().take(9).position(|k| keys.just_pressed(*k)) {
                execute(&mut game, &mut ui, MenuCommand::BeginTechnique(slot as u8));
            } else if keys.just_pressed(KeyCode::KeyX)
                && let Some(pos) = player_pos(&mut game)
            {
                ui.mode = InputMode::Look;
                ui.look_cursor = pos;
                ui.info = game.sim.describe_tile(pos);
            }
        }
        InputMode::Inventory | InputMode::Profile(_) => {}
        InputMode::Targeting(purpose) => {
            if keys.just_pressed(KeyCode::Escape) {
                ui.mode = InputMode::Normal;
                ui.info.clear();
            } else if let Some(dir) = dir {
                let next = ui.look_cursor.step(dir);
                if game.sim.tile_map().in_bounds(next) {
                    ui.look_cursor = next;
                }
            } else if keys.just_pressed(KeyCode::Tab) {
                ui.look_cursor = next_target(&mut game, ui.look_cursor).unwrap_or(ui.look_cursor);
            } else if keys.any_just_pressed([KeyCode::Enter, KeyCode::KeyT, KeyCode::KeyF]) {
                let target = ui.look_cursor;
                ui.mode = InputMode::Normal;
                execute(&mut game, &mut ui, MenuCommand::Act(aimed_action(purpose, target)));
            }
        }
    }
}

fn aimed_action(purpose: TargetPurpose, target: GridPos) -> Action {
    match purpose {
        TargetPurpose::Throw(item) => Action::Throw(item, target),
        TargetPurpose::Technique(slot) => Action::UseTechnique(slot, target),
    }
}

pub fn mouse_input(
    buttons: Res<ButtonInput<MouseButton>>,
    scroll: Res<AccumulatedMouseScroll>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform)>,
    mut game: ResMut<Game>,
    mut ui: ResMut<UiState>,
    mut last_cursor: Local<Option<Vec2>>,
) {
    let Some(cursor) = window.cursor_position() else { return };
    let moved = *last_cursor != Some(cursor);
    *last_cursor = Some(cursor);
    let (camera, camera_transform) = *camera;
    let window_size = Vec2::new(window.width(), window.height());
    let clicked = buttons.any_just_pressed([MouseButton::Left, MouseButton::Right]);

    // Hover / wheel / click on an open menu. Hover only follows the mouse when it moves, so
    // a still mouse doesn't fight the arrow keys.
    if let Some(menu) = ui.menu.as_mut() {
        if scroll.delta.y != 0.0 && menu_contains(menu, cursor) {
            menu.scroll_by(if scroll.delta.y > 0.0 { -1 } else { 1 });
        }
        let row = menu_row_at(menu, cursor);
        if moved {
            menu.hovered = row;
        }
        if clicked {
            let picked = row.and_then(|i| menu.items.get(i).cloned());
            ui.menu = None;
            if let Some(item) = picked {
                execute(&mut game, &mut ui, item.command);
            }
            return;
        }
    }

    // End screens are clickable: the victory banner dismisses, the death screen offers the
    // system menu (load / new world).
    if clicked && game.sim.realm_cleared() && !ui.victory_dismissed && game.outcome != AdvanceOutcome::PlayerDead {
        ui.victory_dismissed = true;
        return;
    }
    if clicked && game.outcome == AdvanceOutcome::PlayerDead {
        ui.menu = Some(ContextMenu::new(None, Some((cursor, window_size)), system_menu(&game)));
        return;
    }

    // Clicking an inventory row opens that item's menu.
    if matches!(ui.mode, InputMode::Profile(_)) && clicked {
        ui.mode = InputMode::Normal;
        return;
    }
    if ui.mode == InputMode::Inventory && clicked {
        if let Some(item) = inventory_row_at(&ui, window_size, cursor) {
            let items = build_item_menu(&mut game, item);
            ui.menu = Some(ContextMenu::new(None, Some((cursor, window_size)), items));
        }
        return;
    }

    // Targeting: the mouse aims (when it moves), left-click confirms, right-click cancels.
    if let InputMode::Targeting(purpose) = ui.mode {
        let Ok(world) = camera.viewport_to_world_2d(camera_transform, cursor) else { return };
        let tile = tile_at_world(world);
        if moved && game.sim.tile_map().in_bounds(tile) {
            ui.look_cursor = tile;
        }
        if buttons.just_pressed(MouseButton::Left) {
            ui.mode = InputMode::Normal;
            execute(&mut game, &mut ui, MenuCommand::Act(aimed_action(purpose, tile)));
        } else if buttons.just_pressed(MouseButton::Right) {
            ui.mode = InputMode::Normal;
            ui.info.clear();
        }
        return;
    }

    if buttons.just_pressed(MouseButton::Right) {
        let Ok(world) = camera.viewport_to_world_2d(camera_transform, cursor) else { return };
        let tile = tile_at_world(world);
        if !game.sim.tile_map().in_bounds(tile) {
            ui.menu = None;
            return;
        }
        let items = build_tile_menu(&mut game, tile);
        ui.menu = Some(ContextMenu::new(Some(tile), Some((cursor, window_size)), items));
    }
}

fn player_pos(game: &mut Game) -> Option<GridPos> {
    game.sim.player_pos()
}

/// `g` / `,`: pick up the only item here, or offer a menu when there are several.
fn pick_up_here(game: &mut Game, ui: &mut UiState) {
    let Some(pos) = player_pos(game) else { return };
    let items = game.sim.items_at(pos);
    match items.len() {
        0 => ui.info = vec!["There is nothing here to pick up.".to_string()],
        1 => execute(game, ui, MenuCommand::Act(Action::PickUp(items[0].entity))),
        _ => {
            let mut entries: Vec<MenuItem> = items
                .iter()
                .take(8)
                .map(|i| MenuItem::new(format!("Pick up the {}", i.display_name), MenuCommand::Act(Action::PickUp(i.entity))))
                .collect();
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::new(Some(pos), None, entries));
        }
    }
}

/// Context-sensitive actions for a tile.
pub fn build_tile_menu(game: &mut Game, tile: GridPos) -> Vec<MenuItem> {
    let views = game.sim.entity_views();
    let player = views.iter().find(|v| v.is_player && !v.dead);
    let mut items = Vec::new();

    if let Some(player) = player {
        let creature = views.iter().find(|v| v.pos == tile && v.is_creature && !v.dead && !v.is_player && v.visible);
        if let Some(c) = creature
            && player.pos.chebyshev(tile) == 1
        {
            if !c.hostile {
                items.push(MenuItem::new(format!("Talk to {}", c.name), MenuCommand::Act(Action::Talk(c.entity))));
                items.push(MenuItem::new(format!("Ask {} about the realm", c.name), MenuCommand::Act(Action::AskAbout(c.entity))));
                items.push(MenuItem::new(format!("Give {} something...", c.name), MenuCommand::BeginGive(c.entity)));
                items.push(MenuItem::new(format!("Invite {} to travel with you", c.name), MenuCommand::Act(Action::Recruit(c.entity))));
                items.push(MenuItem::new(format!("Insult {}", c.name), MenuCommand::Act(Action::Insult(c.entity))));
            }
            let label = if c.hostile { format!("Attack {}", c.name) } else { format!("Attack {} (they are peaceful)", c.name) };
            items.push(MenuItem::new(label, MenuCommand::Act(Action::Attack(c.entity))));
        }
        if let Some(c) = creature {
            items.push(MenuItem::new(format!("Profile of {}", c.name), MenuCommand::OpenProfile(c.entity)));
        }
        if tile == player.pos {
            for item in game.sim.items_at(tile).into_iter().take(5) {
                items.push(MenuItem::new(format!("Pick up the {}", item.display_name), MenuCommand::Act(Action::PickUp(item.entity))));
            }
            items.push(MenuItem::new("Wait a turn", MenuCommand::Act(Action::Wait)));
            items.push(MenuItem::new("Meditate", MenuCommand::Act(Action::Meditate)));
            items.push(MenuItem::new("Explore", MenuCommand::Act(Action::Explore)));
            match game.sim.tile_map().get(tile) {
                sim_core::Tile::StairsDown => items.insert(0, MenuItem::new("Descend the stairs", MenuCommand::Act(Action::Descend))),
                sim_core::Tile::StairsUp => items.insert(0, MenuItem::new("Climb the stairs", MenuCommand::Act(Action::Ascend))),
                _ => {}
            }
            items.push(MenuItem::new("Character profile... (f)", MenuCommand::OpenProfile(player.entity)));
            items.push(MenuItem::new("Inventory... (i)", MenuCommand::OpenInventory));
            items.push(MenuItem::new("Cultivation... (v)", MenuCommand::OpenCultivation));
            items.push(MenuItem::new("Auto-collect rules... (p)", MenuCommand::OpenCollectSettings));
            items.push(MenuItem::new("System... (Esc)", MenuCommand::OpenSystem));
        } else if creature.is_none() && game.sim.tile_map().is_walkable(tile) && game.sim.is_explored(tile) {
            let label = if player.pos.chebyshev(tile) == 1 { "Step here" } else { "Walk here" };
            items.push(MenuItem::new(label, MenuCommand::Act(Action::TravelTo(tile))));
        }
        // Techniques that can be aimed at this exact tile right now.
        let player_entity = player.entity;
        if let Some(view) = game.sim.cultivation(player_entity) {
            if tile == player.pos
                && let Some(chance) = view.breakthrough_chance
            {
                items.push(MenuItem::new(format!("Attempt breakthrough ({chance}%)"), MenuCommand::Act(Action::Breakthrough)));
            }
            for t in &view.techniques {
                if game.sim.technique_usable(player_entity, t.slot, tile).is_ok() {
                    let label = match creature {
                        Some(c) => format!("{} the {}", t.name, c.name),
                        None => t.name.clone(),
                    };
                    items.push(MenuItem::new(label, MenuCommand::Act(Action::UseTechnique(t.slot, tile))));
                }
            }
        }
    }
    items.push(MenuItem::new("Inspect", MenuCommand::Inspect(tile)));
    items.push(MenuItem::new("Cancel", MenuCommand::Close));
    items
}

/// Actions for an item in the player's inventory or equipment.
pub fn build_item_menu(game: &mut Game, item: Entity) -> Vec<MenuItem> {
    let mut items = Vec::new();
    if let Some(player) = game.sim.controlled_creature()
        && let Some(inv) = game.sim.inventory(player)
    {
        let equipped = inv.equipped.iter().any(|s| s.item.as_ref().is_some_and(|i| i.entity == item));
        let is_weapon = game.sim.item_view(item).is_some_and(|v| v.damage.is_some());
        if equipped {
            let label = if is_weapon { "Put away" } else { "Take off" };
            items.push(MenuItem::new(label, MenuCommand::Act(Action::Unequip(item))));
        } else if game.sim.can_equip(player, item) {
            let label = if is_weapon { "Wield" } else { "Wear" };
            items.push(MenuItem::new(label, MenuCommand::Act(Action::Equip(item))));
        }
        if let Some(verb) = game.sim.item_view(item).and_then(|v| v.use_verb) {
            items.push(MenuItem::new(capitalize(&verb), MenuCommand::Act(Action::Use(item))));
        }
        items.push(MenuItem::new("Throw", MenuCommand::BeginThrow(item)));
        items.push(MenuItem::new("Drop", MenuCommand::Act(Action::Drop(item))));
    }
    items.push(MenuItem::new("Inspect", MenuCommand::InspectItem(item)));
    items.push(MenuItem::new("Cancel", MenuCommand::Close));
    items
}

/// Auto-collect settings: one toggle per category plus the value-per-weight threshold.
pub fn collect_settings_menu(game: &Game) -> Vec<MenuItem> {
    let rules = game.sim.auto_collect_rules();
    let mut items: Vec<MenuItem> = sim_core::content::ItemCategory::ALL
        .iter()
        .map(|c| {
            let mark = if rules.categories.contains(c) { "[x]" } else { "[ ]" };
            MenuItem::new(format!("{mark} {}", c.label()), MenuCommand::ToggleCollect(*c))
        })
        .collect();
    items.push(MenuItem::new(
        format!("Min value per weight: {:.0} (cycle)", rules.min_value_per_weight),
        MenuCommand::CycleCollectRatio,
    ));
    items
}

/// Esc menu: save, load, new world. Under permadeath there is nothing to load after death.
pub fn system_menu(game: &Game) -> Vec<MenuItem> {
    let mode = if game.permadeath { "permadeath" } else { "checkpoint" };
    let dead = game.outcome == AdvanceOutcome::PlayerDead;
    let mut items = Vec::new();
    if !dead {
        items.push(MenuItem::new("Save game (F2)", MenuCommand::Save));
    }
    if !(dead && game.permadeath) {
        items.push(MenuItem::new("Load game (F3)", MenuCommand::Load));
    }
    items.push(MenuItem::new("New world (F5)", MenuCommand::NewWorld));
    if !dead {
        items.push(MenuItem::new("Auto-collect settings (p)", MenuCommand::OpenCollectSettings));
    }
    items.push(MenuItem::new(format!("Death mode: {mode}"), MenuCommand::Close));
    items.push(MenuItem::new("Cancel", MenuCommand::Close));
    items
}

/// The `v` cultivation menu: meditate, break through, and every known technique.
pub fn build_cultivation_menu(game: &mut Game) -> Vec<MenuItem> {
    let mut items = vec![MenuItem::new("Meditate", MenuCommand::Act(Action::Meditate))];
    if let Some(player) = game.sim.controlled_creature()
        && let Some(view) = game.sim.cultivation(player)
    {
        match (view.breakthrough_chance, &view.breakthrough_blocked) {
            (Some(chance), _) => items.push(MenuItem::new(
                format!("Attempt breakthrough to {} ({chance}%)", view.next_realm.clone().unwrap_or_default()),
                MenuCommand::Act(Action::Breakthrough),
            )),
            (None, Some(reason)) => items.push(MenuItem::new(format!("Breakthrough: {reason}"), MenuCommand::Close)),
            _ => {}
        }
        for t in view.techniques.iter() {
            let label = match &t.blocked {
                None => format!("{} ({} qi)", t.name, t.qi_cost),
                Some(reason) => format!("{} - {reason}", t.name),
            };
            let command = if t.blocked.is_none() { MenuCommand::BeginTechnique(t.slot) } else { MenuCommand::Close };
            items.push(MenuItem::new(label, command));
        }
    }
    items.push(MenuItem::new("Cancel", MenuCommand::Close));
    items
}

pub fn execute(game: &mut Game, ui: &mut UiState, command: MenuCommand) {
    match command {
        MenuCommand::Act(action) => {
            game.act(action);
            if !matches!(action, Action::Wait) {
                ui.info.clear();
            }
            // Acting from look mode's menu ends look mode.
            if ui.mode == InputMode::Look {
                ui.mode = InputMode::Normal;
            }
        }
        MenuCommand::Inspect(tile) => ui.info = game.sim.describe_tile(tile),
        MenuCommand::InspectItem(item) => ui.info = game.sim.describe_item(item),
        MenuCommand::BeginThrow(item) => {
            let Some(start) = player_pos(game) else { return };
            ui.mode = InputMode::Targeting(TargetPurpose::Throw(item));
            ui.look_cursor = next_target(game, start).unwrap_or(start);
            let name = game.sim.item_view(item).map_or("item".to_string(), |v| v.display_name);
            ui.info = vec![format!("Throw the {name} where?")];
        }
        MenuCommand::BeginTechnique(slot) => {
            let Some(player) = game.sim.controlled_creature() else { return };
            let Some(start) = player_pos(game) else { return };
            let Some(technique) = game.sim.cultivation(player).and_then(|c| c.techniques.into_iter().find(|t| t.slot == slot))
            else {
                ui.info = vec![format!("You know no technique in slot {}.", slot + 1)];
                return;
            };
            match technique.effect {
                TechniqueEffect::Heal => execute(game, ui, MenuCommand::Act(Action::UseTechnique(slot, start))),
                effect => {
                    ui.mode = InputMode::Targeting(TargetPurpose::Technique(slot));
                    ui.look_cursor = match effect {
                        TechniqueEffect::Leap => start,
                        _ => next_target(game, start).unwrap_or(start),
                    };
                    ui.info = vec![format!("{} (range {}, {} qi): choose a target.", technique.name, technique.range, technique.qi_cost)];
                }
            }
        }
        MenuCommand::Save => {
            ui.info = vec![game.save().unwrap_or_else(|e| format!("Save failed: {e}"))];
        }
        MenuCommand::Load => match game.load() {
            Ok(msg) => {
                *ui = UiState::default();
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![format!("Load failed: {e}")],
        },
        MenuCommand::NewWorld => {
            let seed = game.seed.wrapping_add(1);
            match game.restart(seed) {
                Ok(()) => *ui = UiState::default(),
                Err(e) => ui.info = vec![format!("Could not generate world: {e}")],
            }
        }
        MenuCommand::OpenCollectSettings => {
            ui.menu = Some(ContextMenu::new(None, None, collect_settings_menu(game)));
            ui.info = vec!["Auto-explore (o) picks up items that pass these rules.".to_string()];
        }
        MenuCommand::ToggleCollect(category) => {
            let mut rules = game.sim.auto_collect_rules().clone();
            if let Some(i) = rules.categories.iter().position(|c| *c == category) {
                rules.categories.remove(i);
            } else {
                rules.categories.push(category);
            }
            game.sim.set_auto_collect_rules(rules);
            ui.menu = Some(ContextMenu::new(None, None, collect_settings_menu(game)));
        }
        MenuCommand::CycleCollectRatio => {
            let mut rules = game.sim.auto_collect_rules().clone();
            const STEPS: [f32; 5] = [0.0, 1.0, 2.0, 5.0, 10.0];
            let next = STEPS.iter().position(|s| *s > rules.min_value_per_weight).unwrap_or(0);
            rules.min_value_per_weight = STEPS[next];
            game.sim.set_auto_collect_rules(rules);
            ui.menu = Some(ContextMenu::new(None, None, collect_settings_menu(game)));
        }
        MenuCommand::OpenInventory => {
            ui.mode = InputMode::Inventory;
            ui.inventory_page = 0;
        }
        MenuCommand::OpenCultivation => {
            let items = build_cultivation_menu(game);
            ui.menu = Some(ContextMenu::new(None, None, items));
        }
        MenuCommand::OpenSystem => ui.menu = Some(ContextMenu::new(None, None, system_menu(game))),
        MenuCommand::OpenProfile(who) => {
            ui.mode = InputMode::Profile(who);
            ui.menu = None;
        }
        MenuCommand::BeginGive(target) => {
            let mut entries: Vec<MenuItem> = Vec::new();
            if let Some(player) = game.sim.controlled_creature()
                && let Some(inv) = game.sim.inventory(player)
            {
                for item in &inv.carried {
                    entries.push(MenuItem::new(format!("Give the {}", item.display_name), MenuCommand::Act(Action::Give(item.entity, target))));
                }
            }
            if entries.is_empty() {
                ui.info = vec!["You carry nothing to give (equipped items must be taken off first).".to_string()];
                return;
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::new(None, None, entries));
        },
        MenuCommand::Close => {}
    }
}

/// The next visible hostile after `from` (ordered by distance from the player), for Tab cycling.
fn next_target(game: &mut Game, from: GridPos) -> Option<GridPos> {
    let views = game.sim.entity_views();
    let player = views.iter().find(|v| v.is_player)?.pos;
    let mut targets: Vec<GridPos> =
        views.iter().filter(|v| v.hostile && v.visible && !v.dead).map(|v| v.pos).collect();
    targets.sort_by_key(|p| (player.chebyshev(*p), p.y, p.x));
    let current = targets.iter().position(|p| *p == from);
    match current {
        Some(i) => targets.get((i + 1) % targets.len()).copied(),
        None => targets.first().copied(),
    }
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}
