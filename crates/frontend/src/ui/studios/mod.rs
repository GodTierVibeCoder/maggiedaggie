//! V0.5.12 Split-Pane Graphical Studio JSON snapshots & actions for:
//! - Keep-Open Inventory Drawer (stacked items, Spatial Rings, Auto-Bag, Lock, Gear Deltas, Quickbar Q1..Q4)
//! - Split-Pane Crafting & Refinement Studio (live workstations, wrapped recipes, Stage-2 material picker, batch)
//! - Split-Pane Cultivation & 14-Meridian Studio (meridian diagram, tribulation gauge, chunked meditation, Ti Xiu / Pure Soul)
//! - Drained UI notifications (Breakthrough / Sect Induction Scene Popups, Toasts, Floating Map Text)

pub mod inventory;
pub mod crafting;
pub mod cultivation;
pub mod species_poi;

use crate::input::Frontend;
use sim_core::components::{ItemKind, StableId};
use sim_core::content::{CraftDiscipline, ItemCategory};
use sim_core::Entity;

pub(super) fn capitalize_word(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

pub(super) fn find_entity_by_sid(fe: &Frontend, sid: u64) -> Option<Entity> {
    if sid == 0 {
        return None;
    }
    fe.game
        .sim
        .world()
        .iter_entities()
        .find_map(|e| e.get::<StableId>().is_some_and(|s| s.0 == sid).then_some(e.id()))
}

pub(super) fn item_def_id(fe: &Frontend, e: Entity) -> String {
    fe.game
        .sim
        .world()
        .get::<ItemKind>(e)
        .map_or_else(String::new, |k| k.0.clone())
}

pub(super) fn item_category_bucket(cat: ItemCategory, is_container: bool, def_id: &str) -> &'static str {
    if is_container {
        return "bags";
    }
    match cat {
        ItemCategory::Weapon | ItemCategory::Armor | ItemCategory::Tool | ItemCategory::Trinket => "gear",
        ItemCategory::Pill | ItemCategory::Food | ItemCategory::Manual => "pills",
        ItemCategory::LiquidContainer
            if def_id.contains("bag")
                || def_id.contains("pouch")
                || def_id.contains("ring")
                || def_id.contains("gourd")
                || def_id.contains("satchel")
                || def_id.contains("box") =>
        {
            "bags"
        }
        _ => "mats",
    }
}

pub(super) fn recipe_category(d: CraftDiscipline, out_id: &str) -> &'static str {
    if out_id.contains("bag")
        || out_id.contains("satchel")
        || out_id.contains("box")
        || out_id.contains("gourd")
        || out_id.contains("kit")
        || out_id.contains("furniture")
    {
        return "bags_kits";
    }
    if out_id.contains("pickaxe")
        || out_id.contains("axe")
        || out_id.contains("sickle")
        || out_id.contains("rod")
        || out_id.contains("hammer")
    {
        return "tools";
    }
    match d {
        CraftDiscipline::Alchemy => "alchemy",
        CraftDiscipline::Cooking => "cooking",
        CraftDiscipline::Forging | CraftDiscipline::Tailoring => "gear",
        CraftDiscipline::Carpentry
        | CraftDiscipline::Masonry
        | CraftDiscipline::Talisman
        | CraftDiscipline::Puppetry => "bags_kits",
    }
}

pub(super) fn quality_rank(q: Option<&str>) -> u8 {
    match q.unwrap_or("") {
        "Divine" | "Immortal" => 6,
        "Peerless" | "Masterwork" => 5,
        "Flawless" | "Superior" => 4,
        "Fine" => 3,
        "Standard" | "Common" => 2,
        "Crude" | "Shoddy" => 1,
        _ => 0,
    }
}

/// Normalized `(x, y)` coordinates (`0..1` x `0..1`) for the 14 classic meridians + Lower Dantian silhouette.
pub(super) fn meridian_chart_coords(idx: usize, name: &str, kind: &str) -> (f32, f32) {
    let low = name.to_lowercase();
    if kind == "dantian" || low.contains("dantian") {
        return (0.50, 0.56);
    }
    if low.contains("governing") || low.contains("du ") {
        return (0.50, 0.16);
    }
    if low.contains("conception") || low.contains("ren ") {
        return (0.50, 0.34);
    }
    if low.contains("belt") || low.contains("dai ") {
        return (0.50, 0.49);
    }
    if low.contains("thrusting") || low.contains("chong") {
        return (0.50, 0.42);
    }
    let presets: [(f32, f32); 14] = [
        (0.32, 0.25),
        (0.68, 0.25),
        (0.24, 0.37),
        (0.76, 0.37),
        (0.20, 0.50),
        (0.80, 0.50),
        (0.36, 0.42),
        (0.64, 0.42),
        (0.38, 0.66),
        (0.62, 0.66),
        (0.34, 0.78),
        (0.66, 0.78),
        (0.39, 0.89),
        (0.61, 0.89),
    ];
    presets[idx % presets.len()]
}
