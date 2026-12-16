//! HUD, message log, inspect panel and the right-click context menu.
//! All UI colors come from the active biome palette's `ui_*` roles.

use crate::game::{Game, Palette};
use bevy::prelude::*;
use sim_core::{Action, AdvanceOutcome, Entity, GridPos};

const MENU_WIDTH: f32 = 240.0;
const MENU_ROW_HEIGHT: f32 = 24.0;
const MENU_PADDING: f32 = 4.0;
const LOG_LINES: usize = 8;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum InputMode {
    #[default]
    Normal,
    /// Keyboard tile cursor: inspect, travel, or open the context menu for any cell.
    Look,
    /// Inventory / equipment panel open; letters or clicks open item menus.
    Inventory,
    /// Choosing a cell for a throw or a technique.
    Targeting(TargetPurpose),
}

/// What a targeting cursor is aiming.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetPurpose {
    Throw(Entity),
    Technique(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuCommand {
    Act(Action),
    Inspect(GridPos),
    InspectItem(Entity),
    BeginThrow(Entity),
    /// Use technique slot: immediately for self-targeted ones, otherwise start aiming.
    BeginTechnique(u8),
    Save,
    Load,
    NewWorld,
    /// Toggle an item category in the auto-collect rules (menu stays open).
    ToggleCollect(sim_core::content::ItemCategory),
    /// Cycle the auto-collect minimum value per weight (menu stays open).
    CycleCollectRatio,
    OpenCollectSettings,
    Close,
}

#[derive(Debug, Clone)]
pub struct MenuItem {
    pub label: String,
    pub command: MenuCommand,
}

impl MenuItem {
    pub fn new(label: impl Into<String>, command: MenuCommand) -> Self {
        Self { label: label.into(), command }
    }
}

#[derive(Debug, Clone)]
pub struct ContextMenu {
    /// Tile the menu is about (highlighted on the map), if any.
    pub tile: Option<GridPos>,
    /// Top-left corner in logical window pixels.
    pub origin: Vec2,
    pub items: Vec<MenuItem>,
    pub hovered: Option<usize>,
}

impl ContextMenu {
    /// `anchor`: cursor position and window size; `None` places the menu at a fixed spot (keyboard use).
    pub fn new(tile: Option<GridPos>, anchor: Option<(Vec2, Vec2)>, items: Vec<MenuItem>) -> Self {
        let height = items.len() as f32 * MENU_ROW_HEIGHT + MENU_PADDING * 2.0;
        let origin = match anchor {
            Some((cursor, window)) => Vec2::new(
                cursor.x.min(window.x - MENU_WIDTH).max(0.0),
                cursor.y.min(window.y - height).max(0.0),
            ),
            None => Vec2::new(24.0, 96.0),
        };
        Self { tile, origin, items, hovered: None }
    }
}

/// Which menu row (if any) is under a window-space point.
pub fn menu_row_at(menu: &ContextMenu, point: Vec2) -> Option<usize> {
    let local = point - menu.origin - Vec2::splat(MENU_PADDING);
    if local.x < 0.0 || local.x > MENU_WIDTH - MENU_PADDING * 2.0 || local.y < 0.0 {
        return None;
    }
    let row = (local.y / MENU_ROW_HEIGHT) as usize;
    (row < menu.items.len()).then_some(row)
}

#[derive(Resource, Debug, Default)]
pub struct UiState {
    pub mode: InputMode,
    pub look_cursor: GridPos,
    /// Lines from the last inspect.
    pub info: Vec<String>,
    pub menu: Option<ContextMenu>,
    /// Item shown on each inventory panel row (`None` for headers/blank rows), for mouse hit-testing.
    pub inventory_rows: Vec<Option<Entity>>,
    /// Item selected by each letter `a`, `b`, ... in the inventory panel.
    pub inventory_letters: Vec<Entity>,
    /// The "realm conquered" banner has been dismissed.
    pub victory_dismissed: bool,
}

const INV_WIDTH: f32 = 400.0;
const INV_TOP: f32 = 96.0;
const INV_ROW_HEIGHT: f32 = 20.0;
const INV_PADDING: f32 = 8.0;

fn inventory_origin(window: Vec2) -> Vec2 {
    Vec2::new((window.x - INV_WIDTH - 8.0).max(0.0), INV_TOP)
}

/// Which inventory item (if any) is under a window-space point.
pub fn inventory_row_at(ui: &UiState, window: Vec2, point: Vec2) -> Option<Entity> {
    let local = point - inventory_origin(window) - Vec2::splat(INV_PADDING);
    if local.x < 0.0 || local.x > INV_WIDTH - INV_PADDING * 2.0 || local.y < 0.0 {
        return None;
    }
    ui.inventory_rows.get((local.y / INV_ROW_HEIGHT) as usize).copied().flatten()
}

#[derive(Component)]
pub struct HudText;
#[derive(Component)]
pub struct HelpText;
#[derive(Component)]
pub struct LogText;
#[derive(Component)]
pub struct InfoText;
#[derive(Component)]
pub struct UiPanel;
#[derive(Component)]
pub struct MenuRoot;
#[derive(Component)]
pub struct MenuRow(pub usize);
#[derive(Component)]
pub struct InventoryPanel;
#[derive(Component)]
pub struct EndScreen;

pub fn setup_ui(mut commands: Commands) {
    let panel = |top: Option<f32>, bottom: Option<f32>| Node {
        position_type: PositionType::Absolute,
        left: Val::Px(8.0),
        right: Val::Px(8.0),
        top: top.map_or(Val::Auto, Val::Px),
        bottom: bottom.map_or(Val::Auto, Val::Px),
        padding: UiRect::all(Val::Px(6.0)),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(2.0),
        ..default()
    };

    commands.spawn((UiPanel, panel(Some(8.0), None), BackgroundColor(Color::NONE))).with_children(|p| {
        p.spawn((HudText, Text::new(""), TextFont::from_font_size(16.0), TextColor(Color::WHITE)));
        p.spawn((HelpText, Text::new(""), TextFont::from_font_size(13.0), TextColor(Color::WHITE)));
        p.spawn((InfoText, Text::new(""), TextFont::from_font_size(14.0), TextColor(Color::WHITE)));
    });
    commands.spawn((UiPanel, panel(None, Some(8.0)), BackgroundColor(Color::NONE))).with_children(|p| {
        p.spawn((LogText, Text::new(""), TextFont::from_font_size(14.0), TextColor(Color::WHITE)));
    });
}

const HELP_NORMAL: &str = "Move: WASD+QEZC / arrows / hjklyubn / numpad   Wait: . or Space   Get: g   Inventory: i   Look: x   Meditate: m   Cultivation: v   Techniques: 1-9   Stairs: > <   Explore: o   Collect rules: p   Actions: right-click   Save: F2   Load: F3   Menu: Esc";
const HELP_LOOK: &str = "LOOK  move cursor: direction keys   x: inspect   t: travel here   Enter: actions menu   Esc: back";
const HELP_MENU: &str = "MENU  1-9, 0 or click: choose   Esc: close";
const HELP_INVENTORY: &str = "INVENTORY  a-z or click: item actions   Esc / i: close";
const HELP_TARGET: &str = "AIM  direction keys or mouse   Tab: next target   Enter / t / left-click: confirm   Esc / right-click: cancel";

/// Refresh HUD/log/info text and palette colors.
#[allow(clippy::type_complexity)]
pub fn update_hud(
    mut game: ResMut<Game>,
    ui: Res<UiState>,
    palette: Option<Res<Palette>>,
    mut texts: ParamSet<(
        Single<(&mut Text, &mut TextColor), With<HudText>>,
        Single<(&mut Text, &mut TextColor), With<HelpText>>,
        Single<(&mut Text, &mut TextColor), With<LogText>>,
        Single<(&mut Text, &mut TextColor), With<InfoText>>,
    )>,
    mut panels: Query<&mut BackgroundColor, With<UiPanel>>,
) {
    let Some(palette) = palette else { return };
    let text_color = palette.role(|r| r.ui_text);
    let dim = palette.role(|r| r.ui_text_dim);
    let danger = palette.role(|r| r.ui_danger);
    for mut bg in &mut panels {
        bg.0 = palette.role(|r| r.ui_panel).with_alpha(0.85);
    }

    let views = game.sim.entity_views();
    let player = views.iter().find(|v| v.is_player);
    let time = game.sim.time();
    let biome = format!(
        "{} ({}), floor {}/{}",
        game.sim.zone_name(),
        game.sim.biome().name,
        game.sim.current_floor() + 1,
        game.sim.floor_count()
    );
    let player_dead = game.outcome == AdvanceOutcome::PlayerDead || player.is_some_and(|p| p.dead);
    let status = match player {
        Some(p) if player_dead => {
            format!("The {} has died on turn {}.  Press F3 to load your last save, or F5 for a new world.", p.name, time.ticks)
        }
        Some(p) => {
            let (hp, max) = p.health.unwrap_or((0, 0));
            let gear = game
                .sim
                .inventory(p.entity)
                .map(|inv| {
                    let weapon = inv.weapon.map_or("bare hands".to_string(), |(name, d)| format!("{name} {}-{}", d.min, d.max));
                    format!("   {weapon}   Armor {}   Load {:.1}/{:.1}", inv.armor, inv.weight, inv.capacity)
                })
                .unwrap_or_default();
            format!(
                "{}   HP {hp}/{max}{gear}   Turn {}   {biome}   seed {}",
                capitalize(&p.name),
                time.ticks,
                game.seed
            ) + &cultivation_line(&mut game, p.entity)
        }
        None => format!("No one to control.   Turn {}   {biome}", time.ticks),
    };
    {
        let mut hud = texts.p0();
        hud.0.0 = status;
        hud.1.0 = if player_dead { danger } else { text_color };
    }
    {
        let mut help = texts.p1();
        help.0.0 = if ui.menu.is_some() {
            HELP_MENU
        } else if ui.mode == InputMode::Look {
            HELP_LOOK
        } else if ui.mode == InputMode::Inventory {
            HELP_INVENTORY
        } else if matches!(ui.mode, InputMode::Targeting(_)) {
            HELP_TARGET
        } else {
            HELP_NORMAL
        }
        .to_string();
        help.1.0 = dim;
    }
    {
        let log = game.sim.log();
        let lines: Vec<&str> = log.entries().rev().take(LOG_LINES).map(|e| e.text.as_str()).collect();
        let mut log_text = texts.p2();
        log_text.0.0 = lines.into_iter().rev().collect::<Vec<_>>().join("\n");
        log_text.1.0 = text_color;
    }
    {
        let mut info = texts.p3();
        info.0.0 = ui.info.join("\n");
        info.1.0 = palette.role(|r| r.ui_highlight);
    }
}

/// Spawn/despawn/refresh the context menu UI from [`UiState::menu`].
pub fn update_menu(
    mut commands: Commands,
    ui: Res<UiState>,
    palette: Option<Res<Palette>>,
    roots: Query<Entity, With<MenuRoot>>,
    mut rows: Query<(&MenuRow, &mut BackgroundColor)>,
    mut shown_for: Local<Option<(Vec2, Vec<String>)>>,
) {
    let Some(palette) = palette else { return };
    let key = ui.menu.as_ref().map(|m| (m.origin, m.items.iter().map(|i| i.label.clone()).collect::<Vec<_>>()));
    if key != *shown_for {
        *shown_for = key;
        for root in &roots {
            commands.entity(root).despawn();
        }
        if let Some(menu) = &ui.menu {
            let text_color = palette.role(|r| r.ui_text);
            commands
                .spawn((
                    MenuRoot,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(menu.origin.x),
                        top: Val::Px(menu.origin.y),
                        width: Val::Px(MENU_WIDTH),
                        padding: UiRect::all(Val::Px(MENU_PADDING)),
                        flex_direction: FlexDirection::Column,
                        ..default()
                    },
                    BackgroundColor(palette.role(|r| r.ui_background)),
                    GlobalZIndex(10),
                ))
                .with_children(|parent| {
                    for (i, item) in menu.items.iter().enumerate() {
                        parent
                            .spawn((
                                MenuRow(i),
                                Node {
                                    height: Val::Px(MENU_ROW_HEIGHT),
                                    padding: UiRect::horizontal(Val::Px(6.0)),
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                BackgroundColor(Color::NONE),
                            ))
                            .with_children(|row| {
                                row.spawn((
                                    Text::new(format!("{}. {}", (i + 1) % 10, item.label)),
                                    TextFont::from_font_size(14.0),
                                    TextColor(text_color),
                                ));
                            });
                    }
                });
        }
        return;
    }
    if let Some(menu) = &ui.menu {
        for (row, mut bg) in &mut rows {
            bg.0 = if menu.hovered == Some(row.0) { palette.role(|r| r.ui_panel) } else { Color::NONE };
        }
    }
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Centered death / victory screen with a run summary.
pub fn update_end_screen(
    mut commands: Commands,
    mut game: ResMut<Game>,
    ui: Res<UiState>,
    palette: Option<Res<Palette>>,
    screens: Query<Entity, With<EndScreen>>,
    mut shown: Local<Option<(bool, u64)>>,
) {
    let Some(palette) = palette else { return };
    let dead = game.outcome == AdvanceOutcome::PlayerDead;
    let victory = game.sim.realm_cleared() && !ui.victory_dismissed && !dead;
    let key = (dead || victory).then_some((dead, game.revision));
    if key == *shown {
        return;
    }
    *shown = key;
    for e in &screens {
        commands.entity(e).despawn();
    }
    if !(dead || victory) {
        return;
    }

    let views = game.sim.entity_views();
    let player = views.iter().find(|v| v.is_player).cloned();
    let stats = game.sim.run_stats();
    let stage = player.as_ref().and_then(|p| game.sim.cultivation(p.entity)).map(|c| c.stage_label).unwrap_or_default();
    let name = player.as_ref().map(|p| p.name.clone()).unwrap_or_default();
    let (title, title_color, footer) = if dead {
        ("YOU HAVE DIED", palette.role(|r| r.ui_danger), "F3: load your last save     F5: new world")
    } else {
        ("SECRET REALM CONQUERED", palette.role(|r| r.ui_highlight), "Press any key to keep exploring     F5: new world")
    };
    let lines = [
        format!("{name}, {stage}"),
        format!("{} - {}", game.sim.zone_name(), game.sim.biome().name),
        format!("Deepest floor: {} of {}", stats.deepest_floor + 1, game.sim.floor_count()),
        format!("Turns survived: {}     Foes slain: {}", game.sim.time().ticks, stats.kills),
    ];
    let text = palette.role(|r| r.ui_text);
    let dim = palette.role(|r| r.ui_text_dim);
    commands
        .spawn((
            EndScreen,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(25.0),
                right: Val::Percent(25.0),
                top: Val::Percent(30.0),
                padding: UiRect::all(Val::Px(18.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(8.0),
                ..default()
            },
            BackgroundColor(palette.role(|r| r.ui_background)),
            GlobalZIndex(20),
        ))
        .with_children(|p| {
            p.spawn((Text::new(title), TextFont::from_font_size(28.0), TextColor(title_color)));
            for line in lines {
                p.spawn((Text::new(line), TextFont::from_font_size(16.0), TextColor(text)));
            }
            p.spawn((Text::new(footer), TextFont::from_font_size(14.0), TextColor(dim)));
        });
}

/// Second HUD line: realm, qi, progress, techniques and deviation badges (the guaranteed
/// text fallback for mutations without sprite overlays).
fn cultivation_line(game: &mut Game, player: Entity) -> String {
    let Some(c) = game.sim.cultivation(player) else { return String::new() };
    let mut line = format!("\n{}   Qi {}/{}   Progress {}/{}", c.stage_label, c.qi, c.max_qi, c.progress, c.progress_required);
    if let Some(method) = &c.method {
        line.push_str(&format!("   {method} ({})", c.element.clone().unwrap_or_default()));
    }
    if let Some(chance) = c.breakthrough_chance {
        line.push_str(&format!("   READY: breakthrough {chance}%"));
    }
    if c.meditating {
        line.push_str("   (meditating)");
    }
    if !c.techniques.is_empty() {
        let list: Vec<String> = c.techniques.iter().map(|t| format!("{} {} ({})", t.slot + 1, t.name, t.qi_cost)).collect();
        line.push_str(&format!("\n{}", list.join("   ")));
    }
    if !c.mutations.is_empty() {
        let badges: Vec<String> = c.mutations.iter().map(|m| format!("[{}]", m.badge)).collect();
        line.push_str(&format!("   {}", badges.join(" ")));
    }
    line
}

/// Build/refresh the inventory panel while [`InputMode::Inventory`] is active.
pub fn update_inventory_panel(
    mut commands: Commands,
    mut game: ResMut<Game>,
    mut ui: ResMut<UiState>,
    palette: Option<Res<Palette>>,
    window: Single<&Window>,
    panels: Query<Entity, With<InventoryPanel>>,
    mut shown: Local<Option<(u64, f32)>>,
) {
    let Some(palette) = palette else { return };
    let open = ui.mode == InputMode::Inventory;
    let key = open.then_some((game.revision, window.width()));
    if key == *shown {
        return;
    }
    *shown = key;
    for panel in &panels {
        commands.entity(panel).despawn();
    }
    ui.inventory_rows.clear();
    ui.inventory_letters.clear();
    if !open {
        return;
    }
    let Some(player) = game.sim.controlled_creature() else { return };
    let Some(inv) = game.sim.inventory(player) else { return };

    // (text, item, is_header, name color slot)
    let mut rows: Vec<(String, Option<Entity>, bool, Option<u8>)> = Vec::new();
    let mut letters: Vec<Entity> = Vec::new();
    let mut next_letter = |item: Entity| {
        let letter = (b'a' + letters.len().min(25) as u8) as char;
        letters.push(item);
        letter
    };
    rows.push((format!("EQUIPMENT   armor {}", inv.armor), None, true, None));
    for slot in &inv.equipped {
        match &slot.item {
            Some(item) => {
                let letter = next_letter(item.entity);
                rows.push((
                    format!("{letter}) {}: {}{}", slot.part_name, item.display_name, stat_suffix(item)),
                    Some(item.entity),
                    false,
                    item.name_palette,
                ));
            }
            None => rows.push((format!("   {}: -", slot.part_name), None, false, None)),
        }
    }
    rows.push((String::new(), None, false, None));
    rows.push((format!("CARRIED   {:.1} / {:.1}", inv.weight, inv.capacity), None, true, None));
    if inv.carried.is_empty() {
        rows.push(("   (nothing)".to_string(), None, false, None));
    }
    for item in &inv.carried {
        let letter = next_letter(item.entity);
        rows.push((
            format!("{letter}) {}{}  ({:.1})", item.display_name, stat_suffix(item), item.weight),
            Some(item.entity),
            false,
            item.name_palette,
        ));
    }
    ui.inventory_letters = letters.into_iter().take(26).collect();
    ui.inventory_rows = rows.iter().map(|(_, item, _, _)| *item).collect();

    let origin = inventory_origin(Vec2::new(window.width(), window.height()));
    let text = palette.role(|r| r.ui_text);
    let header = palette.role(|r| r.ui_highlight);
    let dim = palette.role(|r| r.ui_text_dim);
    commands
        .spawn((
            InventoryPanel,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(origin.x),
                top: Val::Px(origin.y),
                width: Val::Px(INV_WIDTH),
                padding: UiRect::all(Val::Px(INV_PADDING)),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            BackgroundColor(palette.role(|r| r.ui_background)),
            GlobalZIndex(5),
        ))
        .with_children(|parent| {
            for (label, item, is_header, name_slot) in rows {
                let color = if is_header {
                    header
                } else if item.is_some() {
                    name_slot.map_or(text, |slot| palette.get(slot))
                } else {
                    dim
                };
                parent
                    .spawn(Node { height: Val::Px(INV_ROW_HEIGHT), align_items: AlignItems::Center, ..default() })
                    .with_children(|row| {
                        row.spawn((Text::new(label), TextFont::from_font_size(14.0), TextColor(color)));
                    });
            }
        });
}

fn stat_suffix(item: &sim_core::ItemView) -> String {
    let mut parts = Vec::new();
    if let Some((grade, _)) = &item.grade
        && grade != "Mortal"
    {
        parts.push(grade.clone());
    }
    if let Some(d) = item.damage {
        parts.push(format!("{}-{}", d.min, d.max));
    }
    if item.armor != 0 {
        parts.push(format!("+{} armor", item.armor));
    }
    if let Some((cur, max)) = item.durability {
        parts.push(if item.broken { "BROKEN".to_string() } else { format!("{cur}/{max}") });
    }
    if parts.is_empty() { String::new() } else { format!("  [{}]", parts.join(", ")) }
}
