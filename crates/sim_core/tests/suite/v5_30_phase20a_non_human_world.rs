//! Phase 20A (`v0.5.30`): Non-Human Living World, 5 Hidden Enclaves, Disguised NPCs,
//! Divine Sense Probing, Companion/Sect Recruitment, and Save Round-Trip tests.

use bevy_ecs::prelude::With;
use sim_core::atlas_intel::{AtlasIntelState, is_faction_site_known_on_atlas};
use sim_core::components::{
    Appearance, Companion, Cultivation, CurrencyKind, DisplayName, Faction, NeutralAi, Persona,
    SpiritRoot, StableId, ThreePaths, Wallet,
};
use sim_core::non_human_world::{
    HiddenNonHuman, NON_HUMAN_ENCLAVES, can_sense_hidden_non_human,
    is_non_human_enclave_faction, maybe_seed_disguised_non_humans_on_floor,
    populate_non_human_enclave_site,
};
use sim_core::persona_stats::PersonaStats;
use sim_core::regional_factions::faction_heraldic_rgb;
use sim_core::save::SaveGame;
use sim_core::sect::{ColonistAi, SectState};
use sim_core::social::Reputation;
use sim_core::species::{NonHumanState, PlayableSpecies, tick_species};
use sim_core::systems::GameTime;
use sim_core::world_sim::WorldState;
use sim_core::{ContentRegistry, GridPos, Simulation, Tile, TileMap};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn world_sim(seed: u64) -> Simulation {
    Simulation::new(
        content(),
        sim_core::WorldConfig {
            seed,
            continent_size: sim_core::worldgen::ContinentSize::Compact,
            ..Default::default()
        },
    )
    .expect("world sim")
}

fn flat_sim(seed: u64) -> Simulation {
    let mut map = TileMap::new(28, 20, Tile::Floor);
    for x in 0..28 {
        map.set(GridPos::new(x, 0), Tile::Wall);
        map.set(GridPos::new(x, 19), Tile::Wall);
    }
    for y in 0..20 {
        map.set(GridPos::new(0, y), Tile::Wall);
        map.set(GridPos::new(27, y), Tile::Wall);
    }
    let mut sim = Simulation::with_map(content(), seed, "market_town", map).expect("sim");
    let player = sim.spawn_creature("wanderer", GridPos::new(10, 10), true).expect("player");
    sim.world_mut().get_mut::<Wallet>(player).unwrap().add(CurrencyKind::CopperCash, 200);
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().realm = "core_formation".into();
    sim.refresh_vision();
    sim
}

#[test]
fn all_five_non_human_enclaves_seed_fogged_and_chart_cleanly() {
    let mut sim = world_sim(20001);
    let ws = sim.world_state();
    let intel = sim.world().resource::<AtlasIntelState>();
    let mut colors = BTreeSet::new();

    for tpl in NON_HUMAN_ENCLAVES {
        let site = ws
            .sites
            .iter()
            .find(|s| s.faction == tpl.id)
            .unwrap_or_else(|| panic!("missing enclave {}", tpl.id));
        assert!(!site.discovered, "{} should start undiscovered", tpl.id);
        assert!(
            !is_faction_site_known_on_atlas(site, ws, intel, &BTreeSet::new(), "jianghu"),
            "{} should start hidden in fog on Factions tab",
            tpl.id
        );
        assert!(
            ws.factions.contains_key(tpl.id),
            "{} missing from factions map",
            tpl.id
        );
        colors.insert(faction_heraldic_rgb(tpl.id));
    }
    assert_eq!(colors.len(), 5, "all 5 enclaves must have distinct heraldic colors");

    // Chart enclave via broker fee (25c for human).
    let player = sim.player().unwrap();
    sim.world_mut().get_mut::<Wallet>(player).unwrap().add(CurrencyKind::CopperCash, 100);
    let copper_before = sim.world().get::<Wallet>(player).unwrap().copper;
    sim.chart_non_human_enclave_rumor("enclave_yao_court").expect("chart yao court");
    let copper_after = sim.world().get::<Wallet>(player).unwrap().copper;
    assert_eq!(copper_before.saturating_sub(copper_after), 25);

    let ws2 = sim.world_state();
    let yao = ws2.sites.iter().find(|s| s.faction == "enclave_yao_court").unwrap();
    assert!(yao.discovered);
    assert!(sim.world().resource::<AtlasIntelState>().known_factions.contains("enclave_yao_court"));

    // Matching species charts for free.
    let p2 = sim.player().unwrap();
    sim.world_mut().entity_mut(p2).insert(NonHumanState::new(PlayableSpecies::YinGhost));
    let c_before_free = sim.world().get::<Wallet>(p2).unwrap().copper;
    sim.chart_non_human_enclave_rumor("enclave_ghost_town").expect("free kin chart");
    assert_eq!(sim.world().get::<Wallet>(p2).unwrap().copper, c_before_free);
}

#[test]
fn enclave_entry_populates_non_human_residents_and_exempts_disguise_hostility() {
    let mut sim = world_sim(20002);
    let yao_id = sim
        .world_state()
        .sites
        .iter()
        .find(|s| s.faction == "enclave_yao_court")
        .unwrap()
        .id;
    let player = sim.player().unwrap();
    sim.world_mut().entity_mut(player).insert((
        NonHumanState::new(PlayableSpecies::SpiritBeast),
        Appearance {
            glyph: '@',
            palette_index: 29,
            sprite: Some(PlayableSpecies::SpiritBeast.default_sprite().into()),
        },
    ));
    let _ = sim.travel_to_site(yao_id);
    // Ensure enclave residents populated cleanly.
    let ppos = sim.player_pos().unwrap_or(GridPos::new(10, 10));
    populate_non_human_enclave_site(&mut sim, "enclave_yao_court", ppos);

    let nh_count = sim
        .world_mut()
        .query_filtered::<&Faction, With<NonHumanState>>()
        .iter(sim.world())
        .filter(|f| f.0 == "enclave_yao_court")
        .count();
    assert!(nh_count >= 4, "expected >=4 non-human enclave residents, got {nh_count}");
    assert!(is_non_human_enclave_faction("enclave_yao_court"));

    // Tick species repeatedly inside enclave -> no warning or hostility!
    let rep_before = sim.world().resource::<Reputation>().get("enclave_yao_court");
    for t in [15u64, 30, 45] {
        sim.world_mut().resource_mut::<GameTime>().ticks = t;
        tick_species(sim.world_mut());
    }
    let rep_after = sim.world().resource::<Reputation>().get("enclave_yao_court");
    assert_eq!(rep_before, rep_after, "no disguise penalty inside enclave");
    assert!(sim.non_human_state().unwrap().warned_at_site.is_none());
}

#[test]
fn disguised_non_human_npcs_probe_keep_secret_expose_and_save_roundtrip() {
    let mut sim = flat_sim(20003);
    // Spawn 6 eligible neutral villagers so floor seeding guarantees >=1 hidden non-human.
    for i in 0..6 {
        let e = sim.spawn_creature("villager", GridPos::new(12 + i, 10), false).expect("villager");
        sim.world_mut().entity_mut(e).insert((NeutralAi, Persona { sex: sim_core::components::Sex::Male, age: 25 }));
    }
    maybe_seed_disguised_non_humans_on_floor(&mut sim, 20003, 0);
    let hidden_ents: Vec<(bevy_ecs::prelude::Entity, u64)> = sim
        .world_mut()
        .query_filtered::<(bevy_ecs::prelude::Entity, &StableId), With<HiddenNonHuman>>()
        .iter(sim.world())
        .map(|(e, s)| (e, s.0))
        .collect();
    assert!(!hidden_ents.is_empty(), "expected at least one hidden non-human on settlement floor");

    let (he, hsid) = hidden_ents[0];
    let player = sim.player().unwrap();
    // Mortal without soul_stage/DivineSense cannot sense automatically.
    assert!(!can_sense_hidden_non_human(sim.world(), player, he));
    // Pure Soul stage >= 1 grants passive detection.
    sim.world_mut().entity_mut(player).insert(ThreePaths { soul_stage: 1, ..Default::default() });
    assert!(can_sense_hidden_non_human(sim.world(), player, he));

    // Probe reveals true form.
    let probe_msg = sim.probe_npc_true_form(hsid).expect("probe");
    assert!(probe_msg.contains("disguised"), "unexpected probe msg: {probe_msg}");
    assert!(sim.world().get::<HiddenNonHuman>(he).unwrap().revealed);

    // Keep secret raises opinion.
    let psid = sim.world().get::<StableId>(player).unwrap().0;
    let op_before = sim.opinion_of(StableId(hsid), StableId(psid));
    sim.keep_non_human_secret(hsid).expect("keep secret");
    let op_after = sim.opinion_of(StableId(hsid), StableId(psid));
    assert!(op_after > op_before, "keep secret should boost opinion ({op_after} vs {op_before})");
    assert!(sim.world().get::<HiddenNonHuman>(he).unwrap().secret_kept);

    // Save/Load round-trip preserves HiddenNonHuman & NonHumanState.
    let json = sim.save().to_json();
    let restored = SaveGame::from_json(&json).expect("deser");
    let mut loaded = Simulation::load(content(), &restored).expect("load");
    let found_saved = loaded
        .world_mut()
        .query::<(&StableId, &HiddenNonHuman, &NonHumanState)>()
        .iter(loaded.world())
        .any(|(s, h, _)| s.0 == hsid && h.revealed && h.secret_kept);
    assert!(found_saved, "HiddenNonHuman must round-trip cleanly through SaveGame");

    // Expose strips disguise and turns hostile.
    let exp_msg = sim.expose_non_human_npc(hsid).expect("expose");
    assert!(exp_msg.contains("expose"), "unexpected expose msg: {exp_msg}");
    assert!(!sim.world().get::<NonHumanState>(he).unwrap().human_form);
}

#[test]
fn recruit_non_human_ally_and_invite_to_sect_with_orthodox_reaction() {
    let mut sim = flat_sim(20004);
    let player = sim.player().unwrap();
    // Raise presence so party cap >= 2.
    sim.world_mut().entity_mut(player).insert((
        PersonaStats { presence: 85, ..Default::default() },
        SpiritRoot("single_metal".into()),
    ));

    // Spawn a revealed secret non-human NPC and recruit as Companion.
    let ally = sim.spawn_creature("herbalist", GridPos::new(11, 10), false).expect("ally");
    let ally_sid = sim.world().get::<StableId>(ally).unwrap().0;
    let mut nh = NonHumanState::new(PlayableSpecies::SpiritBeast);
    nh.human_form = false; // undisguised!
    sim.world_mut().entity_mut(ally).insert((
        DisplayName("Hu Jiu".into()),
        nh,
        HiddenNonHuman { revealed: true, secret_kept: true },
        NeutralAi,
    ));
    sim.recruit_non_human_ally(ally_sid).expect("recruit ally");
    assert!(sim.world().get::<Companion>(ally).is_some());
    assert!(sim.world().get::<NonHumanState>(ally).is_some());

    // Orthodox town warns when human shelters an undisguised non-human companion.
    let tid = sim.world_state().sites.len() as u16;
    sim.world_mut().resource_mut::<WorldState>().sites.push(sim_core::world_sim::OverworldSite {
        id: tid,
        name: "Test Orthodox Town".into(),
        kind: sim_core::world_sim::SiteKind::MarketTown,
        faction: "azure_cloud_sect".into(),
        biome_id: "market_town".into(),
        realm_biome: None,
        x: 5,
        y: 5,
        danger: 1,
        prosperity: 50,
        cleared: false,
        active_event: None,
        snapshot: None,
        discovered: true,
        procedural_tag: None,
        gate_rung_cleared: 0,
        footprint: Vec::new(),
    });
    sim.world_mut().resource_mut::<WorldState>().current_site = tid;
    sim.world_mut().resource_mut::<WorldState>().overworld_pos = None;
    let rep_before = sim.world().resource::<Reputation>().get("azure_cloud_sect");
    sim.world_mut().resource_mut::<GameTime>().ticks = 15;
    tick_species(sim.world_mut()); // first tick: warning
    sim.world_mut().resource_mut::<GameTime>().ticks = 30;
    tick_species(sim.world_mut()); // second tick: -2 rep
    let rep_after = sim.world().resource::<Reputation>().get("azure_cloud_sect");
    assert!(rep_after < rep_before, "expected orthodox rep drop ({rep_after} vs {rep_before})");

    // Found sect and invite another undisguised non-human into Sect roster.
    sim.world_mut().resource_mut::<SectState>().founded = true;
    sim.world_mut().resource_mut::<SectState>().faction = "player_sect".into();
    let rec = sim.spawn_creature("blacksmith", GridPos::new(12, 10), false).expect("rec");
    let rec_sid = sim.world().get::<StableId>(rec).unwrap().0;
    sim.world_mut().entity_mut(rec).insert((
        DisplayName("Tie Jia".into()),
        NonHumanState::new(PlayableSpecies::BronzeAutomaton),
        NeutralAi,
    ));
    let az_before = sim.world().resource::<Reputation>().get("azure_cloud_sect");
    let inv_msg = sim.invite_non_human_to_sect(rec_sid).expect("invite to sect");
    assert!(inv_msg.contains("Outer Disciple"), "msg={inv_msg}");
    assert!(sim.world().get::<ColonistAi>(rec).is_some());
    assert!(sim.world().resource::<Reputation>().get("azure_cloud_sect") < az_before);
}

#[test]
fn species_world_api_supports_dev_demo_and_all_five_enclaves() {
    let mut sim = world_sim(20005);
    let msg = sim.dev_sandbox_action("demo_phase20a_non_human_world", "").expect("demo 20a");
    assert!(msg.contains("Phase 20A"), "msg={msg}");
    assert_eq!(sim.player_species(), PlayableSpecies::SpiritBeast);
    let disc_enclaves = sim
        .world_state()
        .sites
        .iter()
        .filter(|s| is_non_human_enclave_faction(&s.faction) && s.discovered)
        .count();
    assert_eq!(disc_enclaves, 3, "demo should chart 3 of 5 enclaves");
}
