//! HUD, message log, inspect panel and the right-click context menu.
//! All UI colors come from the active biome palette's `ui_*` roles.

use crate::game::{Game, Palette};
use bevy::prelude::*;
use sim_core::{Action, AdvanceOutcome, Entity, GridPos};

const MENU_MIN_WIDTH: f32 = 240.0;
const MENU_MAX_WIDTH: f32 = 520.0;
const MENU_ROW_HEIGHT: f32 = 24.0;
const MENU_PADDING: f32 = 4.0;
/// Rows shown at once; longer menus scroll (arrow keys, PgUp/PgDn, mouse wheel).
pub const MENU_MAX_ROWS: usize = 12;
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
    /// Character profile screen for a creature.
    Profile(Entity),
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
    /// Open the inventory panel (mouse parity for `i`).
    OpenInventory,
    /// Open the cultivation menu (mouse parity for `v`).
    OpenCultivation,
    /// Open the system menu (mouse parity for Esc).
    OpenSystem,
    /// Open a creature's profile screen.
    OpenProfile(Entity),
    /// Choose a carried item to give to this creature.
    BeginGive(Entity),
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
    /// Selected row (mouse hover or arrow keys).
    pub hovered: Option<usize>,
    /// Width in pixels, sized to the longest label.
    pub width: f32,
    /// First visible row.
    pub scroll: usize,
}

impl ContextMenu {
    /// `anchor`: cursor position and window size; `None` places the menu at a fixed spot (keyboard use).
    pub fn new(tile: Option<GridPos>, anchor: Option<(Vec2, Vec2)>, items: Vec<MenuItem>) -> Self {
        let longest = items.iter().map(|i| i.label.chars().count()).max().unwrap_or(0);
        let width = (longest as f32 * 7.6 + 48.0).clamp(MENU_MIN_WIDTH, MENU_MAX_WIDTH);
        let rows = items.len().min(MENU_MAX_ROWS) + usize::from(items.len() > MENU_MAX_ROWS);
        let height = rows as f32 * MENU_ROW_HEIGHT + MENU_PADDING * 2.0;
        let origin = match anchor {
            Some((cursor, window)) => {
                Vec2::new(cursor.x.min(window.x - width).max(0.0), cursor.y.min(window.y - height).max(0.0))
            }
            None => Vec2::new(24.0, 96.0),
        };
        Self { tile, origin, items, hovered: None, width, scroll: 0 }
    }

    /// Indices of the rows currently shown.
    pub fn visible(&self) -> std::ops::Range<usize> {
        self.scroll..(self.scroll + MENU_MAX_ROWS).min(self.items.len())
    }

    /// Move the selection by `delta` rows (wrapping) and keep it in view.
    pub fn move_selection(&mut self, delta: i32) {
        let n = self.items.len() as i32;
        if n == 0 {
            return;
        }
        let next = match self.hovered {
            Some(i) => (i as i32 + delta).rem_euclid(n),
            None if delta >= 0 => 0,
            None => n - 1,
        } as usize;
        self.hovered = Some(next);
        self.reveal(next);
    }

    /// Scroll by `delta` rows.
    pub fn scroll_by(&mut self, delta: i32) {
        let max = self.items.len().saturating_sub(MENU_MAX_ROWS) as i32;
        self.scroll = (self.scroll as i32 + delta).clamp(0, max) as usize;
    }

    fn reveal(&mut self, row: usize) {
        if row < self.scroll {
            self.scroll = row;
        } else if row >= self.scroll + MENU_MAX_ROWS {
            self.scroll = row + 1 - MENU_MAX_ROWS;
        }
    }
}

/// Which menu row (if any) is under a window-space point.
pub fn menu_row_at(menu: &ContextMenu, point: Vec2) -> Option<usize> {
    let local = point - menu.origin - Vec2::splat(MENU_PADDING);
    if local.x < 0.0 || local.x > menu.width - MENU_PADDING * 2.0 || local.y < 0.0 {
        return None;
    }
    let row = menu.scroll + (local.y / MENU_ROW_HEIGHT) as usize;
    menu.visible().contains(&row).then_some(row)
}

/// Whether a window-space point is inside the menu's box (rows or footer).
pub fn menu_contains(menu: &ContextMenu, point: Vec2) -> bool {
    let rows = menu.visible().len() + usize::from(menu.items.len() > MENU_MAX_ROWS);
    let size = Vec2::new(menu.width, rows as f32 * MENU_ROW_HEIGHT + MENU_PADDING * 2.0);
    let local = point - menu.origin;
    local.x >= 0.0 && local.y >= 0.0 && local.x <= size.x && local.y <= size.y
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
    /// Item selected by each letter `a`, `b`, ... on the current inventory page.
    pub inventory_letters: Vec<Entity>,
    /// Inventory page (26 letters per page) and the number of pages.
    pub inventory_page: usize,
    pub inventory_pages: usize,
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
#[derive(Component)]
pub struct ProfilePanel;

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

const HELP_NORMAL: &str = "Move: WASD+QEZC / arrows / hjklyubn / numpad   Wait: . or Space   Get: g   Inventory: i   Look: x   Meditate: m   Cultivation: v   Profile: f   Techniques: 1-9   Stairs: > <   Explore: o   Collect rules: p   Actions: right-click   Save: F2   Load: F3   Menu: Esc";
const HELP_LOOK: &str = "LOOK  move cursor: direction keys   x: inspect   t: travel here   Enter: actions menu   Esc: back";
const HELP_MENU: &str = "MENU  1-9, 0 or click: choose   Up/Down + Enter: select   PgUp/PgDn or wheel: scroll   Esc: close";
const HELP_INVENTORY: &str = "INVENTORY  a-z or click: item actions   PgUp/PgDn or [ ]: page   Esc: close";
const HELP_TARGET: &str = "AIM  direction keys or mouse   Tab: next target   Enter / t / left-click: confirm   Esc / right-click: cancel";
const HELP_PROFILE: &str = "PROFILE  Esc, f or click: close";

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
    mut drawn: Local<Option<u64>>,
) {
    let Some(palette) = palette else { return };
    // Only rebuild text when the simulation, the UI state or the palette changed.
    if *drawn == Some(game.revision) && !ui.is_changed() && !palette.is_changed() {
        return;
    }
    *drawn = Some(game.revision);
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
            let next = if game.permadeath { "Press F5 for a new world." } else { "Press F3 to load your last save, or F5 for a new world." };
            format!("The {} has died on turn {}.  {next}", p.name, time.ticks)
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
        } else if matches!(ui.mode, InputMode::Profile(_)) {
            HELP_PROFILE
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
    mut shown_for: Local<Option<(Vec2, usize, Vec<String>)>>,
) {
    let Some(palette) = palette else { return };
    let key = ui.menu.as_ref().map(|m| (m.origin, m.scroll, m.items.iter().map(|i| i.label.clone()).collect::<Vec<_>>()));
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
                        width: Val::Px(menu.width),
                        padding: UiRect::all(Val::Px(MENU_PADDING)),
                        flex_direction: FlexDirection::Column,
                        ..default()
                    },
                    BackgroundColor(palette.role(|r| r.ui_background)),
                    GlobalZIndex(10),
                ))
                .with_children(|parent| {
                    for i in menu.visible() {
                        let item = &menu.items[i];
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
                                    Text::new(format!("{}. {}", (i - menu.scroll + 1) % 10, item.label)),
                                    TextFont::from_font_size(14.0),
                                    TextColor(text_color),
                                ));
                            });
                    }
                    if menu.items.len() > MENU_MAX_ROWS {
                        let shown = menu.visible();
                        parent
                            .spawn(Node {
                                height: Val::Px(MENU_ROW_HEIGHT),
                                padding: UiRect::horizontal(Val::Px(6.0)),
                                align_items: AlignItems::Center,
                                ..default()
                            })
                            .with_children(|row| {
                                row.spawn((
                                    Text::new(format!(
                                        "{}-{} of {}  (scroll for more)",
                                        shown.start + 1,
                                        shown.end,
                                        menu.items.len()
                                    )),
                                    TextFont::from_font_size(12.0),
                                    TextColor(palette.role(|r| r.ui_text_dim)),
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
        let footer = if game.permadeath {
            "Permadeath: this life is over.     F5 or click: new world"
        } else {
            "F3: load your last save     F5: new world     click: menu"
        };
        ("YOU HAVE DIED", palette.role(|r| r.ui_danger), footer)
    } else {
        ("SECRET REALM CONQUERED", palette.role(|r| r.ui_highlight), "Press any key or click to keep exploring     F5: new world")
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
    mut shown: Local<Option<(u64, f32, usize)>>,
) {
    let Some(palette) = palette else { return };
    let open = ui.mode == InputMode::Inventory;
    let key = open.then_some((game.revision, window.width(), ui.inventory_page));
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

    // (text, item, is_header, name color slot). Letters a-z cover one page of 26 items.
    let total = inv.equipped.iter().filter(|s| s.item.is_some()).count() + inv.carried.len();
    let pages = total.div_ceil(26).max(1);
    let page = ui.inventory_page.min(pages - 1);
    ui.inventory_page = page;
    ui.inventory_pages = pages;
    let on_page = |index: usize| index / 26 == page;
    let mut rows: Vec<(String, Option<Entity>, bool, Option<u8>)> = Vec::new();
    let mut letters: Vec<Entity> = Vec::new();
    let mut index = 0usize;
    let mut next_letter = |item: Entity| -> Option<char> {
        let i = index;
        index += 1;
        on_page(i).then(|| {
            letters.push(item);
            (b'a' + (i % 26) as u8) as char
        })
    };
    let page_note = if pages > 1 { format!("   page {}/{} (PgUp/PgDn)", page + 1, pages) } else { String::new() };
    rows.push((format!("EQUIPMENT   armor {}{page_note}", inv.armor), None, true, None));
    for slot in &inv.equipped {
        match &slot.item {
            Some(item) => {
                if let Some(letter) = next_letter(item.entity) {
                    rows.push((
                        format!("{letter}) {}: {}{}", slot.part_name, item.display_name, stat_suffix(item)),
                        Some(item.entity),
                        false,
                        item.name_palette,
                    ));
                }
            }
            None if page == 0 => rows.push((format!("   {}: -", slot.part_name), None, false, None)),
            None => {}
        }
    }
    rows.push((String::new(), None, false, None));
    rows.push((format!("CARRIED   {:.1} / {:.1}", inv.weight, inv.capacity), None, true, None));
    if inv.carried.is_empty() {
        rows.push(("   (nothing)".to_string(), None, false, None));
    }
    for item in &inv.carried {
        if let Some(letter) = next_letter(item.entity) {
            rows.push((
                format!("{letter}) {}{}  ({:.1})", item.display_name, stat_suffix(item), item.weight),
                Some(item.entity),
                false,
                item.name_palette,
            ));
        }
    }
    ui.inventory_letters = letters;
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

/// Portrait scale on the profile screen (32px faces drawn at 6x).
const PORTRAIT_SCALE: f32 = 6.0;

fn opinion_word(opinion: i32) -> &'static str {
    match opinion {
        o if o >= 60 => "devoted",
        o if o >= 25 => "warm",
        o if o > 0 => "friendly",
        0 => "indifferent",
        o if o > -25 => "wary",
        o if o > -60 => "hostile",
        _ => "hateful",
    }
}

fn relation_line(who: &str, view: &sim_core::social::RelationView) -> String {
    let mut line = format!("{who}: {} ({:+})", opinion_word(view.opinion), view.opinion);
    if !view.bonds.is_empty() {
        let bonds: Vec<&str> = view.bonds.iter().map(|b| b.label()).collect();
        line.push_str(&format!(" [{}]", bonds.join(", ")));
    }
    let reasons: Vec<String> = view.reasons.iter().take(3).map(|(r, w)| format!("{r} {w:+}")).collect();
    if !reasons.is_empty() {
        line.push_str(&format!(" - {}", reasons.join("; ")));
    }
    line
}

/// Build/refresh the character profile screen while [`InputMode::Profile`] is active.
#[allow(clippy::too_many_arguments)]
pub fn update_profile_panel(
    mut commands: Commands,
    mut game: ResMut<Game>,
    ui: Res<UiState>,
    palette: Option<Res<Palette>>,
    mut images: ResMut<Assets<Image>>,
    panels: Query<Entity, With<ProfilePanel>>,
    mut shown: Local<Option<(Entity, u64)>>,
    mut portrait_handle: Local<Option<Handle<Image>>>,
) {
    let Some(palette) = palette else { return };
    let target = match ui.mode {
        InputMode::Profile(e) => Some(e),
        _ => None,
    };
    let key = target.map(|e| (e, game.revision));
    if key == *shown && !palette.is_changed() {
        return;
    }
    *shown = key;
    for panel in &panels {
        commands.entity(panel).despawn();
    }
    if let Some(old) = portrait_handle.take() {
        images.remove(&old);
    }
    let Some(target) = target else { return };
    let Some(profile) = game.sim.profile(target) else { return };

    // Portrait texture (nearest-neighbour so pixels stay crisp).
    let portrait = game.sim.portrait_image(target).and_then(|img| {
        let style = game.sim.content().portrait_style.as_ref()?;
        let data = img.to_rgba(&style.palette);
        let mut image = Image::new(
            bevy::render::render_resource::Extent3d { width: img.size, height: img.size, depth_or_array_layers: 1 },
            bevy::render::render_resource::TextureDimension::D2,
            data,
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            bevy::asset::RenderAssetUsages::default(),
        );
        image.sampler = bevy::image::ImageSampler::nearest();
        Some((images.add(image), img.size as f32))
    });
    *portrait_handle = portrait.as_ref().map(|(h, _)| h.clone());

    let text = palette.role(|r| r.ui_text);
    let dim = palette.role(|r| r.ui_text_dim);
    let highlight = palette.role(|r| r.ui_highlight);
    let danger = palette.role(|r| r.ui_danger);

    let mut title = capitalize(&profile.name);
    if profile.name != profile.species {
        title.push_str(&format!(", {}", profile.species));
    }
    let mut lines: Vec<(String, Color)> = Vec::new();
    if let Some(p) = profile.persona {
        lines.push((format!("A {}-year-old {}", p.age, p.sex.label()), text));
    }
    if !profile.traits.is_empty() {
        let names: Vec<&str> = profile.traits.iter().map(|(n, _)| n.as_str()).collect();
        lines.push((format!("Nature: {}", names.join(", ")), text));
    }
    if let Some((root, percent)) = &profile.spirit_root {
        lines.push((format!("Spirit root: {root} ({percent}% cultivation speed)"), text));
    }
    if profile.companion {
        lines.push(("Travels with you.".to_string(), highlight));
    }
    if let Some(stage) = &profile.stage {
        lines.push((format!("Cultivation: {stage}"), text));
    }
    if let Some((hp, max)) = profile.health {
        lines.push((format!("Health: {hp}/{max}   Armor: {}", profile.armor), text));
    }
    lines.push((format!("Weapon: {}", profile.weapon.clone().unwrap_or_else(|| "bare hands".to_string())), text));
    lines.push((format!("Allegiance: {}", profile.faction.replace('_', " ")), dim));
    if !profile.badges.is_empty() {
        let badges: Vec<String> = profile.badges.iter().map(|b| format!("[{b}]")).collect();
        lines.push((format!("Marks of deviation: {}", badges.join(" ")), danger));
    }
    if !profile.internal_parts.is_empty() {
        use sim_core::components::PartCondition;
        let total = profile.internal_parts.len();
        let open = profile.internal_parts.iter().filter(|(_, c)| *c == PartCondition::Healthy).count();
        let hurt: Vec<String> = profile
            .internal_parts
            .iter()
            .filter(|(_, c)| *c != PartCondition::Healthy)
            .map(|(name, c)| format!("{name} {}", c.label()))
            .collect();
        let mut line = format!("Meridians & dantian: {open}/{total} open");
        if !hurt.is_empty() {
            line.push_str(&format!(" - {}", hurt.join(", ")));
        }
        lines.push((line, if hurt.is_empty() { text } else { danger }));
    }
    if !profile.description.is_empty() {
        lines.push((profile.description.clone(), dim));
    }
    lines.push((String::new(), text));
    if let Some(view) = &profile.toward_player {
        lines.push((relation_line("Feels toward you", view), highlight));
    } else if !profile.is_player {
        lines.push(("Has no history with you.".to_string(), dim));
    }
    if let Some(needed) = profile.recruit_threshold {
        let now = profile.toward_player.as_ref().map_or(0, |v| v.opinion);
        let line = if now >= needed {
            "Would travel with you if asked.".to_string()
        } else {
            format!("Would travel with you at opinion {needed:+} (now {now:+}).")
        };
        lines.push((line, dim));
    }
    if let Some(view) = &profile.from_player {
        lines.push((relation_line("You feel", view), highlight));
    }
    if !profile.relations.is_empty() {
        lines.push((if profile.is_player { "Your history:" } else { "Their history:" }.to_string(), highlight));
        for (name, view) in &profile.relations {
            lines.push((format!("  {}", relation_line(name, view)), text));
        }
    }

    let portrait_px = 32.0 * PORTRAIT_SCALE;
    commands
        .spawn((
            ProfilePanel,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(12.0),
                right: Val::Percent(12.0),
                top: Val::Px(120.0),
                padding: UiRect::all(Val::Px(16.0)),
                column_gap: Val::Px(18.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::FlexStart,
                ..default()
            },
            BackgroundColor(palette.role(|r| r.ui_background)),
            GlobalZIndex(15),
        ))
        .with_children(|panel| {
            // Portrait frame (or a plain frame with the badge-style fallback text).
            panel
                .spawn((
                    Node {
                        width: Val::Px(portrait_px + 8.0),
                        height: Val::Px(portrait_px + 8.0),
                        padding: UiRect::all(Val::Px(4.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        flex_shrink: 0.0,
                        ..default()
                    },
                    BackgroundColor(palette.role(|r| r.ui_panel)),
                ))
                .with_children(|frame| match &portrait {
                    Some((handle, size)) => {
                        let px = size * PORTRAIT_SCALE;
                        frame.spawn((ImageNode::new(handle.clone()), Node { width: Val::Px(px), height: Val::Px(px), ..default() }));
                    }
                    None => {
                        frame.spawn((Text::new("(no likeness)"), TextFont::from_font_size(14.0), TextColor(dim)));
                    }
                });
            panel
                .spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(4.0), flex_grow: 1.0, ..default() })
                .with_children(|col| {
                    col.spawn((Text::new(title), TextFont::from_font_size(22.0), TextColor(highlight)));
                    for (line, color) in lines {
                        col.spawn((Text::new(line), TextFont::from_font_size(14.0), TextColor(color)));
                    }
                });
        });
}
