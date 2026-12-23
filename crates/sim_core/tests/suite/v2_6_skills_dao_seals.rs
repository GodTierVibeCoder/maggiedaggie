//! Milestone V2.6 integration tests:
//! - Unified 26 Skills, slow self-awakening + midpoint hints, NPC tuition / bonds / extortion,
//!   Divine-Sense combat observation, and Fortuitous Encounters (steles).
//! - Player-created Dao Martial Arts & Cultivation Scriptures, low-comprehension flaws, revision,
//!   Jade Slip transcription, disciple & Nemesis learning, and save/replay hash determinism.
//! - Multi-tile Sealing Arrays (trap, escape-block, qi suppression, siphon, vein vs stone burnout,
//!   ancient sealed cultivators).
//! - Grandpa-in-a-Ring (`ancient_soul_ring`), Nascent Soul+ *Duoshe* possession, sentient escaping
//!   pills, and wacky `QiMishap` deviations (`ReversedMeridians`, `LeakySwordQi`).

use sim_core::components::{
    AncientPrisoner, CagedCaptive, CorpsePuppet, Cultivation, DirectPlayerControl, Health, ItemInstance, PlacedFormation,
    QiMishap, SentientPill, StableId, ThreePaths, Wallet,
};
use sim_core::crafts::sorted_recipes;
use sim_core::dao_creation::{CustomArtKind, CustomArtSpec, CustomArtsRegistry};
use sim_core::nemesis::{NemesisMark, Promotion};
use sim_core::possession::RingSoulAction;
use sim_core::sealing::{AncientPrisonerAction, SealingArrayAction, is_suppressed_by_sealing_array, siphon_bonus_at};
use sim_core::skills::{
    SkillId, SkillRef, SkillRegistry, active_unique_skill, practice, record_unique_combat_witness, skill_level,
    unique_skill_level,
};
use sim_core::social::{Bond, SocialGraph};
use sim_core::surfaces::{SurfaceKind, SurfaceMap};
use sim_core::{Action, AdvanceOutcome, ContentRegistry, Direction, GridPos, SaveGame, Simulation, TileMap, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn room() -> TileMap {
    TileMap::from_ascii(&[
        "###############",
        "#.............#",
        "#.............#",
        "#.............#",
        "#.............#",
        "#.............#",
        "#.............#",
        "###############",
    ])
}

fn act(sim: &mut Simulation, action: Action) -> AdvanceOutcome {
    sim.submit(action);
    sim.advance_until_input()
}

fn log_text(sim: &Simulation) -> String {
    sim.log().entries().map(|e| e.text.as_str()).collect::<Vec<_>>().join("\n")
}

#[test]
fn unified_skills_awakening_tuition_bonds_observation_and_fortuitous_encounters() {
    assert_eq!(SkillId::ALL.len(), 38, "expected unified 38-skill catalog");

    let mut sim = Simulation::with_map(content(), 106, "river_village", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(4, 3), true).unwrap();
    let elder = sim.spawn_creature("sect_elder", GridPos::new(5, 3), false).unwrap();
    sim.advance_until_input();

    // Slow self-awakening (`48` uses for DualWielding) emits midpoint comprehension hint first.
    for _ in 0..24 {
        practice(sim.world_mut(), player, SkillId::DualWielding, 1);
    }
    assert_eq!(skill_level(sim.world(), player, SkillId::DualWielding), 0);
    assert!(log_text(&sim).contains("first spark of Twin-Blade Coordination"));
    for _ in 0..24 {
        practice(sim.world_mut(), player, SkillId::DualWielding, 1);
    }
    assert_eq!(skill_level(sim.world(), player, SkillId::DualWielding), 1);

    // Give player plenty of copper for paid tuition on a core skill from Sect Elder.
    sim.world_mut().get_mut::<Wallet>(player).unwrap().copper = 1000;
    let offers_unbonded = sim.teachable_skills(elder);
    let paid_offer = offers_unbonded
        .iter()
        .find(|o| !o.is_unique && o.cost_copper > 0)
        .expect("elder offers paid core skill tuition")
        .clone();
    let copper_before = sim.world().get::<Wallet>(player).unwrap().copper;
    sim.learn_skill_from_npc(elder, paid_offer.skill_ref).unwrap();
    assert!(sim.world().get::<Wallet>(player).unwrap().copper < copper_before);

    // Sect Elder carries a procedural unique signature skill; Friend bond unlocks free secret instruction!
    let (sig_uid, _, _) = active_unique_skill(sim.world(), elder).expect("sect_elder seeded with unique signature skill");
    assert!(
        sim.teachable_skills(elder).iter().all(|o| o.skill_ref != SkillRef::Unique(sig_uid)),
        "strangers (<20 opinion, unbonded) should withhold unique signature skill"
    );
    let (pid, eid) = (*sim.world().get::<StableId>(player).unwrap(), *sim.world().get::<StableId>(elder).unwrap());
    sim.world_mut().resource_mut::<SocialGraph>().bond(pid, eid, Bond::Friend);
    let free_sig = sim
        .teachable_skills(elder)
        .into_iter()
        .find(|o| o.skill_ref == SkillRef::Unique(sig_uid))
        .expect("Friend bond unlocks elder unique signature skill");
    assert_eq!(free_sig.cost_copper, 0);
    sim.learn_skill_from_npc(elder, SkillRef::Unique(sig_uid)).unwrap();
    assert!(unique_skill_level(sim.world(), player, sig_uid) >= 1);

    // Captive extortion teaches skills for 0c at -8 Karma cost.
    let chief = sim.spawn_creature("bandit_chief", GridPos::new(4, 4), false).unwrap();
    sim.world_mut().entity_mut(chief).insert(CagedCaptive {
        captor_id: pid.0,
        orig_faction: "black_wind_bandits".into(),
        interrogations: 0,
    });
    let (chief_sig, _, _) = active_unique_skill(sim.world(), chief).expect("bandit_chief has unique signature skill");
    let karma_before = sim.world().get::<Cultivation>(player).unwrap().karma;
    let extort_offer = sim
        .teachable_skills(chief)
        .into_iter()
        .find(|o| o.skill_ref == SkillRef::Unique(chief_sig))
        .expect("captive reveals unique skill for extortion");
    assert!(extort_offer.access_note.contains("Extort"));
    sim.learn_skill_from_npc(chief, SkillRef::Unique(chief_sig)).unwrap();
    assert_eq!(sim.world().get::<Cultivation>(player).unwrap().karma, karma_before - 8);
    assert!(unique_skill_level(sim.world(), player, chief_sig) >= 1);

    // Divine Sense (`soul_stage >= 1`) dissects a rival's unseen procedural skill via repeated combat observation.
    let broker = sim.spawn_creature("shadow_broker", GridPos::new(3, 3), false).unwrap();
    let (broker_sig, _, _) = active_unique_skill(sim.world(), broker).unwrap();
    assert_eq!(unique_skill_level(sim.world(), player, broker_sig), 0);
    sim.world_mut().get_mut::<ThreePaths>(player).unwrap().soul_stage = 1;
    for _ in 0..4 {
        record_unique_combat_witness(sim.world_mut(), player, broker, broker_sig);
    }
    assert_eq!(unique_skill_level(sim.world(), player, broker_sig), 1);

    // Fortuitous Encounter via Sword-Scar Stele awakens Swordplay + ancient unique style (+25 sword Dao) once.
    let stele = sim.spawn_item("sword_scar_stele", GridPos::new(3, 4)).unwrap();
    let stele_msg = sim.ponder_stele(stele).unwrap();
    assert!(stele_msg.contains(SkillId::Swordplay.name()) && stele_msg.contains("sword Dao"));
    assert!(skill_level(sim.world(), player, SkillId::Swordplay) >= 1);
    assert!(sim.ponder_stele(stele).is_err(), "same stele should not trigger twice");
}

#[test]
fn custom_dao_arts_flaws_revision_jade_slip_and_save_replay() {
    let mut sim = Simulation::with_map(content(), 206, "azure_cloud_sect", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(4, 3), true).unwrap();
    sim.advance_until_input();

    // Advance to Foundation Establishment with low Dao comprehension -> flawed custom Martial Art draft.
    {
        let w = sim.world_mut();
        w.get_mut::<Cultivation>(player).unwrap().realm = "foundation_establishment".into();
        w.get_mut::<Cultivation>(player).unwrap().karma = 0;
    }
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);

    let msg = sim
        .create_custom_art(CustomArtSpec {
            name: "Cracked Cloud Slash".into(),
            kind: CustomArtKind::MartialStrike,
            dao: "sword".into(),
            element: None,
        })
        .unwrap();
    assert!(msg.contains("Cracked Cloud Slash"));
    let arts = sim.custom_arts_view();
    assert_eq!(arts.len(), 1);
    let art_id = arts[0].id.clone();
    let initial_flaws = arts[0].flaws.len();
    assert!(initial_flaws >= 1, "low comprehension draft should include at least one flaw");

    // Revising in seclusion / focus strips flaws one at a time and raises perfection.
    let rev_msg = sim.revise_custom_art(&art_id).unwrap();
    assert!(rev_msg.contains("purging") || rev_msg.contains("temper"));
    assert_eq!(sim.custom_arts_view()[0].flaws.len(), initial_flaws - 1);

    // Core Formation+ allows founding a full original Cultivation Method and transcribing onto a Jade Slip.
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().realm = "core_formation".into();
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);
    sim.world_mut().resource_mut::<CustomArtsRegistry>().techniques.get_mut(&art_id).unwrap().flaws.clear();

    let meth_msg = sim
        .create_custom_art(CustomArtSpec {
            name: "Azure Sword Sutra".into(),
            kind: CustomArtKind::CultivationMethod,
            dao: "sword".into(),
            element: None,
        })
        .unwrap();
    assert!(meth_msg.contains("Azure Sword Sutra"));
    let meth_id = sim
        .custom_arts_view()
        .into_iter()
        .find(|a| a.name == "Azure Sword Sutra")
        .unwrap()
        .id;

    let blank = sim.spawn_item("blank_jade_slip", GridPos::new(4, 3)).unwrap();
    act(&mut sim, Action::PickUp(blank));
    let slip = sim.transcribe_art_manual(&art_id).unwrap();
    assert_eq!(
        sim.world().get::<ItemInstance>(slip).unwrap().inscribed_art.as_deref(),
        Some(art_id.as_str())
    );

    // Giving the inscribed jade slip to an ally / using it teaches the custom art, and Nemesis pickup teaches too!
    let ally = sim.spawn_creature("sect_disciple", GridPos::new(5, 3), false).unwrap();
    assert!(sim_core::dao_creation::handle_inscribed_slip_used(sim.world_mut(), ally, slip));
    assert!(sim.world().get::<sim_core::components::Techniques>(ally).unwrap().0.contains(&art_id));

    let nem = sim.spawn_creature("jackal_bandit", GridPos::new(6, 3), false).unwrap();
    sim.enable_nemesis_system();
    let nid = sim_core::nemesis::promote(sim.world_mut(), nem, Promotion::Fled).expect("promoted nemesis");
    assert_eq!(sim.world().get::<NemesisMark>(nem).map(|m| m.0), Some(nid));
    sim_core::dao_creation::teach_slip_to_holder_on_pickup(sim.world_mut(), nem, slip);
    assert!(sim.world().get::<sim_core::components::Techniques>(nem).unwrap().0.contains(&art_id));
    let _ = meth_id;

    // SaveGame JSON round-trip preserves CustomArtsRegistry and full state hash.
    let hash_before = sim.state_hash();
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(loaded.state_hash(), hash_before);

    // Determinism check with `Simulation::replay` on a fresh `Simulation::new` run using V2.6 commands.
    let mut clean = Simulation::new(
        content(),
        WorldConfig {
            seed: 91,
            biome: Some("river_village".into()),
            ..Default::default()
        },
    )
    .unwrap();
    clean.advance_until_input();
    act(&mut clean, Action::Wait);
    let cp = clean.player_pos().unwrap();
    let step_dir = Direction::ALL
        .into_iter()
        .find(|d| {
            let t = cp.step(*d);
            clean.tile_map().is_walkable(t) && !clean.entity_views().iter().any(|v| v.pos == t && v.is_creature)
        })
        .unwrap();
    act(&mut clean, Action::Move(step_dir));
    let log = clean.replay_log().expect("replay recorded").clone();
    let mut replayed = Simulation::replay(content(), &log).unwrap();
    assert_eq!(replayed.state_hash(), clean.state_hash());
}

#[test]
fn sealing_arrays_trap_suppress_siphon_deplete_and_ancient_prisoner() {
    let mut sim = Simulation::with_map(content(), 306, "fallen_immortal_ruins", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(5, 3), true).unwrap();
    let foe = sim.spawn_creature("jackal_bandit", GridPos::new(6, 3), false).unwrap();
    sim.advance_until_input();

    // Deploy a four-pillar Sealing Array right next to the hostile foe so radius 2 encloses them.
    let banner = sim.spawn_item("sealing_array_banner", GridPos::new(5, 3)).unwrap();
    act(&mut sim, Action::PickUp(banner));
    act(&mut sim, Action::Use(banner));

    let arr_e = sim
        .world()
        .iter_entities()
        .find(|er| er.get::<PlacedFormation>().is_some_and(|pf| pf.def_id == "four_pillar_sealing_array"))
        .unwrap()
        .id();
    assert!(is_suppressed_by_sealing_array(sim.world_mut(), foe));

    // Trapped creature cannot trigger Cloud-Escape Talisman inside an active Sealing Array.
    *sim.world_mut().get_mut::<GridPos>(foe).unwrap() = GridPos::new(7, 3); // distance 2 from (5,3)
    let talisman = sim.spawn_item("cloud_step_talisman", GridPos::new(7, 3)).unwrap();
    sim.world_mut().get_mut::<sim_core::components::Inventory>(foe).unwrap().items.push(talisman);
    sim_core::items::handle_used(sim.world_mut(), foe, talisman);
    assert!(
        sim.world().get::<sim_core::components::Inventory>(foe).unwrap().items.contains(&talisman),
        "Sealing Array should block escape talismans"
    );

    // Feed spirit stones & toggle Qi Siphon (+35% craft/med bonus nearby).
    sim.world_mut().get_mut::<Wallet>(player).unwrap().low_stones = 10;
    sim.sealing_array_action(arr_e, SealingArrayAction::FeedStones(3)).unwrap();
    sim.sealing_array_action(arr_e, SealingArrayAction::ToggleSiphon).unwrap();
    assert_eq!(siphon_bonus_at(sim.world(), player), 35);

    // Tick away stones -> burnout breakout! First verify SpiritVein stops stone drain at 0 upkeep.
    let arr_pos = *sim.world().get::<GridPos>(arr_e).unwrap();
    sim_core::surfaces::place_surface(sim.world_mut(), arr_pos, SurfaceKind::SpiritVein, None);
    let stones_on_vein = sim.world().get::<PlacedFormation>(arr_e).unwrap().spirit_stones;
    for k in 1..=5 {
        sim.world_mut().resource_mut::<sim_core::systems::GameTime>().ticks = 45 * k;
        sim_core::sealing::tick_sealing_arrays(sim.world_mut());
    }
    assert_eq!(
        sim.world().get::<PlacedFormation>(arr_e).unwrap().spirit_stones,
        stones_on_vein,
        "Spirit Vein sustains Sealing Array at zero stone drain"
    );

    // Clear Spirit Vein and drain stones to trigger shatter breakout!
    *sim.world_mut().resource_mut::<SurfaceMap>() = SurfaceMap::default();
    sim.world_mut().get_mut::<PlacedFormation>(arr_e).unwrap().spirit_stones = 1;
    for k in 6..=8 {
        if sim.world().get_entity(arr_e).is_err() {
            break;
        }
        sim.world_mut().resource_mut::<sim_core::systems::GameTime>().ticks = 45 * k;
        sim_core::sealing::tick_sealing_arrays(sim.world_mut());
    }
    assert!(sim.world().get_entity(arr_e).is_err(), "depleted Sealing Array should shatter");
    assert!(log_text(&sim).contains("shatters, captives break free"));

    // Ancient Sealed Cultivator parley: BargainSkill + ReinforceSeal (+6 Karma) + BreakSeal.
    let anc = sim.spawn_creature("sealed_ancient_cultivator", GridPos::new(4, 3), false).unwrap();
    let lost_uid = sim.world_mut().resource_mut::<SkillRegistry>().insert_generated(999, "Ancient Palm".into(), Some("palm"));
    sim.world_mut().entity_mut(anc).insert(AncientPrisoner {
        skill_id: lost_uid,
        dao: "palm".into(),
        righteous: true,
        bargained: false,
    });
    sim.ancient_prisoner_action(anc, AncientPrisonerAction::BargainSkill).unwrap();
    assert!(unique_skill_level(sim.world(), player, lost_uid) >= 1);
    let k0 = sim.world().get::<Cultivation>(player).unwrap().karma;
    sim.ancient_prisoner_action(anc, AncientPrisonerAction::ReinforceSeal).unwrap();
    assert_eq!(sim.world().get::<Cultivation>(player).unwrap().karma, k0 + 6);
    sim.ancient_prisoner_action(anc, AncientPrisonerAction::BreakSeal).unwrap();
    assert!(sim.world().get::<AncientPrisoner>(anc).is_none());
    assert!(sim.world().get::<sim_core::components::Companion>(anc).is_some(), "freed righteous hermit joins");
}

#[test]
fn ring_grandpa_duoshe_possession_sentient_pills_and_qi_mishaps() {
    let mut sim = Simulation::with_map(content(), 406, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(4, 3), true).unwrap();
    sim.advance_until_input();

    // 1. Grandpa-in-a-Ring guidance, secret skill, and automatic 1-HP bailout.
    let ring = sim.spawn_item("ancient_soul_ring", GridPos::new(4, 3)).unwrap();
    act(&mut sim, Action::PickUp(ring));
    let soul_data = sim.world().get::<ItemInstance>(ring).unwrap().ring_soul.clone().unwrap();
    sim.ring_soul_action(ring, RingSoulAction::SeekGuidance).unwrap();
    sim.ring_soul_action(ring, RingSoulAction::LearnSecretSkill).unwrap();
    assert!(unique_skill_level(sim.world(), player, soul_data.secret_skill_id) >= 1);

    sim.world_mut().get_mut::<Health>(player).unwrap().current = 2;
    let max_hp = sim.world().get::<Health>(player).unwrap().max;
    assert!(sim_core::possession::try_ring_bailout(sim.world_mut(), player));
    assert_eq!(sim.world().get::<Health>(player).unwrap().current, 1.max(max_hp / 6));

    // Exorcise works cleanly before hitting 100% erosion.
    sim.ring_soul_action(ring, RingSoulAction::Exorcise).unwrap();
    assert!(sim.world().get::<ItemInstance>(ring).unwrap().ring_soul.as_ref().unwrap().exorcised);

    // 2. Nascent Soul+ voluntary Duoshe possession of a CorpsePuppet.
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().realm = "nascent_soul".into();
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);
    let puppet = sim.spawn_creature("moss_jiangshi", GridPos::new(5, 3), false).unwrap();
    sim.world_mut().entity_mut(puppet).insert(CorpsePuppet {
        donor_id: 77,
        donor_name: "Iron Vessel".into(),
        donor_faction: "azure_cloud_sect".into(),
    });
    sim.possess_body(puppet).unwrap();
    assert!(sim.world().get::<DirectPlayerControl>(puppet).is_some());
    assert!(sim.world().get::<DirectPlayerControl>(player).is_none());
    assert_eq!(sim.world().get::<Cultivation>(puppet).unwrap().realm, "nascent_soul");

    // 3. Sentient Escaping Elixir from Crimson Core Elixir & Sealing Array auto-capture.
    let active_p = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();
    sim.world_mut().get_mut::<Cultivation>(active_p).unwrap().realm = "core_formation".into();
    sim.world_mut().get_mut::<sim_core::components::Inventory>(active_p).unwrap().capacity = 40.0;
    sim.spawn_item("bronze_pill_furnace", ppos).unwrap();
    for item_id in ["harvested_golden_core", "frost_lotus"] {
        let it = sim.spawn_item(item_id, ppos).unwrap();
        act(&mut sim, Action::PickUp(it));
    }
    let idx = sorted_recipes(sim.content())
        .iter()
        .position(|r| r.id == "brew_crimson_core_elixir")
        .unwrap() as u16;
    act(&mut sim, Action::Craft(idx));
    let fleeing_pill = sim
        .world()
        .iter_entities()
        .find(|er| er.get::<SentientPill>().is_some())
        .map(|er| er.id())
        .expect("crimson core elixir sprouts legs outside sealing array");
    let pill_pos = *sim.world().get::<GridPos>(fleeing_pill).unwrap();
    let chase_spot = Direction::ALL
        .iter()
        .map(|d| pill_pos.step(*d))
        .find(|p| sim.tile_map().is_walkable(*p))
        .unwrap();
    *sim.world_mut().get_mut::<GridPos>(active_p).unwrap() = chase_spot;
    sim.snatch_sentient_pill(fleeing_pill).unwrap();
    assert!(
        sim.inventory(active_p)
            .unwrap()
            .carried
            .iter()
            .any(|i| i.display_name.to_lowercase().contains("sealed heaven-grade spirit elixir"))
    );

    // Now brew inside an active Sealing Array -> auto-captures into bag immediately!
    let now_pos = sim.player_pos().unwrap();
    sim.spawn_item("bronze_pill_furnace", now_pos).unwrap();
    let banner = sim.spawn_item("sealing_array_banner", now_pos).unwrap();
    act(&mut sim, Action::PickUp(banner));
    act(&mut sim, Action::Use(banner));
    for item_id in ["harvested_golden_core", "frost_lotus"] {
        let it = sim.spawn_item(item_id, now_pos).unwrap();
        act(&mut sim, Action::PickUp(it));
    }
    act(&mut sim, Action::Craft(idx));
    assert!(log_text(&sim).contains("Sealing Array cages the fleeing elixir"));

    // 4. QiMishap: ReversedMeridians flips East move into West step; LeakySwordQi nicks chat partner (-1 HP).
    let pos_before = sim.player_pos().unwrap();
    sim.world_mut().entity_mut(active_p).insert(QiMishap {
        reversed_turns: 4,
        leaky_sword_turns: 4,
    });
    act(&mut sim, Action::Move(Direction::E));
    let pos_after = sim.player_pos().unwrap();
    assert_eq!(pos_after.x, pos_before.x - 1, "ReversedMeridians should invert East step into West");

    let bystander = sim.spawn_creature("villager", pos_after.step(Direction::E), false).unwrap();
    let hp_before = sim.world().get::<Health>(bystander).unwrap().current;
    act(&mut sim, Action::Talk(bystander));
    assert_eq!(sim.world().get::<Health>(bystander).unwrap().current, hp_before - 1);
}

#[test]
fn npc_skills_scale_across_all_realms_and_promotions() {
    let mut sim = Simulation::with_map(content(), 530, "azure_cloud_sect", room()).unwrap();
    let _player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    sim.advance_until_input();

    // 1. Mortal (1st realm) villagers, artisans, and bandits spawn with meaningful skills.
    let vill = sim.spawn_creature("villager", GridPos::new(3, 2), false).unwrap();
    let smith = sim.spawn_creature("blacksmith", GridPos::new(4, 2), false).unwrap();
    let bandit = sim.spawn_creature("jackal_bandit", GridPos::new(5, 2), false).unwrap();
    assert!(skill_level(sim.world(), vill, SkillId::Farming) >= 4);
    assert!(skill_level(sim.world(), smith, SkillId::SpiritForging) >= 7);
    let watch = sim.spawn_creature("militia_watchman", GridPos::new(5, 3), false).unwrap();
    assert!(skill_level(sim.world(), bandit, SkillId::BreathStealth) >= 4);
    assert!(skill_level(sim.world(), bandit, SkillId::Pickpocketing) >= 4);
    assert!(skill_level(sim.world(), watch, SkillId::SabreCleaving) >= 4);
    assert!(skill_level(sim.world(), watch, SkillId::SpearReach) >= 4);

    // 2. Mid-realms scale monotonically.
    let disc = sim.spawn_creature("sect_disciple", GridPos::new(6, 2), false).unwrap();
    let elder = sim.spawn_creature("sect_elder", GridPos::new(7, 2), false).unwrap();
    let abbot = sim.spawn_creature("monastic_abbot", GridPos::new(8, 2), false).unwrap();
    let anc = sim.spawn_creature("sealed_ancient_cultivator", GridPos::new(9, 2), false).unwrap();
    let l_disc = skill_level(sim.world(), disc, SkillId::Swordplay);
    let l_elder = skill_level(sim.world(), elder, SkillId::Swordplay);
    let l_abbot = skill_level(sim.world(), abbot, SkillId::IronFist);
    let l_anc = skill_level(sim.world(), anc, SkillId::Swordplay);
    assert!((14..=20).contains(&l_disc), "sect_disciple Swordplay={l_disc}");
    assert!((21..=28).contains(&l_elder), "sect_elder Swordplay={l_elder}");
    assert!((28..=36).contains(&l_abbot), "monastic_abbot IronFist={l_abbot}");
    assert!((36..=44).contains(&l_anc), "sealed_ancient_cultivator Swordplay={l_anc}");

    // 3. Upper & Immortal realms reach Lv.75..100 cleanly.
    let enf = sim.spawn_creature("heavenly_enforcer", GridPos::new(3, 4), false).unwrap();
    let guard = sim.spawn_creature("tianbing_guard", GridPos::new(4, 4), false).unwrap();
    let marshal = sim.spawn_creature("heavenly_marshal_warden", GridPos::new(5, 4), false).unwrap();
    let dragon = sim.spawn_creature("primordial_jade_horn_dragon", GridPos::new(6, 4), false).unwrap();
    let haotian = sim.spawn_creature("jade_sovereign_haotian", GridPos::new(7, 4), false).unwrap();
    assert!((75..=81).contains(&skill_level(sim.world(), enf, SkillId::Swordplay)));
    assert!((79..=85).contains(&skill_level(sim.world(), guard, SkillId::Swordplay)));
    assert!((89..=94).contains(&skill_level(sim.world(), marshal, SkillId::Swordplay)));
    assert!((95..=98).contains(&skill_level(sim.world(), dragon, SkillId::Swordplay)));
    let h_sw = skill_level(sim.world(), haotian, SkillId::Swordplay);
    let (h_uid, _, _) = active_unique_skill(sim.world(), haotian).expect("Haotian has signature skill");
    let h_sig = unique_skill_level(sim.world(), haotian, h_uid);
    assert!(h_sw >= 97, "Haotian Swordplay={h_sw}");
    assert!(h_sig >= 96, "Haotian signature={h_sig}");

    // 4. Promoting an existing NPC and syncing scales skills upward without duplicating unique skills.
    sim.world_mut().get_mut::<Cultivation>(elder).unwrap().realm = "nascent_soul".into();
    let sigs_before = sim.world().get::<sim_core::skills::LearnedSkills>(elder).unwrap().unique.len();
    sim_core::skills::sync_npc_skills_to_realm(sim.world_mut(), elder);
    let sigs_after = sim.world().get::<sim_core::skills::LearnedSkills>(elder).unwrap().unique.len();
    assert_eq!(sigs_before, sigs_after, "sync_npc_skills_to_realm must not duplicate signature skills");
    let l_elder_promoted = skill_level(sim.world(), elder, SkillId::Swordplay);
    assert!((36..=44).contains(&l_elder_promoted), "promoted elder Swordplay={l_elder_promoted}");

    // 5. Save/load hash determinism holds.
    let h = sim.state_hash();
    let saved = SaveGame::from_json(&sim.save().to_json()).unwrap();
    let mut loaded = Simulation::load(content(), &saved).unwrap();
    assert_eq!(loaded.state_hash(), h);
}
