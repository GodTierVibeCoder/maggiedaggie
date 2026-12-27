//! Typed JSON view-models serializing `frontend` UI snapshots for modular Godot scenes.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HudVm {
    pub status: String,
    pub status_danger: bool,
    pub help: String,
    pub info: String,
    pub log_lines: Vec<String>,
    pub name: String,
    pub realm_stage: String,
    pub hp: i32,
    pub hp_max: i32,
    pub qi: i32,
    pub qi_max: i32,
    pub progress: u32,
    pub progress_max: u32,
    pub wallet_text: String,
    pub location_text: String,
    pub day_text: String,
    pub beauty_text: String,
    pub sanity: u8,
    pub sanity_label: String,
    pub hygiene: u8,
    pub hygiene_label: String,
    pub hotbar: Vec<String>,
    #[serde(default)]
    pub adjacent_npc_name: String,
    #[serde(default)]
    pub adjacent_object_name: String,
    #[serde(default)]
    pub ground_item_count: u32,
    #[serde(default)]
    pub stairs_label: String,
    #[serde(default)]
    pub can_cancel: bool,
    #[serde(default)]
    pub has_pending_tap: bool,
    #[serde(default)]
    pub pending_tap_x: i32,
    #[serde(default)]
    pub pending_tap_y: i32,
    #[serde(default)]
    pub look_mode: bool,
    #[serde(default)]
    pub targeting_mode: bool,
    #[serde(default)]
    pub studio_unlocks: sim_core::sim::HudStudioUnlocks,
    #[serde(default)]
    pub martial_stance: String,
    #[serde(default)]
    pub still_charges: u8,
    #[serde(default)]
    pub swift_momentum: u8,
    #[serde(default)]
    pub orbit_sword: String,
    #[serde(default)]
    pub qinggong_vault: bool,
    #[serde(default)]
    pub qinggong_water: bool,
    #[serde(default)]
    pub top_intent: String,
    #[serde(default)]
    pub teahouse_drink_label: String,
    #[serde(default)]
    pub teahouse_drink_turns: u16,
    #[serde(default)]
    pub teahouse_hooks_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TextSlotVm {
    pub text: String,
    pub slot: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ModalVm {
    pub active: bool,
    pub title: String,
    pub footer: String,
    pub lines: Vec<TextSlotVm>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GaugeVm {
    pub label: String,
    pub value_text: String,
    pub ratio: f32,
    pub slot: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProfileVm {
    pub active: bool,
    pub title: String,
    pub portrait_size: u32,
    pub active_tab: usize,
    pub can_probe: bool,
    pub tabs: Vec<String>,
    pub gauges: Vec<GaugeVm>,
    pub footer: String,
    pub lines: Vec<TextSlotVm>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MenuRowVm {
    pub label: String,
    pub hovered: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MenuVm {
    pub active: bool,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub title: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub row_height: f32,
    pub padding: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footer: Option<String>,
    pub rows: Vec<MenuRowVm>,
    #[serde(default)]
    pub all_rows: Vec<MenuRowVm>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct InventoryRowVm {
    pub label: String,
    pub slot: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct InventoryVm {
    pub active: bool,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub row_height: f32,
    pub padding: f32,
    pub rows: Vec<InventoryRowVm>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EndScreenVm {
    pub active: bool,
    pub title: String,
    pub title_slot: u8,
    pub footer: String,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TutorialChapterVm {
    pub chapter: u8,
    pub track: u8,
    pub track_order: u8,
    pub title: String,
    pub difficulty: String,
    pub summary: String,
    pub live_example: String,
    pub can_continue_sandbox: bool,
    pub steps: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TutorialUiVm {
    pub active: bool,
    pub academy_mode: bool,
    pub chapter: u8,
    pub chapter_title: String,
    pub completed: bool,
    pub can_continue_sandbox: bool,
    pub safe_practice: bool,
    pub step_index: usize,
    pub step_total: usize,
    pub step_title: String,
    pub objective: String,
    pub worked_example: String,
    pub has_target_tile: bool,
    pub target_x: i32,
    pub target_y: i32,
    pub target_tile_label: String,
    pub target_hud_action: String,
    #[serde(default)]
    pub guide_window: String,
    #[serde(default)]
    pub guide_tab: String,
    #[serde(default)]
    pub guide_control: String,
    #[serde(default)]
    pub guide_callout: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jit_tip: Option<JitDaoTipVm>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct JitDaoTipVm {
    pub id: String,
    pub title: String,
    pub body: String,
    pub compendium_cat: i32,
    pub compendium_query: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CompendiumEntryVm {
    pub category: u8,
    pub title: String,
    pub hotkeys: String,
    pub summary: String,
    pub worked_example: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DaoCompendiumVm {
    pub category: i32,
    pub query: String,
    pub entries: Vec<CompendiumEntryVm>,
    pub controls: Vec<TextSlotVm>,
    pub control_groups: serde_json::Value,
}
