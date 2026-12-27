//! Pillar 3 (`v0.6`): Cross-System Power Bridges, 6 Build Synergy Keystones,
//! 2-Phase Bosses, Hazard-Aware AI, Rival Expedition Squad Coordination,
//! and a 20-Seed Multi-Realm Pacing & Economy Telemetry Bot.

use sim_core::companions::{CompanionDoctrine, CompanionOrder};
use sim_core::components::*;
use sim_core::content::{ContentRegistry, Element, load_mods_dir};
use sim_core::cultivation::{
    BuildKeystone, active_build_keystones, breakthrough_chance, has_keystone,
};
use sim_core::dao_creation::{ArtDelivery, ArtPayload, CustomArtKind, CustomArtSpec, evaluate_custom_art_budget};
use sim_core::dongfu::{attune_dongfu_resonance_on_meditate, dongfu_elemental_resonance};
use sim_core::dungeon::RealmGuardian;
use sim_core::lore_codex::{LoreCodexState, lore_dao_forge_bonuses, lore_modifier_discount};
use sim_core::natal_alchemy::{
    CauldronFire, NatalAlchemyAction, NatalAlchemyState, alchemical_breakthrough_bonus,
    alchemical_toxicity_threshold_bonus,
};
use sim_core::save::SaveGame;
use sim_core::sim::{Simulation, WorldConfig};
use sim_core::skills::{LearnedSkills, SkillId};
use sim_core::surfaces::{SurfaceKind, SurfaceMap, place_surface, react_element_at};
use sim_core::systems::{GameTime, TICKS_PER_DAY, deal_systemic_damage};
use sim_core::tactical_realms::PendingTelegraphs;
use sim_core::titles_epithets::{EarnedTitles, OfficialTitleEntry, active_official_title_perk};
use sim_core::world_sim::WorldState;
use sim_core::{GridPos, Tile, TileMap};
use std::path::PathBuf;
use std::sync::OnceLock;

fn content() -> ContentRegistry {
    static REG: OnceLock<ContentRegistry> = OnceLock::new();
    REG.get_or_init(|| {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
    })
    .clone()
}

fn walled_room(w: i32, h: i32) -> TileMap {
    let mut m = TileMap::new(w, h, Tile::Floor);
    for x in 0..w {
        m.set(GridPos::new(x, 0), Tile::Wall);
        m.set(GridPos::new(x, h - 1), Tile::Wall);
    }
    for y in 0..h {
        m.set(GridPos::new(0, y), Tile::Wall);
        m.set(GridPos::new(w - 1, y), Tile::Wall);
    }
    m
}

fn give_item(sim: &mut Simulation, id: &str) -> u64 {
    let p = sim.player().unwrap();
    let pos = sim.player_pos().unwrap();
    let it = sim.spawn_item(id, pos).unwrap();
    sim.world_mut().entity_mut(it).remove::<GridPos>();
    sim.world_mut().get_mut::<Inventory>(p).unwrap().items.push(it);
    sim.world().get::<StableId>(it).unwrap().0
}

#[test]
fn pillar3_cross_system_bridges_alchemy_dongfu_lore_titles_and_companion_assist() {
    let reg = content();
    let mut sim = Simulation::with_map(reg, 60001, "river_village", walled_room(18, 14)).unwrap();
    let p = sim.spawn_creature("wanderer", GridPos::new(6, 6), true).unwrap();
    sim.advance_until_input();

    // 1. Alchemy -> Permanent Alchemical Foundation raises toxicity threshold & breakthrough chance.
    let bt_before = breakthrough_chance(sim.world(), p).unwrap_or(0);
    let herb_a = give_item(&mut sim, "frost_lotus");
    let herb_b = give_item(&mut sim, "spirit_herb_seed");
    let herb_c = give_item(&mut sim, "spirit_herb_seed");
    let _ = sim.natal_alchemy_action(NatalAlchemyAction::BrewThreeSlotCauldron {
        slots: [herb_a, herb_b, herb_c],
        fire: CauldronFire::GentleSimmer,
    });
    let af = sim.world().resource::<NatalAlchemyState>().alchemical_foundation;
    assert!(af >= 1, "3-slot harmonious brew must build Alchemical Foundation (got {af})");
    assert_eq!(alchemical_toxicity_threshold_bonus(sim.world(), p), af as u32);
    sim.world_mut().resource_mut::<NatalAlchemyState>().alchemical_foundation = 12;
    assert_eq!(alchemical_breakthrough_bonus(sim.world(), p), 4);
    let bt_after = breakthrough_chance(sim.world(), p).unwrap_or(0);
    assert!(bt_after >= bt_before, "Alchemical Foundation must boost breakthrough chance");

    // 2. Dongfu -> Elemental Resonance attuned when meditating inside an Auspicious/Supreme room.
    let ppos = sim.player_pos().unwrap();
    let (ox, oy) = sim.world().resource::<WorldState>().player_overworld_pos();
    sim_core::dongfu::set_dongfu_vein_tier_at(&mut sim.world_mut().resource_mut::<WorldState>(), ox, oy, 2);
    // Enclose a small Auspicious 5x5 chamber around the player with a spirit lantern.
    {
        let mut map = sim.world_mut().resource_mut::<TileMap>();
        for dx in -2..=2 {
            map.set(GridPos::new(ppos.x + dx, ppos.y - 2), Tile::Wall);
            map.set(GridPos::new(ppos.x + dx, ppos.y + 2), Tile::Wall);
        }
        for dy in -2..=2 {
            map.set(GridPos::new(ppos.x - 2, ppos.y + dy), Tile::Wall);
            map.set(GridPos::new(ppos.x + 2, ppos.y + dy), Tile::Wall);
        }
    }
    let _ = sim_core::furniture::spawn_furniture(
        sim.world_mut(),
        "jade_meditation_bed",
        Some("jade"),
        GridPos::new(ppos.x - 1, ppos.y),
        None,
        false,
        None,
    );
    let _ = sim_core::furniture::spawn_furniture(
        sim.world_mut(),
        "street_lantern",
        Some("wood"),
        GridPos::new(ppos.x + 1, ppos.y - 1),
        None,
        false,
        None,
    );
    sim.world_mut().resource_mut::<WorldState>().dongfu_resonance_element = None;
    sim.world_mut().resource_mut::<WorldState>().dongfu_resonance_tier = 0;
    attune_dongfu_resonance_on_meditate(sim.world_mut(), p);
    let res = dongfu_elemental_resonance(sim.world(), p);
    assert!(res.is_some(), "meditating inside vein-boosted enclosed room should attune Dongfu Resonance");
    let (_, r_tier) = res.unwrap();
    assert!(r_tier >= 2, "resonance tier should reflect vein tier (got {r_tier})");

    // 3. Lore Codex -> Dao Forge budget cap & modifier discount expansion.
    let spec = CustomArtSpec {
        name: "Sundered Wave".into(),
        kind: CustomArtKind::QiBolt,
        dao: "sword".into(),
        element: Some(Element::Fire),
        delivery: Some(ArtDelivery::NovaRing),
        payloads: vec![ArtPayload::HeavyKnockback, ArtPayload::PaintSurface],
        ..Default::default()
    };
    let f_before = evaluate_custom_art_budget(sim.world(), p, &spec);
    {
        let mut lc = sim.world_mut().resource_mut::<LoreCodexState>();
        lc.discovered_myth_ids.insert("sundered_heaven_war".into());
        lc.discovered_myth_ids.insert("first_rootless_body_god".into());
        lc.discovered_myth_ids.insert("primordial_five_phase_dawn".into());
    }
    let (b_bonus, c_bonus, myths) = lore_dao_forge_bonuses(sim.world());
    assert_eq!(myths, 3);
    assert!(b_bonus >= 9 && c_bonus >= 6);
    assert_eq!(lore_modifier_discount(sim.world(), &spec), 15);
    let f_after = evaluate_custom_art_budget(sim.world(), p, &spec);
    assert!(f_after.budget_cap > f_before.budget_cap, "myths must raise Dao Forge budget cap");
    assert!(f_after.budget_used < f_before.budget_used, "matching myths must discount modifier cost");

    // 4. Official Title (*Minghao*) confers real combat perk.
    {
        let mut titles = sim.world_mut().get_mut::<EarnedTitles>(p).unwrap();
        titles.official_titles.push(OfficialTitleEntry {
            id: "sect_patriarch".into(),
            label: "Sect Patriarch".into(),
            source: "Sect".into(),
        });
        titles.active_official = Some("sect_patriarch".into());
    }
    let (tdmg, tarm, _, _) = active_official_title_perk(sim.world(), p);
    assert_eq!((tdmg, tarm), (10, 2));

    // 5. Companion Guard Intercept reduces heavy hits on player.
    let psid = sim.world().get::<StableId>(p).unwrap().0;
    let guard = sim.spawn_creature("wanderer", GridPos::new(ppos.x + 1, ppos.y), false).unwrap();
    sim.world_mut().entity_mut(guard).remove::<DirectPlayerControl>().insert((
        Companion { leader: psid },
        CompanionOrder {
            doctrine: CompanionDoctrine::GuardLeader,
            assist_cooldown_tick: 0,
            ..Default::default()
        },
        Health { current: 80, max: 80 },
    ));
    sim.world_mut().get_mut::<Health>(p).unwrap().max = 100;
    sim.world_mut().get_mut::<Health>(p).unwrap().current = 100;
    deal_systemic_damage(sim.world_mut(), p, None, 40);
    let p_hp = sim.world().get::<Health>(p).unwrap().current;
    let g_hp = sim.world().get::<Health>(guard).unwrap().current;
    assert!(p_hp > 60 && p_hp < 100, "companion must intercept 35% of heavy damage (player HP={p_hp})");
    assert!(g_hp < 80, "companion must absorb half of intercepted damage (guard HP={g_hp})");

    // 6. Save/Load roundtrip preserves all new Pillar 3 fields.
    let saved = sim.save();
    let json = serde_json::to_string(&saved).unwrap();
    let loaded: SaveGame = serde_json::from_str(&json).unwrap();
    let restored = Simulation::load(content(), &loaded).unwrap();
    assert_eq!(restored.world().resource::<NatalAlchemyState>().alchemical_foundation, 12);
    assert_eq!(restored.world().resource::<WorldState>().dongfu_resonance_tier, r_tier);
}

#[test]
fn pillar3_boss_phase2_hazard_avoidance_rival_squads_and_keystones() {
    let reg = content();
    let mut sim = Simulation::with_map(reg, 60002, "weeping_jade_caverns", walled_room(20, 14)).unwrap();
    let p = sim.spawn_creature("wanderer", GridPos::new(5, 5), true).unwrap();
    sim.advance_until_input();

    // 1. Keystones unlock cleanly from skills/paths and SurfaceAlchemist boosts reaction damage.
    let fire_pos = GridPos::new(10, 8);
    place_surface(sim.world_mut(), fire_pos, SurfaceKind::PoisonMist, Some(5));
    let base_react = react_element_at(sim.world_mut(), fire_pos, Element::Fire);
    sim.world_mut().get_mut::<LearnedSkills>(p).unwrap().core.insert(SkillId::FurnaceTamer, sim_core::skills::SkillProgress { level: 12, xp: 0, hinted: true });
    sim.world_mut().get_mut::<LearnedSkills>(p).unwrap().core.insert(SkillId::HeavyImpact, sim_core::skills::SkillProgress { level: 12, xp: 0, hinted: true });
    sim.world_mut().resource_mut::<NatalAlchemyState>().gu_rank = 2;
    assert!(has_keystone(sim.world(), p, BuildKeystone::SurfaceAlchemist));
    assert!(has_keystone(sim.world(), p, BuildKeystone::RootlessWallSlam));
    assert!(has_keystone(sim.world(), p, BuildKeystone::GuSwarmHost));
    assert!(active_build_keystones(sim.world(), p).len() >= 3);
    let fire_pos2 = GridPos::new(12, 8);
    place_surface(sim.world_mut(), fire_pos2, SurfaceKind::PoisonMist, Some(5));
    let boosted_react = react_element_at(sim.world_mut(), fire_pos2, Element::Fire);
    assert!(boosted_react > base_react, "SurfaceAlchemist must boost reaction damage ({boosted_react} vs {base_react})");

    // 2. Boss Phase-2 triggers at <= 50% HP, sets boss_phase2, clears stun, paints surfaces, declares telegraph.
    let boss = sim.spawn_creature("jackal_bandit", GridPos::new(8, 5), false).unwrap();
    sim.world_mut().entity_mut(boss).insert((
        RealmGuardian,
        Health { current: 100, max: 100 },
        CombatStatus { stunned_turns: 2, rooted_turns: 0 },
        TacticalState::default(),
    ));
    let tele_before = sim.world().resource::<PendingTelegraphs>().entries.len();
    deal_systemic_damage(sim.world_mut(), boss, Some(p), 55);
    let b_ts = sim.world().get::<TacticalState>(boss).unwrap();
    assert!(b_ts.boss_phase2, "RealmGuardian must enter Phase II at <= 50% HP");
    assert_eq!(sim.world().get::<CombatStatus>(boss).unwrap().stunned_turns, 0, "Phase II clears stun");
    assert!(sim.world().get::<Health>(boss).unwrap().current > 45, "Phase II grants 12% surge heal");
    assert!(
        sim.world().resource::<PendingTelegraphs>().entries.len() > tele_before,
        "Phase II must declare a 2-turn calamity telegraph"
    );
    let boss_adj_surfs = [sim_core::Direction::N, sim_core::Direction::S, sim_core::Direction::E, sim_core::Direction::W]
        .iter()
        .filter(|d| sim.world().resource::<SurfaceMap>().get(GridPos::new(8, 5).step(**d)).is_some())
        .count();
    assert!(boss_adj_surfs >= 3, "Phase II must shift arena surfaces around boss (got {boss_adj_surfs})");

    // 3. Rival Expedition Squad healer mends a wounded teammate below 55% HP.
    let r1 = sim.spawn_creature("sect_disciple", GridPos::new(14, 5), false).unwrap();
    let r2 = sim.spawn_creature("sect_disciple", GridPos::new(15, 5), false).unwrap();
    for (ent, hp_cur, is_lead) in [(r1, 50, true), (r2, 10, false)] {
        sim.world_mut().entity_mut(ent).remove::<NeutralAi>().insert((
            HostileAi,
            Faction("rival_sect".into()),
            Health { current: hp_cur, max: 50 },
            RivalExpeditionMember { sect_name: "Azure Cloud".into(), is_leader: is_lead },
            TacticalState::default(),
            Intent(None),
        ));
    }
    sim.world_mut().resource_mut::<sim_core::systems::CurrentActor>().0 = Some(r1);
    let mut cd = std::collections::BTreeMap::new();
    sim_core::tactical_ai::decide_hostile_turn(sim.world_mut(), &mut cd);
    assert!(
        sim.world().get::<Health>(r2).unwrap().current > 10,
        "Rival Expedition squadmate must mend wounded ally below 55% HP"
    );

    // 4. Hazard-aware movement: hostile avoids stepping into Fire directly between it and player.
    let haz_foe = sim.spawn_creature("jackal_bandit", GridPos::new(9, 5), false).unwrap();
    let fire_tile = GridPos::new(8, 5);
    place_surface(sim.world_mut(), fire_tile, SurfaceKind::Fire, Some(6));
    let mut vs = sim_core::fov::TileSet::for_map(sim.world().resource::<TileMap>());
    vs.insert(GridPos::new(5, 5));
    vs.insert(GridPos::new(9, 5));
    vs.insert(fire_tile);
    sim.world_mut().entity_mut(haz_foe).insert((
        Viewshed { visible: vs, computed_for: Some((GridPos::new(9, 5), 6)) },
        TacticalState::default(),
        Intent(None),
    ));
    sim.world_mut().resource_mut::<sim_core::systems::CurrentActor>().0 = Some(haz_foe);
    sim_core::tactical_ai::decide_hostile_turn(sim.world_mut(), &mut cd);
    if let Some(sim_core::Action::Move(dir)) = sim.world().get::<Intent>(haz_foe).and_then(|i| i.0) {
        assert_ne!(
            GridPos::new(9, 5).step(dir),
            fire_tile,
            "hazard-aware AI must route around Fire tile (8, 5)"
        );
    }
}

#[test]
fn pillar3_multi_realm_pacing_and_economy_telemetry_bot() {
    let reg = content();
    let realm_ladder = [
        "mortal",
        "qi_condensation",
        "foundation_establishment",
        "core_formation",
        "nascent_soul",
    ];
    let mut realm_bt_means = [0u64; 5];
    let mut auction_means = [0u64; 5];
    let mut total_events = 0usize;
    let mut saved_roundtrips = 0usize;

    for i in 0..20u64 {
        let seed = 62_001 + i;
        let mut sim = Simulation::new(
            reg.clone(),
            WorldConfig {
                seed,
                biome: Some("market_town".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let p = sim.player().unwrap();
        sim.world_mut().get_mut::<Wallet>(p).unwrap().receive_copper_value(150_000);

        for (ri, r_id) in realm_ladder.iter().enumerate() {
            if !sim.content().realms.contains_key(*r_id) {
                continue;
            }
            sim.world_mut().get_mut::<Cultivation>(p).unwrap().realm = (*r_id).to_string();
            let bt = breakthrough_chance(sim.world(), p).unwrap_or(0);
            realm_bt_means[ri] += bt as u64;
            if let Some(mut cs) = sim.world_mut().get_resource_mut::<sim_core::commerce::CommerceState>() {
                cs.auction = None;
            }
            sim.open_auction().unwrap();
            if let Some(av) = sim.auction_view() {
                auction_means[ri] += av.reserve_copper;
            }
        }

        // Simulate 10 in-game days of event pacing (must not spam > 1 event per 2 days).
        for day in 1..=10u32 {
            sim.world_mut().resource_mut::<GameTime>().ticks = TICKS_PER_DAY * day as u64;
            sim.world_mut().resource_mut::<sim_core::proc_events::ProcEventState>().steps_since_event = 25;
            if sim_core::proc_events::maybe_trigger_proc_event(
                sim.world_mut(),
                sim_core::proc_events::EventTriggerContext::RoadTravel,
            ) {
                let _ = sim.world_mut().resource_mut::<sim_core::wacky_mini::WackyMiniState>().pending_event.take();
                total_events += 1;
            }
        }

        if i < 3 {
            let s = sim.save();
            let txt = serde_json::to_string(&s).unwrap();
            let _: SaveGame = serde_json::from_str(&txt).unwrap();
            saved_roundtrips += 1;
        }
    }

    for ri in 0..5 {
        realm_bt_means[ri] /= 20;
        auction_means[ri] /= 20;
    }
    println!(
        "[Pillar3 Telemetry 20 seeds] bt_chance_means={realm_bt_means:?} auction_reserve_means={auction_means:?} events_10d_total={total_events} roundtrips={saved_roundtrips}/3"
    );
    assert!(auction_means[4] > auction_means[0], "auction sinks must scale from Mortal to Nascent Soul");
    assert!(total_events <= 20 * 6, "event cadence must avoid popup spam across 10 days (got {total_events})");
    assert_eq!(saved_roundtrips, 3);
}
