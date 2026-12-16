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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuCommand {
    Act(Action),
    Inspect(GridPos),
    InspectItem(Entity),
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

#[derive(Debug, Default)]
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
}

impl UiState {
    /// Reset transient UI state while preserving monotonic `revision` so Godot never skips a refresh.
    pub fn reset_with_info(&mut self, info: Vec<String>) {
        let next_rev = self.revision.saturating_add(1);
        *self = Self { info, revision: next_rev, ..Default::default() };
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

pub const HELP_NORMAL: &str = "Move: WASD+QEZC/arrows   Wait: .   Get: g   Inv: i   Look: x   Med: m   Cult: v   Craft: r   Profile: f   Family: t   Overworld: Tab   Sect: F6   Court: ]   Chronicles: F7   Controls: ?/F1   Esc: Menu";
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
        ("  Right-click tile or person                 : Open context-sensitive Actions Menu".to_string(), text),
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
                if game.sim.can_trade_with(player.entity, c.entity) {
                    items.push(MenuItem::new(format!("Trade with {} (buy / sell)...", c.name), MenuCommand::BeginTrade(c.entity)));
                }
                items.push(MenuItem::new(format!("Spar with {}", c.name), MenuCommand::Act(Action::Spar(c.entity))));
                items.push(MenuItem::new(format!("Train with {}", c.name), MenuCommand::Act(Action::Train(c.entity))));
                if game.sim.is_personal_disciple_of(player.entity, c.entity) {
                    items.push(MenuItem::new(format!("Impart Dao to disciple {} (5 qi)", c.name), MenuCommand::Act(Action::ImpartDao(c.entity))));
                }
                items.push(MenuItem::new(format!("Propose bond with {}...", c.name), MenuCommand::BeginBond(c.entity)));
                items.push(MenuItem::new(format!("Romance & family with {}...", c.name), MenuCommand::BeginRomance(c.entity)));
                let is_companion = game.sim.profile(c.entity).is_some_and(|p| p.companion);
                if is_companion {
                    items.push(MenuItem::new(format!("Part ways with {}", c.name), MenuCommand::Act(Action::Dismiss(c.entity))));
                } else {
                    items.push(MenuItem::new(format!("Invite {} to travel with you", c.name), MenuCommand::Act(Action::Recruit(c.entity))));
                }
                items.push(MenuItem::new(format!("Threaten {}", c.name), MenuCommand::Act(Action::Threaten(c.entity))));
                items.push(MenuItem::new(format!("Insult {}", c.name), MenuCommand::Act(Action::Insult(c.entity))));
            }
            items.push(MenuItem::new(format!("Heart-Demon Oaths & Parley with {}...", c.name), MenuCommand::BeginOath(c.entity)));
            let label = if c.hostile { format!("Attack {}", c.name) } else { format!("Attack {} (they are peaceful)", c.name) };
            items.push(MenuItem::new(label, MenuCommand::Act(Action::Attack(c.entity))));
            items.push(MenuItem::new(format!("Aimed strike on {}...", c.name), MenuCommand::BeginAimedAttack(c.entity)));
        }
        if let Some(c) = creature {
            if !c.is_player && !c.dead {
                items.push(MenuItem::new(format!("Probe aura of {} (Divine Sense)", c.name), MenuCommand::Act(Action::Probe(c.entity))));
            }
            items.push(MenuItem::new(format!("Status window of {}", c.name), MenuCommand::OpenProfile(c.entity)));
        }
        if tile == player.pos {
            for item in game.sim.items_at(tile).into_iter().take(5) {
                items.push(MenuItem::new(format!("Pick up the {}", item.display_name), MenuCommand::Act(Action::PickUp(item.entity))));
            }
            if game.sim.on_teleport_beacon(tile) {
                items.push(MenuItem::new("Step through Space-Folding Beacon", MenuCommand::Act(Action::UseTeleportArray)));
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
            items.push(MenuItem::new("Clan & family tree... (t)", MenuCommand::OpenFamilyTree));
            items.push(MenuItem::new("Sect command & colony... (F6)", MenuCommand::OpenSectMenu));
            items.push(MenuItem::new("Heavenly Court & planes... (])", MenuCommand::OpenHeavenlyCourtMenu));
            items.push(MenuItem::new("Jianghu overworld... (Tab)", MenuCommand::OpenOverworld));
            items.push(MenuItem::new("Jianghu chronicles & map... (F7)", MenuCommand::OpenChronicles));
            items.push(MenuItem::new("Inventory... (i)", MenuCommand::OpenInventory));
            items.push(MenuItem::new("Cultivation... (v)", MenuCommand::OpenCultivation));
            items.push(MenuItem::new("Craft & refine... (r)", MenuCommand::OpenCrafting));
            items.push(MenuItem::new("Auto-collect rules... (p)", MenuCommand::OpenCollectSettings));
            items.push(MenuItem::new("System... (Esc)", MenuCommand::OpenSystem));
        } else if creature.is_none() && game.sim.tile_map().is_walkable(tile) && game.sim.is_explored(tile) {
            let label = if player.pos.chebyshev(tile) == 1 { "Step here" } else { "Walk here" };
            items.push(MenuItem::new(label, MenuCommand::Act(Action::TravelTo(tile))));
        }
        if let Some(c) = creature
            && let Some(ai) = game.sim.world().get::<sim_core::sect::ColonistAi>(c.entity)
        {
            items.push(MenuItem::new(
                format!("Cycle disciple job ({} -> {})", ai.job.label(), ai.job.next().label()),
                MenuCommand::CycleDiscipleJob(c.id.0),
            ));
        }
        if game.sim.sect_founded() && game.sim.tile_map().is_walkable(tile) && game.sim.is_explored(tile) {
            items.push(MenuItem::new("Designate sect facility...", MenuCommand::OpenDesignate(tile)));
        }
        if player.pos.chebyshev(tile) <= 1
            && let Some((tab_e, anc_name, anc_realm, turns)) = game.sim.nearby_spirit_tablet(tile)
        {
            items.insert(
                0,
                MenuItem::new(
                    format!("Offer incense & seek counsel at {anc_name}'s Tablet ({anc_realm}, {turns}t)"),
                    MenuCommand::Act(Action::OfferIncense(tab_e)),
                ),
            );
        }
        if player.pos.chebyshev(tile) <= 1
            && let Some((crop_e, cname, ready)) = game.sim.crop_at(tile)
        {
            let lbl = if ready { format!("Harvest {cname}") } else { format!("Inspect {cname} (growing)") };
            let cmd = if ready { MenuCommand::Act(Action::HarvestCrop(crop_e)) } else { MenuCommand::Inspect(tile) };
            items.insert(0, MenuItem::new(lbl, cmd));
        }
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
        if let Some(iv) = game.sim.item_view(item)
            && iv.grade.is_some()
            && iv.equip.is_some()
        {
            items.push(MenuItem::new("Refine (+1)", MenuCommand::Act(Action::RefineItem(item))));
            items.push(MenuItem::new("Inscribe enchantment...", MenuCommand::BeginInscribe(item)));
            items.push(MenuItem::new("Socket beast core / spirit stone...", MenuCommand::BeginSocket(item)));
            items.push(MenuItem::new("Blood-bind treasure (-4 HP)", MenuCommand::Act(Action::BloodBind(item))));
            if iv.display_name.contains("[Spirit]") {
                items.push(MenuItem::new("Commune with artifact spirit", MenuCommand::Act(Action::CommuneSpirit(item))));
            }
        }
        items.push(MenuItem::new("Toggle heirloom mark", MenuCommand::Act(Action::ToggleHeirloom(item))));
        items.push(MenuItem::new("Drop", MenuCommand::Act(Action::Drop(item))));
    }
    items.push(MenuItem::new("Inspect", MenuCommand::InspectItem(item)));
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
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::new(None, None, entries));
        }
        MenuCommand::BeginBond(target) => {
            use sim_core::social::Bond;
            let entries = vec![
                MenuItem::new("Become friends", MenuCommand::Act(Action::ProposeBond(target, Bond::Friend))),
                MenuItem::new("Swear sibling oath", MenuCommand::Act(Action::ProposeBond(target, Bond::SwornSibling))),
                MenuItem::new("Ask them to be your master", MenuCommand::Act(Action::ProposeBond(target, Bond::Master))),
                MenuItem::new("Take them as your disciple", MenuCommand::Act(Action::ProposeBond(target, Bond::Disciple))),
                MenuItem::new("Cancel", MenuCommand::Close),
            ];
            ui.menu = Some(ContextMenu::new(None, None, entries));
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
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::new(None, None, entries));
        }
        MenuCommand::BeginOath(target) => {
            use sim_core::oaths::OathKind;
            let entries = vec![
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
                MenuItem::new("Cancel", MenuCommand::Close),
            ];
            ui.menu = Some(ContextMenu::new(None, None, entries));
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
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::new(None, None, entries));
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
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::new(None, None, entries));
        }
        MenuCommand::OpenOverworld => {
            let ws = game.sim.world_state();
            let cur = ws.sites.get(ws.current_site as usize).map(|s| (s.x, s.y)).unwrap_or((0, 0));
            let mut entries: Vec<MenuItem> = ws
                .sites
                .iter()
                .map(|s| {
                    let dist = (cur.0 - s.x).abs().max((cur.1 - s.y).abs()).max(1);
                    let here = if s.id == ws.current_site { " [Here]" } else { "" };
                    let ev = s.active_event.as_deref().map_or(String::new(), |e| format!(" <{e}>"));
                    let clr = if s.cleared { " (Conquered)" } else { "" };
                    let label = format!(
                        "{} ({}) [{},{}]{here}{clr}{ev} — {dist}d travel",
                        s.name,
                        s.kind.label(),
                        s.x,
                        s.y
                    );
                    let cmd = if s.id == ws.current_site {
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
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::new(Some(pos), None, entries));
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
            let entries = vec![
                MenuItem::new("Strike Arm (disarm / cripple) [2 qi]", MenuCommand::Act(Action::AimedAttack(target, AimTarget::Arm))),
                MenuItem::new("Sweep Legs (cripple movement) [2 qi]", MenuCommand::Act(Action::AimedAttack(target, AimTarget::Legs))),
                MenuItem::new("Crack Skull (daze + wall knockback) [2 qi]", MenuCommand::Act(Action::AimedAttack(target, AimTarget::Head))),
                MenuItem::new("Shatter Lower Dantian (ruin qi) [4 qi]", MenuCommand::Act(Action::AimedAttack(target, AimTarget::Dantian))),
                MenuItem::new("Cancel", MenuCommand::Close),
            ];
            ui.menu = Some(ContextMenu::new(None, None, entries));
        }
        MenuCommand::BeginTrade(merchant) => {
            let Some(player) = game.sim.controlled_creature() else { return };
            let Some(view) = game.sim.trade_view(player, merchant) else {
                ui.info = vec!["They have nothing to buy or sell right now.".to_string()];
                return;
            };
            let entries = vec![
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
                MenuItem::new("Cancel", MenuCommand::Close),
            ];
            ui.menu = Some(ContextMenu::new(None, None, entries));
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
            entries.push(MenuItem::new("Back...", MenuCommand::BeginTrade(merchant)));
            ui.menu = Some(ContextMenu::new(None, None, entries));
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
            entries.push(MenuItem::new("Back...", MenuCommand::BeginTrade(merchant)));
            ui.menu = Some(ContextMenu::new(None, None, entries));
        }
        MenuCommand::Close => {}
    }
    ui.revision += 1;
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
}
