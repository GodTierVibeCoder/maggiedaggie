//! UI state, context menus, inventory/profile/modal snapshots, and command execution.
//! All UI colors are returned as palette slot indices (`0..=31`) so every renderer stays
//! strictly inside the active biome's 32-color palette.

use sim_core::{Action, Entity, GridPos};

pub const MENU_MIN_WIDTH: f32 = 240.0;
pub const MENU_MAX_WIDTH: f32 = 540.0;
pub const MENU_ROW_HEIGHT: f32 = 24.0;
pub const MENU_TOUCH_ROW_HEIGHT: f32 = 32.0;
pub const MENU_PADDING: f32 = 6.0;
pub const MENU_MAX_ROWS: usize = 12;
pub const LOG_LINES: usize = 8;

pub const INV_WIDTH: f32 = 420.0;
pub const INV_TOP: f32 = 96.0;
pub const INV_ROW_HEIGHT: f32 = 22.0;
pub const INV_TOUCH_ROW_HEIGHT: f32 = 30.0;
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
    WorldAtlas,
    QuestLog,
    ImperialCourt,
    AscensionPaths,
    TianjiScrolls,
    FactionDiplomacy,
    AlchemyNatal,
    PhysicianArts,
    EcologyDivination,
    CelestialDiyu,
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
    SealingArray(Entity),
    Formation(Entity),
    Crop(Entity),
    AncientPrisoner(Entity),
    DongfuMenu(GridPos),
    FurnitureMenu(GridPos, u64),
    ImpostorMenu(Entity),
    SpeciesMenu(GridPos),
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
    SwearOathClause(Entity, sim_core::oaths::OathKind, sim_core::oaths::OathClause),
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
    OpenLearnSkills(Entity),
    LearnSkillFromNpc(Entity, sim_core::skills::SkillRef),
    OpenCustomArtMenu,
    OpenCustomArtDaoMenu(sim_core::dao_creation::CustomArtKind),
    CreateCustomArt(sim_core::dao_creation::CustomArtKind, u16),
    ReviseCustomArt(u16),
    TranscribeCustomArt(u16),
    SealingArrayAct(Entity, sim_core::sealing::SealingArrayAction),
    FormationAct(Entity, sim_core::crafts::FormationAction),
    CropAct(Entity, sim_core::crafts::CropAction),
    AncientPrisonerAct(Entity, sim_core::sealing::AncientPrisonerAction),
    OpenRingSoulMenu(Entity),
    RingSoulAct(Entity, sim_core::possession::RingSoulAction),
    PonderStele(Entity),
    SnatchSentientPill(Entity),
    PossessBody(Entity),
    ReturnOriginalBody,
    SetMartialStance(sim_core::martial_arts::MartialStance),
    CycleMartialStance,
    EnterOverworld,
    EnterLocalTile,
    ToggleSwordFlight,
    MarchOverworld(u16),
    DigWall(GridPos),
    ConstructDongfu(GridPos, sim_core::components::BuildKind),
    InspectFengShui(GridPos),
    BuyLandDeed,
    PayLandTax(Entity),
    StartGateChallenge,
    EnterTournament,
    VisitTeahouse,
    ImpostorAct(Entity, sim_core::duels::ImpostorAction),
    ToggleSpeciesForm,
    OpenDevourMetal,
    DevourMetal(Entity),
    BondWielder(Entity),
    DetachWielder,
    WhisperWielderDao,
    StitchCorpse(Entity),
    OpenStokeFurnace,
    StokeFurnace(Entity),
    StokeFurnacePouch,
    GhostPhase(sim_core::Direction),
    OpenCourtWorldsMenu,
    OpenCourtOfficesMenu,
    OpenCourtCorruptionMenu,
    OpenCourtAuditMenu,
    CourtCorruptionAct(sim_core::immortal::CourtCorruptionAction),
    SculptVisage,
    UnmaskHorrify,
    CycleAuraStance,
    WashSpiritSpring,
    TravelProvincialArray(u16),
    OpenWorldAtlas,
    OpenQuestLog,
    AcceptQuest(u32),
    ClaimQuestReward(u32),
    OpenSectPolitics,
    EnrollSect(&'static str),
    SectEntranceTrial(&'static str, bool),
    SectEntranceTrialStyled(&'static str, sim_core::sect_politics::SectTrialStyle),
    AbandonSectTrial,
    YieldSectTrialBout,
    SectTrialRivalFate(u64, bool),
    PlayGuqin,
    PickpocketNpc(Entity),
    OpenPocketCasing(u64),
    TakeSteleRubbing(u64),
    ServeBrigSentence,
    UsePrisonMasterKey,
    BegForAlms,
    EavesdropCrowd,
    SectPoliticsAct(sim_core::sect_politics::SectPoliticsAction),
    PickUpAllAt(GridPos),
    PickUpOneKeepOpen(GridPos, Entity),
    FishAt(GridPos),
    ContestPeakBudget(sim_core::sect_politics::SectPeak),
    CouncilVote(sim_core::sect_politics::CouncilMotion, u32),
    OpenImperialCourt,
    ImperialAct(sim_core::mortal_empire::ImperialAction),
    OpenAscensionPaths,
    AscensionPathAct(sim_core::ascension_paths::AscensionPathAction),
    OpenTianjiScrolls,
    TianjiAct(sim_core::tianji_scrolls::TianjiAction),
    OpenFactionDiplomacy,
    WarDiplomacyAct(sim_core::faction_wars::WarDiplomacyAction),
    OpenAlchemyNatal,
    NatalAlchemyAct(sim_core::natal_alchemy::NatalAlchemyAction),
    OpenPhysicianArts,
    MartialMedicineAct(sim_core::martial_medicine::MartialMedicineAction),
    OpenEcologyDivination,
    EcologyPhenomenaAct(sim_core::ecology_phenomena::PhenomenaAction),
    OpenCelestialDiyu,
    CelestialDiyuAct(sim_core::diyu_celestial::CelestialDiyuAction),
    FurnitureAct(u64, sim_core::furniture::FurnitureAction),
    StorytellerAct(u64, sim_core::teahouse::StorytellerAction),
    DrinkingDuel(u64),
    SettleWithGlance(u64),
    SpareBindLifeDebt(u64),
    SilenceWitnessEvidence(u64),
    HiddenSweeperAct(u64, bool),
    ImpartChuanGong(u64),
    HarvestNode(Entity),
    SearchTrapdoors,
    ToggleFengShuiOverlay,
    OpenArchitectMenu,
    ArchitectFloor(GridPos, sim_core::Tile),
    ArchitectWall(GridPos, bool),
    PlaceFurnitureKit(Entity, GridPos),
    OpenDialogue(Entity),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WindowSlot {
    #[default]
    ActionMenu,
    Crafting,
    ContextPopup,
    Sect,
}

impl WindowSlot {
    pub fn key(self) -> &'static str {
        match self {
            Self::ActionMenu => "menu",
            Self::Crafting => "crafting",
            Self::ContextPopup => "popup",
            Self::Sect => "sect",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ContextMenu {
    pub slot: WindowSlot,
    pub title: String,
    pub tile: Option<GridPos>,
    pub origin: (f32, f32),
    pub anchor: Option<((f32, f32), (f32, f32))>,
    pub pinned_origin: Option<(f32, f32)>,
    pub items: Vec<MenuItem>,
    pub hovered: Option<usize>,
    pub width: f32,
    pub row_height: f32,
    pub max_rows: usize,
    pub scroll: usize,
}

impl ContextMenu {
    /// `anchor`: `(cursor, window_size)` for mouse menus; `None` places at fixed spot.
    pub fn new(tile: Option<GridPos>, anchor: Option<((f32, f32), (f32, f32))>, items: Vec<MenuItem>) -> Self {
        let longest = items.iter().map(|i| i.label.chars().count()).max().unwrap_or(0);
        let width = (longest as f32 * 8.2 + 52.0).clamp(MENU_MIN_WIDTH, MENU_MAX_WIDTH);
        let rows = items.len().min(MENU_MAX_ROWS) + usize::from(items.len() > MENU_MAX_ROWS);
        let height = rows as f32 * MENU_ROW_HEIGHT + MENU_PADDING * 2.0;
        let slot = if anchor.is_some() { WindowSlot::ContextPopup } else { WindowSlot::ActionMenu };
        let title = if anchor.is_some() { "Actions".to_string() } else { "Menu".to_string() };
        let origin = match anchor {
            Some(((cx, cy), (wx, wy))) => (cx.min((wx - width).max(0.0)).max(0.0), cy.min((wy - height).max(0.0)).max(0.0)),
            None => (424.0, 64.0),
        };
        Self {
            slot,
            title,
            tile,
            origin,
            anchor,
            pinned_origin: None,
            items,
            hovered: None,
            width,
            row_height: MENU_ROW_HEIGHT,
            max_rows: MENU_MAX_ROWS,
            scroll: 0,
        }
    }

    pub fn with_slot_and_title(mut self, slot: WindowSlot, title: impl Into<String>) -> Self {
        self.slot = slot;
        self.title = title.into();
        self
    }

    /// Re-layout width, row height, max visible rows, and clamped origin for the active viewport.
    pub fn apply_layout(&mut self, window: (f32, f32), touch_mode: bool) {
        self.apply_layout_with(window, touch_mode, false, None);
    }

    /// Re-layout with tutorial-banner awareness and optional user-dragged origin override.
    pub fn apply_layout_with(
        &mut self,
        window: (f32, f32),
        touch_mode: bool,
        tutorial_banner_active: bool,
        floating_override: Option<(f32, f32)>,
    ) {
        let wx = window.0.max(240.0);
        let wy = window.1.max(220.0);
        let row_h = if touch_mode { MENU_TOUCH_ROW_HEIGHT } else { MENU_ROW_HEIGHT };
        let min_y = if touch_mode { 34.0 } else { 28.0 };
        let is_desktop_crafting = self.slot == WindowSlot::Crafting && !touch_mode && wx >= 1000.0 && wy >= 600.0;
        let top_reserve = if tutorial_banner_active {
            if touch_mode { 226.0 } else { 224.0 }
        } else if is_desktop_crafting {
            210.0
        } else if touch_mode {
            64.0
        } else {
            min_y
        };
        let bottom_reserve = if touch_mode { 58.0 } else if is_desktop_crafting { 158.0 } else { 48.0 };
        let fit_base_h = (wy - MENU_PADDING * 2.0 - top_reserve - bottom_reserve).max(row_h * 4.0);
        let fit_rows = (fit_base_h / row_h).floor() as usize;
        let cap_rows = if touch_mode && wy < 560.0 {
            if tutorial_banner_active { 6 } else { 8 }
        } else {
            MENU_MAX_ROWS
        };
        let max_rows = if self.items.len() > fit_rows && fit_rows > 4 {
            fit_rows - 1
        } else {
            fit_rows
        }
        .clamp(4, cap_rows);
        let max_w = (wx - 16.0).clamp(180.0, MENU_MAX_WIDTH);
        let min_w = MENU_MIN_WIDTH.min(max_w);
        let longest = self.items.iter().map(|i| i.label.chars().count()).max().unwrap_or(0);
        let width = (longest as f32 * 8.2 + 52.0).clamp(min_w, max_w);
        let vis_rows = self.items.len().min(max_rows) + usize::from(self.items.len() > max_rows);
        let height = vis_rows as f32 * row_h + MENU_PADDING * 2.0;

        self.row_height = row_h;
        self.max_rows = max_rows;
        self.width = width;
        let max_scroll = self.items.len().saturating_sub(max_rows);
        self.scroll = self.scroll.min(max_scroll);

        self.origin = if let Some((px, py)) = self.pinned_origin {
            (
                px.min((wx - width - 4.0).max(4.0)).max(4.0),
                py.min((wy - height - 4.0).max(min_y)).max(min_y),
            )
        } else if let Some((fx, fy)) = floating_override {
            (
                fx.min((wx - width - 4.0).max(4.0)).max(4.0),
                fy.min((wy - height - 4.0).max(min_y)).max(min_y),
            )
        } else {
            match self.anchor {
                Some(((cx, cy), _)) => {
                    let x = cx.min((wx - width - 8.0).max(4.0)).max(4.0);
                    let mut y = cy.min((wy - height - 8.0).max(min_y)).max(min_y);
                    if tutorial_banner_active && wy >= 480.0 && x < wx - 140.0 && x + width > 250.0 && y < 176.0 {
                        y = 196.0_f32.min((wy - height - 8.0).max(min_y)).max(min_y);
                    }
                    (x, y)
                }
                None => match self.slot {
                    WindowSlot::Crafting => {
                        if !touch_mode && wx >= 1000.0 && wy >= 600.0 {
                            let x = 20.0_f32.min((wx - width - 6.0).max(4.0)).max(4.0);
                            let y = 224.0_f32.min((wy - height - 156.0).max(176.0)).max(min_y);
                            (x, y)
                        } else if touch_mode {
                            let target_x = (wx - width - 16.0).min(456.0).max((wx - width) * 0.50).max(6.0);
                            let target_y = if tutorial_banner_active { 226.0_f32 } else { 96.0_f32 };
                            (
                                target_x.min((wx - width - 6.0).max(4.0)).max(4.0),
                                target_y.min((wy - height - 56.0).max(min_y)).max(min_y),
                            )
                        } else {
                            let target_y = if tutorial_banner_active { 196.0_f32 } else { 84.0_f32 };
                            let x = 16.0_f32.min((wx - width - 6.0).max(6.0));
                            let y = target_y.min((wy - height - 6.0).max(min_y)).max(min_y);
                            (x, y)
                        }
                    }
                    WindowSlot::ActionMenu | WindowSlot::ContextPopup | WindowSlot::Sect => {
                        let default_y: f32 = if tutorial_banner_active {
                            if wy >= 600.0 { 224.0 } else { 196.0 }
                        } else {
                            64.0
                        };
                        if 424.0 + width <= wx {
                            (
                                424.0,
                                default_y.min((wy - height - 52.0).max(min_y)).max(min_y),
                            )
                        } else {
                            (
                                (wx - width - 14.0).max(6.0),
                                default_y.min((wy - height - 6.0).max(min_y)).max(min_y),
                            )
                        }
                    }
                },
            }
        };
    }

    /// Anchor a submenu at the previous menu's screen position when opened from a right-click menu.
    pub fn sub(ui: &UiState, fallback_tile: Option<GridPos>, items: Vec<MenuItem>) -> Self {
        let mut menu = match ui.last_menu_anchor {
            Some((prev_tile, origin)) => Self::new(fallback_tile.or(prev_tile), Some((origin, ui.last_window)), items),
            None => Self::new(fallback_tile, None, items),
        };
        menu.apply_layout_with(ui.last_window, ui.touch_mode, ui.tutorial_banner_active, ui.floating_menu_origin);
        menu
    }

    pub fn visible(&self) -> std::ops::Range<usize> {
        self.scroll..(self.scroll + self.max_rows).min(self.items.len())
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
        let max = self.items.len().saturating_sub(self.max_rows) as i32;
        self.scroll = (self.scroll as i32 + delta).clamp(0, max) as usize;
    }

    fn reveal(&mut self, row: usize) {
        if row < self.scroll {
            self.scroll = row;
        } else if row >= self.scroll + self.max_rows {
            self.scroll = row + 1 - self.max_rows;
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
    let row = menu.scroll + (ly / menu.row_height.max(16.0)) as usize;
    menu.visible().contains(&row).then_some(row)
}

/// Whether a window-space point is inside the menu's box.
pub fn menu_contains(menu: &ContextMenu, point: (f32, f32)) -> bool {
    let rows = menu.visible().len() + usize::from(menu.items.len() > menu.max_rows);
    let height = rows as f32 * menu.row_height.max(16.0) + MENU_PADDING * 2.0;
    let lx = point.0 - menu.origin.0;
    let ly = point.1 - menu.origin.1;
    lx >= 0.0 && ly >= 0.0 && lx <= menu.width && ly <= height
}

pub fn inventory_row_height(ui: &UiState) -> f32 {
    if ui.touch_mode { INV_TOUCH_ROW_HEIGHT } else { INV_ROW_HEIGHT }
}

pub fn inventory_width_for_window(window: (f32, f32)) -> f32 {
    INV_WIDTH.min((window.0 - 16.0).max(240.0))
}

pub fn inventory_page_capacity(window: (f32, f32), touch_mode: bool, overhead_rows: usize) -> usize {
    let row_h = if touch_mode { INV_TOUCH_ROW_HEIGHT } else { INV_ROW_HEIGHT };
    if window.1 >= 680.0 && !touch_mode {
        return 26;
    }
    let total_rows = ((window.1 - INV_PADDING * 2.0 - 16.0) / row_h).floor().max(6.0) as usize;
    total_rows.saturating_sub(overhead_rows).clamp(2, 26)
}

pub fn inventory_origin_for_rows(window: (f32, f32), row_count: usize) -> (f32, f32) {
    inventory_origin_for_rows_with(window, row_count, inventory_width_for_window(window), INV_ROW_HEIGHT)
}

pub fn inventory_origin_for_rows_with(window: (f32, f32), row_count: usize, width: f32, row_h: f32) -> (f32, f32) {
    let h = INV_PADDING * 2.0 + row_count as f32 * row_h;
    if window.0 >= 1040.0 {
        let x = (window.0 - width - 24.0).floor().max(440.0);
        let y = 196.0_f32.min((window.1 - h - 56.0).max(30.0)).max(30.0);
        (x, y)
    } else {
        let x = (window.0 - width - 10.0).floor().max(6.0);
        let y = ((window.1 - h - 46.0).max(34.0)).min(118.0_f32.max((window.1 - h - 8.0).max(30.0))).max(30.0);
        (x, y)
    }
}

pub fn inventory_origin_for_ui(ui: &UiState, window: (f32, f32), row_count: usize, width: f32, row_h: f32) -> (f32, f32) {
    let wx = window.0.max(240.0);
    let wy = window.1.max(220.0);
    let h = INV_PADDING * 2.0 + row_count as f32 * row_h;
    if let Some((ox, oy)) = ui.inventory_origin_override {
        (
            ox.min((wx - width - 4.0).max(4.0)).max(4.0),
            oy.min((wy - h - 4.0).max(26.0)).max(26.0),
        )
    } else {
        inventory_origin_for_rows_with(window, row_count, width, row_h)
    }
}

pub fn inventory_row_at(ui: &UiState, window: (f32, f32), point: (f32, f32)) -> Option<Entity> {
    let width = inventory_width_for_window(window);
    let row_h = inventory_row_height(ui);
    let (ox, oy) = inventory_origin_for_ui(ui, window, ui.inventory_rows.len(), width, row_h);
    let lx = point.0 - ox - INV_PADDING;
    let ly = point.1 - oy - INV_PADDING;
    if lx < 0.0 || lx > width - INV_PADDING * 2.0 || ly < 0.0 {
        return None;
    }
    ui.inventory_rows.get((ly / row_h) as usize).copied().flatten()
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
    pub chronicles_tab: usize,
    pub feng_shui_overlay: bool,
    pub vi_keys: bool,
    pub touch_mode: bool,
    pub touch_tap_mode: u8,
    pub pending_tap_goal: Option<GridPos>,
    pub tutorial_banner_active: bool,
    pub floating_menu_origin: Option<(f32, f32)>,
    pub crafting_menu_origin: Option<(f32, f32)>,
    pub popup_menu_origin: Option<(f32, f32)>,
    pub inventory_origin_override: Option<(f32, f32)>,
    pub stop_explore_on_harvest: bool,
    pub stop_explore_on_npc: bool,
    pub victory_dismissed: bool,
    pub revision: u64,
    pub last_window: (f32, f32),
    pub last_menu_anchor: Option<(Option<GridPos>, (f32, f32))>,
    pub item_quickbar: [Option<String>; 4],
    pub pending_trade_open: Option<(u64, String)>,
    pub pending_dialogue_sid: Option<u64>,
    pub pending_storage_open: Option<u64>,
    pub active_storage_chest_sid: Option<u64>,
    pub last_craft_recipe: String,
    pub last_craft_material: String,
    pub pinned_recipes: std::collections::BTreeSet<String>,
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
            chronicles_tab: 0,
            feng_shui_overlay: false,
            vi_keys: false,
            touch_mode: false,
            touch_tap_mode: 0,
            pending_tap_goal: None,
            tutorial_banner_active: false,
            floating_menu_origin: None,
            crafting_menu_origin: None,
            popup_menu_origin: None,
            inventory_origin_override: None,
            stop_explore_on_harvest: false,
            stop_explore_on_npc: false,
            victory_dismissed: false,
            revision: 0,
            last_window: (1280.0, 720.0),
            last_menu_anchor: None,
            item_quickbar: [None, None, None, None],
            pending_trade_open: None,
            pending_dialogue_sid: None,
            pending_storage_open: None,
            active_storage_chest_sid: None,
            last_craft_recipe: String::new(),
            last_craft_material: String::new(),
            pinned_recipes: std::collections::BTreeSet::new(),
        }
    }
}

impl UiState {
    /// Reset transient UI state while preserving monotonic `revision` and user-dragged window positions.
    pub fn reset_with_info(&mut self, info: Vec<String>) {
        let next_rev = self.revision.saturating_add(1);
        let last_window = self.last_window;
        let fs_overlay = self.feng_shui_overlay;
        let vi_keys = self.vi_keys;
        let touch_mode = self.touch_mode;
        let touch_tap_mode = self.touch_tap_mode;
        let tutorial_banner_active = self.tutorial_banner_active;
        let floating_menu_origin = self.floating_menu_origin;
        let crafting_menu_origin = self.crafting_menu_origin;
        let popup_menu_origin = self.popup_menu_origin;
        let inventory_origin_override = self.inventory_origin_override;
        let stop_explore_on_harvest = self.stop_explore_on_harvest;
        let stop_explore_on_npc = self.stop_explore_on_npc;
        let item_quickbar = self.item_quickbar.clone();
        *self = Self {
            info,
            revision: next_rev,
            last_window,
            feng_shui_overlay: fs_overlay,
            vi_keys,
            touch_mode,
            touch_tap_mode,
            tutorial_banner_active,
            floating_menu_origin,
            crafting_menu_origin,
            popup_menu_origin,
            inventory_origin_override,
            stop_explore_on_harvest,
            stop_explore_on_npc,
            item_quickbar,
            ..Default::default()
        };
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
    pub kind: String,
    pub title: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub row_height: f32,
    pub padding: f32,
    pub rows: Vec<(String, bool)>,
    pub all_rows: Vec<(String, bool)>,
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

pub const HELP_NORMAL: &str = "Move: WASD+QEZC/arrows   Wait: .   Get: g   Inv: i   Look: x   Med: m   Cult: v   Craft: r   Profile: f   Quests: j   Family: t   Overworld: Tab   Sect: F6   Court: ]   Chronicles: F7   Nemeses: F8   Controls: ?/F1   Esc: Menu";
pub const HELP_LOOK: &str = "LOOK  move cursor: direction keys   x: inspect   t: travel here   Enter: actions menu   Esc: back";
pub const HELP_MENU: &str = "MENU  1-9, 0 or click: choose   Up/Down + Enter: select   PgUp/PgDn or wheel: scroll   Esc: close";
pub const HELP_INVENTORY: &str = "INVENTORY  a-z or click: item actions   PgUp/PgDn or [ ]: page   Esc: close";
pub const HELP_TARGET: &str = "AIM  direction keys or mouse   Tab: next target   Enter / t / left-click: confirm   Esc / right-click: cancel";
pub const HELP_PROFILE: &str = "STATUS  1-6 or Tab: switch tabs   p: Probe aura   Esc, f or click: close";
pub const HELP_MODAL: &str = "PANEL  Esc or click: close";


pub mod heaven_court_studio;
pub mod jianghu_studios;
mod menus;
mod modals;
pub mod profile_studio;
mod status;
pub mod studios;
pub mod studios_phase5;
pub mod world_sect_studios;
#[cfg(test)]
mod tests;

pub use menus::*;
pub use modals::*;
pub use status::*;

pub fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

