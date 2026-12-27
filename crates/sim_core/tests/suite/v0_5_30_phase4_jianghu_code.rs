//! Phase 4 (v0.5.30): En-Chou (Life & Blood Debts), Face (Mianzi) & Weijunzi Hypocrite Path tests.

use sim_core::components::*;
use sim_core::content::{ContentRegistry, load_mods_dir};
use sim_core::dungeon::RealmGuardian;
use sim_core::grid::GridPos;
use sim_core::jianghu_code::{JianghuCodeState, on_entity_death, record_blood_feud};
use sim_core::save::SaveGame;
use sim_core::scene_popups::{ScenePopupQueue, VfxEvent};
use sim_core::sim::{Simulation, WorldConfig};
use sim_core::social::Reputation;
use sim_core::world_sim::step_background_days;
use std::path::PathBuf;

fn load_core() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    load_mods_dir(&dir).expect("load mods")
}

fn spawn_phase4_sim(seed: u64) -> Simulation {
    let mut sim = Simulation::new(
        load_core(),
        WorldConfig {
            seed,
            biome: Some("river_village".to_string()),
            ..Default::default()
        },
    )
    .expect("new sim");
    let _ = sim
        .dev_sandbox_action("demo_v053_phase4_jianghu_code", "")
        .expect("setup phase4");
    sim
}

fn find_sid_by_name(sim: &Simulation, name: &str) -> u64 {
    sim.world()
        .iter_entities()
        .find_map(|er| {
            (er.get::<DisplayName>().is_some_and(|d| d.0 == name) && !er.contains::<Dead>())
                .then(|| er.get::<StableId>().map(|s| s.0))
                .flatten()
        })
        .expect("entity by name")
}

#[test]
fn face_high_glance_pacifies_hostile_and_refuses_boss() {
    let mut sim = spawn_phase4_sim(4101);
    let ruff_sid = find_sid_by_name(&sim, "Cocky Ruffian");
    let ppos = sim.player_pos().expect("ppos");

    // Low face refuses glance.
    sim.world_mut().resource_mut::<JianghuCodeState>().face = 40;
    assert!(sim.settle_with_glance(ruff_sid, true).is_err());

    // High face pacifies lesser hostile within 5 tiles and boosts face +4.
    sim.world_mut().resource_mut::<JianghuCodeState>().face = 78;
    let msg = sim.settle_with_glance(ruff_sid, true).expect("glance ok");
    assert!(msg.contains("Cocky Ruffian"));
    assert_eq!(sim.jianghu_code().face, 82);
    assert_eq!(sim.jianghu_code().glances_settled, 1);

    let ruff_e = sim.entity_by_id(StableId(ruff_sid)).expect("ruff entity");
    assert!(sim.world().get::<HostileAi>(ruff_e).is_none());
    assert!(sim.world().get::<NeutralAi>(ruff_e).is_some());

    let saw_vfx = sim
        .world()
        .resource::<ScenePopupQueue>()
        .vfx
        .iter()
        .any(|v| matches!(v, VfxEvent::CellBurst { motif, .. } if motif == "face_glance"));
    assert!(saw_vfx, "expected face_glance VFX event");

    // Boss (RealmGuardian) refuses to yield to a glance.
    let boss = sim
        .spawn_creature("bandit_chief", GridPos::new(ppos.x - 2, ppos.y), false)
        .expect("spawn boss");
    let boss_sid = sim.world().get::<StableId>(boss).expect("sid").0;
    sim.world_mut()
        .entity_mut(boss)
        .remove::<NeutralAi>()
        .insert((HostileAi, RealmGuardian));
    assert!(sim.settle_with_glance(boss_sid, true).is_err());
}

#[test]
fn spare_weak_foe_binds_life_debt_and_call_in_rescues_player() {
    let mut sim = spawn_phase4_sim(4102);
    let player = sim.player().expect("player");
    let ruff_sid = find_sid_by_name(&sim, "Cocky Ruffian");
    let cut_sid = find_sid_by_name(&sim, "Wounded Cutthroat");

    // Full-HP hostile refuses spare.
    assert!(sim.spare_and_bind_debt(ruff_sid, true).is_err());

    let debts_before = sim.jianghu_code().unpaid_debt_count();
    let face_before = sim.jianghu_code().face;
    let renown_before = sim.jianghu_code().public_renown;

    // Weakened adjacent hostile succeeds and binds a Life Debt (En).
    let msg = sim.spare_and_bind_debt(cut_sid, true).expect("spare ok");
    assert!(msg.contains("Wounded Cutthroat"));
    assert_eq!(sim.jianghu_code().unpaid_debt_count(), debts_before + 1);
    assert_eq!(sim.jianghu_code().face, face_before + 8);
    assert_eq!(sim.jianghu_code().public_renown, renown_before + 6);

    let cut_e = sim.entity_by_id(StableId(cut_sid)).expect("cut ent");
    assert!(sim.world().get::<HostileAi>(cut_e).is_none());
    assert!(sim.world().get::<NeutralAi>(cut_e).is_some());

    let has_tally = sim
        .world()
        .get::<Inventory>(player)
        .expect("inv")
        .items
        .iter()
        .any(|&it| {
            sim.world()
                .get::<ItemKind>(it)
                .is_some_and(|k| k.0 == "en_debt_jade_tally")
        });
    assert!(has_tally, "sparing should award en_debt_jade_tally");

    // Call in the seeded Life Debt (id = 3, Sword-Sister Bai Mei).
    let hp_before = sim.world().get::<Health>(player).expect("hp").current;
    let qi_before = sim.world().get::<Qi>(player).expect("qi").current;
    let call_msg = sim.call_in_life_debt(3, true).expect("call in en");
    assert!(call_msg.contains("Sword-Sister Bai Mei"));
    assert!(sim.world().get::<Health>(player).expect("hp").current > hp_before);
    assert!(sim.world().get::<Qi>(player).expect("qi").current > qi_before);
    assert_eq!(sim.jianghu_code().debts_repaid, 1);

    let ally_exists = sim.world().iter_entities().any(|er| {
        er.get::<DisplayName>()
            .is_some_and(|d| d.0 == "Sword-Sister Bai Mei")
            && er.contains::<Companion>()
            && !er.contains::<Dead>()
    });
    assert!(ally_exists, "allied rescuer should arrive beside player");
}

#[test]
fn weijunzi_hypocrite_mask_silence_and_scandal_exposure() {
    let mut sim = spawn_phase4_sim(4103);
    let player = sim.player().expect("player");
    let ppos = sim.player_pos().expect("ppos");
    assert!(sim.jianghu_code().is_weijunzi_hypocrite());

    // Murdering a peaceful villager with a nearby witness raises secret karma, adds evidence & blood feud.
    let victim = sim
        .spawn_creature("villager", GridPos::new(ppos.x - 1, ppos.y), false)
        .expect("spawn victim");
    sim.world_mut()
        .entity_mut(victim)
        .insert((DisplayName("Scholar Wu".to_string()), ProperName));
    let witness = sim
        .spawn_creature("villager", GridPos::new(ppos.x - 2, ppos.y), false)
        .expect("spawn witness");
    sim.world_mut()
        .entity_mut(witness)
        .insert((DisplayName("Watchman Liu".to_string()), ProperName));

    let karma_before = sim.jianghu_code().secret_karma;
    let ev_before = sim.jianghu_code().active_evidence_count();
    let feuds_before = sim.jianghu_code().active_feud_count();
    on_entity_death(sim.world_mut(), victim, Some(player));
    assert!(sim.jianghu_code().secret_karma >= karma_before + 18);
    assert!(sim.jianghu_code().active_evidence_count() > ev_before);
    assert!(sim.jianghu_code().active_feud_count() > feuds_before);

    // Silence witness evidence #1 (face is 78, so costs 25c hush silver).
    let copper_before = sim.world().get::<Wallet>(player).expect("wallet").total_copper_value();
    sim.silence_witness_evidence(1, true).expect("silence ok");
    let copper_after = sim.world().get::<Wallet>(player).expect("wallet").total_copper_value();
    assert_eq!(copper_before - copper_after, 25);
    assert!(sim.jianghu_code().evidence.iter().any(|e| e.id == 1 && e.destroyed));

    // Expose the hypocrite scandal!
    let face_before = sim.jianghu_code().face;
    let renown_before = sim.jianghu_code().public_renown;
    let az_before = sim
        .world()
        .resource::<Reputation>()
        .get("azure_cloud_sect");
    sim.expose_hypocrite_scandal(true).expect("expose ok");
    assert!(sim.jianghu_code().unmasked_hypocrite);
    assert!(!sim.jianghu_code().is_weijunzi_hypocrite());
    assert_eq!(sim.jianghu_code().face, (face_before - 35).max(0));
    assert_eq!(sim.jianghu_code().public_renown, (renown_before - 40).max(0));
    assert!(sim.world().resource::<Reputation>().get("azure_cloud_sect") <= az_before - 15);

    let pq = sim.world().resource::<ScenePopupQueue>();
    assert!(
        pq.scenes.iter().any(|s| s.kind == "weijunzi_scandal"),
        "expected weijunzi_scandal popup"
    );
    assert!(
        pq.vfx
            .iter()
            .any(|v| matches!(v, VfxEvent::CellBurst { motif, .. } if motif == "mask_shatter")),
        "expected mask_shatter VFX"
    );
}

#[test]
fn blood_feud_ages_during_background_days_and_spawns_avenging_prodigy() {
    let mut sim = spawn_phase4_sim(4104);
    let player = sim.player().expect("player");

    let fid = record_blood_feud(
        sim.world_mut(),
        "Elder Zhao".to_string(),
        "azure_cloud_sect".to_string(),
        999,
        1,
    );
    assert!(sim.spawn_blood_feud_avenger(fid, true).is_err(), "unmatured feud should not emerge yet");

    step_background_days(sim.world_mut(), 90);
    let matured = sim
        .jianghu_code()
        .blood_feuds
        .iter()
        .find(|f| f.id == fid)
        .expect("feud exists");
    assert!(matured.days_elapsed >= matured.maturity_days);
    assert!(matured.realm_tier >= 2);
    let avenger_name = matured.avenger_name.clone();

    // Spawn the avenging prodigy and confirm VFX & hostile combatant.
    let spawn_msg = sim.spawn_blood_feud_avenger(fid, true).expect("spawn avenger");
    assert!(spawn_msg.contains(&avenger_name));
    let asid = sim
        .jianghu_code()
        .blood_feuds
        .iter()
        .find(|f| f.id == fid)
        .and_then(|f| f.avenger_sid)
        .expect("avenger sid");
    let ae = sim.entity_by_id(StableId(asid)).expect("avenger entity");
    assert!(sim.world().get::<HostileAi>(ae).is_some());

    // Slaying the avenger resolves the feud cleanly.
    on_entity_death(sim.world_mut(), ae, Some(player));
    let resolved = sim
        .jianghu_code()
        .blood_feuds
        .iter()
        .find(|f| f.id == fid)
        .expect("feud after slay");
    assert!(resolved.resolved);
    assert_eq!(sim.jianghu_code().feuds_resolved, 1);
}

#[test]
fn phase4_jianghu_code_save_load_and_replay_parity() {
    let mut sim = spawn_phase4_sim(4105);
    let ruff_sid = find_sid_by_name(&sim, "Cocky Ruffian");
    sim.settle_with_glance(ruff_sid, true).expect("glance");
    sim.silence_witness_evidence(1, true).expect("silence");
    sim.expose_hypocrite_scandal(true).expect("expose");

    let snap = sim.save();
    let json = serde_json::to_string(&snap).expect("serialize save");
    let parsed: SaveGame = serde_json::from_str(&json).expect("deserialize save");
    let loaded = Simulation::load(load_core(), &parsed).expect("load save");
    assert_eq!(loaded.jianghu_code(), sim.jianghu_code());

    // Verify clean ReplayLog round-trip on a fresh seeded world.
    let rsim = Simulation::new(
        load_core(),
        WorldConfig {
            seed: 4106,
            biome: Some("river_village".to_string()),
            ..Default::default()
        },
    )
    .expect("fresh sim");
    let log = rsim.replay_log().expect("replay log").clone();
    let replayed = Simulation::replay(load_core(), &log).expect("replay ok");
    assert_eq!(replayed.jianghu_code(), rsim.jianghu_code());
}
