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

#[derive(Resource, Debug, Clone, Default)]
pub struct ScenePopupQueue {
    pub scenes: Vec<ScenePopupData>,
    pub toasts: Vec<ToastNotice>,
    pub floating: Vec<FloatingMapText>,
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
