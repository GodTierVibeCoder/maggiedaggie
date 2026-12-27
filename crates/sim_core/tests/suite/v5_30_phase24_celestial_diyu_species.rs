//! Phase 24 (`v0.5.30`): Celestial Comedy, Living Diyu & Species Clashes.
//! Eight deterministic tests covering seeds `25001..=25008`.

use sim_core::components::*;
use sim_core::content::load_mods_dir;
use sim_core::continuity::is_legally_dead_tax_exempt;
use sim_core::destiny::DestinyFate;
use sim_core::diyu_celestial::CelestialDiyuAction;
use sim_core::furniture::{BuriedWineJar, HomesteadState};
use sim_core::heaven_court_depth::{CelestialRaidKind, HeavenCourtAction, HeavenCourtDepthState};
use sim_core::immortal::ImmortalState;
use sim_core::mortal_empire::{CapitalGateChoice, CivilRank, ImperialAction, MortalEmpireState};
use sim_core::nemesis::{NemesisBoard, NemesisMark, NemesisRecord, NemesisStatus};
use sim_core::species::{NonHumanState, PlayableSpecies, is_socially_disguised};
use sim_core::surfaces::{SurfaceKind, SurfaceMap};
use sim_core::titles_epithets::EarnedTitles;
use sim_core::world_sim::SiteKind;
use sim_core::worldgen::ContinentSize;
use sim_core::{Action, GridPos, Simulation, Tile, TileMap, WorldConfig};
use std::path::Path;

fn make_sim(seed: u64) -> Simulation {
    let reg = load_mods_dir(Path::new("../../mods")).expect("load mods");
    Simulation::new(
        reg,
        WorldConfig {
            seed,
            continent_size: ContinentSize::Compact,
            ..Default::default()
        },
    )
    .expect("create sim")
}

#[test]
fn bimawen_stables_qilin_manure_and_cloud_horse_stampede() {
    let mut sim = make_sim(25001);
    sim.advance_until_input();
    let player = sim.player().unwrap();
    sim.world_mut().resource_mut::<ImmortalState>().ascended = true;
    sim.world_mut().resource_mut::<ImmortalState>().office = Some("bimawen_cloud_stable_keeper".to_string());

    // Rank-0 office must exist in core offices.toml.
    let office = sim.content().offices.get("bimawen_cloud_stable_keeper").expect("bimawen office");
    assert_eq!(office.rank, 0);

    let muck_msg = sim.muck_cloud_stables().expect("muck stables");
    assert!(muck_msg.contains("Fiery Qilin Manure"));
    assert_eq!(sim.heaven_depth().stable_manure_mucked, 1);
    assert!(sim.heaven_depth().lord_dossiers[0].inspected, "eavesdropping inspects dossier");

    let manure_count = sim
        .world()
        .get::<Inventory>(player)
        .unwrap()
        .items
        .iter()
        .filter(|&&it| sim.world().get::<ItemKind>(it).is_some_and(|k| k.0 == "qilin_manure_fuel"))
        .count();
    assert_eq!(manure_count, 2);

    // Spawn a hostile near player and throw Qilin Manure to verify 3x3 fire burst!
    let ppos = sim.player_pos().unwrap();
    let target_pos = GridPos::new(ppos.x + 2, ppos.y);
    sim.world_mut().resource_mut::<TileMap>().set(target_pos, Tile::Floor);
    let foe = sim.spawn_creature("jackal_bandit", target_pos, false).expect("spawn bandit");
    let hp_before = sim.world().get::<Health>(foe).unwrap().current;
    let manure = sim
        .world()
        .get::<Inventory>(player)
        .unwrap()
        .items
        .iter()
        .copied()
        .find(|&it| sim.world().get::<ItemKind>(it).is_some_and(|k| k.0 == "qilin_manure_fuel"))
        .unwrap();
    sim.refresh_vision();
    sim_core::items::handle_thrown(sim.world_mut(), player, manure, target_pos);
    assert!(sim.world().resource::<SurfaceMap>().0.get(&target_pos).is_some_and(|c| c.kind == SurfaceKind::Fire));
    sim_core::systems::process_events(sim.world_mut());
    let hp_after = sim.world().get::<Health>(foe).map_or(0, |h| h.current);
    assert!(hp_after < hp_before);

    let unlatch_msg = sim.unlatch_cloud_stables().expect("unlatch stables");
    assert!(unlatch_msg.contains("stampede"));
    assert!(sim.heaven_depth().cloud_stables_unlatched);
    assert!(
        sim.world()
            .get::<EarnedTitles>(player)
            .is_some_and(|et| et.true_epithets.iter().any(|e| e.id == "great_sage_stable_menace"))
    );
}

#[test]
fn playable_peach_banquet_sabotage_spike_and_table_flip_into_heist() {
    let mut sim = make_sim(25002);
    sim.dev_sandbox_action("demo_phase24_celestial", "").unwrap();
    sim.enter_peach_banquet_hall().expect("enter banquet hall");
    assert_eq!(
        sim.heaven_depth().active_raid.as_ref().map(|r| r.kind),
        Some(CelestialRaidKind::MillennialPeachBanquet)
    );
    assert!(sim.zone_name().contains("Peach Banquet"));
    let player = sim.player().unwrap();
    let has_crabapple_gift = sim
        .world()
        .get::<Inventory>(player)
        .unwrap()
        .items
        .iter()
        .any(|&it| sim.world().get::<ItemKind>(it).is_some_and(|k| k.0 == "dried_spirit_herb"));
    assert!(has_crabapple_gift, "Rank-0 Bimawen receives behind-the-pillar crabapple seat");

    sim.banquet_sabotage_action("seating").expect("sabotage seating");
    assert!(sim.heaven_depth().banquet_seating_sabotaged);
    sim.banquet_sabotage_action("spike_nectar").expect("spike nectar");
    assert!(sim.heaven_depth().banquet_nectar_spiked);
    let flipped = sim.banquet_sabotage_action("flip_table").expect("flip table");
    assert!(flipped.contains("TABLE FLIPPED"));
    assert!(sim.heaven_depth().banquet_table_flipped);
    assert_eq!(
        sim.heaven_depth().active_raid.as_ref().map(|r| r.kind),
        Some(CelestialRaidKind::YaochiBaguaHeist)
    );
    sim.heaven_court_action(HeavenCourtAction::LootCelestialVaultFixture)
        .expect("loot vault after flipping banquet table");
    assert_eq!(sim.heaven_depth().yaochi_heists_won, 1);
}

#[test]
fn time_dilation_wine_arbitrage_celestial_irs_and_nepotism_backfire() {
    let mut sim = make_sim(25003);
    sim.dev_sandbox_action("demo_phase9_heaven", "").unwrap();
    sim.world_mut().resource_mut::<HomesteadState>().buried_wines.push(BuriedWineJar {
        id: 1,
        label: "Test Jar".to_string(),
        buried_day: 0,
        dilation_bonus_days: 0,
    });
    sim.celestial_diyu_action(CelestialDiyuAction::SetCrossWorldTimeDilation(60)).unwrap();
    sim.submit(Action::Seclude(1));
    sim.advance_until_input();
    let aged = sim.world().resource::<HomesteadState>().buried_wines[0].years_aged(1);
    assert!(aged >= 6, "1:60 dilation ages buried mortal wine jars rapidly (got {aged} cellar yrs)");

    // Overdue IRS heat spawns Celestial IRS Tax Auditor and Tax-Exempt Shrine waives it.
    sim.world_mut().resource_mut::<HeavenCourtDepthState>().quota_enforcer_heat = 80;
    sim.world_mut().resource_mut::<HeavenCourtDepthState>().last_law_tick_day = 0;
    sim.world_mut().resource_mut::<sim_core::systems::GameTime>().ticks += sim_core::systems::TICKS_PER_DAY * 2;
    sim_core::heaven_court_depth::tick_heaven_planar_laws(sim.world_mut());
    let has_irs = sim.world().iter_entities().any(|er| {
        er.get::<DisplayName>().is_some_and(|dn| dn.0 == "Celestial IRS Tax Auditor")
    });
    assert!(has_irs, "quota heat >= 60 should dispatch Celestial IRS Tax Auditor");
    sim.world_mut().resource_mut::<sim_core::diyu_celestial::CelestialDiyuState>().incense_power = 20;
    sim.claim_tax_exempt_shrine().expect("claim tax exempt shrine");
    assert!(sim.heaven_depth().tax_exempt_shrine_active);
    assert_eq!(sim.heaven_depth().quota_enforcer_heat, 40);

    // Fengshen nepotism opens a dynamic Censorate dossier on the appointee.
    let before = sim.heaven_depth().lord_dossiers.len();
    sim.heaven_court_action(HeavenCourtAction::AppointFengshenKin {
        office_id: "thunder_patrol_envoy".to_string(),
        kin_idx: 0,
    })
    .unwrap();
    assert_eq!(sim.heaven_depth().lord_dossiers.len(), before + 1);
}

#[test]
fn living_diyu_jailbreak_sin_mirror_roast_joss_bribe_and_meng_po_soup_splash() {
    let mut sim = make_sim(25004);
    sim.advance_until_input();
    let player = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();
    let joss = sim.spawn_item("counterfeit_joss_paper", ppos).unwrap();
    sim.world_mut().entity_mut(joss).remove::<GridPos>();
    sim.world_mut().get_mut::<Inventory>(player).unwrap().items.push(joss);

    sim.enter_living_diyu_jailbreak().expect("enter living diyu");
    assert!(sim.diyu_continuity().in_diyu_trial);
    assert!(sim.diyu_continuity().living_rescue_mode);

    let roast = sim.trigger_karmic_sin_mirror_roast().expect("sin mirror roast");
    assert!(roast.contains("SIN-MIRROR ROAST") || roast.contains("clean conscience"));
    assert!(sim.diyu_continuity().sin_mirror_roasted);

    sim.bribe_diyu_warden_joss().expect("bribe wardens with joss paper");
    sim.bottle_meng_po_soup().expect("bottle meng po soup");
    assert_eq!(sim.diyu_continuity().meng_po_bottles_taken, 1);

    // Kill Room 3 boss and complete living Diyu rescue!
    let bosses: Vec<_> = sim
        .world()
        .iter_entities()
        .filter(|er| er.contains::<HostileAi>() && er.get::<GridPos>().is_some_and(|p| p.x >= 35))
        .map(|er| er.id())
        .collect();
    for b in bosses {
        sim.world_mut().entity_mut(b).insert(Dead);
    }
    let done = sim.complete_diyu_revival().expect("complete living diyu rescue");
    assert!(done.contains("Living Diyu jailbreak complete"));
    assert!(!sim.diyu_continuity().in_diyu_trial);
    assert!(!sim.diyu_continuity().living_rescue_mode);

    // Throw Bottled Meng Po Soup onto a hostile Nemesis -> grudge wiped to 0!
    let p2 = sim.player().unwrap();
    let ppos2 = sim.player_pos().unwrap();
    let npos = GridPos::new(ppos2.x + 2, ppos2.y);
    sim.world_mut().resource_mut::<TileMap>().set(npos, Tile::Floor);
    let rival = sim.spawn_creature("jackal_bandit", npos, false).unwrap();
    let nid = {
        let mut nb = sim.world_mut().resource_mut::<NemesisBoard>();
        nb.enabled = true;
        let id = nb.next_id.max(1);
        nb.next_id = id + 1;
        nb.records.push(NemesisRecord {
            id,
            name: "Elder Revenge".to_string(),
            epithet: "Bitter".to_string(),
            creature: "jackal_bandit".to_string(),
            faction: "black_wind_bandits".to_string(),
            rank: 3,
            level: 4,
            grudge: 90,
            personality: Vec::new(),
            persona: None,
            portrait: None,
            traits: Vec::new(),
            revealed: 0,
            scars: Vec::new(),
            history: Vec::new(),
            status: NemesisStatus::Active,
            trophies: Vec::new(),
            knows_player: true,
            times_beat_player: 0,
            times_fled: 0,
            cheated_death: 0,
            encounters: 1,
            adapted_element: None,
            blood_brother: None,
        });
        id
    };
    sim.world_mut().entity_mut(rival).insert(NemesisMark(nid));
    let soup = sim
        .world()
        .get::<Inventory>(p2)
        .unwrap()
        .items
        .iter()
        .copied()
        .find(|&it| sim.world().get::<ItemKind>(it).is_some_and(|k| k.0 == "bottled_meng_po_soup"))
        .expect("bottled soup retained after living rescue");
    sim.refresh_vision();
    sim_core::items::handle_thrown(sim.world_mut(), p2, soup, npos);
    assert!(sim.world().get::<HostileAi>(rival).is_none());
    assert!(sim.world().get::<NeutralAi>(rival).is_some());
    assert_eq!(sim.world().resource::<NemesisBoard>().records.iter().find(|r| r.id == nid).unwrap().grudge, 0);
}

#[test]
fn spilled_sleeve_reincarnation_past_life_flashback_and_legally_dead_tax_loophole() {
    let mut sim = make_sim(25005);
    sim.advance_until_input();
    let player = sim.player().unwrap();
    sim.world_mut().entity_mut(player).insert(Techniques(vec!["palm_strike".to_string()]));
    sim.world_mut().get_mut::<Health>(player).unwrap().current = 0;
    sim.world_mut().entity_mut(player).insert(Dead);

    let msg = sim.death_drink_meng_po_spilled_sleeve().expect("spilled sleeve");
    assert!(msg.contains("100% memories"));
    let new_p = sim.player().unwrap();
    assert_eq!(sim.world().get::<Persona>(new_p).unwrap().age, 16);
    assert!(sim.world().get::<Techniques>(new_p).unwrap().0.contains(&"palm_strike".to_string()));
    assert!(is_legally_dead_tax_exempt(sim.world()));

    // Capital Gate toll waived for legally deceased citizens!
    let cap_id = sim
        .world_state()
        .sites
        .iter()
        .find(|s| s.kind == SiteKind::ImperialCapital)
        .unwrap()
        .id;
    sim.travel_to_site(cap_id).unwrap();
    let p_cap = sim.player().unwrap();
    sim.world_mut().get_mut::<Wallet>(p_cap).unwrap().copper = 0;
    let gate_msg = sim
        .imperial_action(ImperialAction::ClearCapitalGate {
            inner_palace: false,
            choice: CapitalGateChoice::PayToll,
        })
        .expect("legally dead toll waiver");
    assert!(gate_msg.contains("Deceased in Diyu"));

    // Past-life Nemesis recognition freezes nearby Nemesis for 2 turns.
    let ppos = sim.player_pos().unwrap();
    let npos = GridPos::new(ppos.x + 2, ppos.y);
    sim.world_mut().resource_mut::<TileMap>().set(npos, Tile::Floor);
    let nem = sim.spawn_creature("jackal_bandit", npos, false).unwrap();
    sim.world_mut().entity_mut(nem).insert(NemesisMark(77));
    sim.world_mut().resource_mut::<sim_core::systems::GameTime>().ticks = 10;
    sim_core::goldmine::tick_phase24_celestial_and_species(sim.world_mut());
    assert_eq!(sim.world().get::<CombatStatus>(nem).unwrap().stunned_turns, 2);
}

#[test]
fn species_culture_clash_blade_limb_bolting_shade_umbrella_and_gear_oil() {
    let mut sim = make_sim(25006);
    sim.advance_until_input();
    let player = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();

    // Sword Spirit bolts into Bronze Automaton's aux_hand_5 slot & signs Mohist accord.
    sim.world_mut().entity_mut(player).insert(NonHumanState::new(PlayableSpecies::SwordSpirit));
    sim.sign_mohist_non_consumption_accord().expect("mohist accord");
    assert!(sim.world().get::<NonHumanState>(player).unwrap().non_consumption_accord);

    let auto_pos = GridPos::new(ppos.x + 1, ppos.y);
    sim.world_mut().resource_mut::<TileMap>().set(auto_pos, Tile::Floor);
    let auto_e = sim.spawn_creature("villager", auto_pos, false).unwrap();
    sim.world_mut()
        .entity_mut(auto_e)
        .remove::<HostileAi>()
        .insert((NeutralAi, NonHumanState::new(PlayableSpecies::BronzeAutomaton)));
    let bolt_msg = sim.bolt_sword_spirit_into_automaton(0).expect("bolt into automaton");
    assert!(bolt_msg.contains("aux_hand_5"));
    assert!(sim.world().get::<NonHumanState>(player).unwrap().riding_wielder);

    // Yin Ghost biting a Bronze Automaton corpse chips fang & spills flammable Rancid Gear-Oil.
    sim.world_mut().entity_mut(player).insert(NonHumanState::new(PlayableSpecies::YinGhost));
    let stitch_pos = sim.player_pos().unwrap();
    let corpse_pos = GridPos::new(stitch_pos.x, stitch_pos.y + 1);
    sim.world_mut().resource_mut::<TileMap>().set(corpse_pos, Tile::Floor);
    let c_ent = sim.spawn_creature("villager", corpse_pos, false).unwrap();
    sim.world_mut().entity_mut(c_ent).insert((
        Dead,
        Corpse { decay_ticks: 0, harvested: 0 },
        NonHumanState::new(PlayableSpecies::BronzeAutomaton),
    ));
    let stitch_msg = sim.stitch_corpse_flesh(c_ent).expect("bite automaton corpse");
    assert!(stitch_msg.contains("Rancid Gear-Oil"));
    assert!(sim.world().resource::<SurfaceMap>().0.get(&stitch_pos).is_some_and(|c| c.kind == SurfaceKind::AlcoholSpill));

    // Species citizenship decree makes non-human legally disguised everywhere.
    assert!(!is_socially_disguised(sim.world(), player));
    sim.world_mut().resource_mut::<MortalEmpireState>().player_is_emperor = true;
    sim.issue_imperial_special_decree("species_citizenship", "yin_ghost").unwrap();
    assert!(is_socially_disguised(sim.world(), player));
}

#[test]
fn fake_god_shrine_franchise_true_body_floor_crack_stele_graffiti_and_hr_recruiter() {
    let mut sim = make_sim(25007);
    sim.dev_sandbox_action("demo_phase24_celestial", "").unwrap();
    let player = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();

    // Franchise the Weasel-Yao shrine!
    let fr = sim.resolve_fake_god_shrine(0, true).expect("franchise weasel");
    assert!(fr.contains("Franchised"));
    assert!(sim.heaven_depth().franchised_weasel_shrines.contains(&0));

    // Carve cheeky Dao-graffiti on Ascension Stele!
    let graf = sim_core::crucible_soul_depth::vandalize_ascension_stele(&mut sim, player, ppos)
        .expect("vandalize stele");
    assert!(graf.contains("Sword-Intent Phantom"));
    assert_eq!(sim.heaven_depth().stele_graffiti_count, 1);

    // Defeating 3 Earth-Bound Suppression Envoys triggers Celestial HR Recruiter bonus!
    sim.world_mut().resource_mut::<ImmortalState>().earth_bound_sovereign = true;
    let merit_before = sim.immortal_state().merit;
    for _ in 0..3 {
        let env = sim.world_mut().spawn(CreatureKind("karma_chain_enforcer".to_string())).id();
        sim_core::immortal::on_immortal_enemy_slain(sim.world_mut(), env, Some(player));
        sim.world_mut().despawn(env);
    }
    assert!(sim.heaven_depth().celestial_hr_recruiter_sent);
    assert_eq!(sim.immortal_state().merit, merit_before + 100);

    // True-Body unsuppressed step cracks WoodFloor into Floor.
    sim.heaven_court_action(HeavenCourtAction::DescendToMortalJianghu { as_avatar: false }).unwrap();
    let p2 = sim.player().unwrap();
    let wood_tile = GridPos::new(5, 5);
    sim.world_mut().resource_mut::<TileMap>().set(wood_tile, Tile::WoodFloor);
    sim_core::heaven_court_depth::on_true_body_step(sim.world_mut(), p2, wood_tile);
    assert_eq!(sim.world().resource::<TileMap>().get(wood_tile), Tile::Floor);
}

#[test]
fn imperial_soap_opera_jinshi_cheating_species_citizenship_and_xinmo_edict() {
    let mut sim = make_sim(25008);
    sim.advance_until_input();
    let player = sim.player().unwrap();

    // Eunuch & consort drift reaches crisis >= 110 deterministically over time.
    let e_before = sim.mortal_empire().eunuch_influence;
    sim_core::mortal_empire::tick_dynasty_day(sim.world_mut(), 4);
    assert_eq!(sim.mortal_empire().eunuch_influence, e_before + 2);

    // Start Jinshi Exam and cheat with Mute-Vow Zen Glare!
    let mut df = DestinyFate::default();
    df.flaws.insert("mute_vow".to_string());
    sim.world_mut().entity_mut(player).insert(df);
    sim.imperial_action(ImperialAction::StartJinshiExam).unwrap();
    let glare = sim.jinshi_exam_trick("zen_glare").expect("zen glare jinshi");
    assert!(glare.contains("silent Zen glare"));
    assert!(
        sim.world()
            .get::<EarnedTitles>(player)
            .is_some_and(|et| et.true_epithets.iter().any(|e| e.id == "zen_glare_laureate"))
    );

    // Qi-tax decree against a hostile sect works as Emperor.
    sim.world_mut().resource_mut::<MortalEmpireState>().civil_rank = CivilRank::SixMinistriesLord;
    sim.issue_imperial_special_decree("qi_tax_sect", "azure_cloud_sect").unwrap();
    assert_eq!(sim.mortal_empire().taxed_sect_faction.as_deref(), Some("azure_cloud_sect"));

    // Heart-Demon Throne Edict works when riding/seizing a vessel.
    sim.world_mut().entity_mut(player).insert(NonHumanState::new(PlayableSpecies::HeartDemon));
    sim.world_mut().resource_mut::<MortalEmpireState>().player_is_emperor = true;
    {
        let mut ap = sim.world_mut().resource_mut::<sim_core::ascension_paths::AscensionPathsState>();
        ap.xinmo.seized_body = true;
        ap.xinmo.masquerade = 60;
    }
    let edict = sim.issue_heart_demon_throne_edict(0).expect("heart demon throne edict");
    assert!(edict.contains("bamboo hats"));
    assert!(sim.mortal_empire().heart_demon_throne_coup);

    // Save/Load round-trip preserves all Phase 24 fields cleanly.
    let json = sim.save().to_json();
    let loaded = sim_core::SaveGame::from_json(&json).expect("deserialize phase 24 save");
    assert!(loaded.mortal_empire.heart_demon_throne_coup);
    assert_eq!(loaded.mortal_empire.taxed_sect_faction.as_deref(), Some("azure_cloud_sect"));
}
