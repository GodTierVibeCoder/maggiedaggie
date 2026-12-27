//! Phase 18 (`v0.5.30`): 5-Layer Modular Custom Dao Forge (Delivery + Payloads + Dao Vows +
//! Scriptures + VFX) and pure-data Qud-style `VfxEventQueue` emissions & shockwave triggers.

use sim_core::components::{CombatStatus, Cultivation, Health, Qi, Techniques};
use sim_core::content::Element;
use sim_core::cultivation::handle_technique;
use sim_core::dao_creation::{
    ArtDelivery, ArtPayload, ArtVfxMotif, ArtVow, CustomArtKind, CustomArtSpec,
    CustomArtsRegistry, ScriptureLaw, evaluate_custom_art_budget,
};
use sim_core::scene_popups::{ScenePopupQueue, VfxEvent};
use sim_core::surfaces::{SurfaceKind, SurfaceMap};
use sim_core::systems::knockback_entity;
use sim_core::{ContentRegistry, GridPos, SaveGame, Simulation, Tile, TileMap};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn open_sim(seed: u64) -> Simulation {
    let mut map = TileMap::new(22, 16, Tile::Floor);
    for x in 0..22 {
        map.set(GridPos::new(x, 0), Tile::Wall);
        map.set(GridPos::new(x, 15), Tile::Wall);
    }
    for y in 0..16 {
        map.set(GridPos::new(0, y), Tile::Wall);
        map.set(GridPos::new(21, y), Tile::Wall);
    }
    let mut sim = Simulation::with_map(content(), seed, "market_town", map).expect("sim");
    let player = sim.spawn_creature("wanderer", GridPos::new(6, 8), true).expect("player");
    {
        let w = sim.world_mut();
        w.get_mut::<Cultivation>(player).unwrap().realm = "core_formation".into();
        w.get_mut::<sim_core::components::DaoMastery>(player).unwrap().daos.insert("sword".into(), 260);
        w.get_mut::<sim_core::components::DaoMastery>(player).unwrap().daos.insert("sabre".into(), 260);
        w.get_mut::<sim_core::components::DaoMastery>(player).unwrap().daos.insert("thunder".into(), 260);
        w.get_mut::<Qi>(player).unwrap().max = 120;
        w.get_mut::<Qi>(player).unwrap().current = 120;
        w.get_mut::<Health>(player).unwrap().max = 120;
        w.get_mut::<Health>(player).unwrap().current = 120;
    }
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = 120;
    sim.world_mut().get_mut::<Health>(player).unwrap().current = 120;
    sim.refresh_vision();
    sim
}

#[test]
fn dao_forge_budget_vows_and_save_roundtrip() {
    let mut sim = open_sim(1801);
    let player = sim.player().unwrap();

    let base_spec = CustomArtSpec {
        name: "Base Wave".into(),
        kind: CustomArtKind::QiBolt,
        dao: "sword".into(),
        element: Some(Element::Metal),
        delivery: Some(ArtDelivery::PiercingLine),
        payloads: vec![ArtPayload::HeavyKnockback, ArtPayload::PaintSurface],
        ..Default::default()
    };
    let vowed_spec = CustomArtSpec {
        vows: vec![ArtVow::BloodSacrifice, ArtVow::DesperateDao],
        ..base_spec.clone()
    };
    let f_base = evaluate_custom_art_budget(sim.world(), player, &base_spec);
    let f_vow = evaluate_custom_art_budget(sim.world(), player, &vowed_spec);
    assert_eq!(f_vow.budget_cap, f_base.budget_cap + 58, "BloodSacrifice(28) + DesperateDao(30)");

    let spec = CustomArtSpec {
        name: "Heavenly Thunder Arc".into(),
        kind: CustomArtKind::QiBolt,
        dao: "thunder".into(),
        element: Some(Element::Fire),
        delivery: Some(ArtDelivery::ChainArc),
        payloads: vec![ArtPayload::StunImpact, ArtPayload::PaintSurface, ArtPayload::QiSiphon],
        vows: vec![ArtVow::WindupStance],
        power_scale: 130,
        bonus_range: 1,
        extra_qi_cost: 2,
        vfx_motif: Some(ArtVfxMotif::JaggedLightning),
        vfx_color: 30,
        callout: "THUNDER JUDGEMENT!".into(),
        ..Default::default()
    };
    let msg = sim.create_custom_art(spec).expect("forge 5-layer art");
    assert!(msg.contains("Heavenly Thunder Arc"), "{msg}");

    let json = sim.save().to_json();
    let restored = SaveGame::from_json(&json).expect("deser");
    let loaded = Simulation::load(content(), &restored).expect("load");
    let reg = loaded.world().resource::<CustomArtsRegistry>();
    let saved = reg.techniques.values().next().expect("saved tech");
    assert_eq!(saved.delivery, ArtDelivery::ChainArc);
    assert_eq!(saved.payloads.len(), 3);
    assert_eq!(saved.vows, vec![ArtVow::WindupStance]);
    assert_eq!(saved.vfx_motif, ArtVfxMotif::JaggedLightning);
    assert_eq!(saved.callout, "THUNDER JUDGEMENT!");
}

#[test]
fn custom_delivery_shapes_payloads_and_vfx_events_fire() {
    let mut sim = open_sim(1802);
    let player = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();

    // Forge Piercing Line with HeavyKnockback + PaintSurface + Shockwave VFX
    let spec = CustomArtSpec {
        name: "Blazing Sword Ray".into(),
        kind: CustomArtKind::QiBolt,
        dao: "sword".into(),
        element: Some(Element::Fire),
        delivery: Some(ArtDelivery::PiercingLine),
        payloads: vec![ArtPayload::HeavyKnockback, ArtPayload::PaintSurface, ArtPayload::StunImpact],
        power_scale: 130,
        vfx_motif: Some(ArtVfxMotif::FlameWave),
        vfx_color: 26,
        callout: "BURN THE SKY!".into(),
        ..Default::default()
    };
    sim.create_custom_art(spec).expect("forge");
    let slot = sim
        .world()
        .get::<Techniques>(player)
        .unwrap()
        .0
        .iter()
        .position(|id| id.starts_with("custom_art_"))
        .unwrap() as u8;

    let f1 = sim.spawn_creature("jackal_bandit", GridPos::new(ppos.x + 2, ppos.y), false).unwrap();
    let f2 = sim.spawn_creature("jackal_bandit", GridPos::new(ppos.x + 4, ppos.y), false).unwrap();
    sim.refresh_vision();
    sim.world_mut().resource_mut::<ScenePopupQueue>().drain_vfx();
    sim.world_mut().resource_mut::<ScenePopupQueue>().drain_all();

    handle_technique(sim.world_mut(), player, slot, GridPos::new(ppos.x + 5, ppos.y));

    let vfx = sim.world_mut().resource_mut::<ScenePopupQueue>().drain_vfx();
    assert!(vfx.iter().any(|e| matches!(e, VfxEvent::Beam { .. })), "expected Beam VFX");
    assert!(
        vfx.iter().any(|e| matches!(e, VfxEvent::CellBurst { shockwave: true, .. })),
        "high-tier custom art must emit shockwave ring"
    );
    assert!(
        vfx.iter().any(|e| matches!(e, VfxEvent::CameraPulse { .. })),
        "high-tier custom art must emit CameraPulse"
    );
    let (_sc, _t, floats) = sim.world_mut().resource_mut::<ScenePopupQueue>().drain_all();
    assert!(floats.iter().any(|f| f.text == "BURN THE SKY!" && f.kind == "callout"));

    // Both foes along line were hit & stunned/knocked back; surface painted with Fire.
    assert!(sim.world().get::<CombatStatus>(f1).is_some_and(|cs| cs.stunned_turns >= 1));
    assert!(sim.world().get::<CombatStatus>(f2).is_some_and(|cs| cs.stunned_turns >= 1));
    assert_eq!(
        sim.world().resource::<SurfaceMap>().0.get(&GridPos::new(ppos.x + 2, ppos.y)).map(|c| c.kind),
        Some(SurfaceKind::Fire)
    );

    // Wall smash knockback emits Slide + CameraPulse.
    let wall_pos = GridPos::new(ppos.x, ppos.y - 2);
    sim.world_mut().resource_mut::<TileMap>().set(wall_pos, Tile::Wall);
    let v_wall = sim.spawn_creature("jackal_bandit", GridPos::new(ppos.x, ppos.y - 1), false).unwrap();
    knockback_entity(sim.world_mut(), player, v_wall, 12, true);
    let kb_vfx = sim.world_mut().resource_mut::<ScenePopupQueue>().drain_vfx();
    assert!(kb_vfx.iter().any(|e| matches!(e, VfxEvent::Slide { impact, .. } if impact == "wall")));
}

#[test]
fn custom_scripture_laws_and_reverse_circulation() {
    let mut sim = open_sim(1803);
    let spec = CustomArtSpec {
        name: "Inverted Thunder Sutra".into(),
        kind: CustomArtKind::CultivationMethod,
        dao: "thunder".into(),
        element: Some(Element::Water),
        meridian_focus: vec!["ren_vessel".into(), "heart".into()],
        dao_law: ScriptureLaw::TribulationWard,
        reverse_circulated: true,
        vfx_motif: Some(ArtVfxMotif::JaggedLightning),
        ..Default::default()
    };
    sim.create_custom_art(spec).expect("forge scripture");
    let reg = sim.world().resource::<CustomArtsRegistry>();
    let m = reg.methods.values().next().expect("scripture saved");
    assert_eq!(m.dao_law, ScriptureLaw::TribulationWard);
    assert!(m.reverse_circulated);
    assert_eq!(m.meridian_focus.len(), 2);
    assert!(m.progress_percent >= 125, "reverse circulation should boost cultivation speed");
}

#[test]
fn vow_desperate_dao_blocks_above_half_hp() {
    let mut sim = open_sim(1804);
    let player = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();
    let spec = CustomArtSpec {
        name: "Last Stand Cleave".into(),
        kind: CustomArtKind::MartialStrike,
        dao: "sabre".into(),
        delivery: Some(ArtDelivery::CleaveArc),
        vows: vec![ArtVow::DesperateDao],
        ..Default::default()
    };
    sim.create_custom_art(spec).expect("forge");
    let slot = sim
        .world()
        .get::<Techniques>(player)
        .unwrap()
        .0
        .iter()
        .position(|id| id.starts_with("custom_art_"))
        .unwrap() as u8;
    let foe = sim.spawn_creature("jackal_bandit", GridPos::new(ppos.x + 1, ppos.y), false).unwrap();
    sim.refresh_vision();
    let _ = foe;
    let max_hp = sim.world().get::<Health>(player).unwrap().max;
    sim.world_mut().get_mut::<Health>(player).unwrap().current = max_hp;
    let blocked = sim_core::cultivation::technique_usable(sim.world_mut(), player, slot, GridPos::new(ppos.x + 1, ppos.y));
    assert!(blocked.is_err(), "DesperateDao must refuse cast above 50% HP");
    sim.world_mut().get_mut::<Health>(player).unwrap().current = (max_hp / 3).max(1);
    let allowed = sim_core::cultivation::technique_usable(sim.world_mut(), player, slot, GridPos::new(ppos.x + 1, ppos.y));
    assert!(allowed.is_ok(), "DesperateDao should allow cast at <=50% HP: {allowed:?}");
}

#[test]
fn dao_forge_difficulty_gates_backlash_and_revision_caps() {
    let mut sim = open_sim(1805);
    let player = sim.player().unwrap();
    // Drop Dao mastery to 0 to test minimum comprehension gate.
    sim.world_mut().get_mut::<sim_core::components::DaoMastery>(player).unwrap().daos.clear();
    let low_err = sim.create_custom_art(CustomArtSpec {
        name: "Untrained Cut".into(),
        kind: CustomArtKind::MartialStrike,
        dao: "sword".into(),
        delivery: Some(ArtDelivery::SingleStrike),
        ..Default::default()
    });
    assert!(low_err.is_err(), "score < 25 must block basic martial forging");

    let adv_err = sim.create_custom_art(CustomArtSpec {
        name: "Untrained Arc".into(),
        kind: CustomArtKind::QiBolt,
        dao: "sword".into(),
        delivery: Some(ArtDelivery::ChainArc),
        ..Default::default()
    });
    assert!(adv_err.is_err(), "score < 55 must block advanced delivery forging");

    // Raise comprehension enough to pass min_score, then overload budget > +45 ceiling.
    sim.world_mut().get_mut::<sim_core::components::DaoMastery>(player).unwrap().daos.insert("sword".into(), 60);
    let over_err = sim.create_custom_art(CustomArtSpec {
        name: "Greedy Heaven Array".into(),
        kind: CustomArtKind::QiBolt,
        dao: "sword".into(),
        delivery: Some(ArtDelivery::ChainArc),
        payloads: vec![ArtPayload::HeavyKnockback, ArtPayload::StunImpact, ArtPayload::FlurryDouble],
        power_scale: 160,
        bonus_range: 3,
        ..Default::default()
    });
    assert!(over_err.is_err(), "overflow > +45 must be rejected");

    // Force a deterministic Qi Backlash by giving massive Heart Demon + slight overflow.
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().heart_demon = 80;
    let mut backlash_seen = false;
    for attempt in 0..20u32 {
        let mut s = open_sim(1900 + attempt as u64);
        let p = s.player().unwrap();
        s.world_mut().get_mut::<sim_core::components::DaoMastery>(p).unwrap().daos.insert("sword".into(), 60);
        s.world_mut().get_mut::<Cultivation>(p).unwrap().heart_demon = 80;
        let hp_before = s.world().get::<Health>(p).unwrap().current;
        let hd_before = s.world().get::<Cultivation>(p).unwrap().heart_demon;
        let dao_before = *s.world().get::<sim_core::components::DaoMastery>(p).unwrap().daos.get("sword").unwrap();
        let res = s.create_custom_art(CustomArtSpec {
            name: "Risky Cut".into(),
            kind: CustomArtKind::MartialStrike,
            dao: "sword".into(),
            delivery: Some(ArtDelivery::SingleStrike),
            payloads: vec![ArtPayload::HeavyKnockback, ArtPayload::StunImpact],
            power_scale: 120,
            ..Default::default()
        });
        if let Ok(msg) = res && msg.contains("backlash") {
            let hp_after = s.world().get::<Health>(p).unwrap().current;
            let hd_after = s.world().get::<Cultivation>(p).unwrap().heart_demon;
            let dao_after = *s.world().get::<sim_core::components::DaoMastery>(p).unwrap().daos.get("sword").unwrap();
            assert!(hp_after < hp_before, "backlash must damage HP");
            assert_eq!(hd_after, hd_before + 8, "backlash must add +8 Heart Demon");
            assert_eq!(dao_after, dao_before + 12, "backlash must grant +12 consolation Dao insight");
            backlash_seen = true;
            break;
        }
    }
    assert!(backlash_seen, "expected at least one deterministic backlash across 20 risky seeds");

    // Verify cooldown blocks immediate second forge, and revision gates & caps at 5.
    let mut s2 = open_sim(1806);
    let p2 = s2.player().unwrap();
    s2.world_mut().get_mut::<sim_core::components::DaoMastery>(p2).unwrap().daos.insert("sword".into(), 260);
    s2.world_mut().get_mut::<Qi>(p2).unwrap().max = 200;
    s2.world_mut().get_mut::<Qi>(p2).unwrap().current = 200;
    s2.create_custom_art(CustomArtSpec {
        name: "First Form".into(),
        kind: CustomArtKind::MartialStrike,
        dao: "sword".into(),
        delivery: Some(ArtDelivery::SingleStrike),
        ..Default::default()
    }).expect("first forge ok");
    let cd_err = s2.create_custom_art(CustomArtSpec {
        name: "Second Form".into(),
        kind: CustomArtKind::MartialStrike,
        dao: "sword".into(),
        delivery: Some(ArtDelivery::SingleStrike),
        ..Default::default()
    });
    assert!(cd_err.is_err(), "cooldown must block immediate second forge");

    let art_id = s2.world().resource::<CustomArtsRegistry>().techniques.keys().next().unwrap().clone();
    // Drop dao insight below bypass and verify unpracticed revision is blocked.
    s2.world_mut().get_mut::<sim_core::components::DaoMastery>(p2).unwrap().daos.insert("sword".into(), 40);
    assert!(s2.revise_custom_art(&art_id).is_err(), "revision without practice or high insight must be blocked");

    // Advance practice and verify 5 revisions succeed while the 6th is capped.
    for r in 0..5u32 {
        s2.world_mut().resource_mut::<CustomArtsRegistry>().techniques.get_mut(&art_id).unwrap().practice_uses = (r + 1) * 3;
        s2.world_mut().get_mut::<Qi>(p2).unwrap().current = 200;
        s2.revise_custom_art(&art_id).expect("revision within cap should succeed");
    }
    s2.world_mut().resource_mut::<CustomArtsRegistry>().techniques.get_mut(&art_id).unwrap().practice_uses = 30;
    s2.world_mut().get_mut::<Qi>(p2).unwrap().current = 200;
    assert!(s2.revise_custom_art(&art_id).is_err(), "6th revision must be blocked by MAX_ART_REVISIONS=5");
}

#[test]
fn vow_conflicts_flaws_self_pulse_meridians_naming_and_manage() {
    use sim_core::dao_creation::{
        ArtFlaw, apply_scripture_flaws_and_meridians, default_meridian_for_art,
        generate_xianxia_art_name,
    };

    // 1. Conflicting vows flagged in forecast and blocked at creation.
    let mut sim = open_sim(1810);
    let player = sim.player().unwrap();
    sim.world_mut().get_mut::<sim_core::components::DaoMastery>(player).unwrap().daos.insert("fist".into(), 260);
    let bad_spec = CustomArtSpec {
        name: "Impossible Blade".into(),
        kind: CustomArtKind::MartialStrike,
        dao: "sword".into(),
        delivery: Some(ArtDelivery::SingleStrike),
        vows: vec![ArtVow::WeaponLockedJian, ArtVow::BarehandOnly],
        ..Default::default()
    };
    let fc_bad = evaluate_custom_art_budget(sim.world(), player, &bad_spec);
    assert!(fc_bad.vow_conflict.is_some(), "Jian-Only + Barehand must conflict");
    assert!(sim.create_custom_art(bad_spec).is_err(), "conflicting vows must be rejected");

    let bad_spec2 = CustomArtSpec {
        vows: vec![ArtVow::WeaponLockedJian, ArtVow::WeaponLockedDao],
        ..Default::default()
    };
    let fc_bad2 = evaluate_custom_art_budget(sim.world(), player, &CustomArtSpec {
        dao: "sword".into(),
        delivery: Some(ArtDelivery::SingleStrike),
        ..bad_spec2
    });
    assert!(fc_bad2.vow_conflict.is_some(), "Jian-Only + Dao-Only must conflict");

    // 2. Default meridian mapping follows Dao/element.
    assert_eq!(default_meridian_for_art("sword", None).as_deref(), Some("lung"));
    assert_eq!(default_meridian_for_art("blood", None).as_deref(), Some("heart"));
    assert_eq!(default_meridian_for_art("thunder", None).as_deref(), Some("kidney"));
    assert_eq!(default_meridian_for_art("void", None).as_deref(), Some("du_vessel"));
    assert_eq!(default_meridian_for_art("body", None), None);

    // 3. Poetic Xianxia name & callout generator produces distinct non-empty names <= limits.
    let gen_spec = CustomArtSpec {
        dao: "thunder".into(),
        element: Some(Element::Water),
        delivery: Some(ArtDelivery::ChainArc),
        ..Default::default()
    };
    let (n1, c1) = generate_xianxia_art_name(&gen_spec, 1);
    let (n2, c2) = generate_xianxia_art_name(&gen_spec, 2);
    assert!(!n1.is_empty() && n1.len() <= 40 && !c1.is_empty() && c1.len() <= 24);
    assert_ne!(n1, n2, "distinct roll variants should vary names");
    assert_ne!(c1, c2, "distinct roll variants should vary callouts");

    // 4. SelfPulse filters incompatible payloads in budget and executes QiSiphon, RootBind, Vajra Ward & 3x3 PaintSurface.
    let sp_clean = CustomArtSpec {
        name: "Lotus Aegis".into(),
        kind: CustomArtKind::GuardHeal,
        dao: "fist".into(),
        element: Some(Element::Water),
        delivery: Some(ArtDelivery::SelfPulse),
        payloads: vec![ArtPayload::QiSiphon, ArtPayload::RootBind, ArtPayload::ArmorWeiyaPierce],
        ..Default::default()
    };
    let sp_ignored = CustomArtSpec {
        payloads: vec![ArtPayload::FlurryDouble, ArtPayload::QiSiphon],
        ..sp_clean.clone()
    };
    let sp_only_qi = CustomArtSpec {
        payloads: vec![ArtPayload::QiSiphon],
        ..sp_clean.clone()
    };
    assert_eq!(
        evaluate_custom_art_budget(sim.world(), player, &sp_ignored).budget_used,
        evaluate_custom_art_budget(sim.world(), player, &sp_only_qi).budget_used,
        "incompatible FlurryDouble must be ignored for SelfPulse budget"
    );
    assert_eq!(
        evaluate_custom_art_budget(sim.world(), player, &sp_clean).preview_target,
        (0, 0)
    );
    sim.create_custom_art(sp_clean).expect("forge self pulse");
    let sp_id = sim.world().resource::<CustomArtsRegistry>().techniques.keys().next().unwrap().clone();
    let sp_slot = sim
        .world()
        .get::<Techniques>(player)
        .unwrap()
        .0
        .iter()
        .position(|id| id == &sp_id)
        .unwrap() as u8;
    let ppos = sim.player_pos().unwrap();
    let foe = sim.spawn_creature("jackal_bandit", GridPos::new(ppos.x + 2, ppos.y), false).unwrap();
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().heart_demon = 20;
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = 10;
    sim.world_mut().entity_mut(player).insert(CombatStatus { stunned_turns: 0, rooted_turns: 2 });
    handle_technique(sim.world_mut(), player, sp_slot, ppos);
    assert!(sim.world().get::<CombatStatus>(foe).is_some_and(|cs| cs.rooted_turns >= 2), "RootBind must root nearby foe");
    assert_eq!(sim.world().get::<CombatStatus>(player).unwrap().rooted_turns, 0, "Vajra Ward must clear rooted");
    assert!(sim.world().get::<Cultivation>(player).unwrap().heart_demon <= 10, "Vajra Ward must drop 10 heart demon");
    assert!(sim.world().get::<Qi>(player).unwrap().current >= 8, "QiSiphon must refund +4 Qi");

    // 5. Custom flaws fire (ElementalVulnerability & HeartDemonWhisper) and Rename/Forget work + replay/save roundtrip.
    {
        let mut reg = sim.world_mut().resource_mut::<CustomArtsRegistry>();
        reg.techniques.get_mut(&sp_id).unwrap().flaws = vec![ArtFlaw::HeartDemonWhisper, ArtFlaw::ElementalVulnerability];
    }
    let hd_pre = sim.world().get::<Cultivation>(player).unwrap().heart_demon;
    sim_core::dao_creation::apply_technique_flaws(sim.world_mut(), player, &sp_id, false);
    assert!(sim.world().get::<Cultivation>(player).unwrap().heart_demon > hd_pre, "HeartDemonWhisper must fire");

    sim.rename_custom_art(&sp_id, "Reforged Lotus Seal", Some("UNBROKEN!")).expect("rename ok");
    let renamed = sim.world().resource::<CustomArtsRegistry>().techniques.get(&sp_id).unwrap();
    assert_eq!(renamed.name, "Reforged Lotus Seal");
    assert_eq!(renamed.callout, "UNBROKEN!");

    // Scripture flaws + heart/liver meridian ticks
    sim.world_mut().resource_mut::<CustomArtsRegistry>().next_forge_day = 0;
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = 120;
    sim.create_custom_art(CustomArtSpec {
        name: "Calm Heart Canon".into(),
        kind: CustomArtKind::CultivationMethod,
        dao: "sword".into(),
        meridian_focus: vec!["heart".into(), "liver".into()],
        dao_law: ScriptureLaw::Balanced,
        ..Default::default()
    }).expect("forge scripture");
    let meth_id = sim.world().resource::<CustomArtsRegistry>().methods.keys().next().unwrap().clone();
    sim.world_mut().resource_mut::<CustomArtsRegistry>().methods.get_mut(&meth_id).unwrap().flaws = vec![ArtFlaw::LeakyQiCost];
    let qi_before = sim.world().get::<Qi>(player).unwrap().current;
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().heart_demon = 5;
    apply_scripture_flaws_and_meridians(sim.world_mut(), player);
    assert_eq!(sim.world().get::<Qi>(player).unwrap().current, qi_before - 1, "scripture LeakyQiCost flaw must drain 1 Qi");
    assert_eq!(sim.world().get::<Cultivation>(player).unwrap().heart_demon, 4, "heart meridian focus must calm 1 heart demon");

    // Forget frees custom art slot and removes from player's technique list.
    sim.forget_custom_art(&sp_id).expect("forget ok");
    assert!(!sim.world().resource::<CustomArtsRegistry>().techniques.contains_key(&sp_id));
    assert!(!sim.world().get::<Techniques>(player).unwrap().0.contains(&sp_id));
    sim.forget_custom_art(&meth_id).expect("forget scripture ok");
    assert!(sim.world().get::<Cultivation>(player).unwrap().method.is_none());
}

#[test]
fn tier3_synergies_vows_payloads_capstones_and_fusion() {
    use sim_core::dao_creation::{DaoSynergy, detect_dao_synergy};
    use sim_core::martial_arts::{MartialChoreography, MartialStance};
    use sim_core::systems::{GameTime, TICKS_PER_DAY};

    // 1. All 6 Resonant Dao Synergies detected accurately.
    assert_eq!(
        detect_dao_synergy("sword", None, ArtDelivery::DashThrough, &[ArtPayload::KillRefund], &[]),
        Some(DaoSynergy::ShadowlessFlash)
    );
    assert_eq!(
        detect_dao_synergy("thunder", None, ArtDelivery::ChainArc, &[ArtPayload::PaintSurface], &[]),
        Some(DaoSynergy::ConductiveTempest)
    );
    assert_eq!(
        detect_dao_synergy("blood", None, ArtDelivery::SingleStrike, &[ArtPayload::LifeSiphon], &[]),
        Some(DaoSynergy::SanguineCycle)
    );
    assert_eq!(
        detect_dao_synergy("fist", None, ArtDelivery::SingleStrike, &[ArtPayload::HeavyKnockback], &[]),
        Some(DaoSynergy::MountainBreaker)
    );
    assert_eq!(
        detect_dao_synergy("sword", Some(Element::Fire), ArtDelivery::NovaRing, &[ArtPayload::PaintSurface], &[]),
        Some(DaoSynergy::CrimsonLotusDetonation)
    );
    assert_eq!(
        detect_dao_synergy("fist", None, ArtDelivery::SelfPulse, &[ArtPayload::ArmorWeiyaPierce, ArtPayload::RootBind], &[]),
        Some(DaoSynergy::VajraSanctum)
    );

    let mut sim = open_sim(1820);
    let player = sim.player().unwrap();
    sim.world_mut().get_mut::<sim_core::components::DaoMastery>(player).unwrap().daos.insert("fist".into(), 260);
    sim.world_mut().get_mut::<sim_core::components::DaoMastery>(player).unwrap().daos.insert("blood".into(), 260);

    // 2. Synergy applies -8 budget discount.
    let base_no_syn = CustomArtSpec {
        name: "No Syn".into(),
        kind: CustomArtKind::QiBolt,
        dao: "sword".into(),
        delivery: Some(ArtDelivery::ChainArc),
        payloads: vec![ArtPayload::PaintSurface],
        ..Default::default()
    };
    let with_syn = CustomArtSpec {
        dao: "thunder".into(),
        ..base_no_syn.clone()
    };
    let f_no = evaluate_custom_art_budget(sim.world(), player, &base_no_syn);
    let f_syn = evaluate_custom_art_budget(sim.world(), player, &with_syn);
    assert_eq!(f_syn.synergy_id.as_deref(), Some("conductive_tempest"));
    assert_eq!(f_no.budget_used, f_syn.budget_used + 8, "synergy must grant -8 budget discount");

    // 3. Stance vow conflict & runtime gating + HeavyCooldown + NightMoonVow.
    let bad_stance = CustomArtSpec {
        name: "Paradox Stance".into(),
        kind: CustomArtKind::MartialStrike,
        dao: "sword".into(),
        delivery: Some(ArtDelivery::SingleStrike),
        vows: vec![ArtVow::StanceFierceOnly, ArtVow::StanceStillOnly],
        ..Default::default()
    };
    assert!(evaluate_custom_art_budget(sim.world(), player, &bad_stance).vow_conflict.is_some());
    assert!(sim.create_custom_art(bad_stance).is_err());

    let night_art = CustomArtSpec {
        name: "Midnight Flash".into(),
        kind: CustomArtKind::FootworkLeap,
        dao: "sword".into(),
        delivery: Some(ArtDelivery::DashThrough),
        payloads: vec![ArtPayload::BlinkBack, ArtPayload::TerrainShatter, ArtPayload::VenomBurnDot],
        vows: vec![ArtVow::StanceFierceOnly, ArtVow::HeavyCooldown],
        ..Default::default()
    };
    sim.create_custom_art(night_art).expect("forge night/stance art");
    let art_a = sim.world().resource::<CustomArtsRegistry>().techniques.keys().next().unwrap().clone();
    let slot_a = sim.world().get::<Techniques>(player).unwrap().0.iter().position(|id| id == &art_a).unwrap() as u8;
    let ppos = sim.player_pos().unwrap();
    let target = GridPos::new(ppos.x + 3, ppos.y);
    // Place interior timber fence at (ppos.x + 2, ppos.y) to test TerrainShatter without blocking LOS.
    let wall_p = GridPos::new(ppos.x + 2, ppos.y);
    sim.world_mut().resource_mut::<TileMap>().set(wall_p, Tile::TimberFence);
    // Set wrong stance (Still) -> blocked.
    sim.world_mut().entity_mut(player).insert(MartialChoreography { stance: MartialStance::Still, ..Default::default() });
    assert!(sim_core::cultivation::technique_usable(sim.world_mut(), player, slot_a, target).is_err());
    // Set Fierce -> allowed, snaps back via BlinkBack, shatters interior fence, sets HeavyCooldown!
    sim.world_mut().get_mut::<MartialChoreography>(player).unwrap().stance = MartialStance::Fierce;
    sim.refresh_vision();
    assert!(sim_core::cultivation::technique_usable(sim.world_mut(), player, slot_a, target).is_ok());
    handle_technique(sim.world_mut(), player, slot_a, target);
    assert_eq!(sim.player_pos().unwrap(), ppos, "BlinkBack must snap caster back to origin");
    assert_eq!(sim.world().resource::<TileMap>().get(wall_p), Tile::Floor, "TerrainShatter must shatter interior fence");
    assert!(sim_core::cultivation::technique_usable(sim.world_mut(), player, slot_a, target).is_err(), "HeavyCooldown must block immediate recast");
    sim.world_mut().resource_mut::<GameTime>().ticks += 40;
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = 120;
    assert!(sim_core::cultivation::technique_usable(sim.world_mut(), player, slot_a, target).is_ok(), "HeavyCooldown must clear after 40 ticks");

    // 4. NightMoonVow gated by time of day.
    sim.world_mut().resource_mut::<CustomArtsRegistry>().next_forge_day = 0;
    sim.world_mut().resource_mut::<GameTime>().ticks = TICKS_PER_DAY + 200; // Day
    let moon_spec = CustomArtSpec {
        name: "Lunar Storm".into(),
        kind: CustomArtKind::QiBolt,
        dao: "thunder".into(),
        delivery: Some(ArtDelivery::ChainArc),
        payloads: vec![ArtPayload::PaintSurface, ArtPayload::QiShieldGuard],
        vows: vec![ArtVow::NightMoonVow],
        ..Default::default()
    };
    sim.create_custom_art(moon_spec).expect("forge moon art");
    let art_b = sim.world().resource::<CustomArtsRegistry>().techniques.keys().find(|k| *k != &art_a).unwrap().clone();
    let slot_b = sim.world().get::<Techniques>(player).unwrap().0.iter().position(|id| id == &art_b).unwrap() as u8;
    let tgt_b = GridPos::new(ppos.x + 2, ppos.y);
    assert!(sim_core::cultivation::technique_usable(sim.world_mut(), player, slot_b, tgt_b).is_err(), "NightMoonVow blocked during Day");
    sim.world_mut().resource_mut::<GameTime>().ticks = TICKS_PER_DAY + 750; // Night
    assert!(sim_core::cultivation::technique_usable(sim.world_mut(), player, slot_b, tgt_b).is_ok(), "NightMoonVow allowed at Night");

    // 5. Revise to Rev 1 -> Swap Payload -> Revise to Rev 5/5 -> Dao Essence Capstone awakens!
    sim.world_mut().resource_mut::<CustomArtsRegistry>().techniques.get_mut(&art_a).unwrap().practice_uses = 30;
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = 120;
    sim.revise_custom_art(&art_a).expect("rev 1");
    sim.swap_custom_art_payload(&art_a, ArtPayload::VenomBurnDot, ArtPayload::KillRefund)
        .expect("swap payload at rev 1+");
    assert!(sim.world().resource::<CustomArtsRegistry>().techniques.get(&art_a).unwrap().payloads.contains(&ArtPayload::KillRefund));
    for _ in 1..5 {
        sim.world_mut().resource_mut::<CustomArtsRegistry>().techniques.get_mut(&art_a).unwrap().practice_uses = 30;
        sim.world_mut().get_mut::<Qi>(player).unwrap().current = 120;
        sim.revise_custom_art(&art_a).expect("rev to 5");
    }
    let cap_t = sim.world().resource::<CustomArtsRegistry>().techniques.get(&art_a).unwrap();
    assert_eq!(cap_t.evolution_milestone, "Void-Treading Step");

    // 6. Art Fusion (Heji) merges art_a + art_b into 1 upgraded art with secondary Dao & up to 4 payloads.
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = 120;
    let fuse_msg = sim.fuse_custom_arts(&art_a, &art_b, Some("Eclipse Storm Step")).expect("fuse arts");
    assert!(fuse_msg.contains("Eclipse Storm Step"), "{fuse_msg}");
    let reg = sim.world().resource::<CustomArtsRegistry>();
    assert_eq!(reg.techniques.len(), 1, "fusion must consume 2 arts and leave 1");
    let fused = reg.techniques.values().next().unwrap();
    assert_eq!(fused.name, "Eclipse Storm Step");
    assert_eq!(fused.secondary_dao.as_deref(), Some("thunder"));
    assert!(fused.payloads.len() == 4, "expected 4 merged payloads, got {:?}", fused.payloads);
    assert_eq!(fused.fused_from.len(), 2);
}

#[test]
fn tier4_sect_stele_disciple_ai_companion_teaching_and_fame_chronicles() {
    use sim_core::components::{Companion, DisplayName, Faction, HostileAi, StableId};
    use sim_core::sect::{ColonistAi, SectJob, SectRank, SectState, decide_colonist_action};

    let mut sim = open_sim(1830);
    let player = sim.player().unwrap();
    let ppos = sim.player_pos().unwrap();
    let leader_sid = sim.world().get::<StableId>(player).unwrap().0;

    // Forge a high-grade custom attack with Jianghu fame potential.
    sim.create_custom_art(CustomArtSpec {
        name: "Heavenly Sword Ray".into(),
        kind: CustomArtKind::QiBolt,
        dao: "sword".into(),
        element: Some(Element::Metal),
        delivery: Some(ArtDelivery::PiercingLine),
        payloads: vec![ArtPayload::ArmorWeiyaPierce],
        ..Default::default()
    })
    .expect("forge art");
    let art_id = sim.world().resource::<CustomArtsRegistry>().techniques.keys().next().unwrap().clone();
    let art_slot = sim.world().get::<Techniques>(player).unwrap().0.iter().position(|id| id == &art_id).unwrap() as u8;

    // 1. Found sect & engrave onto Sect Inheritance Stele -> teaches living disciple.
    sim.world_mut().resource_mut::<SectState>().founded = true;
    sim.world_mut().resource_mut::<SectState>().name = "Azure Stele Sect".into();
    let disc = sim.spawn_creature("sect_disciple", GridPos::new(ppos.x + 1, ppos.y + 1), false).unwrap();
    sim.world_mut().entity_mut(disc).insert((
        Faction("player_sect".into()),
        ColonistAi { job: SectJob::Guard, rank: SectRank::OuterDisciple, loyalty: 70 },
        Qi { current: 50, max: 50 },
    ));
    let eng_msg = sim.engrave_sect_stele(&art_id).expect("engrave stele");
    assert!(eng_msg.contains("1 disciple"), "{eng_msg}");
    assert!(sim.world().get::<Techniques>(disc).unwrap().0.contains(&art_id));

    // Disciple AI prioritizes engraved technique when enemy is in range.
    let foe = sim.spawn_creature("jackal_bandit", GridPos::new(ppos.x + 4, ppos.y + 1), false).unwrap();
    sim.world_mut().entity_mut(foe).insert(HostileAi);
    sim.refresh_vision();
    sim.world_mut().resource_mut::<sim_core::systems::CurrentActor>().0 = Some(disc);
    sim.world_mut().get_mut::<sim_core::components::Intent>(disc).unwrap().0 = None;
    decide_colonist_action(sim.world_mut());
    assert!(
        matches!(
            sim.world().get::<sim_core::components::Intent>(disc).and_then(|i| i.0),
            Some(sim_core::Action::UseTechnique(..))
        ),
        "disciple AI should cast engraved custom art!"
    );

    // 2. Direct Companion teaching boosts bond XP.
    let comp = sim.spawn_creature("sect_disciple", GridPos::new(ppos.x - 1, ppos.y), false).unwrap();
    let comp_sid = sim.world().get::<StableId>(comp).unwrap().0;
    sim.world_mut().entity_mut(comp).insert((
        DisplayName("Lin Xue".into()),
        Companion { leader: leader_sid },
        sim_core::companions::CompanionOrder::default(),
    ));
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = 120;
    let tch_msg = sim.teach_custom_art_to_ally(&art_id, comp_sid).expect("teach companion");
    assert!(tch_msg.contains("Lin Xue"), "{tch_msg}");
    assert!(sim.world().get::<Techniques>(comp).unwrap().0.contains(&art_id));
    assert!(sim.world().get::<sim_core::companions::CompanionOrder>(comp).unwrap().bond_xp >= 12);

    // 3. Notable kill increments fame_kills, records Dao Art chronicle, and boosts sect prestige.
    let nem_foe = sim.spawn_creature("jackal_bandit", GridPos::new(ppos.x + 2, ppos.y), false).unwrap();
    sim.world_mut().get_mut::<Health>(nem_foe).unwrap().current = 1;
    sim.world_mut().entity_mut(nem_foe).insert(sim_core::nemesis::NemesisMark(999));
    let prestige_before = sim.world().resource::<SectState>().prestige;
    sim.refresh_vision();
    handle_technique(sim.world_mut(), player, art_slot, GridPos::new(ppos.x + 2, ppos.y));
    assert_eq!(sim.world().resource::<CustomArtsRegistry>().techniques.get(&art_id).unwrap().fame_kills, 1);
    assert!(sim.world().resource::<SectState>().prestige >= prestige_before + 5);
    assert!(
        sim.world_state().chronicles.iter().any(|c| c.category == "Dao Art" && c.text.contains("Heavenly Sword Ray")),
        "expected Dao Art fame chronicle entry"
    );
}
