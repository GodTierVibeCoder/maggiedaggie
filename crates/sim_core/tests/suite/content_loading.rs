//! Content loading: the real `mods/` folder plus error reporting for broken mod files.

use sim_core::content::{ContentLoader, PALETTE_SIZE, load_mods_dir, load_sources};
use std::path::PathBuf;

fn mods_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods")
}

const MINIMAL: &str = r##"
[[material]]
id = "stone"
name = "stone"
density = 2.5
palette_index = 3

[[creature]]
id = "rat"
name = "rat"
glyph = "r"
palette_index = 5
max_hp = 3
speed = 100
damage = [1, 2]
accuracy = 60
sight_radius = 5
faction = "vermin"
ai = "hostile"

[[item]]
id = "pebble"
name = "pebble"
category = "trinket"
glyph = "*"
palette_index = 4
weight = 0.1
value = 0
material = "stone"
"##;

fn biome(id: &str, colors: usize) -> String {
    let palette: Vec<String> = (0..colors).map(|i| format!("\"#{:02x}{:02x}{:02x}\"", i * 7, i * 5, i * 3)).collect();
    format!(
        r#"
[[biome]]
id = "{id}"
name = "Test"
palette = [{}]
creatures_per_room = [0, 1]
items_per_room = [0, 1]
spawns = [{{ creature = "rat", weight = 1 }}]
loot = [{{ item = "pebble", weight = 1 }}]
roles = {{ floor = 1, floor_alt = 2, wall = 3, floor_remembered = 5, wall_remembered = 6, stairs_down = 4, ui_background = 0, ui_panel = 1, ui_text = 31, ui_text_dim = 20, ui_highlight = 25, ui_danger = 26 }}
map = {{ width = 40, height = 25, max_rooms = 6, room_min_size = 3, room_max_size = 7 }}
"#,
        palette.join(", ")
    )
}

#[test]
fn core_mod_loads_cleanly() {
    let content = load_mods_dir(&mods_dir()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(content.loaded_mods.first().map(String::as_str), Some("core"));
    assert!(content.creatures.contains_key("wanderer"));
    assert!(content.items.len() >= 3);
    assert!(content.mutations.len() >= 3);
    assert!(content.materials.contains_key("water"));
    assert!(!content.biomes.is_empty());
    for b in content.biomes.values() {
        assert_eq!(b.palette.len(), PALETTE_SIZE, "biome {}", b.id);
    }
}

#[test]
fn minimal_sources_load() {
    let b = biome("cave", 32);
    let content = load_sources(&[("base.toml", MINIMAL), ("biome.toml", &b)]).unwrap();
    assert_eq!(content.biomes["cave"].palette.len(), 32);
    assert_eq!(content.creatures["rat"].source, "base.toml");
}

#[test]
fn wrong_palette_size_is_reported() {
    let b = biome("cave", 31);
    let err = load_sources(&[("base.toml", MINIMAL), ("biome.toml", &b)]).unwrap_err();
    let text = err.to_string();
    assert!(text.contains("biome.toml"), "{text}");
    assert!(text.contains("defines 31 colors"), "{text}");
    assert!(text.contains("exactly 32"), "{text}");
}

#[test]
fn unknown_fields_and_bad_values_are_reported_with_file() {
    let typo = r#"
[[material]]
id = "glass"
name = "glass"
densty = 2.0
palette_index = 3
"#;
    let err = load_sources(&[("typo.toml", typo)]).unwrap_err();
    let text = err.to_string();
    assert!(text.contains("typo.toml"), "{text}");
    assert!(text.contains("densty"), "{text}");

    let out_of_range = MINIMAL.replace("palette_index = 5", "palette_index = 40");
    let err = load_sources(&[("range.toml", &out_of_range)]).unwrap_err();
    assert!(err.to_string().contains("out of range"), "{err}");
}

#[test]
fn dangling_references_are_reported() {
    let bad = MINIMAL.replace("material = \"stone\"", "material = \"unobtainium\"");
    let b = biome("cave", 32).replace("creature = \"rat\"", "creature = \"dragon\"");
    let err = load_sources(&[("base.toml", &bad), ("biome.toml", &b)]).unwrap_err();
    let text = err.to_string();
    assert!(text.contains("unknown material `unobtainium`"), "{text}");
    assert!(text.contains("unknown creature `dragon`"), "{text}");
    assert_eq!(err.0.len(), 2, "all problems are collected: {text}");
}

#[test]
fn later_sources_override_by_id() {
    let b = biome("cave", 32);
    let buff = r#"
[[creature]]
id = "rat"
name = "giant rat"
glyph = "R"
palette_index = 6
max_hp = 12
speed = 100
damage = [2, 4]
accuracy = 70
sight_radius = 6
faction = "vermin"
"#;
    let mut loader = ContentLoader::new();
    loader.add_source("mods/core/base.toml", MINIMAL);
    loader.add_source("mods/core/biome.toml", &b);
    loader.add_source("mods/zz_giants/rats.toml", buff);
    let content = loader.finish().unwrap();
    assert_eq!(content.creatures["rat"].name, "giant rat");
    assert_eq!(content.overrides.len(), 1);
    assert!(content.overrides[0].contains("zz_giants"));
}

#[test]
fn drop_in_mod_folder_registers_content() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("drop_in_mods");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("core")).unwrap();
    std::fs::create_dir_all(dir.join("extra")).unwrap();
    std::fs::write(dir.join("core/base.toml"), MINIMAL).unwrap();
    std::fs::write(dir.join("core/biomes.toml"), biome("cave", 32)).unwrap();
    std::fs::write(dir.join("extra/more.toml"), biome("swamp", 32)).unwrap();
    std::fs::write(dir.join("extra/readme.txt"), "ignored").unwrap();

    let content = load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(content.loaded_mods, vec!["core".to_string(), "extra".to_string()]);
    assert!(content.biomes.contains_key("swamp"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn body_and_equipment_references_are_validated() {
    let b = biome("cave", 32);
    let bad = r#"
[[creature]]
id = "golem"
name = "golem"
glyph = "G"
palette_index = 7
max_hp = 30
speed = 80
damage = [2, 4]
accuracy = 60
sight_radius = 4
faction = "stone"
body = "statue"
equipment = [{ item = "pebble" }]

[[body_plan]]
id = "blob"
name = "blob"
parts = [{ id = "mass", name = "mass", kind = "body" }, { id = "mass", name = "mass", kind = "body" }]
"#;
    let err = load_sources(&[("base.toml", MINIMAL), ("biome.toml", &b), ("golem.toml", bad)]).unwrap_err();
    let text = err.to_string();
    assert!(text.contains("unknown body plan `statue`"), "{text}");
    assert!(text.contains("`pebble` under equipment, but that item has no `equip` slot"), "{text}");
    assert!(text.contains("repeats part id `mass`"), "{text}");
}

#[test]
fn broken_name_pools_are_reported() {
    let b = biome("cave", 32);
    let bad = r#"
[[name_pool]]
id = "broken"
patterns = ["{family^} {missing}", "Unclosed {family"]
[name_pool.parts]
family = ["lin"]
"#;
    let err = load_sources(&[("base.toml", MINIMAL), ("biome.toml", &b), ("names.toml", bad)]).unwrap_err();
    let text = err.to_string();
    assert!(text.contains("unknown part `missing`"), "{text}");
    assert!(text.contains("unclosed"), "{text}");
}

#[test]
fn embedded_core_matches_disk_core_mod() {
    let disk_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    let disk = load_mods_dir(&disk_dir).unwrap();
    let (emb, report) = sim_core::content::load_embedded_core().unwrap();
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert!(report.quarantined_mods.is_empty());
    assert_eq!(emb.items.len(), disk.items.len());
    assert_eq!(emb.creatures.len(), disk.creatures.len());
    assert_eq!(emb.biomes.len(), disk.biomes.len());
    assert_eq!(emb.furniture.len(), disk.furniture.len());
    assert_eq!(emb.recipes.len(), disk.recipes.len());
    assert_eq!(emb.spirit_roots.len(), disk.spirit_roots.len());
    assert_eq!(emb.physiques.len(), disk.physiques.len());
    assert_eq!(emb.scenarios.len(), disk.scenarios.len());

    let (fallback, fb_report) =
        sim_core::content::load_mods_dir_or_embedded(std::path::Path::new("__nonexistent_wasm_sandbox__")).unwrap();
    assert!(fb_report.errors.is_empty());
    assert_eq!(fallback.items.len(), emb.items.len());
}

#[test]
fn external_user_mod_toml_installs_over_embedded_core_and_rolls_back_bad_toml() {
    let dir = std::env::temp_dir().join(format!("xianlu_android_mods_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // Valid item mod snippet (without disk `core/` folder, mirroring Android `user://mods`)
    let good_toml = r#"
[[item]]
id = "jade_mobile_pill"
name = "Mobile Elixir"
category = "pill"
glyph = "*"
palette_index = 12
weight = 0.2
value = 50
material = "stone"
"#;
    let (reg, rep, mod_id) =
        sim_core::content::install_user_mod_toml_into_dir(&dir, "jade_mobile_mod.toml", good_toml).unwrap();
    assert_eq!(mod_id, "jade_mobile_mod");
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    assert!(reg.items.contains_key("jade_mobile_pill"));
    assert!(dir.join("jade_mobile_mod/mod.toml").is_file());
    assert!(dir.join("jade_mobile_mod/items.toml").is_file());

    // Invalid TOML / bad reference rolls back cleanly without corrupting the folder
    let bad_toml = r#"
[[item]]
id = "BAD ID WITH SPACES"
name = "Broken"
glyph = '?'
"#;
    let err = sim_core::content::install_user_mod_toml_into_dir(&dir, "broken_mod.toml", bad_toml).unwrap_err();
    assert!(!err.is_empty());
    assert!(!dir.join("broken_mod").exists(), "broken mod folder must be rolled back");

    let _ = std::fs::remove_dir_all(&dir);
}
