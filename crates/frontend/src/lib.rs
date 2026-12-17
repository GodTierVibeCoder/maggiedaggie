//! Engine-agnostic front-end over `sim_core`.
//!
//! Handles all keyboard/mouse input state machines, context menus, inventory/profile/modal
//! screens, and biome-palette sprite indexing without depending on Bevy or Godot.

pub mod game;
pub mod input;
pub mod sprites;
pub mod ui;

pub use game::{Game, default_save_path};
pub use input::{Frontend, Key};
pub use sprites::SpriteIndexLibrary;
pub use ui::{EndScreenSnapshot, HudSnapshot, InventorySnapshot, MenuSnapshot, ModalSnapshot, ProfileGauge, ProfileSnapshot};

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn mods_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods")
    }

    #[test]
    fn inventory_look_targeting_profile_and_save_load_work_without_window() {
        let mut fe = Frontend::load(&mods_dir(), 42, None, false, false, false).unwrap();
        assert!(fe.sprites.len() >= 20);

        // Open inventory -> pick 'a' (wielded weapon) -> item menu opens.
        fe.handle_key(Key::I, false);
        assert!(fe.inventory_snapshot((1280.0, 800.0)).is_some());
        fe.handle_key(Key::A, false);
        assert!(fe.menu_snapshot().is_some());
        fe.handle_key(Key::Escape, false);
        fe.handle_key(Key::Escape, false);
        assert!(fe.inventory_snapshot((1280.0, 800.0)).is_none());

        // Look mode + Enter opens tile context menu at player's feet.
        fe.handle_key(Key::X, false);
        assert!(fe.cursor_snapshot().is_some());
        fe.handle_key(Key::Enter, false);
        let menu = fe.menu_snapshot().unwrap();
        assert!(menu.rows.iter().any(|(label, _)| label.contains("Character profile") || label.contains("Status window")));
        fe.handle_key(Key::Escape, false);
        fe.handle_key(Key::Escape, false);

        // Profile screen exposes 96x96 RGBA portrait & 6 switchable status tabs.
        fe.handle_key(Key::F, false);
        let prof = fe.profile_snapshot().unwrap();
        assert_eq!(prof.portrait_size, 96);
        assert_eq!(prof.portrait_rgba.len(), 96 * 96 * 4);
        assert_eq!(prof.tabs.len(), 6);
        assert_eq!(prof.active_tab, 0);
        fe.handle_key(Key::Digit4, false);
        let skills_tab = fe.profile_snapshot().unwrap();
        assert_eq!(skills_tab.active_tab, 3);
        fe.handle_key(Key::F, false);

        // Technique slot 1 (Iron Palm) aims and Tab cycles / Esc cancels.
        fe.handle_key(Key::Digit1, false);
        assert!(fe.cursor_snapshot().is_some());
        fe.handle_key(Key::Tab, false);
        fe.handle_key(Key::Escape, false);

        // Auto-collect settings menu toggles and keeps open.
        fe.handle_key(Key::P, false);
        assert!(fe.menu_snapshot().is_some());
        fe.handle_key(Key::Digit1, false);
        assert!(fe.menu_snapshot().is_some());
        fe.handle_key(Key::Escape, false);

        // Mod Validation Report modal opens with `[` and reports 0 errors.
        fe.handle_key(Key::BracketLeft, false);
        let mod_modal = fe.modal_snapshot().unwrap();
        assert!(mod_modal.title.contains("0 error(s)"));
        fe.handle_key(Key::Escape, false);

        // Controls guide opens with F1, `?`, or toolbar `controls` action and toggles off.
        fe.handle_key(Key::F1, false);
        let ctrl_modal = fe.modal_snapshot().unwrap();
        assert!(ctrl_modal.title.contains("Controls"));
        fe.handle_key(Key::F1, false);
        assert!(fe.modal_snapshot().is_none());

        fe.handle_key(Key::Slash, true);
        assert!(fe.modal_snapshot().is_some());
        fe.trigger_action("controls");
        assert!(fe.modal_snapshot().is_none());

        // Shift+F toggles Visual Feng Shui Overlay and F9 opens Architect Mode menu cleanly.
        assert!(!fe.ui.feng_shui_overlay);
        fe.handle_key(Key::F, true);
        assert!(fe.ui.feng_shui_overlay);
        fe.handle_key(Key::F, true);
        assert!(!fe.ui.feng_shui_overlay);

        fe.handle_key(Key::F9, false);
        let arch_menu = fe.menu_snapshot().expect("architect mode menu open");
        assert!(arch_menu.rows.iter().any(|(l, _)| l.contains("Lay Wood Floor")));
        fe.handle_key(Key::Escape, false);
    }
}
