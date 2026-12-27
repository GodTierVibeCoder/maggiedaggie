//! Phase 1 (v0.5.30): Martial Choreography.
//!
//! - Four classic Martial Stances (`Fierce`, `Yielding`, `Swift`, `Still`) that directly
//!   answer enemy 1-turn intent badges (`Brace`, `Rush`, `Aim`, and single-stroke draws).
//! - Map-level *Qinggong* traversal (`Water-Striding` ripple VFX and `Cloud-Vault` hops
//!   over low fences, cliff edges, windows, and interior walls).
//! - Weapon Intent (*Jianyi / Daoyi*) tiers earned from combat deeds, driving autonomous
//!   orbiting Natal Flying Sword projection and projectile interception.
//! - Gu Long ink-wash finishing blows (`VfxEvent::InkSlashSeal`) with vermilion seal stamps.

use crate::components::*;
use crate::content::ContentRegistry;
use crate::grid::{Direction, GridPos, Tile, TileMap};
use crate::scene_popups::{ScenePopupQueue, VfxEvent};
use crate::skills::{SkillId, practice, skill_level};
use crate::systems::{capitalize, push_log_seen};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The four zero-turn Martial Stances (*Jiazi*).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MartialStance {
    Fierce,
    Yielding,
    Swift,
    #[default]
    Still,
}

impl MartialStance {
    pub const ALL: [MartialStance; 4] = [
        Self::Fierce,
        Self::Yielding,
        Self::Swift,
        Self::Still,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Fierce => "fierce",
            Self::Yielding => "yielding",
            Self::Swift => "swift",
            Self::Still => "still",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Fierce => "Fierce (Gang)",
            Self::Yielding => "Yielding (Rou)",
            Self::Swift => "Swift (Qing)",
            Self::Still => "Still (Jing)",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Fierce => "Fierce",
            Self::Yielding => "Yield",
            Self::Swift => "Swift",
            Self::Still => "Still",
        }
    }

    pub const fn summary(self) -> &'static str {
        match self {
            Self::Fierce => "+15% DMG, -8 ACC, shatters Brace guards & knocks foes back.",
            Self::Yielding => "-10% DMG, +10 dodge, ripostes misses & throws Rush attackers.",
            Self::Swift => "+8 ACC, +10% crit, sidesteps Aim bolts with momentum.",
            Self::Still => "-18% DMG taken, builds up to 3 Draw charges for One-Stroke Draw.",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Fierce => Self::Yielding,
            Self::Yielding => Self::Swift,
            Self::Swift => Self::Still,
            Self::Still => Self::Fierce,
        }
    }

    pub fn from_key(k: &str) -> Option<Self> {
        match k.trim().to_ascii_lowercase().as_str() {
            "fierce" | "gang" => Some(Self::Fierce),
            "yielding" | "yield" | "rou" => Some(Self::Yielding),
            "swift" | "qing" => Some(Self::Swift),
            "still" | "jing" => Some(Self::Still),
            _ => None,
        }
    }
}

/// Weapon Intent (*Jianyi / Daoyi*) disciplines earned through deeds in combat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeaponIntentKind {
    Sword,
    Saber,
    Fist,
    Spear,
    Zither,
}

impl WeaponIntentKind {
    pub const fn key(self) -> &'static str {
        match self {
            Self::Sword => "sword",
            Self::Saber => "saber",
            Self::Fist => "fist",
            Self::Spear => "spear",
            Self::Zither => "zither",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Sword => "Sword",
            Self::Saber => "Saber",
            Self::Fist => "Fist",
            Self::Spear => "Spear",
            Self::Zither => "Zither",
        }
    }
}

pub fn intent_tier_from_exp(exp: u16) -> u8 {
    if exp >= 200 {
        3
    } else if exp >= 90 {
        2
    } else if exp >= 30 {
        1
    } else {
        0
    }
}

pub const fn intent_tier_roman(tier: u8) -> &'static str {
    match tier {
        1 => "I",
        2 => "II",
        3 => "III",
        _ => "0",
    }
}

pub const fn intent_tier_title(tier: u8) -> &'static str {
    match tier {
        1 => "Awakened",
        2 => "Manifest",
        3 => "Sovereign",
        _ => "Dormant",
    }
}

/// Per-entity martial posture, draw charges, momentum, weapon intent XP, and sword intercept cooldown.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MartialChoreography {
    pub stance: MartialStance,
    pub still_draw_charges: u8,
    pub swift_momentum_turns: u8,
    pub intent_exp: BTreeMap<WeaponIntentKind, u16>,
    pub orbit_intercept_cd: u8,
}

pub fn active_stance(world: &World, actor: Entity) -> MartialStance {
    world
        .get::<MartialChoreography>(actor)
        .map_or(MartialStance::default(), |m| m.stance)
}

pub fn still_draw_charges(world: &World, actor: Entity) -> u8 {
    world
        .get::<MartialChoreography>(actor)
        .map_or(0, |m| m.still_draw_charges)
}

pub fn swift_momentum_turns(world: &World, actor: Entity) -> u8 {
    world
        .get::<MartialChoreography>(actor)
        .map_or(0, |m| m.swift_momentum_turns)
}

pub fn set_martial_stance(world: &mut World, actor: Entity, stance: MartialStance) -> String {
    let is_player = world.get::<DirectPlayerControl>(actor).is_some();
    let changed = if let Some(mut mc) = world.get_mut::<MartialChoreography>(actor) {
        let diff = mc.stance != stance;
        mc.stance = stance;
        if stance != MartialStance::Still {
            mc.still_draw_charges = 0;
        }
        diff
    } else {
        world.entity_mut(actor).insert(MartialChoreography {
            stance,
            ..Default::default()
        });
        true
    };
    let msg = format!("Stance: {} ({})", stance.label(), stance.summary());
    if is_player && changed {
        if let Some(pos) = world.get::<GridPos>(actor).copied() {
            world
                .resource_mut::<ScenePopupQueue>()
                .push_floating(pos, format!("{}!", stance.short_label()), "callout");
        }
        crate::systems::push_log(world, &msg);
    }
    msg
}

pub fn cycle_martial_stance(world: &mut World, actor: Entity) -> MartialStance {
    let next = active_stance(world, actor).next();
    let _ = set_martial_stance(world, actor, next);
    next
}

pub fn intent_kind_from_skill(sk: Option<SkillId>) -> WeaponIntentKind {
    match sk {
        Some(SkillId::Swordplay) => WeaponIntentKind::Sword,
        Some(SkillId::SabreCleaving) => WeaponIntentKind::Saber,
        Some(SkillId::SpearReach) => WeaponIntentKind::Spear,
        Some(SkillId::GuqinMusic) => WeaponIntentKind::Zither,
        _ => WeaponIntentKind::Fist,
    }
}

pub fn weapon_intent_exp(world: &World, actor: Entity, kind: WeaponIntentKind) -> u16 {
    world
        .get::<MartialChoreography>(actor)
        .and_then(|m| m.intent_exp.get(&kind).copied())
        .unwrap_or(0)
}

pub fn weapon_intent_tier(world: &World, actor: Entity, kind: WeaponIntentKind) -> u8 {
    intent_tier_from_exp(weapon_intent_exp(world, actor, kind))
}

pub fn highest_weapon_intent(world: &World, actor: Entity) -> Option<(WeaponIntentKind, u8, u16)> {
    let mc = world.get::<MartialChoreography>(actor)?;
    let mut best: Option<(WeaponIntentKind, u8, u16)> = None;
    for (&kind, &exp) in &mc.intent_exp {
        if exp == 0 {
            continue;
        }
        let tier = intent_tier_from_exp(exp);
        if best.is_none_or(|(_, bt, be)| (tier, exp) > (bt, be)) {
            best = Some((kind, tier, exp));
        }
    }
    best
}

pub fn gain_weapon_intent(
    world: &mut World,
    actor: Entity,
    kind: WeaponIntentKind,
    amount: u16,
    reason: &str,
) {
    if amount == 0 || world.get::<Dead>(actor).is_some() {
        return;
    }
    let (prev_tier, new_tier, new_exp) = {
        if world.get::<MartialChoreography>(actor).is_none() {
            world.entity_mut(actor).insert(MartialChoreography::default());
        }
        let Some(mut mc) = world.get_mut::<MartialChoreography>(actor) else {
            return;
        };
        let entry = mc.intent_exp.entry(kind).or_insert(0);
        let prev = intent_tier_from_exp(*entry);
        *entry = entry.saturating_add(amount).min(500);
        let next = intent_tier_from_exp(*entry);
        (prev, next, *entry)
    };
    if new_tier > prev_tier && world.get::<DirectPlayerControl>(actor).is_some() {
        let title = intent_tier_title(new_tier);
        let roman = intent_tier_roman(new_tier);
        let text = format!(
            "{} Intent awakens to {} ({roman}) after {reason}! ({new_exp} XP)",
            kind.label(),
            title
        );
        let pos = world.get::<GridPos>(actor).copied();
        let mut q = world.resource_mut::<ScenePopupQueue>();
        q.push_toast(text.clone(), "breakthrough");
        if let Some(pos) = pos {
            q.push_floating(pos, format!("{} INTENT {roman}!", kind.label().to_uppercase()), "callout");
        }
        crate::systems::push_log(world, text);
    }
}

fn item_is_sword(world: &World, item: Entity) -> bool {
    let reg = world.resource::<ContentRegistry>();
    let Some(kind) = world.get::<ItemKind>(item).map(|k| k.0.as_str()) else {
        return false;
    };
    let low = kind.to_ascii_lowercase();
    if low.contains("jian") || low.contains("sword") {
        return true;
    }
    reg.items
        .get(kind)
        .and_then(|d| d.weapon_family.as_deref())
        .is_some_and(|fam| fam == "jian")
}

fn sword_orbit_sprite_for_item(world: &World, item: Entity) -> &'static str {
    let mut text = world
        .get::<ItemKind>(item)
        .map(|k| k.0.to_ascii_lowercase())
        .unwrap_or_default();
    if let Some(dn) = world.get::<DisplayName>(item) {
        text.push(' ');
        text.push_str(&dn.0.to_ascii_lowercase());
    }
    if let Some(inst) = world.get::<ItemInstance>(item) {
        for enc in &inst.enchantments {
            text.push(' ');
            text.push_str(&enc.to_ascii_lowercase());
        }
    }
    if text.contains("fire") || text.contains("flame") || text.contains("blood") || text.contains("demonic") || text.contains("crimson") || text.contains("asura") {
        "orbit_sword_crimson"
    } else if text.contains("gold") || text.contains("heaven") || text.contains("immortal") || text.contains("thunder") || text.contains("sun") {
        "orbit_sword_gold"
    } else if text.contains("frost") || text.contains("ice") || text.contains("water") || text.contains("cloud") || text.contains("azure") {
        "orbit_sword_azure"
    } else {
        "orbit_sword_jade"
    }
}

/// Returns the orbiting Natal Flying Sword sprite key when `actor` can project one.
pub fn has_orbiting_flying_sword(world: &World, actor: Entity) -> Option<&'static str> {
    if world.get::<Dead>(actor).is_some() {
        return None;
    }
    let actor_sid = world.get::<StableId>(actor).map(|s| s.0)?;
    let sword_tier = weapon_intent_tier(world, actor, WeaponIntentKind::Sword);
    if sword_tier == 0 {
        return None;
    }
    let golden_core_plus = world.get::<Cultivation>(actor).is_some_and(|c| {
        let reg = world.resource::<ContentRegistry>();
        let gc = reg.realms.get("golden_core").map_or(4, |r| r.order);
        reg.realms.get(&c.realm).is_some_and(|r| r.order >= gc)
    });
    let is_sword_spirit = world
        .get::<crate::species::NonHumanState>(actor)
        .is_some_and(|nh| nh.species == crate::species::PlayableSpecies::SwordSpirit);
    if sword_tier < 2 && !(golden_core_plus || is_sword_spirit) {
        return None;
    }

    let mut found_item: Option<Entity> = None;
    if let Some(body) = world.get::<Body>(actor) {
        for it in body.equipped() {
            let bound = world.get::<ItemInstance>(it).is_some_and(|i| i.bound_to == Some(actor_sid));
            if bound && item_is_sword(world, it) {
                found_item = Some(it);
                break;
            }
        }
    }
    if found_item.is_none()
        && let Some(inv) = world.get::<Inventory>(actor)
    {
        for &it in &inv.items {
            let bound = world.get::<ItemInstance>(it).is_some_and(|i| i.bound_to == Some(actor_sid));
            if bound && item_is_sword(world, it) {
                found_item = Some(it);
                break;
            }
        }
    }
    found_item.map(|it| sword_orbit_sprite_for_item(world, it))
}

/// True when `actor` can perform a *Qinggong* Cloud-Vault over fences/cliffs/windows (and low walls).
pub fn can_cloud_vault(world: &World, actor: Entity) -> bool {
    if world.get::<crate::sect::CommanderCursor>(actor).is_some() {
        return false;
    }
    if world.get::<Techniques>(actor).is_some_and(|t| t.0.iter().any(|id| id == "cloud_step")) {
        return true;
    }
    if skill_level(world, actor, SkillId::QinggongLightness) >= 2 {
        return true;
    }
    if let Some(cult) = world.get::<Cultivation>(actor) {
        let reg = world.resource::<ContentRegistry>();
        let foundation = reg.realms.get("foundation_establishment").map_or(3, |r| r.order);
        if reg.realms.get(&cult.realm).is_some_and(|r| r.order >= foundation) {
            return true;
        }
    }
    false
}

pub fn can_vault_interior_wall(world: &World, actor: Entity) -> bool {
    if skill_level(world, actor, SkillId::QinggongLightness) >= 5 {
        return true;
    }
    if let Some(cult) = world.get::<Cultivation>(actor) {
        let reg = world.resource::<ContentRegistry>();
        let foundation = reg.realms.get("foundation_establishment").map_or(3, |r| r.order);
        return reg.realms.get(&cult.realm).is_some_and(|r| r.order >= foundation);
    }
    false
}

pub fn is_vaultable_tile(map: &TileMap, obstacle: GridPos, allow_wall: bool) -> bool {
    if !map.in_bounds(obstacle) {
        return false;
    }
    match map.get(obstacle) {
        Tile::TimberFence | Tile::CliffEdge | Tile::Window => true,
        Tile::Wall => {
            allow_wall
                && obstacle.x > 0
                && obstacle.y > 0
                && obstacle.x + 1 < map.width()
                && obstacle.y + 1 < map.height()
        }
        _ => false,
    }
}

/// Attempts a *Qinggong* Cloud-Vault over `obstacle` to the tile directly beyond it.
/// Returns `Some(landing_pos)` when the vault succeeds and updates the actor's position, Qi, and VFX.
pub fn try_cloud_vault(world: &mut World, actor: Entity, from: GridPos, obstacle: GridPos) -> Option<GridPos> {
    if !can_cloud_vault(world, actor) || world.get::<Dead>(actor).is_some() {
        return None;
    }
    let dx = (obstacle.x - from.x).signum();
    let dy = (obstacle.y - from.y).signum();
    if dx == 0 && dy == 0 {
        return None;
    }
    let allow_wall = can_vault_interior_wall(world, actor);
    let land = GridPos::new(obstacle.x + dx, obstacle.y + dy);
    let (obs_label, valid_tile) = {
        let map = world.resource::<TileMap>();
        let ok = is_vaultable_tile(map, obstacle, allow_wall)
            && map.in_bounds(land)
            && map.is_walkable(land);
        (map.get(obstacle).label().to_string(), ok)
    };
    if !valid_tile {
        return None;
    }
    let occupied = world.iter_entities().any(|er| {
        if er.id() == actor || er.get::<Dead>().is_some() {
            return false;
        }
        let Some(gp) = er.get::<GridPos>() else {
            return false;
        };
        if er.get::<BlocksMovement>().is_some() {
            let fp = er
                .get::<MultiTileFootprint>()
                .copied()
                .unwrap_or(MultiTileFootprint { width: 1, height: 1 });
            if fp.covers(*gp, land) {
                return true;
            }
        }
        if *gp == land
            && let Some(pf) = er.get::<PlacedFurniture>()
        {
            return world
                .resource::<ContentRegistry>()
                .furniture
                .get(&pf.def_id)
                .is_some_and(|d| {
                    if d.category == crate::content::FurnitureCategory::Door {
                        pf.closed
                    } else {
                        d.blocks_movement
                    }
                });
        }
        false
    });
    if occupied {
        return None;
    }
    let qi_cost = if crate::ascension_paths::unbound_flesh_tier_of(world, actor) >= 1 {
        0
    } else {
        2
    };
    if qi_cost > 0 {
        let cur_qi = world.get::<Qi>(actor).map_or(0, |q| q.current);
        if cur_qi < qi_cost {
            if world.get::<DirectPlayerControl>(actor).is_some() {
                crate::systems::push_log(world, "Not enough Qi to execute a Cloud Vault (needs 2 Qi).");
            }
            return None;
        }
        if let Some(mut q) = world.get_mut::<Qi>(actor) {
            q.current -= qi_cost;
        }
    }
    if let Some(mut pos) = world.get_mut::<GridPos>(actor) {
        *pos = land;
    }
    practice(world, actor, SkillId::QinggongLightness, 2);
    {
        let mut q = world.resource_mut::<ScenePopupQueue>();
        q.push_vfx(VfxEvent::Afterimage {
            from_x: from.x,
            from_y: from.y,
            to_x: land.x,
            to_y: land.y,
            color_slot: 30,
        });
        q.push_floating(land, "Cloud Vault!", "callout");
    }
    if world.get::<DirectPlayerControl>(actor).is_some() {
        let cost_note = if qi_cost > 0 { format!(" (-{qi_cost} Qi)") } else { String::new() };
        crate::systems::push_log(world, format!("You vault cleanly over the {obs_label} with Cloud-Stepping Qinggong{cost_note}!"));
        crate::tutorial::mark_milestone(world, crate::tutorial::MS_MARTIAL_CHOREOGRAPHY);
    }
    Some(land)
}

/// Emits subtle water-stride ripple VFX and light Qinggong XP when skimming across water.
pub fn on_water_stride_step(world: &mut World, actor: Entity, to: GridPos) {
    if world.get::<Dead>(actor).is_some() || world.get::<crate::sect::CommanderCursor>(actor).is_some() {
        return;
    }
    let tile = world.resource::<TileMap>().get(to);
    if !(tile.is_water() || tile == Tile::LotusPond) || !crate::swimming::can_skim_water(world, actor) {
        return;
    }
    world.resource_mut::<ScenePopupQueue>().push_vfx(VfxEvent::CellBurst {
        cx: to.x,
        cy: to.y,
        cells: vec![(to.x, to.y)],
        motif: "water_splash".to_string(),
        color_slot: 30,
        shockwave: false,
    });
    if world.get::<DirectPlayerControl>(actor).is_some() {
        practice(world, actor, SkillId::QinggongLightness, 1);
    }
}

/// Emits a Gu Long ink-wash slash and vermilion calligraphy seal stamp over `pos`.
pub fn emit_ink_slash_finisher(world: &mut World, pos: GridPos, seal_text: &str, color_slot: u8) {
    let mut q = world.resource_mut::<ScenePopupQueue>();
    q.push_vfx(VfxEvent::InkSlashSeal {
        x: pos.x,
        y: pos.y,
        seal_text: seal_text.to_string(),
        color_slot,
    });
    q.push_vfx(VfxEvent::CameraPulse {
        shake_px: 5,
        duration_ms: 170,
        flash_slot: color_slot,
    });
}

/// Checks if a `Yielding` defender redirects an incoming `Rush` attack, throwing the rusher aside.
pub fn try_yielding_counter_rush(
    world: &mut World,
    defender: Entity,
    attacker: Entity,
    rush_dir: Direction,
) -> bool {
    if active_stance(world, defender) != MartialStance::Yielding || world.get::<Dead>(defender).is_some() {
        return false;
    }
    let (Some(def_pos), Some(att_pos)) = (
        world.get::<GridPos>(defender).copied(),
        world.get::<GridPos>(attacker).copied(),
    ) else {
        return false;
    };
    let (d_name, _) = crate::systems::label(world, defender);
    let (a_name, _) = crate::systems::label(world, attacker);
    let throw_dir = rush_dir;
    let (throw_pos, slammed_wall) = {
        let map = world.resource::<TileMap>();
        let mut throw_pos = att_pos;
        let mut slammed_wall = false;
        for step in 1..=2 {
            let cand = GridPos::new(def_pos.x + throw_dir.delta().0 * step, def_pos.y + throw_dir.delta().1 * step);
            if !map.in_bounds(cand) || !map.is_walkable(cand) {
                slammed_wall = true;
                break;
            }
            let blocked = world.iter_entities().any(|er| {
                er.id() != attacker
                    && er.get::<Dead>().is_none()
                    && er.get::<BlocksMovement>().is_some()
                    && er.get::<GridPos>().copied() == Some(cand)
            });
            if blocked {
                slammed_wall = true;
                break;
            }
            throw_pos = cand;
        }
        (throw_pos, slammed_wall)
    };
    if let Some(mut gp) = world.get_mut::<GridPos>(attacker) {
        *gp = throw_pos;
    }
    let att_sid = world.get::<StableId>(attacker).map_or(0, |s| s.0);
    let tier = highest_weapon_intent(world, defender).map_or(0, |(_, t, _)| t) as i32;
    let throw_dmg = 4 + tier * 2 + if slammed_wall { 3 } else { 0 };
    if slammed_wall {
        crate::surfaces::apply_stun(world, attacker, 1);
    }
    {
        let mut q = world.resource_mut::<ScenePopupQueue>();
        if throw_pos != att_pos {
            q.push_vfx(VfxEvent::Slide {
                entity_sid: att_sid,
                from_x: att_pos.x,
                from_y: att_pos.y,
                to_x: throw_pos.x,
                to_y: throw_pos.y,
                impact: "redirect".to_string(),
            });
        }
        q.push_floating(throw_pos, "YIELDING THROW!", "callout");
    }
    emit_ink_slash_finisher(world, throw_pos, "REDIRECT", 30);
    push_log_seen(
        world,
        &[defender, attacker],
        format!(
            "{} turns {}'s momentum aside in a Yielding throw ({throw_dmg} dmg{})!",
            capitalize(&d_name),
            a_name,
            if slammed_wall { ", stunned" } else { "" }
        ),
    );
    crate::systems::deal_systemic_damage(world, attacker, Some(defender), throw_dmg);
    gain_weapon_intent(world, defender, WeaponIntentKind::Fist, 4, "redirecting a furious charge");
    true
}

/// Checks orbiting Flying Sword interception first, then `Swift` stance sidestep against aimed bolts.
pub fn try_swift_or_orbit_counter_bolt(
    world: &mut World,
    defender: Entity,
    shooter: Entity,
    from: GridPos,
    def_pos: GridPos,
) -> bool {
    if world.get::<Dead>(defender).is_some() {
        return false;
    }
    let (d_name, _) = crate::systems::label(world, defender);
    let (s_name, _) = crate::systems::label(world, shooter);

    // 1. Autonomous orbiting Natal Flying Sword intercept
    let orbit_ready = has_orbiting_flying_sword(world, defender).is_some()
        && world
            .get::<MartialChoreography>(defender)
            .is_some_and(|m| m.orbit_intercept_cd == 0);
    if orbit_ready {
        if let Some(mut mc) = world.get_mut::<MartialChoreography>(defender) {
            mc.orbit_intercept_cd = 3;
        }
        {
            let mut q = world.resource_mut::<ScenePopupQueue>();
            q.push_vfx(VfxEvent::Beam {
                from_x: def_pos.x,
                from_y: def_pos.y,
                to_x: from.x.midpoint(def_pos.x),
                to_y: from.y.midpoint(def_pos.y),
                motif: "sword_crescent".to_string(),
                color_slot: 30,
            });
            q.push_floating(def_pos, "SWORD INTERCEPT!", "callout");
        }
        push_log_seen(
            world,
            &[defender, shooter],
            format!("{}'s orbiting flying sword darts out and cleaves {s_name}'s bolt in two!", capitalize(&d_name)),
        );
        gain_weapon_intent(world, defender, WeaponIntentKind::Sword, 3, "intercepting a flying bolt");
        return true;
    }

    // 2. Swift stance sidestep with afterimage + momentum bonus
    if active_stance(world, defender) == MartialStance::Swift {
        let dir_x = (def_pos.x - from.x).signum();
        let dir_y = (def_pos.y - from.y).signum();
        let perp_candidates = if dir_x != 0 && dir_y != 0 {
            [(-dir_y, dir_x), (dir_y, -dir_x), (0, -dir_y), (-dir_x, 0)]
        } else if dir_x != 0 {
            [(0, -1), (0, 1), (-dir_x, -1), (-dir_x, 1)]
        } else {
            [(-1, 0), (1, 0), (-1, -dir_y), (1, -dir_y)]
        };
        let step_to: Option<GridPos> = {
            let map = world.resource::<TileMap>();
            perp_candidates.into_iter().find_map(|(px, py)| {
                let cand = GridPos::new(def_pos.x + px, def_pos.y + py);
                if !map.in_bounds(cand) || !map.is_walkable(cand) {
                    return None;
                }
                let occupied = world.iter_entities().any(|er| {
                    er.id() != defender
                        && er.get::<Dead>().is_none()
                        && er.get::<BlocksMovement>().is_some()
                        && er.get::<GridPos>().copied() == Some(cand)
                });
                (!occupied).then_some(cand)
            })
        };
        if let Some(land) = step_to {
            if let Some(mut gp) = world.get_mut::<GridPos>(defender) {
                *gp = land;
            }
            if let Some(mut mc) = world.get_mut::<MartialChoreography>(defender) {
                mc.swift_momentum_turns = 2;
            } else {
                world.entity_mut(defender).insert(MartialChoreography {
                    stance: MartialStance::Swift,
                    swift_momentum_turns: 2,
                    ..Default::default()
                });
            }
            practice(world, defender, SkillId::QinggongLightness, 1);
            {
                let mut q = world.resource_mut::<ScenePopupQueue>();
                q.push_vfx(VfxEvent::Afterimage {
                    from_x: def_pos.x,
                    from_y: def_pos.y,
                    to_x: land.x,
                    to_y: land.y,
                    color_slot: 30,
                });
                q.push_floating(land, "SWIFT SIDESTEP!", "callout");
            }
            push_log_seen(
                world,
                &[defender, shooter],
                format!("{} ghosts sideways in Swift stance, leaving an afterimage as {s_name}'s bolt misses!", capitalize(&d_name)),
            );
            gain_weapon_intent(world, defender, WeaponIntentKind::Fist, 3, "sidestepping an aimed shot");
            return true;
        }
    }
    false
}

/// Ticks per-turn martial choreography timers and charges `Still` draw when waiting near foes.
pub fn tick_choreography_turn(world: &mut World, actor: Entity, waited: bool) {
    if world.get::<Dead>(actor).is_some() || world.get::<crate::sect::CommanderCursor>(actor).is_some() {
        return;
    }
    let has_nearby_hostile = if waited && active_stance(world, actor) == MartialStance::Still {
        if let (Some(apos), Some(afac)) = (
            world.get::<GridPos>(actor).copied(),
            world.get::<Faction>(actor).map(|f| f.0.clone()),
        ) {
            world.iter_entities().any(|er| {
                er.id() != actor
                    && er.get::<Dead>().is_none()
                    && er.get::<HostileAi>().is_some()
                    && er.get::<Faction>().is_some_and(|f| f.0 != afac)
                    && er.get::<GridPos>().is_some_and(|gp| gp.chebyshev(apos) <= 8)
            })
        } else {
            false
        }
    } else {
        false
    };
    let is_player = world.get::<DirectPlayerControl>(actor).is_some();
    let mut drew_charge: Option<u8> = None;
    if let Some(mut mc) = world.get_mut::<MartialChoreography>(actor) {
        if mc.orbit_intercept_cd > 0 {
            mc.orbit_intercept_cd -= 1;
        }
        if mc.swift_momentum_turns > 0 {
            mc.swift_momentum_turns -= 1;
        }
        if has_nearby_hostile && mc.still_draw_charges < 3 {
            mc.still_draw_charges += 1;
            drew_charge = Some(mc.still_draw_charges);
        }
    }
    if is_player
        && let Some(ch) = drew_charge
        && let Some(pos) = world.get::<GridPos>(actor).copied()
    {
        world
            .resource_mut::<ScenePopupQueue>()
            .push_floating(pos, format!("Drawing Qi ({ch}/3)"), "qi");
    }
}

impl crate::sim::Simulation {
    pub fn player_martial_stance(&mut self) -> MartialStance {
        self.player()
            .map_or(MartialStance::default(), |p| active_stance(self.world(), p))
    }

    pub fn set_player_martial_stance(&mut self, stance: MartialStance) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        if let Some(ref mut log) = self.replay {
            log.commands.push(crate::save::ReplayCommand::SetMartialStance(stance));
        }
        let msg = set_martial_stance(self.world_mut(), player, stance);
        crate::tutorial::tick_tutorial(self.world_mut());
        Ok(msg)
    }

    pub fn cycle_player_martial_stance(&mut self) -> Result<MartialStance, String> {
        let next = self.player_martial_stance().next();
        let _ = self.set_player_martial_stance(next)?;
        Ok(next)
    }
}
