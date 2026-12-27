//! Queued UI notifications for Breakthrough Scenes, Sect Induction Ceremonies,
//! non-blocking Toast banners, and floating map text popups.

use crate::grid::GridPos;
use bevy_ecs::prelude::Resource;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScenePopupData {
    pub kind: String,
    #[serde(default)]
    pub icon: String,
    pub title: String,
    pub subtitle: String,
    pub flavor: String,
    pub lines: Vec<String>,
    pub badges: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToastNotice {
    pub text: String,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FloatingMapText {
    pub x: i32,
    pub y: i32,
    pub text: String,
    pub kind: String,
}

/// Pure-data grid VFX event drained by frontends for Qud-style combat juice and shader rings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum VfxEvent {
    Lunge {
        actor_sid: u64,
        from_x: i32,
        from_y: i32,
        to_x: i32,
        to_y: i32,
        color_slot: u8,
    },
    Slide {
        entity_sid: u64,
        from_x: i32,
        from_y: i32,
        to_x: i32,
        to_y: i32,
        impact: String,
    },
    Beam {
        from_x: i32,
        from_y: i32,
        to_x: i32,
        to_y: i32,
        motif: String,
        color_slot: u8,
    },
    CellBurst {
        cx: i32,
        cy: i32,
        cells: Vec<(i32, i32)>,
        motif: String,
        color_slot: u8,
        shockwave: bool,
    },
    Afterimage {
        from_x: i32,
        from_y: i32,
        to_x: i32,
        to_y: i32,
        color_slot: u8,
    },
    TribulationPillar {
        x: i32,
        y: i32,
        shockwave: bool,
    },
    CameraPulse {
        shake_px: u8,
        duration_ms: u16,
        flash_slot: u8,
    },
    InkSlashSeal {
        x: i32,
        y: i32,
        seal_text: String,
        color_slot: u8,
    },
}

#[derive(Resource, Debug, Clone, Default)]
pub struct ScenePopupQueue {
    pub scenes: Vec<ScenePopupData>,
    pub toasts: Vec<ToastNotice>,
    pub floating: Vec<FloatingMapText>,
    pub vfx: Vec<VfxEvent>,
}

impl ScenePopupQueue {
    pub fn push_scene(&mut self, scene: ScenePopupData) {
        self.scenes.push(scene);
        if self.scenes.len() > 8 {
            self.scenes.remove(0);
        }
    }

    pub fn push_toast(&mut self, text: impl Into<String>, kind: &str) {
        self.toasts.push(ToastNotice {
            text: text.into(),
            kind: kind.to_string(),
        });
        if self.toasts.len() > 12 {
            self.toasts.remove(0);
        }
    }

    pub fn push_floating(&mut self, pos: GridPos, text: impl Into<String>, kind: &str) {
        self.floating.push(FloatingMapText {
            x: pos.x,
            y: pos.y,
            text: text.into(),
            kind: kind.to_string(),
        });
        if self.floating.len() > 24 {
            self.floating.remove(0);
        }
    }

    pub fn push_vfx(&mut self, ev: VfxEvent) {
        self.vfx.push(ev);
        if self.vfx.len() > 48 {
            self.vfx.remove(0);
        }
    }

    pub fn drain_vfx(&mut self) -> Vec<VfxEvent> {
        std::mem::take(&mut self.vfx)
    }

    pub fn drain_all(&mut self) -> (Option<ScenePopupData>, Vec<ToastNotice>, Vec<FloatingMapText>) {
        let scene = if self.scenes.is_empty() {
            None
        } else {
            Some(self.scenes.remove(0))
        };
        let toasts = std::mem::take(&mut self.toasts);
        let floating = std::mem::take(&mut self.floating);
        (scene, toasts, floating)
    }
}
