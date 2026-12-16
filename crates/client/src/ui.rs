//! HUD, message log, inspect panel and the right-click context menu.
//! All UI colors come from the active biome palette's `ui_*` roles.

use crate::game::{Game, Palette};
use bevy::prelude::*;
use sim_core::{Action, AdvanceOutcome, GridPos};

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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuCommand {
    Act(Action),
    Inspect(GridPos),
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
    pub tile: GridPos,
    /// Top-left corner in logical window pixels.
    pub origin: Vec2,
    pub items: Vec<MenuItem>,
    pub hovered: Option<usize>,
}

impl ContextMenu {
    /// `anchor`: cursor position and window size; `None` places the menu at a fixed spot (keyboard use).
    pub fn new(tile: GridPos, anchor: Option<(Vec2, Vec2)>, items: Vec<MenuItem>) -> Self {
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

const HELP_NORMAL: &str = "Move: WASD+QEZC / arrows / hjklyubn / numpad   Wait: . or Space   Look: x   Actions: right-click   New world: F5";
const HELP_LOOK: &str = "LOOK  move cursor: direction keys   x: inspect   t: travel here   Enter: actions menu   Esc: back";
const HELP_MENU: &str = "MENU  1-9 or click: choose   Esc: close";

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
    let biome = game.sim.biome().name.clone();
    let player_dead = game.outcome == AdvanceOutcome::PlayerDead || player.is_some_and(|p| p.dead);
    let status = match player {
        Some(p) if player_dead => {
            format!("The {} has died on turn {}.  Press F5 for a new world.", p.name, time.ticks)
        }
        Some(p) => {
            let (hp, max) = p.health.unwrap_or((0, 0));
            format!("{}   HP {hp}/{max}   Turn {}   {biome}   seed {}", capitalize(&p.name), time.ticks, game.seed)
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
    mut shown_for: Local<Option<(GridPos, Vec2, usize)>>,
) {
    let Some(palette) = palette else { return };
    let key = ui.menu.as_ref().map(|m| (m.tile, m.origin, m.items.len()));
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
                                    Text::new(format!("{}. {}", i + 1, item.label)),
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
