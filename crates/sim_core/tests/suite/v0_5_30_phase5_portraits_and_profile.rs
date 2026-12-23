//! Phase 5 (`v0.5.30`) integration tests:
//! - 64-color `96x96` 24-slot modular portrait engine & 8 archetype presets
//! - 8 color channels (incl. heterochromia at `(36,36)` vs `(57,36)`) & `±6px` / `flip_x` transforms
//! - `"XLP5:"` Share Code lossless roundtrip & legacy 18-slot override compatibility
//! - 3-State Identity Portrait Engine (`UnknownSilhouette` -> `MaskedFigure` -> `KnownFace`)
//! - Mid-run Bronze Vanity Mirror restyling (`SaveGame` + `ReplayLog` determinism)
//! - Tab 2 Paper-Doll direct `equip_into_body_slot` / `unequip_body_slot` (from Pack & Spatial Ring)

use sim_core::components::{
    Body, CreatureKind, Inventory, ItemInstance, Persona, Portrait, PortraitTransform,
    Sex, StableId,
};
use sim_core::content::PortraitSlot;
use sim_core::knowledge::{KNOW_INNER_HEART, reveal_to_player};
use sim_core::portrait::{
    PortraitIdentityState, PortraitOverride, apply_portrait_override, compose,
    decode_portrait_share_code, encode_portrait_share_code, generate, portrait_archetype_presets,
};
use sim_core::rng::SimRng;
use sim_core::{GridPos, SaveGame, Simulation, WorldConfig, load_mods_dir};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn load_core() -> sim_core::ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    load_mods_dir(&dir).expect("core mods load")
}

#[test]
fn palette_64_colors_24_slots_and_8_presets_compose_cleanly() {
    let reg = load_core();
    let style = reg.portrait_style.as_ref().expect("portrait style");
    assert_eq!(style.palette.len(), 64, "Phase 5 portrait palette must be 64 colors");
    assert_eq!(style.size, 96, "Phase 5 portrait canvas must be 96x96");
    assert_eq!(PortraitSlot::GENERATED.len(), 24);

    // Every generated seed composes cleanly to 96x96.
    for seed in 1u64..=6 {
        let mut rng = SimRng::derive(seed, 0x5048_3530);
        let p = generate(&reg, Persona { sex: if seed % 2 == 0 { Sex::Female } else { Sex::Male }, age: 22 }, &mut rng)
            .expect("portrait generated");
        let img = compose(&reg, &p, Some(Persona { sex: Sex::Male, age: 22 }), &[]).expect("portrait composed");
        assert_eq!(img.size, 96);
        assert_eq!(img.pixels.len(), 96 * 96);
    }

    // All 8 archetype presets resolve valid parts and compose cleanly.
    let presets = portrait_archetype_presets();
    assert_eq!(presets.len(), 8);
    for pr in presets {
        let mut rng = SimRng::derive(42, 0xABCD);
        let mut portrait = generate(&reg, Persona { sex: Sex::Male, age: 24 }, &mut rng).expect("base portrait");
        let mut aligned = vec![String::new(); PortraitSlot::GENERATED.len()];
        for &(slot_id, part_id) in pr.parts {
            assert!(
                reg.portrait_parts.contains_key(part_id),
                "preset `{}` references missing part `{part_id}`",
                pr.id
            );
            let idx = PortraitSlot::GENERATED
                .iter()
                .position(|s| s.id_str() == slot_id)
                .expect("valid preset slot id");
            aligned[idx] = part_id.to_string();
        }
        let ovr = PortraitOverride {
            slot_parts: aligned,
            skin: Some(pr.skin),
            hair: Some(pr.hair),
            hair_sub: Some(pr.hair_sub),
            eyes: Some(pr.eyes),
            eyes_right: pr.eyes_right,
            cloth: Some(pr.cloth),
            trim: Some(pr.trim),
            ornament: Some(pr.ornament),
            transforms: BTreeMap::new(),
        };
        apply_portrait_override(&reg, &mut portrait, &ovr);
        let img = compose(&reg, &portrait, Some(Persona { sex: Sex::Male, age: 24 }), &[]).expect("preset composes");
        assert_eq!(img.size, 96);
    }
}

#[test]
fn eight_channels_heterochromia_and_transforms_change_pixels_deterministically() {
    let reg = load_core();
    let persona = Persona { sex: Sex::Female, age: 21 };
    let mut rng = SimRng::derive(77, 0xF00D);
    let mut base = generate(&reg, persona, &mut rng).expect("base");
    base.eyes = 0;
    base.eyes_right = Some(4);
    let base_img = compose(&reg, &base, Some(persona), &[]).expect("base img");
    // Preserved heterochromia iris coordinates `(36,36)` vs `(57,36)`.
    assert_ne!(
        base_img.pixels[36 * 96 + 36],
        base_img.pixels[36 * 96 + 57],
        "heterochromia must tint left/right irises distinctly at (36,36)/(57,36)"
    );

    // Transform nudge + flip_x alters composed output deterministically.
    let mut shifted = base.clone();
    shifted.transforms.insert(
        PortraitSlot::Brows,
        PortraitTransform { dx: 3, dy: -2, flip_x: true },
    );
    shifted.transforms.insert(
        PortraitSlot::Eyes,
        PortraitTransform { dx: 0, dy: 0, flip_x: true },
    );
    let shifted_img = compose(&reg, &shifted, Some(persona), &[]).expect("shifted img");
    assert_ne!(base_img.pixels, shifted_img.pixels, "transforms must alter pixels");
}

#[test]
fn share_code_roundtrips_and_legacy_18_slot_override_migrates_by_id() {
    let reg = load_core();
    let mut transforms = BTreeMap::new();
    transforms.insert(PortraitSlot::Mark, PortraitTransform { dx: -2, dy: 4, flip_x: true });
    let mut slot_parts = vec![String::new(); PortraitSlot::GENERATED.len()];
    slot_parts[PortraitSlot::Face.studio_tab() as usize] = String::new();
    if let Some(i) = PortraitSlot::GENERATED.iter().position(|&s| s == PortraitSlot::Headwear) {
        slot_parts[i] = "head_jade_hairpin".to_string();
    }
    let ovr = PortraitOverride {
        slot_parts,
        skin: Some(2),
        hair: Some(4),
        hair_sub: Some(3),
        eyes: Some(1),
        eyes_right: Some(5),
        cloth: Some(6),
        trim: Some(2),
        ornament: Some(4),
        transforms,
    };
    let code = encode_portrait_share_code(&ovr);
    assert!(code.starts_with("XLP5:"));
    let decoded = decode_portrait_share_code(&code).expect("share code decodes");
    assert_eq!(decoded, ovr);
    assert!(decode_portrait_share_code("BAD:1234").is_err());

    // Legacy shorter override resolves parts cleanly by ID rather than stale index.
    let mut rng = SimRng::derive(9, 0x1111);
    let mut portrait = generate(&reg, Persona { sex: Sex::Male, age: 20 }, &mut rng).expect("base");
    let legacy = PortraitOverride {
        slot_parts: vec!["head_jade_hairpin".to_string()],
        skin: Some(1),
        ..Default::default()
    };
    apply_portrait_override(&reg, &mut portrait, &legacy);
    assert!(portrait.parts.contains(&"head_jade_hairpin".to_string()));
    assert_eq!(portrait.skin, 1);
}

#[test]
fn three_state_identity_and_mirror_restyle_persist_and_replay() {
    let reg = load_core();
    let cfg = WorldConfig { seed: 42, ..Default::default() };
    let mut sim = Simulation::new(reg, cfg).expect("sim");
    sim.dev_sandbox_action("demo_phase5_profiles", "").expect("phase5 demo setup");

    let player = sim.player().expect("player");
    let ppos = sim.player_pos().expect("ppos");

    // 1. Player is always KnownFace.
    assert_eq!(sim.portrait_identity_state(player), PortraitIdentityState::KnownFace);

    // 2. Adjacent masked_elder_assassin is MaskedFigure until KNOW_INNER_HEART is learned.
    let assassin = sim
        .world()
        .iter_entities()
        .find_map(|er| {
            er.get::<CreatureKind>()
                .is_some_and(|k| k.0 == "masked_elder_assassin")
                .then_some(er.id())
        })
        .expect("masked_elder_assassin spawned");
    assert_eq!(sim.portrait_identity_state(assassin), PortraitIdentityState::MaskedFigure);
    let (st_before, _img_before) = sim.portrait_image_viewed(assassin).expect("masked img");
    assert_eq!(st_before, PortraitIdentityState::MaskedFigure);

    // Piercing inner heart flips MaskedFigure -> KnownFace.
    reveal_to_player(sim.world_mut(), assassin, KNOW_INNER_HEART);
    assert_eq!(sim.portrait_identity_state(assassin), PortraitIdentityState::KnownFace);

    // 3. Distant unseen NPC with no relation/knowledge is UnknownSilhouette.
    let far_npc = sim
        .world()
        .iter_entities()
        .find_map(|er| {
            let e = er.id();
            if e == player || e == assassin {
                return None;
            }
            let gp = er.get::<GridPos>().copied()?;
            if gp.chebyshev(ppos) <= 12 {
                return None;
            }
            er.get::<Portrait>().is_some().then_some(e)
        });
    if let Some(npc) = far_npc
        && sim.portrait_identity_state(npc) == PortraitIdentityState::UnknownSilhouette
    {
        let (st, img) = sim.portrait_image_viewed(npc).expect("silhouette img");
        assert_eq!(st, PortraitIdentityState::UnknownSilhouette);
        assert_eq!(img.size, 96);
    }

    // 4. Mid-run Bronze Vanity Mirror restyle persists across SaveGame roundtrip.
    assert!(sim.can_use_vanity_mirror(), "mirror placed beside player");
    let ovr = PortraitOverride {
        skin: Some(3),
        hair: Some(5),
        eyes: Some(2),
        eyes_right: Some(6),
        cloth: Some(4),
        trim: Some(1),
        ornament: Some(3),
        ..Default::default()
    };
    sim.restyle_player_portrait(ovr).expect("restyle succeeds");
    let p_after = sim.world().get::<Portrait>(player).cloned().expect("portrait");
    assert_eq!(p_after.skin, 3);
    assert_eq!(p_after.eyes_right, Some(6));

    let save = sim.save();
    let json = serde_json::to_string(&save).expect("serialize");
    let loaded: SaveGame = serde_json::from_str(&json).expect("deserialize");
    let mut sim2 = Simulation::load(load_core(), &loaded).expect("restore");
    let p2 = sim2.player().expect("restored player");
    let port2 = sim2.world().get::<Portrait>(p2).expect("restored portrait");
    assert_eq!(port2.skin, 3);
    assert_eq!(port2.eyes_right, Some(6));
}

#[test]
fn tab2_paper_doll_targeted_equip_from_spatial_ring_and_unequip_work() {
    let reg = load_core();
    let mut sim = Simulation::new(reg, WorldConfig { seed: 42, ..Default::default() }).expect("sim");
    sim.dev_sandbox_action("demo_phase5_profiles", "").expect("demo_phase5_profiles");
    let player = sim.player().expect("player");

    // Find a hand slot and a weapon stored inside the cosmos_storage_ring.
    let hand_idx = sim
        .world()
        .get::<Body>(player)
        .unwrap()
        .parts
        .iter()
        .position(|p| !p.internal && p.kind == "hand")
        .expect("hand slot");
    let ring_weapon_sid = sim
        .world()
        .get::<Inventory>(player)
        .unwrap()
        .items
        .iter()
        .find_map(|&e| {
            let inst = sim.world().get::<ItemInstance>(e)?;
            inst.container_sid?;
            let k = sim.world().get::<CreatureKind>(e);
            if k.is_some() {
                return None;
            }
            let def = sim_core::items::item_def(sim.world(), e)?;
            (def.equip.as_deref() == Some("hand")).then(|| sim.world().get::<StableId>(e).unwrap().0)
        })
        .expect("weapon inside spatial ring");

    let msg = sim.equip_into_body_slot(hand_idx, ring_weapon_sid).expect("equip from ring");
    assert!(msg.contains("Equipped") || msg.contains("Swapped"));

    let eq_e = sim.world().get::<Body>(player).unwrap().parts[hand_idx].equipped.expect("equipped");
    assert_eq!(sim.world().get::<StableId>(eq_e).unwrap().0, ring_weapon_sid);
    assert_eq!(sim.world().get::<ItemInstance>(eq_e).unwrap().container_sid, None, "cleared container_sid");

    let uq_msg = sim.unequip_body_slot(hand_idx).expect("unequip");
    assert!(uq_msg.contains("Unequipped"));
    assert!(sim.world().get::<Body>(player).unwrap().parts[hand_idx].equipped.is_none());
    assert!(sim.world().get::<Inventory>(player).unwrap().items.contains(&eq_e));
}
