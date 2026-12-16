//! Balance probe: a simple bot plays many full runs headlessly and reports outcomes.
//!
//! `cargo run -p sim_core --example balance_probe --release -- [runs]`
//!
//! The bot: fight adjacent enemies (best usable attack technique when it has qi), step toward
//! visible ones, drink/eat healing items when badly hurt in a fight, wield and wear better gear,
//! study scrolls and better manuals, meditate when hurt, break through when ready (with a pill if
//! it has one), auto-explore, and take the stairs down when the floor is explored. Not a good
//! player, which is the point: it shows how forgiving the game is to a straightforward one.

use sim_core::components::ItemKind;
use sim_core::content::{ItemCategory, TechniqueEffect};
use sim_core::{Action, AdvanceOutcome, ContentRegistry, Direction, Entity, GridPos, Simulation, Tile, WorldConfig};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Default, Debug)]
struct Outcome {
    died: bool,
    cleared: bool,
    floor: u8,
    turns: u64,
    kills: u32,
    realm: String,
    killer: String,
}

fn last_log(sim: &Simulation, n: usize) -> Vec<String> {
    let entries: Vec<String> = sim.log().entries().map(|e| e.text.clone()).collect();
    entries.iter().rev().take(n).cloned().collect()
}

fn kind(sim: &Simulation, item: Entity) -> String {
    sim.world().get::<ItemKind>(item).map(|k| k.0.clone()).unwrap_or_default()
}

/// A carried item that heals, if any (smallest heal first, so big ones are saved).
fn healing_item(sim: &mut Simulation, player: Entity, content: &ContentRegistry) -> Option<Entity> {
    let inv = sim.inventory(player)?;
    inv.carried
        .iter()
        .filter_map(|i| {
            let def = content.items.get(&kind(sim, i.entity))?;
            let drink = def.liquid.as_ref().and_then(|l| content.materials.get(l)).and_then(|m| m.drink.as_ref()).map_or(0, |d| d.heal);
            let drink = if i.charges.unwrap_or(0) > 0 { drink } else { 0 };
            let heal = def.on_use.as_ref().map_or(0, |u| u.heal).max(drink);
            (heal > 0).then_some((heal, i.entity))
        })
        .min_by_key(|(heal, _)| *heal)
        .map(|(_, e)| e)
}

/// Something worth doing with the inventory while no enemy is around.
fn manage_items(sim: &mut Simulation, player: Entity, content: &ContentRegistry, ready_to_break: bool) -> Option<Action> {
    let inv = sim.inventory(player)?;
    let avg = |d: Option<sim_core::content::IntRange>| d.map_or(0, |d| d.min + d.max);
    let current_weapon = avg(inv.weapon.as_ref().map(|(_, d)| *d));
    for item in &inv.carried {
        if item.broken {
            continue;
        }
        if item.damage.is_some() && avg(item.damage) > current_weapon && sim.can_equip(player, item.entity) {
            return Some(Action::Equip(item.entity));
        }
        if item.armor > 0 {
            let worn = inv
                .equipped
                .iter()
                .filter(|s| Some(&s.kind) == item.equip.as_ref())
                .map(|s| s.item.as_ref().map_or(0, |w| w.armor))
                .min();
            if worn.is_some_and(|w| item.armor > w) && sim.can_equip(player, item.entity) {
                return Some(Action::Equip(item.entity));
            }
        }
        let Some(def) = content.items.get(&kind(sim, item.entity)) else { continue };
        if item.category == ItemCategory::Manual {
            let cult = sim.cultivation(player)?;
            let new_technique = def
                .teaches_technique
                .as_ref()
                .and_then(|t| content.techniques.get(t))
                .is_some_and(|t| !cult.techniques.iter().any(|k| k.id == t.id));
            let cap = |m: &str| content.methods.get(m).and_then(|m| content.realms.get(&m.max_realm)).map_or(0, |r| r.order);
            let current_cap = content.methods.values().find(|m| Some(&m.name) == cult.method.as_ref()).map_or(0, |m| cap(&m.id));
            let better_method = def.teaches_method.as_ref().is_some_and(|m| cap(m) > current_cap);
            if new_technique || better_method {
                return Some(Action::Use(item.entity));
            }
        }
        if ready_to_break && def.on_use.as_ref().is_some_and(|u| u.breakthrough_bonus > 0) {
            return Some(Action::Use(item.entity));
        }
    }
    None
}

/// Best attack technique usable on `target` right now.
fn attack_technique(sim: &mut Simulation, player: Entity, target: GridPos) -> Option<u8> {
    let cult = sim.cultivation(player)?;
    cult.techniques
        .iter()
        .filter(|t| matches!(t.effect, TechniqueEffect::Strike | TechniqueEffect::Bolt))
        .filter(|t| sim.technique_usable(player, t.slot, target).is_ok())
        .max_by_key(|t| t.qi_cost)
        .map(|t| t.slot)
}

fn play(seed: u64, biome: &str, content: &sim_core::ContentRegistry) -> Outcome {
    let mut sim = Simulation::new(content.clone(), WorldConfig { seed, biome: Some(biome.into()), ..Default::default() }).unwrap();
    let mut outcome = sim.advance_until_input();
    let mut idle_explores = 0;
    let mut stalls = 0;
    for _ in 0..4000 {
        if outcome == AdvanceOutcome::PlayerDead || sim.realm_cleared() {
            break;
        }
        let Some(player) = sim.controlled_creature() else { break };
        let views = sim.entity_views();
        let me = views.iter().find(|v| v.entity == player).unwrap().clone();
        let (hp, max) = me.health.unwrap();
        let hostiles: Vec<_> = views.iter().filter(|v| v.hostile && v.visible && !v.dead).cloned().collect();
        let cult = sim.cultivation(player).unwrap();

        let action = if let Some(adj) = hostiles.iter().filter(|h| h.pos.chebyshev(me.pos) == 1).min_by_key(|h| h.id) {
            let heal = if hp * 100 < max * 40 { healing_item(&mut sim, player, content) } else { None };
            if let Some(item) = heal {
                Action::Use(item)
            } else if let Some(slot) = attack_technique(&mut sim, player, adj.pos) {
                Action::UseTechnique(slot, adj.pos)
            } else {
                Action::Attack(adj.entity)
            }
        } else if let Some(near) = hostiles.iter().min_by_key(|h| h.pos.chebyshev(me.pos)) {
            // Step to the free neighbouring cell closest to the enemy (or hold position).
            let occupied: Vec<GridPos> = views.iter().filter(|v| v.is_creature && !v.dead).map(|v| v.pos).collect();
            Direction::ALL
                .iter()
                .map(|d| (*d, me.pos.step(*d)))
                .filter(|(_, p)| sim.tile_map().is_walkable(*p) && !occupied.contains(p))
                .filter(|(_, p)| p.chebyshev(near.pos) < me.pos.chebyshev(near.pos))
                .min_by_key(|(_, p)| (p.chebyshev(near.pos), p.distance_sq(near.pos)))
                .map_or(Action::Wait, |(d, _)| Action::Move(d))
        } else if let Some(action) = manage_items(&mut sim, player, content, cult.breakthrough_chance.is_some()) {
            action
        } else if cult.breakthrough_chance.is_some() {
            Action::Breakthrough
        } else if hp * 2 < max || (cult.qi < cult.max_qi && hp < max) {
            Action::Meditate
        } else if sim.tile_map().get(me.pos) == Tile::StairsDown && idle_explores >= 1 {
            idle_explores = 0;
            Action::Descend
        } else if idle_explores >= 1 {
            match sim.tile_map().find(Tile::StairsDown).filter(|p| sim.is_explored(*p)) {
                Some(stairs) => Action::TravelTo(stairs),
                None => {
                    // Nothing left and no stairs known: wander a bit.
                    idle_explores = 0;
                    Action::Move(Direction::ALL[(sim.time().ticks % 8) as usize])
                }
            }
        } else {
            Action::Explore
        };
        let before = sim.time().ticks;
        sim.submit(action);
        outcome = sim.advance_until_input();
        let spent = sim.time().ticks != before;
        if action == Action::Explore && (!spent || last_log(&sim, 2).iter().any(|l| l.contains("explored everything") || l.contains("found stairs"))) {
            idle_explores += 1;
        }
        if !spent {
            stalls += 1;
            if stalls >= 3 {
                stalls = 0;
                sim.submit(Action::Wait);
                outcome = sim.advance_until_input();
            }
        } else {
            stalls = 0;
        }
    }
    let stats = sim.run_stats();
    let killer = if outcome == AdvanceOutcome::PlayerDead {
        last_log(&sim, 6).into_iter().find(|l| l.contains(" you") && l.contains("hits")).unwrap_or_default()
    } else {
        String::new()
    };
    let player = sim.player().unwrap();
    Outcome {
        died: outcome == AdvanceOutcome::PlayerDead,
        cleared: sim.realm_cleared(),
        floor: stats.deepest_floor + 1,
        turns: sim.time().ticks,
        kills: stats.kills,
        realm: sim.cultivation(player).map(|c| c.stage_label).unwrap_or_default(),
        killer,
    }
}

fn main() {
    let runs: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(40);
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    let content = sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"));
    for biome in ["weeping_jade_caverns", "fallen_immortal_ruins"] {
        let results: Vec<Outcome> = (1..=runs).map(|seed| play(seed, biome, &content)).collect();
        let n = results.len() as f64;
        let died = results.iter().filter(|r| r.died).count();
        let cleared = results.iter().filter(|r| r.cleared).count();
        let mut floors = BTreeMap::new();
        let mut realms = BTreeMap::new();
        let mut killers: BTreeMap<String, usize> = BTreeMap::new();
        for r in &results {
            *floors.entry(r.floor).or_insert(0) += 1;
            *realms.entry(r.realm.clone()).or_insert(0) += 1;
            if r.died {
                let who = r.killer.split(" hits").next().unwrap_or("?").to_string();
                *killers.entry(who).or_default() += 1;
            }
        }
        println!("== {biome} ({runs} runs) ==");
        println!("  cleared {cleared} ({:.0}%), died {died} ({:.0}%), other {}", cleared as f64 * 100.0 / n, died as f64 * 100.0 / n, runs as usize - died - cleared);
        println!("  avg turns {:.0}, avg kills {:.1}", results.iter().map(|r| r.turns as f64).sum::<f64>() / n, results.iter().map(|r| r.kills as f64).sum::<f64>() / n);
        println!("  deepest floor: {floors:?}");
        println!("  final cultivation: {realms:?}");
        println!("  killed by: {killers:?}");
        let _ = GridPos::default();
    }
}
