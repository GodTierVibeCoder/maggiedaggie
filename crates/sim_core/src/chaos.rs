//! Phase 17 Cultivation Chaos systems:
//! - Runaway Sovereign Pills (`SentientPill` catch helper)
//! - Jealous Sentient Sword Spirit (`jealousy`, rebellion warnings, appeasement buff)
//! - Pocket-Dimension Spirit Gourd (`enter_spirit_gourd` / `exit_spirit_gourd`)
//! - Weaponized Lightning-Rod Tribulation Redirection
//! - Disguised Old Monsters hiding in towns and sects

use crate::components::*;
use crate::dungeon::{Dungeon, rows_to_tileset, tileset_rows};
use crate::furniture::spawn_furniture;
use crate::grid::{GridPos, Tile, TileMap};
use crate::save::{EntitySave, save_entity, spawn_entities};
use crate::sim::{ActiveBiome, NextStableId, Simulation, ZoneName};
use crate::surfaces::{SurfaceKind, SurfaceMap, place_surface};
use crate::systems::{GameTime, PlayerVision, invalidate_all_viewsheds, label, push_log, push_log_seen};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Persistent mood state for a blood-bound sentient Sword Spirit / Fabao.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwordSpiritState {
    #[serde(default)]
    pub bound_weapon_sid: Option<u64>,
    #[serde(default)]
    pub jealousy: u8,
    #[serde(default)]
    pub harmony_buff_turns: u16,
    #[serde(default)]
    pub rebellious: bool,
    #[serde(default)]
    pub appease_count: u32,
}

/// Snapshot of the map outside the pocket-dimension Spirit Gourd.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GourdReturnSnapshot {
    pub biome: String,
    pub zone_name: String,
    pub map_ascii: Vec<String>,
    pub explored: Vec<String>,
    pub dungeon: Dungeon,
    pub player_pos: GridPos,
    #[serde(default)]
    pub surfaces: SurfaceMap,
    #[serde(default)]
    pub entities: Vec<EntitySave>,
}

/// Persistent state resource for Phase 17 chaotic cultivation events.
#[derive(Resource, Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ChaosState {
    #[serde(default)]
    pub sword_spirit: SwordSpiritState,
    #[serde(default)]
    pub in_spirit_gourd: bool,
    #[serde(default)]
    pub pending_gourd_toggle: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gourd_return: Option<GourdReturnSnapshot>,
    #[serde(default)]
    pub planted_rods: Vec<(i32, i32)>,
    #[serde(default)]
    pub rods_zone: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gourd_interior: Option<Vec<EntitySave>>,
    #[serde(default)]
    pub pills_caught: u32,
    #[serde(default)]
    pub pills_escaped: u32,
    #[serde(default)]
    pub pill_chaos_stage: u8,
    #[serde(default)]
    pub pill_chaos_rumor: String,
    #[serde(default)]
    pub monsters_unveiled: u32,
}

/// Human-readable label for the escalating Runaway Pill Chaos Chain stage (`0..=3`).
pub fn pill_chaos_label(stage: u8) -> &'static str {
    match stage {
        0 => "Calm",
        1 => "Pill-Scent Frenzy",
        2 => "Beast Stampede Trail",
        _ => "Pill-King Legend",
    }
}

fn ensure_chaos(world: &mut World) {
    if world.get_resource::<ChaosState>().is_none() {
        world.insert_resource(ChaosState::default());
    }
}

/// Record equipping a different weapon while owning a bound Sword Spirit.
pub fn notify_weapon_swapped(world: &mut World, actor: Entity, equipped_sid: u64) {
    if world.get::<DirectPlayerControl>(actor).is_none() {
        return;
    }
    ensure_chaos(world);
    let mut msg = None;
    {
        let mut cs = world.resource_mut::<ChaosState>();
        if let Some(bound) = cs.sword_spirit.bound_weapon_sid
            && bound != equipped_sid
        {
            cs.sword_spirit.jealousy = cs.sword_spirit.jealousy.saturating_add(25).min(100);
            if cs.sword_spirit.jealousy >= 60 {
                cs.sword_spirit.rebellious = true;
            }
            let j = cs.sword_spirit.jealousy;
            msg = Some(if cs.sword_spirit.rebellious {
                format!("Your bound Sword Spirit shrieks in cold jealousy ({j}/100) and threatens to mute its edge!")
            } else {
                format!("Your bound Sword Spirit vibrates sulkily inside your pack ({j}/100 jealousy).")
            });
        }
    }
    if let Some(m) = msg {
        push_log_seen(world, &[actor], m);
    }
}

/// Bind a weapon `StableId` as the player's sentimental Sword Spirit.
pub fn bind_sword_spirit(world: &mut World, weapon_sid: u64) {
    ensure_chaos(world);
    let mut cs = world.resource_mut::<ChaosState>();
    cs.sword_spirit.bound_weapon_sid = Some(weapon_sid);
    cs.sword_spirit.jealousy = 0;
    cs.sword_spirit.rebellious = false;
}

/// Appease a jealous Sword Spirit by feeding it 2 spirit stones.
pub fn appease_sword_spirit(world: &mut World, actor: Entity) -> Result<String, String> {
    ensure_chaos(world);
    let mut spent = 0usize;
    let stone_entities: Vec<Entity> = world
        .get::<Inventory>(actor)
        .map(|inv| {
            inv.items
                .iter()
                .copied()
                .filter(|&it| world.get::<ItemKind>(it).is_some_and(|k| k.0 == "spirit_stone"))
                .take(2)
                .collect()
        })
        .unwrap_or_default();
    if stone_entities.len() < 2 {
        return Err("You need 2 spirit stones to appease your Sword Spirit.".to_string());
    }
    if let Some(mut inv) = world.get_mut::<Inventory>(actor) {
        for se in &stone_entities {
            inv.items.retain(|&it| it != *se);
            spent += 1;
        }
    }
    for se in stone_entities {
        if world.get_entity(se).is_ok() {
            world.despawn(se);
        }
    }
    let mut cs = world.resource_mut::<ChaosState>();
    cs.sword_spirit.jealousy = 0;
    cs.sword_spirit.rebellious = false;
    cs.sword_spirit.harmony_buff_turns = 40;
    cs.sword_spirit.appease_count = cs.sword_spirit.appease_count.saturating_add(1);
    let msg = format!(
        "Fed {spent} spirit stones to your Sword Spirit; jealousy vanishes and +15% resonance warms your grip for 40 turns."
    );
    push_log_seen(world, &[actor], msg.clone());
    Ok(msg)
}

/// Catch an escaping `SentientPill` creature and grant the `captured_sentient_pill` item.
pub fn catch_sentient_pill(world: &mut World, actor: Entity, pill_entity: Entity) -> Result<String, String> {
    let Some(sp) = world.get::<SentientPill>(pill_entity).cloned() else {
        return Err("That creature is not an escaping elixir.".to_string());
    };
    let pos = world.get::<GridPos>(actor).copied().unwrap_or(GridPos::new(1, 1));
    let _ = crate::crafts::spawn_crafted_item(world, actor, &sp.item_id, 40);
    if world.get_entity(pill_entity).is_ok() {
        world.despawn(pill_entity);
    }
    ensure_chaos(world);
    world.resource_mut::<ChaosState>().pills_caught =
        world.resource::<ChaosState>().pills_caught.saturating_add(1);
    let msg = format!("You snatch the fleeing elixir out of mid-air at [{},{}]!", pos.x, pos.y);
    push_log_seen(world, &[actor], msg.clone());
    Ok(msg)
}

/// Return damage percent modifier for a bound Sword Spirit weapon (`+15` harmonized, `-20` rebellious).
pub fn sword_spirit_damage_pct(world: &World, attacker: Entity, weapon: Option<Entity>) -> i32 {
    if world.get::<DirectPlayerControl>(attacker).is_none() {
        return 0;
    }
    let Some(we) = weapon else {
        return 0;
    };
    let Some(wsid) = world.get::<StableId>(we).map(|s| s.0) else {
        return 0;
    };
    let Some(cs) = world.get_resource::<ChaosState>() else {
        return 0;
    };
    if cs.sword_spirit.bound_weapon_sid != Some(wsid) {
        return 0;
    }
    if cs.sword_spirit.harmony_buff_turns > 0 {
        15
    } else if cs.sword_spirit.rebellious && cs.sword_spirit.jealousy >= 60 {
        -20
    } else {
        0
    }
}

/// Trigger a lightning rod deployment at `pos` (consumes `lightning_rod_flag` if present).
pub fn deploy_lightning_rod(world: &mut World, actor: Entity, pos: GridPos) -> Result<String, String> {
    let flag_e = world.get::<Inventory>(actor).and_then(|inv| {
        inv.items
            .iter()
            .copied()
            .find(|&it| world.get::<ItemKind>(it).is_some_and(|k| k.0 == "lightning_rod_flag"))
    });
    let Some(fe) = flag_e else {
        return Err("You need a lightning rod flag in your inventory.".to_string());
    };
    if let Some(mut inv) = world.get_mut::<Inventory>(actor) {
        inv.items.retain(|&it| it != fe);
    }
    if world.get_entity(fe).is_ok() {
        world.despawn(fe);
    }
    ensure_chaos(world);
    let zone = world.resource::<ZoneName>().0.clone();
    {
        let mut cs = world.resource_mut::<ChaosState>();
        if cs.rods_zone != zone {
            cs.planted_rods.clear();
            cs.rods_zone = zone;
        }
        if !cs.planted_rods.contains(&(pos.x, pos.y)) {
            cs.planted_rods.push((pos.x, pos.y));
        }
    }
    place_surface(world, pos, SurfaceKind::Water, Some(30));
    let msg = format!("You hammer a copper tribulation lightning rod into [{},{}].", pos.x, pos.y);
    push_log_seen(world, &[actor], msg.clone());
    Ok(msg)
}

/// Intercept an incoming tribulation bolt near any planted lightning rod (radius 6)
/// and arc 35 to 90 thunder damage onto the nearest hostile enemy within radius 5 of the rod.
pub fn redirect_tribulation_bolt(world: &mut World, caster: Entity, raw_damage: i32) -> Option<String> {
    ensure_chaos(world);
    let cpos = world.get::<GridPos>(caster).copied()?;
    let cur_zone = world.resource::<ZoneName>().0.clone();
    let rod_pos = {
        let mut cs = world.resource_mut::<ChaosState>();
        if !cs.rods_zone.is_empty() && cs.rods_zone != cur_zone {
            if !cs.planted_rods.is_empty() {
                cs.planted_rods.clear();
            }
            return None;
        }
        let idx = cs
            .planted_rods
            .iter()
            .position(|&(x, y)| GridPos::new(x, y).chebyshev(cpos) <= 6)?;
        let (rx, ry) = cs.planted_rods.remove(idx);
        GridPos::new(rx, ry)
    };

    let target = {
        let mut q = world.query_filtered::<(Entity, &GridPos), (With<HostileAi>, Without<Dead>)>();
        q.iter(world)
            .filter(|&(e, p)| e != caster && p.chebyshev(rod_pos) <= 5)
            .min_by_key(|&(_, p)| p.chebyshev(rod_pos))
            .map(|(e, p)| (e, *p))
    };

    if let Some((te, tpos)) = target {
        let arc_dmg = raw_damage.clamp(35, 90);
        crate::systems::deal_systemic_damage(world, te, Some(caster), arc_dmg);
        place_surface(world, tpos, SurfaceKind::Fire, Some(6));
        let (tname, _) = label(world, te);
        let msg = format!(
            "Your lightning rod at [{},{}] catches the tribulation bolt and blasts {tname} for {arc_dmg} thunder damage (the rod melts)!",
            rod_pos.x, rod_pos.y
        );
        push_log_seen(world, &[caster, te], msg.clone());
        return Some(msg);
    }

    place_surface(world, rod_pos, SurfaceKind::Fire, Some(5));
    let msg = format!(
        "Your lightning rod at [{},{}] grounds the tribulation bolt harmlessly into glowing sparks (the rod melts).",
        rod_pos.x, rod_pos.y
    );
    push_log_seen(world, &[caster], msg.clone());
    Some(msg)
}

/// Spawn a disguised Nascent Soul old monster posing as a humble sweeper.
pub fn spawn_disguised_old_monster(sim: &mut Simulation, pos: GridPos) -> Option<Entity> {
    if !sim.content().creatures.contains_key("disguised_old_monster") {
        return None;
    }
    let e = sim.spawn_creature("disguised_old_monster", pos, false).ok()?;
    sim.world_mut().entity_mut(e).insert(DisguisedOldMonster {
        unveiled: false,
        hostile: false,
        realm_tier: 4,
        reward_given: false,
    });
    Some(e)
}

/// Unveil a disguised old monster peacefully (high Divine Sense / wine gift) or by provocation.
pub fn unveil_old_monster(world: &mut World, actor: Entity, monster: Entity, friendly: bool) -> Result<String, String> {
    let Some(mut dm) = world.get_mut::<DisguisedOldMonster>(monster) else {
        return Err("That stranger holds no hidden aura.".to_string());
    };
    if dm.unveiled {
        return Ok("The old master smiles wryly; their cover is already broken.".to_string());
    }
    dm.unveiled = true;
    dm.hostile = !friendly;
    if friendly {
        dm.reward_given = true;
    }

    ensure_chaos(world);
    world.resource_mut::<ChaosState>().monsters_unveiled =
        world.resource::<ChaosState>().monsters_unveiled.saturating_add(1);

    if let Some(mut dn) = world.get_mut::<DisplayName>(monster) {
        dn.0 = if friendly {
            "Secluded Old Monster (Smiling)".to_string()
        } else {
            "Secluded Old Monster (Furious)".to_string()
        };
    }

    if friendly {
        crate::cultivation::gain_soul_exp(world, actor, 35);
        crate::cultivation::gain_body_exp(world, actor, 20);
        let msg = "The humble sweeper chuckles as a boundless Nascent Soul aura ripples past you. Respecting your courtesy, they impart Dao insight (+35 soul EXP, +20 body EXP).".to_string();
        push_log_seen(world, &[actor, monster], msg.clone());
        Ok(msg)
    } else {
        world.entity_mut(monster).remove::<NeutralAi>().insert(HostileAi);
        let msg = "The sweeper's broom cracks with Nascent Soul thunder! The Disguised Old Monster unveils their true wrath!".to_string();
        push_log_seen(world, &[actor, monster], msg.clone());
        Ok(msg)
    }
}

/// Build the tranquil 24x18 Jade Spirit-Gourd pocket realm map.
fn build_spirit_gourd_map() -> TileMap {
    let (w, h) = (24i32, 18i32);
    let mut map = TileMap::new(w, h, Tile::Wall);
    for y in 1..(h - 1) {
        for x in 1..(w - 1) {
            map.set(GridPos::new(x, y), Tile::JadeFloor);
        }
    }
    // Tranquil central hot spring pool
    for y in 6..=9 {
        for x in 10..=13 {
            map.set(GridPos::new(x, y), Tile::HotSpring);
        }
    }
    map.set(GridPos::new(12, 14), Tile::StairsUp);
    map
}

/// Enter the pocket-dimension Jade Spirit Gourd, stashing the outer map into `ChaosState.gourd_return`.
pub fn enter_spirit_gourd(sim: &mut Simulation) -> Result<String, String> {
    ensure_chaos(sim.world_mut());
    if sim.world().resource::<ChaosState>().in_spirit_gourd {
        return exit_spirit_gourd(sim);
    }
    let player = sim.player().ok_or("No active protagonist.")?;
    let ppos = sim.player_pos().ok_or("No player position.")?;

    let travellers = collect_travellers(sim.world(), player);
    let snap = {
        let w = sim.world_mut();
        let mut staying: Vec<(u64, Entity)> = w
            .query::<(Entity, &StableId)>()
            .iter(w)
            .filter(|(e, _)| !travellers.contains(e))
            .map(|(e, s)| (s.0, e))
            .collect();
        staying.sort();
        let entities: Vec<EntitySave> = staying.iter().map(|(id, e)| save_entity(w, *id, *e)).collect();
        for (_, e) in staying {
            if w.get_entity(e).is_ok() {
                w.despawn(e);
            }
        }
        let map = w.resource::<TileMap>().clone();
        let explored = tileset_rows(&w.resource::<PlayerVision>().explored, &map);
        let surfaces = std::mem::take(&mut *w.resource_mut::<SurfaceMap>());
        GourdReturnSnapshot {
            biome: w.resource::<ActiveBiome>().0.clone(),
            zone_name: w.resource::<ZoneName>().0.clone(),
            map_ascii: map.to_ascii(),
            explored,
            dungeon: w.resource::<Dungeon>().clone(),
            player_pos: ppos,
            surfaces,
            entities,
        }
    };

    let gourd_map = build_spirit_gourd_map();
    let entry_pos = GridPos::new(12, 13);
    {
        let w = sim.world_mut();
        let saved_gourd = {
            let mut cs = w.resource_mut::<ChaosState>();
            cs.gourd_return = Some(snap);
            cs.in_spirit_gourd = true;
            cs.gourd_interior.clone()
        };
        w.insert_resource(gourd_map.clone());
        w.insert_resource(ActiveBiome("jade_cloud_terrace".to_string()));
        w.insert_resource(ZoneName("Jade Spirit-Gourd Realm".to_string()));
        w.insert_resource(SurfaceMap::default());
        w.resource_mut::<PlayerVision>().explored = crate::fov::TileSet::for_map(&gourd_map);
        if let Some(mut gp) = w.get_mut::<GridPos>(player) {
            *gp = entry_pos;
        }
        if let Some(saved) = saved_gourd.filter(|v| !v.is_empty()) {
            spawn_entities(w, &saved);
        } else {
            spawn_furniture(w, "spirit_herb_bed", Some("wood"), GridPos::new(5, 6), None, false, None);
            spawn_furniture(w, "spirit_herb_bed", Some("wood"), GridPos::new(5, 9), None, false, None);
            spawn_furniture(w, "spirit_koi_pond", Some("spirit_jade"), GridPos::new(18, 7), None, false, None);
            spawn_furniture(w, "relic_display_rack", Some("ironwood"), GridPos::new(18, 12), None, false, None);
            spawn_furniture(w, "wooden_chest", Some("wood"), GridPos::new(6, 13), None, false, None);
        }
        invalidate_all_viewsheds(w);
    }
    sim.refresh_vision();
    let msg = "Jade mist swirls around you. You step inside your 24x18 Spirit-Gourd pocket garden.".to_string();
    push_log(sim.world_mut(), msg.clone());
    Ok(msg)
}

/// Exit the Jade Spirit-Gourd pocket realm and restore the exact outer map snapshot.
pub fn exit_spirit_gourd(sim: &mut Simulation) -> Result<String, String> {
    ensure_chaos(sim.world_mut());
    let snap = {
        let mut cs = sim.world_mut().resource_mut::<ChaosState>();
        if !cs.in_spirit_gourd {
            return Err("You are not inside a Spirit-Gourd pocket realm.".to_string());
        }
        cs.in_spirit_gourd = false;
        cs.gourd_return.take()
    }
    .ok_or("No return snapshot exists for the Spirit-Gourd realm.")?;

    let player = sim.player().ok_or("No active protagonist.")?;
    let travellers = collect_travellers(sim.world(), player);
    let restored_map = TileMap::from_ascii(&snap.map_ascii.iter().map(String::as_str).collect::<Vec<_>>());
    {
        let w = sim.world_mut();
        let mut staying: Vec<(u64, Entity)> = w
            .query::<(Entity, &StableId)>()
            .iter(w)
            .filter(|(e, _)| !travellers.contains(e))
            .map(|(e, s)| (s.0, e))
            .collect();
        staying.sort();
        let saved_interior: Vec<EntitySave> = staying.iter().map(|(id, e)| save_entity(w, *id, *e)).collect();
        w.resource_mut::<ChaosState>().gourd_interior = Some(saved_interior);
        for (_, e) in staying {
            if w.get_entity(e).is_ok() {
                w.despawn(e);
            }
        }
        w.insert_resource(restored_map.clone());
        w.insert_resource(ActiveBiome(snap.biome));
        w.insert_resource(ZoneName(snap.zone_name));
        w.insert_resource(snap.dungeon);
        w.insert_resource(snap.surfaces);
        w.resource_mut::<PlayerVision>().explored = rows_to_tileset(&snap.explored, &restored_map);
        spawn_entities(w, &snap.entities);
        if let Some(mut gp) = w.get_mut::<GridPos>(player) {
            *gp = snap.player_pos;
        }
        invalidate_all_viewsheds(w);
    }
    sim.refresh_vision();
    let msg = "You drift out of the Spirit Gourd and return to the exact spot you left.".to_string();
    push_log(sim.world_mut(), msg.clone());
    Ok(msg)
}

fn collect_travellers(world: &World, player: Entity) -> BTreeSet<Entity> {
    let mut set = BTreeSet::from([player]);
    if let Some(inv) = world.get::<Inventory>(player) {
        set.extend(inv.items.iter().copied());
    }
    if let Some(body) = world.get::<Body>(player) {
        set.extend(body.equipped());
    }
    set
}

/// Decay harmony buff timer and remind the player if a rebellious Sword Spirit sulks.
pub fn tick_chaos(world: &mut World) {
    ensure_chaos(world);
    let tick = world.get_resource::<GameTime>().map_or(0, |t| t.ticks);
    let warn = {
        let mut cs = world.resource_mut::<ChaosState>();
        if cs.sword_spirit.harmony_buff_turns > 0 {
            cs.sword_spirit.harmony_buff_turns -= 1;
        }
        if tick > 0 && tick.is_multiple_of(25) && cs.sword_spirit.rebellious && cs.sword_spirit.jealousy >= 60 {
            Some(cs.sword_spirit.jealousy)
        } else {
            None
        }
    };
    if let Some(j) = warn {
        push_log(world, format!("Your jealous Sword Spirit hums ominously ({j}/100). Feed it 2 spirit stones to appease it."));
    }
    crate::goldmine::tick_phase21_goldmine(world);
}

/// Ensure next stable id exists helper (used by future extensions).
#[allow(dead_code)]
fn next_sid(world: &mut World) -> StableId {
    let mut n = world.resource_mut::<NextStableId>();
    n.0 += 1;
    StableId(n.0)
}

impl Simulation {
    /// Toggle stepping inside or out of the Jade Spirit-Gourd pocket realm.
    pub fn toggle_spirit_gourd(&mut self) -> Result<String, String> {
        enter_spirit_gourd(self)
    }
}
