//! Phase 7 integration tests: Strict 5-pt Destiny Budget, 22 Boons / 22 Flaws,
//! Random Fate / Full Character Randomize rollers, Family Fate Tiers, World Density Sliders,
//! and Custom Year-0 / Scheduled Sect Architect (`ProtectedAnchor` vs `OrganicHistory`).

use sim_core::components::{Body, Cultivation, Health, Inventory, ItemKind, PartCondition};
use sim_core::content::Element;
use sim_core::destiny::{
    BASE_DESTINY_BUDGET, all_boons, all_flaws, roll_full_random_character, roll_random_fate,
    traits_conflict,
};
use sim_core::persona_stats::PersonaStats;
use sim_core::scenarios::compute_destiny_points;
use sim_core::skills::{SkillId, skill_level, skill_xp_multiplier_pct};
use sim_core::world_history::{
    CustomSectFatePolicy, CustomSectSpec, CustomSectTradition, WorldHistoryLedger,
};
use sim_core::worldgen::{ContinentSize, WorldGenDensity, generate_world_map_configured};
use sim_core::{
    CharacterSpec, ContentRegistry, CustomFamilyMemberSpec, CustomFamilyRelation,
    FamilyMemberTier, FamilyStartPlacement, Simulation, WorldConfig, load_mods_dir,
};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    load_mods_dir(&dir).expect("core mods load")
}

#[test]
fn p7_strict_five_point_destiny_budget_and_flaw_balancing() {
    let reg = content();
    assert_eq!(BASE_DESTINY_BUDGET, 5);
    assert_eq!(all_boons().len(), 22);
    assert_eq!(all_flaws().len(), 22);

    // Greedy build: Heavenly Root (7) + Primordial Chaos Embryo (7) = 14 >> 5 budget.
    let mut spec = CharacterSpec {
        scenario: Some("lone_wanderer".to_string()),
        spirit_root: Some("heavenly_root".to_string()),
        physique: Some("primordial_chaos_flesh".to_string()),
        ..Default::default()
    };
    let (spent, budget, _) = compute_destiny_points(&reg, &spec);
    assert_eq!(budget, 5);
    assert!(spent > budget, "greedy build must exceed strict 5-pt budget (got {spent}/{budget})");

    // Balance it with real Karmic Flaws: crippled_arm (-5), blood_nemesis (-4), thunder_magnet (-4), pill_poison (-2) = -15.
    spec.flaws = vec![
        "crippled_arm".to_string(),
        "blood_nemesis".to_string(),
        "thunder_magnet".to_string(),
        "pill_poison".to_string(),
    ];
    let (balanced_spent, balanced_budget, _) = compute_destiny_points(&reg, &spec);
    assert!(
        balanced_spent <= balanced_budget,
        "flaw-balanced build must pass (got {balanced_spent}/{balanced_budget})"
    );
}

#[test]
fn p7_random_fate_and_full_random_always_legal_and_conflict_free() {
    let reg = content();
    for seed in 1..=30u64 {
        let full = roll_full_random_character(&reg, seed * 97 + 13, false);
        let (spent, budget, _) = compute_destiny_points(&reg, &full);
        assert!(
            spent <= budget,
            "seed {seed}: full random exceeded budget ({spent}/{budget})"
        );
        for (i, a) in full.boons.iter().chain(full.flaws.iter()).enumerate() {
            for b in full.boons.iter().chain(full.flaws.iter()).skip(i + 1) {
                assert!(!traits_conflict(a, b), "seed {seed}: conflict {a} vs {b}");
            }
        }
        // Locked rootless scenario preserves `no_root` cleanly!
        let rl_base = CharacterSpec {
            scenario: Some("rootless_body_temperer".to_string()),
            ..Default::default()
        };
        let rl_rolled = roll_random_fate(&reg, seed * 31 + 7, &rl_base);
        assert_eq!(rl_rolled.spirit_root.as_deref(), Some("no_root"));
        let (sp2, b2, _) = compute_destiny_points(&reg, &rl_rolled);
        assert!(sp2 <= b2, "seed {seed}: rootless roll exceeded budget ({sp2}/{b2})");
    }
}

#[test]
fn p7_boon_flaw_mechanical_effects_and_family_tiers_apply_on_spawn() {
    let reg = content();
    let spec = CharacterSpec {
        scenario: Some("lone_wanderer".to_string()),
        spirit_root: Some("no_root".to_string()),
        physique: Some("none".to_string()),
        boons: vec!["ancestral_ring".to_string(), "alchemy_eye".to_string(), "jade_beauty".to_string()],
        flaws: vec!["crippled_arm".to_string(), "blocked_yin".to_string()],
        custom_family: vec![
            CustomFamilyMemberSpec {
                name: "Elder Mu".to_string(),
                relation: CustomFamilyRelation::Master,
                placement: FamilyStartPlacement::HomeSettlement,
                tier: FamilyMemberTier::GoldenCore,
                ..Default::default()
            },
            CustomFamilyMemberSpec {
                name: "Ailing Kin".to_string(),
                relation: CustomFamilyRelation::Parent,
                placement: FamilyStartPlacement::TravelCompanion,
                tier: FamilyMemberTier::Poisoned,
                ..Default::default()
            },
        ],
        unbound_sandbox: true,
        ..Default::default()
    };
    let mut sim = Simulation::new(
        reg,
        WorldConfig {
            seed: 707,
            continent_size: ContinentSize::Compact,
            history_years: 100,
            character: Some(spec),
            ..Default::default()
        },
    )
    .expect("spawn succeeds");
    let p = sim.player().unwrap();

    // Rootless spirit root kept explicitly.
    assert_eq!(
        sim.world().get::<sim_core::components::SpiritRoot>(p).map(|s| s.0.as_str()),
        Some("no_root")
    );
    // ancestral_ring granted cosmos_storage_ring.
    let has_ring = sim
        .world()
        .get::<Inventory>(p)
        .is_some_and(|inv| {
            inv.items
                .iter()
                .any(|&it| sim.world().get::<ItemKind>(it).is_some_and(|k| k.0 == "cosmos_storage_ring"))
        });
    assert!(has_ring, "ancestral_ring must grant cosmos_storage_ring");
    // alchemy_eye awakened FurnaceTamer Lv.4 and raised XP multiplier above 100%.
    assert!(skill_level(sim.world(), p, SkillId::FurnaceTamer) >= 4);
    assert!(skill_xp_multiplier_pct(sim.world(), p, SkillId::FurnaceTamer) >= 135);
    // crippled_arm severed an arm & awakened OneArmedBalance.
    assert!(skill_level(sim.world(), p, SkillId::OneArmedBalance) >= 2);
    let severed_arm = sim
        .world()
        .get::<Body>(p)
        .is_some_and(|b| b.parts.iter().any(|pt| matches!(pt.kind.as_str(), "arm" | "hand") && pt.condition == PartCondition::Severed));
    assert!(severed_arm, "crippled_arm must sever an arm/hand part");
    // blocked_yin clogged at least 3 meridians.
    let mer_kind = sim.content().rules.meridian_kind.clone();
    let clogged = sim
        .world()
        .get::<Body>(p)
        .map_or(0, |b| b.parts.iter().filter(|pt| pt.kind == mer_kind && pt.condition == PartCondition::Blocked).count());
    assert!(clogged >= 3, "blocked_yin must clog 3 meridians (got {clogged})");
    // jade_beauty shifted beauty strongly positive.
    assert!(sim.world().get::<PersonaStats>(p).is_some_and(|ps| ps.beauty > 20));
    // Golden Core family elder & Poisoned kin spawned at their expected realms/HP.
    let mut found_core = false;
    let mut found_poisoned = false;
    for er in sim.world().iter_entities() {
        if let Some(dn) = er.get::<sim_core::components::DisplayName>() {
            if dn.0 == "Elder Mu" {
                found_core = er.get::<Cultivation>().is_some_and(|c| c.realm == "core_formation");
            }
            if dn.0 == "Ailing Kin" {
                found_poisoned = er.get::<Health>().is_some_and(|h| h.current < h.max / 2);
            }
        }
    }
    assert!(found_core, "Golden Core family elder must spawn at core_formation");
    assert!(found_poisoned, "Poisoned kin must spawn wounded (<50% HP)");
}

#[test]
fn p7_world_density_sliders_and_custom_sect_architect() {
    let reg = content();
    // Default density stays bit-identical to generate_world_map_sized.
    let (_, base_sites) = generate_world_map_configured(
        42,
        "Willow Ford",
        sim_core::world_sim::SiteKind::Village,
        "willow_ford",
        "river_village",
        Some("misty_bamboo_forest".to_string()),
        &reg,
        ContinentSize::Continental,
        WorldGenDensity::default(),
    );
    let (_, dense_sites) = generate_world_map_configured(
        42,
        "Willow Ford",
        sim_core::world_sim::SiteKind::Village,
        "willow_ford",
        "river_village",
        Some("misty_bamboo_forest".to_string()),
        &reg,
        ContinentSize::Continental,
        WorldGenDensity { settlement_pct: 200, liveliness_pct: 200, realms_pct: 200 },
    );
    assert!(dense_sites.len() > base_sites.len() + 20, "high density must add extra settlements & realms");
    let base_fg = base_sites.iter().filter(|s| s.danger >= 7).count();
    let dense_fg = dense_sites.iter().filter(|s| s.danger >= 7).count();
    assert!(dense_fg > base_fg, "high realms density must add extra 7*-9* Forbidden Grounds");

    // ProtectedAnchor survives 400 yrs & grows multi-tile footprint; OrganicHistory can survive or fall into causal_ruin.
    let protected = CustomSectSpec {
        name: "Eternal Jade Pavilion".to_string(),
        tradition: CustomSectTradition::Orthodox,
        element: Element::Wood,
        emergence_year: 0,
        fate_policy: CustomSectFatePolicy::ProtectedAnchor,
    };
    let sim = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 88,
            continent_size: ContinentSize::Continental,
            history_years: 400,
            density: WorldGenDensity { settlement_pct: 100, liveliness_pct: 200, realms_pct: 100 },
            custom_sects: vec![protected],
            ..Default::default()
        },
    )
    .unwrap();
    let ws = sim.world_state();
    assert!(ws.npcs.len() > 20, "200% liveliness must add extra background NPCs");
    let cs = ws.history.custom_sects.first().expect("custom sect recorded");
    assert!(cs.founded && !cs.fallen_ruin, "ProtectedAnchor sect must survive 400 yrs");
    assert!(cs.tile_span >= 2, "ProtectedAnchor sect should expand footprint (got {}T)", cs.tile_span);
    assert!(ws.factions.contains_key(&cs.faction_id), "surviving custom sect must register in live factions");

    // Across multiple seeds, at least one OrganicHistory sect falls into a causal ruin with a FallenSectRecord.
    let mut saw_organic_ruin = false;
    for seed in 1..=25u64 {
        let (mut grid, mut sites) = generate_world_map_configured(
            seed,
            "Willow Ford",
            sim_core::world_sim::SiteKind::Village,
            "willow_ford",
            "river_village",
            None,
            &reg,
            ContinentSize::Compact,
            WorldGenDensity::default(),
        );
        let mut ledger = WorldHistoryLedger::new(seed, 600);
        ledger.attach_custom_sects(
            &[CustomSectSpec {
                name: "Fragile Ember Hall".to_string(),
                tradition: CustomSectTradition::Monastic,
                element: Element::Fire,
                emergence_year: 0,
                fate_policy: CustomSectFatePolicy::OrganicHistory,
            }],
            &reg,
            &mut grid,
            &mut sites,
            ContinentSize::Compact,
        );
        ledger.step_years(&reg, &mut grid, &mut sites, 600);
        if ledger.custom_sects[0].fallen_ruin {
            saw_organic_ruin = true;
            assert!(
                ledger.fallen_sects.iter().any(|fs| fs.sect_name == "Fragile Ember Hall"),
                "fallen organic sect must log a FallenSectRecord"
            );
            break;
        }
    }
    assert!(saw_organic_ruin, "expected at least one OrganicHistory sect to fall into an explorable ruin across 25 seeds");
}

#[test]
fn opt_player_hud_summary_matches_entity_view() {
    let reg = content();
    let mut sim = Simulation::new(
        reg,
        WorldConfig {
            seed: 42,
            continent_size: ContinentSize::Compact,
            history_years: 50,
            ..Default::default()
        },
    )
    .expect("sim created");
    let (ent, name, hp) = sim.player_hud_summary().expect("player summary present");
    let view = sim
        .entity_views()
        .into_iter()
        .find(|v| v.is_player)
        .expect("player view present");
    assert_eq!(ent, view.entity);
    assert_eq!(name, view.name);
    assert_eq!(hp, view.health);
}
