//! V3.1 Visual Overhaul, 18-Slot 96x96 Portraits (L/R Heterochromia), PersonaStats,
//! Double-Edged Beauty, Veil Mitigation, Foundation+ Bone-Sculpting, Immortal Dread,
//! Hygiene & "Mad Daoist" Psychosis. Fixed ChaCha8Rng / WorldConfig seeds.

use bevy_ecs::prelude::Entity;
use sim_core::components::{Body, Cultivation, DisplayName, Energy, Health, HostileAi, Persona, Portrait, Qi, Sex};
use sim_core::content::PortraitSlot;
use sim_core::grid::GridPos;
use sim_core::interact::buy_price_copper;
use sim_core::persona_stats::{
    PersonaOverride, PersonaStats, apply_character_override, beauty_label, is_face_veiled,
    is_immortal_tier, mad_daoist_evasion_bonus, react_social_visage,
};
use sim_core::portrait::{PortraitOverride, build_custom_portrait, preview_custom_rgba};
use sim_core::species::PlayableSpecies;
use sim_core::surfaces::{SurfaceKind, place_surface};
use sim_core::{CharacterSpec, ContentRegistry, SaveGame, Simulation, WorldConfig};
use std::path::PathBuf;

fn load_core_mods() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn eighteen_slot_96x96_portrait_heterochromia_and_palette_preview_work() {
    let reg = load_core_mods();
    let style = reg.portrait_style.as_ref().expect("portrait style loaded");
    assert_eq!(style.size, 96);
    assert_eq!(PortraitSlot::GENERATED.len(), 24);

    let mut ovr = PortraitOverride {
        slot_parts: vec![String::new(); 24],
        skin: Some(1),
        hair: Some(2),
        eyes: Some(2),
        eyes_right: Some(5),
        cloth: Some(1),
        ..Default::default()
    };
    ovr.slot_parts[22] = "head_jade_hairpin".to_string();

    let (sz, preview_rgba) = preview_custom_rgba(
        &reg,
        101,
        555,
        Sex::Female,
        22,
        None,
        PlayableSpecies::Human,
        Some(&ovr),
    )
    .expect("96x96 portrait composes");
    assert_eq!(sz, 96);
    assert_eq!(preview_rgba.len(), 96 * 96 * 4);

    let built = build_custom_portrait(
        &reg,
        101,
        555,
        Persona { sex: Sex::Female, age: 22 },
        PlayableSpecies::Human,
        Some(&ovr),
    )
    .unwrap();
    assert_eq!(built.eyes, 2);
    assert_eq!(built.eyes_right, Some(5));
    let img = sim_core::portrait::compose(&reg, &built, Some(Persona { sex: Sex::Female, age: 22 }), &[]).unwrap();
    assert_eq!(img.to_rgba(&style.palette), preview_rgba);

    // Distinct left vs right iris pixels must exist in the iris coordinates (around x=36,y=36 vs x=57,y=36).
    let left_px = img.pixels[36 * 96 + 36];
    let right_px = img.pixels[36 * 96 + 57];
    assert_ne!(left_px, right_px, "heterochromia L/R iris pixels should differ");
}

#[test]
fn beauty_early_locked_veil_mitigation_bone_sculpting_and_immortal_dread() {
    let reg = load_core_mods();
    // Early Beauty cannot be buffed past mortal bounds without Unbound Sandbox.
    let base = PersonaStats::default();
    let clamped = apply_character_override(
        base,
        Some(&PersonaOverride { beauty: Some(98), ..Default::default() }),
        false,
    );
    assert_eq!(clamped.beauty, 55, "Beauty stays early-locked below +75 without sandbox");

    let mut sim = Simulation::new(
        reg,
        WorldConfig {
            seed: 42,
            character: Some(CharacterSpec {
                name: Some("Shen Scarface".into()),
                tutorial: Some(false),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap();
    let p = sim.player().unwrap();
    let ppos = *sim.world().get::<GridPos>(p).unwrap();
    let merchant: Entity = sim.spawn_creature("merchant", GridPos::new(ppos.x + 1, ppos.y), false).unwrap();
    let sword = sim.spawn_item("spirit_iron_jian", ppos).unwrap();

    // Baseline normal price.
    sim.world_mut().entity_mut(p).insert(PersonaStats { beauty: 10, hygiene: 90, sanity: 90, ..Default::default() });
    let normal_price = buy_price_copper(sim.world(), p, merchant, sword).unwrap();

    // Monstrous unmasked Beauty <= -60 raises prices + triggers revulsion/horror.
    sim.world_mut().entity_mut(p).insert(PersonaStats {
        beauty: -86,
        hygiene: 90,
        sanity: 90,
        ..Default::default()
    });
    assert!(!is_face_veiled(sim.world(), p));
    let grotesque_price = buy_price_copper(sim.world(), p, merchant, sword).unwrap();
    assert!(grotesque_price > normal_price, "unmasked monstrous visage raises price: {grotesque_price} vs {normal_price}");

    // Equipping silk_face_veil neutralizes revulsion & markup.
    let veil = sim.spawn_item("silk_face_veil", ppos).unwrap();
    if let Some(mut body) = sim.world_mut().get_mut::<Body>(p)
        && let Some(head) = body.parts.iter_mut().find(|bp| bp.kind == "head" && !bp.internal)
    {
        head.equipped = Some(veil);
    }
    assert!(is_face_veiled(sim.world(), p));
    let veiled_price = buy_price_copper(sim.world(), p, merchant, sword).unwrap();
    assert_eq!(veiled_price, normal_price, "wearing silk_face_veil should normalize merchant price");

    // Mortal cannot perform Bone-Sculpting; requires Foundation+.
    let err = sim.sculpt_bone_visage().unwrap_err();
    assert!(err.contains("Foundation Establishment"), "unexpected error: {err}");

    // Advance to Foundation Establishment + grant Qi + jade salve and attempt Bone-Sculpting.
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(p) {
        c.realm = "foundation_establishment".to_string();
    }
    if let Some(mut q) = sim.world_mut().get_mut::<Qi>(p) {
        q.current = 12;
        q.max = 12;
    }
    let salve = sim.spawn_item("jade_bone_sculpting_salve", ppos).unwrap();
    sim.world_mut().get_mut::<sim_core::components::Inventory>(p).unwrap().items.push(salve);
    let sculpt_msg = sim.sculpt_bone_visage().unwrap();
    assert!(!sculpt_msg.is_empty());

    // Clear veil, set scarred grotesque state, and trigger Unmask & Horrify against nearby hostile.
    if let Some(mut b) = sim.world_mut().get_mut::<Body>(p)
        && let Some(head) = b.parts.iter_mut().find(|bp| bp.kind == "head" && !bp.internal)
    {
        head.equipped = None;
    }
    sim.world_mut().entity_mut(p).insert(PersonaStats {
        beauty: -80,
        sculpt_botches: 2,
        hygiene: 80,
        sanity: 85,
        ..Default::default()
    });
    let foe = sim.spawn_creature("bandit_chief", GridPos::new(ppos.x, ppos.y + 1), false).unwrap();
    sim.world_mut().entity_mut(foe).insert((HostileAi, Energy { current: 100, speed: 100 }));
    let hp_before = sim.world().get::<Health>(foe).unwrap().current;
    let hor_msg = sim.unmask_horrify().unwrap();
    assert!(hor_msg.contains("horr"), "{hor_msg}");
    assert!(sim.world().get::<Health>(foe).unwrap().current < hp_before);
    assert_eq!(sim.world().get::<Energy>(foe).unwrap().current, 0);

    // Immortal Realm neutralizes Beauty and turns scars/botches into +35+ Sundering Dread.
    if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(p) {
        c.realm = "true_immortal".to_string();
    }
    assert!(is_immortal_tier(sim.world(), p));
    let ps = *sim.world().get::<PersonaStats>(p).unwrap();
    let label = beauty_label(&ps, false, true);
    assert!(label.contains("Immortal Neutralized") && label.contains("Sundering Dread"), "{label}");
    let visage = sim_core::persona_stats::social_visage_profile(sim.world(), merchant, p);
    assert_eq!(visage.effective_beauty, 0);
    assert!(visage.sundering_dread >= 35);

    let has_name = sim.world().get::<DisplayName>(p).is_some();
    assert!(has_name);
    react_social_visage(sim.world_mut(), p, merchant);
}

#[test]
fn mad_daoist_psychosis_hygiene_spirit_spring_and_save_roundtrip() {
    let reg = load_core_mods();
    let mut sim = Simulation::new(
        reg.clone(),
        WorldConfig {
            seed: 99,
            character: Some(CharacterSpec { tutorial: Some(false), ..Default::default() }),
            ..Default::default()
        },
    )
    .unwrap();
    let p = sim.player().unwrap();
    sim.world_mut().entity_mut(p).insert(PersonaStats {
        beauty: 12,
        hygiene: 20,
        sanity: 28,
        ..Default::default()
    });
    assert!(mad_daoist_evasion_bonus(sim.world(), p) >= 12);

    // Wash cleanly at Spirit Spring restores Hygiene to 100 and boosts Sanity.
    let ppos = *sim.world().get::<GridPos>(p).unwrap();
    place_surface(sim.world_mut(), ppos, SurfaceKind::SpiritSpring, None);
    let wmsg = sim.wash_in_spirit_spring().unwrap();
    assert!(wmsg.contains("Spirit Spring"), "{wmsg}");
    let after = *sim.world().get::<PersonaStats>(p).unwrap();
    assert_eq!(after.hygiene, 100);
    assert_eq!(after.sanity, 33);

    // Entity saves and reloads preserving Portrait eyes_right and PersonaStats!
    if let Some(mut por) = sim.world_mut().get_mut::<Portrait>(p) {
        por.eyes_right = Some(4);
    }
    let save_json = serde_json::to_string(&sim.save()).unwrap();
    let parsed: SaveGame = serde_json::from_str(&save_json).unwrap();
    let mut reloaded = Simulation::load(reg, &parsed).unwrap();
    let rp = reloaded.player().unwrap();
    let rstats = *reloaded.world().get::<PersonaStats>(rp).unwrap();
    assert_eq!(rstats, after);
    assert_eq!(reloaded.world().get::<Portrait>(rp).unwrap().eyes_right, Some(4));
}
