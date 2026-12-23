use sim_core::components::DisplayName;
use sim_core::heaven_court_depth::{build_full_immortal_continent, clans_for_plane};
use sim_core::overworld_map::seed_procedural_site_bonuses;
use sim_core::world_sim::{OverworldSite, SiteKind, WorldState};
use sim_core::worldgen::{ContinentSize, OverworldTerrain};
use sim_core::{ContentRegistry, GridPos, Simulation, Tile, TileMap};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

const IMMORTAL_PLANES: &[(&str, &str)] = &[
    ("jade_cloud_heaven", "jade_cloud_terrace"),
    ("star_iron_battlefield", "star_iron_warfront"),
    ("eternal_night_nether_heaven", "nether_moon_dominion"),
    ("empyrean_court_capital", "empyrean_palace"),
];

#[test]
fn phase14_immortal_continents_are_dense_distinct_and_deterministic() {
    let reg = content();

    for &(world_id, expected_biome) in IMMORTAL_PLANES {
        let ws_a = build_full_immortal_continent(1401, world_id, &reg, ContinentSize::Compact);
        let ws_b = build_full_immortal_continent(1401, world_id, &reg, ContinentSize::Compact);

        assert_eq!(ws_a.sites.len(), 48, "{world_id} should generate 48 sites");
        assert_eq!(ws_a.npcs.len(), 48, "{world_id} should generate 48 immortal NPCs");
        assert_eq!(ws_a.sites, ws_b.sites, "{world_id} sites must be deterministic");
        assert_eq!(ws_a.npcs, ws_b.npcs, "{world_id} npcs must be deterministic");

        // Primary citadel and clan HQs use the plane's distinct biome.
        assert_eq!(ws_a.sites[0].biome_id, expected_biome);
        for tpl in clans_for_plane(world_id) {
            assert_eq!(tpl.hq_biome, expected_biome, "clan {} should match plane biome", tpl.id);
        }

        // Verify all 6 procedural Immortal landmark categories are represented.
        for tag in [
            "imm_ascension_pool",
            "imm_jade_mine",
            "imm_medicine_garden",
            "imm_fallen_grotto",
            "imm_planar_bazaar",
            "imm_astral_rift",
        ] {
            let count = ws_a
                .sites
                .iter()
                .filter(|s| s.procedural_tag.as_deref() == Some(tag))
                .count();
            assert!(count >= 3, "{world_id} missing enough `{tag}` sites (got {count})");
        }

        // Terrain biome lookup honors plane identity.
        assert_eq!(
            OverworldTerrain::Plains.local_biome_for_world(world_id),
            expected_biome
        );
    }

    // No mortal placeholders left in any Immortal biome spawn table.
    for biome_id in [
        "jade_cloud_terrace",
        "empyrean_palace",
        "star_ruin_abyss",
        "star_iron_warfront",
        "nether_moon_dominion",
    ] {
        let biome = reg.biomes.get(biome_id).expect("immortal biome exists");
        for sp in &biome.spawns {
            assert_ne!(sp.creature, "sect_elder", "{biome_id} still has mortal sect_elder");
            assert_ne!(sp.creature, "bronze_spider", "{biome_id} still has mortal bronze_spider");
            assert!(
                reg.creatures.contains_key(&sp.creature),
                "{biome_id} references unknown creature `{}`",
                sp.creature
            );
        }
    }
}

#[test]
fn phase14_immortal_creatures_and_landmark_bonuses_spawn_cleanly() {
    let reg = content();
    let map = TileMap::new(20, 14, Tile::Floor);
    let mut sim = Simulation::with_map(reg, 1402, "star_iron_warfront", map).expect("sim builds");

    let new_creatures = [
        "imm_phoenix_guard",
        "imm_taiyi_swordsman",
        "imm_crane_alchemist",
        "imm_star_titan",
        "imm_baihu_marshal",
        "imm_fox_courtesan",
        "imm_nether_ghost_lord",
        "imm_celestial_auctioneer",
        "imm_loose_hermit",
        "imm_fresh_ascendant",
        "imm_cloud_crane",
        "imm_star_golem",
        "imm_void_stalker",
        "imm_yin_fox_demon",
        "imm_thunder_lion",
        "imm_bone_dragon",
        "imm_crimson_phoenix_chick",
        "imm_jade_qilin_calf",
        "imm_eclipse_wraith",
        "imm_astral_sentinel",
    ];
    for (i, cid) in new_creatures.iter().enumerate() {
        let pos = GridPos::new(1 + (i as i32 % 18), 1 + (i as i32 / 18));
        sim.spawn_creature(cid, pos, false)
            .unwrap_or_else(|e| panic!("failed to spawn {cid}: {e}"));
    }

    // Seed bonuses for one immortal landmark (`imm_jade_mine`) and confirm spawns.
    let site_idx = {
        let mut ws = sim.world_mut().resource_mut::<WorldState>();
        let idx = ws.sites.len();
        ws.sites.push(OverworldSite {
            id: idx as u16,
            name: "Celestial Jade Seam".to_string(),
            kind: SiteKind::SecretRealm,
            faction: "orthodox_court".to_string(),
            biome_id: "star_iron_warfront".to_string(),
            realm_biome: None,
            x: 10,
            y: 7,
            danger: 7,
            prosperity: 80,
            cleared: false,
            active_event: None,
            snapshot: None,
            discovered: true,
            procedural_tag: Some("imm_jade_mine".to_string()),
            gate_rung_cleared: 0,
            footprint: Vec::new(),
        });
        idx
    };
    seed_procedural_site_bonuses(&mut sim, site_idx);

    let has_jade = sim
        .world()
        .iter_entities()
        .any(|e| e.get::<DisplayName>().is_some_and(|n| n.0.contains("spirit jade")));
    let has_golem = sim
        .world()
        .iter_entities()
        .any(|e| e.get::<DisplayName>().is_some_and(|n| n.0.contains("Meteor Golem")));
    assert!(has_jade, "imm_jade_mine should spawn immortal spirit jade");
    assert!(has_golem, "imm_jade_mine should spawn Astral Meteor Golem");
}
