//! Social & psychological persona attributes (`Beauty`, `Presence`, `Wit`,
//! `Constitution`, `Willpower`, `Fortune`, `Hygiene`, `Sanity`), double-edged
//! mortal Beauty reactions, veil concealment, Foundation+ Bone-Sculpting,
//! Immortal-Realm Beauty Neutralization (+Sundering Dread), and `"Mad Daoist"`
//! psychosis evasion & unreliable-perception whispers.

use crate::components::{
    ACTION_COST, Body, Cultivation, Dead, DirectPlayerControl, DisplayName, Energy, Faction,
    Health, Inventory, ItemKind, Persona, Portrait, Qi, StableId,
};
use crate::content::{ContentRegistry, PortraitSlot};
use crate::grid::GridPos;
use crate::rng::SimRng;
use crate::sim::Simulation;
use crate::species::PlayableSpecies;
use crate::surfaces::{SurfaceKind, SurfaceMap};
use crate::systems::{GameTime, push_log, push_log_seen};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

/// Eight core mortal/immortal persona & psyche tracks.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersonaStats {
    /// Physical attractiveness / revulsion (`-100..=100`). Locked at early creation;
    /// reshaped only at Foundation+ via risky Bone-Sculpting.
    pub beauty: i16,
    /// Commanding bearing and intimidation (`0..=100`).
    pub presence: u8,
    /// Rhetorical sharpness and reading of schemes (`0..=100`).
    pub wit: u8,
    /// Resilience to miasma, filth, and bodily torment (`0..=100`).
    pub constitution: u8,
    /// Mental fortitude against Heart Demons & horror (`0..=100`).
    pub willpower: u8,
    /// Karmic luck in dangerous encounters & surgery (`0..=100`).
    pub fortune: u8,
    /// Cleanliness (`0..=100`). Drops on corpse butchery; <= 25 creates stench.
    pub hygiene: u8,
    /// Coherence of mind (`0..=100`). <= 35 awakens `"Mad Daoist"` psychosis.
    pub sanity: u8,
    /// Permanent bone-sculpting scar/botch count (creates Dread in Immortal Realm).
    #[serde(default)]
    pub sculpt_botches: u8,
}

impl Default for PersonaStats {
    fn default() -> Self {
        Self {
            beauty: 8,
            presence: 50,
            wit: 50,
            constitution: 50,
            willpower: 50,
            fortune: 50,
            hygiene: 85,
            sanity: 90,
            sculpt_botches: 0,
        }
    }
}

/// Optional persona tuning passed in `CharacterSpec` during Character Creation.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PersonaOverride {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beauty: Option<i16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presence: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wit: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub constitution: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub willpower: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fortune: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sanity: Option<u8>,
}

/// Summary of how another person perceives someone's face & aura.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VisageProfile {
    pub raw_beauty: i16,
    /// Beauty after veil concealment or Immortal-Realm neutralization.
    pub effective_beauty: i16,
    pub veiled: bool,
    pub immortal_neutralized: bool,
    /// Extra intimidation dread from scarred/botched horror in the Immortal Realm (or unmasked grotesque).
    pub sundering_dread: i32,
}

/// Roll deterministic initial `PersonaStats` from an isolated RNG stream.
pub fn generate_persona_stats(
    seed: u64,
    id: StableId,
    traits: &[String],
    physique: Option<&str>,
    species: PlayableSpecies,
) -> PersonaStats {
    let mut rng = crate::portrait::persona_rng(seed ^ 0x5E45_04A1_u64, id);
    let mut beauty = if rng.chance(6) {
        rng.range_inclusive(-88, -62) as i16
    } else if rng.chance(8) {
        rng.range_inclusive(76, 94) as i16
    } else {
        rng.range_inclusive(-34, 48) as i16
    };
    let mut presence = rng.range_inclusive(32, 72) as u8;
    let mut wit = rng.range_inclusive(34, 74) as u8;
    let mut constitution = rng.range_inclusive(36, 74) as u8;
    let mut willpower = rng.range_inclusive(36, 74) as u8;
    let mut fortune = rng.range_inclusive(30, 75) as u8;
    let mut sanity = rng.range_inclusive(78, 96) as u8;

    for tid in traits {
        match tid.as_str() {
            "cruel" | "vengeful" => {
                presence = presence.saturating_add(10).min(100);
                sanity = sanity.saturating_sub(12);
            }
            "proud" | "honorable" => {
                presence = presence.saturating_add(8).min(100);
                willpower = willpower.saturating_add(8).min(100);
            }
            "cunning" | "deceitful" => {
                wit = wit.saturating_add(12).min(100);
                beauty = (beauty + 4).min(95);
            }
            "kind" | "honest" => {
                fortune = fortune.saturating_add(8).min(100);
                sanity = sanity.saturating_add(4).min(100);
            }
            "paranoid" => {
                wit = wit.saturating_add(8).min(100);
                sanity = sanity.saturating_sub(16);
            }
            _ => {}
        }
    }
    if let Some(p) = physique {
        match p {
            "iron_bone_body" => constitution = constitution.saturating_add(16).min(100),
            "jade_lotus_physique" | "celestial_jade_vessel" => beauty = (beauty + 20).clamp(-100, 96),
            "ghost_vein_physique" => {
                beauty = (beauty - 18).clamp(-100, 96);
                sanity = sanity.saturating_sub(10);
            }
            _ => {}
        }
    }
    match species {
        PlayableSpecies::YinGhost => sanity = sanity.saturating_sub(12),
        PlayableSpecies::SpiritBeast => beauty = (beauty + 6).clamp(-100, 95),
        PlayableSpecies::BronzeAutomaton => presence = presence.saturating_add(10).min(100),
        PlayableSpecies::HeartDemon => {
            presence = presence.saturating_add(12).min(100);
            sanity = sanity.saturating_sub(8);
        }
        _ => {}
    }

    PersonaStats {
        beauty,
        presence,
        wit,
        constitution,
        willpower,
        fortune,
        hygiene: rng.range_inclusive(70, 95) as u8,
        sanity,
        sculpt_botches: 0,
    }
}

/// Apply Character Creation overrides while keeping starting Beauty locked in mortal bounds
/// unless `unbound_sandbox` is active (enforcing Foundation+ Bone-Sculpting for major remodeling).
pub fn apply_character_override(
    mut base: PersonaStats,
    ovr: Option<&PersonaOverride>,
    unbound_sandbox: bool,
) -> PersonaStats {
    if let Some(o) = ovr {
        if let Some(b) = o.beauty {
            base.beauty = if unbound_sandbox { b.clamp(-100, 100) } else { b.clamp(-40, 55) };
        }
        if let Some(v) = o.presence {
            base.presence = v.clamp(10, 100);
        }
        if let Some(v) = o.wit {
            base.wit = v.clamp(10, 100);
        }
        if let Some(v) = o.constitution {
            base.constitution = v.clamp(10, 100);
        }
        if let Some(v) = o.willpower {
            base.willpower = v.clamp(10, 100);
        }
        if let Some(v) = o.fortune {
            base.fortune = v.clamp(10, 100);
        }
        if let Some(v) = o.sanity {
            base.sanity = v.clamp(10, 100);
        }
    }
    base
}

/// True if an entity wears an obscuring face veil, porcelain mask, bamboo hat, or ghost visor.
pub fn is_face_veiled(world: &World, who: Entity) -> bool {
    let Some(body) = world.get::<Body>(who) else {
        return false;
    };
    body.equipped().any(|item_e| {
        let kind = world.get::<ItemKind>(item_e).map(|k| k.0.as_str()).unwrap_or("");
        matches!(
            kind,
            "silk_face_veil" | "porcelain_fox_mask" | "bamboo_hat"
        )
    })
}

/// True if an entity stands at True Immortal tier (`order >= 11`) or has ascended.
pub fn is_immortal_tier(world: &World, who: Entity) -> bool {
    let reg = world.resource::<ContentRegistry>();
    let imm_order = reg.realms.get("true_immortal").map_or(11, |r| r.order);
    let by_cult = world
        .get::<Cultivation>(who)
        .and_then(|c| reg.realms.get(&c.realm))
        .is_some_and(|r| r.order >= imm_order);
    if by_cult {
        return true;
    }
    if world.get::<DirectPlayerControl>(who).is_some()
        && let Some(imm) = world.get_resource::<crate::immortal::ImmortalState>()
    {
        return imm.ascended;
    }
    false
}

/// True if an entity has reached Foundation Establishment (`order >= 3`) or higher.
pub fn is_foundation_or_higher(world: &World, who: Entity) -> bool {
    let reg = world.resource::<ContentRegistry>();
    let req = reg.realms.get("foundation_establishment").map_or(3, |r| r.order);
    world
        .get::<Cultivation>(who)
        .and_then(|c| reg.realms.get(&c.realm))
        .is_some_and(|r| r.order >= req)
}

/// Evaluate how `subject`'s appearance registers to `viewer`.
pub fn social_visage_profile(world: &World, viewer: Entity, subject: Entity) -> VisageProfile {
    let stats = world.get::<PersonaStats>(subject).copied().unwrap_or_default();
    let veiled = is_face_veiled(world, subject);
    let immortal_neutralized = is_immortal_tier(world, viewer) || is_immortal_tier(world, subject);
    let bath_beauty = crate::swimming::bathhouse_beauty_bonus(world, subject);
    let effective_beauty = if immortal_neutralized || veiled {
        0
    } else {
        (stats.beauty + bath_beauty).clamp(-100, 100)
    };
    let sundering_dread = if immortal_neutralized && !veiled && (stats.sculpt_botches > 0 || stats.beauty <= -60) {
        35 + (stats.sculpt_botches as i32 * 5).min(25)
    } else if !veiled && stats.beauty <= -60 {
        (stats.presence as i32 / 4).max(12)
    } else {
        0
    };
    VisageProfile {
        raw_beauty: stats.beauty,
        effective_beauty,
        veiled,
        immortal_neutralized,
        sundering_dread,
    }
}

/// Chaotic Mad Daoist evasion bonus when `sanity <= 35` (+12..+18 effective dodge levels/pct).
pub fn mad_daoist_evasion_bonus(world: &World, who: Entity) -> i32 {
    let Some(stats) = world.get::<PersonaStats>(who) else {
        return 0;
    };
    if stats.sanity > 35 {
        return 0;
    }
    (12 + (35 - stats.sanity as i32) / 5).clamp(12, 18)
}

/// Readable summary of Sanity band.
pub fn sanity_label(sanity: u8) -> &'static str {
    match sanity {
        0..=35 => "Mad Daoist (Psychosis)",
        36..=55 => "Fractured",
        56..=75 => "Frayed",
        _ => "Lucid",
    }
}

/// Readable summary of Hygiene band.
pub fn hygiene_label(hygiene: u8) -> &'static str {
    match hygiene {
        0..=25 => "Corpse-Stench",
        26..=50 => "Travel-Grimed",
        51..=80 => "Clean",
        _ => "Jade-Fragrant",
    }
}

/// Readable summary of Beauty / Visage status.
pub fn beauty_label(stats: &PersonaStats, veiled: bool, immortal: bool) -> String {
    if immortal {
        if !veiled && (stats.sculpt_botches > 0 || stats.beauty <= -60) {
            return format!(
                "{} (Immortal Neutralized -> +{} Sundering Dread)",
                stats.beauty,
                35 + (stats.sculpt_botches as i32 * 5).min(25)
            );
        }
        return format!("{} (Immortal-Refined Neutral)", stats.beauty);
    }
    if veiled {
        return format!("{} (Veiled)", stats.beauty);
    }
    let desc = match stats.beauty {
        i16::MIN..=-60 => "Monstrous (Unmasked Revulsion)",
        -59..=-25 => "Gaunt / Homely",
        -24..=29 => "Unremarkable",
        30..=74 => "Graceful",
        _ => "Peerless (Obsession Hazard)",
    };
    format!("{} ({desc})", stats.beauty)
}

/// Adjust an entity's Hygiene safely (`0..=100`).
pub fn adjust_hygiene(world: &mut World, who: Entity, delta: i32) {
    if let Some(mut s) = world.get_mut::<PersonaStats>(who) {
        s.hygiene = (s.hygiene as i32 + delta).clamp(0, 100) as u8;
    }
}

/// Adjust an entity's Sanity (`0..=100`) and warn if slipping into Mad Daoist psychosis.
pub fn adjust_sanity(world: &mut World, who: Entity, delta: i32, reason: &str) {
    let is_player = world.get::<DirectPlayerControl>(who).is_some();
    let crossed = if let Some(mut s) = world.get_mut::<PersonaStats>(who) {
        let prev = s.sanity;
        s.sanity = (s.sanity as i32 + delta).clamp(0, 100) as u8;
        prev > 35 && s.sanity <= 35
    } else {
        false
    };
    if is_player && crossed {
        push_log(
            world,
            format!(
                "From {reason}, a hairline crack splinters across your Mind-Mirror! [Mad Daoist Psychosis: erratic evasion + whispers]"
            ),
        );
    }
}

/// Social encounter side-effects of unmasked ugliness (`<=-60`), high beauty (`>=75`),
/// Immortal Sundering Dread, or low hygiene (`<=25`).
pub fn react_social_visage(world: &mut World, actor: Entity, target: Entity) {
    let visage = social_visage_profile(world, target, actor);
    let actor_stats = world.get::<PersonaStats>(actor).copied().unwrap_or_default();
    let tname = world
        .get::<DisplayName>(target)
        .map_or_else(|| "They".to_string(), |n| n.0.clone());

    if actor_stats.hygiene <= 25 {
        crate::social::remember(world, target, actor, "reeks of dried gore and grime", -8, false);
        push_log_seen(world, &[actor, target], format!("{tname} pinches their nose at your corpse-stench."));
    }

    if visage.immortal_neutralized {
        if visage.sundering_dread >= 35 {
            push_log_seen(
                world,
                &[actor, target],
                format!(
                    "{tname}'s Dao-heart trembles before your battle-ruined scars (+{} Sundering Dread).",
                    visage.sundering_dread
                ),
            );
        }
        return;
    }

    if visage.effective_beauty <= -60 {
        let violent_vomit = world.resource_mut::<SimRng>().chance(42);
        crate::social::remember(world, target, actor, "unmasked monstrous visage", -15, false);
        if violent_vomit {
            push_log_seen(
                world,
                &[actor, target],
                format!("{tname} gags, doubles over, and vomits at your unmasked visage! (Wear a silk veil or porcelain mask.)"),
            );
            let op = crate::interact::opinion(world, target, actor);
            if op <= -20 && world.get::<DirectPlayerControl>(target).is_none() {
                if let Ok(mut e) = world.get_entity_mut(target) {
                    e.remove::<crate::components::NeutralAi>();
                    e.insert(crate::components::HostileAi);
                }
                push_log_seen(
                    world,
                    &[actor, target],
                    format!("\"Out of my sight, wretch!\" {tname} lunges in blind revulsion!"),
                );
            }
        } else {
            push_log_seen(
                world,
                &[actor, target],
                format!("{tname} recoils half a pace from your stark disfigurement."),
            );
        }
    } else if visage.effective_beauty >= 75 {
        crate::social::remember(world, target, actor, "struck by peerless bearing", 4, true);
        let stalker_risk = world.resource_mut::<SimRng>().chance(18);
        if stalker_risk {
            push_log_seen(
                world,
                &[actor, target],
                format!("{tname}'s breath hitches — their gaze lingers a touch too long on your face."),
            );
        }
    }
}

/// Merchant price adjustment delta (in percentage points) from Beauty / Dread / Hygiene.
pub fn price_markup_delta(world: &World, buyer: Entity, merchant: Entity) -> i64 {
    let visage = social_visage_profile(world, merchant, buyer);
    let hygiene = world.get::<PersonaStats>(buyer).map_or(80, |s| s.hygiene);
    let mut delta: i64 = 0;
    if hygiene <= 25 {
        delta += 15;
    }
    if visage.immortal_neutralized {
        if visage.sundering_dread >= 35 {
            delta -= 10;
        }
        return delta;
    }
    if visage.effective_beauty <= -85 {
        delta += 55;
    } else if visage.effective_beauty <= -60 {
        delta += 35;
    } else if visage.effective_beauty >= 75 {
        delta -= 12;
    }
    delta
}

const MAD_WHISPERS: [&str; 6] = [
    "The cracked flagstone beneath your heel whispers that your sword has nine ribs.",
    "For one heartbeat, every bystander's reflection turns upside-down in your pupils.",
    "You count eleven fingers on your left hand; when you blink cleanly, only five remain.",
    "A faint bronze bell tolls inside your sternum, though the street stands silent.",
    "The shadow at your back bows politely to a stone lantern and refuses to stand up.",
    "A passing breeze tastes sharply of copper ink and forgotten vows.",
];

/// Periodic world tick: cleanse gently on Spirit Springs, whisper unreliable perceptions at Sanity <= 35.
pub fn tick_persona_stats(world: &mut World) {
    let ticks = world.resource::<GameTime>().ticks;
    let player = {
        let mut q = world.query_filtered::<Entity, With<DirectPlayerControl>>();
        q.iter(world).next()
    };
    let Some(p) = player else { return };
    if world.get::<Dead>(p).is_some() {
        return;
    }
    if let Some(pos) = world.get::<GridPos>(p).copied()
        && let Some(cell) = world.resource::<SurfaceMap>().get(pos)
        && cell.kind == SurfaceKind::SpiritSpring
        && ticks.is_multiple_of(4)
    {
        adjust_hygiene(world, p, 5);
    }
    if ticks.is_multiple_of(48)
        && let Some(stats) = world.get::<PersonaStats>(p)
        && stats.sanity <= 35
    {
        let idx = (ticks / 48) as usize % MAD_WHISPERS.len();
        push_log(world, format!("[Psychosis] {}", MAD_WHISPERS[idx]));
    }
}

impl Simulation {
    /// Cleanse gore and corpse-stench at a Spirit Spring or open water tile.
    pub fn wash_in_spirit_spring(&mut self) -> Result<String, String> {
        self.wash_spirit_spring_inner(true)
    }

    pub(crate) fn wash_spirit_spring_inner(&mut self, record_replay: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let pos = *self.world.get::<GridPos>(player).ok_or("No map position.")?;
        let near_water = {
            let map = self.world.resource::<SurfaceMap>();
            (-1..=1).any(|dy| {
                (-1..=1).any(|dx| {
                    map.get(GridPos::new(pos.x + dx, pos.y + dy)).is_some_and(|c| {
                        matches!(c.kind, SurfaceKind::SpiritSpring | SurfaceKind::Water)
                    })
                })
            })
        };
        if !near_water {
            return Err("Stand near a Spirit Spring or water tile to wash cleanly.".to_string());
        }
        let spring_pure = self
            .world
            .resource::<SurfaceMap>()
            .get(pos)
            .is_some_and(|c| c.kind == SurfaceKind::SpiritSpring);
        if let Some(mut s) = self.world.get_mut::<PersonaStats>(player) {
            s.hygiene = 100;
            if spring_pure {
                s.sanity = s.sanity.saturating_add(5).min(100);
            }
        }
        if let Some(mut e) = self.world.get_mut::<Energy>(player) {
            e.current = e.current.saturating_sub(ACTION_COST);
        }
        let msg = if spring_pure {
            "Pure mist lifts off the Spirit Spring, scouring grime and steadying your chaotic thoughts."
        } else {
            "Cold stream water washes away dried gore and miasma soot."
        }
        .to_string();
        if record_replay {
            self.push_replay(crate::save::ReplayCommand::WashSpiritSpring);
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Foundation+ risky Bone-Sculpting ritual (`Sculpt Bone Visage`).
    /// Consumes a `jade_bone_sculpting_salve` if carried (+30% success odds).
    /// On failure, botches the 96x96 portrait, slashes Beauty, and spikes Psychosis.
    pub fn sculpt_bone_visage(&mut self) -> Result<String, String> {
        self.sculpt_visage_inner(true)
    }

    pub(crate) fn sculpt_visage_inner(&mut self, record_replay: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        if !is_foundation_or_higher(&self.world, player) {
            return Err(
                "Bone-Sculpting requires Foundation Establishment cultivation or higher to survive reshaping the skull."
                    .to_string(),
            );
        }
        let qi_ok = self.world.get::<Qi>(player).is_some_and(|q| q.current >= 4);
        if !qi_ok {
            return Err("Requires at least 4 Spiritual Qi to fuse reshaped cheekbones.".to_string());
        }
        // Check optional jade_bone_sculpting_salve in inventory.
        let salve_e = self.world.get::<Inventory>(player).and_then(|inv| {
            inv.items.iter().copied().find(|&it| {
                self.world
                    .get::<ItemKind>(it)
                    .is_some_and(|k| k.0 == "jade_bone_sculpting_salve")
            })
        });
        if let Some(salve) = salve_e {
            if let Some(mut inv) = self.world.get_mut::<Inventory>(player) {
                inv.items.retain(|&it| it != salve);
            }
            if let Ok(em) = self.world.get_entity_mut(salve) {
                em.despawn();
            }
        }
        if let Some(mut qi) = self.world.get_mut::<Qi>(player) {
            qi.current -= 4;
        }
        let stats = self.world.get::<PersonaStats>(player).copied().unwrap_or_default();
        let bonus = if salve_e.is_some() { 30 } else { 0 }
            + (stats.willpower as i32 / 8)
            + (stats.fortune as i32 / 10);
        let chance = (46 + bonus - stats.sculpt_botches as i32 * 8).clamp(15, 92) as u32;
        let success = self.world.resource_mut::<SimRng>().chance(chance);
        let mark_part_id = if success { None } else { Some("mark_scar".to_string()) };

        if success {
            if let Some(mut s) = self.world.get_mut::<PersonaStats>(player) {
                s.beauty = (s.beauty + 28).min(96);
                s.presence = s.presence.saturating_add(4).min(100);
            }
            // Refine portrait face contour if another clean face part exists.
            if let Some(mut p) = self.world.get_mut::<Portrait>(player) {
                p.parts.retain(|id| id != "mark_scar");
                if p.parts.len() <= PortraitSlot::GENERATED.len()
                    && let Some(idx) = PortraitSlot::GENERATED.iter().position(|&sl| sl == PortraitSlot::Mark)
                    && idx < p.parts.len()
                {
                    p.parts[idx] = "mark_none".to_string();
                }
            }
        } else {
            if let Some(mut s) = self.world.get_mut::<PersonaStats>(player) {
                s.beauty = (s.beauty - 34).max(-100);
                s.sculpt_botches = s.sculpt_botches.saturating_add(1);
                s.presence = s.presence.saturating_add(8).min(100);
            }
            if let Some(scar) = mark_part_id
                && let Some(mut p) = self.world.get_mut::<Portrait>(player)
            {
                if let Some(idx) = PortraitSlot::GENERATED.iter().position(|&sl| sl == PortraitSlot::Mark)
                    && idx < p.parts.len()
                {
                    p.parts[idx] = scar;
                } else {
                    p.parts.push(scar);
                }
            }
            adjust_sanity(self.world_mut(), player, -22, "botched bone-sculpting");
        }

        if let Some(mut e) = self.world.get_mut::<Energy>(player) {
            e.current = e.current.saturating_sub(ACTION_COST);
        }
        let salve_note = if salve_e.is_some() { " (Jade Bone Salve expended)" } else { " (without Jade Salve!)" };
        let msg = if success {
            format!("Pale bone reforms beneath calm qi needles; your jawline sets cleanly!{salve_note}")
        } else {
            format!("CRACK — your qi trembles mid-carve! Jagged bone splinters heal twisted and agony floods your mind!{salve_note}")
        };
        if record_replay {
            self.push_replay(crate::save::ReplayCommand::SculptVisage);
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Weaponized horror skill (`Unmask & Horrify`): unleash unmasked ugliness or Immortal
    /// Sundering Dread scars to shock nearby foes.
    pub fn unmask_horrify(&mut self) -> Result<String, String> {
        self.unmask_horrify_inner(true)
    }

    pub(crate) fn unmask_horrify_inner(&mut self, record_replay: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let stats = self.world.get::<PersonaStats>(player).copied().unwrap_or_default();
        let imm = is_immortal_tier(&self.world, player);
        let horrifying = stats.beauty <= -60 || (imm && (stats.sculpt_botches > 0 || stats.beauty <= -60));
        if !horrifying {
            return Err("Your face is not scarred or grotesque enough to stagger enemies on sight (need Beauty <= -60 or Bone-Sculpt botches).".to_string());
        }
        let pos = *self.world.get::<GridPos>(player).ok_or("No map position.")?;
        let pf = self.world.get::<Faction>(player).cloned();
        let mut q = self.world.query::<(Entity, &GridPos, Option<&Faction>, Has<Dead>, Has<Persona>)>();
        let mut targets: Vec<Entity> = q
            .iter(&self.world)
            .filter(|(e, tp, fac, dead, has_p)| {
                *e != player && !dead && *has_p && tp.chebyshev(pos) <= 4 && fac.map(|f| f.0.as_str()) != pf.as_ref().map(|f| f.0.as_str())
            })
            .map(|(e, ..)| e)
            .collect();
        targets.sort_by_key(|e| e.to_bits());
        if targets.is_empty() {
            return Err("No nearby witnesses to horrify.".to_string());
        }
        let dread_dmg = if imm { 12 + stats.sculpt_botches as i32 * 4 } else { 7 };
        for te in &targets {
            if let Some(mut en) = self.world.get_mut::<Energy>(*te) {
                en.current = 0;
            }
            if let Some(mut hp) = self.world.get_mut::<Health>(*te) {
                hp.current = (hp.current - dread_dmg).max(1);
            }
            crate::social::remember(self.world_mut(), *te, player, "traumatized by unmasked horror", -18, false);
        }
        if let Some(mut e) = self.world.get_mut::<Energy>(player) {
            e.current = e.current.saturating_sub(ACTION_COST);
        }
        let msg = if imm {
            format!("You unleash your scarred Sundering Dread across {} nearby foe(s) (-{dread_dmg} spirit shock, stunned)!", targets.len())
        } else {
            format!("You throw back your collar and bare your grotesque visage — {} foe(s) gag and recoil in horror!", targets.len())
        };
        if record_replay {
            self.push_replay(crate::save::ReplayCommand::UnmaskHorrify);
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}

/// Persona stat enum used by dynamic deed-based growth (`v0.5.20` Phase 2C).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonaAttr {
    Fortune,
    Willpower,
    Wit,
    Constitution,
    Presence,
    Beauty,
    Sanity,
}

impl PersonaAttr {
    pub fn label(self) -> &'static str {
        match self {
            Self::Fortune => "Fortune",
            Self::Willpower => "Willpower",
            Self::Wit => "Wit",
            Self::Constitution => "Constitution",
            Self::Presence => "Presence",
            Self::Beauty => "Beauty",
            Self::Sanity => "Sanity",
        }
    }

    pub fn milestone_title(self) -> Option<&'static str> {
        match self {
            Self::Fortune => Some("Heaven-Favored"),
            Self::Willpower => Some("Unshakeable Dao-Heart"),
            Self::Wit => Some("Peerless Scholar"),
            Self::Constitution => Some("Titan Vessel"),
            Self::Presence => Some("Dread Sovereign"),
            _ => None,
        }
    }

    pub fn milestone_perk_desc(self) -> &'static str {
        match self {
            Self::Fortune => "+8% breakthrough chance",
            Self::Willpower => "-35% heart-demon gain & immune to Weiya stagger",
            Self::Wit => "+20% cultivation progress speed",
            Self::Constitution => "+15% Max HP & -30% pill toxicity",
            Self::Presence => "+1 Weiya intimidation radius",
            _ => "",
        }
    }
}

/// Grow (or scar) a persona attribute organically from deeds, with diminishing returns above
/// `65 / 80 / 92`, milestone title announcements at `85+`, and a **subtle rising floating map popup**.
pub fn grow_persona_stat(world: &mut World, who: Entity, attr: PersonaAttr, raw_delta: i32, reason: &str) -> i32 {
    if raw_delta == 0 {
        return 0;
    }
    let Some(mut stats) = world.get::<PersonaStats>(who).copied() else {
        return 0;
    };
    let current_val: i32 = match attr {
        PersonaAttr::Fortune => stats.fortune as i32,
        PersonaAttr::Willpower => stats.willpower as i32,
        PersonaAttr::Wit => stats.wit as i32,
        PersonaAttr::Constitution => stats.constitution as i32,
        PersonaAttr::Presence => stats.presence as i32,
        PersonaAttr::Beauty => stats.beauty as i32,
        PersonaAttr::Sanity => stats.sanity as i32,
    };
    // Diminishing returns for positive growth on high stats so 85+ feels hard-earned.
    let actual = if raw_delta > 0 && !matches!(attr, PersonaAttr::Sanity) {
        let chance = match current_val {
            i32::MIN..=64 => 100,
            65..=79 => 65,
            80..=91 => 35,
            _ => 18,
        };
        let mut gained = 0i32;
        for _ in 0..raw_delta {
            if chance >= 100 || world.resource_mut::<SimRng>().chance(chance) {
                gained += 1;
            }
        }
        gained
    } else {
        raw_delta
    };
    if actual == 0 {
        return 0;
    }
    let new_val = match attr {
        PersonaAttr::Beauty => (current_val + actual).clamp(-100, 100),
        _ => (current_val + actual).clamp(0, 100),
    };
    let delta = new_val - current_val;
    if delta == 0 {
        return 0;
    }
    match attr {
        PersonaAttr::Fortune => stats.fortune = new_val as u8,
        PersonaAttr::Willpower => stats.willpower = new_val as u8,
        PersonaAttr::Wit => stats.wit = new_val as u8,
        PersonaAttr::Constitution => stats.constitution = new_val as u8,
        PersonaAttr::Presence => stats.presence = new_val as u8,
        PersonaAttr::Beauty => stats.beauty = new_val as i16,
        PersonaAttr::Sanity => stats.sanity = new_val as u8,
    }
    if let Some(mut s) = world.get_mut::<PersonaStats>(who) {
        *s = stats;
    }
    if attr == PersonaAttr::Constitution {
        crate::cultivation::recompute_stats(world, who);
    }

    let is_player = world.get::<DirectPlayerControl>(who).is_some();
    if is_player || crate::systems::witnessed(world, &[who]) {
        if let Some(pos) = world.get::<GridPos>(who).copied()
            && let Some(mut q) = world.get_resource_mut::<crate::scene_popups::ScenePopupQueue>()
        {
            q.push_floating(pos, format!("{delta:+} {}", attr.label()), "persona");
        }
        if is_player && !reason.is_empty() {
            push_log(world, format!("{} {delta:+} (from {reason}).", attr.label()));
        }
    }
    if is_player && current_val < 85 && new_val >= 85
        && let Some(title) = attr.milestone_title()
    {
        push_log(
            world,
            format!(
                "★ Persona Milestone Unlocked: [{title}] ({} {new_val} — {})!",
                attr.label(),
                attr.milestone_perk_desc()
            ),
        );
    }
    delta
}
