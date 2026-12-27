//! Phase 3 (`v0.5.30`): Presence/Leadership-Scaled Companion Party Cap (`1..=4`),
//! 4 Tactical Doctrines (including active Heavenly Tribulation lightning evasion),
//! Auto-Pill Healing, Gear/Ring Equipping, Shared Combat XP & Companion Breakthroughs.

use crate::biaoju_caravan::BiaojuState;
use crate::components::*;
use crate::cultivation::TribulationState;
use crate::grid::{Direction, GridPos, TileMap};
use crate::persona_stats::PersonaStats;
use crate::rng::SimRng;
use crate::save::ReplayCommand;
use crate::scene_popups::ScenePopupQueue;
use crate::sect::{SectRank, SectState};
use crate::sect_politics::SectPoliticsState;
use crate::sim::Simulation;
use crate::social::StableIndex;
use crate::systems::push_log;
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Tactical combat doctrine for a recruited companion.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompanionDoctrine {
    Aggressive,
    #[default]
    GuardLeader,
    SupportRanged,
    HoldEvadeTribulation,
}

impl CompanionDoctrine {
    pub fn id(self) -> &'static str {
        match self {
            Self::Aggressive => "aggressive",
            Self::GuardLeader => "guard",
            Self::SupportRanged => "support",
            Self::HoldEvadeTribulation => "hold",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Aggressive => "Aggressive",
            Self::GuardLeader => "Guard Leader",
            Self::SupportRanged => "Support / Ranged",
            Self::HoldEvadeTribulation => "Hold / Evade",
        }
    }

    pub fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "aggressive" | "agg" => Self::Aggressive,
            "support" | "support_ranged" | "ranged" => Self::SupportRanged,
            "hold" | "hold_evade" | "evade" => Self::HoldEvadeTribulation,
            _ => Self::GuardLeader,
        }
    }
}

/// Persistent tactical settings & bond progress attached to each companion.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CompanionOrder {
    pub doctrine: CompanionDoctrine,
    pub auto_pill_heal: bool,
    pub hold_anchor: Option<GridPos>,
    pub bond_xp: u32,
    #[serde(default)]
    pub assist_cooldown_tick: u64,
}

impl Default for CompanionOrder {
    fn default() -> Self {
        Self {
            doctrine: CompanionDoctrine::GuardLeader,
            auto_pill_heal: true,
            hold_anchor: None,
            bond_xp: 0,
            assist_cooldown_tick: 0,
        }
    }
}

/// Compute active companion party cap (`1..=4`) scaled by Presence, Sect Rank/Founding,
/// *Biaoju* Tally escorts, and Cultivation Realm (Core Formation+ / Tier 3+).
pub fn max_companion_party_cap(world: &World, leader: Entity) -> (usize, String) {
    let mut cap = 1usize;
    let mut parts: Vec<&str> = vec!["Base 1"];

    let pres = world.get::<PersonaStats>(leader).map_or(50, |p| p.presence);
    let sect_founded = world.get_resource::<SectState>().is_some_and(|s| s.founded);
    let rank = world
        .get_resource::<SectPoliticsState>()
        .map_or(SectRank::OuterDisciple, |sp| sp.rank);
    let biaoju_done = world
        .get_resource::<BiaojuState>()
        .map_or(0, |b| b.escorts_completed);

    if pres >= 62 || rank >= SectRank::InnerDisciple || sect_founded {
        cap += 1;
        parts.push(if pres >= 62 { "+1 Presence 62+" } else { "+1 Sect Rank" });
    }
    if pres >= 80 || rank >= SectRank::Elder || biaoju_done >= 3 {
        cap += 1;
        parts.push(if pres >= 80 { "+1 Presence 80+" } else if biaoju_done >= 3 { "+1 Biaoju 3+" } else { "+1 Elder Rank" });
    }
    let realm_order = world
        .get::<Cultivation>(leader)
        .and_then(|c| world.resource::<crate::content::ContentRegistry>().realms.get(&c.realm))
        .map_or(0, |r| r.order);
    let alt_tier = world
        .get_resource::<crate::ascension_paths::AscensionPathsState>()
        .map_or(0, |ap| ap.tixiu.realm.tier().max(ap.soul.soul_tier));
    if realm_order >= 4 || alt_tier >= 3 {
        cap += 1;
        parts.push("+1 Core Formation+");
    }
    (cap.clamp(1, 4), parts.join(" · "))
}

/// Count living sworn companions currently following `leader_sid` (excludes hired mercenaries).
pub fn active_companion_count(world: &World, leader_sid: u64) -> usize {
    world
        .iter_entities()
        .filter(|er| {
            er.get::<Dead>().is_none()
                && er.get::<MercenaryTag>().is_none()
                && er.get::<Companion>().is_some_and(|c| c.leader == leader_sid)
        })
        .count()
}

/// Check if an item in `inv` is a usable healing pill (`on_use.heal > 0`).
pub fn find_best_healing_pill(world: &World, owner: Entity) -> Option<(Entity, i32)> {
    let reg = world.resource::<crate::content::ContentRegistry>();
    let inv = world.get::<Inventory>(owner)?;
    inv.items
        .iter()
        .filter_map(|&ie| {
            let kind = world.get::<ItemKind>(ie)?;
            let def = reg.items.get(&kind.0)?;
            let heal = def.on_use.as_ref().map_or(0, |u| u.heal);
            (heal > 0).then_some((ie, heal))
        })
        .max_by_key(|&(_, h)| h)
}

/// Check if a companion has an offensive ranged technique ready to cast.
fn ready_ranged_technique(
    world: &World,
    actor: Entity,
    dist: i32,
) -> Option<u8> {
    if !(2..=6).contains(&dist) {
        return None;
    }
    let techs = world.get::<Techniques>(actor)?;
    let qi = world.get::<Qi>(actor)?.current;
    let reg = world.resource::<crate::content::ContentRegistry>();
    techs.0.iter().enumerate().find_map(|(idx, tid)| {
        let def = reg.techniques.get(tid)?;
        let cost = def.qi_cost;
        let has_dmg = def.damage.is_some();
        (has_dmg && def.range >= dist && qi >= cost && idx < u8::MAX as usize).then_some(idx as u8)
    })
}

/// Preferred `MartialStance` mapped directly from a companion's tactical doctrine.
pub fn preferred_stance_for_doctrine(doc: CompanionDoctrine) -> crate::martial_arts::MartialStance {
    use crate::martial_arts::MartialStance;
    match doc {
        CompanionDoctrine::Aggressive => MartialStance::Fierce,
        CompanionDoctrine::GuardLeader => MartialStance::Still,
        CompanionDoctrine::SupportRanged => MartialStance::Yielding,
        CompanionDoctrine::HoldEvadeTribulation => MartialStance::Swift,
    }
}

/// Upgraded companion turn AI supporting auto-pill healing, active Tribulation evasion,
/// doctrine-synced martial stances, Qinggong vaulting, and all 4 Tactical Doctrines.
pub fn decide_companion_turn(world: &mut World, actor: Entity) {
    let (Some(pos), Some(faction), Some(companion)) = (
        world.get::<GridPos>(actor).copied(),
        world.get::<Faction>(actor).cloned(),
        world.get::<Companion>(actor).copied(),
    ) else {
        return;
    };
    if world.get::<Intent>(actor).is_some_and(|i| i.0.is_some()) {
        return;
    }
    let order = world.get::<CompanionOrder>(actor).cloned().unwrap_or_default();

    // Sync companion's MartialChoreography stance silently to match their doctrine.
    let target_stance = preferred_stance_for_doctrine(order.doctrine);
    if let Some(mut mc) = world.get_mut::<crate::martial_arts::MartialChoreography>(actor) {
        if mc.stance != target_stance {
            mc.stance = target_stance;
        }
    } else if world.get_entity(actor).is_ok() {
        world.entity_mut(actor).insert(crate::martial_arts::MartialChoreography {
            stance: target_stance,
            ..Default::default()
        });
    }

    // 1. Auto-pill healing when HP <= 45%.
    if order.auto_pill_heal
        && let Some(hp) = world.get::<Health>(actor)
        && hp.current * 100 <= hp.max.max(1) * 45
        && let Some((pill, _)) = find_best_healing_pill(world, actor)
    {
        if let Some(mut intent) = world.get_mut::<Intent>(actor) {
            intent.0 = Some(Action::Use(pill));
        }
        return;
    }

    let occupied: BTreeSet<GridPos> = world
        .iter_entities()
        .filter(|er| er.id() != actor && er.get::<Dead>().is_none() && er.get::<BlocksMovement>().is_some())
        .filter_map(|er| er.get::<GridPos>().copied())
        .collect();
    let map = world.resource::<TileMap>().clone();
    let free = |p: GridPos| map.is_walkable(p) && !occupied.contains(&p);

    let leader_e = world.resource::<StableIndex>().get(StableId(companion.leader));
    let leader_pos = leader_e.and_then(|le| world.get::<GridPos>(le).copied());

    // 2. Active Heavenly Tribulation auto-evasion!
    let active_trib = world
        .get_resource::<TribulationState>()
        .and_then(|t| t.active.as_ref())
        .filter(|t| t.target_id == companion.leader)
        .cloned();
    if let Some(trib) = active_trib {
        let lp = leader_pos.unwrap_or(pos);
        if pos.chebyshev(lp) <= 4 || trib.strikes.contains(&pos) {
            let best_evade = Direction::ALL
                .into_iter()
                .map(|d| (d, pos.step(d)))
                .filter(|(_, p)| free(*p) && !trib.strikes.contains(p))
                .max_by_key(|(_, p)| p.chebyshev(lp));
            if let Some((dir, _)) = best_evade {
                if let Some(mut intent) = world.get_mut::<Intent>(actor) {
                    intent.0 = Some(Action::Move(dir));
                }
                return;
            }
        }
    }

    let sees = |p: GridPos| world.get::<Viewshed>(actor).is_some_and(|v| v.visible.contains(p));
    let leash = match order.doctrine {
        CompanionDoctrine::Aggressive => 9,
        CompanionDoctrine::GuardLeader => 6,
        CompanionDoctrine::SupportRanged => 7,
        CompanionDoctrine::HoldEvadeTribulation => 1,
    };
    let foe = world
        .iter_entities()
        .filter(|er| {
            er.id() != actor
                && er.get::<Dead>().is_none()
                && er.get::<HostileAi>().is_some()
                && er.get::<BlocksMovement>().is_some()
                && er.get::<Faction>().is_some_and(|f| f.0 != faction.0)
        })
        .filter_map(|er| {
            let p = *er.get::<GridPos>()?;
            let id = *er.get::<StableId>()?;
            let d = pos.chebyshev(p);
            let near_anchor = match order.doctrine {
                CompanionDoctrine::GuardLeader => leader_pos.is_none_or(|lp| p.chebyshev(lp) <= 5 || d <= 2),
                CompanionDoctrine::HoldEvadeTribulation => d <= 1,
                _ => true,
            };
            (near_anchor && d <= leash && (d <= 2 || sees(p))).then_some((d, id, er.id(), p))
        })
        .min_by_key(|&(d, id, _, _)| (d, id))
        .map(|(_, _, e, p)| (e, p));

    let action = match (order.doctrine, foe) {
        (_, _) if world.get::<Health>(actor).is_some_and(|h| h.current * 100 <= h.max.max(1) * 60)
            && world.get::<Techniques>(actor).is_some_and(|ts| {
                ts.0.iter().any(|id| {
                    crate::dao_creation::custom_technique_def(world, id)
                        .is_some_and(|c| c.delivery == crate::dao_creation::ArtDelivery::SelfPulse)
                })
            }) =>
        {
            let self_slot = world.get::<Techniques>(actor).and_then(|ts| {
                ts.0.iter().position(|id| {
                    crate::dao_creation::custom_technique_def(world, id)
                        .is_some_and(|c| c.delivery == crate::dao_creation::ArtDelivery::SelfPulse)
                })
            });
            if let Some(slot) = self_slot
                && slot < u8::MAX as usize
                && crate::cultivation::technique_usable(world, actor, slot as u8, pos).is_ok()
            {
                Action::UseTechnique(slot as u8, pos)
            } else {
                Action::Wait
            }
        }
        (_, Some((target, tpos))) if pos.chebyshev(tpos) <= 1 => {
            if order.doctrine == CompanionDoctrine::SupportRanged
                && world.get::<Health>(actor).is_some_and(|h| h.current < h.max)
                && let Some((dir, _)) = Direction::ALL
                    .into_iter()
                    .map(|d| (d, pos.step(d)))
                    .filter(|(_, p)| free(*p) && p.chebyshev(tpos) > 1)
                    .min_by_key(|(_, p)| leader_pos.map_or(0, |lp| p.chebyshev(lp)))
            {
                Action::Move(dir)
            } else if matches!(order.doctrine, CompanionDoctrine::Aggressive | CompanionDoctrine::GuardLeader)
                && let Some(slot) = ready_ranged_technique(world, actor, pos.chebyshev(tpos))
            {
                Action::UseTechnique(slot, tpos)
            } else {
                Action::Attack(target)
            }
        }
        (CompanionDoctrine::SupportRanged | CompanionDoctrine::Aggressive, Some((_, tpos)))
            if let Some(slot) = ready_ranged_technique(world, actor, pos.chebyshev(tpos)) =>
        {
            Action::UseTechnique(slot, tpos)
        }
        (CompanionDoctrine::HoldEvadeTribulation, _) => {
            if let Some(anc) = order.hold_anchor
                && pos != anc
                && let Some(dir) = Direction::toward(pos, anc)
                && free(pos.step(dir))
            {
                Action::Move(dir)
            } else {
                Action::Wait
            }
        }
        (_, Some((_, tpos))) => Direction::ALL
            .into_iter()
            .map(|d| (d, pos.step(d)))
            .filter(|(_, p)| free(*p))
            .min_by_key(|(_, p)| p.chebyshev(tpos))
            .map_or(Action::Wait, |(d, _)| Action::Move(d)),
        (_, None) => match leader_pos {
            Some(lp) if pos.chebyshev(lp) > 2 => match map.find_dry_preferred_path(pos, lp, |p| p != lp && occupied.contains(&p)) {
                Some(path) if path.len() > 1 => Direction::toward(pos, path[0]).map_or(Action::Wait, Action::Move),
                _ => {
                    // Try a Qinggong vault over a fence/ledge toward the leader if able.
                    let can_vault = crate::martial_arts::can_cloud_vault(world, actor);
                    let allow_wall = crate::martial_arts::can_vault_interior_wall(world, actor);
                    if can_vault
                        && let Some(dir) = Direction::toward(pos, lp)
                        && crate::martial_arts::is_vaultable_tile(&map, pos.step(dir), allow_wall)
                        && free(pos.step(dir).step(dir))
                        && crate::martial_arts::try_cloud_vault(world, actor, pos, pos.step(dir)).is_some()
                    {
                        Action::Wait
                    } else {
                        Action::Wait
                    }
                }
            },
            _ => {
                let mut rng = world.resource_mut::<SimRng>();
                if rng.chance(70) {
                    Action::Wait
                } else {
                    let dir = Direction::ALL[rng.below(8) as usize];
                    let to = pos.step(dir);
                    let near_leader = leader_pos.is_none_or(|lp| to.chebyshev(lp) <= 2);
                    if free(to) && near_leader { Action::Move(dir) } else { Action::Wait }
                }
            }
        },
    };
    if let Some(mut intent) = world.get_mut::<Intent>(actor) {
        intent.0 = Some(action);
    }
}

/// Persistent snapshot of a stowed Spirit Beast or Folded Construct Puppet inside the Menagerie Pouch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StowedCompanion {
    pub sid: u64,
    pub name: String,
    pub creature_id: String,
    pub sprite: String,
    pub hp: i32,
    #[serde(default)]
    pub max_hp: i32,
    pub realm: Option<String>,
    pub stage: u8,
    pub progress: u32,
    pub doctrine: CompanionDoctrine,
    pub auto_pill_heal: bool,
    pub bond_xp: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub construct: Option<ConstructPuppet>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beast: Option<TamedBeast>,
}

/// Player's stowed Spirit-Beast & Folded-Puppet pouch state.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MenagerieState {
    pub stowed: Vec<StowedCompanion>,
}

pub fn beast_stage_label(stage: u8) -> &'static str {
    match stage {
        0 => "Wild-Tamed",
        1 => "Spirit-Awakened",
        2 => "Ancient-Bloodline",
        _ => "Mythic-Sovereign",
    }
}

pub fn beast_next_xp(stage: u8) -> Option<u32> {
    match stage {
        0 => Some(60),
        1 => Some(140),
        2 => Some(260),
        _ => None,
    }
}

pub fn puppet_tier_tag(tier: u8) -> &'static str {
    match tier {
        1 => "Mk.I",
        2 => "Mk.II",
        3 => "Mk.III",
        4 => "Mk.IV",
        _ => "Mk.V",
    }
}

pub fn player_has_beast_bag(world: &World, player: Entity) -> bool {
    let has_in_inv = world.get::<Inventory>(player).is_some_and(|inv| {
        inv.items
            .iter()
            .any(|&it| world.get::<ItemKind>(it).is_some_and(|k| k.0 == "spirit_beast_bag"))
    });
    let has_equipped = world.get::<Body>(player).is_some_and(|b| {
        b.parts.iter().any(|p| {
            p.equipped
                .is_some_and(|it| world.get::<ItemKind>(it).is_some_and(|k| k.0 == "spirit_beast_bag"))
        })
    });
    has_in_inv || has_equipped
}

pub fn menagerie_stow_cap(world: &World, player: Entity) -> usize {
    if player_has_beast_bag(world, player) { 6 } else { 1 }
}

pub fn is_construct_companion(world: &World, e: Entity) -> bool {
    world.get::<ConstructPuppet>(e).is_some()
        || world.get::<CreatureKind>(e).is_some_and(|k| {
            matches!(k.0.as_str(), "bronze_puppet" | "jade_automaton_puppet" | "star_golem_puppet")
        })
}

pub fn is_beast_companion(world: &World, e: Entity) -> bool {
    if is_construct_companion(world, e) {
        return false;
    }
    if world.get::<TamedBeast>(e).is_some() {
        return true;
    }
    if world.get::<Portrait>(e).is_some() {
        return false;
    }
    world
        .get::<CreatureKind>(e)
        .and_then(|k| world.resource::<crate::content::ContentRegistry>().creatures.get(&k.0))
        .is_some_and(|d| d.faction == "beasts" || d.faction == "wildlife")
}

/// Grant bond/cultivation XP to a companion and advance stage if ready (capped below leader realm).
pub fn grant_companion_xp(world: &mut World, comp: Entity, xp: u32) {
    if world.get::<Companion>(comp).is_none() || world.get::<Dead>(comp).is_some() {
        return;
    }
    if let Some(mut ord) = world.get_mut::<CompanionOrder>(comp) {
        ord.bond_xp = ord.bond_xp.saturating_add(xp);
    }
    if let Some(mut tb) = world.get_mut::<TamedBeast>(comp) {
        tb.bloodline_xp = tb.bloodline_xp.saturating_add((xp / 2).max(12));
    }
    let leader_order = world
        .get::<Companion>(comp)
        .and_then(|c| world.resource::<StableIndex>().get(StableId(c.leader)))
        .and_then(|le| world.get::<Cultivation>(le))
        .and_then(|c| world.resource::<crate::content::ContentRegistry>().realms.get(&c.realm))
        .map_or(1, |r| r.order);

    let breakthrough_name = {
        let reg = world.resource::<crate::content::ContentRegistry>().clone();
        let Some(mut cult) = world.get_mut::<Cultivation>(comp) else { return };
        cult.progress = cult.progress.saturating_add(xp);
        let cur_order = reg.realms.get(&cult.realm).map_or(0, |r| r.order);
        if cult.progress >= 100 && cur_order < leader_order {
            cult.progress = 0;
            if cult.stage < 2 {
                cult.stage += 1;
                Some(format!("Stage {}", cult.stage + 1))
            } else {
                let next = reg
                    .realm_ladder()
                    .into_iter()
                    .find(|r| r.order == cur_order + 1)
                    .map(|r| (r.id.clone(), r.name.clone()));
                if let Some((nid, nname)) = next {
                    cult.realm = nid;
                    cult.stage = 0;
                    Some(nname)
                } else {
                    None
                }
            }
        } else {
            None
        }
    };
    if let Some(label) = breakthrough_name {
        crate::skills::sync_npc_skills_to_realm(world, comp);
        crate::cultivation::recompute_stats(world, comp);
        if let Some(mut hp) = world.get_mut::<Health>(comp) {
            hp.current = hp.max;
        }
        let cname = world.get::<DisplayName>(comp).map_or_else(|| "Companion".to_string(), |d| d.0.clone());
        let msg = format!("★ Companion {cname} broke through to {label}!");
        if let Some(mut pq) = world.get_resource_mut::<ScenePopupQueue>() {
            pq.push_toast(msg.clone(), "gold");
        }
        push_log(world, msg);
    }
}

impl Simulation {
    /// Replay-safe Party & Companions Studio action handler.
    pub fn companion_studio_action(&mut self, comp_sid: u64, act: &str, arg_sid: u64) -> Result<String, String> {
        self.companion_studio_action_inner(comp_sid, act, arg_sid, true)
    }

    pub(crate) fn companion_studio_action_inner(
        &mut self,
        comp_sid: u64,
        act: &str,
        arg_sid: u64,
        record: bool,
    ) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let player_sid = self.world().get::<StableId>(player).map_or(0, |s| s.0);

        let msg = if let Some(d_id) = act.strip_prefix("all_doctrine:") {
            let doc = CompanionDoctrine::from_id(d_id);
            let comps: Vec<Entity> = self
                .world_mut()
                .query_filtered::<(Entity, &Companion), Without<Dead>>()
                .iter(self.world())
                .filter(|(_, c)| c.leader == player_sid)
                .map(|(e, _)| e)
                .collect();
            if comps.is_empty() {
                return Err("No active companions in your party.".to_string());
            }
            for ce in comps {
                let cpos = self.world().get::<GridPos>(ce).copied();
                let mut ord = self.world().get::<CompanionOrder>(ce).cloned().unwrap_or_default();
                ord.doctrine = doc;
                ord.hold_anchor = if doc == CompanionDoctrine::HoldEvadeTribulation { cpos } else { None };
                self.world_mut().entity_mut(ce).insert(ord);
            }
            format!("Squad doctrine set to [{}].", doc.label())
        } else if act == "share_healing_pills" {
            let comps: Vec<Entity> = self
                .world_mut()
                .query_filtered::<(Entity, &Companion), Without<Dead>>()
                .iter(self.world())
                .filter(|(_, c)| c.leader == player_sid)
                .map(|(e, _)| e)
                .collect();
            if comps.is_empty() {
                return Err("No active companions in your party.".to_string());
            }
            let is_healing_pill = |w: &World, it: Entity| -> bool {
                let Some(k) = w.get::<ItemKind>(it) else { return false };
                let Some(def) = w.resource::<crate::content::ContentRegistry>().items.get(&k.0) else {
                    return false;
                };
                def.category == crate::content::ItemCategory::Pill
                    && def.on_use.as_ref().is_some_and(|u| u.heal > 0)
            };
            let count_pills = |w: &World, e: Entity| -> usize {
                w.get::<Inventory>(e).map_or(0, |inv| {
                    inv.items.iter().filter(|&&it| is_healing_pill(w, it)).count()
                })
            };
            let mut spare_pills: Vec<Entity> = self
                .world()
                .get::<Inventory>(player)
                .map(|inv| {
                    inv.items
                        .iter()
                        .copied()
                        .filter(|&it| {
                            !crate::storage_stacking::item_locked(self.world(), it)
                                && is_healing_pill(self.world(), it)
                        })
                        .collect()
                })
                .unwrap_or_default();
            if spare_pills.len() <= 2 {
                return Err("Keep at least 2 unlocked healing pills for yourself before sharing.".to_string());
            }
            spare_pills.truncate(spare_pills.len() - 2);
            let mut given = 0usize;
            for ce in comps {
                let mut have = count_pills(self.world(), ce);
                while have < 2 {
                    let Some(pill) = spare_pills.pop() else { break };
                    if let Some(mut pi) = self.world_mut().get_mut::<Inventory>(player) {
                        pi.items.retain(|&x| x != pill);
                    }
                    if let Some(mut ci) = self.world_mut().get_mut::<Inventory>(ce) {
                        ci.items.push(pill);
                    }
                    have += 1;
                    given += 1;
                }
            }
            if given == 0 {
                return Err("Every companion already carries 2+ healing pills.".to_string());
            }
            format!("Shared {given} healing pill(s) across your party (kept 2+ in your bag).")
        } else if act == "release_stowed" {
            let Some(stowed) = ({
                let mut m = self.world_mut().resource_mut::<MenagerieState>();
                m.stowed
                    .iter()
                    .position(|s| s.sid == arg_sid)
                    .map(|idx| m.stowed.remove(idx))
            }) else {
                return Err("Stowed companion not found in your pouch.".to_string());
            };
            let ppos = self.player_pos().unwrap_or(GridPos::new(1, 1));
            let faction = self
                .world()
                .get::<Faction>(player)
                .map_or_else(|| "jianghu".to_string(), |f| f.0.clone());
            let def = self
                .content()
                .creatures
                .get(&stowed.creature_id)
                .cloned()
                .ok_or_else(|| format!("Unknown creature '{}'.", stowed.creature_id))?;
            let occupied: BTreeSet<GridPos> = {
                let mut q = self
                    .world_mut()
                    .query_filtered::<&GridPos, (With<BlocksMovement>, Without<Dead>)>();
                q.iter(self.world()).copied().collect()
            };
            let spot = Direction::ALL
                .iter()
                .map(|d| ppos.step(*d))
                .find(|p| self.tile_map().is_walkable(*p) && !occupied.contains(p))
                .unwrap_or(ppos);
            let body = Body {
                parts: def
                    .body
                    .as_ref()
                    .and_then(|k| self.content().body_plans.get(k))
                    .map(|b| b.parts.iter().map(BodyPart::from_def).collect())
                    .unwrap_or_default(),
            };
            let is_c = stowed.construct.is_some();
            let ent = self
                .world_mut()
                .spawn((
                    (
                        StableId(stowed.sid),
                        CreatureKind(def.id.clone()),
                        DisplayName(stowed.name.clone()),
                        Appearance {
                            glyph: def.glyph,
                            palette_index: def.palette_index.0,
                            sprite: def.sprite.clone(),
                        },
                        spot,
                    ),
                    (
                        Energy { current: 0, speed: def.speed },
                        Health { current: stowed.hp.max(1), max: def.max_hp.max(1) },
                        Combat { damage: def.damage, accuracy: def.accuracy, armor: def.armor },
                        Faction(faction),
                        Vision { radius: def.sight_radius },
                    ),
                    (
                        BlocksMovement,
                        Intent::default(),
                        AutoTravel::default(),
                        Viewshed::default(),
                        body,
                        Inventory { items: Vec::new(), capacity: def.carry_capacity },
                        Companion { leader: player_sid },
                        CompanionOrder {
                            doctrine: stowed.doctrine,
                            auto_pill_heal: stowed.auto_pill_heal,
                            hold_anchor: None,
                            bond_xp: stowed.bond_xp,
                            assist_cooldown_tick: 0,
                        },
                        crate::skills::LearnedSkills::default(),
                    ),
                ))
                .id();
            if let Some(realm_id) = stowed.realm.clone() {
                self.world_mut().entity_mut(ent).insert(Cultivation {
                    realm: realm_id,
                    stage: stowed.stage,
                    progress: stowed.progress,
                    ..Default::default()
                });
            }
            if let Some(cp) = stowed.construct.clone() {
                self.world_mut().entity_mut(ent).insert(cp);
            }
            if let Some(tb) = stowed.beast.clone() {
                self.world_mut().entity_mut(ent).insert(tb);
            }
            crate::cultivation::recompute_stats(self.world_mut(), ent);
            if let Some(mut hp) = self.world_mut().get_mut::<Health>(ent) {
                hp.current = stowed.hp.clamp(1, hp.max);
            }
            if let Some(mut pq) = self.world_mut().get_resource_mut::<ScenePopupQueue>() {
                pq.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
                    cx: spot.x,
                    cy: spot.y,
                    cells: vec![(spot.x, spot.y)],
                    motif: if is_c { "forge_spark".to_string() } else { "jade_spark".to_string() },
                    color_slot: if is_c { 29 } else { 22 },
                    shockwave: false,
                });
            }
            format!("Deployed {} from your pouch!", stowed.name)
        } else {
            let comp = self
                .entity_by_id(StableId(comp_sid))
                .ok_or("Companion is not on this map.")?;
            let is_mine = self.world().get::<Companion>(comp).is_some_and(|c| c.leader == player_sid);
            if !is_mine || self.world().get::<Dead>(comp).is_some() {
                return Err("That person is not an active companion.".to_string());
            }
            let cname = self.world().get::<DisplayName>(comp).map_or_else(|| "Companion".to_string(), |d| d.0.clone());
            match act {
                d if d.starts_with("doctrine:") => {
                    let doc = CompanionDoctrine::from_id(d.trim_start_matches("doctrine:"));
                    let cpos = self.world().get::<GridPos>(comp).copied();
                    let mut ord = self.world().get::<CompanionOrder>(comp).cloned().unwrap_or_default();
                    ord.doctrine = doc;
                    ord.hold_anchor = if doc == CompanionDoctrine::HoldEvadeTribulation { cpos } else { None };
                    self.world_mut().entity_mut(comp).insert(ord);
                    format!("{cname} now follows [{}] doctrine.", doc.label())
                }
                "toggle_auto_pill" => {
                    let mut ord = self.world().get::<CompanionOrder>(comp).cloned().unwrap_or_default();
                    ord.auto_pill_heal = !ord.auto_pill_heal;
                    let on = ord.auto_pill_heal;
                    self.world_mut().entity_mut(comp).insert(ord);
                    format!("{cname} Auto-Pill Healing: {}.", if on { "ON" } else { "OFF" })
                }
                "give_item" => {
                    let item = self.entity_by_id(StableId(arg_sid)).ok_or("Item not found.")?;
                    let carried = self.world().get::<Inventory>(player).is_some_and(|i| i.items.contains(&item));
                    if !carried {
                        return Err("Unequip or carry that item in your bag first.".to_string());
                    }
                    let iname = crate::items::display_name(self.world(), item);
                    if let Some(mut pinv) = self.world_mut().get_mut::<Inventory>(player) {
                        pinv.items.retain(|&x| x != item);
                    }
                    let eq_slot = self
                        .world()
                        .get::<ItemKind>(item)
                        .and_then(|k| self.content().items.get(&k.0))
                        .and_then(|d| d.equip.clone());
                    if let Some(mut cinv) = self.world_mut().get_mut::<Inventory>(comp) {
                        cinv.items.push(item);
                    }
                    let mut note = format!("Passed {iname} to {cname}.");
                    if let Some(slot_kind) = eq_slot
                        && let Some(idx) = self.world().get::<Body>(comp).and_then(|b| b.slot_for(&slot_kind))
                    {
                        if let Some(prev) = self.world().get::<Body>(comp).and_then(|b| b.parts[idx].equipped) {
                            if let Some(mut cb) = self.world_mut().get_mut::<Body>(comp) {
                                cb.parts[idx].equipped = None;
                            }
                            if let Some(mut ci) = self.world_mut().get_mut::<Inventory>(comp)
                                && !ci.items.contains(&prev)
                            {
                                ci.items.push(prev);
                            }
                        }
                        if let Some(mut ci) = self.world_mut().get_mut::<Inventory>(comp) {
                            ci.items.retain(|&x| x != item);
                        }
                        if let Some(mut cb) = self.world_mut().get_mut::<Body>(comp) {
                            cb.parts[idx].equipped = Some(item);
                        }
                        note = format!("{cname} equipped {iname}!");
                    }
                    note
                }
                "unequip_to_player" | "take_item" => {
                    let item = self.entity_by_id(StableId(arg_sid)).ok_or("Item not found.")?;
                    let iname = crate::items::display_name(self.world(), item);
                    let mut found = false;
                    if let Some(mut cb) = self.world_mut().get_mut::<Body>(comp) {
                        for p in &mut cb.parts {
                            if p.equipped == Some(item) {
                                p.equipped = None;
                                found = true;
                            }
                        }
                    }
                    if let Some(mut ci) = self.world_mut().get_mut::<Inventory>(comp)
                        && let Some(pos) = ci.items.iter().position(|&x| x == item)
                    {
                        ci.items.remove(pos);
                        found = true;
                    }
                    if !found {
                        return Err(format!("{cname} is not holding that item."));
                    }
                    if let Some(mut pi) = self.world_mut().get_mut::<Inventory>(player) {
                        pi.items.push(item);
                    }
                    format!("Retrieved {iname} from {cname}.")
                }
                "feed_pill" => {
                    let Some((pill, heal)) = find_best_healing_pill(self.world(), player)
                        .or_else(|| find_best_healing_pill(self.world(), comp))
                    else {
                        return Err("No healing pills available in your or your companion's bag.".to_string());
                    };
                    let pname = crate::items::display_name(self.world(), pill);
                    if let Some(mut pi) = self.world_mut().get_mut::<Inventory>(player) {
                        pi.items.retain(|&x| x != pill);
                    }
                    if let Some(mut ci) = self.world_mut().get_mut::<Inventory>(comp) {
                        ci.items.retain(|&x| x != pill);
                    }
                    if let Ok(em) = self.world_mut().get_entity_mut(pill) {
                        em.despawn();
                    }
                    if let Some(mut hp) = self.world_mut().get_mut::<Health>(comp) {
                        hp.current = (hp.current + heal).min(hp.max);
                    }
                    format!("Fed {pname} to {cname} (+{heal} HP)!")
                }
                "guide_breakthrough" => {
                    let paid = self
                        .world_mut()
                        .get_mut::<Wallet>(player)
                        .is_some_and(|mut w| w.pay_copper_value(40));
                    if !paid {
                        return Err("Need 40c (or 2 Spirit Stones) worth of Dao incense & pills to guide a breakthrough.".to_string());
                    }
                    grant_companion_xp(self.world_mut(), comp, 55);
                    format!("Guided {cname}'s cultivation meridians (-40c, +55 XP)!")
                }
                "dismiss" => {
                    let cpos = self.world().get::<GridPos>(comp).copied().unwrap_or_default();
                    self.world_mut()
                        .entity_mut(comp)
                        .remove::<(Companion, CompanionOrder)>()
                        .insert((NeutralAi, Home(cpos)));
                    format!("Parted ways amicably with {cname}.")
                }
                "repair_puppet" => {
                    if !is_construct_companion(self.world(), comp) {
                        return Err("Only Mohist construct puppets can be repaired.".to_string());
                    }
                    let mut paid = false;
                    for mat in ["spirit_stone", "spirit_iron_ore"] {
                        let (p, c) = crate::crafts::count_craft_material(self.world(), player, mat);
                        if p.saturating_add(c) > 0 {
                            crate::crafts::consume_craft_materials(self.world_mut(), player, mat, 1);
                            paid = true;
                            break;
                        }
                    }
                    if !paid {
                        return Err("Need 1 Spirit Stone or Spirit-Iron Ore to repair and recharge.".to_string());
                    }
                    if self.world().get::<ConstructPuppet>(comp).is_none() {
                        self.world_mut().entity_mut(comp).insert(ConstructPuppet::default());
                    }
                    if let Some(mut cp) = self.world_mut().get_mut::<ConstructPuppet>(comp) {
                        cp.core_charge = 100;
                    }
                    crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::SpiritForging, 2);
                    crate::cultivation::recompute_stats_preserve_vitals(self.world_mut(), comp);
                    if let Some(mut hp) = self.world_mut().get_mut::<Health>(comp) {
                        hp.current = hp.max;
                    }
                    format!("Repaired & recharged {cname} (100% HP, 100/100 Core Charge)!")
                }
                "upgrade_puppet" => {
                    if !is_construct_companion(self.world(), comp) {
                        return Err("Only Mohist construct puppets can be upgraded.".to_string());
                    }
                    if self.world().get::<ConstructPuppet>(comp).is_none() {
                        self.world_mut().entity_mut(comp).insert(ConstructPuppet::default());
                    }
                    let cur_tier = self.world().get::<ConstructPuppet>(comp).map_or(1, |c| c.tier);
                    if cur_tier >= 5 {
                        return Err(format!("{cname} is already at maximum tier (Mk.V)."));
                    }
                    let stone_id = if cur_tier >= 3 { "mid_spirit_stone" } else { "spirit_stone" };
                    let (p_ore, c_ore) = crate::crafts::count_craft_material(self.world(), player, "spirit_iron_ore");
                    let (p_core, c_core) = crate::crafts::count_craft_material(self.world(), player, "beast_core");
                    let (p_st, c_st) = crate::crafts::count_craft_material(self.world(), player, stone_id);
                    if p_ore.saturating_add(c_ore) < 2 || p_core.saturating_add(c_core) < 1 || p_st.saturating_add(c_st) < 1 {
                        let st_lbl = if cur_tier >= 3 { "Mid Spirit Stone" } else { "Spirit Stone" };
                        return Err(format!("Upgrade requires 2x Spirit-Iron Ore, 1x Beast Core, and 1x {st_lbl}."));
                    }
                    crate::crafts::consume_craft_materials(self.world_mut(), player, "spirit_iron_ore", 2);
                    crate::crafts::consume_craft_materials(self.world_mut(), player, "beast_core", 1);
                    crate::crafts::consume_craft_materials(self.world_mut(), player, stone_id, 1);
                    let next_tier = cur_tier + 1;
                    if let Some(mut cp) = self.world_mut().get_mut::<ConstructPuppet>(comp) {
                        cp.tier = next_tier;
                        cp.core_charge = 100;
                    }
                    let base_name = cname.split(" [Mk.").next().unwrap_or(&cname).to_string();
                    let new_name = format!("{base_name} [{}]", puppet_tier_tag(next_tier));
                    if let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(comp) {
                        dn.0 = new_name.clone();
                    }
                    crate::cultivation::recompute_stats(self.world_mut(), comp);
                    if let Some(mut hp) = self.world_mut().get_mut::<Health>(comp) {
                        hp.current = hp.max;
                    }
                    crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::SpiritForging, 4);
                    if let Some(pos) = self.world().get::<GridPos>(comp).copied()
                        && let Some(mut pq) = self.world_mut().get_resource_mut::<ScenePopupQueue>()
                    {
                        pq.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
                            cx: pos.x,
                            cy: pos.y,
                            cells: vec![(pos.x, pos.y)],
                            motif: "forge_spark".to_string(),
                            color_slot: 29,
                            shockwave: false,
                        });
                    }
                    format!("Upgraded {new_name} (+28 HP, +4 ATK, +3 DEF)!")
                }
                "overclock_puppet" => {
                    if !is_construct_companion(self.world(), comp) {
                        return Err("Only Mohist construct puppets can be overclocked.".to_string());
                    }
                    if self.world().get::<ConstructPuppet>(comp).is_none() {
                        self.world_mut().entity_mut(comp).insert(ConstructPuppet::default());
                    }
                    let (oc, charge) = self
                        .world()
                        .get::<ConstructPuppet>(comp)
                        .map_or((0, 0), |c| (c.overclock_turns, c.core_charge));
                    if oc >= 10 {
                        return Err(format!("{cname} is already in Overdrive ({oc}t left)."));
                    }
                    let (p_st, c_st) = crate::crafts::count_craft_material(self.world(), player, "spirit_stone");
                    let used_stone = p_st.saturating_add(c_st) > 0;
                    if used_stone {
                        crate::crafts::consume_craft_materials(self.world_mut(), player, "spirit_stone", 1);
                    } else if charge >= 40 {
                        if let Some(mut cp) = self.world_mut().get_mut::<ConstructPuppet>(comp) {
                            cp.core_charge = cp.core_charge.saturating_sub(30);
                        }
                    } else {
                        return Err("Need 1 Spirit Stone or 40+ Core Charge to overclock.".to_string());
                    }
                    if let Some(mut cp) = self.world_mut().get_mut::<ConstructPuppet>(comp) {
                        cp.overclock_turns = 12;
                    }
                    crate::cultivation::recompute_stats_preserve_vitals(self.world_mut(), comp);
                    if let Some(pos) = self.world().get::<GridPos>(comp).copied()
                        && let Some(mut pq) = self.world_mut().get_resource_mut::<ScenePopupQueue>()
                    {
                        pq.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
                            cx: pos.x,
                            cy: pos.y,
                            cells: vec![(pos.x, pos.y)],
                            motif: "lightning_spark".to_string(),
                            color_slot: 27,
                            shockwave: false,
                        });
                    }
                    let cost_note = if used_stone { "1 Spirit Stone" } else { "30 Core Charge" };
                    format!("{cname} enters Overdrive (+25 Speed, +4 ATK for 12 turns, {cost_note})!")
                }
                "fold_puppet" | "stow_beast" => {
                    let is_c = is_construct_companion(self.world(), comp);
                    let is_b = is_beast_companion(self.world(), comp);
                    if act == "fold_puppet" && !is_c {
                        return Err("Only construct puppets can be folded into a core.".to_string());
                    }
                    if act == "stow_beast" && !is_b {
                        return Err("Only tamed beasts and wildlife can be stowed in the Beast Pouch.".to_string());
                    }
                    let cap = menagerie_stow_cap(self.world(), player);
                    let cur = self.world().resource::<MenagerieState>().stowed.len();
                    if cur >= cap {
                        return Err(if cap <= 1 {
                            "Menagerie pouch is full (1/1). Craft or carry a Myriad-Beast Spirit Sack to stow up to 6!".to_string()
                        } else {
                            format!("Menagerie pouch is full ({cur}/{cap}).")
                        });
                    }
                    // Safely return any equipped or carried items back to the player's bag before despawning.
                    let mut returned = Vec::new();
                    if let Some(mut cb) = self.world_mut().get_mut::<Body>(comp) {
                        for p in &mut cb.parts {
                            if let Some(it) = p.equipped.take() {
                                returned.push(it);
                            }
                        }
                    }
                    if let Some(mut ci) = self.world_mut().get_mut::<Inventory>(comp) {
                        returned.append(&mut ci.items);
                    }
                    if !returned.is_empty()
                        && let Some(mut pi) = self.world_mut().get_mut::<Inventory>(player)
                    {
                        pi.items.extend(returned);
                    }
                    let cid = self
                        .world()
                        .get::<CreatureKind>(comp)
                        .map_or_else(|| "bronze_puppet".to_string(), |k| k.0.clone());
                    let sprite = self
                        .content()
                        .creatures
                        .get(&cid)
                        .and_then(|d| d.sprite.clone())
                        .unwrap_or_else(|| cid.clone());
                    let (hp, max_hp) = self.world().get::<Health>(comp).map_or((1, 1), |h| (h.current.max(1), h.max.max(1)));
                    let (realm, stage, progress) = self
                        .world()
                        .get::<Cultivation>(comp)
                        .map_or((None, 0, 0), |c| (Some(c.realm.clone()), c.stage, c.progress));
                    let ord = self.world().get::<CompanionOrder>(comp).cloned().unwrap_or_default();
                    let construct = if is_c {
                        Some(self.world().get::<ConstructPuppet>(comp).cloned().unwrap_or_default())
                    } else {
                        None
                    };
                    let beast = if is_b {
                        Some(self.world().get::<TamedBeast>(comp).cloned().unwrap_or_default())
                    } else {
                        None
                    };
                    self.world_mut().resource_mut::<MenagerieState>().stowed.push(StowedCompanion {
                        sid: comp_sid,
                        name: cname.clone(),
                        creature_id: cid,
                        sprite,
                        hp,
                        max_hp,
                        realm,
                        stage,
                        progress,
                        doctrine: ord.doctrine,
                        auto_pill_heal: ord.auto_pill_heal,
                        bond_xp: ord.bond_xp,
                        construct,
                        beast,
                    });
                    if self.world().get_entity(comp).is_ok() {
                        self.world_mut().despawn(comp);
                    }
                    if is_c {
                        format!("Folded {cname} into your pouch.")
                    } else {
                        format!("Stowed {cname} inside your Spirit-Beast Pouch.")
                    }
                }
                "feed_beast" => {
                    if !is_beast_companion(self.world(), comp) {
                        return Err("Only tamed spirit beasts can be fed beast marrow & awakened.".to_string());
                    }
                    if self.world().get::<TamedBeast>(comp).is_none() {
                        self.world_mut().entity_mut(comp).insert(TamedBeast::default());
                    }
                    let foods: [(&str, u32, i32, &str); 5] = [
                        ("spirit_beast_bait", 40, 60, "Fragrant Spirit-Beast Feed"),
                        ("beast_core", 35, 40, "Beast Core"),
                        ("blood_ginseng", 25, 50, "Blood Ginseng"),
                        ("lingzhi", 20, 45, "Lingzhi"),
                        ("meat_bun", 15, 35, "Meat Bun"),
                    ];
                    let Some((fid, xp_gain, heal_pct, flbl)) = foods.into_iter().find(|(id, _, _, _)| {
                        let (p, c) = crate::crafts::count_craft_material(self.world(), player, id);
                        p.saturating_add(c) > 0
                    }) else {
                        return Err("Need Spirit-Beast Feed, Beast Core, Blood Ginseng, Lingzhi, or Meat Bun.".to_string());
                    };
                    crate::crafts::consume_craft_materials(self.world_mut(), player, fid, 1);
                    crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::BeastWhispering, 3);
                    let mut evolved_stage: Option<u8> = None;
                    let (new_xp, cur_stage) = if let Some(mut tb) = self.world_mut().get_mut::<TamedBeast>(comp) {
                        tb.bloodline_xp = tb.bloodline_xp.saturating_add(xp_gain);
                        while let Some(need) = beast_next_xp(tb.bloodline_stage) {
                            if tb.bloodline_xp >= need {
                                tb.bloodline_stage += 1;
                                evolved_stage = Some(tb.bloodline_stage);
                            } else {
                                break;
                            }
                        }
                        (tb.bloodline_xp, tb.bloodline_stage)
                    } else {
                        (0, 0)
                    };
                    if let Some(st) = evolved_stage {
                        let st_lbl = beast_stage_label(st);
                        let base = cname.split(" [").next().unwrap_or(&cname).to_string();
                        let new_name = format!("{base} [{st_lbl}]");
                        if let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(comp) {
                            dn.0 = new_name.clone();
                        }
                        crate::cultivation::recompute_stats(self.world_mut(), comp);
                        if let Some(mut hp) = self.world_mut().get_mut::<Health>(comp) {
                            hp.current = hp.max;
                        }
                        let cid = self.world().get::<CreatureKind>(comp).map_or_else(String::new, |k| k.0.clone());
                        let mid = format!("mount_{}", cid.to_ascii_lowercase());
                        if let Some(mut wd) = self.world_mut().get_resource_mut::<crate::world_depth::WorldDepthState>()
                            && let Some(m) = wd.mounts.iter_mut().find(|m| m.id == mid)
                        {
                            m.speed_mult_pct = m.speed_mult_pct.saturating_sub(4).max(48);
                        }
                        if let Some(pos) = self.world().get::<GridPos>(comp).copied()
                            && let Some(mut pq) = self.world_mut().get_resource_mut::<ScenePopupQueue>()
                        {
                            pq.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
                                cx: pos.x,
                                cy: pos.y,
                                cells: vec![(pos.x, pos.y)],
                                motif: "beast_seal".to_string(),
                                color_slot: 29,
                                shockwave: false,
                            });
                            pq.push_toast(format!("★ {new_name} awakened its bloodline!"), "gold");
                        }
                        format!("Fed {flbl} to {cname}: BLOODLINE AWAKENED to {st_lbl}!")
                    } else {
                        if let Some(mut hp) = self.world_mut().get_mut::<Health>(comp) {
                            let heal = ((hp.max as i64 * heal_pct as i64) / 100).max(4) as i32;
                            hp.current = (hp.current + heal).min(hp.max);
                        }
                        let next_s = beast_next_xp(cur_stage)
                            .map_or_else(|| "Max".to_string(), |n| format!("{new_xp}/{n}"));
                        format!("Fed {flbl} to {cname} (+{xp_gain} Bloodline XP, {next_s}).")
                    }
                }
                _ => return Err(format!("Unknown companion action '{act}'.")),
            }
        };

        if record {
            self.push_replay(ReplayCommand::CompanionManage {
                comp_sid,
                act: act.to_string(),
                arg_sid,
            });
        }
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_COMPANION_ACTION);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
