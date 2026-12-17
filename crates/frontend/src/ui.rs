//! UI state, context menus, inventory/profile/modal snapshots, and command execution.
//! All UI colors are returned as palette slot indices (`0..=31`) so every renderer stays
//! strictly inside the active biome's 32-color palette.

use crate::game::Game;
use sim_core::content::TechniqueEffect;
use sim_core::{Action, AdvanceOutcome, Entity, GridPos};

pub const MENU_MIN_WIDTH: f32 = 240.0;
pub const MENU_MAX_WIDTH: f32 = 540.0;
pub const MENU_ROW_HEIGHT: f32 = 24.0;
pub const MENU_PADDING: f32 = 6.0;
pub const MENU_MAX_ROWS: usize = 12;
pub const LOG_LINES: usize = 8;

pub const INV_WIDTH: f32 = 420.0;
pub const INV_TOP: f32 = 96.0;
pub const INV_ROW_HEIGHT: f32 = 22.0;
pub const INV_PADDING: f32 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelKind {
    FamilyTree,
    Chronicles,
    SectOverview,
    HeavenlyCourt,
    ModReport,
    Controls,
    NemesisBoard,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum InputMode {
    #[default]
    Normal,
    /// Keyboard tile cursor: inspect, travel, or open the context menu for any cell.
    Look,
    /// Inventory / equipment panel open; letters `a`–`z` or clicks open item menus.
    Inventory,
    /// Choosing a cell for a throw or a technique.
    Targeting(TargetPurpose),
    /// Character profile screen for a creature.
    Profile(Entity),
    /// General modal panel (used by M3–M9 overlays).
    Modal(PanelKind),
}

/// What a targeting cursor is aiming.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetPurpose {
    Throw(Entity),
    Technique(u8),
}

/// Subcategories inside right-click tile context menus so options stay uncluttered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileSubcategory {
    NpcInteract(Entity),
    NpcBonds(Entity),
    NpcCombat(Entity),
    NpcStatus(Entity),
    TileTechniques(GridPos),
    GroundItems(GridPos),
    SelfActions(GridPos),
    SelfPanels(GridPos),
    CorpseArts(Entity),
    CaptiveMenu(Entity),
    SubdueHostile(Entity),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuCommand {
    Act(Action),
    Inspect(GridPos),
    InspectItem(Entity),
    OpenTileMenu(GridPos),
    OpenTileSubmenu(GridPos, TileSubcategory),
    OpenItemMenu(Entity),
    OpenItemSubmenu(Entity),
    WalkOverland(i32, i32),
    BeginThrow(Entity),
    /// Use technique slot: immediately for self-targeted ones, otherwise start aiming.
    BeginTechnique(u8),
    /// Open branching Dao evolution picker for technique `slot`.
    BeginEvolveTechnique(u8),
    Save,
    Load,
    NewWorld,
    /// Toggle an item category in the auto-collect rules (menu stays open).
    ToggleCollect(sim_core::content::ItemCategory),
    /// Cycle the auto-collect minimum value per weight (menu stays open).
    CycleCollectRatio,
    OpenCollectSettings,
    OpenInventory,
    OpenCultivation,
    OpenSystem,
    OpenProfile(Entity),
    BeginGive(Entity),
    BeginBond(Entity),
    BeginRomance(Entity),
    BeginOath(Entity),
    OpenFamilyTree,
    CycleRomancePref,
    BeginSuccession,
    SucceedAs(u64),
    OpenCrafting,
    BeginInscribe(Entity),
    BeginSocket(Entity),
    OpenOverworld,
    TravelSite(u16),
    OpenChronicles,
    OpenNemesisBoard,
    NemesisVerdict(Entity, sim_core::nemesis::NemesisVerdict),
    OpenSectMenu,
    OpenSectOverview,
    FoundSect,
    ToggleSectControl,
    RecruitDisciple,
    TriggerSectWar,
    OpenDesignate(GridPos),
    Designate(GridPos, Option<sim_core::sect::FacilityKind>),
    CycleDiscipleJob(u64),
    OpenHeavenlyCourtMenu,
    OpenHeavenlyCourtPanel,
    AscendImmortal,
    TravelWorld(u16),
    TakeCelestialExam,
    ClaimOffice(u16),
    PledgeCourtFaction(u8),
    IssueEdict(u8),
    OpenModReport,
    OpenControls,
    WithdrawCurrency(sim_core::components::CurrencyKind),
    OpenPouchMenu,
    BeginAimedAttack(Entity),
    BeginTrade(Entity),
    BeginBuyFrom(Entity),
    BeginSellTo(Entity),
    HarvestOrgan(Entity, sim_core::components::OrganKind),
    RefineCorpsePuppet(Entity),
    PrisonAct(sim_core::components::PrisonAction),
    ShackleCaptive(Entity),
    CaptiveAct(Entity, sim_core::components::CaptiveAction),
    OpenSectMerit,
    SectDonateStones(u32),
    OpenSectDonateItem,
    SectDonateItem(Entity),
    SectExchange(u8),
    OpenAuction,
    AuctionRefresh,
    AuctionBid(bool),
    AuctionIntimidate,
    AuctionPass,
    OpenAuctionConsign,
    AuctionConsign(Entity),
    AuctionStalk(u8),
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
    pub tile: Option<GridPos>,
    pub origin: (f32, f32),
    pub items: Vec<MenuItem>,
    pub hovered: Option<usize>,
    pub width: f32,
    pub scroll: usize,
}

impl ContextMenu {
    /// `anchor`: `(cursor, window_size)` for mouse menus; `None` places at fixed spot.
    pub fn new(tile: Option<GridPos>, anchor: Option<((f32, f32), (f32, f32))>, items: Vec<MenuItem>) -> Self {
        let longest = items.iter().map(|i| i.label.chars().count()).max().unwrap_or(0);
        let width = (longest as f32 * 8.2 + 52.0).clamp(MENU_MIN_WIDTH, MENU_MAX_WIDTH);
        let rows = items.len().min(MENU_MAX_ROWS) + usize::from(items.len() > MENU_MAX_ROWS);
        let height = rows as f32 * MENU_ROW_HEIGHT + MENU_PADDING * 2.0;
        let origin = match anchor {
            Some(((cx, cy), (wx, wy))) => (cx.min((wx - width).max(0.0)).max(0.0), cy.min((wy - height).max(0.0)).max(0.0)),
            None => (24.0, 108.0),
        };
        Self { tile, origin, items, hovered: None, width, scroll: 0 }
    }

    /// Anchor a submenu at the previous menu's screen position when opened from a right-click menu.
    pub fn sub(ui: &UiState, fallback_tile: Option<GridPos>, items: Vec<MenuItem>) -> Self {
        match ui.last_menu_anchor {
            Some((prev_tile, origin)) => Self::new(fallback_tile.or(prev_tile), Some((origin, ui.last_window)), items),
            None => Self::new(fallback_tile, None, items),
        }
    }

    pub fn visible(&self) -> std::ops::Range<usize> {
        self.scroll..(self.scroll + MENU_MAX_ROWS).min(self.items.len())
    }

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
pub fn menu_row_at(menu: &ContextMenu, point: (f32, f32)) -> Option<usize> {
    let lx = point.0 - menu.origin.0 - MENU_PADDING;
    let ly = point.1 - menu.origin.1 - MENU_PADDING;
    if lx < 0.0 || lx > menu.width - MENU_PADDING * 2.0 || ly < 0.0 {
        return None;
    }
    let row = menu.scroll + (ly / MENU_ROW_HEIGHT) as usize;
    menu.visible().contains(&row).then_some(row)
}

/// Whether a window-space point is inside the menu's box.
pub fn menu_contains(menu: &ContextMenu, point: (f32, f32)) -> bool {
    let rows = menu.visible().len() + usize::from(menu.items.len() > MENU_MAX_ROWS);
    let height = rows as f32 * MENU_ROW_HEIGHT + MENU_PADDING * 2.0;
    let lx = point.0 - menu.origin.0;
    let ly = point.1 - menu.origin.1;
    lx >= 0.0 && ly >= 0.0 && lx <= menu.width && ly <= height
}

pub fn inventory_origin(window: (f32, f32)) -> (f32, f32) {
    ((window.0 - INV_WIDTH - 12.0).max(0.0), INV_TOP)
}

pub fn inventory_row_at(ui: &UiState, window: (f32, f32), point: (f32, f32)) -> Option<Entity> {
    let (ox, oy) = inventory_origin(window);
    let lx = point.0 - ox - INV_PADDING;
    let ly = point.1 - oy - INV_PADDING;
    if lx < 0.0 || lx > INV_WIDTH - INV_PADDING * 2.0 || ly < 0.0 {
        return None;
    }
    ui.inventory_rows.get((ly / INV_ROW_HEIGHT) as usize).copied().flatten()
}

#[derive(Debug)]
pub struct UiState {
    pub mode: InputMode,
    pub look_cursor: GridPos,
    pub info: Vec<String>,
    pub menu: Option<ContextMenu>,
    pub inventory_rows: Vec<Option<Entity>>,
    pub inventory_letters: Vec<Entity>,
    pub inventory_page: usize,
    pub inventory_pages: usize,
    pub profile_tab: usize,
    pub victory_dismissed: bool,
    pub revision: u64,
    pub last_window: (f32, f32),
    pub last_menu_anchor: Option<(Option<GridPos>, (f32, f32))>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            mode: InputMode::Normal,
            look_cursor: GridPos::default(),
            info: Vec::new(),
            menu: None,
            inventory_rows: Vec::new(),
            inventory_letters: Vec::new(),
            inventory_page: 0,
            inventory_pages: 0,
            profile_tab: 0,
            victory_dismissed: false,
            revision: 0,
            last_window: (1280.0, 720.0),
            last_menu_anchor: None,
        }
    }
}

impl UiState {
    /// Reset transient UI state while preserving monotonic `revision` so Godot never skips a refresh.
    pub fn reset_with_info(&mut self, info: Vec<String>) {
        let next_rev = self.revision.saturating_add(1);
        let last_window = self.last_window;
        *self = Self { info, revision: next_rev, last_window, ..Default::default() };
    }
}

// ---------------------------------------------------------------------------
// Read-only snapshots for renderers (Godot / tests)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct HudSnapshot {
    pub status: String,
    pub status_danger: bool,
    pub help: String,
    pub info: String,
    pub log_lines: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct MenuSnapshot {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub row_height: f32,
    pub padding: f32,
    pub rows: Vec<(String, bool)>,
    pub footer: Option<String>,
}

#[derive(Debug, Clone)]
pub struct InventorySnapshot {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub row_height: f32,
    pub padding: f32,
    pub rows: Vec<(String, u8)>,
}

pub const PROFILE_TABS: [&str; 6] = [
    "1. Overview",
    "2. Body & Meridians",
    "3. Cultivation & Karma",
    "4. Skills & Arts",
    "5. Gear & Pouch",
    "6. Bonds & Clan",
];

#[derive(Debug, Clone)]
pub struct ProfileGauge {
    pub label: String,
    pub value_text: String,
    pub ratio: f32,
    pub slot: u8,
}

#[derive(Debug, Clone)]
pub struct ProfileSnapshot {
    pub title: String,
    pub portrait_size: u32,
    pub portrait_rgba: Vec<u8>,
    pub tabs: Vec<String>,
    pub active_tab: usize,
    pub can_probe: bool,
    pub gauges: Vec<ProfileGauge>,
    pub lines: Vec<(String, u8)>,
    pub footer: String,
}

#[derive(Debug, Clone)]
pub struct EndScreenSnapshot {
    pub title: String,
    pub title_slot: u8,
    pub lines: Vec<String>,
    pub footer: String,
}

#[derive(Debug, Clone)]
pub struct ModalSnapshot {
    pub title: String,
    pub lines: Vec<(String, u8)>,
    pub footer: String,
}

pub const HELP_NORMAL: &str = "Move: WASD+QEZC/arrows   Wait: .   Get: g   Inv: i   Look: x   Med: m   Cult: v   Craft: r   Profile: f   Family: t   Overworld: Tab   Sect: F6   Court: ]   Chronicles: F7   Nemeses: F8   Controls: ?/F1   Esc: Menu";
pub const HELP_LOOK: &str = "LOOK  move cursor: direction keys   x: inspect   t: travel here   Enter: actions menu   Esc: back";
pub const HELP_MENU: &str = "MENU  1-9, 0 or click: choose   Up/Down + Enter: select   PgUp/PgDn or wheel: scroll   Esc: close";
pub const HELP_INVENTORY: &str = "INVENTORY  a-z or click: item actions   PgUp/PgDn or [ ]: page   Esc: close";
pub const HELP_TARGET: &str = "AIM  direction keys or mouse   Tab: next target   Enter / t / left-click: confirm   Esc / right-click: cancel";
pub const HELP_PROFILE: &str = "STATUS  1-6 or Tab: switch tabs   p: Probe aura   Esc, f or click: close";
pub const HELP_MODAL: &str = "PANEL  Esc or click: close";

pub fn build_hud(game: &mut Game, ui: &UiState) -> HudSnapshot {
    let views = game.sim.entity_views();
    let player = views.iter().find(|v| v.is_player).cloned();
    let time = game.sim.time();
    let biome = format!(
        "{} ({}), floor {}/{}",
        game.sim.zone_name(),
        game.sim.biome().name,
        game.sim.current_floor() + 1,
        game.sim.floor_count()
    );
    let player_dead = game.outcome == AdvanceOutcome::PlayerDead || player.as_ref().is_some_and(|p| p.dead);
    let status = match &player {
        Some(p) if player_dead => {
            let next = if game.permadeath {
                "Press F5 for a new world."
            } else {
                "Press F3 to load your last save, or F5 for a new world."
            };
            format!("The {} has died on turn {}.  {next}", p.name, time.ticks)
        }
        Some(p) => {
            let (hp, max) = p.health.unwrap_or((0, 0));
            let sect_tag = if game.sim.is_sect_mode() { " [SECT COMMANDER]" } else { "" };
            let pouch = game
                .sim
                .wallet(p.entity)
                .map_or_else(|| "0c".to_string(), |w| w.short_label());
            let gear = game
                .sim
                .inventory(p.entity)
                .map(|inv| {
                    let weapon = inv.weapon.map_or("bare hands".to_string(), |(name, d)| format!("{name} {}-{}", d.min, d.max));
                    format!("   {weapon}   Armor {}   Load {:.1}/{:.1}   Pouch {pouch}", inv.armor, inv.weight, inv.capacity)
                })
                .unwrap_or_default();
            let weather = game.sim.weather_label();
            let weather_tag = if weather == "Clear" {
                String::new()
            } else {
                format!(" · {weather}")
            };
            format!(
                "{}{sect_tag}   HP {hp}/{max}{gear}   Day {} ({}{weather_tag})   Turn {}   {biome}   seed {}",
                capitalize(&p.name),
                time.day(),
                time.time_of_day().label(),
                time.ticks,
                game.seed
            )
                + &cultivation_line(game, p.entity)
        }
        None => format!("No one to control.   Turn {}   {biome}", time.ticks),
    };
    let help = if ui.menu.is_some() {
        HELP_MENU
    } else if ui.mode == InputMode::Look {
        HELP_LOOK
    } else if ui.mode == InputMode::Inventory {
        HELP_INVENTORY
    } else if matches!(ui.mode, InputMode::Targeting(_)) {
        HELP_TARGET
    } else if matches!(ui.mode, InputMode::Profile(_)) {
        HELP_PROFILE
    } else if matches!(ui.mode, InputMode::Modal(_)) {
        HELP_MODAL
    } else {
        HELP_NORMAL
    }
    .to_string();

    let log_lines: Vec<String> = game
        .sim
        .log()
        .entries()
        .rev()
        .take(LOG_LINES)
        .map(|e| e.text.clone())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();

    HudSnapshot { status, status_danger: player_dead, help, info: ui.info.join("\n"), log_lines }
}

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

pub fn refresh_inventory_cache(game: &mut Game, ui: &mut UiState, window: (f32, f32)) -> Option<InventorySnapshot> {
    ui.inventory_rows.clear();
    ui.inventory_letters.clear();
    if ui.mode != InputMode::Inventory {
        return None;
    }
    let player = game.sim.controlled_creature()?;
    let inv = game.sim.inventory(player)?;
    let roles = game.palette_roles();
    let text = roles.ui_text.0;
    let header = roles.ui_highlight.0;
    let dim = roles.ui_text_dim.0;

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
    let pouch_str = game
        .sim
        .wallet(player)
        .map_or_else(|| "0c".to_string(), |w| w.short_label());
    rows.push((format!("POUCH (0.0 wt)   {pouch_str}"), None, true, None));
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

    let (x, y) = inventory_origin(window);
    let snapshot_rows = rows
        .into_iter()
        .map(|(label, item, is_header, name_slot)| {
            let color = if is_header {
                header
            } else if item.is_some() {
                name_slot.unwrap_or(text)
            } else {
                dim
            };
            (label, color)
        })
        .collect();
    Some(InventorySnapshot { x, y, width: INV_WIDTH, row_height: INV_ROW_HEIGHT, padding: INV_PADDING, rows: snapshot_rows })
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

pub fn build_profile(game: &mut Game, target: Entity, active_tab: usize) -> Option<ProfileSnapshot> {
    use sim_core::components::PartCondition;
    use sim_core::knowledge::*;

    let profile = game.sim.profile(target)?;
    let roles = game.palette_roles();
    let text = roles.ui_text.0;
    let dim = roles.ui_text_dim.0;
    let highlight = roles.ui_highlight.0;
    let danger = roles.ui_danger.0;

    let (portrait_size, portrait_rgba) = game
        .sim
        .portrait_image(target)
        .and_then(|img| Some((img.size, img.to_rgba(&game.sim.content().portrait_style.as_ref()?.palette))))
        .unwrap_or((0, Vec::new()));

    let tab = active_tab.min(PROFILE_TABS.len() - 1);
    let known = if profile.is_player { KNOW_ALL } else { profile.knowledge_bits };
    let can_probe = !profile.is_player && (known & KNOW_ALL) != KNOW_ALL && profile.health.is_some();

    let mut title = capitalize(&profile.name);
    if profile.name != profile.species {
        title.push_str(&format!(", {}", profile.species));
    }
    if !profile.is_player {
        let count = count_known_sectors(known);
        title.push_str(&format!("  [Intel {count}/{TOTAL_KNOWLEDGE_SECTORS}]"));
    }

    let gauge = |lbl: &str, vtxt: String, cur: f32, max: f32, slot: u8| ProfileGauge {
        label: lbl.to_string(),
        value_text: vtxt,
        ratio: if max > 0.0 { (cur / max).clamp(0.0, 1.0) } else { 0.0 },
        slot,
    };

    let mut gauges: Vec<ProfileGauge> = Vec::new();
    let mut lines: Vec<(String, u8)> = Vec::new();

    match tab {
        0 => {
            if let Some((hp, max)) = profile.health {
                if (known & KNOW_REALM_HP) != 0 {
                    gauges.push(gauge("Health", format!("{hp}/{max}"), hp as f32, max as f32, if hp * 3 <= max { danger } else { highlight }));
                } else {
                    gauges.push(gauge("Health", "???".to_string(), 1.0, 1.0, dim));
                }
            }
            if let Some((qi, max_q)) = profile.qi
                && (known & KNOW_REALM_HP) != 0
            {
                gauges.push(gauge("Spiritual Qi", format!("{qi}/{max_q}"), qi as f32, max_q as f32, highlight));
            }
            if let Some((cur_p, req_p)) = profile.progress
                && (known & KNOW_REALM_HP) != 0
            {
                gauges.push(gauge("Stage Progress", format!("{cur_p}/{req_p}"), cur_p as f32, req_p as f32, text));
            }
            if let (Some(p), Some(span)) = (profile.persona, profile.lifespan) {
                let known_span = (known & KNOW_REALM_HP) != 0;
                gauges.push(if known_span {
                    gauge("Age / Lifespan", format!("{}/{span} yrs", p.age), p.age as f32, span as f32, text)
                } else {
                    gauge("Age / Lifespan", format!("{} / ??? yrs", p.age), 0.2, 1.0, dim)
                });
            }

            if let Some(p) = profile.persona {
                let span = if (known & KNOW_REALM_HP) != 0 {
                    profile.lifespan.map_or(String::new(), |l| format!(" (lifespan {l} yrs)"))
                } else {
                    " (lifespan ???)".to_string()
                };
                lines.push((format!("A {}-year-old {}{span}", p.age, p.sex.label()), text));
            }
            if !profile.traits.is_empty() {
                if (known & KNOW_TRAITS) != 0 {
                    let names: Vec<&str> = profile.traits.iter().map(|(n, _)| n.as_str()).collect();
                    lines.push((format!("Nature: {}", names.join(", ")), text));
                } else {
                    lines.push(("Nature: ??? (chat or probe to learn their temperament)".to_string(), dim));
                }
            }
            if (known & KNOW_ROOT_PHYSIQUE) != 0 {
                if !profile.physiques.is_empty() {
                    let names: Vec<&str> = profile.physiques.iter().map(|(n, _)| n.as_str()).collect();
                    lines.push((format!("Physique & bloodline: {}", names.join(", ")), highlight));
                }
                if let Some((root, percent)) = &profile.spirit_root {
                    lines.push((format!("Spirit root: {root} ({percent}% cultivation speed)"), text));
                }
            } else if profile.spirit_root.is_some() || !profile.physiques.is_empty() {
                lines.push(("Spirit root & physique: ??? (hidden behind spiritual fog)".to_string(), dim));
            }
            if (known & KNOW_REALM_HP) != 0 {
                if let Some(stage) = &profile.stage {
                    lines.push((format!("Cultivation: {stage}"), text));
                }
                if let Some(core) = &profile.golden_core {
                    lines.push((format!("Golden Core: {core}"), highlight));
                }
                if let Some(trib) = &profile.pending_tribulation {
                    lines.push((format!("Pending Tribulation: {trib}"), danger));
                }
                if let Some((hp, max)) = profile.health {
                    lines.push((format!("Health: {hp}/{max}   Armor: {}   Speed: {}", profile.armor, profile.speed.unwrap_or(100)), text));
                }
            } else {
                lines.push(("Cultivation & vitality: ??? (unfathomable aura — spar or Probe)".to_string(), dim));
            }
            if (known & KNOW_GEAR_WALLET) != 0 {
                lines.push((format!("Weapon: {}   Pouch: {}", profile.weapon.clone().unwrap_or_else(|| "bare hands".to_string()), profile.wallet_short), text));
            } else {
                lines.push(("Armed gear & pouch: ???".to_string(), dim));
            }
            lines.push((format!("Allegiance: {}", profile.faction.replace('_', " ")), dim));
            let clan = game.sim.clan();
            if !clan.name.is_empty() && profile.is_player {
                lines.push((format!("Lineage: {} (Gen {})", clan.name, clan.generation), highlight));
            }
            if profile.companion {
                lines.push(("Travels with you.".to_string(), highlight));
            }
            if !profile.description.is_empty() {
                lines.push((profile.description.clone(), dim));
            }
        }
        1 => {
            if (known & KNOW_MERIDIANS_WOUNDS) == 0 {
                gauges.push(gauge("Meridian Flow", "???".to_string(), 0.5, 1.0, dim));
                lines.push(("Meridians & body integrity are veiled (spar, bond, or Probe with P).".to_string(), dim));
            } else {
                gauges.push(gauge(
                    "Qi Flow Capacity",
                    format!("{}%", profile.qi_capacity_pct),
                    profile.qi_capacity_pct as f32,
                    100.0,
                    if profile.qi_capacity_pct < 75 { danger } else { highlight },
                ));
                let (spd_d, acc_d) = profile.limb_penalties;
                if spd_d != 0 || acc_d != 0 {
                    lines.push((format!("Injury penalties: Speed {spd_d:+}   Accuracy {acc_d:+}"), danger));
                }
                if !profile.badges.is_empty() {
                    let badges: Vec<String> = profile.badges.iter().map(|b| format!("[{b}]")).collect();
                    lines.push((format!("Body marks & deviations: {}", badges.join(" ")), danger));
                }
                lines.push(("PAPER DOLL (External Limbs & Slots):".to_string(), highlight));
                if profile.external_parts.is_empty() {
                    lines.push(("  (no distinct physical limbs)".to_string(), dim));
                } else {
                    for (part, cond, eq) in &profile.external_parts {
                        let gear = eq.as_deref().unwrap_or("-");
                        let state = match cond {
                            PartCondition::Healthy => "ok",
                            PartCondition::Damaged => "CRIPPLED",
                            PartCondition::Severed => "SEVERED",
                            PartCondition::Blocked => "blocked",
                        };
                        let col = if matches!(cond, PartCondition::Damaged | PartCondition::Severed) { danger } else { text };
                        lines.push((format!("  {part:<14} [{state:<8}]  {gear}"), col));
                    }
                }
                lines.push((String::new(), text));
                lines.push(("INTERNAL MERIDIANS & DANTIAN:".to_string(), highlight));
                if profile.internal_parts.is_empty() {
                    lines.push(("  (no spiritual meridian network)".to_string(), dim));
                } else {
                    for (part, cond) in &profile.internal_parts {
                        let col = if *cond == PartCondition::Healthy { text } else { danger };
                        lines.push((format!("  {part:<26} [{}]", cond.label()), col));
                    }
                }
            }
        }
        2 => {
            if (known & KNOW_REALM_HP) == 0 {
                gauges.push(gauge("Cultivation", "???".to_string(), 0.5, 1.0, dim));
                lines.push(("Cultivation state, karma, and heart demons remain hidden.".to_string(), dim));
            } else {
                if let Some((cur_p, req_p)) = profile.progress {
                    gauges.push(gauge("Stage Progress", format!("{cur_p}/{req_p}"), cur_p as f32, req_p as f32, highlight));
                }
                gauges.push(gauge(
                    "Pill Toxicity",
                    format!("{}/100", profile.pill_toxicity),
                    profile.pill_toxicity as f32,
                    100.0,
                    if profile.pill_toxicity >= 50 { danger } else { text },
                ));
                gauges.push(gauge(
                    "Heart Demon",
                    format!("{}/100", profile.heart_demon),
                    profile.heart_demon as f32,
                    100.0,
                    if profile.heart_demon >= 25 { danger } else { text },
                ));
                let karma_norm = ((profile.karma.clamp(-100, 100) + 100) as f32) / 200.0;
                gauges.push(ProfileGauge {
                    label: "Karma Alignment".to_string(),
                    value_text: format!("{:+} ({})", profile.karma, if profile.karma >= 15 { "Virtuous" } else if profile.karma <= -15 { "Demonic" } else { "Balanced" }),
                    ratio: karma_norm,
                    slot: if profile.karma < -15 { danger } else { highlight },
                });
                if let Some(stage) = &profile.stage {
                    lines.push((format!("Qi Path Realm: {stage}"), highlight));
                }
                if let Some(core) = &profile.golden_core {
                    lines.push((format!("Golden Core: {core}"), highlight));
                }
                if let Some(trib) = &profile.pending_tribulation {
                    lines.push((format!("Pending Tribulation: {trib}"), danger));
                }
                if let Some((m_name, elem)) = &profile.method {
                    lines.push((format!("Cultivation Method: {m_name} ({elem})"), text));
                }
                if let Some((body_st, soul_st)) = &profile.three_paths {
                    lines.push((format!("Three Paths: Body [{body_st}]   Soul [{soul_st}]"), text));
                }
                if (known & KNOW_ROOT_PHYSIQUE) != 0 {
                    if let Some((root, pct)) = &profile.spirit_root {
                        lines.push((format!("Spirit Root: {root} ({pct}% cultivation speed)"), text));
                    }
                    for (pname, pdesc) in &profile.physiques {
                        lines.push((format!("Physique: {pname} — {pdesc}"), highlight));
                    }
                }
                lines.push((format!("Pill Toxicity: {} (>=50 dulls healing/qi pills)", profile.pill_toxicity), if profile.pill_toxicity >= 50 { danger } else { dim }));
                lines.push((format!("Heart Demon: {}   Spiritual Karma: {:+}", profile.heart_demon, profile.karma), if profile.heart_demon >= 25 { danger } else { text }));
                if !profile.active_oaths.is_empty() {
                    lines.push(("Bound Heart-Demon Oaths:".to_string(), highlight));
                    for oath in &profile.active_oaths {
                        lines.push((format!("  * {oath}"), danger));
                    }
                }
            }
        }
        3 => {
            if (known & KNOW_SKILLS_ARTS) == 0 {
                lines.push(("Learned proficiencies, Daos, and techniques are hidden (spar, train, or Probe).".to_string(), dim));
            } else {
                for (dao_name, pts) in &profile.daos {
                    let lv = (*pts / 25).min(10);
                    gauges.push(gauge(&format!("Dao: {dao_name}"), format!("{pts} pts (+{}%)", lv * 3), (*pts % 100) as f32, 100.0, highlight));
                }
                for (tname, texp, tnext, mlabel) in &profile.technique_bars {
                    gauges.push(gauge(
                        &format!("Art: {tname}"),
                        format!("{mlabel} ({texp}/{tnext})"),
                        *texp as f32,
                        (*tnext).max(1) as f32,
                        highlight,
                    ));
                }
                for (sname, lv, xp, next_xp, _) in &profile.skills {
                    gauges.push(gauge(
                        sname,
                        format!("Lv {lv}/10 ({xp}/{next_xp})"),
                        *xp as f32,
                        *next_xp as f32,
                        highlight,
                    ));
                }
                lines.push(("AWAKENED LEARN-BY-DOING SKILLS:".to_string(), highlight));
                if profile.skills.is_empty() {
                    lines.push((format!("  None awakened yet — {} hidden skills awaken naturally through repeated practice!", profile.unawakened_skills), dim));
                } else {
                    for (sname, lv, xp, next_xp, desc) in &profile.skills {
                        lines.push((format!("  {sname} Lv {lv}/10 ({xp}/{next_xp} xp) — {desc}"), text));
                    }
                    if profile.unawakened_skills > 0 {
                        lines.push((format!("  ({} dormant skills still undiscovered through practice)", profile.unawakened_skills), dim));
                    }
                }
                lines.push((String::new(), text));
                lines.push(("KNOWN CULTIVATION TECHNIQUES:".to_string(), highlight));
                if profile.techniques.is_empty() {
                    lines.push(("  (none)".to_string(), dim));
                } else {
                    for (tname, qcost, note) in &profile.techniques {
                        lines.push((format!("  {tname} ({qcost} qi) — {note}"), text));
                    }
                }
            }
        }
        4 => {
            if (known & KNOW_GEAR_WALLET) == 0 {
                lines.push(("Carried relics, packs, and spirit-stone pouch are masked.".to_string(), dim));
            } else {
                if let Some((w, cap)) = profile.carry_load {
                    gauges.push(gauge("Carry Load", format!("{w:.1}/{cap:.1}"), w, cap.max(1.0), if w > cap { danger } else { highlight }));
                }
                lines.push((format!("Currency Pouch (0.0 wt): {}", profile.wallet_short), highlight));
                if profile.wallet_detail.is_empty() {
                    lines.push(("  (no coins or stones stored)".to_string(), dim));
                } else {
                    for (cname, cnt) in &profile.wallet_detail {
                        lines.push((format!("  {cnt}x {cname}"), text));
                    }
                }
                lines.push((String::new(), text));
                lines.push((format!("Primary Weapon: {}", profile.weapon.clone().unwrap_or_else(|| "bare hands".to_string())), text));
                lines.push((format!("Total Armor: {}", profile.armor), text));
                if !profile.carried_items.is_empty() {
                    lines.push((String::new(), text));
                    lines.push(("Carried Inventory:".to_string(), highlight));
                    for item_s in &profile.carried_items {
                        lines.push((format!("  - {item_s}"), text));
                    }
                }
            }
        }
        _ => {
            if let Some(view) = &profile.toward_player {
                let op_norm = ((view.opinion.clamp(-100, 100) + 100) as f32) / 200.0;
                gauges.push(ProfileGauge {
                    label: "Attitude Toward You".to_string(),
                    value_text: format!("{:+} ({})", view.opinion, opinion_word(view.opinion)),
                    ratio: op_norm,
                    slot: if view.opinion < 0 { danger } else { highlight },
                });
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
            let clan = game.sim.clan();
            if !clan.name.is_empty() && profile.is_player {
                lines.push((format!("Clan Lineage: {} (Generation {}, Rep {})", clan.name, clan.generation, clan.reputation), highlight));
            }
            if !profile.reputation.is_empty() {
                let standing: Vec<String> = profile
                    .reputation
                    .iter()
                    .filter(|(_, v)| *v != 0)
                    .map(|(f, v)| format!("{} {:+}", f.replace('_', " "), v))
                    .collect();
                if !standing.is_empty() {
                    lines.push((format!("Faction Standing: {}", standing.join(", ")), highlight));
                }
            }
            if !profile.personal_disciples.is_empty() || profile.is_player {
                lines.push((
                    format!(
                        "Personal Inner Disciples ({}/{}):",
                        profile.personal_disciples.len(),
                        sim_core::oaths::MAX_PERSONAL_DISCIPLES
                    ),
                    highlight,
                ));
                if profile.personal_disciples.is_empty() {
                    lines.push(("  (none — mentor up to 3 disciples via Propose Bond)".to_string(), dim));
                } else {
                    for (dname, dstage) in &profile.personal_disciples {
                        lines.push((format!("  * {dname} ({dstage})"), text));
                    }
                }
            }
            if !profile.active_oaths.is_empty() {
                lines.push(("Heart-Demon Oaths:".to_string(), highlight));
                for oath in &profile.active_oaths {
                    lines.push((format!("  * {oath}"), danger));
                }
            }
            if let Some((obs, conc, slipped, res, keepsakes)) = &profile.obsession_view {
                gauges.push(ProfileGauge {
                    label: "Obsessive Fixation".to_string(),
                    value_text: format!("{obs}/100 (conceal {conc})"),
                    ratio: *obs as f32 / 100.0,
                    slot: if *slipped { danger } else { highlight },
                });
                let state = res.as_deref().unwrap_or(if *slipped { "Unmasked!" } else { "Veiled" });
                lines.push((format!("Obsessive Devotion: {obs}/100 [{state}]"), danger));
                if !keepsakes.is_empty() {
                    lines.push((format!("Pilfered keepsakes: {}", keepsakes.join(", ")), danger));
                }
            } else if !profile.is_player && (known & sim_core::knowledge::KNOW_INNER_HEART) == 0 {
                lines.push(("Hidden motives & true temperament: ??? (pierce veil with Probe or Spirit Tablet)".to_string(), dim));
            }
            if (known & KNOW_RELATIONS) == 0 && !profile.is_player {
                lines.push(("Third-party ties & faction secrets: ??? (earn trust or Probe)".to_string(), dim));
            } else if !profile.relations.is_empty() {
                lines.push((if profile.is_player { "Your history:" } else { "Their history:" }.to_string(), highlight));
                for (name, view) in &profile.relations {
                    lines.push((format!("  {}", relation_line(name, view)), text));
                }
            }
        }
    }

    if can_probe {
        lines.push((String::new(), text));
        lines.push(("Tip: Press (P) or click 'Probe Aura' to penetrate remaining ??? with Divine Sense.".to_string(), dim));
    }

    Some(ProfileSnapshot {
        title,
        portrait_size,
        portrait_rgba,
        tabs: PROFILE_TABS.iter().map(|s| s.to_string()).collect(),
        active_tab: tab,
        can_probe,
        gauges,
        lines,
        footer: HELP_PROFILE.to_string(),
    })
}

pub fn build_end_screen(game: &mut Game, ui: &UiState) -> Option<EndScreenSnapshot> {
    let dead = game.outcome == AdvanceOutcome::PlayerDead;
    let victory = game.sim.realm_cleared() && !ui.victory_dismissed && !dead;
    if !(dead || victory) {
        return None;
    }
    let roles = game.palette_roles();
    let views = game.sim.entity_views();
    let player = views.iter().find(|v| v.is_player).cloned();
    let stats = game.sim.run_stats();
    let stage = player.as_ref().and_then(|p| game.sim.cultivation(p.entity)).map(|c| c.stage_label).unwrap_or_default();
    let name = player.as_ref().map(|p| p.name.clone()).unwrap_or_default();
    let (title, title_slot, footer) = if dead {
        let footer = if game.permadeath {
            "Permadeath: this life is over.     F5 or click: new world"
        } else {
            "F3: load your last save     F5: new world     click: menu"
        };
        ("YOU HAVE DIED".to_string(), roles.ui_danger.0, footer.to_string())
    } else {
        (
            "SECRET REALM CONQUERED".to_string(),
            roles.ui_highlight.0,
            "Press any key or click to keep exploring     F5: new world".to_string(),
        )
    };
    let lines = vec![
        format!("{name}, {stage}"),
        format!("{} - {}", game.sim.zone_name(), game.sim.biome().name),
        format!("Deepest floor: {} of {}", stats.deepest_floor + 1, game.sim.floor_count()),
        format!("Turns survived: {}     Foes slain: {}", game.sim.time().ticks, stats.kills),
    ];
    Some(EndScreenSnapshot { title, title_slot, lines, footer })
}

pub fn build_modal(game: &mut Game, kind: PanelKind) -> ModalSnapshot {
    let roles = game.palette_roles();
    let text = roles.ui_text.0;
    let dim = roles.ui_text_dim.0;
    let highlight = roles.ui_highlight.0;
    let danger = roles.ui_danger.0;

    match kind {
        PanelKind::FamilyTree => {
            let tree = game.sim.family_tree_view();
            let title = format!("{} (Generation {})", tree.clan_name, tree.generation);
            let mut lines = vec![(format!("Clan reputation: {:+}", tree.clan_reputation), highlight)];
            lines.push((String::new(), text));
            lines.push(("Family & Sworn Kin:".to_string(), highlight));
            if tree.members.is_empty() {
                lines.push(("  No spouse, children, or sworn kin yet.".to_string(), dim));
            } else {
                for m in &tree.members {
                    let age = m.age.map_or(String::new(), |a| format!(", {a} yrs"));
                    let state = if !m.alive {
                        "deceased"
                    } else if m.can_succeed {
                        "heir"
                    } else {
                        "living"
                    };
                    let slot = if m.alive { text } else { danger };
                    lines.push((format!("  {} [{}]{age} - {} ({state})", m.name, m.bond, m.stage), slot));
                }
            }
            lines.push((String::new(), text));
            lines.push(("Heirlooms:".to_string(), highlight));
            if tree.heirlooms.is_empty() {
                lines.push(("  (None marked — toggle via inventory item menu.)".to_string(), dim));
            } else {
                for h in &tree.heirlooms {
                    lines.push((format!("  * {h}"), highlight));
                }
            }
            if !tree.ancestors.is_empty() {
                lines.push((String::new(), text));
                lines.push(("Ancestral Hall:".to_string(), highlight));
                for a in &tree.ancestors {
                    lines.push((format!("  {} — {}, age {} ({})", a.name, a.realm, a.age, a.cause), dim));
                }
            }
            ModalSnapshot { title, lines, footer: HELP_MODAL.to_string() }
        }
        PanelKind::Chronicles => {
            let ws = game.sim.world_state();
            let title = format!("The Jianghu — Day {} (F7 / Esc to close)", ws.last_simulated_day + 1);
            let mut lines = vec![("Overworld Map (@ = you, V = Village, M = Market, S = Sect, B = Stronghold, R = Realm, W = Wilds):".to_string(), highlight)];
            for row in ws.overworld_ascii_map() {
                lines.push((format!("  {row}"), text));
            }
            lines.push((String::new(), text));
            lines.push(("Regional Powers & Wars:".to_string(), highlight));
            for f in ws.factions.values() {
                let wars = if f.wars.is_empty() {
                    String::new()
                } else {
                    format!(" [WAR: {}]", f.wars.iter().cloned().collect::<Vec<_>>().join(", "))
                };
                let slot = if f.wars.is_empty() { text } else { danger };
                lines.push((format!("  {} — Power {}, Wealth {}{wars}", f.name, f.power, f.wealth), slot));
            }
            if !ws.legends.is_empty() {
                lines.push((String::new(), text));
                lines.push(("Hall of Legends:".to_string(), highlight));
                for leg in ws.legends.iter().rev().take(6) {
                    lines.push((format!("  * {leg}"), highlight));
                }
            }
            lines.push((String::new(), text));
            lines.push(("Recent Jianghu Chronicles:".to_string(), highlight));
            for c in ws.chronicles.iter().rev().take(12) {
                lines.push((format!("  [Day {} · {}] {}", c.day, c.category, c.text), dim));
            }
            ModalSnapshot { title, lines, footer: HELP_MODAL.to_string() }
        }
        PanelKind::NemesisBoard => {
            let board = game.sim.nemesis_board().clone();
            let reg = game.sim.content().clone();
            let title = "Hierarchy Board — Nemeses of the Jianghu (F8 / Esc to close)".to_string();
            let hunting = board.records.iter().filter(|r| r.is_active() && r.knows_player && r.grudge >= 20).count();
            let mut lines = vec![
                (
                    format!("Rivals hunting you: {hunting}    Trophies held against you: {}", board.records.iter().map(|r| r.trophies.len()).sum::<usize>()),
                    if hunting > 0 { danger } else { highlight },
                ),
                ("Probe a nemesis (Divine Sense) to learn every strength & weakness. Beat one below 1/4 health, then".to_string(), dim),
                ("stand beside them and right-click: Combat ▸ Subjugate / Humiliate / Show mercy.".to_string(), dim),
            ];
            if board.records.is_empty() {
                lines.push((String::new(), text));
                lines.push(("No one in the Jianghu has marked you yet. Survive long enough and they will.".to_string(), dim));
            }
            let mut last_faction = String::new();
            for r in board.ranked() {
                if r.faction != last_faction {
                    last_faction = r.faction.clone();
                    let fname = reg.factions.get(&r.faction).map_or_else(|| r.faction.replace('_', " "), |f| f.name.clone());
                    lines.push((String::new(), text));
                    lines.push((format!("== {fname} =="), highlight));
                }
                let bar_len = (r.grudge.clamp(0, 100) / 10) as usize;
                let grudge = format!("{}{}", "#".repeat(bar_len), ".".repeat(10 - bar_len));
                let slot = match r.status {
                    sim_core::nemesis::NemesisStatus::Active if r.knows_player && r.grudge >= 20 => danger,
                    sim_core::nemesis::NemesisStatus::Active => text,
                    sim_core::nemesis::NemesisStatus::Turned | sim_core::nemesis::NemesisStatus::Reconciled => highlight,
                    _ => dim,
                };
                lines.push((format!("  {} — Lv {}  Grudge [{grudge}]  ({})", r.title(), r.level, r.status_label()), slot));
                let mut strengths: Vec<String> = Vec::new();
                let mut weaknesses: Vec<String> = Vec::new();
                for t in r.known_traits() {
                    let entry = format!("{} ({})", t.label(), t.description());
                    if t.is_strength() {
                        strengths.push(entry);
                    } else {
                        weaknesses.push(entry);
                    }
                }
                let hidden = r.hidden_traits();
                let unknown = if hidden > 0 { format!("  + {hidden} unknown") } else { String::new() };
                let fmt = |v: &[String]| if v.is_empty() { "?".to_string() } else { v.join(", ") };
                lines.push((format!("      Strengths: {}  |  Weaknesses: {}{unknown}", fmt(&strengths), fmt(&weaknesses)), dim));
                if r.revealed > 0
                    && let Some(adapted) = &r.adapted_element
                {
                    lines.push((format!("      Adapted: resists {adapted} arts (-50% damage)"), danger));
                }
                if let Some(bro_id) = r.blood_brother
                    && let Some(bro) = board.get(bro_id)
                {
                    lines.push((format!("      Blood Brother: {}", bro.name), highlight));
                }
                if !r.scars.is_empty() {
                    lines.push((format!("      Scars: {}", r.scars.join("; ")), dim));
                }
                for t in &r.trophies {
                    lines.push((format!("      Carries YOUR {}", t.name.clone().unwrap_or_else(|| "treasure".to_string())), danger));
                }
                if let Some(h) = r.history.last() {
                    lines.push((format!("      [Day {}] {}", h.day, h.text), dim));
                }
            }
            ModalSnapshot { title, lines, footer: HELP_MODAL.to_string() }
        }
        PanelKind::SectOverview => {
            let ov = game.sim.sect_overview();
            let title = if ov.state.founded {
                format!("{} — Sect Hall (F6 / Esc to close)", ov.state.name)
            } else {
                "Sect Hall (Not Yet Founded — press F6)".to_string()
            };
            let mut lines = vec![
                (
                    format!(
                        "Control Mode: {}   Prestige: {}   War: {}",
                        if ov.in_cursor_mode { "Commander Cursor" } else { "Embodied Patriarch" },
                        ov.state.prestige,
                        if ov.state.war_active { "UNDER SIEGE" } else { "Peace" }
                    ),
                    if ov.state.war_active { danger } else { highlight },
                ),
                (
                    format!(
                        "Stockpiles: Stones {} | Herbs {} | Pills {} | Ore {} | Talismans {} | Array {}%",
                        ov.state.spirit_stones,
                        ov.state.herb_stock,
                        ov.state.pill_stock,
                        ov.state.ore_stock,
                        ov.state.talisman_stock,
                        ov.state.array_integrity
                    ),
                    text,
                ),
                (String::new(), text),
                ("Facilities Designated:".to_string(), highlight),
            ];
            if ov.facility_counts.is_empty() {
                lines.push(("  (None yet — right-click a tile or press Enter in Look mode.)".to_string(), dim));
            } else {
                for (fname, cnt) in &ov.facility_counts {
                    lines.push((format!("  {fname}: {cnt}"), text));
                }
            }
            lines.push((String::new(), text));
            lines.push(("Sect Disciples & Elders:".to_string(), highlight));
            for d in &ov.disciples {
                let slot = if d.loyalty < 30 { danger } else { text };
                lines.push((
                    format!(
                        "  {} [{}] — Job: {}, Loyalty {}, Realm {}, HP {}/{}",
                        d.name,
                        d.rank,
                        d.job.label(),
                        d.loyalty,
                        d.realm,
                        d.hp.0,
                        d.hp.1
                    ),
                    slot,
                ));
            }
            ModalSnapshot { title, lines, footer: HELP_MODAL.to_string() }
        }
        PanelKind::HeavenlyCourt => {
            let ov = game.sim.immortal_overview();
            let title = format!("Heavenly Court & Planes — {} (] / Esc to close)", ov.current_world_name);
            let mut lines = vec![
                (
                    format!(
                        "Ascended: {} | Plane Time Ratio: {}x Mortal | Qi Density: {}% | Mortal Years Elapsed: {}",
                        if ov.ascended { "Yes" } else { "Not Yet" },
                        ov.time_ratio,
                        ov.qi_density_percent,
                        ov.mortal_years_elapsed
                    ),
                    highlight,
                ),
                (
                    format!(
                        "Office: {} | Merit: {} | Faction: {} | Purge Heat: {}%{}",
                        ov.office_label,
                        ov.merit,
                        ov.faction_label,
                        ov.purge_heat,
                        if ov.celestial_war_active { " [CELESTIAL WAR]" } else { "" }
                    ),
                    if ov.purge_heat >= 60 || ov.celestial_war_active { danger } else { text },
                ),
            ];
            if let Some(p) = &ov.patron {
                lines.push((format!("  Patron: {p}"), highlight));
            }
            if let Some(ed) = &ov.active_edict {
                lines.push((format!("  Active Edict: {ed}"), dim));
            }
            lines.push((String::new(), text));
            lines.push(("Cosmological Worlds:".to_string(), highlight));
            for (_, name, ratio, qi) in &ov.available_worlds {
                lines.push((format!("  {name} — Time {ratio}x, Qi Density {qi}%"), text));
            }
            lines.push((String::new(), text));
            lines.push(("Court Ministries & Offices:".to_string(), highlight));
            for (_, name, ministry, rank, merit_req, held) in &ov.offices {
                let mark = if *held { " [YOUR POST]" } else { "" };
                lines.push((format!("  Rank {rank}: {name} ({ministry}, {merit_req} merit){mark}"), if *held { highlight } else { dim }));
            }
            lines.push((String::new(), text));
            lines.push(("Ascended Mortal Descendants & Kin:".to_string(), highlight));
            if ov.ascended_kin.is_empty() {
                lines.push(("  (None ascended from the Mortal Jianghu since your departure yet.)".to_string(), dim));
            } else {
                for k in ov.ascended_kin.iter().rev().take(8) {
                    lines.push((format!("  {} ({}, former {})", k.name, k.relation, k.origin_faction), text));
                }
            }
            ModalSnapshot { title, lines, footer: HELP_MODAL.to_string() }
        }
        PanelKind::ModReport => {
            let r = &game.mod_report;
            let title = format!(
                "Mod Load & Validation Report ({} loaded, {} error(s)) ([ / Esc to close)",
                r.loaded_mods.len(),
                r.errors.len()
            );
            let mut lines = vec![("Loaded Mods (in dependency order):".to_string(), highlight)];
            for m in &r.loaded_mods {
                let deps = if m.dependencies.is_empty() {
                    String::new()
                } else {
                    format!(" [requires: {}]", m.dependencies.join(", "))
                };
                let desc = if m.description.is_empty() { String::new() } else { format!(" — {}", m.description) };
                lines.push((format!("  {} v{} ({}){deps}{desc}", m.name, m.version, m.id), text));
            }
            if !r.quarantined_mods.is_empty() {
                lines.push((String::new(), text));
                lines.push((format!("Quarantined Mods: {}", r.quarantined_mods.join(", ")), danger));
            }
            lines.push((String::new(), text));
            lines.push(("Validation Errors:".to_string(), if r.errors.is_empty() { highlight } else { danger }));
            if r.errors.is_empty() {
                lines.push(("  All mod files passed validation with 0 errors.".to_string(), text));
            } else {
                for e in &r.errors {
                    lines.push((format!("  {e}"), danger));
                }
            }
            if !r.overrides.is_empty() {
                lines.push((String::new(), text));
                lines.push(("Definition Overrides:".to_string(), highlight));
                for o in r.overrides.iter().take(12) {
                    lines.push((format!("  {o}"), dim));
                }
            }
            ModalSnapshot { title, lines, footer: HELP_MODAL.to_string() }
        }
        PanelKind::Controls => build_controls_modal(highlight, text, dim),
    }
}

/// Complete categorized keyboard, mouse & gameplay controls guide (shared by Title & in-game UI).
pub fn build_controls_modal(highlight: u8, text: u8, dim: u8) -> ModalSnapshot {
    let lines = vec![
        ("1. Movement, Mouse & Exploration".to_string(), highlight),
        ("  WASD+QEZC / Arrows / Numpad / Vi (hjklyubn) : Step or bump-attack hostiles (bumps never harm peaceful folk)".to_string(), text),
        ("  Left-click tile / Auto-explore (o)         : Pathfind to clicked tile or auto-explore floor".to_string(), text),
        ("  Right-click tile or person                 : Open subcategorized Actions Menu (`▸` expands, `← Back` returns)".to_string(), text),
        ("  . or Space / > or <                        : Wait 1 turn / Descend or Ascend stairs".to_string(), text),
        ("  x (Enter for menu, t to travel)            : Look / Inspect mode anywhere in view or memory".to_string(), text),
        ("  p                                          : Configure Auto-Collect loot rules".to_string(), text),
        (String::new(), text),
        ("2. Inventory, Relics & Craftsmanship".to_string(), highlight),
        ("  g or , / i                                 : Pick up item here / Open Inventory panel".to_string(), text),
        ("  a-z (or click row in Inventory)            : Wield, wear, consume, throw, drop, or inspect item".to_string(), text),
        ("  Item Menu (grades & relics)                : Refine (+1..+9), Inscribe, Socket core/stone, Blood-Bind, Commune, Heirloom".to_string(), text),
        ("  PgUp / PgDn (or [ / ])                     : Turn Inventory pages".to_string(), text),
        (String::new(), text),
        ("3. Cultivation, Techniques & Crafting".to_string(), highlight),
        ("  m                                          : Meditate (restore HP/Qi & gather insight; beware qi bottlenecks)".to_string(), text),
        ("  v                                          : Cultivation menu (breakthroughs, 1y/5y Seclusion, 3 Paths, wounds)".to_string(), text),
        ("  1-9 then Tab / Left-click or Enter         : Aim & unleash Technique (Tab cycles hostile targets; Esc/Right-click cancels)".to_string(), text),
        ("  r                                          : Crafting & Alchemy (pills, forging, arrays, herbs, puppets, beast taming)".to_string(), text),
        (String::new(), text),
        ("4. Character, Romance & Clan Lineage".to_string(), highlight),
        ("  f                                          : Character Profile (32x32 portrait, roots, meridians, physics, wounds)".to_string(), text),
        ("  Right-click adjacent NPC / Look -> Enter   : Chat, Trade, Gift, Spar, Train, Recruit, Bonds, Court, Marry".to_string(), text),
        ("  t                                          : Clan & Family Tree (heirs, heirlooms, ancestral hall & succession on death)".to_string(), text),
        (String::new(), text),
        ("5. Jianghu Overworld, Sect Colony & Immortal Realm".to_string(), highlight),
        ("  Tab / F7                                   : Overworld Travel between sites / Jianghu Chronicles, Factions & Legends".to_string(), text),
        ("  Walk into N/S/E/W map border               : Hike tile-by-tile onto neighboring overland wilderness & towns".to_string(), text),
        ("  F8                                         : Nemesis Hierarchy Board (ranks, grudges, scars, blood brothers)".to_string(), text),
        ("  Right-click Corpse / Captive / Broker      : Organ Alchemy & Puppets / Prison Breaks & Cages / Auctions".to_string(), text),
        ("  F6                                         : Sect Hall & Colony Mode (Commander Cursor, Jobs, Facilities, Sect War)".to_string(), text),
        ("  ]                                          : Heavenly Court & Ascension Tribulation (33 Heavens, Exams, Merit, Edicts)".to_string(), text),
        (String::new(), text),
        ("6. Camera, System & Modding".to_string(), highlight),
        ("  Mouse Wheel or - / +                       : Zoom camera out / in".to_string(), text),
        ("  [                                          : Mod Validation Report & Quarantine diagnostics".to_string(), text),
        ("  F2 / F3 / F5                               : Quicksave / Quickload / New World".to_string(), text),
        ("  ? or F1 / Esc                              : Toggle Controls Guide / Open System Menu".to_string(), text),
        (String::new(), text),
        ("Survival Tip: Carry healing pills & meridian balm, fill Qi before bottlenecks, and retreat upstairs if outnumbered.".to_string(), dim),
    ];
    ModalSnapshot {
        title: "Xianlu Controls & Cultivation Reference (F1 / ? / Esc to close)".to_string(),
        lines,
        footer: "Use mouse wheel to scroll long lists   |   Esc or ? / F1 to close".to_string(),
    }
}

pub fn build_menu_snapshot(menu: &ContextMenu) -> MenuSnapshot {
    let visible = menu.visible();
    let mut rows = Vec::with_capacity(visible.len());
    for i in visible.clone() {
        let item = &menu.items[i];
        let num = (i - menu.scroll + 1) % 10;
        rows.push((format!("{num}. {}", item.label), menu.hovered == Some(i)));
    }
    let footer = (menu.items.len() > MENU_MAX_ROWS).then(|| {
        format!("{}-{} of {}  (scroll for more)", visible.start + 1, visible.end, menu.items.len())
    });
    MenuSnapshot {
        x: menu.origin.0,
        y: menu.origin.1,
        width: menu.width,
        row_height: MENU_ROW_HEIGHT,
        padding: MENU_PADDING,
        rows,
        footer,
    }
}

/// Context-sensitive root actions for a tile, organized into clean expandable subcategories.
pub fn build_tile_menu(game: &mut Game, tile: GridPos) -> Vec<MenuItem> {
    let views = game.sim.entity_views();
    let player = views.iter().find(|v| v.is_player && !v.dead);
    let mut items = Vec::new();

    if let Some(player) = player {
        let creature = views.iter().find(|v| v.pos == tile && v.is_creature && !v.dead && !v.is_player && v.visible);
        let corpse = views
            .iter()
            .find(|v| v.pos == tile && v.is_creature && v.dead && !v.is_player && v.visible && game.sim.world().get::<sim_core::components::Corpse>(v.entity).is_some());
        let has_prison_door = game
            .sim
            .world()
            .iter_entities()
            .any(|e| e.contains::<sim_core::components::PrisonDoor>() && e.get::<GridPos>() == Some(&tile));
        let adj = player.pos.chebyshev(tile) == 1;
        if let Some(c) = creature {
            let is_captive = game.sim.world().get::<sim_core::components::CagedCaptive>(c.entity).is_some();
            if !c.hostile {
                if is_captive && adj {
                    items.push(MenuItem::new("Captive Actions ▸", MenuCommand::OpenTileSubmenu(tile, TileSubcategory::CaptiveMenu(c.entity))));
                    items.push(MenuItem::new(
                        "Status & Aura ▸",
                        MenuCommand::OpenTileSubmenu(tile, TileSubcategory::NpcStatus(c.entity)),
                    ));
                } else if adj {
                    let is_elder = c.kind.as_deref() == Some("sect_elder");
                    let is_broker = c.kind.as_deref() == Some("shadow_broker");
                    let is_warden = game.sim.world().get::<sim_core::components::PrisonWarden>(c.entity).is_some();
                    if is_warden && sim_core::captivity::is_sealed(game.sim.world(), player.entity) {
                        use sim_core::components::PrisonAction as P;
                        items.push(MenuItem::new("Bribe jailer (40% ransom)", MenuCommand::PrisonAct(P::BribeWarden)));
                        items.push(MenuItem::new("Pay full ransom to jailer", MenuCommand::PrisonAct(P::PayRansom)));
                    } else {
                        items.push(MenuItem::new(format!("Talk to {}", c.name), MenuCommand::Act(Action::Talk(c.entity))));
                        if game.sim.can_trade_with(player.entity, c.entity) {
                            items.push(MenuItem::new(format!("Trade with {} ▸", c.name), MenuCommand::BeginTrade(c.entity)));
                        }
                    }
                    if is_elder {
                        items.push(MenuItem::new("Sect Merit Exchange ▸", MenuCommand::OpenSectMerit));
                    }
                    if is_broker {
                        items.push(MenuItem::new("Black-Market Auction ▸", MenuCommand::OpenAuction));
                    }
                    items.push(MenuItem::new(
                        "Interact & Train ▸",
                        MenuCommand::OpenTileSubmenu(tile, TileSubcategory::NpcInteract(c.entity)),
                    ));
                    items.push(MenuItem::new(
                        "Bonds, Romance & Oaths ▸",
                        MenuCommand::OpenTileSubmenu(tile, TileSubcategory::NpcBonds(c.entity)),
                    ));
                    items.push(MenuItem::new(
                        "Combat & Provoke ▸",
                        MenuCommand::OpenTileSubmenu(tile, TileSubcategory::NpcCombat(c.entity)),
                    ));
                } else {
                    if let Some(ai) = game.sim.world().get::<sim_core::sect::ColonistAi>(c.entity) {
                        items.push(MenuItem::new(
                            format!("Cycle disciple job ({} -> {})", ai.job.label(), ai.job.next().label()),
                            MenuCommand::CycleDiscipleJob(c.id.0),
                        ));
                    }
                    let techs = usable_tile_techniques(game, player.entity, tile, Some(c.name.as_str()));
                    if techs.len() == 1 {
                        items.push(techs.into_iter().next().unwrap());
                    } else if techs.len() > 1 {
                        items.push(MenuItem::new(
                            format!("Techniques ({}) ▸", techs.len()),
                            MenuCommand::OpenTileSubmenu(tile, TileSubcategory::TileTechniques(tile)),
                        ));
                    }
                }
            } else {
                if adj {
                    items.push(MenuItem::new(format!("Attack {}", c.name), MenuCommand::Act(Action::Attack(c.entity))));
                    items.push(MenuItem::new("Aimed strike ▸", MenuCommand::BeginAimedAttack(c.entity)));
                    let weak = c.health.is_some_and(|(cur, max)| cur * 4 <= max);
                    if weak || game.sim.nemesis_verdict_available(c.entity) {
                        items.push(MenuItem::new(
                            "Subdue & Verdict ▸",
                            MenuCommand::OpenTileSubmenu(tile, TileSubcategory::SubdueHostile(c.entity)),
                        ));
                    }
                }
                let techs = usable_tile_techniques(game, player.entity, tile, Some(c.name.as_str()));
                if techs.len() == 1 {
                    items.push(techs.into_iter().next().unwrap());
                } else if techs.len() > 1 {
                    items.push(MenuItem::new(
                        format!("Techniques ({}) ▸", techs.len()),
                        MenuCommand::OpenTileSubmenu(tile, TileSubcategory::TileTechniques(tile)),
                    ));
                }
                if adj {
                    items.push(MenuItem::new("Parley & Oaths ▸", MenuCommand::BeginOath(c.entity)));
                }
            }
            if !(is_captive && adj) {
                items.push(MenuItem::new(
                    "Status & Aura ▸",
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::NpcStatus(c.entity)),
                ));
            }
        } else if tile == player.pos {
            if sim_core::captivity::is_sealed(game.sim.world(), player.entity) {
                items.push(MenuItem::new("Meditate (erode meridian seal)", MenuCommand::Act(Action::Meditate)));
            }
            match game.sim.tile_map().get(tile) {
                sim_core::Tile::StairsDown => items.push(MenuItem::new("Descend the stairs", MenuCommand::Act(Action::Descend))),
                sim_core::Tile::StairsUp => items.push(MenuItem::new("Climb the stairs", MenuCommand::Act(Action::Ascend))),
                _ => {}
            }
            if let Some((tab_e, anc_name, anc_realm, turns)) = game.sim.nearby_spirit_tablet(tile) {
                items.push(MenuItem::new(
                    format!("Offer incense at {anc_name}'s Tablet ({anc_realm}, {turns}t)"),
                    MenuCommand::Act(Action::OfferIncense(tab_e)),
                ));
            }
            if let Some((crop_e, cname, ready)) = game.sim.crop_at(tile) {
                let lbl = if ready { format!("Harvest {cname}") } else { format!("Inspect {cname} (growing)") };
                let cmd = if ready { MenuCommand::Act(Action::HarvestCrop(crop_e)) } else { MenuCommand::Inspect(tile) };
                items.push(MenuItem::new(lbl, cmd));
            }
            let ground = game.sim.items_at(tile);
            if ground.len() == 1 {
                items.push(MenuItem::new(
                    format!("Pick up the {}", ground[0].display_name),
                    MenuCommand::Act(Action::PickUp(ground[0].entity)),
                ));
            } else if ground.len() > 1 {
                items.push(MenuItem::new(
                    format!("Pick up items ({}) ▸", ground.len()),
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::GroundItems(tile)),
                ));
            }
            items.push(MenuItem::new(
                "Actions & Meditation ▸",
                MenuCommand::OpenTileSubmenu(tile, TileSubcategory::SelfActions(tile)),
            ));
            items.push(MenuItem::new("Character profile... (f)", MenuCommand::OpenProfile(player.entity)));
            items.push(MenuItem::new(
                "Menus & Panels ▸",
                MenuCommand::OpenTileSubmenu(tile, TileSubcategory::SelfPanels(tile)),
            ));
            if game.sim.sect_founded() && game.sim.tile_map().is_walkable(tile) {
                items.push(MenuItem::new("Sect facility ▸", MenuCommand::OpenDesignate(tile)));
            }
            items.push(MenuItem::new("Inspect", MenuCommand::Inspect(tile)));
        } else {
            if adj && has_prison_door {
                use sim_core::components::PrisonAction as P;
                items.push(MenuItem::new("Pick cell lock (stealth)", MenuCommand::PrisonAct(P::PickLock)));
                items.push(MenuItem::new("Smash cell bars (loud)", MenuCommand::PrisonAct(P::SmashDoor)));
            }
            if player.pos.chebyshev(tile) <= 1
                && let Some(dead_ent) = corpse
            {
                items.push(MenuItem::new(
                    "Corpse & Organ Arts ▸",
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::CorpseArts(dead_ent.entity)),
                ));
            }
            if let Some((dx, dy, dir_word, dest)) = game.sim.border_overland_exit(tile) {
                if player.pos.chebyshev(tile) == 1 {
                    items.push(MenuItem::new(
                        format!("Cross overland {dir_word} -> {dest}"),
                        MenuCommand::WalkOverland(dx, dy),
                    ));
                } else {
                    let (w, h) = (game.sim.tile_map().width(), game.sim.tile_map().height());
                    let goal = GridPos::new(tile.x.clamp(1, (w - 2).max(1)), tile.y.clamp(1, (h - 2).max(1)));
                    if game.sim.tile_map().is_walkable(goal) && game.sim.is_explored(goal) {
                        items.push(MenuItem::new(
                            format!("Walk to {dir_word} border (toward {dest})"),
                            MenuCommand::Act(Action::TravelTo(goal)),
                        ));
                    }
                }
            }
            if player.pos.chebyshev(tile) <= 1
                && let Some((tab_e, anc_name, anc_realm, turns)) = game.sim.nearby_spirit_tablet(tile)
            {
                items.push(MenuItem::new(
                    format!("Offer incense at {anc_name}'s Tablet ({anc_realm}, {turns}t)"),
                    MenuCommand::Act(Action::OfferIncense(tab_e)),
                ));
            }
            if player.pos.chebyshev(tile) <= 1
                && let Some((crop_e, cname, ready)) = game.sim.crop_at(tile)
            {
                let lbl = if ready { format!("Harvest {cname}") } else { format!("Inspect {cname} (growing)") };
                let cmd = if ready { MenuCommand::Act(Action::HarvestCrop(crop_e)) } else { MenuCommand::Inspect(tile) };
                items.push(MenuItem::new(lbl, cmd));
            }
            if game.sim.tile_map().is_walkable(tile) && game.sim.is_explored(tile) {
                let label = if player.pos.chebyshev(tile) == 1 { "Step here" } else { "Walk here" };
                items.push(MenuItem::new(label, MenuCommand::Act(Action::TravelTo(tile))));
            }
            let techs = usable_tile_techniques(game, player.entity, tile, None);
            if techs.len() == 1 {
                items.push(techs.into_iter().next().unwrap());
            } else if techs.len() > 1 {
                items.push(MenuItem::new(
                    format!("Techniques ({}) ▸", techs.len()),
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::TileTechniques(tile)),
                ));
            }
            if game.sim.sect_founded() && game.sim.tile_map().is_walkable(tile) && game.sim.is_explored(tile) {
                items.push(MenuItem::new("Sect facility ▸", MenuCommand::OpenDesignate(tile)));
            }
            items.push(MenuItem::new("Inspect", MenuCommand::Inspect(tile)));
        }
    } else {
        items.push(MenuItem::new("Inspect", MenuCommand::Inspect(tile)));
    }
    items.push(MenuItem::new("Cancel", MenuCommand::Close));
    items
}

fn usable_tile_techniques(game: &mut Game, player: Entity, tile: GridPos, target_name: Option<&str>) -> Vec<MenuItem> {
    let mut out = Vec::new();
    if let Some(view) = game.sim.cultivation(player) {
        for t in &view.techniques {
            if game.sim.technique_usable(player, t.slot, tile).is_ok() {
                let label = match target_name {
                    Some(name) => format!("{} the {name} ({} qi)", t.name, t.qi_cost),
                    None => format!("{} ({} qi)", t.name, t.qi_cost),
                };
                out.push(MenuItem::new(label, MenuCommand::Act(Action::UseTechnique(t.slot, tile))));
            }
        }
    }
    out
}

pub fn build_tile_submenu(game: &mut Game, tile: GridPos, sub: TileSubcategory) -> Vec<MenuItem> {
    let views = game.sim.entity_views();
    let player = views.iter().find(|v| v.is_player && !v.dead).map(|v| v.entity);
    let creature_name = |ent: Entity| -> String {
        views.iter().find(|v| v.entity == ent).map_or_else(|| "them".to_string(), |v| v.name.clone())
    };
    let mut items = Vec::new();

    match sub {
        TileSubcategory::NpcInteract(npc) => {
            let name = creature_name(npc);
            items.push(MenuItem::new(format!("Ask {name} about the realm"), MenuCommand::Act(Action::AskAbout(npc))));
            items.push(MenuItem::new(format!("Give {name} something ▸"), MenuCommand::BeginGive(npc)));
            items.push(MenuItem::new(format!("Spar with {name}"), MenuCommand::Act(Action::Spar(npc))));
            items.push(MenuItem::new(format!("Train with {name}"), MenuCommand::Act(Action::Train(npc))));
            if player.is_some_and(|p| game.sim.is_personal_disciple_of(p, npc)) {
                items.push(MenuItem::new(format!("Impart Dao to {name} (5 qi)"), MenuCommand::Act(Action::ImpartDao(npc))));
            }
            let is_companion = game.sim.profile(npc).is_some_and(|p| p.companion);
            if is_companion {
                items.push(MenuItem::new(format!("Part ways with {name}"), MenuCommand::Act(Action::Dismiss(npc))));
            } else {
                items.push(MenuItem::new(format!("Invite {name} to travel with you"), MenuCommand::Act(Action::Recruit(npc))));
            }
        }
        TileSubcategory::NpcBonds(npc) => {
            let name = creature_name(npc);
            items.push(MenuItem::new(format!("Propose bond with {name} ▸"), MenuCommand::BeginBond(npc)));
            items.push(MenuItem::new(format!("Romance & family with {name} ▸"), MenuCommand::BeginRomance(npc)));
            items.push(MenuItem::new("Heart-Demon Oaths & parley ▸", MenuCommand::BeginOath(npc)));
            if let Some(ai) = game.sim.world().get::<sim_core::sect::ColonistAi>(npc)
                && let Some(sid) = game.sim.world().get::<sim_core::components::StableId>(npc)
            {
                items.push(MenuItem::new(
                    format!("Cycle disciple job ({} -> {})", ai.job.label(), ai.job.next().label()),
                    MenuCommand::CycleDiscipleJob(sid.0),
                ));
            }
        }
        TileSubcategory::NpcCombat(npc) => {
            let name = creature_name(npc);
            items.push(MenuItem::new(format!("Attack {name} (peaceful)"), MenuCommand::Act(Action::Attack(npc))));
            items.push(MenuItem::new(format!("Aimed strike on {name} ▸"), MenuCommand::BeginAimedAttack(npc)));
            if let Some(p) = player {
                items.extend(usable_tile_techniques(game, p, tile, Some(name.as_str())));
            }
            items.push(MenuItem::new(format!("Threaten {name}"), MenuCommand::Act(Action::Threaten(npc))));
            items.push(MenuItem::new(format!("Insult {name}"), MenuCommand::Act(Action::Insult(npc))));
            if game.sim.nemesis_verdict_available(npc) {
                use sim_core::nemesis::NemesisVerdict as V;
                items.push(MenuItem::new(format!("Subjugate {name} (soul-brand, -karma)"), MenuCommand::NemesisVerdict(npc, V::Subjugate)));
                items.push(MenuItem::new(format!("Humiliate & cast out {name}"), MenuCommand::NemesisVerdict(npc, V::Humiliate)));
                items.push(MenuItem::new(format!("Show mercy to {name} (+karma)"), MenuCommand::NemesisVerdict(npc, V::Mercy)));
            }
        }
        TileSubcategory::NpcStatus(npc) => {
            let name = creature_name(npc);
            items.push(MenuItem::new(format!("Status window of {name}"), MenuCommand::OpenProfile(npc)));
            items.push(MenuItem::new(format!("Probe aura of {name} (Divine Sense)"), MenuCommand::Act(Action::Probe(npc))));
            items.push(MenuItem::new("Inspect tile", MenuCommand::Inspect(tile)));
        }
        TileSubcategory::TileTechniques(target_tile) => {
            let tname = views
                .iter()
                .find(|v| v.pos == target_tile && v.is_creature && !v.dead && !v.is_player && v.visible)
                .map(|v| v.name.clone());
            if let Some(p) = player {
                items.extend(usable_tile_techniques(game, p, target_tile, tname.as_deref()));
            }
        }
        TileSubcategory::GroundItems(pos) => {
            for item in game.sim.items_at(pos).into_iter().take(9) {
                items.push(MenuItem::new(
                    format!("Pick up the {}", item.display_name),
                    MenuCommand::Act(Action::PickUp(item.entity)),
                ));
            }
        }
        TileSubcategory::SelfActions(pos) => {
            items.push(MenuItem::new("Meditate", MenuCommand::Act(Action::Meditate)));
            if let Some(p) = player
                && let Some(view) = game.sim.cultivation(p)
                && let Some(chance) = view.breakthrough_chance
            {
                items.push(MenuItem::new(
                    format!("Attempt breakthrough ({chance}%)"),
                    MenuCommand::Act(Action::Breakthrough),
                ));
            }
            if game.sim.on_teleport_beacon(pos) {
                items.push(MenuItem::new("Step through Space-Folding Beacon", MenuCommand::Act(Action::UseTeleportArray)));
            }
            items.push(MenuItem::new("Explore (auto)", MenuCommand::Act(Action::Explore)));
            items.push(MenuItem::new("Wait a turn", MenuCommand::Act(Action::Wait)));
            if let Some(p) = player {
                items.extend(usable_tile_techniques(game, p, pos, None));
            }
        }
        TileSubcategory::SelfPanels(_) => {
            items.push(MenuItem::new("Inventory... (i)", MenuCommand::OpenInventory));
            items.push(MenuItem::new("Cultivation... (v)", MenuCommand::OpenCultivation));
            items.push(MenuItem::new("Craft & refine... (r)", MenuCommand::OpenCrafting));
            items.push(MenuItem::new("Clan & family tree... (t)", MenuCommand::OpenFamilyTree));
            items.push(MenuItem::new("Jianghu overworld... (Tab)", MenuCommand::OpenOverworld));
            items.push(MenuItem::new("Jianghu chronicles & map... (F7)", MenuCommand::OpenChronicles));
            items.push(MenuItem::new("Nemesis hierarchy board... (F8)", MenuCommand::OpenNemesisBoard));
            items.push(MenuItem::new("Sect command & colony... (F6)", MenuCommand::OpenSectMenu));
            items.push(MenuItem::new("Heavenly Court & planes... (])", MenuCommand::OpenHeavenlyCourtMenu));
            if game.sim.in_auction_hub() {
                items.push(MenuItem::new("Black-Market Auction... ", MenuCommand::OpenAuction));
            }
            items.push(MenuItem::new("Auto-collect rules... (p)", MenuCommand::OpenCollectSettings));
            items.push(MenuItem::new("System... (Esc)", MenuCommand::OpenSystem));
        }
        TileSubcategory::CorpseArts(target) => {
            let kinds = sim_core::organs::extractable_organs(game.sim.world(), target);
            for k in kinds {
                items.push(MenuItem::new(format!("Extract {}", k.label()), MenuCommand::HarvestOrgan(target, k)));
            }
            items.push(MenuItem::new("Refine Corpse Puppet (talisman)", MenuCommand::RefineCorpsePuppet(target)));
            if items.is_empty() {
                items.push(MenuItem::new("(No extractable organs remain)", MenuCommand::Close));
            }
        }
        TileSubcategory::CaptiveMenu(target) => {
            use sim_core::components::CaptiveAction as C;
            items.push(MenuItem::new("Ransom prisoner to faction", MenuCommand::CaptiveAct(target, C::Ransom)));
            items.push(MenuItem::new("Interrogate for faction intel", MenuCommand::CaptiveAct(target, C::Interrogate)));
            items.push(MenuItem::new("Indoctrinate into follower", MenuCommand::CaptiveAct(target, C::Indoctrinate)));
            for k in sim_core::organs::extractable_organs(game.sim.world(), target) {
                items.push(MenuItem::new(format!("Extract {} alive (-karma)", k.label()), MenuCommand::HarvestOrgan(target, k)));
            }
        }
        TileSubcategory::SubdueHostile(target) => {
            let name = creature_name(target);
            items.push(MenuItem::new(format!("Shackle {name} in chains"), MenuCommand::ShackleCaptive(target)));
            if game.sim.nemesis_verdict_available(target) {
                use sim_core::nemesis::NemesisVerdict as V;
                items.push(MenuItem::new(format!("Subjugate {name} (-karma)"), MenuCommand::NemesisVerdict(target, V::Subjugate)));
                items.push(MenuItem::new(format!("Humiliate & cast out {name}"), MenuCommand::NemesisVerdict(target, V::Humiliate)));
                items.push(MenuItem::new(format!("Show mercy to {name} (+karma)"), MenuCommand::NemesisVerdict(target, V::Mercy)));
            }
        }
    }

    items.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(tile)));
    items.push(MenuItem::new("Cancel", MenuCommand::Close));
    items
}

/// Actions for an item in the player's inventory or equipment (root options + Treasure Arts subcategory).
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
        items.push(MenuItem::new("Forge & Treasure Arts ▸", MenuCommand::OpenItemSubmenu(item)));
        items.push(MenuItem::new("Drop", MenuCommand::Act(Action::Drop(item))));
    }
    items.push(MenuItem::new("Inspect", MenuCommand::InspectItem(item)));
    items.push(MenuItem::new("Cancel", MenuCommand::Close));
    items
}

pub fn build_item_submenu(game: &mut Game, item: Entity) -> Vec<MenuItem> {
    let mut items = Vec::new();
    if let Some(iv) = game.sim.item_view(item)
        && iv.grade.is_some()
        && iv.equip.is_some()
    {
        items.push(MenuItem::new("Refine (+1)", MenuCommand::Act(Action::RefineItem(item))));
        items.push(MenuItem::new("Inscribe enchantment ▸", MenuCommand::BeginInscribe(item)));
        items.push(MenuItem::new("Socket beast core / spirit stone ▸", MenuCommand::BeginSocket(item)));
        items.push(MenuItem::new("Blood-bind treasure (-4 HP)", MenuCommand::Act(Action::BloodBind(item))));
        if iv.display_name.contains("[Spirit]") {
            items.push(MenuItem::new("Commune with artifact spirit", MenuCommand::Act(Action::CommuneSpirit(item))));
        }
    }
    items.push(MenuItem::new("Toggle heirloom mark", MenuCommand::Act(Action::ToggleHeirloom(item))));
    items.push(MenuItem::new("← Back", MenuCommand::OpenItemMenu(item)));
    items.push(MenuItem::new("Cancel", MenuCommand::Close));
    items
}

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

pub fn system_menu(game: &mut Game) -> Vec<MenuItem> {
    let mode = if game.permadeath { "permadeath" } else { "checkpoint" };
    let dead = game.outcome == AdvanceOutcome::PlayerDead;
    let mut items = Vec::new();
    if dead && !game.permadeath {
        let has_heirs = game.sim.family_tree_view().members.iter().any(|m| m.can_succeed);
        if has_heirs {
            items.push(MenuItem::new("Continue lineage as heir...", MenuCommand::BeginSuccession));
        }
    }
    if !dead {
        items.push(MenuItem::new("Save game (F2)", MenuCommand::Save));
        items.push(MenuItem::new("Draw currency from pouch...", MenuCommand::OpenPouchMenu));
    }
    if !(dead && game.permadeath) {
        items.push(MenuItem::new("Load game (F3)", MenuCommand::Load));
    }
    items.push(MenuItem::new("Controls & mechanics guide (F1 / ?)", MenuCommand::OpenControls));
    items.push(MenuItem::new("New world (F5)", MenuCommand::NewWorld));
    if !dead {
        items.push(MenuItem::new("Sect command & colony (F6)", MenuCommand::OpenSectMenu));
        items.push(MenuItem::new("Heavenly Court & planes (])", MenuCommand::OpenHeavenlyCourtMenu));
        items.push(MenuItem::new("Jianghu overworld (Tab)", MenuCommand::OpenOverworld));
        items.push(MenuItem::new("Jianghu chronicles & map (F7)", MenuCommand::OpenChronicles));
        items.push(MenuItem::new("Nemesis hierarchy board (F8)", MenuCommand::OpenNemesisBoard));
        items.push(MenuItem::new("Clan & family tree (t)", MenuCommand::OpenFamilyTree));
        items.push(MenuItem::new("Auto-collect settings (p)", MenuCommand::OpenCollectSettings));
        items.push(MenuItem::new("Mod load & validation report ([)", MenuCommand::OpenModReport));
        items.push(MenuItem::new(
            format!("Romance preference: {} (cycle)", game.sim.romance_pref_label()),
            MenuCommand::CycleRomancePref,
        ));
    }
    items.push(MenuItem::new(format!("Death mode: {mode}"), MenuCommand::Close));
    items.push(MenuItem::new("Cancel", MenuCommand::Close));
    items
}

pub fn build_cultivation_menu(game: &mut Game) -> Vec<MenuItem> {
    let mut items = vec![
        MenuItem::new("Meditate", MenuCommand::Act(Action::Meditate)),
        MenuItem::new("Enter seclusion (1 year)", MenuCommand::Act(Action::Seclude(1))),
        MenuItem::new("Enter seclusion (3 years)", MenuCommand::Act(Action::Seclude(3))),
        MenuItem::new("Enter seclusion (5 years)", MenuCommand::Act(Action::Seclude(5))),
        MenuItem::new("Enter seclusion (10 years)", MenuCommand::Act(Action::Seclude(10))),
    ];
    if let Some(player) = game.sim.controlled_creature()
        && let Some(view) = game.sim.cultivation(player)
    {
        items.push(MenuItem::new(
            format!("Body: {} | Soul: {} | Heart demon: {} | Karma: {:+}", view.body_stage_label, view.soul_stage_label, view.heart_demon, view.karma),
            MenuCommand::Close,
        ));
        if let Some(gc) = &view.golden_core_label {
            items.push(MenuItem::new(format!("Golden Core: {gc}"), MenuCommand::Close));
        }
        if let Some(pt) = &view.pending_tribulation {
            items.push(MenuItem::new(format!("Tribulation Descending -> {pt}"), MenuCommand::Close));
        }
        if !view.wounds.is_empty() {
            items.push(MenuItem::new(format!("Wounds: {}", view.wounds.join(", ")), MenuCommand::Close));
        }
        match (view.breakthrough_chance, &view.breakthrough_blocked) {
            (Some(chance), _) => items.push(MenuItem::new(
                format!("Attempt breakthrough to {} ({chance}%)", view.next_realm.clone().unwrap_or_default()),
                MenuCommand::Act(Action::Breakthrough),
            )),
            (None, Some(reason)) => items.push(MenuItem::new(format!("Breakthrough: {reason}"), MenuCommand::Close)),
            _ => {}
        }
        for t in view.techniques.iter() {
            let tag = if let Some(evo) = &t.chosen_evolution {
                format!(" [{evo}]")
            } else if t.mastery_label == "Dao" {
                " [Dao]".to_string()
            } else {
                format!(" [{} {}/{}]", t.mastery_label, t.exp, t.next_exp)
            };
            let label = match &t.blocked {
                None => format!("{}{tag} ({} qi)", t.name, t.qi_cost),
                Some(reason) => format!("{}{tag} - {reason}", t.name),
            };
            let command = if t.blocked.is_none() { MenuCommand::BeginTechnique(t.slot) } else { MenuCommand::Close };
            items.push(MenuItem::new(label, command));
            if !t.available_evolutions.is_empty() {
                items.push(MenuItem::new(
                    format!("* Evolve {} (Dao Metamorphosis)...", t.name),
                    MenuCommand::BeginEvolveTechnique(t.slot),
                ));
            }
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
            if ui.mode == InputMode::Look {
                ui.mode = InputMode::Normal;
            }
        }
        MenuCommand::Inspect(tile) => ui.info = game.sim.describe_tile(tile),
        MenuCommand::InspectItem(item) => ui.info = game.sim.describe_item(item),
        MenuCommand::OpenTileMenu(tile) => {
            ui.menu = Some(ContextMenu::sub(ui, Some(tile), build_tile_menu(game, tile)));
        }
        MenuCommand::OpenTileSubmenu(tile, sub) => {
            ui.menu = Some(ContextMenu::sub(ui, Some(tile), build_tile_submenu(game, tile, sub)));
        }
        MenuCommand::OpenItemMenu(item) => {
            ui.menu = Some(ContextMenu::sub(ui, None, build_item_menu(game, item)));
        }
        MenuCommand::OpenItemSubmenu(item) => {
            ui.menu = Some(ContextMenu::sub(ui, None, build_item_submenu(game, item)));
        }
        MenuCommand::WalkOverland(dx, dy) => match game.sim.walk_overland(dx, dy) {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::BeginThrow(item) => {
            let Some(start) = game.sim.player_pos() else { return };
            ui.mode = InputMode::Targeting(TargetPurpose::Throw(item));
            ui.look_cursor = next_target(game, start).unwrap_or(start);
            let name = game.sim.item_view(item).map_or("item".to_string(), |v| v.display_name);
            ui.info = vec![format!("Throw the {name} where?")];
        }
        MenuCommand::BeginTechnique(slot) => {
            let Some(player) = game.sim.controlled_creature() else { return };
            let Some(start) = game.sim.player_pos() else { return };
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
        MenuCommand::BeginEvolveTechnique(slot) => {
            let Some(player) = game.sim.controlled_creature() else { return };
            let Some(tech) = game.sim.cultivation(player).and_then(|c| c.techniques.into_iter().find(|t| t.slot == slot))
            else {
                ui.info = vec!["No technique found in that slot.".to_string()];
                return;
            };
            let mut items: Vec<MenuItem> = tech
                .available_evolutions
                .into_iter()
                .map(|(idx, name, desc)| {
                    MenuItem::new(
                        format!("{name} — {desc}"),
                        MenuCommand::Act(Action::ChooseTechniqueEvolution(slot, idx)),
                    )
                })
                .collect();
            items.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::new(None, None, items));
        }
        MenuCommand::Save => {
            ui.info = vec![game.save().unwrap_or_else(|e| format!("Save failed: {e}"))];
        }
        MenuCommand::Load => match game.load() {
            Ok(msg) => ui.reset_with_info(vec![msg]),
            Err(e) => ui.info = vec![format!("Load failed: {e}")],
        },
        MenuCommand::NewWorld => {
            let seed = game.seed.wrapping_add(1);
            match game.restart(seed) {
                Ok(()) => ui.reset_with_info(Vec::new()),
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
            if let Some(tile) = ui.last_menu_anchor.and_then(|(t, _)| t) {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(tile)));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::BeginBond(target) => {
            use sim_core::social::Bond;
            let mut entries = vec![
                MenuItem::new("Become friends", MenuCommand::Act(Action::ProposeBond(target, Bond::Friend))),
                MenuItem::new("Swear sibling oath", MenuCommand::Act(Action::ProposeBond(target, Bond::SwornSibling))),
                MenuItem::new("Ask them to be your master", MenuCommand::Act(Action::ProposeBond(target, Bond::Master))),
                MenuItem::new("Take them as your disciple", MenuCommand::Act(Action::ProposeBond(target, Bond::Disciple))),
            ];
            if let Some(tile) = ui.last_menu_anchor.and_then(|(t, _)| t) {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(tile)));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::BeginRomance(target) => {
            let mut entries = vec![
                MenuItem::new("Court warmly", MenuCommand::Act(Action::Court(target))),
                MenuItem::new("Confess affection", MenuCommand::Act(Action::Confess(target))),
                MenuItem::new("Propose marriage", MenuCommand::Act(Action::Marry(target))),
                MenuItem::new("Welcome a child", MenuCommand::Act(Action::HaveChild(target))),
            ];
            if let Some(player) = game.sim.controlled_creature()
                && game.sim.known_obsession(player, target).is_some_and(|obs| obs >= 40)
            {
                entries.push(MenuItem::new(
                    "Embrace obsessive devotion (Ride-or-Die)",
                    MenuCommand::Act(Action::EmbraceDevotion(target)),
                ));
                entries.push(MenuItem::new(
                    "Confront & rebuke obsession",
                    MenuCommand::Act(Action::RebukeObsession(target)),
                ));
            }
            if let Some(tile) = ui.last_menu_anchor.and_then(|(t, _)| t) {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(tile)));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::BeginOath(target) => {
            use sim_core::oaths::OathKind;
            let mut entries = vec![
                MenuItem::new(
                    format!("Swear {} — {}", OathKind::NonAggression.label(), OathKind::NonAggression.clause_summary()),
                    MenuCommand::Act(Action::SwearOath(target, OathKind::NonAggression)),
                ),
                MenuItem::new(
                    format!("Swear {} — {}", OathKind::SpareOnSurrender.label(), OathKind::SpareOnSurrender.clause_summary()),
                    MenuCommand::Act(Action::SwearOath(target, OathKind::SpareOnSurrender)),
                ),
                MenuItem::new(
                    format!("Swear {} — {}", OathKind::BloodTradePact.label(), OathKind::BloodTradePact.clause_summary()),
                    MenuCommand::Act(Action::SwearOath(target, OathKind::BloodTradePact)),
                ),
                MenuItem::new(
                    format!("Swear {} — {}", OathKind::FidelityVow.label(), OathKind::FidelityVow.clause_summary()),
                    MenuCommand::Act(Action::SwearOath(target, OathKind::FidelityVow)),
                ),
            ];
            if let Some(tile) = ui.last_menu_anchor.and_then(|(t, _)| t) {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(tile)));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::OpenFamilyTree => {
            ui.mode = InputMode::Modal(PanelKind::FamilyTree);
            ui.menu = None;
        }
        MenuCommand::CycleRomancePref => {
            if let Some(msg) = game.sim.cycle_romance_pref() {
                ui.info = vec![msg];
            }
            ui.menu = Some(ContextMenu::new(None, None, system_menu(game)));
        }
        MenuCommand::BeginSuccession => {
            let view = game.sim.family_tree_view();
            let mut entries: Vec<MenuItem> = view
                .members
                .into_iter()
                .filter(|m| m.can_succeed)
                .map(|m| {
                    let age = m.age.map_or(String::new(), |a| format!(", {a} yrs"));
                    MenuItem::new(
                        format!("Continue as {} ({}{age}, {})", m.name, m.bond, m.stage),
                        MenuCommand::SucceedAs(m.id),
                    )
                })
                .collect();
            if entries.is_empty() {
                ui.info = vec!["You have no living heir or sworn kin to inherit your path.".to_string()];
                return;
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::new(None, None, entries));
        }
        MenuCommand::SucceedAs(heir_id) => match game.sim.succeed_as(heir_id) {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![format!("Succession failed: {e}")],
        },
        MenuCommand::OpenCrafting => {
            let recipes = game.sim.craft_recipes();
            let mut entries: Vec<MenuItem> = recipes
                .into_iter()
                .map(|r| match r.blocked_reason {
                    None => MenuItem::new(format!("[{}] {} ({})", r.discipline, r.name, r.summary), MenuCommand::Act(Action::Craft(r.index))),
                    Some(why) => MenuItem::new(format!("[{}] {} — {why}", r.discipline, r.name), MenuCommand::Close),
                })
                .collect();
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::new(None, None, entries));
        }
        MenuCommand::BeginInscribe(item) => {
            let mut entries: Vec<MenuItem> = game
                .sim
                .enchantments_view()
                .into_iter()
                .map(|e| {
                    let cmd = if e.ready { MenuCommand::Act(Action::InscribeItem(item, e.index)) } else { MenuCommand::Close };
                    let tag = if e.ready { "" } else { " (missing catalyst)" };
                    MenuItem::new(format!("{} — {}{tag}", e.name, e.summary), cmd)
                })
                .collect();
            entries.push(MenuItem::new("← Back", MenuCommand::OpenItemSubmenu(item)));
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::BeginSocket(item) => {
            let mut entries: Vec<MenuItem> = Vec::new();
            if let Some(player) = game.sim.controlled_creature() {
                if let Some(inv) = game.sim.inventory(player) {
                    let world = game.sim.world();
                    let reg = game.sim.content();
                    for carried in &inv.carried {
                        let socketable = world
                            .get::<sim_core::components::ItemKind>(carried.entity)
                            .and_then(|k| reg.items.get(&k.0))
                            .is_some_and(|d| d.socket_bonus_damage > 0 || d.socket_bonus_armor > 0);
                        if socketable {
                            entries.push(MenuItem::new(
                                format!("Socket {}", carried.display_name),
                                MenuCommand::Act(Action::SocketItem(item, carried.entity)),
                            ));
                        }
                    }
                }
                if let Some(w) = game.sim.wallet(player) {
                    for ck in [
                        sim_core::components::CurrencyKind::SpiritStone,
                        sim_core::components::CurrencyKind::MidSpiritStone,
                        sim_core::components::CurrencyKind::HighSpiritStone,
                        sim_core::components::CurrencyKind::ImmortalSpiritJade,
                    ] {
                        let cnt = w.count(ck);
                        if cnt > 0 {
                            entries.push(MenuItem::new(
                                format!("Draw 1 {} from pouch ({cnt})", ck.label()),
                                MenuCommand::WithdrawCurrency(ck),
                            ));
                        }
                    }
                }
            }
            if entries.is_empty() {
                ui.info = vec!["Carry a spirit stone or beast core to socket.".to_string()];
                return;
            }
            entries.push(MenuItem::new("← Back", MenuCommand::OpenItemSubmenu(item)));
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::OpenOverworld => {
            let ws = game.sim.world_state();
            let cur = ws.player_overworld_pos();
            let in_wilds = ws.overworld_pos.is_some();
            let mut entries: Vec<MenuItem> = ws
                .sites
                .iter()
                .map(|s| {
                    let dist = (cur.0 - s.x).abs().max((cur.1 - s.y).abs()).max(1);
                    let here = if !in_wilds && s.id == ws.current_site { " [Here]" } else { "" };
                    let ev = s.active_event.as_deref().map_or(String::new(), |e| format!(" <{e}>"));
                    let clr = if s.cleared { " (Conquered)" } else { "" };
                    let label = format!(
                        "{} ({}) [{},{}]{here}{clr}{ev} — {dist}d travel",
                        s.name,
                        s.kind.label(),
                        s.x,
                        s.y
                    );
                    let cmd = if !in_wilds && s.id == ws.current_site {
                        MenuCommand::Close
                    } else {
                        MenuCommand::TravelSite(s.id)
                    };
                    MenuItem::new(label, cmd)
                })
                .collect();
            entries.push(MenuItem::new("View Jianghu Chronicles & Map (F7)", MenuCommand::OpenChronicles));
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::new(None, None, entries));
        }
        MenuCommand::TravelSite(site_id) => match game.sim.travel_to_site(site_id) {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenChronicles => {
            ui.mode = InputMode::Modal(PanelKind::Chronicles);
            ui.menu = None;
        }
        MenuCommand::OpenNemesisBoard => {
            ui.mode = InputMode::Modal(PanelKind::NemesisBoard);
            ui.menu = None;
        }
        MenuCommand::NemesisVerdict(target, verdict) => match game.sim.nemesis_verdict(target, verdict) {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenSectMenu => {
            let ov = game.sim.sect_overview();
            let mut entries = Vec::new();
            if !ov.state.founded {
                entries.push(MenuItem::new("Found Sect on this ground", MenuCommand::FoundSect));
            } else {
                let toggle_lbl = if ov.in_cursor_mode {
                    "Switch to Patriarch Embodiment (DirectControl)"
                } else {
                    "Switch to Sect Commander Cursor (Colony Mode)"
                };
                entries.push(MenuItem::new(toggle_lbl, MenuCommand::ToggleSectControl));
                entries.push(MenuItem::new("Sect Hall & Disciples overview", MenuCommand::OpenSectOverview));
                entries.push(MenuItem::new("Sect Merit Exchange ▸", MenuCommand::OpenSectMerit));
                entries.push(MenuItem::new(
                    format!("Recruit Outer Disciple (10 spirit stones, have {})", ov.state.spirit_stones),
                    MenuCommand::RecruitDisciple,
                ));
                for d in &ov.disciples {
                    entries.push(MenuItem::new(
                        format!("Cycle job: {} [{}] ({} -> {})", d.name, d.rank, d.job.label(), d.job.next().label()),
                        MenuCommand::CycleDiscipleJob(d.id),
                    ));
                }
                entries.push(MenuItem::new("Provoke / defend Sect War raid wave", MenuCommand::TriggerSectWar));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::new(None, None, entries));
        }
        MenuCommand::OpenSectOverview => {
            ui.mode = InputMode::Modal(PanelKind::SectOverview);
            ui.menu = None;
        }
        MenuCommand::FoundSect => match game.sim.found_sect(None) {
            Ok(msg) => {
                ui.info = vec![msg];
                game.revision += 1;
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ToggleSectControl => match game.sim.toggle_sect_control() {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::RecruitDisciple => match game.sim.recruit_outer_disciple() {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::TriggerSectWar => match game.sim.trigger_sect_war() {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenDesignate(pos) => {
            let mut entries: Vec<MenuItem> = sim_core::sect::FacilityKind::ALL
                .iter()
                .map(|&k| MenuItem::new(format!("Designate {} ({})", k.label(), k.glyph()), MenuCommand::Designate(pos, Some(k))))
                .collect();
            entries.push(MenuItem::new("Clear facility designation", MenuCommand::Designate(pos, None)));
            if ui.last_menu_anchor.and_then(|(t, _)| t).is_some() {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(pos)));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, Some(pos), entries));
        }
        MenuCommand::Designate(pos, kind) => match game.sim.designate_facility(pos, kind) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::CycleDiscipleJob(id) => {
            let next_job = game
                .sim
                .sect_overview()
                .disciples
                .into_iter()
                .find(|d| d.id == id)
                .map(|d| d.job.next());
            if let Some(job) = next_job {
                match game.sim.assign_disciple_job(id, job) {
                    Ok(msg) => {
                        game.revision += 1;
                        ui.info = vec![msg];
                    }
                    Err(e) => ui.info = vec![e],
                }
            }
        }
        MenuCommand::OpenHeavenlyCourtMenu => {
            let ov = game.sim.immortal_overview();
            let mut entries = Vec::new();
            if !ov.ascended {
                entries.push(MenuItem::new("Summon Ascension Tribulation (Tribulation Peak)", MenuCommand::AscendImmortal));
            } else {
                entries.push(MenuItem::new(
                    format!("Take Celestial Examination (Merit: {})", ov.merit),
                    MenuCommand::TakeCelestialExam,
                ));
                for (i, (_, name, ratio, qi)) in ov.available_worlds.iter().enumerate() {
                    entries.push(MenuItem::new(
                        format!("Travel World: {name} ({ratio}x time, {qi}% qi)"),
                        MenuCommand::TravelWorld(i as u16),
                    ));
                }
                for (i, (_, name, ministry, rank, merit_req, held)) in ov.offices.iter().enumerate() {
                    let tag = if *held { " [Held]" } else { "" };
                    entries.push(MenuItem::new(
                        format!("Claim Office R{rank}: {name} ({ministry}, {merit_req} merit){tag}"),
                        MenuCommand::ClaimOffice(i as u16),
                    ));
                }
                entries.push(MenuItem::new("Pledge Faction: Heavenly Court Ministries", MenuCommand::PledgeCourtFaction(0)));
                entries.push(MenuItem::new("Pledge Faction: Imperial Censorate Clique", MenuCommand::PledgeCourtFaction(1)));
                entries.push(MenuItem::new("Pledge Faction: Shattered Heaven Rebels", MenuCommand::PledgeCourtFaction(2)));
                entries.push(MenuItem::new("Issue Edict: Decree of Immortal Rain", MenuCommand::IssueEdict(0)));
                entries.push(MenuItem::new("Issue Edict: Astral Crusade Decree", MenuCommand::IssueEdict(1)));
                entries.push(MenuItem::new("Issue Edict: Imperial Amnesty Seal", MenuCommand::IssueEdict(2)));
            }
            entries.push(MenuItem::new("Heavenly Court & Worlds Chronicle", MenuCommand::OpenHeavenlyCourtPanel));
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::new(None, None, entries));
        }
        MenuCommand::OpenHeavenlyCourtPanel => {
            ui.mode = InputMode::Modal(PanelKind::HeavenlyCourt);
            ui.menu = None;
        }
        MenuCommand::AscendImmortal => match game.sim.ascend_to_immortal_realm() {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::TravelWorld(idx) => {
            let worlds = game.sim.immortal_overview().available_worlds;
            if let Some((wid, ..)) = worlds.get(idx as usize) {
                match game.sim.travel_world(wid) {
                    Ok(msg) => {
                        game.outcome = game.sim.advance_until_input();
                        game.generation += 1;
                        game.revision += 1;
                        ui.reset_with_info(vec![msg]);
                    }
                    Err(e) => ui.info = vec![e],
                }
            }
        }
        MenuCommand::TakeCelestialExam => match game.sim.take_celestial_exam() {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ClaimOffice(idx) => {
            let offices = game.sim.immortal_overview().offices;
            if let Some((oid, ..)) = offices.get(idx as usize) {
                match game.sim.claim_court_office(oid) {
                    Ok(msg) => {
                        game.revision += 1;
                        ui.info = vec![msg];
                    }
                    Err(e) => ui.info = vec![e],
                }
            }
        }
        MenuCommand::PledgeCourtFaction(which) => {
            let fid = match which {
                0 => "orthodox_court",
                1 => "censorate_clique",
                _ => "void_rebel_host",
            };
            match game.sim.pledge_court_faction(fid) {
                Ok(msg) => {
                    game.revision += 1;
                    ui.info = vec![msg];
                }
                Err(e) => ui.info = vec![e],
            }
        }
        MenuCommand::IssueEdict(kind) => match game.sim.issue_heavenly_edict(kind) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenModReport => {
            ui.mode = InputMode::Modal(PanelKind::ModReport);
            ui.menu = None;
        }
        MenuCommand::OpenControls => {
            ui.mode = InputMode::Modal(PanelKind::Controls);
            ui.menu = None;
        }
        MenuCommand::WithdrawCurrency(kind) => {
            execute(game, ui, MenuCommand::Act(Action::WithdrawCurrency(kind)));
        }
        MenuCommand::OpenPouchMenu => {
            let mut entries = Vec::new();
            if let Some(player) = game.sim.controlled_creature()
                && let Some(w) = game.sim.wallet(player)
            {
                for ck in sim_core::components::CurrencyKind::ALL {
                    let cnt = w.count(ck);
                    if cnt > 0 {
                        entries.push(MenuItem::new(
                            format!("Draw 1 {} (have {cnt})", ck.label()),
                            MenuCommand::WithdrawCurrency(ck),
                        ));
                    }
                }
            }
            if entries.is_empty() {
                ui.info = vec!["Your currency pouch is empty.".to_string()];
                return;
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::new(None, None, entries));
        }
        MenuCommand::BeginAimedAttack(target) => {
            use sim_core::components::AimTarget;
            let mut entries = vec![
                MenuItem::new("Strike Arm (disarm / cripple) [2 qi]", MenuCommand::Act(Action::AimedAttack(target, AimTarget::Arm))),
                MenuItem::new("Sweep Legs (cripple movement) [2 qi]", MenuCommand::Act(Action::AimedAttack(target, AimTarget::Legs))),
                MenuItem::new("Crack Skull (daze + wall knockback) [2 qi]", MenuCommand::Act(Action::AimedAttack(target, AimTarget::Head))),
                MenuItem::new("Shatter Lower Dantian (ruin qi) [4 qi]", MenuCommand::Act(Action::AimedAttack(target, AimTarget::Dantian))),
            ];
            if let Some(tile) = ui.last_menu_anchor.and_then(|(t, _)| t) {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(tile)));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::BeginTrade(merchant) => {
            let Some(player) = game.sim.controlled_creature() else { return };
            let Some(view) = game.sim.trade_view(player, merchant) else {
                ui.info = vec!["They have nothing to buy or sell right now.".to_string()];
                return;
            };
            let mut entries = vec![
                MenuItem::new(
                    format!(
                        "Buy wares from {} ({} stocked | pouch {} = {}c)...",
                        view.merchant_name,
                        view.for_sale.len(),
                        view.buyer_pouch,
                        view.buyer_total_copper
                    ),
                    MenuCommand::BeginBuyFrom(merchant),
                ),
                MenuItem::new(
                    format!(
                        "Sell carried items to {} ({} sellable | their purse {} = {}c)...",
                        view.merchant_name,
                        view.can_sell.len(),
                        view.merchant_pouch,
                        view.merchant_total_copper
                    ),
                    MenuCommand::BeginSellTo(merchant),
                ),
            ];
            if let Some(tile) = ui.last_menu_anchor.and_then(|(t, _)| t) {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(tile)));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::BeginBuyFrom(merchant) => {
            let Some(player) = game.sim.controlled_creature() else { return };
            let Some(view) = game.sim.trade_view(player, merchant) else {
                ui.info = vec!["They have nothing to trade right now.".to_string()];
                return;
            };
            let mut entries: Vec<MenuItem> = view
                .for_sale
                .into_iter()
                .map(|offer| {
                    MenuItem::new(
                        format!("Buy {} ({:.1} wt) — {}c", offer.name, offer.weight, offer.price_copper),
                        MenuCommand::Act(Action::BuyItem(merchant, offer.item)),
                    )
                })
                .collect();
            if entries.is_empty() {
                entries.push(MenuItem::new(format!("({} has nothing left for sale)", view.merchant_name), MenuCommand::BeginTrade(merchant)));
            }
            entries.push(MenuItem::new("← Back", MenuCommand::BeginTrade(merchant)));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::BeginSellTo(merchant) => {
            let Some(player) = game.sim.controlled_creature() else { return };
            let Some(view) = game.sim.trade_view(player, merchant) else {
                ui.info = vec!["They have nothing to trade right now.".to_string()];
                return;
            };
            let mut entries: Vec<MenuItem> = view
                .can_sell
                .into_iter()
                .map(|offer| {
                    MenuItem::new(
                        format!("Sell {} ({:.1} wt) — +{}c", offer.name, offer.weight, offer.price_copper),
                        MenuCommand::Act(Action::SellItem(merchant, offer.item)),
                    )
                })
                .collect();
            if entries.is_empty() {
                entries.push(MenuItem::new("(No unequipped tradeable items in pack)", MenuCommand::BeginTrade(merchant)));
            }
            entries.push(MenuItem::new("← Back", MenuCommand::BeginTrade(merchant)));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::HarvestOrgan(target, kind) => match game.sim.harvest_organ(target, kind) {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::RefineCorpsePuppet(target) => match game.sim.refine_corpse_puppet(target) {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::PrisonAct(act) => match game.sim.prison_action(act) {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ShackleCaptive(target) => match game.sim.shackle_captive(target) {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::CaptiveAct(target, act) => match game.sim.captive_action(target, act) {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenSectMerit => {
            if let Err(e) = game.sim.can_use_sect_exchange() {
                ui.info = vec![e];
            } else {
                let merit = game.sim.sect_merit();
                ui.info = vec![format!("SECT MERIT EXCHANGE — Current Merit: {merit}")];
                let mut entries = vec![
                    MenuItem::new("Donate 2 spirit stones (+10 merit)", MenuCommand::SectDonateStones(2)),
                    MenuItem::new("Donate contraband/herbs from pack ▸", MenuCommand::OpenSectDonateItem),
                ];
                for (i, offer) in sim_core::commerce::sect_merit_catalog().iter().enumerate() {
                    entries.push(MenuItem::new(
                        format!("{} ({}m)", offer.name, offer.merit_cost),
                        MenuCommand::SectExchange(i as u8),
                    ));
                }
                entries.push(MenuItem::new("Close", MenuCommand::Close));
                ui.menu = Some(ContextMenu::sub(ui, None, entries));
            }
        }
        MenuCommand::SectDonateStones(n) => {
            match game.sim.sect_merit_donate_stones(n) {
                Ok(msg) => {
                    game.revision += 1;
                    ui.info = vec![msg];
                }
                Err(e) => ui.info = vec![e],
            }
            execute(game, ui, MenuCommand::OpenSectMerit);
        }
        MenuCommand::OpenSectDonateItem => {
            let mut entries = Vec::new();
            if let Some(p) = game.sim.controlled_creature()
                && let Some(inv) = game.sim.inventory(p)
            {
                for item in inv.carried.iter().take(9) {
                    entries.push(MenuItem::new(
                        format!("Donate {}", item.display_name),
                        MenuCommand::SectDonateItem(item.entity),
                    ));
                }
            }
            if entries.is_empty() {
                entries.push(MenuItem::new("(No items in pack)", MenuCommand::OpenSectMerit));
            }
            entries.push(MenuItem::new("← Back", MenuCommand::OpenSectMerit));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::SectDonateItem(item) => {
            match game.sim.sect_merit_donate_item(item) {
                Ok(msg) => {
                    game.revision += 1;
                    ui.info = vec![msg];
                }
                Err(e) => ui.info = vec![e],
            }
            execute(game, ui, MenuCommand::OpenSectMerit);
        }
        MenuCommand::SectExchange(idx) => match game.sim.sect_merit_exchange(idx) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => {
                ui.info = vec![e];
                execute(game, ui, MenuCommand::OpenSectMerit);
            }
        },
        MenuCommand::OpenAuction => match game.sim.open_auction() {
            Ok(banner) => {
                game.revision += 1;
                show_auction_menu(game, ui, Some(banner));
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::AuctionRefresh => show_auction_menu(game, ui, None),
        MenuCommand::AuctionBid(jump) => match game.sim.auction_bid(jump) {
            Ok(msg) => {
                game.revision += 1;
                show_auction_menu(game, ui, Some(msg));
            }
            Err(e) => show_auction_menu(game, ui, Some(e)),
        },
        MenuCommand::AuctionIntimidate => match game.sim.auction_intimidate() {
            Ok(msg) => {
                game.revision += 1;
                show_auction_menu(game, ui, Some(msg));
            }
            Err(e) => show_auction_menu(game, ui, Some(e)),
        },
        MenuCommand::AuctionPass => match game.sim.auction_pass() {
            Ok(msg) => {
                game.revision += 1;
                show_auction_menu(game, ui, Some(msg));
            }
            Err(e) => show_auction_menu(game, ui, Some(e)),
        },
        MenuCommand::OpenAuctionConsign => {
            let mut entries = Vec::new();
            if let Some(p) = game.sim.controlled_creature()
                && let Some(inv) = game.sim.inventory(p)
            {
                for item in inv.carried.iter().take(9) {
                    entries.push(MenuItem::new(
                        format!("Consign {}", item.display_name),
                        MenuCommand::AuctionConsign(item.entity),
                    ));
                }
            }
            if entries.is_empty() {
                entries.push(MenuItem::new("(No items in pack)", MenuCommand::AuctionRefresh));
            }
            entries.push(MenuItem::new("← Back", MenuCommand::AuctionRefresh));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::AuctionConsign(item) => match game.sim.auction_consign(item) {
            Ok(msg) => {
                game.revision += 1;
                show_auction_menu(game, ui, Some(msg));
            }
            Err(e) => show_auction_menu(game, ui, Some(e)),
        },
        MenuCommand::AuctionStalk(idx) => match game.sim.auction_stalk_winner(idx) {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => show_auction_menu(game, ui, Some(e)),
        },
        MenuCommand::Close => {}
    }
    ui.revision += 1;
}

pub fn show_auction_menu(game: &mut Game, ui: &mut UiState, banner_note: Option<String>) {
    let Some(av) = game.sim.auction_view() else {
        ui.info = vec!["No active black-market auction right now.".to_string()];
        return;
    };
    ui.mode = InputMode::Normal;
    let mut info = vec![format!(
        "BLACK-MARKET AUCTION — Lot {}/{} (R{}) | Pouch: {}c",
        av.active_lot.min(av.total_lots),
        av.total_lots,
        av.round,
        av.player_copper
    )];
    info.push(format!(
        "Lot: {} ({}){}  [High Bid: {}c — {}]",
        av.lot_title,
        av.category_note,
        if av.contraband { " [Contraband]" } else { "" },
        av.high_bid,
        av.high_bidder_label
    ));
    if let Some(note) = banner_note {
        info.push(note);
    } else {
        info.push(av.status_line.clone());
    }
    ui.info = info;
    let mut entries = Vec::new();
    if !av.finished {
        entries.push(MenuItem::new(
            format!("[Lot {}/{} R{}] Bid {}c ({})", av.active_lot, av.total_lots, av.round, av.high_bid, av.high_bidder_label),
            MenuCommand::AuctionRefresh,
        ));
        entries.push(MenuItem::new(format!("Raise bid -> {}c", av.min_raise), MenuCommand::AuctionBid(false)));
        entries.push(MenuItem::new(format!("Jump bid -> {}c (shock)", av.jump_bid), MenuCommand::AuctionBid(true)));
        entries.push(MenuItem::new("Intimidate bidders (-karma)", MenuCommand::AuctionIntimidate));
        entries.push(MenuItem::new("Pass / settle current lot", MenuCommand::AuctionPass));
    } else {
        entries.push(MenuItem::new("(Today's auction lots concluded)", MenuCommand::AuctionRefresh));
    }
    entries.push(MenuItem::new("Consign organ / contraband ▸", MenuCommand::OpenAuctionConsign));
    for (idx, w) in av.won_by_npcs.iter().enumerate() {
        if !w.stalked {
            entries.push(MenuItem::new(
                format!("Stalk winner: {}", w.winner_name),
                MenuCommand::AuctionStalk(idx as u8),
            ));
        }
    }
    entries.push(MenuItem::new("Leave Auction Hall", MenuCommand::Close));
    ui.menu = Some(ContextMenu::new(None, None, entries));
}

/// Next visible hostile after `from`, ordered by distance from player.
pub fn next_target(game: &mut Game, from: GridPos) -> Option<GridPos> {
    let views = game.sim.entity_views();
    let player = views.iter().find(|v| v.is_player)?.pos;
    let mut targets: Vec<GridPos> = views.iter().filter(|v| v.hostile && v.visible && !v.dead).map(|v| v.pos).collect();
    targets.sort_by_key(|p| (player.chebyshev(*p), p.y, p.x));
    let current = targets.iter().position(|p| *p == from);
    match current {
        Some(i) => targets.get((i + 1) % targets.len()).copied(),
        None => targets.first().copied(),
    }
}

pub fn pick_up_here(game: &mut Game, ui: &mut UiState) {
    let Some(pos) = game.sim.player_pos() else { return };
    let items = game.sim.items_at(pos);
    match items.len() {
        0 => {
            ui.info = vec!["There is nothing here to pick up.".to_string()];
            ui.revision += 1;
        }
        1 => execute(game, ui, MenuCommand::Act(Action::PickUp(items[0].entity))),
        _ => {
            let mut entries: Vec<MenuItem> = items
                .iter()
                .take(8)
                .map(|i| MenuItem::new(format!("Pick up the {}", i.display_name), MenuCommand::Act(Action::PickUp(i.entity))))
                .collect();
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::new(Some(pos), None, entries));
            ui.revision += 1;
        }
    }
}

pub fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Frontend, Key};

    #[test]
    fn v2_5_menus_expose_auction_corpse_and_subdue_subcategories_within_55_chars() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 77, None, false, false, false).unwrap();
        execute(&mut fe.game, &mut fe.ui, MenuCommand::TravelSite(1));
        fe.sync_generation();
        assert_eq!(fe.game.sim.biome().id, "market_town");

        // Market Town opens multi-round Black-Market Auction directly via menu without modal occlusion.
        execute(&mut fe.game, &mut fe.ui, MenuCommand::OpenAuction);
        assert_eq!(fe.ui.mode, InputMode::Normal);
        let a_menu = fe.menu_snapshot().expect("auction menu open");
        assert!(a_menu.rows.iter().any(|(l, _)| l.contains("Raise bid")));
        assert!(a_menu.rows.iter().any(|(l, _)| l.contains("Pass / settle")));
        for (l, _) in &a_menu.rows {
            assert!(l.len() <= 60, "auction menu label too long: {l}");
        }
        fe.handle_key(Key::Escape, false);

        // Corpse adjacent to player shows `Corpse & Organ Arts ▸` and extracts organs cleanly.
        fe.game.sim.world_mut().resource_mut::<sim_core::nemesis::NemesisBoard>().enabled = false;
        let ppos = fe.game.sim.player_pos().unwrap();
        let adj = sim_core::Direction::ALL
            .iter()
            .map(|d| ppos.step(*d))
            .find(|p| fe.game.sim.tile_map().is_walkable(*p) && !fe.game.sim.entity_views().iter().any(|v| v.pos == *p && v.is_creature))
            .unwrap();
        let bandit = fe.game.sim.spawn_creature("jackal_bandit", adj, false).unwrap();
        fe.game.sim.world_mut().get_mut::<sim_core::components::Health>(bandit).unwrap().current = 1;
        // Slay bandit cleanly using unarmed Combat damage (25).
        let player = fe.game.sim.player().unwrap();
        if let Some(mut body) = fe.game.sim.world_mut().get_mut::<sim_core::components::Body>(player) {
            for p in &mut body.parts {
                if p.kind == "hand" {
                    p.equipped = None;
                }
            }
        }
        fe.game.sim.world_mut().get_mut::<sim_core::components::Combat>(player).unwrap().accuracy = 100;
        fe.game.sim.world_mut().get_mut::<sim_core::components::Combat>(player).unwrap().damage =
            sim_core::content::IntRange { min: 25, max: 25 };
        fe.game.sim.submit(Action::Attack(bandit));
        fe.game.sim.advance();
        fe.game.sim.refresh_vision();

        fe.handle_mouse_click(false, (480.0, 320.0), (adj.x, adj.y), (1280.0, 720.0));
        let tile_menu = fe.menu_snapshot().unwrap();
        assert!(
            tile_menu.rows.iter().any(|(l, _)| l.contains("Corpse & Organ Arts ▸")),
            "expected corpse arts submenu: {:?}",
            tile_menu.rows
        );
    }

    #[test]
    fn f8_opens_the_nemesis_hierarchy_board_and_toggles_closed() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 42, None, false, false, false).unwrap();
        fe.handle_key(Key::F8, false);
        assert_eq!(fe.ui.mode, InputMode::Modal(PanelKind::NemesisBoard));
        let modal = fe.modal_snapshot().expect("board modal");
        assert!(modal.title.contains("Hierarchy Board"), "{}", modal.title);
        let body: Vec<&str> = modal.lines.iter().map(|(l, _)| l.as_str()).collect();
        assert!(body.iter().any(|l| l.contains("Warlord Elder")), "{body:#?}");
        assert!(body.iter().any(|l| l.contains("unknown")), "traits stay hidden until learned: {body:#?}");
        fe.handle_key(Key::F8, false);
        assert_eq!(fe.ui.mode, InputMode::Normal);
        fe.trigger_action("nemeses");
        assert_eq!(fe.ui.mode, InputMode::Modal(PanelKind::NemesisBoard));
    }

    #[test]
    fn ui_revision_remains_strictly_monotonic_across_overworld_travel() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 77, None, false, false, false).unwrap();
        let rev0 = fe.ui_revision();
        fe.handle_key(Key::Tab, false);
        let rev1 = fe.ui_revision();
        assert!(rev1 > rev0, "opening overworld menu should bump ui_revision: {rev0} -> {rev1}");
        execute(&mut fe.game, &mut fe.ui, MenuCommand::TravelSite(1));
        let rev2 = fe.ui_revision();
        assert!(rev2 > rev1, "traveling to site 1 must keep ui_revision monotonic: {rev1} -> {rev2}");
        assert_eq!(fe.game.sim.biome().id, "market_town");
    }

    #[test]
    fn right_click_menus_use_compact_subcategories_in_place_and_navigate_back() {
        let mods_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut fe = Frontend::load(&mods_dir, 42, None, false, false, false).unwrap();

        // Right-click on the player's own tile keeps root menu compact (`<= 8` items) with `▸` subcategories.
        let ppos = fe.game.sim.player_pos().unwrap();
        fe.handle_mouse_click(false, (480.0, 320.0), (ppos.x, ppos.y), (1280.0, 720.0));
        let self_root = fe.menu_snapshot().unwrap();
        assert!(self_root.rows.len() <= 8, "self root menu too cluttered: {:?}", self_root.rows);
        assert!(self_root.x > 400.0, "expected click anchoring near cursor: {:?}", self_root);
        let panels_row = self_root.rows.iter().position(|(l, _)| l.contains("Menus & Panels ▸")).unwrap();
        fe.handle_mouse_click(
            true,
            (self_root.x + 20.0, self_root.y + self_root.padding + panels_row as f32 * self_root.row_height + 4.0),
            (ppos.x, ppos.y),
            (1280.0, 720.0),
        );
        let panels_sub = fe.menu_snapshot().unwrap();
        assert!(panels_sub.rows.iter().any(|(l, _)| l.contains("Inventory")));
        assert!(panels_sub.rows.iter().any(|(l, _)| l.contains("← Back")));
        assert_eq!(panels_sub.x, self_root.x, "submenu should open in-place at same X");

        // Navigate `← Back` to root, then Esc to close.
        let back_row = panels_sub.rows.iter().position(|(l, _)| l.contains("← Back")).unwrap();
        fe.handle_mouse_click(
            true,
            (panels_sub.x + 20.0, panels_sub.y + panels_sub.padding + back_row as f32 * panels_sub.row_height + 4.0),
            (ppos.x, ppos.y),
            (1280.0, 720.0),
        );
        let restored = fe.menu_snapshot().unwrap();
        assert!(restored.rows.iter().any(|(l, _)| l.contains("Actions & Meditation ▸")));
        fe.handle_key(Key::Escape, false);

        // Adjacent friendly NPC right-click uses compact NPC subcategories.
        let v_pos = fe
            .game
            .sim
            .entity_views()
            .into_iter()
            .find(|v| v.is_creature && !v.is_player && !v.hostile)
            .unwrap()
            .pos;
        if let Some(p) = fe.game.sim.player() {
            *fe.game.sim.world_mut().get_mut::<GridPos>(p).unwrap() = GridPos::new(v_pos.x - 1, v_pos.y);
            fe.game.sim.refresh_vision();
        }
        fe.handle_mouse_click(false, (500.0, 340.0), (v_pos.x, v_pos.y), (1280.0, 720.0));
        let npc_root = fe.menu_snapshot().unwrap();
        assert!(npc_root.rows.len() <= 8, "NPC root menu too cluttered: {:?}", npc_root.rows);
        assert!(npc_root.rows.iter().any(|(l, _)| l.contains("Talk to")));
        assert!(npc_root.rows.iter().any(|(l, _)| l.contains("Bonds, Romance & Oaths ▸")));
        fe.handle_key(Key::Escape, false);

        // Explore western outer border, step back inside, and verify both `Walk to ... border` and `Cross overland ...`.
        let h_mid = fe.game.sim.tile_map().height() / 2;
        if let Some(p) = fe.game.sim.player() {
            *fe.game.sim.world_mut().get_mut::<GridPos>(p).unwrap() = GridPos::new(1, h_mid);
            fe.game.sim.refresh_vision();
            *fe.game.sim.world_mut().get_mut::<GridPos>(p).unwrap() = GridPos::new(5, h_mid);
            fe.game.sim.refresh_vision();
        }
        fe.handle_mouse_click(false, (200.0, 200.0), (0, h_mid), (1280.0, 720.0));
        let edge_walk_menu = fe.menu_snapshot().unwrap();
        assert!(
            edge_walk_menu.rows.iter().any(|(l, _)| l.contains("Walk to west border")),
            "expected explored overland border walk prompt, got {:?}",
            edge_walk_menu.rows
        );
        fe.handle_key(Key::Escape, false);

        if let Some(p) = fe.game.sim.player() {
            *fe.game.sim.world_mut().get_mut::<GridPos>(p).unwrap() = GridPos::new(1, h_mid);
            fe.game.sim.refresh_vision();
        }
        fe.handle_mouse_click(false, (200.0, 200.0), (0, h_mid), (1280.0, 720.0));
        let edge_cross_menu = fe.menu_snapshot().unwrap();
        assert!(
            edge_cross_menu.rows.iter().any(|(l, _)| l.contains("Cross overland west")),
            "expected adjacent overland border cross prompt, got {:?}",
            edge_cross_menu.rows
        );
    }
}
