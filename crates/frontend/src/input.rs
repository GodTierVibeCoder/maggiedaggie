//! Engine-agnostic keyboard/mouse input router and top-level [`Frontend`] state.

use crate::game::{Game, default_save_path};
use crate::sprites::SpriteIndexLibrary;
use crate::ui::{
    ContextMenu, EndScreenSnapshot, HudSnapshot, InputMode, InventorySnapshot, MENU_MAX_ROWS, MenuCommand, MenuSnapshot,
    ModalSnapshot, PanelKind, ProfileSnapshot, TargetPurpose, UiState, build_end_screen, build_hud, build_item_menu,
    build_menu_snapshot, build_modal_with_tab, build_profile, build_tile_menu, execute, inventory_row_at, menu_contains,
    menu_row_at, next_target, pick_up_here, refresh_inventory_cache, system_menu,
};
use sim_core::content::{ModValidationReport, REFERENCE_PALETTE};
use sim_core::{Action, AdvanceOutcome, ContentRegistry, Direction, GridPos, WorldConfig};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

/// Renderer-agnostic key events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    A, B, C, D, E, F, G, H, I, J, K, L, M,
    N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
    Up, Down, Left, Right,
    Kp1, Kp2, Kp3, Kp4, Kp5, Kp6, Kp7, Kp8, Kp9,
    Period, Comma, Slash, Space, Enter, Escape, Tab,
    PageUp, PageDown, BracketLeft, BracketRight,
    F1, F2, F3, F5, F6, F7, F8, F9,
}

impl Key {
    pub fn direction(self) -> Option<Direction> {
        self.direction_with_vi(false)
    }

    pub fn direction_with_vi(self, vi_keys: bool) -> Option<Direction> {
        match self {
            Key::W | Key::Up | Key::Kp8 => Some(Direction::N),
            Key::S | Key::Down | Key::Kp2 => Some(Direction::S),
            Key::A | Key::Left | Key::Kp4 => Some(Direction::W),
            Key::D | Key::Right | Key::Kp6 => Some(Direction::E),
            Key::Q | Key::Kp7 => Some(Direction::NW),
            Key::E | Key::Kp9 => Some(Direction::NE),
            Key::Z | Key::Kp1 => Some(Direction::SW),
            Key::C | Key::Kp3 => Some(Direction::SE),
            Key::K if vi_keys => Some(Direction::N),
            Key::J if vi_keys => Some(Direction::S),
            Key::H if vi_keys => Some(Direction::W),
            Key::L if vi_keys => Some(Direction::E),
            Key::Y if vi_keys => Some(Direction::NW),
            Key::U if vi_keys => Some(Direction::NE),
            Key::B if vi_keys => Some(Direction::SW),
            Key::N if vi_keys => Some(Direction::SE),
            _ => None,
        }
    }

    pub fn menu_slot(self) -> Option<usize> {
        match self {
            Key::Digit1 => Some(0),
            Key::Digit2 => Some(1),
            Key::Digit3 => Some(2),
            Key::Digit4 => Some(3),
            Key::Digit5 => Some(4),
            Key::Digit6 => Some(5),
            Key::Digit7 => Some(6),
            Key::Digit8 => Some(7),
            Key::Digit9 => Some(8),
            Key::Digit0 => Some(9),
            _ => None,
        }
    }

    pub fn letter_index(self) -> Option<usize> {
        match self {
            Key::A => Some(0),
            Key::B => Some(1),
            Key::C => Some(2),
            Key::D => Some(3),
            Key::E => Some(4),
            Key::F => Some(5),
            Key::G => Some(6),
            Key::H => Some(7),
            Key::I => Some(8),
            Key::J => Some(9),
            Key::K => Some(10),
            Key::L => Some(11),
            Key::M => Some(12),
            Key::N => Some(13),
            Key::O => Some(14),
            Key::P => Some(15),
            Key::Q => Some(16),
            Key::R => Some(17),
            Key::S => Some(18),
            Key::T => Some(19),
            Key::U => Some(20),
            Key::V => Some(21),
            Key::W => Some(22),
            Key::X => Some(23),
            Key::Y => Some(24),
            Key::Z => Some(25),
            _ => None,
        }
    }
}

/// Complete engine-agnostic front-end state.
pub struct Frontend {
    pub game: Game,
    pub sprites: SpriteIndexLibrary,
    pub ui: UiState,
    seen_generation: u64,
    last_autosave_loc: (bool, u16, u8, String),
    last_cursor: Option<(f32, f32)>,
    seen_log_total: u64,
    audio_cues: VecDeque<&'static str>,
}

impl Frontend {
    pub fn load(
        mods_dir: &Path,
        seed: u64,
        biome_override: Option<String>,
        permadeath: bool,
        load_quicksave: bool,
        open_profile: bool,
    ) -> Result<Self, String> {
        let (content, mod_report) =
            sim_core::content::load_mods_dir_or_embedded(mods_dir).map_err(|e| e.to_string())?;
        let sprites = match content.palettes.get(REFERENCE_PALETTE) {
            Some(reference) => SpriteIndexLibrary::load(mods_dir, &reference.colors),
            None => SpriteIndexLibrary::default(),
        };
        let save_path = default_save_path(mods_dir);
        let config = WorldConfig { seed, biome: biome_override, ..Default::default() };
        Self::from_preloaded(content, mod_report, sprites, save_path, config, permadeath, load_quicksave, open_profile)
    }

    pub fn from_preloaded(
        content: ContentRegistry,
        mod_report: ModValidationReport,
        sprites: SpriteIndexLibrary,
        save_path: PathBuf,
        config: WorldConfig,
        permadeath: bool,
        load_quicksave: bool,
        open_profile: bool,
    ) -> Result<Self, String> {
        let mut game = Game::new_with_config(content, config, save_path, permadeath).map_err(|e| e.to_string())?;
        let has_mod_errors = !mod_report.errors.is_empty();
        game.mod_report = mod_report;
        let mut info = Vec::new();
        if load_quicksave {
            match game.load() {
                Ok(msg) => info.push(msg),
                Err(e) => info.push(format!("Load skipped: {e}")),
            }
        }
        let mut ui = UiState { info, ..Default::default() };
        if open_profile && let Some(player) = game.sim.player() {
            ui.mode = InputMode::Profile(player);
        } else if has_mod_errors {
            ui.mode = InputMode::Modal(PanelKind::ModReport);
        }
        let seen_generation = game.generation;
        let last_autosave_loc = game.travel_loc_key();
        let seen_log_total = game.sim.log().total();
        Ok(Self {
            game,
            sprites,
            ui,
            seen_generation,
            last_autosave_loc,
            last_cursor: None,
            seen_log_total,
            audio_cues: VecDeque::new(),
        })
    }

    /// Construct a live [`Frontend`] directly from an already-parsed [`sim_core::SaveGame`].
    pub fn from_save(
        content: ContentRegistry,
        mod_report: ModValidationReport,
        sprites: SpriteIndexLibrary,
        save_path: PathBuf,
        save: &sim_core::SaveGame,
        permadeath: bool,
        status_msg: Option<String>,
    ) -> Result<Self, String> {
        let mut sim = sim_core::Simulation::load(content.clone(), save).map_err(|e| e.to_string())?;
        let outcome = sim.advance_until_input();
        let sect_mode = save.summary_with_content(Some(&content)).sect_mode;
        let game = Game {
            sim,
            content,
            seed: save.seed,
            biome_override: None,
            sect_mode,
            character: None,
            outcome,
            generation: 1,
            revision: 1,
            save_path,
            permadeath,
            autosave_enabled: false,
            mod_report,
        };
        let mut info = Vec::new();
        if let Some(m) = status_msg {
            info.push(m);
        }
        let ui = UiState { info, ..Default::default() };
        let seen_generation = game.generation;
        let last_autosave_loc = game.travel_loc_key();
        let seen_log_total = game.sim.log().total();
        Ok(Self {
            game,
            sprites,
            ui,
            seen_generation,
            last_autosave_loc,
            last_cursor: None,
            seen_log_total,
            audio_cues: VecDeque::new(),
        })
    }

    pub fn has_audio_cues(&self) -> bool {
        !self.audio_cues.is_empty()
    }

    pub fn drain_audio_cues(&mut self) -> Vec<&'static str> {
        self.audio_cues.drain(..).collect()
    }

    /// Overlay tiles (ground FX, active formations, plus toggleable V4.4 Feng Shui room aura tint/banners).
    pub fn overlay_views(&self) -> Vec<sim_core::sim::OverlayCellView> {
        let mut out = self.game.sim.overlay_views();
        if self.ui.feng_shui_overlay {
            use sim_core::dongfu::FengShuiGrade;
            for r in self.game.sim.inspect_feng_shui_rooms() {
                let clash = r.report.element_clash || r.report.scorching_wood_clash || r.report.molten_slag_clash;
                let (glyph, pal) = match (r.report.grade, clash) {
                    (_, true) | (FengShuiGrade::BalefulYinLair, _) => ('!', 27u8),
                    (FengShuiGrade::SupremeGrottoHeaven, false) => ('*', 29u8),
                    (FengShuiGrade::AuspiciousAbode, false) => ('+', 20u8),
                    (FengShuiGrade::BalancedChamber, false) => ('o', 22u8),
                };
                let label = format!("Feng Shui: {} ({})", r.report.room_role.label(), r.report.grade.label());
                for c in r.cells {
                    let banner = (c == r.center).then(|| {
                        format!(
                            "{} [{} {:+}]",
                            r.report.room_role.label(),
                            r.report.grade.short_label(),
                            r.report.score
                        )
                    });
                    out.push(sim_core::sim::OverlayCellView {
                        pos: c,
                        glyph,
                        palette_index: pal,
                        label: label.clone(),
                        sprite: None,
                        banner,
                    });
                }
            }
        }
        out
    }

    fn record_turn_cues(&mut self, prev_pos: Option<GridPos>) {
        let total = self.game.sim.log().total();
        let diff = total.saturating_sub(self.seen_log_total).min(8) as usize;
        if diff > 0 {
            let entries: Vec<String> = self
                .game
                .sim
                .log()
                .entries()
                .rev()
                .take(diff)
                .map(|e| e.text.to_lowercase())
                .collect();
            for txt in entries.into_iter().rev() {
                if txt.contains("break through") || txt.contains("ascend") {
                    self.audio_cues.push_back("breakthrough");
                } else if txt.contains("tribulation") || txt.contains("lightning") {
                    self.audio_cues.push_back("tribulation");
                } else if txt.contains("alarm") || txt.contains("gong") || txt.contains("palace coup") {
                    self.audio_cues.push_back("gong_alarm");
                } else if txt.contains("slays") || txt.contains("killed") || txt.contains("falls dead") || txt.contains("perish") {
                    self.audio_cues.push_back("death_gong");
                } else if txt.contains("crit") || txt.contains("critical") || txt.contains("shatter") {
                    self.audio_cues.push_back("crit");
                } else if txt.contains("parr") || txt.contains("deflect") || txt.contains("block") {
                    self.audio_cues.push_back("parry");
                } else if txt.contains("slash") || txt.contains("sword") || txt.contains("saber") || txt.contains("blade") {
                    self.audio_cues.push_back("blade_slash");
                } else if txt.contains("quest complete") || txt.contains("bounty claimed") || txt.contains("chapter complete") {
                    self.audio_cues.push_back("quest_chime");
                } else if txt.contains("auction") || txt.contains("gavel") || txt.contains("sold to") {
                    self.audio_cues.push_back("auction_gavel");
                } else if txt.contains("teleport array") || txt.contains("spirit-vein") || txt.contains("spirit vein") || txt.contains("formation activates") || txt.contains("array hums") {
                    self.audio_cues.push_back("array_hum");
                } else if txt.contains("pouch")
                    || txt.contains("pocket")
                    || txt.contains("buy the ")
                    || txt.contains("sell the ")
                    || txt.contains("copper")
                    || txt.contains("spirit stone")
                {
                    self.audio_cues.push_back("coin");
                } else if txt.contains("die") || txt.contains("deviation") || txt.contains("crippled") {
                    self.audio_cues.push_back("danger");
                } else if txt.contains("hit") || txt.contains("strikes") {
                    self.audio_cues.push_back("hit");
                } else if txt.contains("unleash") || txt.contains("ray") || txt.contains("palm") || txt.contains("bolt") {
                    self.audio_cues.push_back("technique");
                } else if txt.contains("meditat") {
                    self.audio_cues.push_back("meditate");
                } else if txt.contains("craft") || txt.contains("forged") || txt.contains("brewed") || txt.contains("refined") || txt.contains("salvage") {
                    self.audio_cues.push_back("craft");
                } else if txt.contains("scroll") || txt.contains("inscription") || txt.contains("stele") || txt.contains("mural") || txt.contains("memorial") || txt.contains("edict") {
                    self.audio_cues.push_back("scroll_read");
                } else if txt.contains("pill") || txt.contains("elixir") || txt.contains("drink") || txt.contains("wine") {
                    self.audio_cues.push_back("potion");
                } else if txt.contains("door") || txt.contains("gate") || txt.contains("curtain") {
                    self.audio_cues.push_back("door");
                } else if txt.contains("pick up") || txt.contains("harvest") {
                    self.audio_cues.push_back("pickup");
                }
            }
        }
        self.seen_log_total = total;
        if let Some(p) = prev_pos
            && let Some(now) = self.game.sim.player_pos()
            && now != p
        {
            use sim_core::grid::Tile;
            let biome = self.game.sim.biome().id.as_str();
            let tile = self
                .game
                .sim
                .world()
                .get_resource::<sim_core::grid::TileMap>()
                .map(|m| m.get(now));
            let step_cue = match tile {
                Some(Tile::CanalWater | Tile::SwiftRiver | Tile::HotSpring | Tile::LotusPond) => "step_water",
                Some(Tile::WoodFloor | Tile::Bridge) => "step_wood",
                Some(Tile::TallGrass | Tile::SpiritPaddy | Tile::BambooGrove) => "step_grass",
                Some(
                    Tile::PavedRoad
                    | Tile::JadeFloor
                    | Tile::StoneSteps
                    | Tile::StairsUp
                    | Tile::StairsDown
                    | Tile::Floor,
                ) => "step_stone",
                _ if biome.contains("frozen") || biome.contains("snow") => "step_snow",
                _ => "step",
            };
            self.audio_cues.push_back(step_cue);
        }
        while self.audio_cues.len() > 8 {
            self.audio_cues.pop_front();
        }
    }

    pub fn is_auto_running(&mut self) -> bool {
        self.game.is_auto_running()
    }

    pub fn step_auto(&mut self) {
        let prev_pos = self.game.sim.player_pos();
        self.game.step_auto();
        if self.game.is_auto_running() && self.game.sim.is_exploring() {
            let mut pause_reason: Option<String> = None;
            if self.ui.stop_explore_on_harvest && let Some(ppos) = self.game.sim.player_pos() {
                for er in self.game.sim.world().iter_entities() {
                    if let (Some(pos), Some(hn)) = (
                        er.get::<GridPos>(),
                        er.get::<sim_core::components::HarvestableNode>(),
                    )
                        && hn.remaining > 0
                        && ppos.chebyshev(*pos) <= 3
                        && self.game.sim.is_visible(*pos)
                    {
                        let name = er
                            .get::<sim_core::components::DisplayName>()
                            .map_or_else(|| hn.node_kind.clone(), |d| d.0.clone());
                        pause_reason = Some(format!("Auto-explore paused near harvestable {name}."));
                        break;
                    }
                }
            }
            if pause_reason.is_none() && self.ui.stop_explore_on_npc && let Some(ppos) = self.game.sim.player_pos() {
                for v in self.game.sim.entity_views() {
                    if v.visible && v.is_creature && !v.dead && !v.is_player && !v.hostile && ppos.chebyshev(v.pos) <= 5 {
                        pause_reason = Some(format!("Auto-explore paused near {}.", v.name));
                        break;
                    }
                }
            }
            if let Some(reason) = pause_reason {
                self.game.cancel_auto();
                self.ui.info = vec![reason];
                self.ui.revision = self.ui.revision.saturating_add(1);
            }
        }
        self.sync_generation();
        self.maybe_autosave_on_travel();
        self.record_turn_cues(prev_pos);
    }

    pub fn maybe_autosave_on_travel(&mut self) {
        if self.game.sim.world_state().active_skirmish.is_some()
            || self.game.sim.diyu_continuity().in_diyu_trial
        {
            return;
        }
        let cur_loc = self.game.travel_loc_key();
        if cur_loc != self.last_autosave_loc {
            self.last_autosave_loc = cur_loc;
            let _ = self.game.autosave();
        }
    }

    pub fn ui_revision(&self) -> u64 {
        self.game.revision + self.ui.revision
    }

    pub fn map_revision(&self) -> u64 {
        self.game.generation
    }

    pub fn sync_generation(&mut self) {
        if self.seen_generation != self.game.generation {
            self.ui.mode = InputMode::Normal;
            self.ui.menu = None;
            self.seen_generation = self.game.generation;
            self.ui.revision += 1;
        }
    }

    pub fn blocks_movement_repeat(&self) -> bool {
        self.ui.menu.is_some() || matches!(self.ui.mode, InputMode::Inventory | InputMode::Profile(_) | InputMode::Modal(_))
    }

    pub fn handle_key(&mut self, key: Key, shift: bool) {
        self.sync_generation();
        if self.game.is_auto_running() {
            self.game.cancel_auto();
            self.ui.info = vec!["Interrupted.".to_string()];
            self.ui.revision += 1;
            self.audio_cues.push_back("ui_click");
            return;
        }
        let prev_pos = self.game.sim.player_pos();
        let prev_ui = (self.ui.mode, self.ui.menu.is_some());
        if key == Key::F5 {
            execute(&mut self.game, &mut self.ui, MenuCommand::NewWorld);
            return;
        }
        if self.game.sim.realm_cleared() && !self.ui.victory_dismissed && self.game.outcome != AdvanceOutcome::PlayerDead {
            self.ui.victory_dismissed = true;
            self.ui.revision += 1;
            return;
        }
        if key == Key::F2 {
            execute(&mut self.game, &mut self.ui, MenuCommand::Save);
            return;
        }
        if key == Key::F3 {
            execute(&mut self.game, &mut self.ui, MenuCommand::Load);
            return;
        }

        if let Some(menu) = self.ui.menu.as_mut() {
            if key == Key::Escape {
                self.ui.menu = None;
                self.ui.last_menu_anchor = None;
                self.ui.revision += 1;
                return;
            }
            if matches!(key, Key::Down | Key::Kp2) {
                menu.move_selection(1);
                self.ui.revision += 1;
                return;
            }
            if matches!(key, Key::Up | Key::Kp8) {
                menu.move_selection(-1);
                self.ui.revision += 1;
                return;
            }
            if key == Key::PageDown {
                menu.scroll_by(MENU_MAX_ROWS as i32);
                self.ui.revision += 1;
                return;
            }
            if key == Key::PageUp {
                menu.scroll_by(-(MENU_MAX_ROWS as i32));
                self.ui.revision += 1;
                return;
            }
            let picked = if key == Key::Enter {
                menu.hovered.and_then(|i| menu.items.get(i).cloned())
            } else {
                let scroll = menu.scroll;
                key.menu_slot()
                    .filter(|i| scroll + i < menu.visible().end)
                    .and_then(|i| menu.items.get(scroll + i).cloned())
            };
            if let Some(item) = picked {
                let anchor = (menu.tile, menu.origin);
                self.ui.menu = None;
                self.ui.last_menu_anchor = Some(anchor);
                execute(&mut self.game, &mut self.ui, item.command);
                if self.ui.menu.is_none() {
                    self.ui.last_menu_anchor = None;
                }
            }
            return;
        }

        if let InputMode::Profile(who) = self.ui.mode {
            let num_tabs = crate::ui::PROFILE_TABS.len();
            if let Some(slot) = key.menu_slot()
                && slot < num_tabs
            {
                self.ui.profile_tab = slot;
                self.ui.revision += 1;
            } else if matches!(key, Key::Tab | Key::Right | Key::BracketRight) && !shift {
                self.ui.profile_tab = (self.ui.profile_tab + 1) % num_tabs;
                self.ui.revision += 1;
            } else if (key == Key::Tab && shift) || matches!(key, Key::Left | Key::BracketLeft) {
                self.ui.profile_tab = (self.ui.profile_tab + num_tabs - 1) % num_tabs;
                self.ui.revision += 1;
            } else if key == Key::P && self.game.sim.player() != Some(who) {
                execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::Probe(who)));
                self.ui.mode = InputMode::Profile(who);
                self.ui.revision += 1;
                self.sync_generation();
                self.record_turn_cues(prev_pos);
            } else if matches!(key, Key::Escape | Key::F) {
                self.ui.mode = InputMode::Normal;
                self.ui.revision += 1;
            }
            return;
        }
        if let InputMode::Modal(kind) = self.ui.mode {
            if kind == PanelKind::Chronicles {
                if let Some(slot) = key.menu_slot().filter(|s| *s < 5) {
                    self.ui.chronicles_tab = slot;
                    self.ui.revision += 1;
                    return;
                } else if matches!(key, Key::Tab | Key::Right | Key::BracketRight) {
                    self.ui.chronicles_tab = (self.ui.chronicles_tab + 1) % 5;
                    self.ui.revision += 1;
                    return;
                } else if matches!(key, Key::Left | Key::BracketLeft) {
                    self.ui.chronicles_tab = (self.ui.chronicles_tab + 4) % 5;
                    self.ui.revision += 1;
                    return;
                }
            }
            if kind == PanelKind::QuestLog
                && let Some(slot) = key.menu_slot()
            {
                let picked = self.game.sim.quest_log().quests.get(slot).map(|q| (q.id, q.status));
                if let Some((qid, status)) = picked {
                    match status {
                        sim_core::quests::QuestStatus::Available => {
                            execute(&mut self.game, &mut self.ui, MenuCommand::AcceptQuest(qid));
                            return;
                        }
                        sim_core::quests::QuestStatus::Completed => {
                            execute(&mut self.game, &mut self.ui, MenuCommand::ClaimQuestReward(qid));
                            return;
                        }
                        _ => {
                            self.ui.info = vec!["Quest is already Active or Completed.".to_string()];
                            self.ui.revision += 1;
                            return;
                        }
                    }
                }
            }
            if kind == PanelKind::ImperialCourt
                && let Some(slot) = key.menu_slot()
            {
                use sim_core::mortal_empire::ImperialAction;
                let act = match slot {
                    0 => Some(ImperialAction::TakeImperialExam),
                    1 => Some(ImperialAction::EnlistOrPromoteMilitary),
                    2 => Some(ImperialAction::ToggleWarFormation),
                    3 => Some(ImperialAction::PoliceRogueCultivators),
                    4 => Some(ImperialAction::BackPrince(0)),
                    5 => Some(ImperialAction::CurbEunuchsAndConsorts),
                    6 => Some(ImperialAction::BecomeStatePreceptor),
                    7 => Some(ImperialAction::SuppressRebellion),
                    8 => Some(ImperialAction::UsurpDragonThrone),
                    _ => None,
                };
                if let Some(a) = act {
                    execute(&mut self.game, &mut self.ui, MenuCommand::ImperialAct(a));
                    return;
                }
            }
            if kind == PanelKind::AscensionPaths
                && let Some(slot) = key.menu_slot()
            {
                use sim_core::ascension_paths::{AscensionPathAction, CrucibleHazard};
                let act = match slot {
                    0 => Some(AscensionPathAction::FeastBeastMeat),
                    1 => Some(AscensionPathAction::BoilingYaoBloodBath),
                    2 => Some(AscensionPathAction::ToggleWeightedShackles),
                    3 => Some(AscensionPathAction::TemperInHazard(CrucibleHazard::LavaCrucible)),
                    4 => Some(AscensionPathAction::BreakthroughBodyRealm),
                    5 => Some(AscensionPathAction::PunchAscensionThunder),
                    6 => Some(AscensionPathAction::RefineSoulSense),
                    7 => Some(AscensionPathAction::EnterMindSea),
                    8 => Some(AscensionPathAction::ConquerOrExitMindSea),
                    _ => None,
                };
                if let Some(a) = act {
                    execute(&mut self.game, &mut self.ui, MenuCommand::AscensionPathAct(a));
                    return;
                }
            }
            if kind == PanelKind::TianjiScrolls
                && let Some(slot) = key.menu_slot()
            {
                use sim_core::tianji_scrolls::TianjiAction;
                let act = match slot {
                    0 => Some(TianjiAction::BuyTianjiBooklet),
                    1 => Some(TianjiAction::InspectNoticeBoard),
                    2 => Some(TianjiAction::ToggleThousandFacesMask),
                    3 => Some(TianjiAction::ClaimFeatEpithet),
                    4 => Some(TianjiAction::PlantFalseRumor(1)),
                    5 => Some(TianjiAction::HireShadowPavilion(6)),
                    6 => Some(TianjiAction::LaunchCrusadeCoalition),
                    7 => Some(TianjiAction::ChallengeRankedTianjiao(0)),
                    8 => Some(TianjiAction::EnterContinentalGrandTournament),
                    _ => None,
                };
                if let Some(a) = act {
                    execute(&mut self.game, &mut self.ui, MenuCommand::TianjiAct(a));
                    return;
                }
            }
            if kind == PanelKind::FactionDiplomacy
                && let Some(slot) = key.menu_slot()
            {
                use sim_core::faction_wars::WarDiplomacyAction as W;
                let has_siege = self.game.sim.diplomacy().active_siege.is_some();
                let act = match slot {
                    0 => Some(W::SignAlliance(0)),
                    1 => Some(W::SignNonAggression(1)),
                    2 => Some(W::BrokerMarriageTreaty(2)),
                    3 => Some(W::CollectTributeOrTax(1)),
                    4 => Some(W::PostWarBounty(4)),
                    5 => Some(W::DispatchOrEscortCaravan),
                    6 => Some(W::InterceptRivalCaravan),
                    7 => Some(W::CaptureOrRaidSite(3)),
                    8 => Some(if has_siege { W::AdvanceSiegeWave } else { W::LaunchMountainGateSiege(true) }),
                    _ => None,
                };
                if let Some(a) = act {
                    execute(&mut self.game, &mut self.ui, MenuCommand::WarDiplomacyAct(a));
                    return;
                }
            }
            if kind == PanelKind::AlchemyNatal
                && let Some(slot) = key.menu_slot()
            {
                use sim_core::natal_alchemy::{CauldronFire, NatalAlchemyAction as N, QuenchMedium};
                let act = match slot {
                    0 => Some(N::BrewEmergentCauldron(CauldronFire::FierceYangFire)),
                    1 => Some(N::BrewEmergentCauldron(CauldronFire::HeavenlyOverdrive)),
                    2 => Some(N::CustomQuenchGear(QuenchMedium::YaoBloodQuench)),
                    3 => Some(N::ForgeOrNurtureNatalFabao),
                    4 => Some(N::ProjectArtifactSpiritAvatar),
                    5 => Some(N::RefineMemoryCorpsePuppet),
                    6 => Some(N::CultivateHundredVenomGu),
                    7 => Some(N::CookYaoHotpotAndWine),
                    8 => Some(N::PlayZitherAndCalligraphy(false)),
                    _ => None,
                };
                if let Some(a) = act {
                    execute(&mut self.game, &mut self.ui, MenuCommand::NatalAlchemyAct(a));
                    return;
                }
            }
            if kind == PanelKind::PhysicianArts
                && let Some(slot) = key.menu_slot()
            {
                use sim_core::martial_medicine::{AcupointKind, AoeShape, MartialMedicineAction as M};
                use sim_core::surfaces::FivePhaseReaction as F;
                let act = match slot {
                    0 => Some(M::TriggerTileChemistry(F::LightningOverWater)),
                    1 => Some(M::TriggerTileChemistry(F::IgniteAlcoholGourd)),
                    2 => Some(M::TriggerTileChemistry(F::ShatterCavePillar)),
                    3 => Some(M::DianxueStrike(AcupointKind::MuteMeridian)),
                    4 => Some(M::DianxueStrike(AcupointKind::DelayedInternalRupture)),
                    5 => Some(M::AdministerThreeCorpseLeash),
                    6 => Some(M::PhysicianAcupuncture(false)),
                    7 => Some(M::ExecuteComboStrike(AoeShape::Cone)),
                    8 => Some(M::TemperAndBreedBloodline),
                    _ => None,
                };
                if let Some(a) = act {
                    execute(&mut self.game, &mut self.ui, MenuCommand::MartialMedicineAct(a));
                    return;
                }
            }
            if kind == PanelKind::EcologyDivination
                && let Some(slot) = key.menu_slot()
            {
                use sim_core::ecology_phenomena::PhenomenaAction as P;
                let act = match slot {
                    0 => Some(P::MigrateAndCheckBeastTide(0)),
                    1 => Some(P::HatchOrEvolveFamiliar),
                    2 => Some(P::CrossBreedSpiritHerbs),
                    3 => Some(P::HuntSentientFlame),
                    4 => Some(P::VisitMidnightGhostMarket),
                    5 => Some(P::ExploreMirageCity),
                    6 => Some(P::HarvestHeavenfallMeteor),
                    7 => Some(P::AdvanceMijingScramble),
                    8 => Some(P::CastHexagramDivination(false)),
                    _ => None,
                };
                if let Some(a) = act {
                    execute(&mut self.game, &mut self.ui, MenuCommand::EcologyPhenomenaAct(a));
                    return;
                }
            }
            if kind == PanelKind::CelestialDiyu
                && let Some(slot) = key.menu_slot()
            {
                use sim_core::diyu_celestial::CelestialDiyuAction as C;
                let act = match slot {
                    0 => Some(C::SurveyPlaneOverworldAndPhysics(1)),
                    1 => Some(C::EngageCelestialPolity(0, false)),
                    2 => Some(C::EstablishLowerWorldFaithFiefdom),
                    3 => Some(C::MaterializeAtAscensionPool),
                    4 => Some(C::AttendMillennialPeachBanquet),
                    5 => Some(C::StagePeachAndPillVaultHeist),
                    6 => Some(C::UsurpCelestialEmperor),
                    7 => Some(C::SetCrossWorldTimeDilation(60)),
                    8 => Some(C::DescendYellowSpringsSoulRescue),
                    _ => None,
                };
                if let Some(a) = act {
                    execute(&mut self.game, &mut self.ui, MenuCommand::CelestialDiyuAct(a));
                    return;
                }
            }
            if key == Key::Escape
                || (key == Key::F7 && kind == PanelKind::Chronicles)
                || (key == Key::F8 && kind == PanelKind::NemesisBoard)
                || (key == Key::F6 && kind == PanelKind::SectOverview)
                || (key == Key::BracketRight && kind == PanelKind::HeavenlyCourt)
                || (key == Key::BracketLeft && kind == PanelKind::ModReport)
                || (shift && key == Key::M && kind == PanelKind::WorldAtlas)
                || (key == Key::J && (shift || !self.ui.vi_keys) && kind == PanelKind::QuestLog)
                || (shift && key == Key::I && kind == PanelKind::ImperialCourt)
                || (shift && key == Key::B && kind == PanelKind::AscensionPaths)
                || (shift && key == Key::L && kind == PanelKind::TianjiScrolls)
                || (shift && key == Key::W && kind == PanelKind::FactionDiplomacy)
                || (shift && key == Key::N && kind == PanelKind::AlchemyNatal)
                || (shift && key == Key::P && kind == PanelKind::PhysicianArts)
                || (shift && key == Key::E && kind == PanelKind::EcologyDivination)
                || (shift && key == Key::U && kind == PanelKind::CelestialDiyu)
                || ((key == Key::F1 || (shift && key == Key::Slash)) && kind == PanelKind::Controls)
            {
                self.ui.mode = InputMode::Normal;
                self.ui.revision += 1;
            }
            return;
        }
        if key == Key::F1 {
            self.ui.menu = None;
            execute(&mut self.game, &mut self.ui, MenuCommand::OpenControls);
            return;
        }
        if self.ui.mode == InputMode::Inventory {
            if key == Key::Escape {
                self.ui.mode = InputMode::Normal;
                self.ui.revision += 1;
                return;
            }
            let pages = self.ui.inventory_pages.max(1);
            if matches!(key, Key::PageDown | Key::BracketRight) {
                self.ui.inventory_page = (self.ui.inventory_page + 1) % pages;
                self.ui.revision += 1;
                return;
            }
            if matches!(key, Key::PageUp | Key::BracketLeft) {
                self.ui.inventory_page = (self.ui.inventory_page + pages - 1) % pages;
                self.ui.revision += 1;
                return;
            }
            if let Some(item) = key.letter_index().and_then(|i| self.ui.inventory_letters.get(i).copied()) {
                let items = build_item_menu(&mut self.game, item);
                self.ui.menu = Some(ContextMenu::new(None, None, items));
                self.ui.revision += 1;
            }
            return;
        }

        let dir = key.direction_with_vi(self.ui.vi_keys);
        match self.ui.mode {
            InputMode::Look => {
                if key == Key::Escape {
                    self.ui.mode = InputMode::Normal;
                    self.ui.info.clear();
                    self.ui.revision += 1;
                } else if let Some(dir) = dir {
                    let next = self.ui.look_cursor.step(dir);
                    if self.game.sim.tile_map().in_bounds(next) {
                        self.ui.look_cursor = next;
                        self.ui.info = self.game.sim.describe_tile(next);
                        self.ui.revision += 1;
                    }
                } else if key == Key::X {
                    self.ui.info = self.game.sim.describe_tile(self.ui.look_cursor);
                    self.ui.revision += 1;
                } else if key == Key::T {
                    let goal = self.ui.look_cursor;
                    self.ui.mode = InputMode::Normal;
                    execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::TravelTo(goal)));
                } else if key == Key::Enter {
                    let tile = self.ui.look_cursor;
                    let items = build_tile_menu(&mut self.game, tile);
                    self.ui.menu = Some(ContextMenu::new(Some(tile), None, items));
                    self.ui.revision += 1;
                }
            }
            InputMode::Normal => {
                if shift && key == Key::Period {
                    if self.game.sim.in_overworld_map() {
                        execute(&mut self.game, &mut self.ui, MenuCommand::EnterLocalTile);
                    } else {
                        execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::Descend));
                    }
                } else if key == Key::Enter && self.game.sim.in_overworld_map() {
                    execute(&mut self.game, &mut self.ui, MenuCommand::EnterLocalTile);
                } else if shift && key == Key::Comma {
                    execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::Ascend));
                } else if key == Key::J && (shift || !self.ui.vi_keys) {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenQuestLog);
                } else if shift && key == Key::I {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenImperialCourt);
                } else if shift && key == Key::B {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenAscensionPaths);
                } else if shift && key == Key::L {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenTianjiScrolls);
                } else if shift && key == Key::W {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenFactionDiplomacy);
                } else if shift && key == Key::N {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenAlchemyNatal);
                } else if shift && key == Key::E {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenEcologyDivination);
                } else if shift && key == Key::U {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenCelestialDiyu);
                } else if let Some(dir) = dir {
                    execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::Move(dir)));
                } else if matches!(key, Key::Period | Key::Space | Key::Kp5) {
                    execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::Wait));
                } else if matches!(key, Key::G | Key::Comma) {
                    pick_up_here(&mut self.game, &mut self.ui);
                } else if key == Key::Escape {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenSystem);
                } else if key == Key::I {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenInventory);
                } else if shift && key == Key::M {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenWorldAtlas);
                } else if key == Key::M {
                    execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::Meditate));
                } else if key == Key::O {
                    execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::Explore));
                } else if shift && key == Key::P {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenPhysicianArts);
                } else if key == Key::P {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenCollectSettings);
                } else if key == Key::V {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenCultivation);
                } else if key == Key::R {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenCrafting);
                } else if key == Key::T {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenFamilyTree);
                } else if key == Key::Tab {
                    if self.game.sim.in_overworld_map() || self.game.sim.current_floor() != 0 {
                        execute(&mut self.game, &mut self.ui, MenuCommand::OpenOverworld);
                    } else {
                        execute(&mut self.game, &mut self.ui, MenuCommand::EnterOverworld);
                    }
                } else if key == Key::F6 {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenSectMenu);
                } else if key == Key::F7 {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenChronicles);
                } else if key == Key::F8 {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenNemesisBoard);
                } else if key == Key::F9 {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenArchitectMenu);
                } else if key == Key::BracketRight {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenHeavenlyCourtMenu);
                } else if key == Key::BracketLeft {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenModReport);
                } else if shift && key == Key::Slash {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenControls);
                } else if shift && key == Key::F {
                    execute(&mut self.game, &mut self.ui, MenuCommand::ToggleFengShuiOverlay);
                } else if key == Key::H && (shift || !self.ui.vi_keys) {
                    execute(&mut self.game, &mut self.ui, MenuCommand::CycleMartialStance);
                    self.audio_cues.push_back("stance_shift");
                } else if key == Key::F
                    && let Some(player) = self.game.sim.player()
                {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenProfile(player));
                } else if let Some(slot) = key.menu_slot().filter(|s| *s < 9) {
                    execute(&mut self.game, &mut self.ui, MenuCommand::BeginTechnique(slot as u8));
                } else if key == Key::X
                    && let Some(pos) = self.game.sim.player_pos()
                {
                    self.ui.mode = InputMode::Look;
                    self.ui.look_cursor = pos;
                    self.ui.info = self.game.sim.describe_tile(pos);
                    self.ui.revision += 1;
                }
            }
            InputMode::Targeting(purpose) => {
                if key == Key::Escape {
                    self.ui.mode = InputMode::Normal;
                    self.ui.info.clear();
                    self.ui.revision += 1;
                } else if let Some(dir) = dir {
                    let next = self.ui.look_cursor.step(dir);
                    if self.game.sim.tile_map().in_bounds(next) {
                        self.ui.look_cursor = next;
                        self.ui.revision += 1;
                    }
                } else if key == Key::Tab {
                    self.ui.look_cursor = next_target(&mut self.game, self.ui.look_cursor).unwrap_or(self.ui.look_cursor);
                    self.ui.revision += 1;
                } else if matches!(key, Key::Enter | Key::T | Key::F) {
                    let target = self.ui.look_cursor;
                    self.ui.mode = InputMode::Normal;
                    execute(&mut self.game, &mut self.ui, MenuCommand::Act(aimed_action(purpose, target)));
                }
            }
            InputMode::Inventory | InputMode::Profile(_) | InputMode::Modal(_) => {}
        }
        self.sync_generation();
        self.maybe_autosave_on_travel();
        self.clamp_open_menu();
        self.record_turn_cues(prev_pos);
        if prev_ui != (self.ui.mode, self.ui.menu.is_some()) && self.audio_cues.is_empty() {
            self.audio_cues.push_back("ui_open");
        }
    }

    pub fn set_touch_options(&mut self, touch_mode: bool, tap_mode: u8) {
        self.ui.touch_mode = touch_mode;
        self.ui.touch_tap_mode = tap_mode.min(3);
        if tap_mode != 1 {
            self.ui.pending_tap_goal = None;
        }
        self.clamp_open_menu();
        self.ui.revision = self.ui.revision.saturating_add(1);
    }

    pub fn set_explore_stop_prefs(&mut self, stop_on_harvest: bool, stop_on_npc: bool) {
        self.ui.stop_explore_on_harvest = stop_on_harvest;
        self.ui.stop_explore_on_npc = stop_on_npc;
    }

    pub fn set_viewport_size(&mut self, vw: f32, vh: f32) {
        let next = (vw.max(240.0), vh.max(220.0));
        if (self.ui.last_window.0 - next.0).abs() > 0.5 || (self.ui.last_window.1 - next.1).abs() > 0.5 {
            self.ui.last_window = next;
            self.clamp_open_menu();
        }
    }

    fn clamp_open_menu(&mut self) {
        let window = self.ui.last_window;
        let touch = self.ui.touch_mode;
        let tut = self.game.sim.tutorial_state();
        let tut_active = tut.active && !tut.completed;
        self.ui.tutorial_banner_active = tut_active;
        let slot_override = self.ui.menu.as_ref().and_then(|m| match m.slot {
            crate::ui::WindowSlot::Crafting => self.ui.crafting_menu_origin,
            crate::ui::WindowSlot::ActionMenu => self.ui.floating_menu_origin,
            crate::ui::WindowSlot::ContextPopup => self.ui.popup_menu_origin,
            crate::ui::WindowSlot::Sect => self.ui.floating_menu_origin,
        });
        if let Some(menu) = self.ui.menu.as_mut() {
            menu.apply_layout_with(window, touch, tut_active, slot_override);
            self.ui.last_menu_anchor = Some((menu.tile, menu.origin));
        }
    }

    pub fn set_window_position(&mut self, kind: &str, x: f32, y: f32, vw: f32, vh: f32) {
        self.set_viewport_size(vw, vh);
        match kind {
            "crafting" => {
                self.ui.crafting_menu_origin = Some((x, y));
                if let Some(menu) = self.ui.menu.as_mut()
                    && menu.slot == crate::ui::WindowSlot::Crafting
                {
                    menu.pinned_origin = Some((x, y));
                }
                self.clamp_open_menu();
            }
            "popup" => {
                self.ui.popup_menu_origin = Some((x, y));
                if let Some(menu) = self.ui.menu.as_mut()
                    && menu.slot == crate::ui::WindowSlot::ContextPopup
                {
                    menu.pinned_origin = Some((x, y));
                }
                self.clamp_open_menu();
            }
            "menu" => {
                if let Some(menu) = self.ui.menu.as_mut() {
                    menu.pinned_origin = Some((x, y));
                    match menu.slot {
                        crate::ui::WindowSlot::Crafting => self.ui.crafting_menu_origin = Some((x, y)),
                        crate::ui::WindowSlot::ActionMenu => self.ui.floating_menu_origin = Some((x, y)),
                        crate::ui::WindowSlot::ContextPopup => self.ui.popup_menu_origin = Some((x, y)),
                        crate::ui::WindowSlot::Sect => self.ui.floating_menu_origin = Some((x, y)),
                    }
                } else {
                    self.ui.floating_menu_origin = Some((x, y));
                }
                self.clamp_open_menu();
            }
            "inventory" => {
                self.ui.inventory_origin_override = Some((x, y));
            }
            "reset" => {
                self.ui.floating_menu_origin = None;
                self.ui.crafting_menu_origin = None;
                self.ui.popup_menu_origin = None;
                self.ui.inventory_origin_override = None;
                if let Some(menu) = self.ui.menu.as_mut() {
                    menu.pinned_origin = None;
                }
                self.clamp_open_menu();
            }
            _ => {}
        }
        self.ui.revision = self.ui.revision.saturating_add(1);
    }

    fn open_menu_at(&mut self, tile: Option<GridPos>, anchor: Option<((f32, f32), (f32, f32))>, items: Vec<crate::ui::MenuItem>) {
        let tut = self.game.sim.tutorial_state();
        let tut_active = tut.active && !tut.completed;
        self.ui.tutorial_banner_active = tut_active;
        let mut menu = ContextMenu::new(tile, anchor, items);
        let slot_override = match menu.slot {
            crate::ui::WindowSlot::Crafting => self.ui.crafting_menu_origin,
            crate::ui::WindowSlot::ActionMenu => self.ui.floating_menu_origin,
            crate::ui::WindowSlot::ContextPopup => self.ui.popup_menu_origin,
            crate::ui::WindowSlot::Sect => self.ui.floating_menu_origin,
        };
        menu.apply_layout_with(self.ui.last_window, self.ui.touch_mode, tut_active, slot_override);
        self.ui.last_menu_anchor = Some((menu.tile, menu.origin));
        self.ui.menu = Some(menu);
        self.ui.revision = self.ui.revision.saturating_add(1);
    }

    fn has_interactable_prop(&self, tile: GridPos) -> bool {
        self.game.sim.world().iter_entities().any(|er| {
            er.get::<GridPos>() == Some(&tile)
                && (er.contains::<sim_core::components::HarvestableNode>()
                    || er.contains::<sim_core::components::PlacedFurniture>()
                    || er.contains::<sim_core::components::PrisonDoor>())
        })
    }

    fn find_adjacent_interactable_tile(&mut self) -> Option<(GridPos, bool, Option<sim_core::Entity>, Option<sim_core::Entity>)> {
        let ppos = self.game.sim.player_pos()?;
        let mut npc: Option<(i32, GridPos, sim_core::Entity)> = None;
        for v in self.game.sim.entity_views() {
            if v.visible && v.is_creature && !v.dead && !v.is_player && !v.hostile {
                let d = ppos.chebyshev(v.pos);
                if d == 1 {
                    let sq = ppos.distance_sq(v.pos);
                    if npc.is_none_or(|(best_sq, _, _)| sq < best_sq) {
                        npc = Some((sq, v.pos, v.entity));
                    }
                }
            }
        }
        if let Some((_, pos, ent)) = npc {
            return Some((pos, true, Some(ent), None));
        }
        let mut best_harvest: Option<(i32, GridPos, sim_core::Entity)> = None;
        let mut best_prop: Option<(i32, GridPos)> = None;
        for er in self.game.sim.world().iter_entities() {
            let Some(&pos) = er.get::<GridPos>() else { continue };
            if ppos.chebyshev(pos) != 1 {
                continue;
            }
            let sq = ppos.distance_sq(pos);
            if er.contains::<sim_core::components::HarvestableNode>() {
                if best_harvest.is_none_or(|(bsq, _, _)| sq < bsq) {
                    best_harvest = Some((sq, pos, er.id()));
                }
            } else if (er.contains::<sim_core::components::PlacedFurniture>()
                || er.contains::<sim_core::components::PrisonDoor>()
                || er.contains::<sim_core::components::Corpse>())
                && best_prop.is_none_or(|(bsq, _)| sq < bsq)
            {
                best_prop = Some((sq, pos));
            }
        }
        if let Some((_, pos, ent)) = best_harvest {
            return Some((pos, false, None, Some(ent)));
        }
        if let Some((_, pos)) = best_prop {
            return Some((pos, false, None, None));
        }
        None
    }

    fn execute_confirmed_tap(&mut self, tile: GridPos) {
        if let Some(p) = self.game.sim.player_pos()
            && p.chebyshev(tile) == 1
        {
            let has_hostile = self
                .game
                .sim
                .entity_views()
                .into_iter()
                .any(|v| v.pos == tile && v.is_creature && !v.dead && !v.is_player && v.visible && v.hostile);
            if (has_hostile || self.game.sim.tile_map().is_walkable(tile))
                && let Some(dir) = Direction::from_delta(tile.x - p.x, tile.y - p.y)
            {
                execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::Move(dir)));
                return;
            }
        }
        execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::TravelTo(tile)));
    }

    fn single_step_toward(&mut self, goal: GridPos) {
        let Some(ppos) = self.game.sim.player_pos() else { return };
        if ppos == goal {
            return;
        }
        let next = self
            .game
            .sim
            .tile_map()
            .find_dry_preferred_path(ppos, goal, |_| false)
            .and_then(|path| path.get(1).copied())
            .or_else(|| {
                Direction::ALL
                    .iter()
                    .map(|d| ppos.step(*d))
                    .filter(|pos| self.game.sim.tile_map().is_walkable(*pos))
                    .min_by_key(|pos| pos.distance_sq(goal))
            });
        if let Some(step_pos) = next
            && let Some(dir) = Direction::from_delta(step_pos.x - ppos.x, step_pos.y - ppos.y)
        {
            execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::Move(dir)));
        } else if let Some(dir) = Direction::toward(ppos, goal) {
            execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::Move(dir)));
        }
    }

    pub fn touch_context(&mut self) -> TouchContextSnapshot {
        let ppos = self.game.sim.player_pos();
        let mut adjacent_npc_name = String::new();
        let mut adjacent_object_name = String::new();
        let mut ground_item_count = 0u32;
        let mut stairs_label = String::new();

        if let Some(pos) = ppos {
            ground_item_count = self.game.sim.items_at(pos).len() as u32;
            if self.game.sim.in_overworld_map() {
                stairs_label = match self.game.sim.world_state().site_at(pos.x, pos.y).filter(|s| s.discovered) {
                    Some(s) => format!("Enter {}", s.name),
                    None => "Enter Area".to_string(),
                };
            } else {
                match self.game.sim.tile_map().get(pos) {
                    sim_core::Tile::StairsDown => stairs_label = "Descend".to_string(),
                    sim_core::Tile::StairsUp => stairs_label = "Ascend".to_string(),
                    _ => {}
                }
            }
            if let Some((apos, is_npc, npc_ent, harvest_ent)) = self.find_adjacent_interactable_tile() {
                if is_npc && let Some(ent) = npc_ent {
                    adjacent_npc_name = self
                        .game
                        .sim
                        .world()
                        .get::<sim_core::components::DisplayName>(ent)
                        .map_or_else(|| "Villager".to_string(), |d| d.0.clone());
                } else if let Some(ent) = harvest_ent {
                    adjacent_object_name = self
                        .game
                        .sim
                        .world()
                        .get::<sim_core::components::DisplayName>(ent)
                        .map_or_else(|| "Harvest".to_string(), |d| d.0.clone());
                } else {
                    adjacent_object_name = self
                        .game
                        .sim
                        .world()
                        .iter_entities()
                        .find(|er| {
                            er.get::<GridPos>() == Some(&apos)
                                && (er.contains::<sim_core::components::PlacedFurniture>()
                                    || er.contains::<sim_core::components::PrisonDoor>()
                                    || er.contains::<sim_core::components::Corpse>())
                        })
                        .and_then(|er| er.get::<sim_core::components::DisplayName>().map(|d| d.0.clone()))
                        .unwrap_or_else(|| "Object".to_string());
                }
            }
        }
        let can_cancel = self.game.is_auto_running()
            || self.ui.menu.is_some()
            || self.ui.mode != InputMode::Normal
            || self.ui.pending_tap_goal.is_some();

        TouchContextSnapshot {
            adjacent_npc_name,
            adjacent_object_name,
            ground_item_count,
            stairs_label,
            can_cancel,
            pending_tap: self.ui.pending_tap_goal,
        }
    }

    pub fn handle_mouse_move(&mut self, cursor: (f32, f32), world_tile: (i32, i32)) {
        let moved = self.last_cursor != Some(cursor);
        self.last_cursor = Some(cursor);
        if !moved {
            return;
        }
        if let Some(menu) = self.ui.menu.as_mut() {
            let row = menu_row_at(menu, cursor);
            if menu.hovered != row {
                menu.hovered = row;
                self.ui.revision += 1;
            }
            return;
        }
        if matches!(self.ui.mode, InputMode::Targeting(_)) {
            let tile = GridPos::new(world_tile.0, world_tile.1);
            if self.game.sim.tile_map().in_bounds(tile) && self.ui.look_cursor != tile {
                self.ui.look_cursor = tile;
                self.ui.revision += 1;
            }
        }
    }

    pub fn handle_mouse_click(&mut self, left: bool, cursor: (f32, f32), world_tile: (i32, i32), window: (f32, f32)) {
        self.sync_generation();
        self.ui.last_window = window;
        if self.game.is_auto_running() {
            self.game.cancel_auto();
            self.ui.info = vec!["Interrupted.".to_string()];
            self.ui.revision += 1;
            self.audio_cues.push_back("ui_click");
            return;
        }
        let prev_pos = self.game.sim.player_pos();
        if let Some(menu) = self.ui.menu.as_ref() {
            let picked = menu_row_at(menu, cursor).and_then(|i| menu.items.get(i).cloned());
            let anchor = (menu.tile, menu.origin);
            self.ui.menu = None;
            if let Some(item) = picked {
                self.ui.last_menu_anchor = Some(anchor);
                execute(&mut self.game, &mut self.ui, item.command);
                if self.ui.menu.is_none() {
                    self.ui.last_menu_anchor = None;
                }
            } else {
                self.ui.last_menu_anchor = None;
                self.ui.revision += 1;
            }
            return;
        }
        if self.game.sim.realm_cleared() && !self.ui.victory_dismissed && self.game.outcome != AdvanceOutcome::PlayerDead {
            self.ui.victory_dismissed = true;
            self.ui.revision += 1;
            return;
        }
        if self.game.outcome == AdvanceOutcome::PlayerDead {
            self.ui.menu = Some(ContextMenu::new(None, Some((cursor, window)), system_menu(&mut self.game)));
            self.ui.revision += 1;
            return;
        }
        if matches!(self.ui.mode, InputMode::Profile(_) | InputMode::Modal(_)) {
            self.ui.mode = InputMode::Normal;
            self.ui.revision += 1;
            return;
        }
        if self.ui.mode == InputMode::Inventory {
            if let Some(item) = inventory_row_at(&self.ui, window, cursor) {
                let items = build_item_menu(&mut self.game, item);
                self.ui.menu = Some(ContextMenu::new(None, Some((cursor, window)), items));
                self.ui.last_menu_anchor = self.ui.menu.as_ref().map(|m| (m.tile, m.origin));
                self.ui.revision += 1;
            } else {
                self.ui.mode = InputMode::Normal;
                self.ui.revision += 1;
            }
            return;
        }
        let tile = GridPos::new(world_tile.0, world_tile.1);
        if let InputMode::Targeting(purpose) = self.ui.mode {
            if left {
                self.ui.mode = InputMode::Normal;
                execute(&mut self.game, &mut self.ui, MenuCommand::Act(aimed_action(purpose, tile)));
            } else {
                self.ui.mode = InputMode::Normal;
                self.ui.info.clear();
                self.ui.revision += 1;
            }
            return;
        }
        if !self.game.sim.tile_map().in_bounds(tile) {
            return;
        }
        if left {
            if self.ui.mode == InputMode::Look {
                self.ui.look_cursor = tile;
                self.ui.info = self.game.sim.describe_tile(tile);
                self.ui.revision += 1;
            } else {
                let ppos = self.game.sim.player_pos();
                if Some(tile) == ppos {
                    self.ui.pending_tap_goal = None;
                    let items = build_tile_menu(&mut self.game, tile);
                    self.open_menu_at(Some(tile), Some((cursor, window)), items);
                } else if let Some(p) = ppos
                    && p.chebyshev(tile) == 1
                {
                    let blocking_creature = self
                        .game
                        .sim
                        .entity_views()
                        .into_iter()
                        .find(|v| v.pos == tile && v.is_creature && !v.dead && !v.is_player && v.visible);
                    if let Some(c) = blocking_creature {
                        if c.hostile {
                            if self.ui.touch_mode && self.ui.touch_tap_mode == 1 && self.ui.pending_tap_goal != Some(tile) {
                                self.ui.pending_tap_goal = Some(tile);
                                self.ui.info = vec![format!(
                                    "Selected [{},{}], tap again or tap ✓ Proceed to strike {} (✕ Back to cancel).",
                                    tile.x, tile.y, c.name
                                )];
                                self.ui.revision = self.ui.revision.saturating_add(1);
                            } else {
                                self.ui.pending_tap_goal = None;
                                if let Some(dir) = Direction::from_delta(tile.x - p.x, tile.y - p.y) {
                                    execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::Move(dir)));
                                }
                            }
                        } else {
                            self.ui.pending_tap_goal = None;
                            let items = build_tile_menu(&mut self.game, tile);
                            self.open_menu_at(Some(tile), Some((cursor, window)), items);
                        }
                    } else if (self.has_interactable_prop(tile) && (self.ui.touch_mode || !self.game.sim.tile_map().is_walkable(tile)))
                        || self.ui.touch_tap_mode == 3
                    {
                        self.ui.pending_tap_goal = None;
                        let items = build_tile_menu(&mut self.game, tile);
                        self.open_menu_at(Some(tile), Some((cursor, window)), items);
                    } else if self.ui.touch_mode && self.ui.touch_tap_mode == 1 && self.ui.pending_tap_goal != Some(tile) {
                        self.ui.pending_tap_goal = Some(tile);
                        self.ui.info = vec![format!(
                            "Selected [{},{}], tap again or tap ✓ Proceed to step there (✕ Back to cancel).",
                            tile.x, tile.y
                        )];
                        self.ui.revision = self.ui.revision.saturating_add(1);
                    } else {
                        self.ui.pending_tap_goal = None;
                        if self.game.sim.tile_map().is_walkable(tile) {
                            if let Some(dir) = Direction::from_delta(tile.x - p.x, tile.y - p.y) {
                                execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::Move(dir)));
                            } else {
                                execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::TravelTo(tile)));
                            }
                        } else {
                            execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::TravelTo(tile)));
                        }
                    }
                } else {
                    match self.ui.touch_tap_mode {
                        1 => {
                            if self.ui.pending_tap_goal == Some(tile) {
                                self.ui.pending_tap_goal = None;
                                execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::TravelTo(tile)));
                            } else {
                                self.ui.pending_tap_goal = Some(tile);
                                self.ui.info = vec![format!(
                                    "Selected [{},{}], tap again or tap ✓ Proceed to walk there (✕ Back to cancel).",
                                    tile.x, tile.y
                                )];
                                self.ui.revision = self.ui.revision.saturating_add(1);
                            }
                        }
                        2 => {
                            self.ui.pending_tap_goal = None;
                            self.single_step_toward(tile);
                        }
                        3 => {
                            self.ui.pending_tap_goal = None;
                            let items = build_tile_menu(&mut self.game, tile);
                            self.open_menu_at(Some(tile), Some((cursor, window)), items);
                        }
                        _ => {
                            self.ui.pending_tap_goal = None;
                            execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::TravelTo(tile)));
                        }
                    }
                }
            }
        } else {
            self.ui.pending_tap_goal = None;
            let items = build_tile_menu(&mut self.game, tile);
            self.open_menu_at(Some(tile), Some((cursor, window)), items);
        }
        self.sync_generation();
        self.maybe_autosave_on_travel();
        self.clamp_open_menu();
        self.record_turn_cues(prev_pos);
    }

    pub fn handle_mouse_wheel(&mut self, delta_y: f32, cursor: (f32, f32)) -> bool {
        if let Some(menu) = self.ui.menu.as_mut()
            && menu_contains(menu, cursor)
        {
            menu.scroll_by(if delta_y > 0.0 { -1 } else { 1 });
            self.ui.revision += 1;
            return true;
        }
        false
    }

    pub fn hud_snapshot(&mut self) -> HudSnapshot {
        build_hud(&mut self.game, &self.ui)
    }

    pub fn cursor_snapshot(&self) -> Option<(i32, i32, u8)> {
        let roles = self.game.palette_roles();
        let tile = match (&self.ui.menu, self.ui.mode) {
            (Some(menu), _) => menu.tile,
            (None, InputMode::Look | InputMode::Targeting(_)) => Some(self.ui.look_cursor),
            _ => None,
        }?;
        let slot = if matches!(self.ui.mode, InputMode::Targeting(_)) {
            roles.ui_danger.0
        } else {
            roles.ui_highlight.0
        };
        Some((tile.x, tile.y, slot))
    }

    /// Ground range halo and cursor trajectory cells when aiming a technique or thrown item.
    pub fn targeting_overlay_snapshot(&mut self) -> Option<TargetingOverlaySnapshot> {
        if self.ui.menu.is_some() {
            return None;
        }
        let InputMode::Targeting(purpose) = self.ui.mode else {
            return None;
        };
        let origin = self.game.sim.player_pos()?;
        let player = self.game.sim.controlled_creature()?;
        let (range, effect, label) = match purpose {
            TargetPurpose::Technique(slot) => {
                let tech = self
                    .game
                    .sim
                    .cultivation(player)?
                    .techniques
                    .into_iter()
                    .find(|t| t.slot == slot)?;
                let eff = match tech.effect {
                    sim_core::content::TechniqueEffect::Strike => "strike",
                    sim_core::content::TechniqueEffect::Bolt => "bolt",
                    sim_core::content::TechniqueEffect::Leap => "leap",
                    sim_core::content::TechniqueEffect::Heal => "self",
                };
                let r = match tech.effect {
                    sim_core::content::TechniqueEffect::Strike => 1,
                    sim_core::content::TechniqueEffect::Heal => 0,
                    _ => tech.range.max(1),
                };
                (r, eff, tech.name)
            }
            TargetPurpose::Throw(item) => {
                let (r, nm) = self
                    .game
                    .sim
                    .world()
                    .get::<sim_core::components::ItemKind>(item)
                    .and_then(|k| self.game.sim.content().items.get(&k.0))
                    .map_or_else(|| (5, "Throw".to_string()), |d| (d.throw_range.max(1), d.name.clone()));
                (r, "throw", nm)
            }
        };
        let map = self.game.sim.tile_map().clone();
        let mut cells = Vec::new();
        if range > 0 {
            for dy in -range..=range {
                for dx in -range..=range {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let p = GridPos::new(origin.x + dx, origin.y + dy);
                    if !map.in_bounds(p) {
                        continue;
                    }
                    let ok = match effect {
                        "strike" => {
                            map.is_walkable(p)
                                || self.game.sim.entity_views().iter().any(|v| v.pos == p && v.is_creature && !v.dead && v.visible)
                        }
                        "leap" => self.game.sim.is_visible(p) && map.is_walkable(p),
                        _ => self.game.sim.is_visible(p) && !map.get(p).blocks_sight(),
                    };
                    if ok {
                        cells.push((p.x, p.y));
                    }
                }
            }
        }
        let mut line = Vec::new();
        if range > 0 && self.ui.look_cursor != origin && origin.chebyshev(self.ui.look_cursor) <= range {
            for c in sim_core::TileMap::line(origin, self.ui.look_cursor) {
                if !map.in_bounds(c) {
                    break;
                }
                if effect != "leap" && map.get(c).blocks_sight() {
                    break;
                }
                line.push((c.x, c.y));
            }
        }
        Some(TargetingOverlaySnapshot {
            range,
            origin: (origin.x, origin.y),
            effect,
            label,
            cells,
            line,
        })
    }

    pub fn menu_snapshot(&self) -> Option<MenuSnapshot> {
        self.ui.menu.as_ref().map(build_menu_snapshot)
    }

    pub fn inventory_snapshot(&mut self, window: (f32, f32)) -> Option<InventorySnapshot> {
        refresh_inventory_cache(&mut self.game, &mut self.ui, window)
    }

    pub fn profile_snapshot(&mut self) -> Option<ProfileSnapshot> {
        match self.ui.mode {
            InputMode::Profile(who) => build_profile(&mut self.game, &self.sprites, who, self.ui.profile_tab),
            _ => None,
        }
    }

    pub fn end_screen_snapshot(&mut self) -> Option<EndScreenSnapshot> {
        build_end_screen(&mut self.game, &self.ui)
    }

    pub fn modal_snapshot(&mut self) -> Option<ModalSnapshot> {
        match self.ui.mode {
            InputMode::Modal(kind) => {
                let mut snap = build_modal_with_tab(&mut self.game, kind, self.ui.chronicles_tab);
                if !self.ui.info.is_empty() {
                    let roles = self.game.palette_roles();
                    let mut prefix = Vec::with_capacity(self.ui.info.len() + 1);
                    for line in &self.ui.info {
                        let is_err = line.starts_with("Need ")
                            || line.starts_with("Reach ")
                            || line.starts_with("Cannot ")
                            || line.starts_with("Only ")
                            || line.starts_with("Clear ")
                            || line.starts_with("Gather ")
                            || line.starts_with("Ancient ")
                            || line.starts_with("Bloodline ");
                        let slot = if is_err { roles.ui_danger.0 } else { roles.ui_highlight.0 };
                        prefix.push((format!(">> {line}"), slot));
                    }
                    prefix.push((String::new(), roles.ui_text.0));
                    prefix.extend(snap.lines);
                    snap.lines = prefix;
                }
                Some(snap)
            }
            _ => None,
        }
    }

    /// Concise one-line hover summary for a map tile (returns empty if unexplored or bare terrain).
    pub fn hover_summary(&mut self, tx: i32, ty: i32) -> String {
        self.game.sim.hover_tile_summary(GridPos::new(tx, ty))
    }

    /// Trigger a HUD toolbar action cleanly, toggling matching open modals/panels.
    pub fn trigger_action(&mut self, action: &str) {
        self.sync_generation();
        if self.game.is_auto_running() {
            self.game.cancel_auto();
        }
        let prev_pos = self.game.sim.player_pos();
        self.audio_cues.push_back("ui_click");
        if self.game.sim.realm_cleared() && !self.ui.victory_dismissed && self.game.outcome != AdvanceOutcome::PlayerDead {
            self.ui.victory_dismissed = true;
        }
        let toggle_off = |ui: &mut UiState| {
            ui.mode = InputMode::Normal;
            ui.menu = None;
            ui.revision += 1;
        };
        let cur_mode = self.ui.mode;
        match action {
            "inventory" => {
                if cur_mode == InputMode::Inventory {
                    toggle_off(&mut self.ui);
                } else {
                    self.ui.menu = None;
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenInventory);
                }
            }
            "profile" => {
                if matches!(cur_mode, InputMode::Profile(_)) {
                    toggle_off(&mut self.ui);
                } else if let Some(player) = self.game.sim.player() {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenProfile(player));
                }
            }
            "family" => {
                if cur_mode == InputMode::Modal(PanelKind::FamilyTree) {
                    toggle_off(&mut self.ui);
                } else {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenFamilyTree);
                }
            }
            "chronicles" => {
                if cur_mode == InputMode::Modal(PanelKind::Chronicles) {
                    toggle_off(&mut self.ui);
                } else {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenChronicles);
                }
            }
            "world_atlas" => {
                if cur_mode == InputMode::Modal(PanelKind::WorldAtlas) {
                    toggle_off(&mut self.ui);
                } else {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenWorldAtlas);
                }
            }
            "quests" => {
                if cur_mode == InputMode::Modal(PanelKind::QuestLog) {
                    toggle_off(&mut self.ui);
                } else {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenQuestLog);
                }
            }
            "empire" => {
                if cur_mode == InputMode::Modal(PanelKind::ImperialCourt) {
                    toggle_off(&mut self.ui);
                } else {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenImperialCourt);
                }
            }
            "body_soul" => {
                if cur_mode == InputMode::Modal(PanelKind::AscensionPaths) {
                    toggle_off(&mut self.ui);
                } else {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenAscensionPaths);
                }
            }
            "leaderboards" => {
                if cur_mode == InputMode::Modal(PanelKind::TianjiScrolls) {
                    toggle_off(&mut self.ui);
                } else {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenTianjiScrolls);
                }
            }
            "diplomacy" => {
                if cur_mode == InputMode::Modal(PanelKind::FactionDiplomacy) {
                    toggle_off(&mut self.ui);
                } else {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenFactionDiplomacy);
                }
            }
            "natal" => {
                if cur_mode == InputMode::Modal(PanelKind::AlchemyNatal) {
                    toggle_off(&mut self.ui);
                } else {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenAlchemyNatal);
                }
            }
            "physician" => {
                if cur_mode == InputMode::Modal(PanelKind::PhysicianArts) {
                    toggle_off(&mut self.ui);
                } else {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenPhysicianArts);
                }
            }
            "phenomena" => {
                if cur_mode == InputMode::Modal(PanelKind::EcologyDivination) {
                    toggle_off(&mut self.ui);
                } else {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenEcologyDivination);
                }
            }
            "celestial" => {
                if cur_mode == InputMode::Modal(PanelKind::CelestialDiyu) {
                    toggle_off(&mut self.ui);
                } else {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenCelestialDiyu);
                }
            }
            "sect_overview" => {
                if cur_mode == InputMode::Modal(PanelKind::SectOverview) {
                    toggle_off(&mut self.ui);
                } else {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenSectOverview);
                }
            }
            "nemeses" => {
                if cur_mode == InputMode::Modal(PanelKind::NemesisBoard) {
                    toggle_off(&mut self.ui);
                } else {
                    self.ui.menu = None;
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenNemesisBoard);
                }
            }
            "mod_report" => {
                if cur_mode == InputMode::Modal(PanelKind::ModReport) {
                    toggle_off(&mut self.ui);
                } else {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenModReport);
                }
            }
            "controls" => {
                if cur_mode == InputMode::Modal(PanelKind::Controls) {
                    toggle_off(&mut self.ui);
                } else {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenControls);
                }
            }
            "cultivation" => {
                self.ui.mode = InputMode::Normal;
                execute(&mut self.game, &mut self.ui, MenuCommand::OpenCultivation);
            }
            "meditate" => {
                self.ui.mode = InputMode::Normal;
                self.ui.menu = None;
                execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::Meditate));
            }
            "crafting" => {
                self.ui.mode = InputMode::Normal;
                execute(&mut self.game, &mut self.ui, MenuCommand::OpenCrafting);
            }
            "overworld" => {
                self.ui.mode = InputMode::Normal;
                if self.game.sim.in_overworld_map() || self.game.sim.current_floor() != 0 {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenOverworld);
                } else {
                    execute(&mut self.game, &mut self.ui, MenuCommand::EnterOverworld);
                }
            }
            "sect" => {
                self.ui.mode = InputMode::Normal;
                execute(&mut self.game, &mut self.ui, MenuCommand::OpenSectMenu);
            }
            "court" => {
                self.ui.mode = InputMode::Normal;
                execute(&mut self.game, &mut self.ui, MenuCommand::OpenHeavenlyCourtMenu);
            }
            "explore" => {
                self.ui.mode = InputMode::Normal;
                self.ui.menu = None;
                execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::Explore));
            }
            "collect" => {
                self.ui.mode = InputMode::Normal;
                execute(&mut self.game, &mut self.ui, MenuCommand::OpenCollectSettings);
            }
            "look" => {
                if cur_mode == InputMode::Look {
                    toggle_off(&mut self.ui);
                } else if let Some(pos) = self.game.sim.player_pos() {
                    self.ui.menu = None;
                    self.ui.mode = InputMode::Look;
                    self.ui.look_cursor = pos;
                    self.ui.info = self.game.sim.describe_tile(pos);
                    self.ui.revision += 1;
                }
            }
            "system" => {
                self.ui.mode = InputMode::Normal;
                execute(&mut self.game, &mut self.ui, MenuCommand::OpenSystem);
            }
            "save" => {
                execute(&mut self.game, &mut self.ui, MenuCommand::Save);
            }
            "load" => {
                execute(&mut self.game, &mut self.ui, MenuCommand::Load);
                self.last_autosave_loc = self.game.travel_loc_key();
            }
            "feng_shui_overlay" => {
                execute(&mut self.game, &mut self.ui, MenuCommand::ToggleFengShuiOverlay);
            }
            "architect" => {
                self.ui.mode = InputMode::Normal;
                execute(&mut self.game, &mut self.ui, MenuCommand::OpenArchitectMenu);
            }
            "confirm_tap" => {
                if let Some(tile) = self.ui.pending_tap_goal.take() {
                    self.execute_confirmed_tap(tile);
                }
            }
            "stance_cycle" => {
                execute(&mut self.game, &mut self.ui, MenuCommand::CycleMartialStance);
                self.audio_cues.push_back("stance_shift");
            }
            "stance_fierce" | "stance_yielding" | "stance_swift" | "stance_still" => {
                let key = action.strip_prefix("stance_").unwrap_or("still");
                if let Some(st) = sim_core::martial_arts::MartialStance::from_key(key) {
                    execute(&mut self.game, &mut self.ui, MenuCommand::SetMartialStance(st));
                    self.audio_cues.push_back("stance_shift");
                }
            }
            "wait" => {
                let pending = self.ui.pending_tap_goal.take();
                match cur_mode {
                    InputMode::Look => {
                        let tile = self.ui.look_cursor;
                        self.ui.mode = InputMode::Normal;
                        let items = build_tile_menu(&mut self.game, tile);
                        self.open_menu_at(Some(tile), None, items);
                    }
                    InputMode::Targeting(purpose) => {
                        let target = self.ui.look_cursor;
                        self.ui.mode = InputMode::Normal;
                        execute(&mut self.game, &mut self.ui, MenuCommand::Act(aimed_action(purpose, target)));
                    }
                    InputMode::Normal if pending.is_some() => {
                        if let Some(tile) = pending {
                            self.execute_confirmed_tap(tile);
                        }
                    }
                    _ => {
                        self.ui.mode = InputMode::Normal;
                        self.ui.menu = None;
                        execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::Wait));
                    }
                }
            }
            "look_menu" => {
                self.ui.pending_tap_goal = None;
                let tile = if cur_mode == InputMode::Look {
                    self.ui.look_cursor
                } else if let Some(pos) = self.game.sim.player_pos() {
                    pos
                } else {
                    return;
                };
                self.ui.mode = InputMode::Normal;
                let items = build_tile_menu(&mut self.game, tile);
                self.open_menu_at(Some(tile), None, items);
            }
            "pickup" => {
                self.ui.mode = InputMode::Normal;
                self.ui.menu = None;
                self.ui.pending_tap_goal = None;
                pick_up_here(&mut self.game, &mut self.ui);
            }
            "own_tile_menu" => {
                self.ui.pending_tap_goal = None;
                if let Some(pos) = self.game.sim.player_pos() {
                    if self.ui.menu.as_ref().is_some_and(|m| m.tile == Some(pos)) {
                        self.ui.menu = None;
                        self.ui.revision = self.ui.revision.saturating_add(1);
                    } else {
                        self.ui.mode = InputMode::Normal;
                        let items = build_tile_menu(&mut self.game, pos);
                        self.open_menu_at(Some(pos), None, items);
                    }
                }
            }
            "interact_nearest" => {
                self.ui.mode = InputMode::Normal;
                self.ui.menu = None;
                self.ui.pending_tap_goal = None;
                if let Some((apos, is_npc, npc_ent, harvest_ent)) = self.find_adjacent_interactable_tile() {
                    if is_npc && let Some(ent) = npc_ent {
                        let is_special = self.game.sim.world().get::<sim_core::components::CagedCaptive>(ent).is_some()
                            || (self.game.sim.world().get::<sim_core::components::PrisonWarden>(ent).is_some()
                                && self.game.sim.player().is_some_and(|p| sim_core::captivity::is_sealed(self.game.sim.world(), p)));
                        if is_special {
                            let items = build_tile_menu(&mut self.game, apos);
                            self.open_menu_at(Some(apos), None, items);
                        } else {
                            execute(&mut self.game, &mut self.ui, MenuCommand::OpenDialogue(ent));
                        }
                    } else if let Some(ent) = harvest_ent {
                        execute(&mut self.game, &mut self.ui, MenuCommand::HarvestNode(ent));
                    } else {
                        let items = build_tile_menu(&mut self.game, apos);
                        self.open_menu_at(Some(apos), None, items);
                    }
                } else if let Some(pos) = self.game.sim.player_pos()
                    && !self.game.sim.items_at(pos).is_empty()
                {
                    pick_up_here(&mut self.game, &mut self.ui);
                } else if self.game.sim.in_overworld_map() {
                    execute(&mut self.game, &mut self.ui, MenuCommand::EnterLocalTile);
                } else if let Some(pos) = self.game.sim.player_pos() {
                    match self.game.sim.tile_map().get(pos) {
                        sim_core::Tile::StairsDown => execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::Descend)),
                        sim_core::Tile::StairsUp => execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::Ascend)),
                        _ => {
                            let items = build_tile_menu(&mut self.game, pos);
                            self.open_menu_at(Some(pos), None, items);
                        }
                    }
                }
            }
            "interact_menu" => {
                self.ui.pending_tap_goal = None;
                self.ui.mode = InputMode::Normal;
                if let Some((apos, _, _, _)) = self.find_adjacent_interactable_tile() {
                    let items = build_tile_menu(&mut self.game, apos);
                    self.open_menu_at(Some(apos), None, items);
                } else if let Some(pos) = self.game.sim.player_pos() {
                    let items = build_tile_menu(&mut self.game, pos);
                    self.open_menu_at(Some(pos), None, items);
                }
            }
            "stairs_or_enter" => {
                self.ui.mode = InputMode::Normal;
                self.ui.menu = None;
                self.ui.pending_tap_goal = None;
                if self.game.sim.in_overworld_map() {
                    execute(&mut self.game, &mut self.ui, MenuCommand::EnterLocalTile);
                } else if let Some(pos) = self.game.sim.player_pos() {
                    match self.game.sim.tile_map().get(pos) {
                        sim_core::Tile::StairsDown => execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::Descend)),
                        sim_core::Tile::StairsUp => execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::Ascend)),
                        _ => {}
                    }
                }
            }
            "cancel" => {
                self.ui.pending_tap_goal = None;
                if self.ui.menu.take().is_some() || self.ui.mode != InputMode::Normal || !self.ui.info.is_empty() {
                    self.ui.mode = InputMode::Normal;
                    self.ui.info.clear();
                    self.ui.revision = self.ui.revision.saturating_add(1);
                }
            }
            other if other.starts_with("move_dir:") => {
                let coords: Vec<i32> = other
                    .trim_start_matches("move_dir:")
                    .split(',')
                    .filter_map(|s| s.trim().parse::<i32>().ok())
                    .collect();
                if coords.len() == 2
                    && let Some(dir) = Direction::from_delta(coords[0], coords[1])
                {
                    self.ui.pending_tap_goal = None;
                    match self.ui.mode {
                        InputMode::Look | InputMode::Targeting(_) => {
                            let next = self.ui.look_cursor.step(dir);
                            if self.game.sim.tile_map().in_bounds(next) {
                                self.ui.look_cursor = next;
                                if self.ui.mode == InputMode::Look {
                                    self.ui.info = self.game.sim.describe_tile(next);
                                }
                                self.ui.revision = self.ui.revision.saturating_add(1);
                            }
                        }
                        _ => {
                            self.ui.mode = InputMode::Normal;
                            self.ui.menu = None;
                            execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::Move(dir)));
                        }
                    }
                }
            }
            "profile_probe" => {
                if let InputMode::Profile(who) = cur_mode
                    && self.game.sim.player() != Some(who)
                {
                    execute(&mut self.game, &mut self.ui, MenuCommand::Act(Action::Probe(who)));
                    self.ui.mode = InputMode::Profile(who);
                    self.ui.revision += 1;
                }
            }
            other if other.starts_with("profile_tab:") => {
                if let Ok(idx) = other.trim_start_matches("profile_tab:").parse::<usize>() {
                    self.ui.profile_tab = idx.min(crate::ui::PROFILE_TABS.len() - 1);
                    self.ui.revision += 1;
                }
            }
            other if other.starts_with("chronicles_tab:") => {
                if let Ok(idx) = other.trim_start_matches("chronicles_tab:").parse::<usize>() {
                    self.ui.chronicles_tab = idx.min(4);
                    self.ui.revision += 1;
                }
            }
            _ => {}
        }
        self.sync_generation();
        self.maybe_autosave_on_travel();
        self.clamp_open_menu();
        self.record_turn_cues(prev_pos);
    }

    /// Activate a row from the currently open [`ContextMenu`] by item index.
    pub fn activate_menu_index(&mut self, idx: usize) {
        self.sync_generation();
        if self.game.is_auto_running() {
            self.game.cancel_auto();
            self.ui.info = vec!["Interrupted.".to_string()];
            self.ui.revision += 1;
            self.audio_cues.push_back("ui_click");
            return;
        }
        let prev_pos = self.game.sim.player_pos();
        let Some(menu) = self.ui.menu.as_ref() else { return };
        let Some(item) = menu.items.get(idx).cloned() else { return };
        let anchor = (menu.tile, menu.origin);
        self.ui.menu = None;
        self.ui.pending_tap_goal = None;
        if matches!(item.command, MenuCommand::Close) {
            self.ui.last_menu_anchor = None;
        } else {
            self.ui.last_menu_anchor = Some(anchor);
            execute(&mut self.game, &mut self.ui, item.command);
            if self.ui.menu.is_none() {
                self.ui.last_menu_anchor = None;
            }
        }
        self.sync_generation();
        self.maybe_autosave_on_travel();
        self.clamp_open_menu();
        self.ui.revision = self.ui.revision.saturating_add(1);
        self.audio_cues.push_back("ui_click");
        self.record_turn_cues(prev_pos);
    }

    /// Activate a row from the open Inventory panel by visible row index.
    pub fn activate_inventory_index(&mut self, row_idx: usize) {
        self.sync_generation();
        if self.ui.mode != InputMode::Inventory {
            return;
        }
        if let Some(Some(item)) = self.ui.inventory_rows.get(row_idx).copied() {
            let items = build_item_menu(&mut self.game, item);
            self.open_menu_at(None, None, items);
            self.audio_cues.push_back("ui_click");
        }
    }

    /// Clear open menus/modals back to live map input after an external save import.
    pub fn reset_to_gameplay(&mut self) {
        self.ui.mode = InputMode::Normal;
        self.ui.menu = None;
        self.ui.pending_tap_goal = None;
        self.sync_generation();
        self.last_autosave_loc = self.game.travel_loc_key();
        self.ui.revision += 1;
    }
}

#[derive(Debug, Clone)]
pub struct TargetingOverlaySnapshot {
    pub range: i32,
    pub origin: (i32, i32),
    pub effect: &'static str,
    pub label: String,
    pub cells: Vec<(i32, i32)>,
    pub line: Vec<(i32, i32)>,
}

#[derive(Debug, Clone, Default)]
pub struct TouchContextSnapshot {
    pub adjacent_npc_name: String,
    pub adjacent_object_name: String,
    pub ground_item_count: u32,
    pub stairs_label: String,
    pub can_cancel: bool,
    pub pending_tap: Option<GridPos>,
}

fn aimed_action(purpose: TargetPurpose, target: GridPos) -> Action {
    match purpose {
        TargetPurpose::Throw(item) => Action::Throw(item, target),
        TargetPurpose::Technique(slot) => Action::UseTechnique(slot, target),
    }
}
