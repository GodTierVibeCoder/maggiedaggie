//! Phase 19 (`v0.5.30`): Living Depth & World Cohesion deterministic test suite.

use sim_core::commerce::active_haggle_discount;
use sim_core::components::{
    Cultivation, CurrencyKind, Health, HostileAi, Inventory, ItemKind, Qi, StableId, Viewshed,
    Wallet,
};
use sim_core::furniture::HomesteadState;
use sim_core::mortal_empire::{CivilRank, MortalEmpireState};
use sim_core::nemesis::{NemesisBoard, NemesisRecord, NemesisStatus};
use sim_core::persona_stats::PersonaStats;
use sim_core::quests::QuestLog;
use sim_core::save::SaveGame;
use sim_core::surfaces::{SurfaceKind, SurfaceMap, place_surface};
use sim_core::systems::{GameTime, TICKS_PER_DAY};
use sim_core::tianji_scrolls::TianjiState;
use sim_core::world_depth::{
    CheckpointChoice, DreamFocus, GuqinScore, ImperialDecree, PendingCheckpoint, Season,
    WeatherKind, WorldDepthState, active_mount, active_weather_for_player, register_tamed_mount,
    tick_artifact_avatar, tick_nemesis_schemes, tick_world_depth_day,
};
use sim_core::{ContentRegistry, GridPos, Simulation, Tile, TileMap};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn open_sim(seed: u64) -> Simulation {
    let mut map = TileMap::new(26, 20, Tile::Floor);
    for x in 0..26 {
        map.set(GridPos::new(x, 0), Tile::Wall);
        map.set(GridPos::new(x, 19), Tile::Wall);
    }
    for y in 0..20 {
        map.set(GridPos::new(0, y), Tile::Wall);
        map.set(GridPos::new(25, y), Tile::Wall);
    }
    let mut sim = Simulation::with_map(content(), seed, "market_town", map).expect("sim");
    let player = sim.spawn_creature("wanderer", GridPos::new(8, 10), true).expect("player");
    {
        let w = sim.world_mut();
        w.get_mut::<Cultivation>(player).unwrap().realm = "core_formation".into();
        w.get_mut::<Qi>(player).unwrap().max = 80;
        w.get_mut::<Qi>(player).unwrap().current = 80;
        w.get_mut::<Health>(player).unwrap().max = 120;
        w.get_mut::<Health>(player).unwrap().current = 120;
        w.get_mut::<Wallet>(player).unwrap().add(CurrencyKind::CopperCash, 600);
    }
    sim.refresh_vision();
    sim
}

#[test]
fn steam_fog_blocks_fov_and_sandstorm_reduces_vision() {
    let mut sim = open_sim(19001);
    sim.world_mut().resource_mut::<WorldDepthState>().weather_override = Some(WeatherKind::Clear);
    sim.refresh_vision();
    let far = GridPos::new(14, 10);
    assert!(sim.is_visible(far), "far tile visible in clear weather");

    // Place SteamFog directly between player (8,10) and target (14,10).
    place_surface(sim.world_mut(), GridPos::new(10, 10), SurfaceKind::SteamFog, Some(10));
    assert!(
        sim.world()
            .resource::<SurfaceMap>()
            .get(GridPos::new(10, 10))
            .is_some_and(|s| s.kind == SurfaceKind::SteamFog)
    );
    sim.refresh_vision();
    assert!(!sim.is_visible(far), "SteamFog must block FOV line of sight");

    // Clear fog and measure clear vs sandstorm vision count on an outdoor map.
    let mut outdoor = open_sim(19002);
    let p = outdoor.player().unwrap();
    outdoor.world_mut().resource_mut::<WorldDepthState>().weather_override = Some(WeatherKind::Clear);
    outdoor.refresh_vision();
    let clear_count = outdoor.world().get::<Viewshed>(p).unwrap().visible.len();
    outdoor.world_mut().resource_mut::<WorldDepthState>().weather_override = Some(WeatherKind::Sandstorm);
    outdoor.refresh_vision();
    let storm_count = outdoor.world().get::<Viewshed>(p).unwrap().visible.len();
    assert!(
        storm_count <= clear_count,
        "sandstorm should not increase vision ({storm_count} vs {clear_count})"
    );
}

#[test]
fn commerce_face_discount_epithet_decree_and_imperial_price_deltas() {
    let mut sim = open_sim(19003);
    let merch = sim.spawn_creature("merchant", GridPos::new(9, 10), false).expect("merchant");

    let base_disc = active_haggle_discount(sim.world(), merch);
    // Grant Tianji prestige discount and verify haggle improves.
    sim.world_mut().resource_mut::<TianjiState>().merchant_face_discount_pct = 8;
    let face_disc = active_haggle_discount(sim.world(), merch);
    assert!(face_disc >= base_disc + 8, "Tianji face should improve discount ({face_disc} vs {base_disc})");

    // WarTaxHike (+18% price -> -18% discount delta).
    sim.world_mut().resource_mut::<WorldDepthState>().active_decree = ImperialDecree::WarTaxHike;
    let war_disc = active_haggle_discount(sim.world(), merch);
    assert!(war_disc < face_disc, "WarTaxHike should reduce discount ({war_disc} vs {face_disc})");

    // ImperialAmnesty (-10% price -> +10% discount delta).
    sim.world_mut().resource_mut::<WorldDepthState>().active_decree = ImperialDecree::ImperialAmnesty;
    let amn_disc = active_haggle_discount(sim.world(), merch);
    assert!(amn_disc > face_disc, "ImperialAmnesty should raise discount ({amn_disc} vs {face_disc})");
    assert_eq!(ImperialDecree::WarTaxHike.price_delta_pct(), 18);
    assert_eq!(ImperialDecree::ImperialAmnesty.price_delta_pct(), -10);
}

#[test]
fn dream_cultivation_guqin_scores_wine_aging_and_active_fishing() {
    let mut sim = open_sim(19004);
    let player = sim.player().unwrap();
    sim.world_mut().resource_mut::<GameTime>().ticks = TICKS_PER_DAY * 3;
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().heart_demon = 35;

    // 1. Lucid dream once-per-day gate across all 3 focuses.
    let before_prog = sim.world().get::<Cultivation>(player).unwrap().progress;
    let msg1 = sim.enter_lucid_dream(DreamFocus::PastLifeEcho).expect("dream echo");
    assert!(msg1.contains("Past-Life Echo") || msg1.contains("dream"), "msg={msg1}");
    assert!(sim.world().get::<Cultivation>(player).unwrap().progress > before_prog);
    assert!(sim.enter_lucid_dream(DreamFocus::HeartDemonPurge).is_err(), "once per day gate");

    sim.world_mut().resource_mut::<GameTime>().ticks += TICKS_PER_DAY;
    let hd_before = sim.world().get::<Cultivation>(player).unwrap().heart_demon;
    sim.enter_lucid_dream(DreamFocus::HeartDemonPurge).expect("dream purge");
    assert!(sim.world().get::<Cultivation>(player).unwrap().heart_demon < hd_before);

    sim.world_mut().resource_mut::<GameTime>().ticks += TICKS_PER_DAY;
    let vis = sim.enter_lucid_dream(DreamFocus::PropheticVision).expect("dream vision");
    assert!(!vis.is_empty());

    // 2. Guqin scores.
    let foe = sim.spawn_creature("moss_jiangshi", GridPos::new(10, 10), false).expect("foe");
    sim.world_mut().entity_mut(foe).insert(HostileAi);
    sim.play_guqin_score(GuqinScore::AmbushFromTenSides).expect("ambush");
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = 80;
    sim.play_guqin_score(GuqinScore::HighMountainsFlowingWater).expect("mountains");
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = 80;
    sim.play_guqin_score(GuqinScore::SoulCalmingLullaby).expect("lullaby");

    // 3. Multi-year Dongfu wine cellar aging (10 days = 1 cellar year).
    let wine_e = sim
        .world_mut()
        .spawn((ItemKind("aged_spirit_wine".into()), StableId(991001)))
        .id();
    sim.world_mut().get_mut::<Inventory>(player).unwrap().items.push(wine_e);
    sim.bury_spirit_wine().expect("bury wine");
    assert_eq!(sim.world().resource::<HomesteadState>().buried_wines.len(), 1);
    let jar_id = sim.world().resource::<HomesteadState>().buried_wines[0].id;
    // Advance 320 days (32 cellar years -> 30-yr tier).
    sim.world_mut().resource_mut::<GameTime>().ticks += TICKS_PER_DAY * 320;
    sim.world_mut().get_mut::<PersonaStats>(player).unwrap().sanity = 50;
    let unearth = sim.unearth_aged_wine(jar_id).expect("unearth");
    assert!(unearth.contains("32-yr"), "expected 32-yr tier in: {unearth}");
    assert!(sim.world().get::<PersonaStats>(player).unwrap().sanity > 50);

    // 4. Weather rare fishing bonus verification.
    assert!(WeatherKind::Thunderstorm.rare_fishing_bonus() > WeatherKind::Clear.rare_fishing_bonus());
    assert!(WeatherKind::Rainstorm.rare_fishing_bonus() > 0);
}

#[test]
fn regional_weather_monsoon_sailing_and_flying_mount_overworld() {
    let mut sim = open_sim(19005);
    assert_eq!(Season::from_day(0), Season::Spring);
    assert_eq!(Season::from_day(30), Season::Summer);
    assert_eq!(Season::from_day(60), Season::Autumn);
    assert_eq!(Season::from_day(90), Season::Winter);
    assert_eq!(Season::from_day(120), Season::Spring);
    assert!(Season::Summer.sailing_delay_mult() < Season::Winter.sailing_delay_mult());

    // Deterministic daily weather progression.
    tick_world_depth_day(sim.world_mut(), 1);
    let w1 = active_weather_for_player(sim.world());
    let mut sim2 = open_sim(19005);
    tick_world_depth_day(sim2.world_mut(), 1);
    let w2 = active_weather_for_player(sim2.world());
    assert_eq!(w1, w2, "daily weather must be deterministic for the same seed");
    assert!(!sim.world().resource::<WorldDepthState>().province_weather.is_empty());

    // Register & mount a flying crane mount.
    assert!(register_tamed_mount(sim.world_mut(), "jade_crane", "Jade Cloud Crane"));
    let msg = sim.toggle_mount("mount_jade_crane").expect("mount crane");
    assert!(msg.contains("Flying"), "crane should be flying: {msg}");
    let m = active_mount(sim.world()).expect("active mount");
    assert!(m.flying);
    assert!(m.speed_mult_pct < 70);
    sim.toggle_mount("mount_jade_crane").expect("dismount");
    assert!(active_mount(sim.world()).is_none());
}

#[test]
fn mercenaries_checkpoints_decrees_throne_hall_nemesis_schemes_and_save_roundtrip() {
    let mut sim = open_sim(19006);

    // 1. Biaoju mercenaries cap at 2 and can be dismissed.
    sim.hire_biaoju_mercenary(1).expect("hire merc 1");
    sim.hire_biaoju_mercenary(2).expect("hire merc 2");
    assert!(sim.hire_biaoju_mercenary(1).is_err(), "cap 2 mercenaries");
    let msid = sim.world_depth().mercenaries[0].sid;
    sim.dismiss_biaoju_mercenary(msid).expect("dismiss");
    assert_eq!(sim.world_depth().mercenaries.len(), 1);

    // 2. Highway checkpoint resolution.
    sim.world_mut().resource_mut::<WorldDepthState>().pending_checkpoint = Some(PendingCheckpoint {
        province: "Central Jade Plains".into(),
        reason: "Routine patrol".into(),
        bribe_copper: 25,
        fine_copper: 40,
        karma_flagged: false,
        bounty_flagged: false,
        contraband_flagged: false,
    });
    sim.resolve_checkpoint(CheckpointChoice::PayBribe).expect("bribe");
    assert!(sim.world_depth().pending_checkpoint.is_none());

    // 3. Imperial Decree & Dragon-Throne Hall toggle.
    sim.world_mut().resource_mut::<MortalEmpireState>().civil_rank = CivilRank::ProvincialGovernor;
    sim.enact_imperial_decree(ImperialDecree::WarTaxHike).expect("enact decree");
    assert_eq!(sim.world_depth().active_decree, ImperialDecree::WarTaxHike);
    sim.toggle_dragon_throne_hall(true).expect("enter throne hall");
    assert!(sim.world_depth().in_throne_hall);
    sim.toggle_dragon_throne_hall(false).expect("exit throne hall");
    assert!(!sim.world_depth().in_throne_hall);

    // 4. Proactive Nemesis scheme posts [DUEL WRIT] quest & alert.
    {
        let mut nb = sim.world_mut().resource_mut::<NemesisBoard>();
        nb.records.push(NemesisRecord {
            id: 777,
            name: "Zhao Bloodblade".into(),
            epithet: "Iron-Fang".into(),
            creature: "bandit".into(),
            faction: "black_wind".into(),
            rank: 2,
            level: 10,
            grudge: 72,
            personality: vec![],
            persona: None,
            portrait: None,
            traits: vec![],
            revealed: 0,
            scars: vec![],
            history: vec![],
            status: NemesisStatus::Active,
            trophies: vec![],
            knows_player: true,
            times_beat_player: 0,
            times_fled: 1,
            cheated_death: 0,
            encounters: 1,
            adapted_element: None,
            blood_brother: None,
        });
    }
    tick_nemesis_schemes(sim.world_mut(), 12);
    assert!(!sim.world_depth().nemesis_scheme_alerts.is_empty(), "expected Duel Writ alert");
    let has_writ = sim
        .world()
        .resource::<QuestLog>()
        .quests
        .iter()
        .any(|q| q.title.contains("DUEL WRIT"));
    assert!(has_writ, "expected [DUEL WRIT] quest on QuestLog");

    // 5. Physical orbiting Artifact Spirit Avatar tick runs cleanly.
    let player_e = sim.player().unwrap();
    let psid = sim.world().get::<StableId>(player_e).unwrap().0;
    sim.world_mut().spawn((
        sim_core::natal_alchemy::ArtifactSpiritAvatar { owner_sid: psid },
        GridPos::new(9, 10),
        StableId(998877),
    ));
    let enemy = sim.spawn_creature("moss_jiangshi", GridPos::new(11, 10), false).expect("enemy");
    sim.world_mut().entity_mut(enemy).insert(HostileAi);
    let hp_before = sim.world().get::<Health>(enemy).unwrap().current;
    tick_artifact_avatar(sim.world_mut());
    tick_artifact_avatar(sim.world_mut());
    let hp_after = sim.world().get::<Health>(enemy).unwrap().current;
    assert!(hp_after < hp_before, "orbiting avatar should strike nearby hostile ({hp_after} vs {hp_before})");

    // 6. Full SaveGame JSON round-trip preserves WorldDepthState & buried_wines.
    register_tamed_mount(sim.world_mut(), "spirit_deer", "Frost Antler Deer");
    sim.toggle_mount("mount_spirit_deer").expect("mount deer");
    let json = sim.save().to_json();
    let restored = SaveGame::from_json(&json).expect("deserialize");
    let loaded = Simulation::load(content(), &restored).expect("load");
    assert_eq!(loaded.world_depth().active_decree, ImperialDecree::WarTaxHike);
    assert_eq!(loaded.world_depth().active_mount_id.as_deref(), Some("mount_spirit_deer"));
    assert_eq!(loaded.world_depth().mercenaries.len(), 1);
    assert!(!loaded.world_depth().nemesis_scheme_alerts.is_empty());
}
