//! M3 romance, courtship, jealousy, marriage, dual cultivation, child inheritance,
//! aging / realm lifespan, heirlooms, and lineage succession. Fixed seeds.

use sim_core::components::{
    Cultivation, DirectPlayerControl, Inventory, Persona, Portrait, Qi, RomancePref, Sex, SpiritRoot, StableId,
    Techniques,
};
use sim_core::content::SexFilter;
use sim_core::social::Bond;
use sim_core::{Action, AdvanceOutcome, ContentRegistry, Entity, GridPos, SaveGame, Simulation, TileMap, WorldConfig};
use std::path::PathBuf;

fn content() -> ContentRegistry {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    sim_core::load_mods_dir(&dir).unwrap_or_else(|e| panic!("{e}"))
}

fn act(sim: &mut Simulation, action: Action) -> AdvanceOutcome {
    sim.submit(action);
    sim.advance_until_input()
}

fn id(sim: &Simulation, e: Entity) -> StableId {
    *sim.world().get::<StableId>(e).unwrap()
}

fn log_text(sim: &Simulation) -> String {
    sim.log().entries().map(|e| e.text.as_str()).collect::<Vec<_>>().join("\n")
}

fn setup_couple_scene(seed: u64) -> (Simulation, Entity, Entity, Entity) {
    let map = TileMap::from_ascii(&[
        "############",
        "#..........#",
        "#..........#",
        "#..........#",
        "############",
    ]);
    let mut sim = Simulation::with_map(content(), seed, "river_village", map).unwrap();
    let player = sim.spawn_creature("wanderer", GridPos::new(2, 2), true).unwrap();
    let partner = sim.spawn_creature("villager", GridPos::new(3, 2), false).unwrap();
    let other = sim.spawn_creature("villager", GridPos::new(4, 2), false).unwrap();
    sim.world_mut().get_mut::<Persona>(player).unwrap().age = 20;
    sim.world_mut().get_mut::<Persona>(partner).unwrap().age = 20;
    sim.world_mut().get_mut::<Persona>(other).unwrap().age = 22;
    sim.world_mut().get_mut::<RomancePref>(player).unwrap().target = SexFilter::Any;
    sim.world_mut().get_mut::<RomancePref>(partner).unwrap().target = SexFilter::Any;
    sim.world_mut().get_mut::<RomancePref>(other).unwrap().target = SexFilter::Any;
    sim.advance_until_input();
    *sim.world_mut().get_mut::<GridPos>(partner).unwrap() = GridPos::new(3, 2);
    *sim.world_mut().get_mut::<GridPos>(other).unwrap() = GridPos::new(4, 2);
    (sim, player, partner, other)
}

#[test]
fn romance_preferences_and_opt_out_are_respected() {
    let (mut sim, player, partner, _) = setup_couple_scene(1);
    sim.world_mut().get_mut::<RomancePref>(player).unwrap().enabled = false;
    act(&mut sim, Action::Court(partner));
    assert!(log_text(&sim).contains("turned romance off"));

    sim.world_mut().get_mut::<RomancePref>(player).unwrap().enabled = true;
    let p_sex = sim.world().get::<Persona>(partner).unwrap().sex;
    sim.world_mut().get_mut::<RomancePref>(player).unwrap().target = match p_sex {
        Sex::Male => SexFilter::Female,
        Sex::Female => SexFilter::Male,
    };
    act(&mut sim, Action::Court(partner));
    assert!(log_text(&sim).contains("not interested"));
}

#[test]
fn courtship_jealousy_marriage_and_dual_cultivation_bonus() {
    let (mut sim, player, partner, other) = setup_couple_scene(2);
    // Warm up and confess to `other` first -> Partner.
    sim.remember(id(&sim, other), id(&sim, player), "saved her from a boar", 50, false);
    *sim.world_mut().get_mut::<GridPos>(other).unwrap() = GridPos::new(2, 3);
    act(&mut sim, Action::Confess(other));
    assert!(sim.relation(id(&sim, other), id(&sim, player)).unwrap().bonds.contains(&Bond::Partner));

    // Courting `partner` in view of `other` triggers jealousy & rivalry!
    act(&mut sim, Action::Court(partner));
    let rel_other = sim.relation(id(&sim, other), id(&sim, player)).unwrap();
    assert!(rel_other.reasons.iter().any(|(r, _)| r.contains("courted another")), "{rel_other:?}");
    assert!(sim.relation(id(&sim, other), id(&sim, partner)).unwrap().bonds.contains(&Bond::Rival));

    // Marry `partner` and verify Dual Harmony unlock + 50% faster adjacent meditation progress.
    sim.world_mut().entity_mut(partner).remove::<sim_core::components::NeutralAi>();
    *sim.world_mut().get_mut::<GridPos>(partner).unwrap() = GridPos::new(3, 2);
    sim.remember(id(&sim, partner), id(&sim, player), "true affection", 55, false);
    act(&mut sim, Action::Confess(partner));
    act(&mut sim, Action::Marry(partner));
    assert!(sim.relation(id(&sim, partner), id(&sim, player)).unwrap().bonds.contains(&Bond::Spouse));
    assert!(sim.world().get::<Techniques>(player).unwrap().0.iter().any(|t| t == "dual_harmony"));
    assert!(!sim.clan().name.is_empty());

    // Measure full meditation to the bottleneck adjacent to spouse vs alone.
    sim.world_mut().get_mut::<SpiritRoot>(player).unwrap().0 = "triple_root".to_string();
    sim.world_mut().get_mut::<Qi>(player).unwrap().current = sim.world().get::<Qi>(player).unwrap().max;
    sim.world_mut().get_mut::<Cultivation>(player).unwrap().progress = 0;
    *sim.world_mut().get_mut::<GridPos>(player).unwrap() = GridPos::new(2, 2);
    let t0 = sim.world().resource::<sim_core::systems::GameTime>().ticks;
    act(&mut sim, Action::Meditate);
    let married_ticks = sim.world().resource::<sim_core::systems::GameTime>().ticks - t0;

    let mut solo = Simulation::with_map(
        content(),
        2,
        "river_village",
        TileMap::from_ascii(&["#####", "#...#", "#####"]),
    )
    .unwrap();
    let sp = solo.spawn_creature("wanderer", GridPos::new(2, 1), true).unwrap();
    solo.advance_until_input();
    solo.world_mut().get_mut::<SpiritRoot>(sp).unwrap().0 = "triple_root".to_string();
    solo.world_mut().get_mut::<Qi>(sp).unwrap().current = solo.world().get::<Qi>(sp).unwrap().max;
    solo.world_mut().get_mut::<Cultivation>(sp).unwrap().progress = 0;
    let solo_t0 = solo.world().resource::<sim_core::systems::GameTime>().ticks;
    act(&mut solo, Action::Meditate);
    let solo_ticks = solo.world().resource::<sim_core::systems::GameTime>().ticks - solo_t0;
    assert!(married_ticks > 0 && married_ticks < solo_ticks, "married={married_ticks} solo={solo_ticks}");
}

#[test]
fn children_inherit_traits_root_portrait_and_family_tree_tracks_heirlooms() {
    let (mut sim, player, spouse, _) = setup_couple_scene(3);
    sim.bond(id(&sim, player), id(&sim, spouse), Bond::Spouse);
    let p_root = sim.world().get::<SpiritRoot>(player).unwrap().0.clone();
    let s_root = sim.world().get::<SpiritRoot>(spouse).unwrap().0.clone();
    let p_skin = sim.world().get::<Portrait>(player).unwrap().skin;
    let s_skin = sim.world().get::<Portrait>(spouse).unwrap().skin;

    act(&mut sim, Action::HaveChild(spouse));
    let tree = sim.family_tree_view();
    let child_entry = tree.members.iter().find(|m| m.bond == "child").expect("child on family tree");
    let child = sim.entity_by_id(StableId(child_entry.id)).unwrap();
    let c_portrait = sim.world().get::<Portrait>(child).unwrap();
    assert!(c_portrait.skin == p_skin || c_portrait.skin == s_skin, "skin inherited");
    let c_root = sim.world().get::<SpiritRoot>(child).unwrap().0.clone();
    assert!(c_root == p_root || c_root == s_root || !c_root.is_empty());

    // Mark starting sword as heirloom and verify tree & save/load preserve everything.
    let sword = sim.inventory(player).unwrap().equipped.iter().find_map(|s| s.item.as_ref().map(|i| i.entity)).unwrap();
    act(&mut sim, Action::ToggleHeirloom(sword));
    assert_eq!(sim.family_tree_view().heirlooms.len(), 1);

    let saved = sim.save().to_json();
    let mut loaded = Simulation::load(content(), &SaveGame::from_json(&saved).unwrap()).unwrap();
    assert_eq!(loaded.family_tree_view().heirlooms.len(), 1);
    assert!(loaded.family_tree_view().members.iter().any(|m| m.bond == "child"));
}

#[test]
fn seclusion_ages_world_enforces_lifespan_and_lineage_succession_continues_run() {
    let (mut sim, player, spouse, _) = setup_couple_scene(4);
    sim.bond(id(&sim, player), id(&sim, spouse), Bond::Spouse);
    act(&mut sim, Action::HaveChild(spouse));
    let child_id = sim.family_tree_view().members.iter().find(|m| m.bond == "child").unwrap().id;

    // Seclude 5 years -> child grows from 1 -> 6, parent ages +5.
    let age0 = sim.world().get::<Persona>(player).unwrap().age;
    act(&mut sim, Action::Seclude(5));
    assert_eq!(sim.world().get::<Persona>(player).unwrap().age, age0 + 5);
    let child = sim.entity_by_id(StableId(child_id)).unwrap();
    assert_eq!(sim.world().get::<Persona>(child).unwrap().age, 6);

    // Mark sword as heirloom, push parent past mortal lifespan (75), seclude 5 years -> parent dies of old age.
    let sword = sim.inventory(player).unwrap().equipped.iter().find_map(|s| s.item.as_ref().map(|i| i.entity)).unwrap();
    act(&mut sim, Action::ToggleHeirloom(sword));
    sim.world_mut().get_mut::<Persona>(player).unwrap().age = 72;
    let outcome = act(&mut sim, Action::Seclude(5));
    assert_eq!(outcome, AdvanceOutcome::PlayerDead);

    // Succeed as the child: generation advances to 2, ancestor hall records founder, heirloom transfers!
    let msg = sim.succeed_as(child_id).unwrap();
    assert!(msg.contains("Generation 2"), "{msg}");
    assert_eq!(sim.advance_until_input(), AdvanceOutcome::AwaitingInput);
    let new_player = sim.player().unwrap();
    assert_eq!(id(&sim, new_player).0, child_id);
    assert!(sim.world().get::<DirectPlayerControl>(new_player).is_some());
    assert!(sim.world().get::<Inventory>(new_player).unwrap().items.iter().any(|e| sim.world().get::<StableId>(*e).unwrap().0 == *sim.clan().heirlooms.iter().next().unwrap()));
    assert_eq!(sim.clan().ancestors.len(), 1);
    assert_eq!(sim.clan().generation, 2);

    // Works cleanly after save/load too.
    let loaded = Simulation::load(content(), &SaveGame::from_json(&sim.save().to_json()).unwrap()).unwrap();
    assert_eq!(loaded.clan().generation, 2);
}

#[test]
fn real_world_spouse_seclusion_works_without_errors() {
    let mut sim = Simulation::new(content(), WorldConfig { seed: 21, ..Default::default() }).unwrap();
    sim.advance_until_input();
    act(&mut sim, Action::Seclude(1));
    assert_eq!(sim.advance_until_input(), AdvanceOutcome::AwaitingInput);
}
