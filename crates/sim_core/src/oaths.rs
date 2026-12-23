//! V2.4 Deep NPC Psychology & Bonds:
//! - Binding Heart-Demon Oaths with literal "own-hand" wording loopholes & sky-thunder backlash
//! - Hidden Yandere `Obsession (0..=100)` + `Concealment`: dialogue bleed, active/cross-floor
//!   stalking, keepsake theft, rival sabotage, Ride-or-Die Fervor & Sealing-Array climaxes
//! - Personal Master-Apprentice loop (1..=3 inner disciples) & incense-fed Ancestral Spirit Tablets

use crate::components::*;
use crate::content::{ContentRegistry, FormationKind};
use crate::events::{EventQueue, SimEvent};
use crate::grid::GridPos;
use crate::knowledge::{KNOW_INNER_HEART, reveal_to_player};
use crate::rng::splitmix64;
use crate::social::{Bond, SocialGraph, add_reputation, has_memory, note_names, remember};
use crate::surfaces::{SurfaceKind, place_surface};
use crate::systems::{GameTime, capitalize, label, push_log_seen};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_PERSONAL_DISCIPLES: usize = 3;

// ---------------------------------------------------------------------------
// 1. Binding Heart-Demon Oaths & Literal-Wording Loopholes
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OathKind {
    NonAggression,
    SpareOnSurrender,
    BloodTradePact,
    FidelityVow,
}

impl OathKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::NonAggression => "Non-Aggression Oath",
            Self::SpareOnSurrender => "Mercy-on-Surrender Vow",
            Self::BloodTradePact => "Blood-Sealed Trade Pact",
            Self::FidelityVow => "Heart-Blood Fidelity Vow",
        }
    }

    pub fn clause_summary(self) -> &'static str {
        match self {
            Self::NonAggression => "Swears never to strike, blast, or threaten by one's own hand for 30 days.",
            Self::SpareOnSurrender => "Collects tribute now and swears by Heaven not to strike or extort again for 15 days.",
            Self::BloodTradePact => "Seals mutual 100%-par merchant pricing with no extortion for 30 days.",
            Self::FidelityVow => "Swears lifelong romantic devotion; courting another calls down sky-thunder.",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeartDemonOath {
    pub id: u64,
    pub swearer: u64,
    pub counterparty: u64,
    pub kind: OathKind,
    pub sworn_day: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_day: Option<u32>,
    #[serde(default)]
    pub broken: bool,
}

impl HeartDemonOath {
    pub fn is_active(&self, cur_day: u32) -> bool {
        !self.broken && self.expires_day.is_none_or(|exp| cur_day < exp)
    }
}

#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OathLedger {
    pub next_id: u64,
    pub oaths: Vec<HeartDemonOath>,
}

impl OathLedger {
    pub fn has_active(&self, swearer: u64, counterparty: u64, kind: OathKind, cur_day: u32) -> bool {
        self.oaths
            .iter()
            .any(|o| o.swearer == swearer && o.counterparty == counterparty && o.kind == kind && o.is_active(cur_day))
    }

    pub fn has_non_aggression(&self, a: u64, b: u64, cur_day: u32) -> bool {
        self.oaths.iter().any(|o| {
            o.is_active(cur_day)
                && matches!(o.kind, OathKind::NonAggression | OathKind::SpareOnSurrender)
                && ((o.swearer == a && o.counterparty == b) || (o.swearer == b && o.counterparty == a))
        })
    }

    pub fn has_trade_pact(&self, a: u64, b: u64, cur_day: u32) -> bool {
        self.oaths.iter().any(|o| {
            o.is_active(cur_day)
                && o.kind == OathKind::BloodTradePact
                && ((o.swearer == a && o.counterparty == b) || (o.swearer == b && o.counterparty == a))
        })
    }

    pub fn active_fidelity_partner(&self, swearer: u64, cur_day: u32) -> Option<u64> {
        self.oaths
            .iter()
            .find(|o| o.swearer == swearer && o.kind == OathKind::FidelityVow && o.is_active(cur_day))
            .map(|o| o.counterparty)
    }

    pub fn active_summary_for(&self, id: u64, cur_day: u32, graph: &SocialGraph) -> Vec<String> {
        self.oaths
            .iter()
            .filter(|o| o.swearer == id && o.is_active(cur_day))
            .map(|o| {
                let partner = graph.names.get(&o.counterparty).map_or("unknown", String::as_str);
                let dur = o
                    .expires_day
                    .map_or_else(|| "Lifelong".to_string(), |exp| format!("{}d left", exp.saturating_sub(cur_day)));
                format!("{} with {partner} ({dur})", o.kind.label())
            })
            .collect()
    }

    fn insert(&mut self, swearer: u64, counterparty: u64, kind: OathKind, sworn_day: u32, duration_days: Option<u32>) {
        self.next_id += 1;
        self.oaths.push(HeartDemonOath {
            id: self.next_id,
            swearer,
            counterparty,
            kind,
            sworn_day,
            expires_day: duration_days.map(|d| sworn_day.saturating_add(d)),
            broken: false,
        });
    }
}

fn cur_day(world: &World) -> u32 {
    world.resource::<GameTime>().day() as u32
}

fn alive_adjacent(world: &World, a: Entity, b: Entity) -> bool {
    if world.get_entity(b).is_err() || world.get::<Dead>(b).is_some() {
        return false;
    }
    matches!(
        (world.get::<GridPos>(a), world.get::<GridPos>(b)),
        (Some(pa), Some(pb)) if a != b && pa.chebyshev(*pb) <= 1
    )
}

fn npc_opinion(world: &World, holder: Entity, about: Entity) -> i32 {
    let (Some(h), Some(a)) = (world.get::<StableId>(holder), world.get::<StableId>(about)) else {
        return 0;
    };
    let now = world.resource::<GameTime>().ticks;
    let fade = world.resource::<ContentRegistry>().rules.memory_fade_ticks;
    world.resource::<SocialGraph>().get(*h, *a).map_or(0, |r| r.opinion(now, fade))
}

fn combat_score(world: &World, e: Entity) -> i32 {
    let hp = world.get::<Health>(e).map_or(10, |h| h.max);
    let armor = crate::items::total_armor(world, e);
    let dmg = world.get::<Combat>(e).map_or(3, |c| (c.damage.min + c.damage.max) / 2);
    let reg = world.resource::<ContentRegistry>();
    let order = world
        .get::<Cultivation>(e)
        .and_then(|c| reg.realms.get(&c.realm))
        .map_or(0, |r| r.order as i32);
    hp + armor * 4 + dmg * 3 + order * 12
}

pub fn swear_oath(world: &mut World, actor: Entity, target: Entity, kind: OathKind) -> Result<(), String> {
    if !alive_adjacent(world, actor, target) {
        return Err("Stand beside someone to swear a Heart-Demon Oath.".to_string());
    }
    if world.get::<Persona>(target).is_none() {
        let (tname, _) = label(world, target);
        return Err(format!("{} cannot comprehend a spoken Dao vow.", capitalize(&tname)));
    }
    let (Some(aid), Some(tid)) = (world.get::<StableId>(actor).map(|s| s.0), world.get::<StableId>(target).map(|s| s.0)) else {
        return Err("Missing soul signature for oath.".to_string());
    };
    let day = cur_day(world);
    if world.resource::<OathLedger>().has_active(aid, tid, kind, day) {
        return Err("An unbroken Heart-Demon Oath of that kind already binds you.".to_string());
    }
    let (tname, _) = label(world, target);
    let op = npc_opinion(world, target, actor);
    let is_hostile = world.get::<HostileAi>(target).is_some();
    let hp_pct = world
        .get::<Health>(target)
        .map_or(100, |h| if h.max > 0 { h.current * 100 / h.max } else { 0 });

    match kind {
        OathKind::NonAggression => {
            if is_hostile {
                let is_nemesis = world
                    .resource::<SocialGraph>()
                    .get(StableId(tid), StableId(aid))
                    .is_some_and(|r| r.bonds.contains(&Bond::Nemesis));
                if is_nemesis || (hp_pct > 65 && combat_score(world, actor) < combat_score(world, target)) {
                    return Err(format!("{} sneers at parley while still fierce (weaken them below 65% HP or outmatch them).", capitalize(&tname)));
                }
                let tpos = world.get::<GridPos>(target).copied().unwrap_or_default();
                world.entity_mut(target).remove::<HostileAi>().insert((NeutralAi, Home(tpos)));
            } else if op < -15 {
                return Err(format!("{} refuses to trust your truce at opinion {op}.", capitalize(&tname)));
            }
            note_names(world, &[actor, target]);
            {
                let mut ledger = world.resource_mut::<OathLedger>();
                ledger.insert(aid, tid, OathKind::NonAggression, day, Some(30));
                ledger.insert(tid, aid, OathKind::NonAggression, day, Some(30));
            }
            if has_memory(world, target) {
                remember(world, target, actor, "bound by Heart-Demon Peace Oath", 20, true);
            }
        }
        OathKind::SpareOnSurrender => {
            if is_hostile && hp_pct > 55 {
                return Err(format!("{} refuses to surrender at {hp_pct}% HP, press them below 55% first!", capitalize(&tname)));
            }
            if !is_hostile && combat_score(world, actor) < combat_score(world, target) {
                return Err(format!("{} is not cowed by your aura.", capitalize(&tname)));
            }
            // Collect 1 unequipped item (if carried) + 50% coin value in surrender tribute.
            if let Some(item) = world.get_mut::<Inventory>(target).and_then(|mut inv| (!inv.items.is_empty()).then(|| inv.items.remove(0))) {
                if let Some(mut ainv) = world.get_mut::<Inventory>(actor) {
                    ainv.items.push(item);
                } else if let Some(pos) = world.get::<GridPos>(actor).copied() {
                    world.entity_mut(item).insert(pos);
                }
            }
            let half_wallet = world.get::<Wallet>(target).map_or(0, |w| w.total_copper_value() / 2);
            if half_wallet > 0
                && world.get_mut::<Wallet>(target).is_some_and(|mut w| w.pay_copper_value(half_wallet))
                && let Some(mut aw) = world.get_mut::<Wallet>(actor)
            {
                aw.receive_copper_value(half_wallet);
            }
            if is_hostile {
                let tpos = world.get::<GridPos>(target).copied().unwrap_or_default();
                world.entity_mut(target).remove::<HostileAi>().insert((NeutralAi, Home(tpos)));
            }
            note_names(world, &[actor, target]);
            {
                let mut ledger = world.resource_mut::<OathLedger>();
                ledger.insert(aid, tid, OathKind::SpareOnSurrender, day, Some(15));
                ledger.insert(tid, aid, OathKind::NonAggression, day, Some(15));
            }
            if has_memory(world, target) {
                remember(world, target, actor, "spared me under a Heart-Demon Vow", 5, true);
            }
        }
        OathKind::BloodTradePact => {
            if is_hostile || world.get::<NeutralAi>(target).is_none() {
                return Err("Blood-Sealed Trade Pacts can only be sworn with settled townsfolk or merchants.".to_string());
            }
            if op < -5 {
                return Err(format!("{} demands at least -5 opinion before signing a Blood Trade Pact.", capitalize(&tname)));
            }
            note_names(world, &[actor, target]);
            {
                let mut ledger = world.resource_mut::<OathLedger>();
                ledger.insert(aid, tid, OathKind::BloodTradePact, day, Some(30));
                ledger.insert(tid, aid, OathKind::BloodTradePact, day, Some(30));
            }
            if has_memory(world, target) {
                remember(world, target, actor, "sealed a Blood Trade Pact", 15, true);
            }
        }
        OathKind::FidelityVow => {
            let bonded = world
                .resource::<SocialGraph>()
                .get(StableId(aid), StableId(tid))
                .is_some_and(|r| r.bonds.contains(&Bond::Partner) || r.bonds.contains(&Bond::Spouse));
            let obsessed = obsession_toward(world, target, actor).is_some_and(|o| o.obsession >= 50);
            if !bonded && !obsessed {
                return Err(format!("{} must be your Partner, Spouse, or deeply devoted before swearing Fidelity.", capitalize(&tname)));
            }
            note_names(world, &[actor, target]);
            {
                let mut ledger = world.resource_mut::<OathLedger>();
                ledger.insert(aid, tid, OathKind::FidelityVow, day, None);
                ledger.insert(tid, aid, OathKind::FidelityVow, day, None);
            }
            if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
                cult.heart_demon = cult.heart_demon.saturating_sub(15);
            }
            if has_memory(world, target) {
                remember(world, target, actor, "swore Heart-Blood Fidelity", 25, false);
            }
            if let Some(entry) = world.resource_mut::<ObsessionLedger>().0.get_mut(&tid)
                && entry.target == aid
            {
                entry.concealment = entry.concealment.saturating_add(10).min(95);
            }
        }
    }

    push_log_seen(
        world,
        &[actor, target],
        format!("Crimson qi binds a {} between you and {tname}: \"{}\"", kind.label(), kind.clause_summary()),
    );
    Ok(())
}

/// Only direct violence ("by one's own hand") breaks `NonAggression` / `SpareOnSurrender`.
/// Environmental hazards, traps, or Heavenly Tribulation lightning do NOT trigger oath backlash.
pub fn check_direct_harm_oath_violation(world: &mut World, attacker: Entity, victim: Entity) {
    let (Some(aid), Some(vid)) = (world.get::<StableId>(attacker).map(|s| s.0), world.get::<StableId>(victim).map(|s| s.0)) else {
        return;
    };
    let day = cur_day(world);
    let violated: Vec<(u64, OathKind)> = world
        .resource::<OathLedger>()
        .oaths
        .iter()
        .filter(|o| {
            o.swearer == aid
                && o.counterparty == vid
                && o.is_active(day)
                && matches!(o.kind, OathKind::NonAggression | OathKind::SpareOnSurrender)
        })
        .map(|o| (o.id, o.kind))
        .collect();
    if let Some((_, kind)) = violated.first().copied() {
        let ids: Vec<u64> = violated.into_iter().map(|(id, _)| id).collect();
        trigger_oath_backlash(world, attacker, victim, &ids, kind);
    }
}

pub fn check_threaten_oath_violation(world: &mut World, actor: Entity, target: Entity) {
    let (Some(aid), Some(tid)) = (world.get::<StableId>(actor).map(|s| s.0), world.get::<StableId>(target).map(|s| s.0)) else {
        return;
    };
    let day = cur_day(world);
    let violated: Vec<(u64, OathKind)> = world
        .resource::<OathLedger>()
        .oaths
        .iter()
        .filter(|o| {
            o.swearer == aid
                && o.counterparty == tid
                && o.is_active(day)
                && matches!(o.kind, OathKind::NonAggression | OathKind::SpareOnSurrender | OathKind::BloodTradePact)
        })
        .map(|o| (o.id, o.kind))
        .collect();
    if let Some((_, kind)) = violated.first().copied() {
        let ids: Vec<u64> = violated.into_iter().map(|(id, _)| id).collect();
        trigger_oath_backlash(world, actor, target, &ids, kind);
    }
}

pub fn check_romance_oath_violation(world: &mut World, actor: Entity, new_target: Entity) {
    let (Some(aid), Some(nid)) = (world.get::<StableId>(actor).map(|s| s.0), world.get::<StableId>(new_target).map(|s| s.0)) else {
        return;
    };
    let day = cur_day(world);
    let violated: Option<(u64, u64)> = world
        .resource::<OathLedger>()
        .oaths
        .iter()
        .find(|o| o.swearer == aid && o.kind == OathKind::FidelityVow && o.counterparty != nid && o.is_active(day))
        .map(|o| (o.id, o.counterparty));
    if let Some((oath_id, partner_sid)) = violated {
        let partner = world
            .resource::<crate::social::StableIndex>()
            .get(StableId(partner_sid))
            .unwrap_or(new_target);
        trigger_oath_backlash(world, actor, partner, &[oath_id], OathKind::FidelityVow);
    }
}

fn trigger_oath_backlash(world: &mut World, breaker: Entity, counterparty: Entity, oath_ids: &[u64], kind: OathKind) {
    let b_sid = world.get::<StableId>(breaker).map(|s| s.0);
    let c_sid = world.get::<StableId>(counterparty).map(|s| s.0);
    {
        let mut ledger = world.resource_mut::<OathLedger>();
        for o in &mut ledger.oaths {
            let reciprocal = b_sid.is_some()
                && c_sid.is_some()
                && Some(o.swearer) == c_sid
                && Some(o.counterparty) == b_sid
                && o.kind == kind;
            if oath_ids.contains(&o.id) || reciprocal {
                o.broken = true;
            }
        }
    }
    crate::cultivation::add_heart_demon(world, breaker, 45, -25);
    let injured_part = crate::meridians::injure_random_meridian(world, breaker);
    let max_hp = world.get::<Health>(breaker).map_or(20, |h| h.max);
    let dmg = (max_hp * 35 / 100).max(8);
    if let Some(pos) = world.get::<GridPos>(breaker).copied() {
        place_surface(world, pos, SurfaceKind::Fire, Some(2));
    }
    world
        .resource_mut::<EventQueue>()
        .push(SimEvent::Damage { target: breaker, source: None, amount: dmg });
    if world.get_entity(counterparty).is_ok() {
        if has_memory(world, counterparty) {
            remember(world, counterparty, breaker, "shattered a sacred Heart-Demon Oath", -60, false);
        }
        if world.get::<DirectPlayerControl>(breaker).is_some()
            && let Some(fac) = world.get::<Faction>(counterparty).map(|f| f.0.clone())
        {
            add_reputation(world, &fac, -20);
        }
    }
    let (bname, is_player) = label(world, breaker);
    let mer_note = injured_part.map_or_else(String::new, |(p, c)| format!(" Your {p} turns {}!", c.label()));
    let msg = if is_player {
        format!("CRACK! Heart-Demon Oath thunder strikes you for {dmg} damage upon breaking your {} (+45 heart demon)!{mer_note}", kind.label())
    } else {
        format!("Crimson oath-thunder strikes {} (-{dmg} HP) for breaking {}!", capitalize(&bname), kind.label())
    };
    push_log_seen(world, &[breaker], msg);
}

// ---------------------------------------------------------------------------
// 2. Yandere Obsession, Concealment, Stalking & Climaxes
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObsessionResolution {
    RideOrDie,
    Tempered,
    SecludedFury,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObsessionEntry {
    pub holder: u64,
    pub target: u64,
    pub obsession: u8,
    pub concealment: u8,
    #[serde(default)]
    pub mask_slipped: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stolen_keepsakes: Vec<String>,
    #[serde(default)]
    pub last_event_day: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolution: Option<ObsessionResolution>,
}

#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ObsessionLedger(pub BTreeMap<u64, ObsessionEntry>);

pub fn concealment_of(world: &World, person: Entity) -> u8 {
    let trait_sum: u32 = crate::interact::traits_of(world, person).iter().map(|t| t.concealment as u32).sum();
    let entry_c = world
        .get::<StableId>(person)
        .and_then(|s| world.resource::<ObsessionLedger>().0.get(&s.0))
        .map_or(0, |e| e.concealment as u32);
    trait_sum.max(entry_c).clamp(0, 95) as u8
}

pub fn obsession_toward(world: &World, holder: Entity, target: Entity) -> Option<ObsessionEntry> {
    let (Some(hid), Some(tid)) = (world.get::<StableId>(holder).map(|s| s.0), world.get::<StableId>(target).map(|s| s.0)) else {
        return None;
    };
    world
        .resource::<ObsessionLedger>()
        .0
        .get(&hid)
        .filter(|e| e.target == tid)
        .cloned()
}

pub fn is_ride_or_die_for(world: &World, holder: Entity, target: Entity) -> bool {
    obsession_toward(world, holder, target).is_some_and(|e| e.resolution == Some(ObsessionResolution::RideOrDie))
}

fn obsession_predisposed(world: &World, holder: Entity) -> Option<(u8, u8)> {
    let traits = crate::interact::traits_of(world, holder);
    if traits.iter().any(|t| matches!(t.id.as_str(), "fickle" | "aloof")) {
        return None;
    }
    let tendency: u32 = traits.iter().map(|t| t.obsession_tendency as u32).sum();
    let conceal = traits.iter().map(|t| t.concealment as u32).sum::<u32>().min(95) as u8;
    if tendency > 0 {
        return Some((tendency.min(100) as u8, conceal));
    }
    let hid = world.get::<StableId>(holder).map_or(0, |s| s.0);
    let seed = world.resource::<crate::rng::WorldSeed>().0;
    let roll = splitmix64(seed ^ hid.wrapping_mul(0xD1B5_4A32_D192_ED03)) % 100;
    (roll < 14).then_some((20, conceal.max(30)))
}

pub fn nudge_obsession(world: &mut World, holder: Entity, target: Entity, delta: i32, jealousy_shock: bool) {
    if holder == target || delta == 0 || crate::family::compatibility(world, target, holder).is_err() {
        return;
    }
    let (Some(hid), Some(tid)) = (world.get::<StableId>(holder).map(|s| s.0), world.get::<StableId>(target).map(|s| s.0)) else {
        return;
    };
    let existing = world.resource::<ObsessionLedger>().0.get(&hid).cloned();
    let (start_obs, start_conc) = match existing {
        Some(ref e) if e.target != tid || e.resolution == Some(ObsessionResolution::Tempered) => return,
        Some(ref e) => (e.obsession, e.concealment),
        None => {
            let Some((tendency, conc)) = obsession_predisposed(world, holder) else { return };
            (tendency / 3, conc)
        }
    };
    let new_obs = (start_obs as i32 + delta).clamp(0, 100) as u8;
    let new_conc = if jealousy_shock { start_conc.saturating_sub(15) } else { start_conc };
    let mut slipped = existing.as_ref().is_some_and(|e| e.mask_slipped);
    if !slipped && new_obs > new_conc.saturating_add(20) {
        slipped = true;
    }
    {
        let mut ledger = world.resource_mut::<ObsessionLedger>();
        let entry = ledger.0.entry(hid).or_insert(ObsessionEntry {
            holder: hid,
            target: tid,
            obsession: start_obs,
            concealment: start_conc,
            mask_slipped: false,
            stolen_keepsakes: Vec::new(),
            last_event_day: 0,
            resolution: None,
        });
        entry.obsession = new_obs;
        entry.concealment = new_conc;
        entry.mask_slipped = entry.mask_slipped || slipped;
    }
    if slipped && world.get::<DirectPlayerControl>(target).is_some() {
        reveal_to_player(world, holder, KNOW_INNER_HEART);
    }
}

/// If `speaker` holds unresolved obsession toward `listener`, returns eerie dialogue topic & whether unmasked.
pub fn dialogue_bleed_topic(world: &mut World, speaker: Entity, listener: Entity) -> Option<&'static str> {
    let mut entry = obsession_toward(world, speaker, listener)?;
    if entry.resolution == Some(ObsessionResolution::Tempered) || entry.obsession < 30 {
        return None;
    }
    if entry.obsession >= 65 && (entry.mask_slipped || entry.obsession > entry.concealment.saturating_add(15)) {
        entry.mask_slipped = true;
        world.resource_mut::<ObsessionLedger>().0.insert(entry.holder, entry);
        if world.get::<DirectPlayerControl>(listener).is_some() {
            reveal_to_player(world, speaker, KNOW_INNER_HEART);
        }
        Some("yandere_unmasked")
    } else if entry.obsession > entry.concealment / 2 {
        Some("yandere_subtle")
    } else {
        None
    }
}

/// For `NeutralAi`: returns target position when an unresolved obsessive stalks at range `3..=4`.
pub fn stalking_target_pos(world: &World, holder: Entity) -> Option<GridPos> {
    let hid = world.get::<StableId>(holder)?.0;
    let entry = world.resource::<ObsessionLedger>().0.get(&hid)?;
    if entry.obsession < 35 || matches!(entry.resolution, Some(ObsessionResolution::Tempered | ObsessionResolution::RideOrDie)) {
        return None;
    }
    let target = world.resource::<crate::social::StableIndex>().get(StableId(entry.target))?;
    if world.get::<Dead>(target).is_some() {
        return None;
    }
    world.get::<GridPos>(target).copied()
}

/// Returns live `NeutralAi` stalkers on the current floor who shadow `traveller` between stairs.
pub fn cross_floor_stalkers(world: &mut World, traveller: Entity) -> Vec<Entity> {
    let Some(tid) = world.get::<StableId>(traveller).map(|s| s.0) else { return Vec::new() };
    let ledger = &world.resource::<ObsessionLedger>().0;
    let idx = world.resource::<crate::social::StableIndex>();
    ledger
        .values()
        .filter(|e| {
            e.target == tid
                && e.obsession >= 55
                && !matches!(e.resolution, Some(ObsessionResolution::Tempered | ObsessionResolution::RideOrDie))
        })
        .filter_map(|e| idx.get(StableId(e.holder)))
        .filter(|e| {
            world.get::<Dead>(*e).is_none()
                && world.get::<NeutralAi>(*e).is_some()
                && world.get::<Companion>(*e).is_none()
        })
        .collect()
}

/// Trigger jealousy spikes and shadow sabotage among nearby obsessive admirers when courting a rival.
pub fn handle_jealousy_obsession(world: &mut World, actor: Entity, rival: Entity) {
    let (Some(aid), Some(rid), Some(apos)) = (
        world.get::<StableId>(actor).map(|s| s.0),
        world.get::<StableId>(rival).map(|s| s.0),
        world.get::<GridPos>(actor).copied(),
    ) else {
        return;
    };
    let watchers: Vec<Entity> = {
        let mut q = world.query_filtered::<(Entity, &StableId, &GridPos), Without<Dead>>();
        let ledger = &world.resource::<ObsessionLedger>().0;
        q.iter(world)
            .filter_map(|(e, sid, pos)| {
                if e == actor || e == rival || pos.chebyshev(apos) > 10 {
                    return None;
                }
                let entry = ledger.get(&sid.0)?;
                (entry.target == aid && entry.obsession >= 25 && entry.resolution != Some(ObsessionResolution::Tempered))
                    .then_some(e)
            })
            .collect()
    };
    for watcher in watchers {
        nudge_obsession(world, watcher, actor, 25, true);
        let wid = world.get::<StableId>(watcher).map_or(0, |s| s.0);
        note_names(world, &[watcher, rival]);
        world.resource_mut::<SocialGraph>().bond(StableId(wid), StableId(rid), Bond::Rival);
        let entry = obsession_toward(world, watcher, actor);
        let (wname, _) = label(world, watcher);
        let (rname, _) = label(world, rival);
        let (aname, _) = label(world, actor);
        if entry.is_some_and(|e| e.obsession >= 75) {
            if let Some(ledger_entry) = world.resource_mut::<ObsessionLedger>().0.get_mut(&wid) {
                ledger_entry.mask_slipped = true;
            }
            if world.get::<DirectPlayerControl>(actor).is_some() {
                reveal_to_player(world, watcher, KNOW_INNER_HEART);
            }
            let _ = crate::meridians::injure_random_meridian(world, rival);
            world.resource_mut::<EventQueue>().push(SimEvent::Damage {
                target: rival,
                source: Some(watcher),
                amount: 6,
            });
            push_log_seen(
                world,
                &[actor, watcher, rival],
                format!("{} lunges from the shadows and strikes {rname}'s meridians: \"Don't stand near {aname}!\"", capitalize(&wname)),
            );
        } else {
            push_log_seen(world, &[watcher], format!("{}'s smile freezes as they watch you with {rname}...", capitalize(&wname)));
        }
    }
}

pub fn embrace_devotion(world: &mut World, actor: Entity, target: Entity) -> Result<(), String> {
    if !alive_adjacent(world, actor, target) {
        return Err("They must stand beside you.".to_string());
    }
    let Some(entry) = obsession_toward(world, target, actor) else {
        return Err("They hold no consuming obsession toward you.".to_string());
    };
    if entry.obsession < 40 {
        return Err("Their feelings have not reached obsessive devotion.".to_string());
    }
    if let Some(e) = world.resource_mut::<ObsessionLedger>().0.get_mut(&entry.holder) {
        e.resolution = Some(ObsessionResolution::RideOrDie);
        e.mask_slipped = true;
    }
    if world.get::<DirectPlayerControl>(actor).is_some() {
        reveal_to_player(world, target, KNOW_INNER_HEART);
    }
    if let (Some(aid), Some(tid)) = (world.get::<StableId>(actor).copied(), world.get::<StableId>(target).copied()) {
        note_names(world, &[actor, target]);
        let mut graph = world.resource_mut::<SocialGraph>();
        if !graph.get(aid, tid).is_some_and(|r| r.bonds.contains(&Bond::Spouse)) {
            graph.bond(aid, tid, Bond::Partner);
        }
        let faction = world.get::<Faction>(actor).cloned();
        let mut ent = world.entity_mut(target);
        ent.remove::<(NeutralAi, Home, HostileAi)>().insert(Companion { leader: aid.0 });
        if let Some(f) = faction {
            ent.insert(f);
        }
    }
    let (tname, _) = label(world, target);
    push_log_seen(
        world,
        &[actor, target],
        format!("You clasp {tname}'s trembling hands. Their eyes burn with unshakeable Ride-or-Die devotion!"),
    );
    Ok(())
}

pub fn rebuke_obsession(world: &mut World, actor: Entity, target: Entity) -> Result<(), String> {
    if !alive_adjacent(world, actor, target) {
        return Err("They must stand beside you.".to_string());
    }
    let Some(entry) = obsession_toward(world, target, actor) else {
        return Err("They harbor no hidden obsession toward you.".to_string());
    };
    if entry.obsession < 40 {
        return Err("There is no obsession severe enough to confront.".to_string());
    }
    let reg_order = {
        let reg = world.resource::<ContentRegistry>();
        world
            .get::<Cultivation>(actor)
            .and_then(|c| reg.realms.get(&c.realm))
            .map_or(0, |r| r.order as i32)
    };
    let soul = world.get::<ThreePaths>(actor).map_or(0, |p| p.soul_stage as i32);
    let tongue = crate::skills::skill_level(world, actor, crate::skills::SkillId::SilverTongue) as i32;
    let will_score = reg_order * 10 + soul * 10 + tongue * 6;
    let (tname, _) = label(world, target);

    if entry.obsession < 80 || will_score >= entry.obsession as i32 {
        if let Some(e) = world.resource_mut::<ObsessionLedger>().0.get_mut(&entry.holder) {
            e.obsession = e.obsession.saturating_sub(40);
            e.resolution = Some(ObsessionResolution::Tempered);
            e.mask_slipped = true;
        }
        push_log_seen(
            world,
            &[actor, target],
            format!("Your calm Dao heart sobers {tname}; their possessive haze recedes cleanly."),
        );
    } else {
        if let Some(e) = world.resource_mut::<ObsessionLedger>().0.get_mut(&entry.holder) {
            e.resolution = Some(ObsessionResolution::SecludedFury);
            e.mask_slipped = true;
        }
        if world.get::<DirectPlayerControl>(actor).is_some() {
            reveal_to_player(world, target, KNOW_INNER_HEART);
        }
        if world.resource::<ContentRegistry>().formations.contains_key("secluded_love_cage_array") {
            let anchor = world.get::<GridPos>(actor).copied().unwrap_or_default();
            let mut next = world.resource_mut::<crate::sim::NextStableId>();
            next.0 += 1;
            let sid = StableId(next.0);
            world.spawn((
                sid,
                anchor,
                DisplayName("Red-Thread Seclusion Array".to_string()),
                Appearance { glyph: '^', palette_index: 26, sprite: Some("formation_flag".to_string()) },
                PlacedFormation {
                    def_id: "secluded_love_cage_array".to_string(),
                    owner_id: entry.holder,
                    charges: 3,
                    spirit_stones: 0,
                    siphon_qi: false,
                    ancient_seal: false,
                },
            ));
        }
        world.entity_mut(target).remove::<(NeutralAi, Companion)>().insert(HostileAi);
        push_log_seen(
            world,
            &[actor, target],
            format!("{tname} snaps: \"If you won't stay willingly, I'll seal this ground in crimson threads so you never leave!\""),
        );
    }
    Ok(())
}

/// Returns true and spends 1 barrier layer if a `SealingCage` formation stops `actor` from leaving its radius.
pub fn blocks_sealing_cage(world: &mut World, actor: Entity, from: GridPos, to: GridPos) -> bool {
    let actor_id = world.get::<StableId>(actor).map_or(0, |s| s.0);
    let raw_cages: Vec<(Entity, GridPos, String, u64, u8)> = {
        let mut q = world.query::<(Entity, &GridPos, &PlacedFormation)>();
        q.iter(world)
            .map(|(e, fpos, pf)| (e, *fpos, pf.def_id.clone(), pf.owner_id, pf.charges))
            .collect()
    };
    let cages: Vec<(Entity, GridPos, i32)> = {
        let reg = world.resource::<ContentRegistry>();
        raw_cages
            .into_iter()
            .filter_map(|(e, fpos, def_id, owner_id, charges)| {
                let def = reg.formations.get(&def_id)?;
                if def.kind != FormationKind::SealingCage || owner_id == actor_id || charges == 0 {
                    return None;
                }
                (from.chebyshev(fpos) <= def.radius && to.chebyshev(fpos) > def.radius)
                    .then_some((e, fpos, def.radius))
            })
            .collect()
    };
    let Some((cage_e, ..)) = cages.first().copied() else {
        return false;
    };
    let remaining = if let Some(mut pf) = world.get_mut::<PlacedFormation>(cage_e) {
        pf.charges = pf.charges.saturating_sub(1);
        pf.charges
    } else {
        0
    };
    if remaining == 0
        && let Ok(ent) = world.get_entity_mut(cage_e)
    {
        ent.despawn();
    }
    push_log_seen(
        world,
        &[actor],
        format!("Crimson barrier threads block your escape! ({remaining} layer(s) remaining)"),
    );
    true
}

/// System-friendly helper checking whether `SealingCage` blocks stepping `from -> to`. Returns remaining charges if blocked.
pub fn check_sealing_cage_step(
    actor_id: u64,
    from: GridPos,
    to: GridPos,
    reg: &ContentRegistry,
    cages: &mut Query<(Entity, &GridPos, &mut PlacedFormation)>,
    commands: &mut Commands,
) -> Option<u8> {
    for (e, fpos, mut pf) in cages.iter_mut() {
        let Some(def) = reg.formations.get(&pf.def_id) else { continue };
        if def.kind != FormationKind::SealingCage || pf.owner_id == actor_id || pf.charges == 0 {
            continue;
        }
        if from.chebyshev(*fpos) <= def.radius && to.chebyshev(*fpos) > def.radius {
            pf.charges = pf.charges.saturating_sub(1);
            let rem = pf.charges;
            if rem == 0 {
                commands.entity(e).despawn();
            }
            return Some(rem);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// 3. Personal Disciples (1..=3) & Ancestral Spirit Tablets
// ---------------------------------------------------------------------------

pub fn count_personal_disciples(world: &World, master: Entity) -> usize {
    let Some(mid) = world.get::<StableId>(master).map(|s| s.0) else { return 0 };
    let idx = world.resource::<crate::social::StableIndex>();
    world
        .resource::<SocialGraph>()
        .relations
        .get(&mid)
        .map_or(0, |rels| {
            rels.iter()
                .filter(|(other, r)| {
                    r.bonds.contains(&Bond::Disciple)
                        && idx.get(StableId(**other)).is_some_and(|e| {
                            world.get::<Dead>(e).is_none() && world.get::<crate::sect::ColonistAi>(e).is_none()
                        })
                })
                .count()
        })
}

pub fn is_personal_disciple(world: &World, master: Entity, target: Entity) -> bool {
    let (Some(mid), Some(tid)) = (world.get::<StableId>(master).copied(), world.get::<StableId>(target).copied()) else {
        return false;
    };
    world
        .resource::<SocialGraph>()
        .get(mid, tid)
        .is_some_and(|r| r.bonds.contains(&Bond::Disciple))
}

pub fn impart_dao(world: &mut World, master: Entity, disciple: Entity) -> Result<(), String> {
    if !alive_adjacent(world, master, disciple) {
        return Err("Your disciple must stand beside you to receive Dao transmission.".to_string());
    }
    if !is_personal_disciple(world, master, disciple) {
        return Err("Only an accepted inner disciple can receive direct Dao impartation.".to_string());
    }
    let reg = world.resource::<ContentRegistry>().clone();
    let m_order = world
        .get::<Cultivation>(master)
        .and_then(|c| reg.realms.get(&c.realm))
        .map_or(0, |r| r.order);
    let d_order = world
        .get::<Cultivation>(disciple)
        .and_then(|c| reg.realms.get(&c.realm))
        .map_or(0, |r| r.order);
    if m_order < d_order {
        return Err("Your realm must not sit below your disciple's to guide them.".to_string());
    }
    let day = cur_day(world);
    if world.get::<Cultivation>(disciple).is_some_and(|c| c.last_train_day == day && day > 0) {
        return Err("Your disciple is still digesting today's Dao transmission.".to_string());
    }
    if let Some(qi) = world.get::<Qi>(master)
        && qi.current < 5
    {
        return Err(format!("Need at least 5 qi to transmit Dao essence ({}/5).", qi.current));
    }
    if let Some(mut qi) = world.get_mut::<Qi>(master) {
        qi.current -= 5;
    }

    // Upgrade disciple's method if master walks a higher-cap scripture.
    let m_method = world.get::<Cultivation>(master).and_then(|c| c.method.clone());
    let mut method_note = None;
    if let Some(mm) = m_method
        && let Some(mdef) = reg.methods.get(&mm)
        && let Some(d_cult) = world.get::<Cultivation>(disciple)
    {
        let m_cap = reg.realms.get(&mdef.max_realm).map_or(0, |r| r.order);
        let d_cap = d_cult
            .method
            .as_ref()
            .and_then(|id| reg.methods.get(id))
            .and_then(|d| reg.realms.get(&d.max_realm))
            .map_or(0, |r| r.order);
        if m_cap > d_cap && d_cult.method.as_ref() != Some(&mm) {
            if let Some(mut dc) = world.get_mut::<Cultivation>(disciple) {
                dc.method = Some(mm);
            }
            method_note = Some(mdef.name.clone());
        }
    }

    // Pass 1 unknown technique from Master that disciple qualifies for.
    let mut tech_note = None;
    let m_techs = world.get::<Techniques>(master).map(|t| t.0.clone()).unwrap_or_default();
    let d_techs = world.get::<Techniques>(disciple).map(|t| t.0.clone()).unwrap_or_default();
    if let Some(tid) = m_techs.into_iter().find(|id| {
        !d_techs.contains(id)
            && reg
                .techniques
                .get(id)
                .and_then(|d| d.min_realm.as_ref())
                .and_then(|r| reg.realms.get(r))
                .is_none_or(|r| r.order <= d_order)
    }) {
        match world.get_mut::<Techniques>(disciple) {
            Some(mut t) => t.0.push(tid.clone()),
            None => {
                world.entity_mut(disciple).insert(Techniques(vec![tid.clone()]));
            }
        }
        tech_note = reg.techniques.get(&tid).map(|d| d.name.clone());
    }

    let gain = 25 + m_order * 15;
    if let Some(mut dc) = world.get_mut::<Cultivation>(disciple) {
        dc.last_train_day = day.max(1);
        dc.breakthrough_aid += 20;
    }
    if crate::cultivation::can_progress(world, disciple) {
        crate::cultivation::add_progress(world, disciple, gain);
    }

    // If disciple reached peak stage bottleneck, guide their breakthrough now!
    let at_peak = world.get::<Cultivation>(disciple).is_some_and(|c| {
        reg.realms
            .get(&c.realm)
            .is_some_and(|r| c.stage >= r.last_stage() && c.progress >= r.progress_per_stage)
    });
    let old_realm = world.get::<Cultivation>(disciple).map(|c| c.realm.clone());
    if at_peak {
        if let Some(mut q) = world.get_mut::<Qi>(disciple) {
            q.current = q.max;
        }
        crate::cultivation::handle_breakthrough(world, disciple);
    }
    let broke_through = world.get::<Cultivation>(disciple).is_some_and(|c| Some(&c.realm) != old_realm.as_ref());

    // Mutual master reward.
    crate::cultivation::gain_soul_exp(world, master, 6);
    if let Some(mut cult) = world.get_mut::<Cultivation>(master) {
        cult.heart_demon = cult.heart_demon.saturating_sub(5);
        if broke_through {
            cult.karma += 3;
        }
    }
    if broke_through {
        world.resource_mut::<crate::family::ClanState>().reputation += 15;
        if crate::cultivation::can_progress(world, master) {
            crate::cultivation::add_progress(world, master, 15 + m_order * 10);
        }
    }
    let (dname, _) = label(world, disciple);
    let mut extras = Vec::new();
    if let Some(m) = method_note {
        extras.push(format!("passed {m}"));
    }
    if let Some(t) = tech_note {
        extras.push(format!("taught {t}"));
    }
    if broke_through {
        extras.push("guided breakthrough!".to_string());
    }
    let extra = if extras.is_empty() { String::new() } else { format!(" ({})", extras.join(", ")) };
    push_log_seen(
        world,
        &[master, disciple],
        format!("You impart Dao essence into {dname} (+{gain} disciple progress, +20% breakthrough aid){extra}."),
    );
    Ok(())
}

/// Record a fallen bonded Master, Parent, Spouse, or Sworn Sibling so they can be enshrined in a Spirit Tablet.
pub fn record_fallen_elder_ancestor(world: &mut World, entity: Entity) {
    let Some(sid) = world.get::<StableId>(entity).map(|s| s.0) else { return };
    if world.resource::<crate::family::ClanState>().ancestors.iter().any(|a| a.id == sid) {
        return;
    }
    let has_bond_with_player = {
        let mut q = world.query_filtered::<&StableId, With<DirectPlayerControl>>();
        let pid = q.iter(world).next().map(|s| s.0);
        pid.and_then(|p| world.resource::<SocialGraph>().get(StableId(p), StableId(sid)))
            .is_some_and(|r| {
                r.bonds
                    .iter()
                    .any(|b| matches!(b, Bond::Master | Bond::Parent | Bond::Spouse | Bond::SwornSibling))
            })
    };
    if !has_bond_with_player {
        return;
    }
    let name = world
        .get::<DisplayName>(entity)
        .map_or_else(|| "Venerable Elder".to_string(), |n| n.0.clone());
    let realm = world
        .get::<Cultivation>(entity)
        .and_then(|c| world.resource::<ContentRegistry>().realms.get(&c.realm))
        .map_or_else(|| "Qi Condensation".to_string(), |r| r.name.clone());
    let age = world.get::<Persona>(entity).map_or(60, |p| p.age);
    world.resource_mut::<crate::family::ClanState>().ancestors.push(crate::family::AncestorEntry {
        id: sid,
        name,
        realm,
        age,
        cause: "Fell on the Dao path (enshrineable)".to_string(),
        epithet: String::new(),
    });
}

pub fn enshrine_spirit_tablet(world: &mut World, actor: Entity) -> Result<String, String> {
    let pos = world.get::<GridPos>(actor).copied().ok_or("Cannot enshrine here.")?;
    let existing_ids: BTreeSet<u64> = {
        let mut q = world.query::<&SpiritTablet>();
        q.iter(world).map(|t| t.ancestor_id).collect()
    };
    let reg = world.resource::<ContentRegistry>().clone();
    let best = world
        .resource::<crate::family::ClanState>()
        .ancestors
        .iter()
        .filter(|a| !existing_ids.contains(&a.id))
        .max_by_key(|a| {
            reg.realms
                .values()
                .find(|r| r.name == a.realm || r.id == a.realm)
                .map_or(0, |r| r.order)
        })
        .cloned();
    let (anc_id, anc_name, anc_realm, order) = match best {
        Some(a) => {
            let ord = reg
                .realms
                .values()
                .find(|r| r.name == a.realm || r.id == a.realm)
                .map_or(1, |r| r.order.max(1));
            (a.id, a.name, a.realm, ord)
        }
        None => (0, "Patriarch Cangxuan".to_string(), "Core Formation".to_string(), 4),
    };
    let sid = {
        let mut next = world.resource_mut::<crate::sim::NextStableId>();
        next.0 += 1;
        StableId(next.0)
    };
    world.spawn((
        sid,
        pos,
        DisplayName(format!("Spirit Tablet of {anc_name}")),
        Appearance { glyph: 'T', palette_index: 29, sprite: Some("ancestral_spirit_tablet".to_string()) },
        SpiritTablet {
            ancestor_id: anc_id,
            ancestor_name: anc_name.clone(),
            ancestor_realm: anc_realm,
            realm_order: order,
            incense_turns: 40,
            last_counsel_day: 0,
        },
    ));
    Ok(anc_name)
}

pub fn offer_incense(world: &mut World, actor: Entity, tablet: Entity) -> Result<(), String> {
    if world.get_entity(tablet).is_err() {
        return Err("That tablet is no longer here.".to_string());
    }
    let (Some(apos), Some(tpos)) = (world.get::<GridPos>(actor).copied(), world.get::<GridPos>(tablet).copied()) else {
        return Err("Too far from the tablet.".to_string());
    };
    if apos.chebyshev(tpos) > 1 {
        return Err("Step beside the Spirit Tablet to offer incense.".to_string());
    }
    let Some(mut tab) = world.get::<SpiritTablet>(tablet).cloned() else {
        return Err("That is not an ancestral Spirit Tablet.".to_string());
    };

    // Consume 1 carried soul_cleansing_incense (+120 turns) or 20 copper from Wallet (+80 turns).
    let incense_item = world.get::<Inventory>(actor).and_then(|inv| {
        inv.items
            .iter()
            .copied()
            .find(|e| world.get::<ItemKind>(*e).is_some_and(|k| k.0 == "soul_cleansing_incense"))
    });
    let added_turns = if let Some(item_e) = incense_item {
        if let Some(mut inv) = world.get_mut::<Inventory>(actor) {
            inv.items.retain(|e| *e != item_e);
        }
        if let Ok(ent) = world.get_entity_mut(item_e) {
            ent.despawn();
        }
        crate::skills::activate_tea_incense_buff(world, actor, 120);
        crate::skills::grant_inspiration(world, actor, 120);
        crate::skills::practice(world, actor, crate::skills::SkillId::ShrineFaith, 4);
        120
    } else if world.get_mut::<Wallet>(actor).is_some_and(|mut w| w.pay_copper_value(20)) {
        crate::skills::grant_inspiration(world, actor, 80);
        crate::skills::practice(world, actor, crate::skills::SkillId::ShrineFaith, 3);
        80
    } else {
        return Err("Carry Soul-Cleansing Incense or at least 20c worth of spirit offerings.".to_string());
    };

    tab.incense_turns = tab.incense_turns.saturating_add(added_turns);
    let day = cur_day(world);
    let do_counsel = tab.last_counsel_day != day.max(1);
    if do_counsel {
        tab.last_counsel_day = day.max(1);
    }
    let anc_name = tab.ancestor_name.clone();
    let order = tab.realm_order.max(1);
    if let Some(mut real_tab) = world.get_mut::<SpiritTablet>(tablet) {
        *real_tab = tab;
    }

    let mut notes = vec![format!("+{added_turns} incense guard turns")];
    if do_counsel {
        let prog = 12 + order * 8;
        if crate::cultivation::can_progress(world, actor) {
            crate::cultivation::add_progress(world, actor, prog);
            notes.push(format!("+{prog} Dao insight"));
        }
        crate::cultivation::gain_soul_exp(world, actor, 8);
        if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
            cult.heart_demon = cult.heart_demon.saturating_sub(15);
        }
        // V2.9 Cross-World Ancestral Incense Blessings & Celestial Altar Smuggling!
        let smuggled_drop = {
            let mut imm = world.resource_mut::<crate::immortal::ImmortalState>();
            if imm.smuggled_altar_blessings > 0 {
                imm.smuggled_altar_blessings -= 1;
                true
            } else {
                false
            }
        };
        let has_ascended_kin = world
            .resource::<crate::family::ClanState>()
            .ancestors
            .iter()
            .any(|a| a.realm.contains("Immortal") || a.cause.contains("Ascended"));
        if smuggled_drop {
            if let Some(mut w) = world.get_mut::<Wallet>(actor) {
                w.add(CurrencyKind::HighSpiritStone, 1);
            }
            if let Some(mut q) = world.get_mut::<Qi>(actor) {
                q.current = q.max;
            }
            if let Some(mut c) = world.get_mut::<Cultivation>(actor) {
                c.breakthrough_aid += 25;
            }
            notes.push("CELESTIAL ALTAR DROP (+1 High Spirit Stone, +25% breakthrough aid)".to_string());
        } else if has_ascended_kin && world.resource_mut::<crate::rng::SimRng>().chance(50) {
            if let Some(mut w) = world.get_mut::<Wallet>(actor) {
                w.add(CurrencyKind::SpiritStone, 1);
            }
            if let Some(mut c) = world.get_mut::<Cultivation>(actor) {
                c.breakthrough_aid += 15;
            }
            world.resource_mut::<crate::immortal::ImmortalState>().tribulation_blessings += 1;
            notes.push("Ascended Ancestor's Blessing (+1S, +15% aid, +Tribulation Ward)".to_string());
        }
        // Ancestor counsel pierces concealed traits & obsession within 8 tiles!
        let suspects: Vec<(Entity, String)> = {
            let mut q = world.query_filtered::<(Entity, &GridPos), (With<Persona>, Without<Dead>)>();
            let list: Vec<(Entity, GridPos)> = q.iter(world).map(|(e, p)| (e, *p)).collect();
            let ledger = &world.resource::<ObsessionLedger>().0;
            list.into_iter()
                .filter(|(e, p)| *e != actor && p.chebyshev(apos) <= 8)
                .filter_map(|(e, _)| {
                    let conc = concealment_of(world, e);
                    let sid = world.get::<StableId>(e).map_or(0, |s| s.0);
                    let has_obs = ledger.get(&sid).is_some_and(|o| o.obsession >= 25);
                    (conc > 0 || has_obs).then(|| (e, label(world, e).0))
                })
                .collect()
        };
        for (sub_e, sname) in &suspects {
            if world.get::<DirectPlayerControl>(actor).is_some() {
                reveal_to_player(world, *sub_e, KNOW_INNER_HEART);
            }
            push_log_seen(
                world,
                &[actor],
                format!("{anc_name}'s spirit whispers: \"Beware {sname}, veiled intent lurks behind their smile.\""),
            );
        }
    }
    push_log_seen(
        world,
        &[actor],
        format!("Fragrant smoke curls from {anc_name}'s Spirit Tablet ({}).", notes.join(", ")),
    );
    crate::skills::trigger_fortuitous_encounter(world, actor, crate::skills::FortuitousTrigger::TabletDream);
    crate::persona_stats::grow_persona_stat(
        world,
        actor,
        crate::persona_stats::PersonaAttr::Fortune,
        1,
        "offering incense at an Ancestral Spirit Tablet",
    );
    Ok(())
}

/// Periodic world ticks for Ancestral Spirit Tablets (guard + remnant strikes) & yandere keepsake theft.
pub fn tick_obsession_and_tablets(world: &mut World) {
    let ticks = world.resource::<GameTime>().ticks;

    // 1. Spirit Tablets burn incense and fire remnant sword-qi against nearby hostiles.
    if ticks.is_multiple_of(2) {
        let tablets: Vec<(Entity, GridPos, String, u32, u32)> = {
            let mut q = world.query::<(Entity, &GridPos, &SpiritTablet)>();
            q.iter(world)
                .filter(|(_, _, t)| t.incense_turns > 0)
                .map(|(e, p, t)| (e, *p, t.ancestor_name.clone(), t.realm_order, t.incense_turns))
                .collect()
        };
        for (te, tpos, aname, order, turns) in tablets {
            let hostile: Option<Entity> = {
                let mut q = world.query_filtered::<(Entity, &GridPos), (With<HostileAi>, Without<Dead>)>();
                q.iter(world)
                    .filter(|(_, p)| p.chebyshev(tpos) <= 3)
                    .min_by_key(|(_, p)| p.chebyshev(tpos))
                    .map(|(e, _)| e)
            };
            let mut spent = 1u32;
            if turns >= 10
                && let Some(target) = hostile
            {
                let dmg = 4 + order.max(1) as i32 * 3;
                spent = 10;
                let (hname, _) = label(world, target);
                world
                    .resource_mut::<EventQueue>()
                    .push(SimEvent::Damage { target, source: None, amount: dmg });
                push_log_seen(
                    world,
                    &[te, target],
                    format!("{aname}'s Spirit Tablet flares and looses remnant sword-qi at {hname} ({dmg} dmg)!"),
                );
            }
            if let Some(mut tab) = world.get_mut::<SpiritTablet>(te) {
                tab.incense_turns = tab.incense_turns.saturating_sub(spent);
            }
        }
    }

    // 2. Keepsake theft attempt when an unresolved obsessive stalker shadows close by.
    if ticks.is_multiple_of(15) {
        let day = cur_day(world).max(1);
        let candidates: Vec<(u64, u64, u8)> = world
            .resource::<ObsessionLedger>()
            .0
            .values()
            .filter(|e| {
                e.obsession >= 50
                    && e.last_event_day < day
                    && !matches!(e.resolution, Some(ObsessionResolution::Tempered | ObsessionResolution::RideOrDie))
            })
            .map(|e| (e.holder, e.target, e.concealment))
            .collect();
        for (hid, tid, _) in candidates {
            let (Some(holder), Some(target)) = (
                world.resource::<crate::social::StableIndex>().get(StableId(hid)),
                world.resource::<crate::social::StableIndex>().get(StableId(tid)),
            ) else {
                continue;
            };
            let valid = world.get::<Dead>(holder).is_none()
                && world.get::<Dead>(target).is_none()
                && world.get::<NeutralAi>(holder).is_some()
                && world.get::<Companion>(holder).is_none()
                && matches!(
                    (world.get::<GridPos>(holder), world.get::<GridPos>(target)),
                    (Some(hp), Some(tp)) if hp.chebyshev(*tp) <= 3
                );
            if !valid {
                continue;
            }
            let conc = concealment_of(world, holder) as u32;
            let vig = crate::skills::skill_level(world, target, crate::skills::SkillId::DivineVigilance) as u32 * 14;
            let heirlooms = &world.resource::<crate::family::ClanState>().heirlooms;
            let reg = world.resource::<ContentRegistry>();
            let item_pick = world.get::<Inventory>(target).and_then(|inv| {
                inv.items.iter().copied().find(|&it| {
                    let is_heir = world.get::<StableId>(it).is_some_and(|s| heirlooms.contains(&s.0));
                    let def = world.get::<ItemKind>(it).and_then(|k| reg.items.get(&k.0));
                    !is_heir
                        && def.is_some_and(|d| {
                            d.value <= 45
                                && !matches!(d.category, crate::content::ItemCategory::Weapon | crate::content::ItemCategory::Armor)
                        })
                })
            });
            let Some(item_e) = item_pick else { continue };
            if let Some(entry) = world.resource_mut::<ObsessionLedger>().0.get_mut(&hid) {
                entry.last_event_day = day;
            }
            let (hname, _) = label(world, holder);
            if conc >= vig {
                let iname = crate::items::display_name(world, item_e);
                if let Some(mut tinv) = world.get_mut::<Inventory>(target) {
                    tinv.items.retain(|&x| x != item_e);
                }
                if let Some(mut hinv) = world.get_mut::<Inventory>(holder) {
                    hinv.items.push(item_e);
                }
                if let Some(entry) = world.resource_mut::<ObsessionLedger>().0.get_mut(&hid) {
                    entry.stolen_keepsakes.push(iname);
                }
            } else {
                if let Some(entry) = world.resource_mut::<ObsessionLedger>().0.get_mut(&hid) {
                    entry.mask_slipped = true;
                }
                if world.get::<DirectPlayerControl>(target).is_some() {
                    reveal_to_player(world, holder, KNOW_INNER_HEART);
                }
                push_log_seen(
                    world,
                    &[target, holder],
                    format!("You catch {hname} slipping a hand toward your pouch for a keepsake!"),
                );
            }
        }
    }
}

impl crate::sim::Simulation {
    /// Phase 7 (`E7`): Execute an intrusive crimson `[Heart-Demon Whisper]` choice during NPC dialogue.
    /// Available when `heart_demon >= 25` or the player has awakened their *Xinmo* Demon-Heart.
    pub fn dialogue_heart_demon_whisper(
        &mut self,
        npc_sid: u64,
        whisper_idx: u8,
    ) -> Result<(String, String), String> {
        self.dialogue_heart_demon_whisper_inner(npc_sid, whisper_idx, true)
    }

    pub(crate) fn dialogue_heart_demon_whisper_inner(
        &mut self,
        npc_sid: u64,
        whisper_idx: u8,
        record: bool,
    ) -> Result<(String, String), String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let hd = self.world().get::<Cultivation>(player).map_or(0, |c| c.heart_demon);
        let has_xinmo = self
            .world()
            .get_resource::<crate::ascension_paths::AscensionPathsState>()
            .is_some_and(|a| a.soul.soul_tier >= 3);
        if hd < 25 && !has_xinmo {
            return Err("Heart-Demon must reach 25+ before intrusive Xinmo whispers speak.".to_string());
        }
        let npc_e = self
            .world_mut()
            .query::<(Entity, &StableId)>()
            .iter(self.world())
            .find(|(_, s)| s.0 == npc_sid)
            .map(|(e, _)| e)
            .ok_or("NPC is no longer present.")?;
        let npc_name = self
            .world()
            .get::<DisplayName>(npc_e)
            .map_or_else(|| "Stranger".to_string(), |d| d.0.clone());

        let (player_line, reply) = match whisper_idx {
            0 => {
                // Intimidating dark threat: extort copper & gain Heart-Demon + Presence edge.
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper += 18;
                }
                crate::cultivation::add_heart_demon(self.world_mut(), player, 6, 0);
                remember(self.world_mut(), npc_e, player, "whispered chilling demonic threats", -18, true);
                (
                    "\"Your pulse trembles like dry paper. Empty your sleeve before my shadow speaks twice.\"".to_string(),
                    format!("{npc_name} recoils, eyes wide beneath the killing intent, and presses 18c into your palm with shaking fingers. (+6 Heart-Demon)"),
                )
            }
            _ => {
                // Seductive/manipulative probe: unveil hidden affinity & shake Sanity.
                reveal_to_player(self.world_mut(), npc_e, KNOW_INNER_HEART);
                crate::cultivation::add_heart_demon(self.world_mut(), player, 4, 0);
                if let Some(mut ps) = self.world_mut().get_mut::<crate::persona_stats::PersonaStats>(player) {
                    ps.sanity = ps.sanity.saturating_sub(5);
                }
                remember(self.world_mut(), npc_e, player, "peered through their hidden fears", 8, true);
                (
                    "\"Stop pretending. I can smell the greed and regret curled behind your smile.\"".to_string(),
                    format!("{npc_name} freezes mid-breath, their mask slips completely, exposing their Inner Heart! (+4 Heart-Demon, -5 Sanity)"),
                )
            }
        };
        if record {
            self.push_replay(crate::save::ReplayCommand::DialogueHeartDemonWhisper { npc_sid, whisper_idx });
        }
        crate::systems::push_log(self.world_mut(), format!("[Heart-Demon Whisper] {reply}"));
        Ok((player_line, reply))
    }
}
