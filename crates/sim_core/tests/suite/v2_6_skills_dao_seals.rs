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

    // Advance to Foundation Establishment with modest Sword Dao mastery -> flawed custom Martial Art draft.
    {
        let w = sim.world_mut();
        w.get_mut::<Cultivation>(player).unwrap().realm = "foundation_establishment".into();
        w.get_mut::<Cultivation>(player).unwrap().karma = 0;
        w.get_mut::<sim_core::components::DaoMastery>(player)
            .unwrap()
            .daos
            .insert("sword".into(), 60);
    }
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);
    sim.world_mut().get_mut::<sim_core::components::Qi>(player).unwrap().current = 60;

    let msg = sim
        .create_custom_art(CustomArtSpec {
            name: "Cracked Cloud Slash".into(),
            kind: CustomArtKind::MartialStrike,
            dao: "sword".into(),
            element: None,
            ..Default::default()
        })
        .unwrap();
    assert!(msg.contains("Cracked Cloud Slash"));
    let arts = sim.custom_arts_view();
    assert_eq!(arts.len(), 1);
    let art_id = arts[0].id.clone();
    let initial_flaws = arts[0].flaws.len();
    assert!(initial_flaws >= 1, "low comprehension draft should include at least one flaw");

    // Field-test art (or train Dao comprehension) and revise: strips flaws one at a time.
    sim.world_mut()
        .resource_mut::<CustomArtsRegistry>()
        .techniques
        .get_mut(&art_id)
        .unwrap()
        .practice_uses = 3;
    sim.world_mut().get_mut::<sim_core::components::Qi>(player).unwrap().current = 60;
    let rev_msg = sim.revise_custom_art(&art_id).unwrap();
    assert!(rev_msg.contains("purging") || rev_msg.contains("temper"));
    assert_eq!(sim.custom_arts_view()[0].flaws.len(), initial_flaws - 1);

    // Core Formation+ allows founding a full original Cultivation Method and transcribing onto a Jade Slip.
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().realm = "core_formation".into();
    sim.world_mut()
        .get_mut::<sim_core::components::DaoMastery>(player)
        .unwrap()
        .daos
        .insert("sword".into(), 230);
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);
    sim.world_mut().get_mut::<sim_core::components::Qi>(player).unwrap().current = 80;
    sim.world_mut().resource_mut::<CustomArtsRegistry>().next_forge_day = 0;
    sim.world_mut().resource_mut::<CustomArtsRegistry>().techniques.get_mut(&art_id).unwrap().flaws.clear();

    let meth_msg = sim
        .create_custom_art(CustomArtSpec {
            name: "Azure Sword Sutra".into(),
            kind: CustomArtKind::CultivationMethod,
            dao: "sword".into(),
            element: None,
            ..Default::default()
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

#[test]
fn arrays_overhaul_illusion_veil_custom_scriptures_resonances_and_array_eyes() {
    use sim_core::crafts::{
        FormationAction, GrandResonance, deploy_formation, detect_grand_resonances,
        formation_bonuses_at, formation_flag_item_for, tick_crafts,
    };
    use sim_core::components::DisplayName;
    use sim_core::dao_creation::{CustomArtKind, CustomArtSpec};
    use sim_core::scene_popups::{ScenePopupQueue, VfxEvent};

    let mut sim = Simulation::with_map(content(), 2690, "market_town", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(7, 3), true).unwrap();
    let ppos = sim.player_pos().unwrap();

    // 1. IllusionVeil deploys with >= 12 charges and works AWAY from any Spirit Vein!
    deploy_formation(sim.world_mut(), player, "hermit_illusion_veil").expect("deploy illusion veil");
    let veil_e = sim
        .world_mut()
        .query::<(sim_core::Entity, &PlacedFormation)>()
        .iter(sim.world())
        .find(|(_, pf)| pf.def_id == "hermit_illusion_veil")
        .unwrap()
        .0;
    assert!(sim.world().get::<PlacedFormation>(veil_e).unwrap().charges >= 12);
    assert!(sim_core::dongfu::has_active_illusion_veil(sim.world()), "IllusionVeil must work off Spirit Vein");

    // 2. Heaven-Locking Prison resonance links SealingArray + IllusionVeil.
    deploy_formation(sim.world_mut(), player, "nine_chain_suppression_seal").expect("deploy 9-chain");
    let seal_e = sim
        .world_mut()
        .query::<(sim_core::Entity, &PlacedFormation)>()
        .iter(sim.world())
        .find(|(_, pf)| pf.def_id == "nine_chain_suppression_seal")
        .unwrap()
        .0;
    assert!(
        detect_grand_resonances(sim.world()).iter().any(|(r, _)| *r == GrandResonance::HeavenLockingPrison),
        "SealingArray + IllusionVeil within 4 tiles must activate HeavenLockingPrison"
    );

    // 3. Dismantling nine_chain_suppression_seal returns exact item nine_chain_seal_banner (no downgrade!).
    assert_eq!(formation_flag_item_for(sim.world(), "nine_chain_suppression_seal"), "nine_chain_seal_banner");
    sim.sealing_array_action(seal_e, SealingArrayAction::Dismantle).expect("dismantle 9-chain");
    let got_9chain = sim.world().get::<sim_core::components::Inventory>(player).unwrap().items.iter().any(|&it| {
        sim.world().get::<sim_core::components::ItemKind>(it).is_some_and(|k| k.0 == "nine_chain_seal_banner")
    });
    assert!(got_9chain, "dismantle must return exact nine_chain_seal_banner item");

    // 4. Custom Cultivation Scripture benefits from Five-Element gathering arrays + FiveElementCycle + ArrayComprehension scaling.
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().realm = "core_formation".into();
    sim.world_mut().get_mut::<sim_core::components::DaoMastery>(player).unwrap().daos.insert("sword".into(), 260);
    sim.world_mut().get_mut::<sim_core::components::Qi>(player).unwrap().max = 120;
    sim.world_mut().get_mut::<sim_core::components::Qi>(player).unwrap().current = 120;
    sim.create_custom_art(CustomArtSpec {
        name: "Blazing Sword Canon".into(),
        kind: CustomArtKind::CultivationMethod,
        dao: "sword".into(),
        element: Some(sim_core::content::Element::Fire),
        ..Default::default()
    }).expect("forge fire scripture");
    {
        let mut sk = sim.world_mut().get_mut::<sim_core::skills::LearnedSkills>(player).unwrap();
        sk.core.entry(SkillId::ArrayComprehension).or_default().level = 10;
    }
    deploy_formation(sim.world_mut(), player, "fire_gathering_array").expect("deploy fire");
    let (fire_med_pct, _) = formation_bonuses_at(sim.world(), player);
    assert!(fire_med_pct >= 85, "fire custom scripture + Lv10 array skill expected >=85%, got {fire_med_pct}");

    deploy_formation(sim.world_mut(), player, "water_gathering_array").expect("deploy water");
    deploy_formation(sim.world_mut(), player, "wood_gathering_array").expect("deploy wood");
    assert!(
        detect_grand_resonances(sim.world()).iter().any(|(r, _)| *r == GrandResonance::FiveElementCycle),
        "Fire+Water+Wood gathering flags must trigger FiveElementCycle"
    );
    let (cycle_med_pct, _) = formation_bonuses_at(sim.world(), player);
    assert!(cycle_med_pct >= fire_med_pct + 60, "FiveElementCycle must grant +60% cultivation speed");

    // 5. Iron-Thunder Bastion + Nine-Palace God-Slaying Array hits multiple foes, emits VFX, and persists for 3 surges!
    deploy_formation(sim.world_mut(), player, "defensive_ward_array").expect("deploy ward");
    deploy_formation(sim.world_mut(), player, "nine_palace_god_slaying_array").expect("deploy god-slaying");
    assert!(
        detect_grand_resonances(sim.world()).iter().any(|(r, _)| *r == GrandResonance::IronThunderBastion),
        "Ward + God-Slaying must trigger IronThunderBastion"
    );
    let god_e = sim
        .world_mut()
        .query::<(sim_core::Entity, &PlacedFormation)>()
        .iter(sim.world())
        .find(|(_, pf)| pf.def_id == "nine_palace_god_slaying_array")
        .unwrap()
        .0;
    assert_eq!(sim.world().get::<PlacedFormation>(god_e).unwrap().charges, 3, "God-Slaying must start with 3 surges");
    let f1 = sim.spawn_creature("jackal_bandit", GridPos::new(ppos.x + 1, ppos.y), false).unwrap();
    let f2 = sim.spawn_creature("jackal_bandit", GridPos::new(ppos.x - 1, ppos.y), false).unwrap();
    sim.world_mut().get_mut::<Health>(f1).unwrap().max = 500;
    sim.world_mut().get_mut::<Health>(f1).unwrap().current = 500;
    sim.world_mut().get_mut::<Health>(f2).unwrap().max = 500;
    sim.world_mut().get_mut::<Health>(f2).unwrap().current = 500;
    sim.world_mut().resource_mut::<ScenePopupQueue>().drain_vfx();
    tick_crafts(sim.world_mut());
    sim_core::systems::process_events(sim.world_mut());
    assert!(sim.world().get::<Health>(f1).unwrap().current < 500, "God-Slaying must strike foe 1");
    assert!(sim.world().get::<Health>(f2).unwrap().current < 500, "God-Slaying must strike foe 2 (AoE)");
    assert_eq!(sim.world().get::<PlacedFormation>(god_e).unwrap().charges, 2, "God-Slaying must retain 2 surges after first volley");
    let vfx = sim.world_mut().resource_mut::<ScenePopupQueue>().drain_vfx();
    assert!(vfx.iter().any(|e| matches!(e, VfxEvent::Beam { .. })), "God-Slaying must emit Beam VFX");
    assert!(vfx.iter().any(|e| matches!(e, VfxEvent::CameraPulse { .. })), "God-Slaying must emit CameraPulse");

    // 6. formation_zone_views() exposes ley-line links & resonance badges.
    sim.refresh_vision();
    let zones = sim.formation_zone_views();
    assert!(zones.iter().any(|z| z.badge == "5-Elem" && !z.links.is_empty()), "expected 5-Elem zone with links");
    assert!(zones.iter().any(|z| z.badge == "Bastion"), "expected Bastion zone badge");

    // 7. Hostile Array Eye can be cracked with ArrayComprehension for Spirit Stones + Seal Dao insight.
    let eye_e = sim
        .world_mut()
        .spawn((
            StableId(99_999),
            ppos,
            DisplayName("Hostile Thunder Array Eye".into()),
            PlacedFormation {
                def_id: "lightning_trap_array".into(),
                owner_id: 0,
                charges: 2,
                spirit_stones: 0,
                siphon_qi: false,
                ancient_seal: false,
                array_skill: 5,
                hostile_array: true,
            },
        ))
        .id();
    // Lv 14 guarantees 100% crack chance ((45 + 14*4) >= 100).
    sim.world_mut().get_mut::<sim_core::skills::LearnedSkills>(player).unwrap().core.entry(SkillId::ArrayComprehension).or_default().level = 14;
    let crack_msg = sim.formation_action(eye_e, FormationAction::CrackArrayEye).expect("crack array eye");
    assert!(crack_msg.contains("Cracked the Array Eye"), "{crack_msg}");
    assert!(sim.world().get_entity(eye_e).is_err(), "cracked array eye must be despawned");

    // 8. Unified formation_action Dismantle returns exact spirit_array_flag / wood_array_flag.
    let wood_e = sim
        .world_mut()
        .query::<(sim_core::Entity, &PlacedFormation)>()
        .iter(sim.world())
        .find(|(_, pf)| pf.def_id == "wood_gathering_array")
        .unwrap()
        .0;
    sim.formation_action(wood_e, FormationAction::Dismantle).expect("dismantle wood");
    let got_wood = sim.world().get::<sim_core::components::Inventory>(player).unwrap().items.iter().any(|&it| {
        sim.world().get::<sim_core::components::ItemKind>(it).is_some_and(|k| k.0 == "wood_array_flag")
    });
    assert!(got_wood, "dismantle must return exact wood_array_flag item");
}

#[test]
fn grandpa_ring_equipped_bailout_trust_calm_nourish_aid_and_save_roundtrip() {
    use sim_core::components::{Body, CurrencyKind, Inventory, Qi, Wallet};
    use sim_core::save::SaveGame;
    let mut sim = Simulation::with_map(content(), 55, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(4, 3), true).unwrap();
    sim.advance_until_input();
    let ppos = sim.player_pos().unwrap();

    // Give spirit stones and incense, spawn ring and equip onto ring slot.
    sim.world_mut().get_mut::<Wallet>(player).unwrap().add(CurrencyKind::SpiritStone, 8);
    let ring = sim.spawn_item("ancient_soul_ring", ppos).unwrap();
    sim.world_mut().entity_mut(ring).remove::<GridPos>();
    if let Some(mut inst) = sim.world_mut().get_mut::<ItemInstance>(ring)
        && let Some(ref mut rs) = inst.ring_soul
    {
        rs.malicious = false;
        rs.erosion = 20;
        rs.trust = 20;
        rs.revealed_nature = false;
    }
    let mut equipped_ok = false;
    if let Some(mut body) = sim.world_mut().get_mut::<Body>(player)
        && let Some(slot) = body.parts.iter_mut().find(|p| p.kind == "ring" && p.equipped.is_none())
    {
        slot.equipped = Some(ring);
        equipped_ok = true;
    }
    assert!(equipped_ok, "ancient_soul_ring must equip onto a ring finger slot");
    assert!(
        sim_core::possession::find_all_ring_souls(sim.world(), player)
            .iter()
            .any(|(e, eq, _)| *e == ring && *eq),
        "equipped ring must be found"
    );

    // Bailout works while WORN (no longer requires loose pack!).
    sim.world_mut().get_mut::<Health>(player).unwrap().current = 1;
    assert!(sim_core::possession::try_ring_bailout(sim.world_mut(), player));
    assert!(sim.world().get::<Health>(player).unwrap().current >= 1);
    let ero_after_bail = sim.world().get::<ItemInstance>(ring).unwrap().ring_soul.as_ref().unwrap().erosion;
    assert_eq!(ero_after_bail, 50);

    // CalmErosion lowers erosion & reveals nature.
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().heart_demon = 12;
    sim.ring_soul_action(ring, RingSoulAction::CalmErosion).unwrap();
    {
        let rs = sim.world().get::<ItemInstance>(ring).unwrap().ring_soul.as_ref().unwrap();
        assert_eq!(rs.erosion, 20);
        assert!(rs.revealed_nature);
    }

    // NourishMentor x2 raises trust from 20 -> 70 (>= 60 unlocks breakthrough aid).
    sim.ring_soul_action(ring, RingSoulAction::NourishMentor).unwrap();
    sim.ring_soul_action(ring, RingSoulAction::NourishMentor).unwrap();
    assert!(sim.world().get::<ItemInstance>(ring).unwrap().ring_soul.as_ref().unwrap().trust >= 60);

    // BorrowPower scales with high max_hp / max_qi.
    sim.world_mut().get_mut::<Health>(player).unwrap().max = 90;
    sim.world_mut().get_mut::<Health>(player).unwrap().current = 10;
    sim.world_mut().get_mut::<Qi>(player).unwrap().max = 90;
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = 10;
    sim.ring_soul_action(ring, RingSoulAction::BorrowPower).unwrap();
    assert!(sim.world().get::<Health>(player).unwrap().current >= 40, "scaled BorrowPower HP");
    assert!(sim.world().get::<Qi>(player).unwrap().current >= 40, "scaled BorrowPower Qi");

    // MentorBreakthroughAid grants +12 breakthrough_aid once.
    sim.ring_soul_action(ring, RingSoulAction::MentorBreakthroughAid).unwrap();
    assert_eq!(sim.world().get::<Cultivation>(player).unwrap().breakthrough_aid, 12);
    assert!(sim.world().get::<ItemInstance>(ring).unwrap().ring_soul.as_ref().unwrap().breakthrough_aid_used);
    assert!(sim.ring_soul_action(ring, RingSoulAction::MentorBreakthroughAid).is_err());

    // Save/load roundtrip preserves trust, revealed_nature, breakthrough_aid_used, erosion.
    let rs_before = sim.world().get::<ItemInstance>(ring).unwrap().ring_soul.clone().unwrap();
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    let lp = loaded.player().unwrap();
    let lrings = sim_core::possession::find_all_ring_souls(loaded.world(), lp);
    assert_eq!(lrings.len(), 1);
    assert!(lrings[0].1, "ring remains equipped after load");
    assert_eq!(lrings[0].2.trust, rs_before.trust);
    assert_eq!(lrings[0].2.erosion, rs_before.erosion);
    assert_eq!(lrings[0].2.revealed_nature, rs_before.revealed_nature);
    assert_eq!(lrings[0].2.breakthrough_aid_used, rs_before.breakthrough_aid_used);
    let _ = loaded.world().get::<Inventory>(lp);
}
