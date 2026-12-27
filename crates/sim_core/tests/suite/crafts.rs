//! M5 cultivation crafts & treasures: alchemy, forging, +1..+9 refinement, enchantments,
//! sockets, blood-binding & artifact spirits, spatial storage, talismans, formations, farming,
//! beast taming, puppetry, and save/load completeness.

use sim_core::components::{
    Companion, Cultivation, Health, ItemInstance, PillToxicity, PlacedFormation, SpiritCrop, StableId,
};
use sim_core::crafts::{MATURE_CROP_GROWTH, sorted_enchantments, sorted_recipes};
use sim_core::items::{effective_capacity, effective_damage};
use sim_core::{Action, AdvanceOutcome, ContentRegistry, Entity, GridPos, SaveGame, Simulation, TileMap};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn room() -> TileMap {
    TileMap::from_ascii(&[
        "############",
        "#..........#",
        "#..........#",
        "#..........#",
        "#..........#",
        "############",
    ])
}

fn give_item(sim: &mut Simulation, pos: GridPos, id: &str) -> Entity {
    let item = sim.spawn_item(id, pos).unwrap();
    sim.submit(Action::PickUp(item));
    sim.advance();
    item
}

#[test]
fn alchemy_quality_boosts_and_pill_toxicity_work() {
    let mut sim = Simulation::with_map(content(), 1, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    sim.advance();

    // Give pouch + furnace + earth-fire essence + herbs for Minor Healing Pill.
    give_item(&mut sim, GridPos::new(2, 2), "storage_pouch");
    assert!(effective_capacity(sim.world(), player) >= 64.9, "spatial pouch increases capacity");
    give_item(&mut sim, GridPos::new(2, 2), "bronze_pill_furnace");
    give_item(&mut sim, GridPos::new(2, 2), "earth_fire_essence");
    give_item(&mut sim, GridPos::new(2, 2), "lingzhi");
    give_item(&mut sim, GridPos::new(2, 2), "blood_ginseng");

    let recipe_idx = sorted_recipes(sim.content()).iter().position(|r| r.id == "brew_healing_pill").unwrap() as u16;
    sim.submit(Action::Craft(recipe_idx));
    sim.advance();
    let inv = sim.inventory(player).unwrap();
    let brewed = inv.carried.iter().find(|i| i.name == "minor healing pill").expect("crafted healing pill");
    // Furnace (+15) + earth-fire essence (+20) -> bonus 35 upgrades quality!
    assert_ne!(brewed.quality.as_deref(), Some("Crude"));

    // Eating pills accumulates PillToxicity; >= 50 halves healing potency!
    sim.world_mut().entity_mut(player).insert(PillToxicity(55));
    sim.world_mut().get_mut::<Health>(player).unwrap().current = 5;
    sim.submit(Action::Use(brewed.entity));
    sim.advance();
    assert_eq!(sim.world().get::<Health>(player).unwrap().current, 10, "5 + half of 10 HP");
    assert!(sim.world().get::<PillToxicity>(player).unwrap().0 > 55);
}

#[test]
fn forging_refining_enchanting_socketing_binding_and_artifact_spirits_work() {
    let mut sim = Simulation::with_map(content(), 2, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    sim.advance();
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().realm = "foundation_establishment".into();
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);

    give_item(&mut sim, GridPos::new(2, 2), "storage_pouch");
    give_item(&mut sim, GridPos::new(2, 2), "spirit_iron_ore");
    give_item(&mut sim, GridPos::new(2, 2), "spirit_iron_ore");
    give_item(&mut sim, GridPos::new(2, 2), "beast_core");
    let forge_idx = sorted_recipes(sim.content()).iter().position(|r| r.id == "forge_spirit_jian").unwrap() as u16;
    sim.submit(Action::Craft(forge_idx));
    sim.advance();

    let jian = sim.inventory(player).unwrap().carried.into_iter().find(|i| i.name == "spirit-iron jian").unwrap().entity;
    let base_dmg = effective_damage(sim.world(), jian, Some(player)).unwrap();

    // Refine +1, Inscribe Keen Edge, Socket Beast Core, Blood Bind (awakens Spirit!), Commune!
    give_item(&mut sim, GridPos::new(2, 2), "spirit_stone");
    sim.submit(Action::RefineItem(jian));
    sim.advance();

    give_item(&mut sim, GridPos::new(2, 2), "spirit_iron_ore");
    let enc_idx = sorted_enchantments(sim.content()).iter().position(|e| e.id == "keen_edge").unwrap() as u16;
    sim.submit(Action::InscribeItem(jian, enc_idx));
    sim.advance();

    let gem = give_item(&mut sim, GridPos::new(2, 2), "beast_core");
    sim.submit(Action::SocketItem(jian, gem));
    sim.advance();

    sim.submit(Action::BloodBind(jian));
    sim.advance();
    sim.submit(Action::CommuneSpirit(jian));
    sim.advance();

    let inst = sim.world().get::<ItemInstance>(jian).unwrap();
    assert_eq!(inst.refinement, 1);
    assert_eq!(inst.enchantments, vec!["keen_edge"]);
    assert_eq!(inst.sockets, vec!["beast_core"]);
    assert!(inst.bound_to.is_some());
    assert!(inst.spirit_id.is_some(), "Spirit-grade relic awakens an artifact spirit");
    let dname = sim.item_view(jian).unwrap().display_name;
    assert!(dname.contains("Keen") && dname.contains("+1") && dname.contains("[Spirit]"), "{dname}");
    let upgraded_dmg = effective_damage(sim.world(), jian, Some(player)).unwrap();
    assert!(upgraded_dmg.max > base_dmg.max, "upgrades boosted weapon damage: {base_dmg:?} -> {upgraded_dmg:?}");
}

#[test]
fn formations_farming_taming_puppets_and_talismans_persist_cleanly() {
    let mut sim = Simulation::with_map(content(), 3, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    sim.advance();

    // Deploy 2 Teleport Beacons & teleport from (2,2) to (8,3).
    let b1 = give_item(&mut sim, GridPos::new(2, 2), "teleport_array_flag");
    sim.submit(Action::Use(b1));
    sim.advance();
    *sim.world_mut().get_mut::<GridPos>(player).unwrap() = GridPos::new(8, 3);
    sim.refresh_vision();
    let b2 = give_item(&mut sim, GridPos::new(8, 3), "teleport_array_flag");
    sim.submit(Action::Use(b2));
    sim.advance();
    sim.submit(Action::UseTeleportArray);
    sim.advance();
    let pos_after = *sim.world().get::<GridPos>(player).unwrap();
    assert!(pos_after.chebyshev(GridPos::new(2, 2)) <= 1, "teleported to first beacon: {pos_after:?}");

    // Defensive Ward grants +2 armor while inside radius 2.
    let ward = give_item(&mut sim, pos_after, "ward_array_flag");
    sim.submit(Action::Use(ward));
    sim.advance();
    assert_eq!(sim.inventory(player).unwrap().armor, 2);

    // Plant Spirit Herb Seed -> Seclude 1 year matures crop -> Harvest yields 2 crimson blood ginseng!
    let seed = give_item(&mut sim, pos_after, "spirit_herb_seed");
    sim.submit(Action::Use(seed));
    sim.advance();
    sim.submit(Action::Seclude(1));
    sim.advance();
    let (crop_e, _, ready) = sim.crop_at(pos_after).expect("crop on tile");
    assert!(ready);
    sim.submit(Action::HarvestCrop(crop_e));
    sim.advance();
    let ginseng_cnt = sim.inventory(player).unwrap().carried.iter().filter(|i| i.name == "crimson blood ginseng").count();
    assert_eq!(ginseng_cnt, 2);

    // Deploy Bronze Guard Puppet -> becomes loyal Companion.
    let puppet_item = give_item(&mut sim, pos_after, "bronze_puppet_core");
    sim.submit(Action::Use(puppet_item));
    sim.advance();
    let pid = *sim.world().get::<StableId>(player).unwrap();
    let has_puppet = sim
        .entity_views()
        .iter()
        .any(|v| v.kind.as_deref() == Some("bronze_puppet") && sim.world().get::<Companion>(v.entity).is_some_and(|c| c.leader == pid.0));
    assert!(has_puppet, "bronze puppet deployed as companion");

    // Throw Beast Contract Talisman at weakened beast (< 45% HP) -> tamed companion!
    let p_before = *sim.world().get::<GridPos>(player).unwrap();
    let contract = give_item(&mut sim, p_before, "beast_contract_talisman");
    let p_now = *sim.world().get::<GridPos>(player).unwrap();
    let occupied: Vec<GridPos> = sim.entity_views().into_iter().filter(|v| v.kind.is_some()).map(|v| v.pos).collect();
    let moth_pos = sim_core::Direction::ALL
        .iter()
        .map(|d| p_now.step(*d))
        .find(|p| sim.tile_map().is_walkable(*p) && !occupied.contains(p))
        .expect("free adjacent tile");
    let moth = sim.spawn_creature("lantern_moth", moth_pos, false).unwrap();
    sim.world_mut().get_mut::<Health>(moth).unwrap().current = 1;
    sim.refresh_vision();
    sim.submit(Action::Throw(contract, moth_pos));
    assert_eq!(sim.advance(), AdvanceOutcome::AwaitingInput);
    assert!(sim.world().get::<Companion>(moth).is_some_and(|c| c.leader == pid.0));

    // Everything survives JSON save/load cleanly!
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert!(loaded.world_mut().query::<&PlacedFormation>().iter(loaded.world()).count() >= 3);
    assert!(loaded.world_mut().query::<&SpiritCrop>().iter(loaded.world()).count() == 0);
    let _ = MATURE_CROP_GROWTH;
}

#[test]
fn treasure_forge_pouch_socketing_chest_inscribe_harmony_and_spirit_tiers() {
    use sim_core::components::{CurrencyKind, Inventory, Wallet};
    let mut sim = Simulation::with_map(content(), 9, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    sim.advance();
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().realm = "foundation_establishment".into();
    sim.world_mut().get_mut::<Health>(player).unwrap().max = 60;
    sim.world_mut().get_mut::<Health>(player).unwrap().current = 60;
    sim_core::cultivation::recompute_stats(sim.world_mut(), player);

    // Craft a spirit-grade sword and equip it.
    give_item(&mut sim, GridPos::new(2, 2), "spirit_iron_ore");
    give_item(&mut sim, GridPos::new(2, 2), "spirit_iron_ore");
    give_item(&mut sim, GridPos::new(2, 2), "beast_core");
    let forge_idx = sorted_recipes(sim.content()).iter().position(|r| r.id == "forge_spirit_jian").unwrap() as u16;
    sim.submit(Action::Craft(forge_idx));
    sim.advance();
    let jian = sim.inventory(player).unwrap().carried.into_iter().find(|i| i.name == "spirit-iron jian").unwrap().entity;
    sim.submit(Action::Equip(jian));
    sim.advance();

    // Locked ore in bag must NOT be consumed by refine_item; pouch spirit stone IS used instead.
    let locked_ore = give_item(&mut sim, GridPos::new(2, 2), "spirit_iron_ore");
    if let Some(mut inst) = sim.world_mut().get_mut::<ItemInstance>(locked_ore) {
        inst.locked = true;
    } else {
        let inst = ItemInstance {
            grade: "mortal".to_string(),
            sub_grade: 0,
            quality: "common".to_string(),
            durability: None,
            refinement: 0,
            enchantments: Vec::new(),
            sockets: Vec::new(),
            bound_to: None,
            spirit_id: None,
            last_spirit_commune_tick: None,
            organ: None,
            inscribed_art: None,
            ring_soul: None,
            history: None,
            material_id: None,
            furniture_def: None,
            locked: true,
            container_sid: None,
            unappraised: false,
            stolen_from: None,
            counterfeit: false,
            counterfeit_exposed: false,
            cracked: false,
            nether_glazed: false,
            mirage_expires_day: None,
            curio: None,
        };
        sim.world_mut().entity_mut(locked_ore).insert(inst);
    }
    if sim.world().get::<Wallet>(player).is_none() {
        sim.world_mut().entity_mut(player).insert(Wallet::default());
    }
    sim.world_mut().get_mut::<Wallet>(player).unwrap().add(CurrencyKind::SpiritStone, 3);
    sim.submit(Action::RefineItem(jian));
    sim.advance();
    assert_eq!(sim.world().get::<ItemInstance>(jian).unwrap().refinement, 1);
    assert!(sim.world().get_entity(locked_ore).is_ok(), "locked ore was protected");
    assert_eq!(sim.world().get::<Wallet>(player).unwrap().count(CurrencyKind::SpiritStone), 2);

    // Pouch-backed socketing & unsocketing returns gem to Wallet pouch.
    sim.socket_item_by_kind(jian, "spirit_stone").unwrap();
    assert_eq!(sim.world().get::<ItemInstance>(jian).unwrap().sockets, vec!["spirit_stone"]);
    assert_eq!(sim.world().get::<Wallet>(player).unwrap().count(CurrencyKind::SpiritStone), 1);
    // Unsocket without forge station costs 1 SS from pouch and returns the socketed SS (+0 net).
    sim.unsocket_gem(jian, 0).unwrap();
    assert!(sim.world().get::<ItemInstance>(jian).unwrap().sockets.is_empty());
    assert_eq!(sim.world().get::<Wallet>(player).unwrap().count(CurrencyKind::SpiritStone), 1);

    // Nearby unlocked chest supplies catalyst for inscribe_item (Earth -> Metal!).
    let chest = sim_core::furniture::spawn_furniture(sim.world_mut(), "wooden_chest", Some("wood"), GridPos::new(3, 2), None, false, None).unwrap();
    sim.world_mut().entity_mut(chest).insert(Inventory::default());
    let ore_e = sim.spawn_item("spirit_iron_ore", GridPos::new(3, 2)).unwrap();
    sim.world_mut().entity_mut(ore_e).remove::<GridPos>();
    sim.world_mut().get_mut::<Inventory>(chest).unwrap().items.push(ore_e);
    let keen_idx = sorted_enchantments(sim.content()).iter().position(|e| e.id == "keen_edge").unwrap() as u16;
    sim.submit(Action::InscribeItem(jian, keen_idx)); // Metal
    sim.advance();
    assert_eq!(sim.world().get::<ItemInstance>(jian).unwrap().enchantments, vec!["keen_edge"]);
    assert!(sim.world().get::<Inventory>(chest).unwrap().items.is_empty(), "catalyst pulled from chest");

    // Inscribe Earth rune (`star_iron_gravity`) to trigger Five-Phase Harmony (Earth -> Metal, +6% Res).
    let res_before_harmony = sim_core::gear::item_resonance_pct(sim.world(), jian, Some(player));
    give_item(&mut sim, GridPos::new(2, 2), "spirit_iron_ore");
    let grav_idx = sorted_enchantments(sim.content()).iter().position(|e| e.id == "star_iron_gravity").unwrap() as u16;
    sim.submit(Action::InscribeItem(jian, grav_idx)); // Earth
    sim.advance();
    let inst = sim.world().get::<ItemInstance>(jian).unwrap();
    let harmony = sim_core::gear::item_elemental_harmony(sim.content(), inst).expect("Earth -> Metal harmony");
    assert!(harmony.contains("Earth") && harmony.contains("Metal"), "{harmony}");
    let res_after_harmony = sim_core::gear::item_resonance_pct(sim.world(), jian, Some(player));
    assert!(res_after_harmony > res_before_harmony + 10, "expected +10% rune +6% harmony: {res_before_harmony} -> {res_after_harmony}");

    // Erase second inscription (costs 1 SS without forge station) cleanly.
    sim.erase_inscription(jian, 1).unwrap();
    assert_eq!(sim.world().get::<ItemInstance>(jian).unwrap().enchantments, vec!["keen_edge"]);

    // Blood-bind awakens Artifact Spirit (starts at opinion 35 = Awakened).
    sim.submit(Action::BloodBind(jian));
    sim.advance();
    let sp_sid = sim.world().get::<ItemInstance>(jian).unwrap().spirit_id.expect("spirit awakened");
    assert_eq!(sim_core::gear::artifact_spirit_tier(sim_core::gear::artifact_spirit_opinion(sim.world(), sp_sid, player)).label, "Awakened");

    // First commune boosts opinion 35 -> 50; immediate second commune is blocked by cooldown.
    sim.submit(Action::CommuneSpirit(jian));
    sim.advance();
    assert_eq!(sim_core::gear::artifact_spirit_opinion(sim.world(), sp_sid, player), 50);
    sim.submit(Action::CommuneSpirit(jian));
    sim.advance();
    assert_eq!(sim_core::gear::artifact_spirit_opinion(sim.world(), sp_sid, player), 50, "cooldown blocks spam");

    // Advance past cooldown 3 more times to reach Soul-Linked (50 -> 65 -> 80 -> 95)!
    for expected_op in [65, 80, 95] {
        sim.world_mut().resource_mut::<sim_core::systems::GameTime>().ticks += sim_core::crafts::SPIRIT_COMMUNE_COOLDOWN_TICKS + 1;
        sim.submit(Action::CommuneSpirit(jian));
        sim.advance();
        assert_eq!(sim_core::gear::artifact_spirit_opinion(sim.world(), sp_sid, player), expected_op);
    }
    let tier = sim_core::gear::artifact_spirit_tier(sim_core::gear::artifact_spirit_opinion(sim.world(), sp_sid, player));
    assert_eq!(tier.label, "Soul-Linked");
    let gear_sum = sim_core::gear::equipped_gear_summary(sim.world(), player);
    assert!(gear_sum.crit_chance >= 6 && gear_sum.qi_on_hit >= 2, "Soul-Linked bonuses applied: {gear_sum:?}");
}

#[test]
fn construct_puppetry_tiers_repair_upgrade_overclock_and_fold_roundtrip() {
    use sim_core::components::{ConstructPuppet, CurrencyKind, Energy, Wallet};
    let mut sim = Simulation::with_map(content(), 12, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(3, 3), true).unwrap();
    sim.advance();
    if sim.world().get::<Wallet>(player).is_none() {
        sim.world_mut().entity_mut(player).insert(Wallet::default());
    }
    sim.world_mut().get_mut::<Wallet>(player).unwrap().add(CurrencyKind::SpiritStone, 5);
    give_item(&mut sim, GridPos::new(3, 3), "spirit_iron_ore");
    give_item(&mut sim, GridPos::new(3, 3), "spirit_iron_ore");
    give_item(&mut sim, GridPos::new(3, 3), "beast_core");

    // Deploy Tier 2 Four-Armed Spirit-Iron Automaton.
    let core = give_item(&mut sim, GridPos::new(3, 3), "jade_automaton_core");
    sim.submit(Action::Use(core));
    sim.advance();
    let pid = *sim.world().get::<StableId>(player).unwrap();
    let (puppet, psid) = sim
        .world_mut()
        .query::<(Entity, &StableId, &ConstructPuppet, &Companion)>()
        .iter(sim.world())
        .find(|(_, _, _, c)| c.leader == pid.0)
        .map(|(e, s, _, _)| (e, s.0))
        .expect("jade automaton deployed");
    let base_hp = sim.world().get::<Health>(puppet).unwrap().max;
    let base_spd = sim.world().get::<Energy>(puppet).unwrap().speed;

    // Damage and repair.
    sim.world_mut().get_mut::<Health>(puppet).unwrap().current = 10;
    sim.companion_studio_action(psid, "repair_puppet", 0).unwrap();
    assert_eq!(sim.world().get::<Health>(puppet).unwrap().current, base_hp);
    assert_eq!(sim.world().get::<ConstructPuppet>(puppet).unwrap().core_charge, 100);

    // Upgrade Tier 2 -> Tier 3 (+28 HP, +4 ATK, +3 DEF).
    sim.companion_studio_action(psid, "upgrade_puppet", 0).unwrap();
    assert_eq!(sim.world().get::<ConstructPuppet>(puppet).unwrap().tier, 3);
    let upg_hp = sim.world().get::<Health>(puppet).unwrap().max;
    assert_eq!(upg_hp, base_hp + 28, "upgrade persists across recompute_stats");

    // Overclock (+25 Speed, +4 ATK for 12 turns), then verify decay restores base speed.
    sim.companion_studio_action(psid, "overclock_puppet", 0).unwrap();
    assert_eq!(sim.world().get::<Energy>(puppet).unwrap().speed, base_spd + 25);
    for _ in 0..12 {
        sim_core::crafts::tick_crafts(sim.world_mut());
    }
    assert_eq!(sim.world().get::<ConstructPuppet>(puppet).unwrap().overclock_turns, 0);
    assert_eq!(sim.world().get::<Energy>(puppet).unwrap().speed, base_spd);

    // Fold into pouch -> save/load JSON roundtrip -> release back onto map.
    sim.companion_studio_action(psid, "fold_puppet", 0).unwrap();
    assert_eq!(sim.world().resource::<sim_core::companions::MenagerieState>().stowed.len(), 1);
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    assert_eq!(loaded.world().resource::<sim_core::companions::MenagerieState>().stowed.len(), 1);
    loaded.companion_studio_action(0, "release_stowed", psid).unwrap();
    assert!(loaded.world().resource::<sim_core::companions::MenagerieState>().stowed.is_empty());
    let rel_e = loaded.entity_by_id(StableId(psid)).expect("released construct exists");
    assert_eq!(loaded.world().get::<ConstructPuppet>(rel_e).unwrap().tier, 3);
    assert_eq!(loaded.world().get::<Health>(rel_e).unwrap().max, upg_hp);
}

#[test]
fn beast_taming_wildlife_beast_whispering_bloodline_awakening_and_pouch() {
    use sim_core::components::{Energy, TamedBeast, WildlifeAi};
    let mut sim = Simulation::with_map(content(), 13, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    sim.advance();
    let pid = *sim.world().get::<StableId>(player).unwrap();

    // Boost BeastWhispering to Lv.10 so peaceful wildlife threshold is 45 + 10 + 15 = 70%.
    sim.world_mut()
        .get_mut::<sim_core::skills::LearnedSkills>(player)
        .unwrap()
        .core
        .insert(
            sim_core::skills::SkillId::BeastWhispering,
            sim_core::skills::SkillProgress { level: 10, xp: 0, hinted: true },
        );

    let deer = sim.spawn_creature("spirit_deer", GridPos::new(3, 2), false).unwrap();
    let max_hp = sim.world().get::<Health>(deer).unwrap().max;
    // Set HP to 65% (above old 45% flat cap, below new 70% BeastWhispering+peaceful cap!).
    sim.world_mut().get_mut::<Health>(deer).unwrap().current = (max_hp * 65) / 100;
    let contract = give_item(&mut sim, GridPos::new(2, 2), "beast_contract_talisman");
    sim.refresh_vision();
    sim.submit(Action::Throw(contract, GridPos::new(3, 2)));
    assert_eq!(sim.advance(), AdvanceOutcome::AwaitingInput);

    assert!(sim.world().get::<WildlifeAi>(deer).is_none(), "WildlifeAi removed on tame");
    assert!(sim.world().get::<Companion>(deer).is_some_and(|c| c.leader == pid.0));
    assert!(sim.world().get::<TamedBeast>(deer).is_some());
    let deer_sid = sim.world().get::<StableId>(deer).unwrap().0;
    let base_spd = sim.world().get::<Energy>(deer).unwrap().speed;

    // Feed 2x fragrant spirit-beast feed (+80 XP total >= 60) -> Stage 1 Spirit-Awakened!
    give_item(&mut sim, GridPos::new(2, 2), "spirit_beast_bait");
    give_item(&mut sim, GridPos::new(2, 2), "spirit_beast_bait");
    sim.companion_studio_action(deer_sid, "feed_beast", 0).unwrap();
    sim.companion_studio_action(deer_sid, "feed_beast", 0).unwrap();
    assert_eq!(sim.world().get::<TamedBeast>(deer).unwrap().bloodline_stage, 1);
    assert_eq!(sim.world().get::<Energy>(deer).unwrap().speed, base_spd + 8);
    assert!(sim.world().get::<Health>(deer).unwrap().max >= max_hp + 22);

    // Stow cap is 1 without spirit_beast_bag, 6 with it.
    assert_eq!(sim_core::companions::menagerie_stow_cap(sim.world(), player), 1);
    give_item(&mut sim, GridPos::new(2, 2), "spirit_beast_bag");
    assert_eq!(sim_core::companions::menagerie_stow_cap(sim.world(), player), 6);

    sim.companion_studio_action(deer_sid, "stow_beast", 0).unwrap();
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    loaded.companion_studio_action(0, "release_stowed", deer_sid).unwrap();
    let rel_deer = loaded.entity_by_id(StableId(deer_sid)).expect("released spirit deer");
    assert_eq!(loaded.world().get::<TamedBeast>(rel_deer).unwrap().bloodline_stage, 1);
}

#[test]
fn unified_herb_farming_seeds_water_infuse_array_synergy_and_herb_beds() {
    let mut sim = Simulation::with_map(content(), 77, "weeping_jade_caverns", room()).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(5, 5), true).unwrap();
    sim.advance();

    // All 3 new seed packets exist and match herb_satchel auto-bagging.
    for seed_id in ["lingzhi_spore_packet", "frost_lotus_seed", "mutant_lotus_seed"] {
        assert!(sim.content().items.contains_key(seed_id), "missing seed {seed_id}");
    }
    let lingzhi_seed = give_item(&mut sim, GridPos::new(5, 5), "lingzhi_spore_packet");
    assert_eq!(
        sim_core::storage_stacking::preferred_container_kind(sim.world(), lingzhi_seed),
        Some("herb_satchel")
    );
    sim.submit(Action::Use(lingzhi_seed));
    sim.advance();

    let (crop_e, _, ready0) = sim.crop_at(GridPos::new(5, 5)).expect("lingzhi crop planted");
    assert!(!ready0);

    // Deploy a Wood Gathering Array nearby and verify environment synergy bonus.
    let wood_flag = give_item(&mut sim, GridPos::new(5, 5), "wood_array_flag");
    sim.submit(Action::Use(wood_flag));
    sim.advance();
    let env = sim_core::crafts::crop_environment_bonuses(sim.world(), GridPos::new(5, 5));
    assert!(env.sources.contains(&"Wood Array"), "expected Wood Array synergy, got {:?}", env.sources);
    assert!(env.step_bonus >= 1);
    assert!(env.mutation_pct >= 12);

    // Inspect, Water, and Infuse Spirit Stone via crop_action.
    let inspect_msg = sim.crop_action(crop_e, sim_core::crafts::CropAction::Inspect).unwrap();
    assert!(inspect_msg.contains("Wood Array"), "inspect message: {inspect_msg}");
    sim.crop_action(crop_e, sim_core::crafts::CropAction::Water).unwrap();
    assert!(sim.world().get::<SpiritCrop>(crop_e).unwrap().watered);

    // Give a Spirit Stone and infuse the crop.
    give_item(&mut sim, GridPos::new(5, 5), "spirit_stone");
    sim.crop_action(crop_e, sim_core::crafts::CropAction::InfuseSpiritStone).unwrap();
    let sc = sim.world().get::<SpiritCrop>(crop_e).unwrap();
    assert!(sc.spirit_infused);

    // Badge-only overlay emitted with blank glyph and no tinted box sprite.
    let overlays = sim.overlay_views();
    assert!(
        overlays.iter().any(|o| o.pos == GridPos::new(5, 5) && o.glyph == ' ' && o.sprite.is_none() && o.banner.is_some()),
        "expected badge-only crop overlay"
    );

    // Mature and confirm visual bloom switches off spirit_crop_sprout.
    sim_core::crafts::mature_crops_on_floor(sim.world_mut());
    let app_sp = sim.world().get::<sim_core::components::Appearance>(crop_e).unwrap().sprite.clone().unwrap_or_default();
    assert_ne!(app_sp, "spirit_crop_sprout", "ripe crop should swap to bloomed herb sprite");

    // Save/load roundtrip preserves watered/spirit_infused/mutated fields.
    let json = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&json).unwrap()).unwrap();
    let (lcrop, _, lready) = loaded.crop_at(GridPos::new(5, 5)).expect("crop persisted");
    assert!(lready);
    assert!(loaded.world().get::<SpiritCrop>(lcrop).unwrap().watered);
    assert!(loaded.world().get::<SpiritCrop>(lcrop).unwrap().spirit_infused);

    // Harvest grants extra yield (+1 from spirit_infused) and matching seed return.
    loaded.submit(Action::HarvestCrop(lcrop));
    loaded.advance();
    let lplayer = loaded.player().unwrap();
    let inv = loaded.inventory(lplayer).unwrap();
    let harvested_total = inv
        .carried
        .iter()
        .filter(|i| i.name == "luminous lingzhi" || i.name == "golden mutant spirit-lotus")
        .count();
    assert!(harvested_total >= 3, "expected infused yield >= 3, got {harvested_total}");

    // Homestead spirit_herb_bed consumes best seed (frost_lotus_seed), infuses with spirit stone, and emits bed badge.
    let bed = sim_core::furniture::spawn_furniture(
        sim.world_mut(),
        "spirit_herb_bed",
        Some("wood"),
        GridPos::new(6, 5),
        None,
        false,
        None,
    )
    .unwrap();
    let bed_sid = sim.world().get::<StableId>(bed).unwrap().0;
    give_item(&mut sim, GridPos::new(5, 5), "frost_lotus_seed");
    give_item(&mut sim, GridPos::new(5, 5), "spirit_stone");
    sim.furniture_action(bed_sid, sim_core::furniture::FurnitureAction::PlantHerbBed).unwrap();
    {
        let hs = sim.world().resource::<sim_core::furniture::HomesteadState>();
        assert_eq!(hs.herb_plots.iter().find(|p| p.pos == GridPos::new(6, 5)).unwrap().herb_id, "frost_lotus");
    }
    sim.furniture_action(bed_sid, sim_core::furniture::FurnitureAction::InfuseHerbBed).unwrap();
    {
        let hs = sim.world().resource::<sim_core::furniture::HomesteadState>();
        assert!(hs.herb_plots.iter().find(|p| p.pos == GridPos::new(6, 5)).unwrap().spirit_infused);
    }
    let bed_ov = sim.overlay_views();
    assert!(
        bed_ov.iter().any(|o| o.pos == GridPos::new(6, 5) && o.glyph == ' ' && o.banner.as_deref().is_some_and(|b| b.starts_with("Bed "))),
        "expected badge-only herb bed overlay"
    );
    let _ = player;
}
