use sim_core::content::load_mods_dir;
use sim_core::save::{GAME_VERSION_STR, SaveGame};
use sim_core::tutorial::query_dao_compendium;
use sim_core::worldgen::ContinentSize;
use sim_core::{Simulation, WorldConfig};
use std::fs;
use std::path::Path;

fn png_dims(path: &Path) -> (u32, u32) {
    let bytes = fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    assert!(bytes.len() >= 24, "truncated PNG {}", path.display());
    assert_eq!(&bytes[0..8], b"\x89PNG\r\n\x1a\n", "bad PNG signature {}", path.display());
    assert_eq!(&bytes[12..16], b"IHDR", "missing IHDR chunk {}", path.display());
    let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    (w, h)
}

#[test]
fn phase9b_new_48x48_and_96x96_sprites_exist_and_match_content() {
    let sprites_dir = Path::new("../../mods/core/sprites");
    for name in [
        "furn_celestial_gate",
        "furn_ascension_pool",
        "furn_yaochi_peach_tree",
        "furn_bagua_pill_furnace",
        "tianbing_soldier",
        "jade_sovereign_haotian",
    ] {
        let path = sprites_dir.join(format!("{name}.png"));
        assert!(path.exists(), "missing 48x48 sprite {}", path.display());
        let dims = png_dims(&path);
        assert_eq!(dims, (48, 48), "{name} must be 48x48");
    }

    for name in [
        "primordial_jade_horn_dragon",
        "nine_plume_astral_roc",
        "star_iron_void_behemoth",
        "abyssal_nether_qilin",
        "yao_king_herald",
    ] {
        let path = sprites_dir.join(format!("{name}.png"));
        assert!(path.exists(), "missing 96x96 sprite {}", path.display());
        let dims = png_dims(&path);
        assert_eq!(dims, (96, 96), "{name} must be 96x96");
    }

    let reg = load_mods_dir(Path::new("../../mods")).expect("load mods");
    assert_eq!(reg.furniture["golden_celestial_gate"].sprite, "furn_celestial_gate");
    assert_eq!(reg.furniture["immortal_ascension_pool"].sprite, "furn_ascension_pool");
    assert_eq!(reg.furniture["yaochi_peach_tree"].sprite, "furn_yaochi_peach_tree");
    assert_eq!(reg.furniture["bagua_pill_furnace"].sprite, "furn_bagua_pill_furnace");

    assert_eq!(reg.creatures["nine_plume_astral_roc"].sprite.as_deref(), Some("nine_plume_astral_roc"));
    assert_eq!(reg.creatures["star_iron_void_behemoth"].sprite.as_deref(), Some("star_iron_void_behemoth"));
    assert_eq!(reg.creatures["abyssal_nether_qilin"].sprite.as_deref(), Some("abyssal_nether_qilin"));
    assert_eq!(reg.creatures["primordial_jade_horn_dragon"].sprite.as_deref(), Some("primordial_jade_horn_dragon"));
    assert_eq!(reg.creatures["tianbing_guard"].sprite.as_deref(), Some("tianbing_soldier"));
    assert_eq!(reg.creatures["heavenly_marshal_warden"].sprite.as_deref(), Some("tianbing_soldier"));
    assert_eq!(reg.creatures["jade_sovereign_haotian"].sprite.as_deref(), Some("jade_sovereign_haotian"));
}

#[test]
fn phase9b_version_bump_save_stamp_and_updated_compendium() {
    assert_eq!(GAME_VERSION_STR, "v0.5.30");
    let reg = load_mods_dir(Path::new("../../mods")).expect("load mods");
    let mut sim = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 909,
            continent_size: ContinentSize::Compact,
            ..Default::default()
        },
    )
    .expect("create sim");
    let json = sim.save().to_json();
    let loaded = SaveGame::from_json(&json).expect("parse save");
    assert_eq!(loaded.game_version, "v0.5.30");
    assert!(!loaded.is_legacy_version());
    let _rebuilt = Simulation::load(reg, &loaded).expect("load save");

    let emp = query_dao_compendium(0, "empyrean");
    assert!(!emp.is_empty(), "empyrean compendium entry must exist");
    let sev = query_dao_compendium(0, "severing");
    assert!(!sev.is_empty(), "soul-severing compendium entry must exist");
}

#[test]
fn phase9b_raid_stairs_exit_preserves_pos_and_caps_vault_loot() {
    use sim_core::components::{Action, MultiTileFootprint};
    use sim_core::grid::{GridPos, Tile};
    use sim_core::heaven_court_depth::{HeavenCourtAction, HeavenCourtDepthState};

    let reg = load_mods_dir(Path::new("../../mods")).expect("load mods");
    let mut sim = Simulation::new(
        reg,
        WorldConfig {
            seed: 4242,
            continent_size: ContinentSize::Compact,
            ..Default::default()
        },
    )
    .expect("create sim");
    sim.dev_sandbox_action("demo_phase9_heaven", "").expect("demo heaven");

    // Loot outside raid must be rejected cleanly.
    assert!(sim.heaven_court_action(HeavenCourtAction::LootCelestialVaultFixture).is_err());

    // Record exact departure tile before entering Yaochi heist.
    let origin = sim.player_pos().expect("player pos");
    sim.heaven_court_action(HeavenCourtAction::EnterYaochiBaguaHeistMap)
        .expect("enter yaochi raid");
    assert!(sim.heaven_depth().active_raid.is_some());

    // Vault can be looted twice (cap = 4 items), then rejects further farming.
    sim.heaven_court_action(HeavenCourtAction::LootCelestialVaultFixture)
        .expect("first vault loot");
    sim.heaven_court_action(HeavenCourtAction::LootCelestialVaultFixture)
        .expect("second vault loot");
    assert!(sim.heaven_court_action(HeavenCourtAction::LootCelestialVaultFixture).is_err());

    // Player starts on Tile::StairsUp; ascending exits the raid cleanly back to `origin`.
    let raid_pos = sim.player_pos().expect("raid pos");
    assert_eq!(sim.tile_map().get(raid_pos), Tile::StairsUp);
    sim.submit(Action::Ascend);
    sim.advance_until_input();
    assert!(sim.heaven_depth().active_raid.is_none(), "ascending raid stairs must exit raid");
    assert_eq!(sim.player_pos(), Some(origin), "raid exit must restore saved return_pos");

    // SpawnPlanarApexBoss must place its 2x2 footprint on walkable in-bounds tiles.
    sim.heaven_court_action(HeavenCourtAction::SpawnPlanarApexBoss)
        .expect("spawn apex boss");
    let boss = sim
        .world()
        .iter_entities()
        .find(|e| e.get::<MultiTileFootprint>().is_some_and(|fp| fp.width == 2 && fp.height == 2))
        .expect("2x2 boss entity");
    let bp = *boss.get::<GridPos>().expect("boss pos");
    let bfp = *boss.get::<MultiTileFootprint>().expect("boss fp");
    let map = sim.tile_map();
    bfp.for_each_tile(bp, |t| {
        assert!(map.in_bounds(t), "2x2 boss tile out of bounds: {t:?}");
        assert!(map.is_walkable(t), "2x2 boss tile not walkable: {t:?}");
    });

    // Empty lord_dossiers must return Err instead of panicking on `% len`.
    sim.world_mut()
        .resource_mut::<HeavenCourtDepthState>()
        .lord_dossiers
        .clear();
    assert!(sim.heaven_court_action(HeavenCourtAction::CensorInspectDossier(0)).is_err());
    assert!(sim.heaven_court_action(HeavenCourtAction::CensorExtortLord(0)).is_err());
    assert!(sim.heaven_court_action(HeavenCourtAction::CensorImpeachAndSeizeOffice(0)).is_err());
}
