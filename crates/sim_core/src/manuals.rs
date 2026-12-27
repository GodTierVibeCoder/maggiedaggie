//! Phase 3 (v0.5.30): Fragmented Manuals (*Canjuan*) & Orthodox vs. Reverse Cultivation (*Zhenglian* / *Nilian*).

use crate::components::*;
use crate::cultivation::{add_heart_demon, add_progress, recompute_stats};
use crate::grid::GridPos;
use crate::persona_stats::PersonaStats;
use crate::rng::SimRng;
use crate::save::ReplayCommand;
use crate::scene_popups::{ScenePopupData, ScenePopupQueue, VfxEvent};
use crate::sim::Simulation;
use crate::skills::{SkillId, practice, skill_level};
use crate::surfaces::{SurfaceKind, place_surface};
use crate::systems::push_log;
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CultivationMode {
    #[default]
    Orthodox,
    Reversed,
}

impl CultivationMode {
    pub fn key(self) -> &'static str {
        match self {
            Self::Orthodox => "orthodox",
            Self::Reversed => "reversed",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Orthodox => "Orthodox (Zhenglian)",
            Self::Reversed => "Reversed (Nilian)",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Self::Orthodox => "Steady Dao circulation: +10% meditation progress, calm meridians.",
            Self::Reversed => "Inverted Yin surge: +25% combat burst, +3 Qi siphon on hit, periodic heart-demon strain.",
        }
    }
}

pub struct ManualSetSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub fragments: [&'static str; 3],
    pub reward_summary: &'static str,
}

pub const MANUAL_SETS: [ManualSetSpec; 4] = [
    ManualSetSpec {
        id: "nine_yin_sutra",
        name: "Nine-Yin True Sutra",
        fragments: [
            "fragment_nine_yin_upper",
            "fragment_nine_yin_middle",
            "fragment_nine_yin_lower",
        ],
        reward_summary: "+18 Soul XP, +15 Qi Control & Heart Calm XP, +20 Dao Mastery",
    },
    ManualSetSpec {
        id: "solitary_nine_swords",
        name: "Solitary Nine Swords",
        fragments: [
            "fragment_solitary_sword_upper",
            "fragment_solitary_sword_middle",
            "fragment_solitary_sword_lower",
        ],
        reward_summary: "+65 Sword Intent XP, +18 Swordplay XP",
    },
    ManualSetSpec {
        id: "beiming_void_art",
        name: "Northern-Sea Void Art",
        fragments: [
            "fragment_beiming_void_upper",
            "fragment_beiming_void_middle",
            "fragment_beiming_void_lower",
        ],
        reward_summary: "+22 Qi Control, +15 Meridian Tempering, +200 Cultivation XP",
    },
    ManualSetSpec {
        id: "taiji_cloud_classic",
        name: "Taiji Cloud-Hand Classic",
        fragments: [
            "fragment_taiji_cloud_upper",
            "fragment_taiji_cloud_middle",
            "fragment_taiji_cloud_lower",
        ],
        reward_summary: "+50 Fist Intent XP, +18 Heart Calm & Evasion XP",
    },
];

pub fn find_manual_set(id: &str) -> Option<&'static ManualSetSpec> {
    MANUAL_SETS.iter().find(|s| s.id == id)
}

#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ManualFragmentState {
    pub mode: CultivationMode,
    pub collected_fragments: BTreeMap<String, [bool; 3]>,
    pub completed_sets: Vec<String>,
    pub deduction_attempts: u32,
    pub deduction_successes: u32,
    pub deduction_deviations: u32,
    pub reverse_turns_counter: u32,
}

/// Live fragment presence combining previously deduced/absorbed flags and carried inventory items.
pub fn effective_fragments_for(world: &World, actor: Entity, spec: &ManualSetSpec) -> [bool; 3] {
    let mut parts = world
        .get_resource::<ManualFragmentState>()
        .and_then(|st| st.collected_fragments.get(spec.id).copied())
        .unwrap_or([false, false, false]);
    if let Some(inv) = world.get::<Inventory>(actor) {
        for &ie in &inv.items {
            if let Some(kind) = world.get::<ItemKind>(ie) {
                for (idx, fid) in spec.fragments.iter().enumerate() {
                    if kind.0 == *fid {
                        parts[idx] = true;
                    }
                }
            }
        }
    }
    parts
}

/// Deterministic success chance for risky comprehension deduction of a missing fragment.
pub fn deduction_chance_for(world: &World, actor: Entity, count: usize) -> u32 {
    let wit = world
        .get::<PersonaStats>(actor)
        .map_or(50, |ps| ps.wit as i32);
    let calm = skill_level(world, actor, SkillId::HeartCalm) as i32;
    let longjing = crate::teahouse::active_drink_xp_bonus_pct(world, actor) / 2;
    let lore_bonus = world
        .get_resource::<crate::lore_codex::LoreCodexState>()
        .map_or(0, |lc| (lc.discovered_myth_ids.len() as i32 * 4 + lc.discovered_inscriptions.len() as i32).min(16));
    let attempts = world
        .get_resource::<ManualFragmentState>()
        .map_or(0, |s| s.deduction_attempts.min(4) as i32);
    (32 + wit / 2 + calm * 2 + longjing + lore_bonus + count as i32 * 14 + attempts * 5).clamp(20, 92) as u32
}

/// Permanent Dao Forge `(budget_cap_bonus, spec_discount)` earned from completed Torn Manual sets.
pub fn manual_dao_forge_bonuses(world: &World, spec: &crate::dao_creation::CustomArtSpec) -> (u32, u32) {
    use crate::dao_creation::{ArtDelivery, ArtPayload, ArtVow, ScriptureLaw};
    let Some(st) = world.get_resource::<ManualFragmentState>() else {
        return (0, 0);
    };
    let cap_bonus = (st.completed_sets.len() as u32 * 4).min(16);
    let mut disc = 0u32;
    let delivery = spec.delivery.unwrap_or_else(|| ArtDelivery::from_kind(spec.kind));
    if st.completed_sets.iter().any(|id| id == "nine_yin_sutra")
        && (spec.payloads.contains(&ArtPayload::QiSiphon)
            || spec.payloads.contains(&ArtPayload::LifeSiphon)
            || spec.dao_law == ScriptureLaw::ShadowVeil)
    {
        disc += 5;
    }
    if st.completed_sets.iter().any(|id| id == "solitary_nine_swords")
        && (matches!(delivery, ArtDelivery::CleaveArc | ArtDelivery::PiercingLine)
            || spec.dao_law == ScriptureLaw::SwordHeart
            || spec.vows.contains(&ArtVow::WeaponLockedJian))
    {
        disc += 5;
    }
    if st.completed_sets.iter().any(|id| id == "beiming_void_art")
        && (spec.payloads.contains(&ArtPayload::QiSiphon)
            || spec.payloads.contains(&ArtPayload::PullGrapple)
            || delivery == ArtDelivery::NovaRing)
    {
        disc += 5;
    }
    if st.completed_sets.iter().any(|id| id == "taiji_cloud_classic")
        && (spec.payloads.contains(&ArtPayload::HeavyKnockback)
            || spec.vows.contains(&ArtVow::BarehandOnly)
            || spec.dao_law == ScriptureLaw::BodyQiFusion)
    {
        disc += 5;
    }
    (cap_bonus, disc.min(10))
}

pub fn is_reversed_mode(world: &World, actor: Entity) -> bool {
    world.get::<DirectPlayerControl>(actor).is_some()
        && world
            .get_resource::<ManualFragmentState>()
            .is_some_and(|s| s.mode == CultivationMode::Reversed)
}

pub fn mode_meditation_mult_pct(world: &World, actor: Entity) -> u32 {
    if world.get::<DirectPlayerControl>(actor).is_none() {
        return 100;
    }
    match world.get_resource::<ManualFragmentState>().map(|s| s.mode) {
        Some(CultivationMode::Reversed) => 95,
        _ => 110,
    }
}

pub fn mode_combat_burst_pct(world: &World, actor: Entity) -> i32 {
    if is_reversed_mode(world, actor) {
        25
    } else {
        0
    }
}

/// Siphon +3 Qi on hit in Reversed (*Nilian*) mode, inflicting Yin strain every 6th strike.
pub fn on_reversed_hit(world: &mut World, attacker: Entity) {
    if !is_reversed_mode(world, attacker) {
        return;
    }
    if let Some(mut qi) = world.get_mut::<Qi>(attacker) {
        qi.current = (qi.current + 3).min(qi.max);
    }
    let strain = {
        let mut st = world.resource_mut::<ManualFragmentState>();
        st.reverse_turns_counter = st.reverse_turns_counter.saturating_add(1);
        st.reverse_turns_counter.is_multiple_of(6)
    };
    if strain {
        add_heart_demon(world, attacker, 1, 0);
        if let Some(pos) = world.get::<GridPos>(attacker).copied() {
            world
                .resource_mut::<ScenePopupQueue>()
                .push_floating(pos, "Yin Strain +1 Demon", "warn");
        }
    }
}

impl Simulation {
    pub fn manual_fragments(&self) -> &ManualFragmentState {
        self.world().resource::<ManualFragmentState>()
    }

    pub fn toggle_cultivation_mode(&mut self, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or(GridPos::new(0, 0));
        let has_method = self
            .world()
            .get::<Cultivation>(player)
            .is_some_and(|c| c.method.is_some());
        let has_set = !self.manual_fragments().completed_sets.is_empty();
        if !has_method && !has_set {
            return Err("Learn a cultivation method or complete a fragmented manual before reversing meridian flow.".to_string());
        }
        let new_mode = {
            let mut st = self.world_mut().resource_mut::<ManualFragmentState>();
            st.mode = match st.mode {
                CultivationMode::Orthodox => CultivationMode::Reversed,
                CultivationMode::Reversed => CultivationMode::Orthodox,
            };
            st.mode
        };
        recompute_stats(self.world_mut(), player);
        let motif = if new_mode == CultivationMode::Reversed {
            "reverse_qi_surge"
        } else {
            "biguan_chime"
        };
        let slot = if new_mode == CultivationMode::Reversed { 30 } else { 29 };
        {
            let mut pq = self.world_mut().resource_mut::<ScenePopupQueue>();
            pq.push_vfx(VfxEvent::CellBurst {
                cx: ppos.x,
                cy: ppos.y,
                cells: vec![(ppos.x, ppos.y)],
                motif: motif.to_string(),
                color_slot: slot,
                shockwave: new_mode == CultivationMode::Reversed,
            });
            pq.push_floating(ppos, new_mode.label().to_string(), "buff");
        }
        if record {
            self.push_replay(ReplayCommand::ToggleCultivationMode);
        }
        let msg = format!("Circulation shifted to {}: {}", new_mode.label(), new_mode.summary());
        push_log(self.world_mut(), msg.clone());
        crate::tutorial::tick_tutorial(self.world_mut());
        Ok(msg)
    }

    pub fn assemble_manual_set(&mut self, set_id: &str, record: bool) -> Result<String, String> {
        let spec = find_manual_set(set_id).ok_or("Unknown manual set.")?;
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or(GridPos::new(0, 0));
        if self.manual_fragments().completed_sets.iter().any(|id| id == set_id) {
            return Err(format!("You have already mastered {}.", spec.name));
        }
        let parts = effective_fragments_for(self.world(), player, spec);
        if parts != [true, true, true] {
            return Err(format!("All 3 fragments (Upper, Middle, Lower) of {} are required to assemble cleanly.", spec.name));
        }

        // Consume matching carried fragment items cleanly.
        let consume: Vec<Entity> = self
            .world()
            .get::<Inventory>(player)
            .map(|inv| {
                inv.items
                    .iter()
                    .copied()
                    .filter(|&ie| {
                        self.world()
                            .get::<ItemKind>(ie)
                            .is_some_and(|k| spec.fragments.contains(&k.0.as_str()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
            inv.items.retain(|e| !consume.contains(e));
        }
        for e in consume {
            if self.world().get_entity(e).is_ok() {
                let _ = self.world_mut().despawn(e);
            }
        }
        {
            let mut st = self.world_mut().resource_mut::<ManualFragmentState>();
            st.collected_fragments.insert(set_id.to_string(), [true, true, true]);
            st.completed_sets.push(set_id.to_string());
        }

        // Grant signature mastery rewards.
        match set_id {
            "nine_yin_sutra" => {
                crate::cultivation::gain_soul_exp(self.world_mut(), player, 18);
                practice(self.world_mut(), player, SkillId::QiControl, 15);
                practice(self.world_mut(), player, SkillId::HeartCalm, 15);
                let dao_id = self
                    .world()
                    .resource::<crate::content::ContentRegistry>()
                    .daos
                    .keys()
                    .next()
                    .cloned();
                if let Some(d) = dao_id {
                    if self.world().get::<DaoMastery>(player).is_none() {
                        self.world_mut().entity_mut(player).insert(DaoMastery::default());
                    }
                    if let Some(mut dm) = self.world_mut().get_mut::<DaoMastery>(player) {
                        *dm.daos.entry(d).or_insert(0) += 20;
                    }
                }
            }
            "solitary_nine_swords" => {
                crate::martial_arts::gain_weapon_intent(
                    self.world_mut(),
                    player,
                    crate::martial_arts::WeaponIntentKind::Sword,
                    65,
                    "restored Solitary Nine Swords",
                );
                practice(self.world_mut(), player, SkillId::Swordplay, 18);
            }
            "beiming_void_art" => {
                practice(self.world_mut(), player, SkillId::QiControl, 22);
                practice(self.world_mut(), player, SkillId::MeridianTempering, 15);
                add_progress(self.world_mut(), player, 200);
            }
            "taiji_cloud_classic" => {
                crate::martial_arts::gain_weapon_intent(
                    self.world_mut(),
                    player,
                    crate::martial_arts::WeaponIntentKind::Fist,
                    50,
                    "restored Taiji Cloud-Hand Classic",
                );
                practice(self.world_mut(), player, SkillId::HeartCalm, 18);
                practice(self.world_mut(), player, SkillId::SevenStarEvasion, 18);
            }
            _ => {}
        }

        {
            let mut pq = self.world_mut().resource_mut::<ScenePopupQueue>();
            pq.push_vfx(VfxEvent::CellBurst {
                cx: ppos.x,
                cy: ppos.y,
                cells: vec![(ppos.x, ppos.y)],
                motif: "core_condense".to_string(),
                color_slot: 29,
                shockwave: true,
            });
            pq.push_scene(ScenePopupData {
                kind: "manual_assembled".to_string(),
                icon: "scroll".to_string(),
                title: format!("Scripture Restored: {}", spec.name),
                subtitle: "Complete 3-Part Canjuan Assembly".to_string(),
                flavor: "Torn slips lock together as golden calligraphy leaps off the page.".to_string(),
                lines: vec![
                    format!("Rewards: {}", spec.reward_summary),
                    "You may now shift between Orthodox and Reversed circulation inside Scriptures & Arts.".to_string(),
                ],
                badges: vec!["3/3 Restored".to_string(), "Manual Complete".to_string()],
            });
        }
        if record {
            self.push_replay(ReplayCommand::AssembleManualSet(set_id.to_string()));
        }
        let msg = format!("Assembled complete {}! ({})", spec.name, spec.reward_summary);
        push_log(self.world_mut(), msg.clone());
        crate::tutorial::tick_tutorial(self.world_mut());
        Ok(msg)
    }

    pub fn deduce_incomplete_manual(&mut self, set_id: &str, record: bool) -> Result<String, String> {
        let spec = find_manual_set(set_id).ok_or("Unknown manual set.")?;
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or(GridPos::new(0, 0));
        if self.manual_fragments().completed_sets.iter().any(|id| id == set_id) {
            return Err(format!("{} is already complete.", spec.name));
        }
        let mut parts = effective_fragments_for(self.world(), player, spec);
        let count = parts.iter().filter(|&&b| b).count();
        if count == 0 {
            return Err(format!("Find at least 1 fragment of {} before attempting deduction.", spec.name));
        }
        if count == 3 {
            return self.assemble_manual_set(set_id, record);
        }

        let chance = deduction_chance_for(self.world(), player, count);
        let ok = self.world_mut().resource_mut::<SimRng>().chance(chance);
        self.world_mut()
            .resource_mut::<ManualFragmentState>()
            .deduction_attempts += 1;

        let msg = if ok {
            if let Some(miss_idx) = parts.iter().position(|&b| !b) {
                parts[miss_idx] = true;
            }
            {
                let mut st = self.world_mut().resource_mut::<ManualFragmentState>();
                st.collected_fragments.insert(set_id.to_string(), parts);
                st.deduction_successes += 1;
            }
            add_progress(self.world_mut(), player, 90);
            let mut pq = self.world_mut().resource_mut::<ScenePopupQueue>();
            pq.push_floating(ppos, "GENIUS DEDUCTION!", "buff");
            pq.push_toast(format!("Deduced missing verse of {}! (+90 XP)", spec.name), "success");
            format!("Eureka! From the ink rhythm alone you deduce a missing verse of {} ({chance}% roll, +90 XP)!", spec.name)
        } else {
            // Save currently carried parts so progress stays sticky.
            {
                let mut st = self.world_mut().resource_mut::<ManualFragmentState>();
                st.collected_fragments.insert(set_id.to_string(), parts);
                st.deduction_deviations += 1;
            }
            let dmg = self
                .world()
                .get::<Health>(player)
                .map_or(4, |h| (h.max * 15 / 100).max(2));
            if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                h.current = (h.current - dmg).max(1);
            }
            add_heart_demon(self.world_mut(), player, 8, 0);
            place_surface(self.world_mut(), ppos, SurfaceKind::SteamFog, Some(4));
            let mut pq = self.world_mut().resource_mut::<ScenePopupQueue>();
            pq.push_vfx(VfxEvent::CellBurst {
                cx: ppos.x,
                cy: ppos.y,
                cells: vec![(ppos.x, ppos.y)],
                motif: "reverse_qi_surge".to_string(),
                color_slot: 26,
                shockwave: false,
            });
            pq.push_floating(ppos, "QI DEVIATION!", "damage");
            pq.push_toast(format!("Qi Deviation (-{dmg} HP, +8 Demon) while deducing {}", spec.name), "warn");
            format!("Your qi runs backwards down the wrong meridian while guessing {} (-{dmg} HP, +8 Heart Demon). Eyebrows singed, yet you spot what went wrong (+5% next deduction).", spec.name)
        };

        if record {
            self.push_replay(ReplayCommand::DeduceManualSet(set_id.to_string()));
        }
        push_log(self.world_mut(), msg.clone());
        crate::tutorial::tick_tutorial(self.world_mut());
        Ok(msg)
    }
}
