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
}

impl Default for CompanionOrder {
    fn default() -> Self {
        Self {
            doctrine: CompanionDoctrine::GuardLeader,
            auto_pill_heal: true,
            hold_anchor: None,
            bond_xp: 0,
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

/// Count living companions currently following `leader_sid`.
pub fn active_companion_count(world: &World, leader_sid: u64) -> usize {
    world
        .iter_entities()
        .filter(|er| er.get::<Dead>().is_none() && er.get::<Companion>().is_some_and(|c| c.leader == leader_sid))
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

/// Upgraded companion turn AI supporting auto-pill healing, active Tribulation evasion,
/// and all 4 Tactical Doctrines.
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
                _ => Action::Wait,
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

/// Grant bond/cultivation XP to a companion and advance stage if ready (capped below leader realm).
pub fn grant_companion_xp(world: &mut World, comp: Entity, xp: u32) {
    if world.get::<Companion>(comp).is_none() || world.get::<Dead>(comp).is_some() {
        return;
    }
    if let Some(mut ord) = world.get_mut::<CompanionOrder>(comp) {
        ord.bond_xp = ord.bond_xp.saturating_add(xp);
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
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
