//! Phase 21: Awakening the Sleeping Goldmine.
//! Orchestrates per-tick systemic wiring across martial medicine, custom Dao scriptures,
//! zither aura decay, destiny fate traits, bandit cowering, and oath loopholes.

use crate::components::*;
use crate::dao_creation::{ScriptureLaw, active_custom_method};
use crate::destiny::DestinyFate;
use crate::events::{EventQueue, SimEvent};
use crate::martial_medicine::MartialMedicineState;
use crate::natal_alchemy::NatalAlchemyState;
use crate::persona_stats::{adjust_hygiene, adjust_sanity};
use crate::rng::SimRng;
use crate::social::StableIndex;
use crate::systems::{GameTime, TICKS_PER_DAY, TimeOfDay, process_events, push_log, push_log_seen};
use bevy_ecs::prelude::*;

fn player_entity(world: &World) -> Option<Entity> {
    let mut found = None;
    for er in world.iter_entities() {
        if er.contains::<DirectPlayerControl>() && !er.contains::<Dead>() {
            found = Some(er.id());
            break;
        }
    }
    found
}

/// Master Phase 21 tick invoked at the end of `chaos::tick_chaos`.
pub fn tick_phase21_goldmine(world: &mut World) {
    tick_acupoint_states(world);
    tick_scripture_laws(world);
    tick_zither_aura(world);
    tick_destiny_fate(world);
    crate::tianji_scrolls::tick_bandit_cower(world);
    crate::oaths::tick_oath_loopholes(world);
    tick_phase22_shenanigans(world);
    tick_phase23_sandbox_physics(world);
    tick_phase24_celestial_and_species(world);
    let tick = world.get_resource::<GameTime>().map_or(0, |t| t.ticks);
    if tick > 0 && tick.is_multiple_of(20) {
        let in_settlement = world
            .get_resource::<crate::sim::ActiveBiome>()
            .and_then(|ab| world.get_resource::<crate::content::ContentRegistry>().and_then(|r| r.biomes.get(&ab.0)))
            .is_some_and(|b| b.kind == crate::content::BiomeKind::Settlement)
            && world.get_resource::<crate::dungeon::Dungeon>().is_some_and(|d| d.floor == 0);
        if in_settlement {
            let _ = crate::wacky_mini::maybe_trigger_organic_world_event(
                world,
                crate::wacky_mini::OrganicEventContext::SettlementStroll,
            );
        }
    }
}

/// Phase 24 periodic hooks: past-life Nemesis flashbacks & Sword Spirit Mohist panic.
pub fn tick_phase24_celestial_and_species(world: &mut World) {
    let tick = world.get_resource::<GameTime>().map_or(0, |t| t.ticks);
    if tick == 0 {
        return;
    }
    let Some(player) = player_entity(world) else {
        return;
    };
    let Some(ppos) = world.get::<crate::grid::GridPos>(player).copied() else {
        return;
    };

    if tick.is_multiple_of(10)
        && world
            .get_resource::<crate::diyu_celestial::CelestialDiyuState>()
            .is_some_and(|cd| cd.reincarnation_cycle >= 1 && cd.awakened_memory_pct >= 25)
    {
        let already_stunned = world
            .get_resource::<crate::diyu_celestial::CelestialDiyuState>()
            .map(|cd| cd.flashback_stunned_sids.clone())
            .unwrap_or_default();
        let shocked: Vec<(Entity, Option<u64>)> = world
            .iter_entities()
            .filter(|er| {
                let sid = er.get::<StableId>().map(|s| s.0);
                let not_yet = sid.is_none_or(|id| !already_stunned.contains(&id));
                er.id() != player
                    && er.get::<Dead>().is_none()
                    && er.contains::<HostileAi>()
                    && er.get::<crate::nemesis::NemesisMark>().is_some()
                    && er.get::<CombatStatus>().is_none_or(|cs| cs.stunned_turns == 0)
                    && er.get::<crate::grid::GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 5)
                    && not_yet
            })
            .map(|er| (er.id(), er.get::<StableId>().map(|s| s.0)))
            .collect();
        for (ne, nsid) in shocked {
            if let Some(id) = nsid
                && let Some(mut cd) = world.get_resource_mut::<crate::diyu_celestial::CelestialDiyuState>()
            {
                cd.flashback_stunned_sids.insert(id);
            }
            let nname = world
                .get::<DisplayName>(ne)
                .map_or_else(|| "your old rival".to_string(), |d| d.0.clone());
            world
                .entity_mut(ne)
                .insert(CombatStatus { stunned_turns: 2, rooted_turns: 0 });
            push_log(
                world,
                format!(
                    "{nname} freezes mid-stride in horror: 'WAIT, only that dead old bastard uses that stance!'"
                ),
            );
        }
    }

    if tick.is_multiple_of(25)
        && crate::species::species_of(world, player) == crate::species::PlayableSpecies::SwordSpirit
        && world.get::<crate::species::NonHumanState>(player).is_some_and(|s| !s.non_consumption_accord && !s.riding_wielder)
        && world
            .get_resource::<crate::world_sim::WorldState>()
            .is_some_and(|ws| {
                ws.sites
                    .get(ws.current_site as usize)
                    .is_some_and(|s| s.faction == "enclave_mohist_vault")
            })
    {
        push_log(
            world,
            "Nearby Bronze Automatons nervously tuck their spare gear-arms behind their backs as your flying blade hums past!",
        );
    }
}

/// Phase 23 lightweight per-tick sandbox physics (active Mijing rivals & SwiftRiver loot sweeps).
pub fn tick_phase23_sandbox_physics(world: &mut World) {
    let tick = world.get_resource::<GameTime>().map_or(0, |t| t.ticks);
    if tick == 0 {
        return;
    }
    if tick.is_multiple_of(4) {
        crate::tactical_realms::tick_rival_expedition_ai(world);
    }
    if tick.is_multiple_of(10) {
        crate::swimming::tick_river_sweep_items(world);
    }
}

/// Phase 22 per-tick shenanigans: intoxication decay, beauty stalker nudges, stalker turf wars,
/// overdue three-year duel runaway epithets, and unsettled impostor tavern tabs.
pub fn tick_phase22_shenanigans(world: &mut World) {
    let tick = world.get_resource::<GameTime>().map_or(0, |t| t.ticks);
    if tick == 0 {
        return;
    }
    if tick.is_multiple_of(15) {
        let drunk: Vec<Entity> = world
            .iter_entities()
            .filter(|er| {
                er.get::<Dead>().is_none()
                    && er
                        .get::<crate::persona_stats::PersonaStats>()
                        .is_some_and(|p| p.intoxication > 0)
            })
            .map(|er| er.id())
            .collect();
        for e in drunk {
            if let Some(mut ps) = world.get_mut::<crate::persona_stats::PersonaStats>(e) {
                ps.intoxication = ps.intoxication.saturating_sub(1);
            }
        }
    }
    let half_day = (TICKS_PER_DAY / 2).max(1);
    if tick.is_multiple_of(half_day)
        && let Some(player) = player_entity(world)
        && let Some(ppos) = world.get::<crate::grid::GridPos>(player).copied()
    {
        let visage = crate::persona_stats::social_visage_profile(world, player, player);
        if !visage.veiled && visage.effective_beauty >= 75 {
            let admirer = world.iter_entities().find_map(|er| {
                let e = er.id();
                if e == player || er.get::<Dead>().is_some() || er.get::<NeutralAi>().is_none() {
                    return None;
                }
                er.get::<crate::grid::GridPos>()
                    .is_some_and(|gp| gp.chebyshev(ppos) <= 8)
                    .then_some(e)
            });
            if let Some(npc) = admirer {
                crate::oaths::nudge_obsession(world, npc, player, 6, false);
            }
        }
    }
    crate::oaths::tick_stalker_turf_wars(world);
    if tick.is_multiple_of(TICKS_PER_DAY) {
        let day = (tick / TICKS_PER_DAY) as u32 + 1;
        let overdue = world
            .get_resource::<crate::living_bonds::LivingBondsState>()
            .is_some_and(|lb| {
                lb.duel_pacts
                    .iter()
                    .any(|p| !p.resolved && day > p.due_day.saturating_add(30))
            });
        if overdue {
            crate::titles_epithets::award_player_epithet(world, "three_year_runaway");
        }
        let has_unsettled_imp = world
            .iter_entities()
            .any(|er| {
                er.get::<Dead>().is_none()
                    && er.get::<ImpostorState>().is_some_and(|i| !i.settled)
            });
        let has_decoy = world
            .get_resource::<crate::world_sim::WorldState>()
            .is_some_and(|ws| ws.has_impostor_decoy);
        if has_unsettled_imp && !has_decoy {
            let skey = crate::crime_justice::current_settlement_key(world);
            if let Some(mut cj) = world.get_resource_mut::<crate::crime_justice::CrimeJusticeState>() {
                cj.ledgers.entry(skey).or_default().unmasked_heat_copper += 15;
            }
            push_log(
                world,
                "A swaggering impostor runs up an unpaid tavern tab under your name (+15 town heat)!",
            );
        }
    }
}

/// Decay Dianxue acupoint timers and auto-detonate delayed internal ruptures when `rupture_turns` hits 0.
pub fn tick_acupoint_states(world: &mut World) {
    let mut detonations: Vec<u64> = Vec::new();
    {
        let Some(mut mm) = world.get_resource_mut::<MartialMedicineState>() else {
            return;
        };
        if mm.target_states.is_empty() {
            return;
        }
        let mut clear_keys = Vec::new();
        let mut det_count: u16 = 0;
        for (&sid, st) in mm.target_states.iter_mut() {
            if st.mute_turns > 0 {
                st.mute_turns -= 1;
            }
            if st.weaken_turns > 0 {
                st.weaken_turns -= 1;
            }
            if st.rupture_turns > 0 {
                st.rupture_turns -= 1;
                if st.rupture_turns == 0 {
                    detonations.push(sid);
                    det_count += 1;
                }
            }
            if st.mute_turns == 0
                && st.root_turns == 0
                && st.weaken_turns == 0
                && st.rupture_turns == 0
                && !st.latent_flaw
                && st.treated_day == 0
            {
                clear_keys.push(sid);
            }
        }
        if det_count > 0 {
            mm.delayed_rupture_pending = false;
            mm.delayed_rupture_detonations = mm.delayed_rupture_detonations.saturating_add(det_count);
        }
        for k in clear_keys {
            mm.target_states.remove(&k);
        }
    }
    if detonations.is_empty() {
        return;
    }
    let mut any_hit = false;
    for sid in detonations {
        let Some(target) = world.get_resource::<StableIndex>().and_then(|idx| idx.get(StableId(sid))) else {
            continue;
        };
        if world.get_entity(target).is_err() || world.get::<Dead>(target).is_some() {
            continue;
        }
        let max_hp = world.get::<Health>(target).map_or(20, |h| h.max.max(1));
        let dmg = 10 + max_hp / 10;
        let tname = world
            .get::<DisplayName>(target)
            .map_or_else(|| "the foe".to_string(), |n| n.0.clone());
        world.resource_mut::<EventQueue>().push(SimEvent::Damage {
            target,
            source: None,
            amount: dmg,
        });
        push_log_seen(
            world,
            &[target],
            format!("Delayed Dantian rupture detonates inside {tname} for {dmg} internal damage!"),
        );
        any_hit = true;
    }
    if any_hit {
        process_events(world);
    }
}

/// Apply passive effects of custom Dao scripture laws while meditating.
pub fn tick_scripture_laws(world: &mut World) {
    let tick = world.get_resource::<GameTime>().map_or(0, |t| t.ticks);
    if tick == 0 || !tick.is_multiple_of(50) {
        return;
    }
    let Some(player) = player_entity(world) else {
        return;
    };
    if world.get::<Meditating>(player).is_none() {
        return;
    }
    let Some(method) = active_custom_method(world, player) else {
        return;
    };
    if method.dao_law == ScriptureLaw::BodyQiFusion {
        crate::cultivation::gain_body_exp(world, player, 3);
    }
    if method.reverse_circulated {
        if let Some(mut c) = world.get_mut::<Cultivation>(player) {
            c.heart_demon = c.heart_demon.saturating_add(1).min(120);
        }
        if world.resource_mut::<SimRng>().chance(10) {
            crate::mishaps::apply_mishap_from_strain(world, player);
        }
    }
    crate::dao_creation::apply_scripture_flaws_and_meridians(world, player);
}

/// Decrement active guqin sonic zither aura ticks.
pub fn tick_zither_aura(world: &mut World) {
    if let Some(mut na) = world.get_resource_mut::<NatalAlchemyState>()
        && na.sonic_zither_aura > 0
    {
        na.sonic_zither_aura -= 1;
    }
}

/// Periodic live effects for Destiny Boons & Karmic Flaws.
pub fn tick_destiny_fate(world: &mut World) {
    let (tick, tod) = match world.get_resource::<GameTime>() {
        Some(gt) => (gt.ticks, gt.time_of_day()),
        None => return,
    };
    if tick == 0 {
        return;
    }
    let Some(player) = player_entity(world) else {
        return;
    };
    let Some(fate) = world.get::<DestinyFate>(player).cloned() else {
        return;
    };
    if fate.is_empty() {
        return;
    }
    let meditating = world.get::<Meditating>(player).is_some();

    if fate.has_flaw("hungry_furnace") && tick.is_multiple_of(60) {
        adjust_hygiene(world, player, -2);
    }
    if fate.has_flaw("debt_slave") && tick.is_multiple_of(TICKS_PER_DAY) {
        if crate::continuity::is_legally_dead_tax_exempt(world) {
            push_log(
                world,
                "Emerald Caravan Repo-Man squints at your Diyu death certificate and backs away muttering about paperwork!",
            );
        } else {
            let paid = world.get_mut::<Wallet>(player).is_some_and(|mut w| {
                if w.copper >= 2 {
                    w.copper -= 2;
                    true
                } else {
                    false
                }
            });
            if paid {
                push_log(world, "Emerald Caravan interest collector quietly takes 2 copper cash from your purse.");
            }
        }
    }
    if fate.has_flaw("ill_starred") && tick.is_multiple_of(100) && world.resource_mut::<SimRng>().chance(5) {
        let ppos = world.get::<crate::grid::GridPos>(player).copied().unwrap_or_default();
        let nearby_hostile = world.iter_entities().find_map(|er| {
            (er.id() != player
                && er.get::<Dead>().is_none()
                && er.contains::<HostileAi>()
                && er.get::<crate::grid::GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 3))
            .then_some(er.id())
        });
        if let Some(he) = nearby_hostile && world.resource_mut::<SimRng>().chance(50) {
            crate::systems::deal_systemic_damage(world, he, Some(player), 10);
            push_log(
                world,
                "Black-Omen Misfortune backfires spectacularly: a loose roof tile flattens your foe (-10 HP)!",
            );
        } else {
            if let Some(mut hp) = world.get_mut::<Health>(player)
                && hp.current > 2
            {
                hp.current = (hp.current - 2).max(1);
            }
            push_log(world, "Black-Omen Misfortune strikes: a loose tile flips up and smacks your shin (-2 HP).");
        }
    }
    if fate.has_flaw("thunder_magnet") && tick.is_multiple_of(150) {
        let ppos = world.get::<crate::grid::GridPos>(player).copied().unwrap_or_default();
        let nearby_hostile = world.iter_entities().find_map(|er| {
            (er.id() != player
                && er.get::<Dead>().is_none()
                && er.contains::<HostileAi>()
                && er.get::<crate::grid::GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 4))
            .then_some(er.id())
        });
        if let Some(he) = nearby_hostile {
            crate::systems::deal_systemic_damage(world, he, Some(player), 8);
            let autos: Vec<Entity> = world
                .iter_entities()
                .filter(|er| {
                    er.get::<Dead>().is_none()
                        && crate::species::species_of(world, er.id()) == crate::species::PlayableSpecies::BronzeAutomaton
                        && er.get::<crate::grid::GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 2)
                })
                .map(|er| er.id())
                .collect();
            for ae in autos {
                if let Some(mut st) = world.get_mut::<crate::species::NonHumanState>(ae) {
                    st.furnace_fuel = st.furnace_fuel.saturating_add(15);
                }
            }
            push_log(
                world,
                "Heaven-Envied storm bolt strikes a nearby foe (-8 HP) and tops off adjacent Bronze Automaton fuel (+15)!",
            );
        }
    }
    if fate.has_boon("seven_star_luck") && tick.is_multiple_of(120) && world.resource_mut::<SimRng>().chance(8) {
        if let Some(mut w) = world.get_mut::<Wallet>(player) {
            w.copper += 2;
        }
        push_log(world, "Seven-Star Fortune smiles: you spot 2 copper cash glinting in the dust.");
    }
    if fate.has_flaw("night_terrors") && meditating && matches!(tod, TimeOfDay::Night) && tick.is_multiple_of(80) {
        adjust_sanity(world, player, -2, "night terrors");
    }
    if fate.has_boon("clear_mind_sea") && tick.is_multiple_of(80) {
        let lowered = world.get_mut::<Cultivation>(player).is_some_and(|mut c| {
            if c.heart_demon > 0 {
                c.heart_demon -= 1;
                true
            } else {
                false
            }
        });
        if lowered {
            adjust_sanity(world, player, 1, "clear mind sea");
        }
    }
}
