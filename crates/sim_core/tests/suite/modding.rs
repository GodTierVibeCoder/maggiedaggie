//! M9 Modding Polish: `mod.toml` manifests, topological dependency/load_after sorting,
//! cycle/missing-dependency errors, resilient quarantine loading, and example mod verification.

use sim_core::content::{load_mods_dir, load_mods_dir_resilient};
use std::fs;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn minimal_valid_toml() -> &'static str {
    r##"
[[material]]
id = "stone"
name = "stone"
density = 2.0
palette_index = 2

[[creature]]
id = "slime"
name = "spirit slime"
glyph = "s"
palette_index = 20
max_hp = 6
speed = 100
damage = [1, 2]
accuracy = 70
sight_radius = 6
faction = "wild"
ai = "hostile"

[[item]]
id = "pebble"
name = "pebble"
category = "trinket"
glyph = "*"
palette_index = 10
weight = 0.1
value = 1
material = "stone"

[[biome]]
id = "test_cavern"
name = "Test Cavern"
palette = [
  "#000000", "#111111", "#222222", "#333333", "#444444", "#555555", "#666666", "#777777",
  "#112233", "#223344", "#334455", "#445566", "#556677", "#667788", "#778899", "#8899aa",
  "#113311", "#224422", "#335533", "#446644", "#557755", "#668866", "#779977", "#88aa88",
  "#331111", "#442222", "#553333", "#664444", "#775555", "#886666", "#997777", "#ffffff"
]
creatures_per_room = [0, 1]
items_per_room = [0, 1]
spawns = [{ creature = "slime", weight = 1 }]
loot = [{ item = "pebble", weight = 1 }]
[biome.roles]
floor = 8
floor_alt = 9
wall = 10
floor_remembered = 2
wall_remembered = 4
stairs_down = 31
ui_background = 0
ui_panel = 1
ui_text = 31
ui_text_dim = 14
ui_highlight = 29
ui_danger = 27
[biome.map]
width = 40
height = 24
max_rooms = 6
room_min_size = 3
room_max_size = 6
"##
}

#[test]
fn core_manifest_and_example_mod_load_with_zero_errors() {
    let reg = load_mods_dir(&repo_root().join("mods")).unwrap();
    assert_eq!(reg.manifests[0].id, "core");
    assert_eq!(reg.manifests[0].name, "Xianlu Core");

    // Copy mods/core + mods_examples/crimson_gourd_sect together and validate cleanly.
    let tmp = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("m9_example_mod_test");
    let _ = fs::remove_dir_all(&tmp);
    copy_dir(&repo_root().join("mods/core"), &tmp.join("core"));
    copy_dir(&repo_root().join("mods_examples/crimson_gourd_sect"), &tmp.join("crimson_gourd_sect"));

    let (merged, report) = load_mods_dir_resilient(&tmp).unwrap();
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert_eq!(merged.loaded_mods, vec!["core", "crimson_gourd_sect"]);
    assert!(merged.items.contains_key("crimson_wine_gourd"));
    assert!(merged.factions.contains_key("crimson_gourd_sect"));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn mod_manifests_resolve_dependency_order_and_reject_cycles_and_missing_deps() {
    let tmp = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("m9_dep_order");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("core")).unwrap();
    fs::create_dir_all(tmp.join("alpha_consumer")).unwrap();
    fs::create_dir_all(tmp.join("zeta_lib")).unwrap();

    fs::write(tmp.join("core/mod.toml"), "id = \"core\"\nname = \"Core\"\n").unwrap();
    fs::write(tmp.join("core/base.toml"), minimal_valid_toml()).unwrap();

    // Alphabetically earlier folder depends on zeta_lib, so zeta_lib MUST load first!
    fs::write(
        tmp.join("alpha_consumer/mod.toml"),
        "id = \"alpha_consumer\"\nname = \"Alpha\"\ndependencies = [\"core\", \"zeta_lib\"]\n",
    )
    .unwrap();
    fs::write(
        tmp.join("alpha_consumer/use.toml"),
        "[[item]]\nid = \"lib_pebble\"\nname = \"refined pebble\"\ncategory = \"trinket\"\nglyph = \"o\"\npalette_index = 12\nweight = 0.2\nvalue = 9\nmaterial = \"stone\"\n",
    )
    .unwrap();

    fs::write(
        tmp.join("zeta_lib/mod.toml"),
        "id = \"zeta_lib\"\nname = \"Zeta Lib\"\ndependencies = [\"core\"]\n",
    )
    .unwrap();
    fs::write(
        tmp.join("zeta_lib/def.toml"),
        "[[item]]\nid = \"lib_pebble\"\nname = \"base lib pebble\"\ncategory = \"trinket\"\nglyph = \"*\"\npalette_index = 10\nweight = 0.1\nvalue = 1\nmaterial = \"stone\"\n",
    )
    .unwrap();

    let reg = load_mods_dir(&tmp).unwrap();
    assert_eq!(reg.loaded_mods, vec!["core", "zeta_lib", "alpha_consumer"]);
    assert_eq!(reg.items["lib_pebble"].name, "refined pebble", "later consumer overrides earlier lib");

    // Introduce dependency cycle between zeta_lib and alpha_consumer -> clearly reported.
    fs::write(
        tmp.join("zeta_lib/mod.toml"),
        "id = \"zeta_lib\"\nname = \"Zeta Lib\"\ndependencies = [\"alpha_consumer\"]\n",
    )
    .unwrap();
    let err = load_mods_dir(&tmp).unwrap_err().to_string();
    assert!(err.contains("dependency cycle"), "{err}");

    // Resilient loader quarantines broken / missing-dependency mods while preserving core!
    fs::create_dir_all(tmp.join("broken_addon")).unwrap();
    fs::write(tmp.join("broken_addon/mod.toml"), "id = \"broken_addon\"\nname = \"Broken\"\ndependencies = [\"core\"]\n").unwrap();
    fs::write(tmp.join("broken_addon/bad.toml"), "[[item]]\nid = \"cursed\"\nname = \"cursed\"\nunknown_field = 123\n").unwrap();
    fs::remove_dir_all(tmp.join("alpha_consumer")).unwrap();
    fs::remove_dir_all(tmp.join("zeta_lib")).unwrap();

    let (safe_reg, report) = load_mods_dir_resilient(&tmp).unwrap();
    assert_eq!(safe_reg.loaded_mods, vec!["core"]);
    assert_eq!(report.quarantined_mods, vec!["broken_addon"]);
    assert!(!report.errors.is_empty());
    let _ = fs::remove_dir_all(&tmp);
}

fn copy_dir(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap().flatten() {
        let p = entry.path();
        let target = dst.join(entry.file_name());
        if p.is_dir() {
            copy_dir(&p, &target);
        } else {
            fs::copy(&p, &target).unwrap();
        }
    }
}
