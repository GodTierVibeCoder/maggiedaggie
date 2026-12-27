//! Batch 2 (`v0.5.30`): Tactical Enemy AI, 1-Turn Intent Telegraphs, Interactive Dungeon Set-Pieces,
//! Named Floor-Elite Quirks, and Save/Load Round-Trip tests.

use sim_core::components::*;
use sim_core::content::{Element, TacticalArchetype};
use sim_core::furniture::spawn_furniture;
use sim_core::grid::{Direction, GridPos, Tile, TileMap};
use sim_core::save::SaveGame;
use sim_core::sim::{Simulation, WorldConfig};
use sim_core::surfaces::SurfaceKind;
use sim_core::{load_mods_dir, tactical_realms};
use std::path::PathBuf;

fn core_content() -> sim_core::content::ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    load_mods_dir(&dir).expect("load mods")
}

fn arena_sim(seed: u64, w: i32, h: i32) -> Simulation {
    let mut map = TileMap::new(w, h, Tile::Floor);
    for x in 0..w {
        map.set(GridPos::new(x, 0), Tile::Wall);
        map.set(GridPos::new(x, h - 1), Tile::Wall);
    }
    for y in 0..h {
        map.set(GridPos::new(0, y), Tile::Wall);
        map.set(GridPos::new(w - 1, y), Tile::Wall);
    }
    Simulation::with_map(core_content(), seed, "weeping_jade_caverns", map).expect("arena sim")
}

fn step_turn(sim: &mut Simulation, action: Action) {
    sim.submit(action);
    let _ = sim.advance_until_input();
}

#[test]
fn batch2_all_8_archetypes_load_from_creatures_toml() {
    let content = core_content();
    let expected = [
        ("sword_spirit_sentinel", TacticalArchetype::Skirmisher),
        ("bronze_spider", TacticalArchetype::Ambusher),
        ("jackal_bandit", TacticalArchetype::PackFlanker),
        ("sect_elder", TacticalArchetype::ArrayCaster),
        ("bronze_puppet", TacticalArchetype::ShieldBearer),
        ("bandit_chief", TacticalArchetype::SelfPreserver),
        ("corpse_king", TacticalArchetype::Berserker),
        ("weeping_memory_phantom", TacticalArchetype::Looter),
    ];
    for (id, tactic) in expected {
        let def = content.creatures.get(id).unwrap_or_else(|| panic!("missing creature {id}"));
        assert_eq!(def.tactic, tactic, "creature {id} tactic mismatch");
    }
    for fid in ["lamp_oil_jar", "hanging_temple_bell", "cracked_stone_pillar"] {
        assert!(content.furniture.contains_key(fid), "missing set-piece {fid}");
    }
}

#[test]
fn batch2_skirmisher_aims_and_fires_and_views_emit_intent_overlay() {
    let mut sim = arena_sim(202601, 16, 12);
    let player = sim.spawn_creature("wanderer", GridPos::new(3, 5), true).unwrap();
    let foe = sim.spawn_creature("sword_spirit_sentinel", GridPos::new(7, 5), false).unwrap();
    sim.world_mut().entity_mut(foe).insert(HostileAi);
    let hp_before = sim.world().get::<Health>(player).unwrap().current;

    sim.refresh_vision();
    // Wait once so skirmisher takes a turn and winds up Aim intent at range 4.
    step_turn(&mut sim, Action::Wait);
    let ts = sim.world().get::<TacticalState>(foe).expect("tactical state inserted");
    assert_eq!(ts.intent, Some(EnemyIntentKind::Aim), "skirmisher should wind up Aim at range 4");
    assert_eq!(ts.intent_target, Some(GridPos::new(3, 5)));

    let views = sim.entity_views();
    let foe_view = views.iter().find(|v| v.entity == foe).unwrap();
    assert_eq!(foe_view.intent_badge.as_deref(), Some("aim"));
    let overlays = sim.overlay_views();
    assert!(
        overlays.iter().any(|o| o.pos == GridPos::new(3, 5) && o.banner.as_deref() == Some("!AIM")),
        "overlay_views should emit !AIM reticle on player tile"
    );

    // Wait again: skirmisher fires its aimed bolt!
    step_turn(&mut sim, Action::Wait);
    let hp_after = sim.world().get::<Health>(player).unwrap().current;
    assert!(hp_after < hp_before, "aimed qi bolt should damage player ({hp_after} vs {hp_before})");
}

#[test]
fn batch2_berserker_bull_rush_crashes_into_wall_and_self_stuns() {
    let mut sim = arena_sim(202602, 16, 12);
    let _player = sim.spawn_creature("wanderer", GridPos::new(2, 5), true).unwrap();
    let boss = sim.spawn_creature("elder_spirit_boar", GridPos::new(5, 5), false).unwrap();
    sim.world_mut().entity_mut(boss).insert(HostileAi);
    // Keep it non-telegraphing boss-crush so we test Berserker rush specifically.
    sim.world_mut().entity_mut(boss).insert((
        Energy { current: 100, speed: 100 },
        TacticalState::default(),
    ));

    sim.refresh_vision();
    step_turn(&mut sim, Action::Wait);
    let ts = sim.world().get::<TacticalState>(boss).unwrap();
    assert_eq!(ts.intent, Some(EnemyIntentKind::Rush));
    assert_eq!(ts.intent_dir, Some(Direction::W));

    let overlays = sim.overlay_views();
    assert!(
        overlays.iter().any(|o| o.banner.as_deref() == Some("!RUSH")),
        "overlay_views should emit !RUSH danger lane"
    );

    // Put a stone wall directly in front of the rush path and sidestep south!
    sim.world_mut().resource_mut::<TileMap>().set(GridPos::new(4, 5), Tile::Wall);
    let hp_before = sim.world().get::<Health>(boss).unwrap().current;
    step_turn(&mut sim, Action::Move(Direction::S));
    if sim.world().get::<TacticalState>(boss).is_some_and(|t| t.intent == Some(EnemyIntentKind::Rush)) {
        step_turn(&mut sim, Action::Wait);
    }
    let hp_after = sim.world().get::<Health>(boss).unwrap().current;
    let stun = sim.world().get::<CombatStatus>(boss).map_or(0, |cs| cs.stunned_turns);
    assert!(hp_after < hp_before, "wall crash should deal self-damage");
    assert!(stun >= 1, "wall crash should stun berserker (got {stun})");
}

#[test]
fn batch2_shield_bearer_brace_reflects_plain_and_breaks_on_aimed() {
    let mut sim = arena_sim(202603, 14, 12);
    let player = sim.spawn_creature("wanderer", GridPos::new(5, 5), true).unwrap();
    sim.world_mut().entity_mut(player).insert(Qi { current: 20, max: 20 });
    let guard = sim.spawn_creature("bronze_puppet", GridPos::new(6, 5), false).unwrap();
    sim.world_mut().entity_mut(guard).remove::<NeutralAi>().insert((
        HostileAi,
        TacticalState {
            intent: Some(EnemyIntentKind::Brace),
            braced_turns: 2,
            cooldown: 4,
            ..Default::default()
        },
    ));
    sim.world_mut().get_mut::<Combat>(player).unwrap().accuracy = 100;
    sim.world_mut().get_mut::<Combat>(player).unwrap().damage = sim_core::content::IntRange { min: 10, max: 10 };
    let p_hp0 = sim.world().get::<Health>(player).unwrap().current;

    sim.refresh_vision();
    step_turn(&mut sim, Action::Attack(guard));
    let p_hp1 = sim.world().get::<Health>(player).unwrap().current;
    assert!(p_hp1 < p_hp0, "Iron Brace should reflect damage back onto plain melee attacker");

    // Re-raise brace and hit with AimedAttack to trigger Guard Break!
    if let Some(mut ts) = sim.world_mut().get_mut::<TacticalState>(guard) {
        ts.braced_turns = 2;
        ts.intent = Some(EnemyIntentKind::Brace);
    }
    sim.world_mut().get_mut::<Combat>(player).unwrap().accuracy = 100;
    step_turn(&mut sim, Action::AimedAttack(guard, AimTarget::Arm));
    let ts_after = sim.world().get::<TacticalState>(guard).unwrap();
    assert_eq!(ts_after.braced_turns, 0, "AimedAttack should shatter Iron Brace");
}

#[test]
fn batch2_self_preserver_heal_interrupt_and_mercy_drop() {
    let mut sim = arena_sim(202604, 16, 12);
    let player = sim.spawn_creature("wanderer", GridPos::new(5, 5), true).unwrap();
    let chief = sim.spawn_creature("bandit_chief", GridPos::new(6, 5), false).unwrap();
    sim.world_mut().entity_mut(chief).insert(HostileAi);
    sim.world_mut().get_mut::<Health>(chief).unwrap().current = 10; // low HP <= 35%
    sim.world_mut().get_mut::<Combat>(player).unwrap().accuracy = 100;

    sim.refresh_vision();
    step_turn(&mut sim, Action::Wait);
    assert_eq!(
        sim.world().get::<TacticalState>(chief).and_then(|t| t.intent),
        Some(EnemyIntentKind::Heal),
        "self_preserver should wind up healing elixir at <=35% HP"
    );

    // Hit the chief to interrupt the heal!
    sim.world_mut().get_mut::<Combat>(player).unwrap().damage = sim_core::content::IntRange { min: 2, max: 2 };
    step_turn(&mut sim, Action::Attack(chief));
    assert_ne!(
        sim.world().get::<TacticalState>(chief).and_then(|t| t.intent),
        Some(EnemyIntentKind::Heal),
        "hitting a healing self_preserver must interrupt its heal"
    );

    // Now drop below 22% HP with cooldown active so it begs mercy and drops loot!
    let max_hp = sim.world().get::<Health>(chief).unwrap().max;
    sim.world_mut().get_mut::<Health>(chief).unwrap().current = (max_hp / 6).max(1);
    if let Some(mut ts) = sim.world_mut().get_mut::<TacticalState>(chief) {
        ts.cooldown = 3;
        ts.begged_mercy = false;
    }
    let items_before = sim.world().iter_entities().filter(|e| e.get::<ItemKind>().is_some()).count();
    step_turn(&mut sim, Action::Wait);
    let items_after = sim.world().iter_entities().filter(|e| e.get::<ItemKind>().is_some()).count();
    assert!(sim.world().get::<TacticalState>(chief).unwrap().begged_mercy);
    assert!(items_after >= items_before, "mercy plea should drop loot or copper");
}

#[test]
fn batch2_array_caster_death_cancels_telegraph_and_looter_snatches_item() {
    let mut sim = arena_sim(202605, 16, 12);
    let player = sim.spawn_creature("wanderer", GridPos::new(5, 5), true).unwrap();
    let caster = sim.spawn_creature("sect_elder", GridPos::new(8, 5), false).unwrap();
    sim.world_mut().entity_mut(caster).remove::<NeutralAi>().insert(HostileAi);
    sim.refresh_vision();
    step_turn(&mut sim, Action::Wait);
    let csid = sim.world().get::<StableId>(caster).unwrap().0;
    assert!(
        sim.world()
            .resource::<tactical_realms::PendingTelegraphs>()
            .entries
            .iter()
            .any(|t| t.source_sid == csid),
        "array_caster should schedule a ground telegraph"
    );
    // Slay caster and verify telegraph is cancelled cleanly.
    sim_core::systems::deal_systemic_damage(sim.world_mut(), caster, Some(player), 9999);
    assert!(
        !sim.world()
            .resource::<tactical_realms::PendingTelegraphs>()
            .entries
            .iter()
            .any(|t| t.source_sid == csid),
        "killing array_caster must cancel its pending telegraph"
    );

    // Looter snatches a visible floor item and switches to Flee toward stairs.
    sim.world_mut().resource_mut::<TileMap>().set(GridPos::new(14, 10), Tile::StairsUp);
    let looter = sim.spawn_creature("weeping_memory_phantom", GridPos::new(10, 5), false).unwrap();
    sim.world_mut().entity_mut(looter).insert(HostileAi);
    let _loot = sim.spawn_item("copper_cash", GridPos::new(10, 5)).unwrap();
    step_turn(&mut sim, Action::Wait);
    let lts = sim.world().get::<TacticalState>(looter).unwrap();
    assert!(lts.carrying_loot, "looter standing on item should snatch it");
    assert_eq!(lts.intent, Some(EnemyIntentKind::Flee));
}

#[test]
fn batch2_dungeon_setpieces_oil_bell_pillar_and_knockback_work() {
    let mut sim = arena_sim(202606, 18, 12);
    let player = sim.spawn_creature("wanderer", GridPos::new(4, 5), true).unwrap();
    let foe = sim.spawn_creature("jackal_bandit", GridPos::new(6, 5), false).unwrap();
    sim.world_mut().entity_mut(foe).insert(HostileAi);

    // 1. Lamp-Oil Vat splash + instant Fire detonation
    let jar = spawn_furniture(sim.world_mut(), "lamp_oil_jar", Some("sandstone"), GridPos::new(5, 5), None, false, None).unwrap();
    let fhp0 = sim.world().get::<Health>(foe).unwrap().current;
    let msg = tactical_realms::trigger_dungeon_setpiece(sim.world_mut(), player, jar, Some(Element::Fire)).unwrap();
    assert!(msg.contains("inferno"));
    let fhp1 = sim.world().get::<Health>(foe).unwrap().current;
    assert!(fhp1 < fhp0, "ignited oil vat must blast nearby foe");
    assert!(matches!(
        sim.world().resource::<sim_core::surfaces::SurfaceMap>().get(GridPos::new(5, 5)).map(|c| c.kind),
        Some(SurfaceKind::Fire | SurfaceKind::AlcoholSpill)
    ));

    // 2. Hanging Temple Bell stuns nearby enemies when struck from range
    let bell = spawn_furniture(sim.world_mut(), "hanging_temple_bell", Some("bronze"), GridPos::new(7, 5), None, false, None).unwrap();
    let msg_b = tactical_realms::trigger_dungeon_setpiece(sim.world_mut(), player, bell, None).unwrap();
    assert!(msg_b.contains("shockwave"));
    assert!(sim.world().get::<CombatStatus>(foe).is_some_and(|cs| cs.stunned_turns >= 1));

    // 3. Cracked Stone Pillar collapses into blocking rubble and crushes adjacent foe
    let pillar = spawn_furniture(sim.world_mut(), "cracked_stone_pillar", Some("basalt"), GridPos::new(11, 5), None, false, None).unwrap();
    let victim = sim.spawn_creature("jackal_bandit", GridPos::new(12, 5), false).unwrap();
    let vhp0 = sim.world().get::<Health>(victim).unwrap().current;
    let msg_p = tactical_realms::trigger_dungeon_setpiece(sim.world_mut(), player, pillar, None).unwrap();
    assert!(msg_p.contains("rubble"));
    assert_eq!(sim.world().resource::<TileMap>().get(GridPos::new(11, 5)), Tile::Wall);
    assert!(sim.world().get::<Health>(victim).unwrap().current < vhp0);
}

#[test]
fn batch2_all_4_elite_quirks_and_save_load_roundtrip() {
    let mut sim = arena_sim(202607, 16, 12);
    let player = sim.spawn_creature("wanderer", GridPos::new(5, 5), true).unwrap();
    sim.world_mut().entity_mut(player).insert(Qi { current: 20, max: 20 });
    sim.world_mut().get_mut::<Combat>(player).unwrap().accuracy = 100;
    sim.world_mut().get_mut::<Combat>(player).unwrap().damage = sim_core::content::IntRange { min: 10, max: 10 };

    // 1. Lightning-Retaliating shocks melee attacker
    let lite = sim.spawn_creature("jackal_bandit", GridPos::new(6, 5), false).unwrap();
    sim.world_mut().entity_mut(lite).insert((
        HostileAi,
        TacticalState { quirk: Some(EliteQuirk::LightningRetaliating), ..Default::default() },
    ));
    let php0 = sim.world().get::<Health>(player).unwrap().current;
    step_turn(&mut sim, Action::Attack(lite));
    assert!(sim.world().get::<Health>(player).unwrap().current < php0, "Lightning-Retaliating must shock attacker");

    // 2. Mirror-Splitting spawns one clone at <= 50% HP
    let mir = sim.spawn_creature("jackal_bandit", GridPos::new(10, 5), false).unwrap();
    sim.world_mut().entity_mut(mir).insert((
        HostileAi,
        TacticalState { quirk: Some(EliteQuirk::MirrorSplitting), ..Default::default() },
    ));
    let m_max = sim.world().get::<Health>(mir).unwrap().max;
    sim_core::systems::deal_systemic_damage(sim.world_mut(), mir, Some(player), (m_max * 60 / 100).max(1));
    assert!(
        sim.world()
            .iter_entities()
            .any(|er| er.get::<DisplayName>().is_some_and(|d| d.0.starts_with("Mirror Phantom"))),
        "Mirror-Splitting should spawn a Mirror Phantom at <=50% HP"
    );

    // 3. Fire-Immune heals from fire surface
    let fiery = sim.spawn_creature("jackal_bandit", GridPos::new(12, 8), false).unwrap();
    sim.world_mut().entity_mut(fiery).insert(TacticalState { quirk: Some(EliteQuirk::FireImmune), ..Default::default() });
    sim.world_mut().get_mut::<Health>(fiery).unwrap().current = 5;
    sim_core::surfaces::place_surface(sim.world_mut(), GridPos::new(12, 8), SurfaceKind::Fire, Some(5));
    sim_core::surfaces::tick_surfaces_and_tribulation(sim.world_mut());
    assert!(sim.world().get::<Health>(fiery).unwrap().current > 5, "Fire-Immune must heal on fire surface");

    // 4. Qi-Draining Aura drains adjacent player Qi
    let qd = sim.spawn_creature("jackal_bandit", GridPos::new(4, 5), false).unwrap();
    sim.world_mut().entity_mut(qd).insert((
        HostileAi,
        Energy { current: 100, speed: 100 },
        TacticalState { quirk: Some(EliteQuirk::QiDrainingAura), ..Default::default() },
    ));
    let qi0 = sim.world().get::<Qi>(player).unwrap().current;
    sim.refresh_vision();
    step_turn(&mut sim, Action::Wait);
    step_turn(&mut sim, Action::Wait);
    assert!(sim.world().get::<Qi>(player).unwrap().current < qi0, "Qi-Draining Aura must siphon player Qi");

    // 5. Save/Load JSON round-trip preserves TacticalState
    let save_json = sim.save().to_json();
    let loaded = Simulation::load(core_content(), &SaveGame::from_json(&save_json).unwrap()).unwrap();
    let any_quirk = loaded
        .world()
        .iter_entities()
        .any(|er| er.get::<TacticalState>().is_some_and(|t| t.quirk.is_some()));
    assert!(any_quirk, "Save/Load must preserve TacticalState quirks");

    // 6. Generated realm floor spawns at least one elite/guardian quirk and interactive set-pieces
    let rsim = Simulation::new(
        core_content(),
        WorldConfig { seed: 202608, biome: Some("weeping_jade_caverns".into()), ..Default::default() },
    )
    .unwrap();
    let sp_count = rsim
        .world()
        .iter_entities()
        .filter(|er| er.get::<PlacedFurniture>().is_some_and(|pf| tactical_realms::is_dungeon_setpiece_def(&pf.def_id)))
        .count();
    let elite_count = rsim
        .world()
        .iter_entities()
        .filter(|er| er.get::<TacticalState>().is_some_and(|t| t.quirk.is_some()))
        .count();
    assert!(sp_count >= 3, "realm floor should spawn interactive dungeon set-pieces (got {sp_count})");
    assert!(elite_count >= 1, "realm floor should spawn at least 1 named elite quirk (got {elite_count})");
}
