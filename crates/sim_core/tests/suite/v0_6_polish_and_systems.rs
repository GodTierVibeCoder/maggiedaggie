//! Verification suite for Batches A-E:
//! - Batch A: Voluntary Duoshe possession & Return to Original Body (near, distant Qi recall, cross-site, save/load, involuntary death permanence).
//! - Batch B: All 11 SurfaceKind + 7 FacilityKind handcrafted 48x48 PNG sprites & overlay_views wiring.
//! - Batch C: wilderness_snapshots cap (16) and disable_replay_recording() toggle.
//! - Batch D: High speed (200) earns double turns per world tick and emits "Swift!" floating cue.
//! - Batch E: Prose hygiene (zero em-dashes and zero raw *Word* markdown italics in live player strings).

use sim_core::components::*;
use sim_core::content::load_mods_dir;
use sim_core::grid::GridPos;
use sim_core::save::SaveGame;
use sim_core::sect::{FacilityKind, SettlementJobBoard};
use sim_core::sim::{Simulation, WorldConfig};
use sim_core::surfaces::{SurfaceKind, SurfaceMap, place_surface};
use sim_core::systems::GameTime;
use sim_core::world_sim::{SiteSnapshot, WorldState};
use std::path::PathBuf;

fn content() -> sim_core::ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    load_mods_dir(&dir).expect("load mods")
}

#[test]
fn batch_a_duoshe_possess_and_return_to_original_body_roundtrip() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 7771, ..Default::default() }).unwrap();
    let orig = sim.player().expect("player");
    let orig_sid = sim.world().get::<StableId>(orig).unwrap().0;
    let ppos = sim.player_pos().unwrap();
    let adj = GridPos::new(ppos.x + 1, ppos.y);

    // Promote player to Nascent Soul so voluntary Duoshe is unlocked.
    sim.world_mut().get_mut::<Cultivation>(orig).unwrap().realm = "nascent_soul".to_string();
    sim_core::cultivation::recompute_stats(sim.world_mut(), orig);
    sim.world_mut().get_mut::<Wallet>(orig).unwrap().copper = 123;

    // Spawn a weakened host adjacent to the player.
    let vessel = sim.spawn_creature("jackal_bandit", adj, false).unwrap();
    sim.world_mut().get_mut::<Health>(vessel).unwrap().current = 1;
    let vessel_sid = sim.world().get::<StableId>(vessel).unwrap().0;

    // Possess the vessel voluntarily.
    let msg = sim.possess_body(vessel).expect("voluntary duoshe");
    assert!(msg.contains("Return to Original Body"), "{msg}");
    assert!(!msg.contains('*'), "must not contain raw markdown italics: {msg}");
    assert!(sim.has_original_vessel());
    let p_now = sim.player().unwrap();
    assert_eq!(sim.world().get::<StableId>(p_now).unwrap().0, vessel_sid);
    assert!(sim.world().get::<OriginalVessel>(orig).is_some(), "original body must hold OriginalVessel");
    assert!(sim.world().get::<Dead>(orig).is_none(), "original body must remain alive in trance");
    assert_eq!(sim.world().get::<Wallet>(vessel).unwrap().copper, 123);

    // Save/load roundtrip preserves PossessionState and OriginalVessel marker.
    let saved_json = sim.save().to_json();
    let mut sim = Simulation::load(content(), &SaveGame::from_json(&saved_json).unwrap()).unwrap();
    assert!(sim.has_original_vessel());
    let orig_after = sim.entity_by_id(StableId(orig_sid)).expect("orig body after load");
    assert!(sim.world().get::<OriginalVessel>(orig_after).is_some());

    // Calling possess_body on your original body directly delegates to return_to_original_body (no HP gate!).
    let ret_msg = sim.possess_body(orig_after).expect("return via possess_body");
    assert!(ret_msg.contains("original body"), "{ret_msg}");
    assert!(!sim.has_original_vessel());
    let p_back = sim.player().unwrap();
    assert_eq!(sim.world().get::<StableId>(p_back).unwrap().0, orig_sid);
    assert_eq!(sim.world().get::<Wallet>(orig_after).unwrap().copper, 123);
    assert!(sim.world().get::<OriginalVessel>(orig_after).is_none());

    // Test distant Qi recall (> 3 tiles costs 10 Qi).
    let vessel2 = sim.spawn_creature("jackal_bandit", adj, false).unwrap();
    sim.world_mut().get_mut::<Health>(vessel2).unwrap().current = 1;
    sim.possess_body(vessel2).expect("second possess");
    let far = GridPos::new((ppos.x + 6).min(sim.tile_map().width() - 2), ppos.y);
    sim.world_mut().entity_mut(vessel2).insert(far);
    let qi_before = sim.world().get::<Qi>(vessel2).unwrap().current;
    let recall_msg = sim.return_to_original_body().expect("distant recall");
    assert!(recall_msg.contains("-10 Qi"), "{recall_msg}");
    let p_recalled = sim.player().unwrap();
    assert_eq!(sim.world().get::<Qi>(p_recalled).unwrap().current, qi_before.saturating_sub(10));

    // Involuntary on-death Duoshe must NOT leave a returnable OriginalVessel.
    let vessel3 = sim.spawn_creature("jackal_bandit", adj, false).unwrap();
    sim.world_mut().get_mut::<Health>(vessel3).unwrap().current = 1;
    let cur_p = sim.player().unwrap();
    assert!(sim_core::possession::try_player_duoshe_on_death(sim.world_mut(), cur_p));
    assert!(!sim.has_original_vessel(), "involuntary on-death Duoshe must be permanent");
}

#[test]
fn batch_b_all_surfaces_and_facilities_have_valid_sprites_and_overlays() {
    let sprites_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods/core/sprites");
    let all_surfaces = [
        SurfaceKind::Fire,
        SurfaceKind::Water,
        SurfaceKind::PoisonMist,
        SurfaceKind::SpiritSpring,
        SurfaceKind::SpiritVein,
        SurfaceKind::SteamFog,
        SurfaceKind::IceSheet,
        SurfaceKind::BloodPuddle,
        SurfaceKind::AlcoholSpill,
        SurfaceKind::MagmaPool,
        SurfaceKind::FrostVent,
    ];
    for sk in all_surfaces {
        let key = sk.sprite_key();
        let path = sprites_dir.join(format!("{key}.png"));
        assert!(path.is_file(), "missing surface sprite: {}", path.display());
        assert!(std::fs::metadata(&path).unwrap().len() > 100, "surface sprite too small: {key}");
    }
    for fk in FacilityKind::ALL {
        let key = fk.sprite_key();
        let path = sprites_dir.join(format!("{key}.png"));
        assert!(path.is_file(), "missing facility sprite: {}", path.display());
        assert!(std::fs::metadata(&path).unwrap().len() > 100, "facility sprite too small: {key}");
    }

    let mut sim = Simulation::new(content(), WorldConfig { seed: 4242, ..Default::default() }).unwrap();
    let ppos = sim.player_pos().unwrap();
    place_surface(sim.world_mut(), ppos, SurfaceKind::Fire, Some(5));
    sim.world_mut().resource_mut::<SettlementJobBoard>().facilities.insert(ppos, FacilityKind::AlchemyHall);
    sim.refresh_vision();
    let ovs = sim.overlay_views();
    assert!(ovs.iter().any(|o| o.pos == ppos && o.sprite.as_deref() == Some("surf_fire")));
    assert!(ovs.iter().any(|o| o.pos == ppos && o.sprite.as_deref() == Some("fac_alchemy_hall")));
    let _ = SurfaceMap::default();
}

#[test]
fn batch_c_memory_caps_wilderness_snapshots_and_replay_toggle() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 1337, ..Default::default() }).unwrap();
    {
        let mut ws = sim.world_mut().resource_mut::<WorldState>();
        ws.wilderness_dirty = true;
        let dummy = SiteSnapshot {
            biome: "river_village".to_string(),
            zone_name: "Dummy".to_string(),
            dungeon: sim_core::dungeon::Dungeon::default(),
            active_map: Vec::new(),
            active_explored: Vec::new(),
            active_entities: Vec::new(),
            active_surfaces: SurfaceMap::default(),
        };
        for i in 0..25i32 {
            ws.upsert_wilderness_snapshot(i, 0, dummy.clone());
        }
        assert!(
            ws.wilderness_snapshots.len() <= 16,
            "wilderness_snapshots must cap at 16, got {}",
            ws.wilderness_snapshots.len()
        );
    }

    // disable_replay_recording stops recording new commands cleanly.
    sim.disable_replay_recording();
    sim.submit(sim_core::Action::Wait);
    sim.advance_until_input();
    assert!(sim.replay_log().is_none(), "replay log must remain None after disable_replay_recording");
}

#[test]
fn batch_d_high_speed_earns_double_turn_and_swift_cue() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 9001, ..Default::default() }).unwrap();
    let player = sim.player().unwrap();
    // Freeze nearby actors by removing Energy from everyone except the player? Better: simply boost player speed to 200.
    sim.world_mut().get_mut::<Energy>(player).unwrap().speed = 200;
    sim.world_mut().get_mut::<Energy>(player).unwrap().current = 200;
    let ticks_before = sim.world().resource::<GameTime>().ticks;

    sim.submit(sim_core::Action::Wait);
    sim.advance_until_input();
    let ticks_after = sim.world().resource::<GameTime>().ticks;
    assert_eq!(ticks_after, ticks_before, "banked 200 energy should grant consecutive turn without advancing world tick");

    let (_, _, floats) = sim
        .world_mut()
        .resource_mut::<sim_core::scene_popups::ScenePopupQueue>()
        .drain_all();
    assert!(
        floats.iter().any(|f| f.text == "Swift!"),
        "expected Swift! floating cue on consecutive high-speed turn, got {:?}",
        floats
    );
}

#[test]
fn batch_e_prose_hygiene_zero_em_dashes_and_no_raw_markdown_italics() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dirs = [
        root.join("mods/core"),
        root.join("crates/sim_core/src"),
        root.join("crates/frontend/src"),
    ];
    let mut em_hits = Vec::new();
    let mut star_hits = Vec::new();
    fn visit(dir: &std::path::Path, em: &mut Vec<String>, stars: &mut Vec<String>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                visit(&p, em, stars);
            } else if p.extension().is_some_and(|e| e == "rs" || e == "toml") {
                let txt = std::fs::read_to_string(&p).unwrap_or_default();
                for (ln, line) in txt.lines().enumerate() {
                    if line.contains('\u{2014}') {
                        em.push(format!("{}:{}", p.display(), ln + 1));
                    }
                    let trim = line.trim_start();
                    if !trim.starts_with("//") && !trim.starts_with('#') && line.contains('"') {
                        let bytes = line.as_bytes();
                        let mut i = 0;
                        while i + 2 < bytes.len() {
                            if bytes[i] == b'*'
                                && bytes[i + 1].is_ascii_alphabetic()
                                && let Some(end) = line[i + 1..].find('*')
                                && (2..=22).contains(&end)
                                && line[i + 1..i + 1 + end]
                                    .bytes()
                                    .all(|b| b.is_ascii_alphabetic() || b == b' ' || b == b'-')
                            {
                                // Ignore Rust glob/comment patterns like `**` or `*x` without quotes around it
                                if line[..i].contains('"') && line[i + 1 + end..].contains('"') {
                                    stars.push(format!("{}:{}: {}", p.display(), ln + 1, trim));
                                }
                                i += end + 2;
                                continue;
                            }
                            i += 1;
                        }
                    }
                }
            }
        }
    }
    for d in &dirs {
        visit(d, &mut em_hits, &mut star_hits);
    }
    assert!(em_hits.is_empty(), "em-dashes found: {em_hits:?}");
    assert!(star_hits.is_empty(), "raw markdown italics found in strings: {star_hits:?}");
}
