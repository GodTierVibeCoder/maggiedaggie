//! M5 Cultivation Crafts & Treasures:
//! - Alchemy (cauldrons, special flames, pill toxicity, rolled quality & grade boost)
//! - Forging, +1..+9 Refinement, Enchantments, Sockets, Blood-Binding & Artifact Spirits
//! - Storage pouches/rings, Deployable Formations, Herb Farming, Beast Taming, Puppetry

use crate::components::*;
use crate::content::{ContentRegistry, CraftDiscipline, EnchantmentDef, FormationKind, QualityDef, RecipeDef};
use serde::{Deserialize, Serialize};
use crate::events::{EventQueue, SimEvent};
use crate::grid::{Direction, GridPos, TileMap};
use crate::social::{Bond, Memory, SocialGraph};
use crate::surfaces::{SurfaceKind, SurfaceMap};
use crate::systems::{CurrentActor, GameTime, TurnOutcome, capitalize, label, push_log, push_log_seen};
use bevy_ecs::prelude::*;

pub const MATURE_CROP_GROWTH: u8 = 10;

/// Recipes in deterministic sorted order matching `Craft(idx)`.
pub fn sorted_recipes(reg: &ContentRegistry) -> Vec<&RecipeDef> {
    reg.recipes.values().collect()
}

/// Enchantments in deterministic sorted order matching `InscribeItem(_, idx)`.
pub fn sorted_enchantments(reg: &ContentRegistry) -> Vec<&EnchantmentDef> {
    reg.enchantments.values().collect()
}

fn alloc_stable_id(world: &mut World) -> StableId {
    let mut n = world.resource_mut::<crate::sim::NextStableId>();
    n.0 += 1;
    StableId(n.0)
}

pub fn count_inventory_item(world: &World, actor: Entity, item_id: &str) -> u32 {
    let bag = world
        .get::<Inventory>(actor)
        .map(|inv| {
            inv.items
                .iter()
                .filter(|e| {
                    world.get::<ItemKind>(**e).is_some_and(|k| k.0 == item_id)
                        && !crate::storage_stacking::item_locked(world, **e)
                })
                .count() as u32
        })
        .unwrap_or(0);
    let pouch = CurrencyKind::from_item_id(item_id)
        .and_then(|ck| world.get::<Wallet>(actor).map(|w| w.count(ck).min(u32::MAX as u64) as u32))
        .unwrap_or(0);
    bag.saturating_add(pouch)
}

/// Unlocked, untrapped storage chests within Chebyshev 2 that belong to the player (or are unowned).
/// Never exposes locked chests or chests owned by other factions so crafting can never steal.
pub fn eligible_nearby_craft_chests(world: &World, actor: Entity) -> Vec<Entity> {
    if world.get::<DirectPlayerControl>(actor).is_none() {
        return Vec::new();
    }
    let Some(apos) = world.get::<GridPos>(actor).copied() else {
        return Vec::new();
    };
    let Some(reg) = world.get_resource::<ContentRegistry>() else {
        return Vec::new();
    };
    let actor_fac = world.get::<Faction>(actor).map(|f| f.0.as_str());
    let mut chests: Vec<(u64, Entity)> = Vec::new();
    for er in world.iter_entities() {
        let Some(pos) = er.get::<GridPos>().copied() else {
            continue;
        };
        if pos.chebyshev(apos) > 2 {
            continue;
        }
        let Some(pf) = er.get::<PlacedFurniture>() else {
            continue;
        };
        if pf.locked || (pf.trap_armed && pf.trap.is_some()) {
            continue;
        }
        if !reg
            .furniture
            .get(&pf.def_id)
            .is_some_and(|d| d.category == crate::content::FurnitureCategory::Storage)
        {
            continue;
        }
        let owner_ok = match pf.owner_faction.as_deref() {
            None => true,
            Some("player") | Some("player_sect") => true,
            Some(fac) => actor_fac == Some(fac),
        };
        if !owner_ok || er.get::<Inventory>().is_none() {
            continue;
        }
        let sid = er.get::<StableId>().map_or_else(|| er.id().to_bits(), |s| s.0);
        chests.push((sid, er.id()));
    }
    chests.sort_by_key(|(sid, _)| *sid);
    chests.into_iter().map(|(_, e)| e).collect()
}

/// Count usable crafting materials as `(pack_count, nearby_chest_count)`.
pub fn count_craft_material(world: &World, actor: Entity, item_id: &str) -> (u32, u32) {
    let pack = count_inventory_item(world, actor, item_id);
    let mut chest = 0u32;
    let ck = CurrencyKind::from_item_id(item_id);
    for ce in eligible_nearby_craft_chests(world, actor) {
        if let Some(inv) = world.get::<Inventory>(ce) {
            let n = inv
                .items
                .iter()
                .filter(|e| {
                    world.get::<ItemKind>(**e).is_some_and(|k| k.0 == item_id)
                        && !crate::storage_stacking::item_locked(world, **e)
                })
                .count() as u32;
            chest = chest.saturating_add(n);
        }
        if let Some(c) = ck
            && let Some(w) = world.get::<Wallet>(ce)
        {
            chest = chest.saturating_add(w.count(c).min(u32::MAX as u64) as u32);
        }
    }
    (pack, chest)
}

/// Consume crafting materials from loose pack first, then eligible nearby storage chests.
pub fn consume_craft_materials(world: &mut World, actor: Entity, item_id: &str, count: u32) {
    let from_pack = count.min(count_inventory_item(world, actor, item_id));
    if from_pack > 0 {
        consume_inventory_items(world, actor, item_id, from_pack);
    }
    let mut rem = count.saturating_sub(from_pack);
    if rem == 0 {
        return;
    }
    let ck = CurrencyKind::from_item_id(item_id);
    for ce in eligible_nearby_craft_chests(world, actor) {
        if rem == 0 {
            break;
        }
        let removed: Vec<Entity> = world
            .get::<Inventory>(ce)
            .map(|inv| {
                inv.items
                    .iter()
                    .copied()
                    .filter(|e| {
                        world.get::<ItemKind>(*e).is_some_and(|k| k.0 == item_id)
                            && !crate::storage_stacking::item_locked(world, *e)
                    })
                    .take(rem as usize)
                    .collect()
            })
            .unwrap_or_default();
        let take_n = removed.len() as u32;
        if take_n > 0 {
            if let Some(mut inv) = world.get_mut::<Inventory>(ce) {
                inv.items.retain(|e| !removed.contains(e));
            }
            for e in removed {
                if let Ok(ent) = world.get_entity_mut(e) {
                    ent.despawn();
                }
            }
            rem = rem.saturating_sub(take_n);
        }
        if rem > 0
            && let Some(c) = ck
            && let Some(mut w) = world.get_mut::<Wallet>(ce)
        {
            let avail = w.count(c).min(rem as u64) as u32;
            if avail > 0 {
                w.spend(c, avail);
                rem = rem.saturating_sub(avail);
            }
        }
    }
}

pub(crate) fn consume_inventory_items(world: &mut World, actor: Entity, item_id: &str, count: u32) {
    let removed: Vec<Entity> = world
        .get::<Inventory>(actor)
        .map(|inv| {
            inv.items
                .iter()
                .copied()
                .filter(|e| {
                    world.get::<ItemKind>(*e).is_some_and(|k| k.0 == item_id)
                        && !crate::storage_stacking::item_locked(world, *e)
                })
                .take(count as usize)
                .collect()
        })
        .unwrap_or_default();
    let rem = count.saturating_sub(removed.len() as u32);
    if let Some(mut inv) = world.get_mut::<Inventory>(actor) {
        inv.items.retain(|e| !removed.contains(e));
    }
    for e in removed {
        if let Ok(ent) = world.get_entity_mut(e) {
            ent.despawn();
        }
    }
    if rem > 0
        && let Some(ck) = CurrencyKind::from_item_id(item_id)
        && let Some(mut w) = world.get_mut::<Wallet>(actor)
    {
        w.spend(ck, rem);
    }
}

pub(crate) fn spawn_crafted_item(world: &mut World, actor: Entity, item_id: &str, bonus_score: i32) -> Option<String> {
    spawn_crafted_item_opts(world, actor, item_id, bonus_score, None, None)
}

pub(crate) fn spawn_crafted_item_opts(
    world: &mut World,
    actor: Entity,
    item_id: &str,
    bonus_score: i32,
    material_id: Option<&str>,
    furniture_def: Option<&str>,
) -> Option<String> {
    let reg = world.resource::<ContentRegistry>().clone();
    let def = reg.items.get(item_id)?.clone();
    let id = alloc_stable_id(world);
    let hardness = material_id.and_then(|m| reg.materials.get(m)).map_or(100, |m| m.hardness);
    let instance = {
        let mut grade = reg.grade_of(&def).cloned();
        let mut qualities: Vec<&QualityDef> = reg.qualities.values().collect();
        qualities.sort_by_key(|q| q.order);
        let mut quality = if qualities.is_empty() {
            None
        } else {
            let mut q_idx = qualities.iter().position(|q| q.standard).unwrap_or(0);
            if bonus_score >= 15 && q_idx + 1 < qualities.len() {
                q_idx += 1;
            }
            if bonus_score >= 35 && q_idx + 1 < qualities.len() {
                q_idx += 1;
            }
            Some(qualities[q_idx].clone())
        };
        if bonus_score >= 35
            && let Some(cur_g) = &grade
        {
            let mut all_g: Vec<_> = reg.grades.values().collect();
            all_g.sort_by_key(|g| g.order);
            if let Some(pos) = all_g.iter().position(|g| g.id == cur_g.id)
                && pos + 1 < all_g.len()
                && cur_g.order <= 1
            {
                grade = Some(all_g[pos + 1].clone());
            }
        }
        let rng_sub = if bonus_score >= 25 { 2 } else if bonus_score >= 10 { 1 } else { 0 };
        let q_mut = quality.take();
        let actor_name = label(world, actor).0;
        let (yr, era_name) = world
            .get_resource::<crate::world_sim::WorldState>()
            .map_or_else(
                || (1, "Age of Dawning Meridians".to_string()),
                |ws| (ws.history.current_year, ws.history.active_era_name().to_string()),
            );
        grade.zip(q_mut).map(|(g, q)| {
            let sub = rng_sub.min(g.sub_grades.len().saturating_sub(1) as u8);
            let durability = def.durability.map(|base| {
                let max = ((base as u64 * q.durability_percent as u64 * hardness.max(40) as u64) / 10_000).max(1) as u32;
                Durability { current: max, max }
            });
            let history = (g.order >= 1 || bonus_score >= 15).then(|| crate::world_history::ItemHistory {
                artifact_title: None,
                creator: actor_name.clone(),
                forged_year: yr,
                era_name: era_name.clone(),
                past_owners: vec![actor_name.clone()],
                notable_kills: Vec::new(),
                provenance_events: vec![format!("Yr {yr} ({era_name}): Tempered into {} grade by {actor_name}.", g.name)],
            });
            ItemInstance {
                grade: g.id,
                sub_grade: sub,
                quality: q.id,
                durability,
                refinement: 0,
                enchantments: Vec::new(),
                sockets: Vec::new(),
                bound_to: None,
                spirit_id: None,
                last_spirit_commune_tick: None,
                organ: None,
                inscribed_art: None,
                ring_soul: None,
                history,
                material_id: material_id.map(str::to_string),
                furniture_def: furniture_def.map(str::to_string),
                locked: false,
                container_sid: None,
                unappraised: false,
                stolen_from: None,
                counterfeit: false,
                counterfeit_exposed: false,
                cracked: false,
                nether_glazed: false,
                mirage_expires_day: None,
                curio: None,
            }
        })
    };
    let disp = if let Some(fdef_id) = furniture_def {
        let fname = reg.furniture.get(fdef_id).map_or(fdef_id, |f| f.name.as_str());
        if let Some(mat_id) = material_id {
            let mname = reg.materials.get(mat_id).map_or(mat_id, |m| m.name.as_str());
            format!("{mname} {fname} Kit")
        } else {
            format!("{fname} Kit")
        }
    } else if let Some(mat_id) = material_id {
        let mname = reg.materials.get(mat_id).map_or(mat_id, |m| m.name.as_str());
        format!("{mname} {}", def.name)
    } else {
        def.name.clone()
    };
    let mut e = world.spawn((
        id,
        ItemKind(def.id.clone()),
        DisplayName(disp),
        Appearance { glyph: def.glyph, palette_index: def.palette_index.0, sprite: def.sprite.clone() },
    ));
    if let Some(inst) = instance {
        e.insert(inst);
    }
    if let Some(charges) = def.charges {
        e.insert(Charges(charges));
    }
    let item_e = e.id();
    if let Some(mut inv) = world.get_mut::<Inventory>(actor) {
        inv.items.push(item_e);
    }
    Some(crate::items::display_name(world, item_e))
}

/// System: resolve crafting, refining, enchantment, socketing, blood-binding, farming & formation intents.
pub fn resolve_craft_intent(world: &mut World) {
    let Some(actor) = world.resource::<CurrentActor>().0 else { return };
    let Some(action) = world.get::<Intent>(actor).and_then(|i| i.0) else { return };
    if !action.is_craft_action() {
        return;
    }
    if let Some(mut intent) = world.get_mut::<Intent>(actor) {
        intent.0 = None;
    }
    let is_player = world.get::<DirectPlayerControl>(actor).is_some();
    let result = match action {
        Action::Craft(idx) => craft_recipe(world, actor, idx),
        Action::RefineItem(item) => refine_item(world, actor, item),
        Action::InscribeItem(item, enc_idx) => inscribe_item(world, actor, item, enc_idx),
        Action::SocketItem(item, gem) => socket_item(world, actor, item, gem),
        Action::BloodBind(item) => blood_bind(world, actor, item),
        Action::CommuneSpirit(item) => commune_spirit(world, actor, item),
        Action::HarvestCrop(crop) => harvest_crop(world, actor, crop),
        Action::UseTeleportArray => use_teleport_array(world, actor),
        _ => unreachable!("filtered by is_craft_action"),
    };
    match result {
        Ok(()) => world.resource_mut::<TurnOutcome>().spent = true,
        Err(message) => {
            if is_player {
                push_log(world, message);
            }
        }
    }
}

fn craft_recipe(world: &mut World, actor: Entity, idx: u16) -> Result<(), String> {
    let recipe = {
        let reg = world.resource::<ContentRegistry>();
        sorted_recipes(reg).get(idx as usize).copied().cloned().ok_or("Unknown recipe.")?
    };
    if let Some(min) = &recipe.min_realm {
        let reg = world.resource::<ContentRegistry>();
        let actor_ord = world.get::<Cultivation>(actor).and_then(|c| reg.realms.get(&c.realm)).map_or(0, |r| r.order);
        let need_ord = reg.realms.get(min).map_or(0, |r| r.order);
        if actor_ord < need_ord {
            let rname = reg.realms.get(min).map_or(min.as_str(), |r| r.name.as_str());
            return Err(format!("{} requires {rname}.", recipe.name));
        }
    }
    let mut station_bonus = 0i32;
    if let Some(st) = &recipe.station {
        let (ok, sbonus, fee, label) = find_crafting_station(world, actor, st);
        if !ok {
            return Err(format!("You need a {label} nearby or in your bag."));
        }
        station_bonus = sbonus;
        if fee > 0 {
            let paid = world.get_mut::<Wallet>(actor).is_some_and(|mut w| w.pay_copper_value(fee));
            if !paid {
                return Err(format!("Public {label} usage fee requires {fee} copper cash."));
            }
        }
    }
    for inp in &recipe.inputs {
        let (pack, chest) = count_craft_material(world, actor, &inp.item);
        if pack.saturating_add(chest) < inp.count {
            let iname = world.resource::<ContentRegistry>().items.get(&inp.item).map_or(inp.item.as_str(), |d| d.name.as_str());
            return Err(format!("Missing ingredients: need {}x {iname}.", inp.count));
        }
    }

    let inherited_mat = if recipe.inherit_material {
        detect_inherited_material(world, actor, recipe.inputs.first().map(|i| i.item.as_str()))
    } else {
        None
    };

    // Check bonus from station + special flame + Soul/Dao/Skill comprehension + Sealing siphon before consuming inputs.
    let mut bonus = world.get::<ThreePaths>(actor).map_or(0, |p| p.soul_stage as i32 * 5)
        + crate::skills::skill_level(world, actor, crate::skills::SkillId::FurnaceTamer) as i32 * 3
        + crate::skills::skill_level(world, actor, crate::skills::SkillId::SpiritForging) as i32 * 2
        + crate::sealing::siphon_bonus_at(world, actor)
        + station_bonus;
    if let Some(fl) = &recipe.special_flame
        && count_inventory_item(world, actor, fl) > 0
        && let Some(def) = world.resource::<ContentRegistry>().items.get(fl)
    {
        bonus += def.furnace_bonus;
    }
    if let Some(apos) = world.get::<GridPos>(actor).copied() {
        let fs = crate::dongfu::evaluate_feng_shui(world, apos);
        match recipe.discipline {
            CraftDiscipline::Alchemy => {
                bonus += fs.alchemy_bonus;
                if fs.scorching_wood_clash && world.resource_mut::<crate::rng::SimRng>().chance(25) {
                    world
                        .resource_mut::<SurfaceMap>()
                        .0
                        .insert(apos, crate::surfaces::SurfaceCell { kind: SurfaceKind::Fire, ttl: Some(4) });
                    push_log_seen(
                        world,
                        &[actor],
                        "Scorching Wood Feng Shui clash! Furnace sparks ignite timber smoke around you!",
                    );
                }
            }
            CraftDiscipline::Forging if fs.molten_slag_clash => {
                bonus -= 8;
            }
            _ => {}
        }
    }

    for inp in &recipe.inputs {
        consume_craft_materials(world, actor, &inp.item, inp.count);
    }

    let is_sentient_pill_craft = recipe.discipline == CraftDiscipline::Alchemy
        && ((recipe.min_realm.is_some() && bonus >= 45) || recipe.output == "crimson_core_elixir");
    if is_sentient_pill_craft {
        crate::skills::practice(world, actor, crate::skills::SkillId::FurnaceTamer, 2);
        crate::cultivation::gain_soul_exp(world, actor, 8);
        if crate::mishaps::maybe_spawn_sentient_pill_on_alchemy(world, actor, &recipe.output).is_some() {
            return Ok(());
        }
    }

    let count = recipe.output_count.unwrap_or(1).max(1);
    let mut crafted_name = recipe.name.clone();
    for _ in 0..count {
        if let Some(n) = spawn_crafted_item_opts(
            world,
            actor,
            &recipe.output,
            bonus,
            inherited_mat.as_deref(),
            recipe.furniture_output.as_deref(),
        ) {
            crafted_name = n;
        }
    }
    match recipe.discipline {
        CraftDiscipline::Alchemy => {
            crate::cultivation::gain_soul_exp(world, actor, 6);
            crate::skills::practice(world, actor, crate::skills::SkillId::FurnaceTamer, 1);
            if world.get::<DirectPlayerControl>(actor).is_some() {
                crate::tutorial::mark_milestone(world, crate::tutorial::MS_CAULDRON_BREWED);
            }
        }
        CraftDiscipline::Talisman => {
            crate::cultivation::gain_soul_exp(world, actor, 6);
            crate::skills::practice(world, actor, crate::skills::SkillId::TalismanInscription, 2);
        }
        CraftDiscipline::Forging => {
            crate::cultivation::gain_body_exp(world, actor, 4);
            crate::skills::practice(world, actor, crate::skills::SkillId::SpiritForging, 2);
        }
        CraftDiscipline::Puppetry => {
            crate::cultivation::gain_body_exp(world, actor, 4);
            crate::skills::practice(world, actor, crate::skills::SkillId::FurnaceTamer, 1);
        }
        CraftDiscipline::Carpentry | CraftDiscipline::Masonry | CraftDiscipline::Tailoring => {
            crate::cultivation::gain_body_exp(world, actor, 4);
            crate::skills::practice(world, actor, crate::skills::SkillId::SpiritForging, 1);
        }
        CraftDiscipline::Cooking => {
            crate::cultivation::gain_soul_exp(world, actor, 4);
            crate::skills::practice(world, actor, crate::skills::SkillId::Cooking, 3);
            crate::skills::practice(world, actor, crate::skills::SkillId::FurnaceTamer, 1);
            let cook_lv = crate::skills::skill_level(world, actor, crate::skills::SkillId::Cooking);
            let cook_pwr = crate::skills::effective_skill_power(cook_lv);
            if world.resource_mut::<crate::rng::SimRng>().chance((cook_pwr * 2).min(40) as u32) {
                let _ = spawn_crafted_item(world, actor, &recipe.output, bonus + cook_pwr);
                push_log_seen(world, &[actor], "A deft flick of the wok yields an extra serving!".to_string());
            }
        }
    }
    let (who, is_player) = label(world, actor);
    let verb = if is_player { "craft" } else { "crafts" };
    push_log_seen(world, &[actor], format!("{} {verb} a {crafted_name}!", capitalize(&who)));
    Ok(())
}

pub fn find_crafting_station(world: &mut World, actor: Entity, st: &str) -> (bool, i32, u64, String) {
    let reg = world.resource::<ContentRegistry>().clone();
    let def_label = reg
        .items
        .get(st)
        .map(|d| d.name.as_str())
        .or_else(|| reg.furniture.get(st).map(|f| f.name.as_str()))
        .or_else(|| {
            reg.furniture
                .values()
                .find(|f| f.station_tag.as_deref() == Some(st))
                .map(|f| f.name.as_str())
        })
        .unwrap_or(st)
        .to_string();

    if actor != Entity::PLACEHOLDER && count_inventory_item(world, actor, st) > 0 {
        let fb = reg.items.get(st).map_or(0, |d| d.furnace_bonus);
        return (true, fb, 0, def_label);
    }

    let actor_pos = (actor != Entity::PLACEHOLDER)
        .then(|| world.get::<GridPos>(actor).copied())
        .flatten();
    if let Some(apos) = actor_pos {
        let mut ground_q = world.query::<(&GridPos, &ItemKind)>();
        if ground_q.iter(world).any(|(gp, k)| k.0 == st && gp.chebyshev(apos) <= 2) {
            let fb = reg.items.get(st).map_or(0, |d| d.furnace_bonus);
            return (true, fb, 0, def_label);
        }
        if (st == "pill_furnace" || st == "bronze_pill_furnace")
            && crate::dongfu::has_built_station_near(world, apos, BuildKind::PillFurnace)
        {
            return (true, 15, 0, def_label);
        }
        if (st == "forge_anvil" || st == "smithing_anvil")
            && crate::dongfu::has_built_station_near(world, apos, BuildKind::ForgeAnvil)
        {
            return (true, 15, 0, def_label);
        }
        let actor_fac = world.get::<Faction>(actor).map(|f| f.0.clone());
        let mut furn_q = world.query::<(&GridPos, &PlacedFurniture)>();
        let mut best: Option<(i32, u64, String)> = None;
        for (gp, pf) in furn_q.iter(world) {
            if gp.chebyshev(apos) > 2 {
                continue;
            }
            let fdef = reg.furniture.get(&pf.def_id);
            let matches = pf.def_id == st || fdef.and_then(|d| d.station_tag.as_deref()) == Some(st);
            if !matches {
                continue;
            }
            let base_b = if st == "bronze_pill_furnace" || pf.def_id == "alchemy_tripod" { 15 } else { 10 };
            let mat_h = reg.materials.get(&pf.material).map_or(100, |m| m.hardness);
            let b = base_b + (mat_h - 100).max(0) / 20;
            let same_fac = actor_fac.as_deref().is_some_and(|af| pf.owner_faction.as_deref() == Some(af));
            let fee = if pf.owner_faction.is_some() && !same_fac { pf.fee_copper } else { 0 };
            let lbl = fdef.map_or_else(|| def_label.clone(), |d| d.name.clone());
            if best.as_ref().is_none_or(|cur| fee < cur.1 || (fee == cur.1 && b > cur.0)) {
                best = Some((b, fee, lbl));
            }
        }
        if let Some((b, fee, lbl)) = best {
            return (true, b, fee, lbl);
        }
    }
    (false, 0, 0, def_label)
}

fn detect_inherited_material(world: &World, actor: Entity, first_input: Option<&str>) -> Option<String> {
    let target = first_input?;
    if let Some(inv) = world.get::<Inventory>(actor) {
        for &ie in &inv.items {
            if world.get::<ItemKind>(ie).is_some_and(|k| k.0 == target)
                && let Some(mat) = world.get::<ItemInstance>(ie).and_then(|i| i.material_id.as_ref())
            {
                return Some(mat.clone());
            }
        }
    }
    for ce in eligible_nearby_craft_chests(world, actor) {
        if let Some(inv) = world.get::<Inventory>(ce) {
            for &ie in &inv.items {
                if !crate::storage_stacking::item_locked(world, ie)
                    && world.get::<ItemKind>(ie).is_some_and(|k| k.0 == target)
                    && let Some(mat) = world.get::<ItemInstance>(ie).and_then(|i| i.material_id.as_ref())
                {
                    return Some(mat.clone());
                }
            }
        }
    }
    let fallback = match target {
        "raw_timber_log" | "timber_plank" => "wood",
        "raw_bamboo_culm" => "bamboo",
        "raw_stone_chunk" | "cut_stone_block" => "stone",
        "spirit_iron_ore" | "metal_ingot" => "iron",
        "raw_spirit_silk" | "cloth_bolt" => "spirit_silk",
        "raw_jade_boulder" | "polished_jade_slab" => "spirit_jade",
        "dried_spirit_herb" => "spirit_fungus",
        _ => return None,
    };
    Some(fallback.to_string())
}

pub const SPIRIT_COMMUNE_COOLDOWN_TICKS: u64 = 40;

pub fn format_enchantment_summary(e: &EnchantmentDef) -> String {
    let mut parts: Vec<String> = Vec::new();
    if e.bonus_damage != 0 { parts.push(format!("{:+} dmg", e.bonus_damage)); }
    if e.bonus_armor != 0 { parts.push(format!("{:+} arm", e.bonus_armor)); }
    if e.hp_pct != 0 { parts.push(format!("{:+}% HP", e.hp_pct)); }
    if e.qi_pct != 0 { parts.push(format!("{:+}% Qi", e.qi_pct)); }
    if e.speed_bonus != 0 { parts.push(format!("{:+} Spd", e.speed_bonus)); }
    if e.accuracy_bonus != 0 { parts.push(format!("{:+} Acc", e.accuracy_bonus)); }
    if e.crit_chance != 0 { parts.push(format!("{:+}% Crit", e.crit_chance)); }
    if e.lifesteal_pct != 0 { parts.push(format!("{:+}% LS", e.lifesteal_pct)); }
    if e.qi_on_hit != 0 { parts.push(format!("{:+} Qi/hit", e.qi_on_hit)); }
    if e.armor_rend_pct != 0 { parts.push(format!("{:+}% Rend", e.armor_rend_pct)); }
    if e.tribulation_ward != 0 { parts.push(format!("{:+}% Ward", e.tribulation_ward)); }
    if e.weiya_pierce { parts.push("Weiya Pierce".to_string()); }
    if let Some(pid) = e.passive_id.as_deref() {
        let lbl = crate::gear::passive_label(pid);
        if !lbl.is_empty() { parts.push(lbl.to_string()); }
    }
    if e.resonance_pct != 0 { parts.push(format!("{:+}% Res", e.resonance_pct)); }
    parts.join(", ")
}

fn actor_holds_item(world: &World, actor: Entity, item: Entity) -> bool {
    world.get::<Inventory>(actor).is_some_and(|i| i.items.contains(&item))
        || world.get::<Body>(actor).and_then(|b| b.part_holding(item)).is_some()
}

pub fn has_nearby_forge_station(world: &mut World, actor: Entity) -> bool {
    find_crafting_station(world, actor, "smithing_anvil").0
        || find_crafting_station(world, actor, "inscription_desk").0
}

fn push_craft_vfx(world: &mut World, actor: Entity, motif: &str, color_slot: u8, floating: Option<&str>) {
    let Some(pos) = world.get::<GridPos>(actor).copied() else { return };
    if let Some(mut pq) = world.get_resource_mut::<crate::scene_popups::ScenePopupQueue>() {
        pq.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
            cx: pos.x,
            cy: pos.y,
            cells: vec![(pos.x, pos.y)],
            motif: motif.to_string(),
            color_slot,
            shockwave: false,
        });
        if let Some(txt) = floating {
            pq.push_floating(pos, txt.to_string(), "qi");
        }
    }
}

fn consume_refinement_catalyst(world: &mut World, actor: Entity) -> bool {
    // Prefer low-grade spirit_stone (bag, pouch, then nearby chests) before crafting ore or mid stones.
    for id in ["spirit_stone", "spirit_iron_ore", "mid_spirit_stone"] {
        let (pack, chest) = count_craft_material(world, actor, id);
        if pack.saturating_add(chest) > 0 {
            consume_craft_materials(world, actor, id, 1);
            return true;
        }
    }
    false
}

fn refine_item(world: &mut World, actor: Entity, item: Entity) -> Result<(), String> {
    if !actor_holds_item(world, actor, item) {
        return Err("You don't hold that item.".to_string());
    }
    let cur = world.get::<ItemInstance>(item).map(|i| i.refinement).ok_or("That item cannot be refined.")?;
    if cur >= 9 {
        return Err("That treasure is already refined to +9.".to_string());
    }
    if !consume_refinement_catalyst(world, actor) {
        return Err("Need a low/mid spirit stone or spirit-iron ore to refine.".to_string());
    }
    let actor_name = label(world, actor).0;
    let (yr, era_name) = world
        .get_resource::<crate::world_sim::WorldState>()
        .map_or_else(
            || (1, "Age of Dawning Meridians".to_string()),
            |ws| (ws.history.current_year, ws.history.active_era_name().to_string()),
        );
    let mut cleared_stolen = false;
    if let Some(mut inst) = world.get_mut::<ItemInstance>(item) {
        inst.refinement += 1;
        if inst.stolen_from.take().is_some() {
            cleared_stolen = true;
        }
        let new_ref = inst.refinement;
        if new_ref >= 3 {
            let h = inst.history.get_or_insert_with(|| crate::world_history::ItemHistory {
                artifact_title: None,
                creator: actor_name.clone(),
                forged_year: yr,
                era_name: era_name.clone(),
                past_owners: vec![actor_name.clone()],
                notable_kills: Vec::new(),
                provenance_events: Vec::new(),
            });
            h.provenance_events.push(format!("Yr {yr}: Refined to +{new_ref} by {actor_name}."));
        }
    }
    crate::cultivation::gain_soul_exp(world, actor, 5);
    crate::skills::practice(world, actor, crate::skills::SkillId::FurnaceTamer, 1);
    crate::cultivation::recompute_stats(world, actor);
    push_craft_vfx(world, actor, "forge_spark", 29, None);
    let name = crate::items::display_name(world, item);
    let extra = if cleared_stolen {
        " (Forge heat burns off old guild marks, [STOLEN] cleared!)"
    } else {
        ""
    };
    push_log_seen(world, &[actor], format!("Qi hammers impurities free: {name}!{extra}"));
    Ok(())
}

fn inscribe_item(world: &mut World, actor: Entity, item: Entity, enc_idx: u16) -> Result<(), String> {
    if !actor_holds_item(world, actor, item) {
        return Err("You don't hold that item.".to_string());
    }
    let enc = {
        let reg = world.resource::<ContentRegistry>();
        sorted_enchantments(reg).get(enc_idx as usize).copied().cloned().ok_or("Unknown inscription.")?
    };
    let inst = world.get::<ItemInstance>(item).ok_or("Cannot inscribe that item.")?;
    if inst.enchantments.contains(&enc.id) {
        return Err(format!("It already bears the {}.", enc.name));
    }
    if inst.enchantments.len() >= 2 {
        return Err("An item can hold at most two inscriptions.".to_string());
    }
    let (pack, chest) = count_craft_material(world, actor, &enc.catalyst);
    if pack.saturating_add(chest) == 0 {
        let cname = world.resource::<ContentRegistry>().items.get(&enc.catalyst).map_or(enc.catalyst.as_str(), |d| d.name.as_str());
        return Err(format!("Inscribing {} requires a {cname}.", enc.name));
    }
    consume_craft_materials(world, actor, &enc.catalyst, 1);
    let actor_name = label(world, actor).0;
    let (yr, era_name) = world
        .get_resource::<crate::world_sim::WorldState>()
        .map_or_else(
            || (1, "Age of Dawning Meridians".to_string()),
            |ws| (ws.history.current_year, ws.history.active_era_name().to_string()),
        );
    if let Some(mut inst) = world.get_mut::<ItemInstance>(item) {
        inst.enchantments.push(enc.id.clone());
        if inst.refinement >= 2 || !inst.enchantments.is_empty() {
            let h = inst.history.get_or_insert_with(|| crate::world_history::ItemHistory {
                artifact_title: None,
                creator: actor_name.clone(),
                forged_year: yr,
                era_name: era_name.clone(),
                past_owners: vec![actor_name.clone()],
                notable_kills: Vec::new(),
                provenance_events: Vec::new(),
            });
            h.provenance_events.push(format!("Yr {yr}: Inscribed with {} by {actor_name}.", enc.name));
        }
    }
    crate::cultivation::gain_soul_exp(world, actor, 6);
    crate::skills::practice(world, actor, crate::skills::SkillId::TalismanInscription, 2);
    crate::cultivation::recompute_stats(world, actor);
    push_craft_vfx(world, actor, "ink_seal", 29, Some("INSCRIBED!"));
    let name = crate::items::display_name(world, item);
    push_log_seen(world, &[actor], format!("Runes flare across the metal, {} is complete ({name})!", enc.name));
    Ok(())
}

fn socket_item(world: &mut World, actor: Entity, item: Entity, gem: Entity) -> Result<(), String> {
    if item == gem {
        return Err("Choose a weapon/armor piece and a gem or beast core.".to_string());
    }
    if !actor_holds_item(world, actor, item) {
        return Err("You don't hold that item.".to_string());
    }
    let inst = world.get::<ItemInstance>(item).ok_or("That item has no socket setting.")?;
    if inst.sockets.len() >= 2 {
        return Err("Both spirit sockets on that treasure are already filled.".to_string());
    }
    let gem_kind = world.get::<ItemKind>(gem).map(|k| k.0.clone()).ok_or("Invalid gem.")?;
    let socketable = world
        .resource::<ContentRegistry>()
        .items
        .get(&gem_kind)
        .is_some_and(|d| d.socket_bonus_damage > 0 || d.socket_bonus_armor > 0 || d.socket_resonance_pct > 0);
    if !socketable {
        return Err("Only spirit stones or beast cores can be socketed.".to_string());
    }
    if !world.get::<Inventory>(actor).is_some_and(|i| i.items.contains(&gem)) {
        return Err("Carry the stone or core in your bag first.".to_string());
    }
    if let Some(mut inv) = world.get_mut::<Inventory>(actor) {
        inv.items.retain(|e| *e != gem);
    }
    if let Ok(ent) = world.get_entity_mut(gem) {
        ent.despawn();
    }
    if let Some(mut inst) = world.get_mut::<ItemInstance>(item) {
        inst.sockets.push(gem_kind);
    }
    crate::skills::practice(world, actor, crate::skills::SkillId::FurnaceTamer, 1);
    crate::cultivation::recompute_stats(world, actor);
    push_craft_vfx(world, actor, "jade_spark", 22, None);
    let name = crate::items::display_name(world, item);
    push_log_seen(world, &[actor], format!("You seat the core cleanly into its setting ({name})!"));
    Ok(())
}

fn blood_bind(world: &mut World, actor: Entity, item: Entity) -> Result<(), String> {
    if !actor_holds_item(world, actor, item) {
        return Err("You don't hold that item.".to_string());
    }
    let actor_id = world.get::<StableId>(actor).copied().ok_or("You lack a spirit signature.")?;
    let hp = world.get::<Health>(actor).map_or(0, |h| h.current);
    if hp <= 4 {
        return Err("You are too weak to spare 4 HP for blood-refinement.".to_string());
    }
    let (already_bound, can_awaken, cur_spirit) = {
        let inst = world.get::<ItemInstance>(item).ok_or("That item cannot be blood-refined.")?;
        (inst.bound_to == Some(actor_id.0), inst.grade != "mortal" || inst.refinement >= 4, inst.spirit_id)
    };
    if already_bound && cur_spirit.is_some() {
        return Err("This treasure is already blood-bound with its awakened spirit.".to_string());
    }
    if already_bound && !can_awaken {
        return Err("This item is already blood-bound. Refine it to +4+ to awaken an Artifact Spirit.".to_string());
    }
    if let Some(mut h) = world.get_mut::<Health>(actor) {
        h.current -= 4;
    }
    let actor_name = label(world, actor).0;
    let (yr, era_name) = world
        .get_resource::<crate::world_sim::WorldState>()
        .map_or_else(
            || (1, "Age of Dawning Meridians".to_string()),
            |ws| (ws.history.current_year, ws.history.active_era_name().to_string()),
        );
    if let Some(mut inst) = world.get_mut::<ItemInstance>(item) {
        inst.bound_to = Some(actor_id.0);
        let h = inst.history.get_or_insert_with(|| crate::world_history::ItemHistory {
            artifact_title: None,
            creator: actor_name.clone(),
            forged_year: yr,
            era_name: era_name.clone(),
            past_owners: vec![actor_name.clone()],
            notable_kills: Vec::new(),
            provenance_events: Vec::new(),
        });
        h.provenance_events.push(format!("Yr {yr}: Blood-bound by {actor_name}."));
    }
    let item_name = crate::items::display_name(world, item);
    if cur_spirit.is_none() && can_awaken {
        let spirit_sid = alloc_stable_id(world);
        let spirit_name = format!("{} Spirit", capitalize(&world.get::<DisplayName>(item).map_or_else(|| "Blade".into(), |n| n.0.clone())));
        let aname = world.get::<DisplayName>(actor).map(|n| n.0.clone());
        {
            let mut g = world.resource_mut::<SocialGraph>();
            g.names.insert(spirit_sid.0, spirit_name.clone());
            if let Some(aname) = aname {
                g.names.insert(actor_id.0, aname);
            }
            g.bond(actor_id, spirit_sid, Bond::Friend);
        }
        let now = world.resource::<GameTime>().ticks;
        world.resource_mut::<SocialGraph>().remember(
            spirit_sid,
            actor_id,
            Memory {
                tick: now,
                reason: "awakened me in blood".to_string(),
                opinion: 35,
                fades: false,
            },
        );
        if let Some(mut inst) = world.get_mut::<ItemInstance>(item) {
            inst.spirit_id = Some(spirit_sid.0);
            if let Some(h) = inst.history.as_mut() {
                h.provenance_events.push(format!("Yr {yr}: Awakened Artifact Spirit {spirit_name}."));
            }
        }
        crate::cultivation::recompute_stats(world, actor);
        push_craft_vfx(world, actor, "blood_seal", 29, Some("SPIRIT AWAKENED!"));
        push_log_seen(world, &[actor], format!("Your blood wakes a slumbering Artifact Spirit inside {item_name}: {spirit_name}!"));
    } else {
        crate::cultivation::recompute_stats(world, actor);
        push_craft_vfx(world, actor, "blood_seal", 26, Some("BLOOD-BOUND!"));
        push_log_seen(world, &[actor], format!("Drops of blood sink into {item_name}; it hums at your pulse."));
    }
    Ok(())
}

fn commune_spirit(world: &mut World, actor: Entity, item: Entity) -> Result<(), String> {
    if !actor_holds_item(world, actor, item) {
        return Err("You don't hold that item.".to_string());
    }
    let (spirit_sid, last_tick) = {
        let inst = world.get::<ItemInstance>(item).ok_or("No artifact spirit found.")?;
        let sid = inst
            .spirit_id
            .map(StableId)
            .ok_or("This treasure holds no awakened spirit yet (blood-bind a Spirit-grade or +4+ relic).")?;
        (sid, inst.last_spirit_commune_tick)
    };
    let actor_sid = world.get::<StableId>(actor).copied().ok_or("No identity.")?;
    let now = world.resource::<GameTime>().ticks;
    let s_name = world
        .resource::<SocialGraph>()
        .names
        .get(&spirit_sid.0)
        .cloned()
        .unwrap_or_else(|| "the artifact spirit".to_string());
    if let Some(prev) = last_tick
        && now.saturating_sub(prev) < SPIRIT_COMMUNE_COOLDOWN_TICKS
    {
        let left = SPIRIT_COMMUNE_COOLDOWN_TICKS - now.saturating_sub(prev);
        return Err(format!("{s_name} is still harmonizing your Dao resonance ({left} turns left)."));
    }
    if let Some(mut inst) = world.get_mut::<ItemInstance>(item) {
        inst.last_spirit_commune_tick = Some(now);
    }
    {
        let mut g = world.resource_mut::<SocialGraph>();
        let rel = g.relations.entry(spirit_sid.0).or_default().entry(actor_sid.0).or_default();
        if let Some(old) = rel.memories.iter_mut().find(|m| m.reason == "communed in dao contemplation") {
            old.tick = now;
            old.opinion = (old.opinion + 15).min(crate::social::OPINION_LIMIT);
            old.fades = false;
        } else {
            rel.memories.push(Memory {
                tick: now,
                reason: "communed in dao contemplation".to_string(),
                opinion: 15,
                fades: false,
            });
        }
    }
    let soul_stage = world.get::<ThreePaths>(actor).map_or(0, |p| p.soul_stage as u32);
    crate::cultivation::gain_soul_exp(world, actor, 4 + soul_stage * 2);
    crate::skills::practice(world, actor, crate::skills::SkillId::TalismanInscription, 1);
    crate::cultivation::recompute_stats(world, actor);
    let op = crate::gear::artifact_spirit_opinion(world, spirit_sid.0, actor);
    let tier = crate::gear::artifact_spirit_tier(op);
    let whisper = match tier.label {
        "Soul-Linked" => "speaks in unison with your soul-sea",
        "Harmonized" => "hums in clear meridian harmony with your intent",
        "Awakened" => "answers in warm resonance within your sea of consciousness",
        _ => "stirs faintly beneath its bronze seal",
    };
    push_craft_vfx(world, actor, "spirit_chime", 22, None);
    push_log_seen(world, &[actor], format!("{s_name} {whisper} ({}, Opinion {op}/100).", tier.label));
    Ok(())
}

fn harvest_crop(world: &mut World, actor: Entity, crop: Entity) -> Result<(), String> {
    let (Some(pos), Some(cpos)) = (world.get::<GridPos>(actor).copied(), world.get::<GridPos>(crop).copied()) else {
        return Err("That crop cannot be reached.".to_string());
    };
    if pos.chebyshev(cpos) > 1 {
        return Err("Step beside the spirit herb to harvest it.".to_string());
    }
    let sc = world.get::<SpiritCrop>(crop).cloned().ok_or("Nothing to harvest there.")?;
    if sc.growth < MATURE_CROP_GROWTH {
        return Err(format!("Still sprouting ({}/{}).", sc.growth, MATURE_CROP_GROWTH));
    }
    let bonuses = crop_environment_bonuses(world, cpos);
    if let Ok(ent) = world.get_entity_mut(crop) {
        ent.despawn();
    }
    let farm_lv = crate::skills::skill_level(world, actor, crate::skills::SkillId::Farming);
    let farm_pwr = crate::skills::effective_skill_power(farm_lv);
    let env_bonus = usize::from(sc.spirit_infused || bonuses.on_herb_bed);
    let qty = 2 + (farm_pwr / 12).min(4) as usize + env_bonus;
    for _ in 0..qty {
        let _ = spawn_crafted_item(world, actor, &sc.herb_id, 10 + farm_pwr + if sc.spirit_infused { 10 } else { 0 });
    }
    let mut bonus_note = String::new();
    let seed_id = seed_item_for_herb(&sc.herb_id);
    if (farm_lv >= 15 || sc.watered || sc.spirit_infused)
        && world.resource::<crate::content::ContentRegistry>().items.contains_key(seed_id)
    {
        let _ = spawn_crafted_item(world, actor, seed_id, 0);
        let sname = world.resource::<ContentRegistry>().items.get(seed_id).map_or(seed_id, |d| d.name.as_str());
        bonus_note = format!(" + 1 {sname}");
    }
    crate::skills::practice(world, actor, crate::skills::SkillId::Farming, if sc.mutated { 8 } else { 4 });
    let hname = world.resource::<ContentRegistry>().items.get(&sc.herb_id).map_or(sc.herb_id.as_str(), |d| d.name.as_str());
    let mut_tag = if sc.mutated { " (mutant bloom!)" } else { "" };
    push_log_seen(world, &[actor], format!("You harvest {qty} vibrant {hname}{mut_tag}{bonus_note}!"));
    Ok(())
}

/// Actions players can perform on a planted `SpiritCrop` tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CropAction {
    Inspect,
    Water,
    InfuseSpiritStone,
}

/// Environmental farming bonuses computed at a map tile (springs, veins, paddy, herb beds, arrays).
#[derive(Debug, Clone, Default)]
pub struct CropEnvBonuses {
    pub step_bonus: u8,
    pub mutation_pct: u32,
    pub on_herb_bed: bool,
    pub sources: Vec<&'static str>,
}

/// Matching planting seed/spore packet item id for a harvested spirit herb.
pub fn seed_item_for_herb(herb_id: &str) -> &'static str {
    match herb_id {
        "lingzhi" => "lingzhi_spore_packet",
        "frost_lotus" => "frost_lotus_seed",
        "golden_mutant_spirit_herb" => "mutant_lotus_seed",
        _ => "spirit_herb_seed",
    }
}

/// Aggregate growth and golden-mutation bonuses from terrain, springs, herb beds, and wood/water arrays.
pub fn crop_environment_bonuses(world: &World, pos: GridPos) -> CropEnvBonuses {
    let mut out = CropEnvBonuses::default();
    if let Some(sm) = world.get_resource::<SurfaceMap>() {
        if sm.0.iter().any(|(p, c)| c.kind == SurfaceKind::SpiritSpring && p.chebyshev(pos) <= 2) {
            out.step_bonus = out.step_bonus.saturating_add(2);
            out.mutation_pct += 10;
            out.sources.push("Spirit Spring");
        }
        if sm.0.iter().any(|(p, c)| c.kind == SurfaceKind::SpiritVein && p.chebyshev(pos) <= 2) {
            out.step_bonus = out.step_bonus.saturating_add(1);
            out.mutation_pct += 12;
            out.sources.push("Spirit Vein");
        }
    }
    if world
        .get_resource::<TileMap>()
        .is_some_and(|tm| tm.in_bounds(pos) && tm.get(pos) == crate::grid::Tile::SpiritPaddy)
    {
        out.step_bonus = out.step_bonus.saturating_add(1);
        out.mutation_pct += 8;
        out.sources.push("Spirit Paddy");
    }
    if let Some(pf_id) = world.components().component_id::<PlacedFurniture>() {
        let on_bed = world.archetypes().iter().filter(|a| a.contains(pf_id)).any(|arch| {
            arch.entities().iter().any(|ae| {
                let e = ae.id();
                world.get::<GridPos>(e).copied() == Some(pos)
                    && world.get::<PlacedFurniture>(e).is_some_and(|pf| pf.def_id == "spirit_herb_bed")
            })
        });
        if on_bed {
            out.on_herb_bed = true;
            out.step_bonus = out.step_bonus.saturating_add(1);
            out.mutation_pct += 10;
            out.sources.push("Herb Bed");
        }
    }
    let reg = world.get_resource::<ContentRegistry>();
    if let (Some(reg), Some(fm_id)) = (reg, world.components().component_id::<PlacedFormation>()) {
        let mut wood_array = false;
        let mut water_array = false;
        for arch in world.archetypes().iter().filter(|a| a.contains(fm_id)) {
            for ae in arch.entities() {
                let e = ae.id();
                let (Some(fpos), Some(pf)) = (world.get::<GridPos>(e).copied(), world.get::<PlacedFormation>(e)) else {
                    continue;
                };
                if pf.hostile_array || fpos.chebyshev(pos) > 3 {
                    continue;
                }
                let el = reg.formations.get(&pf.def_id).and_then(|d| d.element);
                if el == Some(crate::content::Element::Wood) || pf.def_id == "wood_gathering_array" {
                    wood_array = true;
                }
                if el == Some(crate::content::Element::Water) || pf.def_id == "water_gathering_array" {
                    water_array = true;
                }
            }
        }
        if wood_array {
            out.step_bonus = out.step_bonus.saturating_add(1);
            out.mutation_pct += 12;
            out.sources.push("Wood Array");
        }
        if water_array {
            out.step_bonus = out.step_bonus.saturating_add(1);
            out.mutation_pct += 8;
            out.sources.push("Water Array");
        }
    }
    let resonances = detect_grand_resonances(world);
    if resonances
        .iter()
        .any(|(r, nodes)| *r == GrandResonance::FiveElementCycle && nodes.iter().any(|(_, np)| np.chebyshev(pos) <= 4))
    {
        out.step_bonus = out.step_bonus.saturating_add(2);
        out.mutation_pct += 20;
        out.sources.push("Five-Element Cycle");
    }
    let plant_boost = crate::species::plant_growth_boost_at(world, pos) as u8;
    if plant_boost > 0 {
        out.step_bonus = out.step_bonus.saturating_add(plant_boost);
        out.sources.push("Plant Spirit");
    }
    out
}

/// Update a ripe crop's visual bloom sprite and optionally roll deterministic Golden Mutant Lotus mutation.
pub(crate) fn bloom_crop_if_ripe(world: &mut World, ce: Entity, pos: GridPos, allow_mutation: bool) -> Option<(String, bool)> {
    let sc = world.get::<SpiritCrop>(ce).cloned()?;
    if sc.growth < MATURE_CROP_GROWTH {
        return None;
    }
    let bonuses = crop_environment_bonuses(world, pos);
    let mut herb_id = sc.herb_id.clone();
    let mut mutated = sc.mutated;
    if allow_mutation && !mutated && herb_id != "golden_mutant_spirit_herb" {
        let mut mut_pct = bonuses.mutation_pct;
        if sc.watered {
            mut_pct += 12;
        }
        if sc.spirit_infused {
            mut_pct += 18;
        }
        if mut_pct > 0
            && world.resource::<ContentRegistry>().items.contains_key("golden_mutant_spirit_herb")
            && world.resource_mut::<crate::rng::SimRng>().chance(mut_pct.min(85))
        {
            herb_id = "golden_mutant_spirit_herb".to_string();
            mutated = true;
        }
    }
    if let Some(mut crop) = world.get_mut::<SpiritCrop>(ce) {
        crop.herb_id = herb_id.clone();
        crop.mutated = mutated;
    }
    let (hname, sprite_key) = {
        let reg = world.resource::<ContentRegistry>();
        let def = reg.items.get(&herb_id);
        let nm = def.map_or_else(|| herb_id.clone(), |d| d.name.clone());
        let sp = def
            .and_then(|d| d.sprite.clone())
            .unwrap_or_else(|| herb_id.clone());
        (nm, sp)
    };
    if let Some(mut dn) = world.get_mut::<DisplayName>(ce) {
        dn.0 = if mutated {
            format!("ripe mutant {hname}")
        } else {
            format!("ripe {hname}")
        };
    }
    if let Some(mut app) = world.get_mut::<Appearance>(ce) {
        app.sprite = Some(sprite_key);
        app.palette_index = if mutated { 29 } else { 27 };
    }
    Some((hname, mutated))
}

pub fn use_teleport_array_public(world: &mut World, actor: Entity) -> Result<(), String> {
    use_teleport_array(world, actor)
}

fn use_teleport_array(world: &mut World, actor: Entity) -> Result<(), String> {
    if crate::sealing::is_suppressed_by_sealing_array(world, actor) {
        return Err("Sealing Array chains lock surrounding space, Teleportation fails!".to_string());
    }
    let apos = world.get::<GridPos>(actor).copied().ok_or("Nowhere to stand.")?;
    let beacons_raw: Vec<(GridPos, String)> = {
        let mut q = world.query::<(&GridPos, &PlacedFormation)>();
        q.iter(world).map(|(p, pf)| (*p, pf.def_id.clone())).collect()
    };
    let beacons: Vec<GridPos> = {
        let reg = world.resource::<ContentRegistry>();
        beacons_raw
            .into_iter()
            .filter(|(_, def_id)| reg.formations.get(def_id).is_some_and(|d| d.kind == FormationKind::TeleportBeacon))
            .map(|(p, _)| p)
            .collect()
    };
    let on_beacon = beacons.iter().any(|p| p.chebyshev(apos) <= 1);
    if !on_beacon {
        return Err("Stand beside a deployed Space-Folding Beacon to activate it.".to_string());
    }
    let Some(&dest) = beacons.iter().find(|p| p.chebyshev(apos) > 1) else {
        return Err("Place a second Space-Folding Beacon elsewhere on this floor to link them.".to_string());
    };
    let landing = Direction::ALL
        .iter()
        .map(|d| dest.step(*d))
        .chain(std::iter::once(dest))
        .find(|p| world.resource::<TileMap>().is_walkable(*p))
        .unwrap_or(dest);
    if let Some(mut p) = world.get_mut::<GridPos>(actor) {
        *p = landing;
    }
    if let Some(mut pq) = world.get_resource_mut::<crate::scene_popups::ScenePopupQueue>() {
        pq.push_vfx(crate::scene_popups::VfxEvent::Afterimage {
            from_x: apos.x,
            from_y: apos.y,
            to_x: landing.x,
            to_y: landing.y,
            color_slot: 31,
        });
        pq.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
            cx: landing.x,
            cy: landing.y,
            cells: vec![(landing.x, landing.y)],
            motif: "void_shockwave".to_string(),
            color_slot: 31,
            shockwave: true,
        });
    }
    push_log_seen(world, &[actor], "Silver array lines flash, space folds around you!");
    Ok(())
}

/// Actions players can take on any deployed map formation / array (`PlacedFormation`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormationAction {
    Inspect,
    Recharge(u32),
    Dismantle,
    ActivateBeacon,
    CrackArrayEye,
}

/// Multi-flag Grand Formation Resonances formed when complementary arrays sit within 4 tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrandResonance {
    FiveElementCycle,
    IronThunderBastion,
    HeavenLockingPrison,
}

impl GrandResonance {
    pub fn label(self) -> &'static str {
        match self {
            Self::FiveElementCycle => "Five-Element Cycle",
            Self::IronThunderBastion => "Iron-Thunder Bastion",
            Self::HeavenLockingPrison => "Heaven-Locking Prison",
        }
    }

    pub fn short_tag(self) -> &'static str {
        match self {
            Self::FiveElementCycle => "5-Elem",
            Self::IronThunderBastion => "Bastion",
            Self::HeavenLockingPrison => "Locked",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Self::FiveElementCycle => "+60% cultivation speed, periodic +2 Qi & toxin purge.",
            Self::IronThunderBastion => "+2 Ward armor, +35% trap dmg & periodic trap recharge.",
            Self::HeavenLockingPrison => "50% Sealing upkeep & completely hides prisoners from rescue raids.",
        }
    }
}

/// Detect active multi-flag Grand Formation Resonances across the current floor.
pub fn detect_grand_resonances(world: &World) -> Vec<(GrandResonance, Vec<(Entity, GridPos)>)> {
    let reg = world.resource::<ContentRegistry>();
    let Some(pf_id) = world.components().component_id::<PlacedFormation>() else {
        return Vec::new();
    };
    let mut gatherings: Vec<(Entity, GridPos, crate::content::Element)> = Vec::new();
    let mut wards: Vec<(Entity, GridPos)> = Vec::new();
    let mut thunder: Vec<(Entity, GridPos)> = Vec::new();
    let mut seals: Vec<(Entity, GridPos)> = Vec::new();
    let mut veils: Vec<(Entity, GridPos)> = Vec::new();
    for arch in world.archetypes().iter().filter(|a| a.contains(pf_id)) {
        for ae in arch.entities() {
            let e = ae.id();
            let (Some(pos), Some(pf)) = (world.get::<GridPos>(e).copied(), world.get::<PlacedFormation>(e)) else {
                continue;
            };
            if pf.hostile_array {
                continue;
            }
            let Some(def) = reg.formations.get(&pf.def_id) else {
                continue;
            };
            match def.kind {
                FormationKind::SpiritGathering => {
                    if let Some(el) = def.element {
                        gatherings.push((e, pos, el));
                    }
                }
                FormationKind::DefensiveWard => wards.push((e, pos)),
                FormationKind::LightningTrap | FormationKind::LightningRod => thunder.push((e, pos)),
                FormationKind::SealingArray if pf.spirit_stones > 0 => seals.push((e, pos)),
                FormationKind::IllusionVeil if pf.charges > 0 || pf.spirit_stones > 0 => veils.push((e, pos)),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();

    // 1. Five-Element Cycle: 3+ distinct elemental gathering flags linked within 4 tiles.
    if gatherings.len() >= 3 {
        let mut cluster: Vec<(Entity, GridPos, crate::content::Element)> = Vec::new();
        for &(e, pos, el) in &gatherings {
            if !cluster.iter().any(|(_, _, c_el)| *c_el == el)
                && (cluster.is_empty() || cluster.iter().any(|(_, cp, _)| cp.chebyshev(pos) <= 4))
            {
                cluster.push((e, pos, el));
            }
        }
        // Second pass for any earlier-skipped neighbor once bridge nodes joined.
        for &(e, pos, el) in &gatherings {
            if !cluster.iter().any(|(_, _, c_el)| *c_el == el)
                && cluster.iter().any(|(_, cp, _)| cp.chebyshev(pos) <= 4)
            {
                cluster.push((e, pos, el));
            }
        }
        if cluster.len() >= 3 {
            out.push((
                GrandResonance::FiveElementCycle,
                cluster.into_iter().map(|(e, p, _)| (e, p)).collect(),
            ));
        }
    }

    // 2. Iron-Thunder Bastion: Ward within 4 tiles of LightningTrap or LightningRod.
    let mut bastion = Vec::new();
    for &(we, wp) in &wards {
        for &(te, tp) in &thunder {
            if wp.chebyshev(tp) <= 4 {
                if !bastion.iter().any(|(e, _)| *e == we) {
                    bastion.push((we, wp));
                }
                if !bastion.iter().any(|(e, _)| *e == te) {
                    bastion.push((te, tp));
                }
            }
        }
    }
    if !bastion.is_empty() {
        out.push((GrandResonance::IronThunderBastion, bastion));
    }

    // 3. Heaven-Locking Prison: Active SealingArray within 4 tiles of active IllusionVeil.
    let mut locked = Vec::new();
    for &(se, sp) in &seals {
        for &(ve, vp) in &veils {
            if sp.chebyshev(vp) <= 4 {
                if !locked.iter().any(|(e, _)| *e == se) {
                    locked.push((se, sp));
                }
                if !locked.iter().any(|(e, _)| *e == ve) {
                    locked.push((ve, vp));
                }
            }
        }
    }
    if !locked.is_empty() {
        out.push((GrandResonance::HeavenLockingPrison, locked));
    }
    out
}

/// True if `array` participates in the named `GrandResonance`.
pub fn formation_in_resonance(world: &World, array: Entity, res: GrandResonance) -> bool {
    detect_grand_resonances(world)
        .into_iter()
        .any(|(r, nodes)| r == res && nodes.iter().any(|(e, _)| *e == array))
}

/// Return the exact item ID matching `deploys_formation == def_id` so dismantle never downgrades.
pub fn formation_flag_item_for(world: &World, def_id: &str) -> String {
    world
        .resource::<ContentRegistry>()
        .items
        .values()
        .find(|d| d.deploys_formation.as_deref() == Some(def_id))
        .map_or_else(|| "sealing_array_banner".to_string(), |d| d.id.clone())
}

/// Deploy a formation flag at `actor`'s position.
pub fn deploy_formation(world: &mut World, actor: Entity, def_id: &str) -> Result<String, String> {
    let pos = world.get::<GridPos>(actor).copied().ok_or("Cannot deploy here.")?;
    let def = world.resource::<ContentRegistry>().formations.get(def_id).cloned().ok_or("Unknown formation.")?;
    let owner_id = world.get::<StableId>(actor).map_or(0, |s| s.0);
    let arr_lv = crate::skills::skill_level(world, actor, crate::skills::SkillId::ArrayComprehension).min(u8::MAX as u16) as u8;
    let sid = alloc_stable_id(world);
    let charges = match def.kind {
        FormationKind::IllusionVeil => 12u8.saturating_add((arr_lv / 4).min(12)),
        FormationKind::LightningRod => 3u8.saturating_add((arr_lv / 8).min(3)),
        FormationKind::SealingCage => 3u8.saturating_add((arr_lv / 10).min(2)),
        FormationKind::LightningTrap => if def.power >= 100 { 3 } else { 1 },
        _ => 0,
    };
    let spirit_stones = if def.kind == FormationKind::SealingArray {
        (def.power.max(10) as u32) + (arr_lv as u32) * 4
    } else {
        0
    };
    let sprite = match def.id.as_str() {
        "spirit_gathering_array" | "wood_gathering_array" => "spirit_array_flag",
        "defensive_ward_array" | "earth_gathering_array" | "metal_gathering_array" => "ward_array_flag",
        "lightning_trap_array" => "trap_array_flag",
        "teleport_beacon_array" => "teleport_array_flag",
        "lightning_rod_array" => "lightning_rod_flag",
        "fire_gathering_array" => "fire_array_flag",
        "water_gathering_array" => "water_array_flag",
        "secluded_love_cage_array" => "sealing_cage_flag",
        "nine_chain_suppression_seal" => "nine_chain_seal_banner",
        "hermit_illusion_veil" => "illusion_banner",
        "nine_palace_god_slaying_array" => "god_slaying_array_plate",
        "four_pillar_sealing_array" => "sealing_array_flag",
        _ if def.kind == FormationKind::SealingArray => "sealing_array_flag",
        _ => "formation_flag",
    }
    .to_string();
    crate::skills::practice(world, actor, crate::skills::SkillId::ArrayComprehension, 2);
    world.spawn((
        sid,
        pos,
        DisplayName(def.name.clone()),
        Appearance { glyph: '^', palette_index: def.palette_index.0, sprite: Some(sprite) },
        PlacedFormation {
            def_id: def.id.clone(),
            owner_id,
            charges,
            spirit_stones,
            siphon_qi: false,
            ancient_seal: false,
            array_skill: arr_lv,
            hostile_array: false,
        },
    ));
    if let Some(mut pq) = world.get_resource_mut::<crate::scene_popups::ScenePopupQueue>() {
        pq.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
            cx: pos.x,
            cy: pos.y,
            cells: vec![(pos.x, pos.y)],
            motif: "ink_seal".to_string(),
            color_slot: def.palette_index.0,
            shockwave: def.power >= 100 || def.kind == FormationKind::SealingArray,
        });
    }
    if world.get::<DirectPlayerControl>(actor).is_some() {
        crate::tutorial::mark_milestone(world, crate::tutorial::MS_FORMATION_OR_SIEGE);
        if def.kind == FormationKind::SealingArray {
            crate::tutorial::mark_milestone(world, crate::tutorial::MS_SEALING_FLAG);
        }
    }
    Ok(def.name)
}

/// Plant a spirit herb seed at `actor`'s position.
pub fn plant_crop(world: &mut World, actor: Entity, herb_id: &str) -> Result<String, String> {
    let pos = world.get::<GridPos>(actor).copied().ok_or("Cannot plant here.")?;
    let hname = world
        .resource::<ContentRegistry>()
        .items
        .get(herb_id)
        .map_or_else(|| herb_id.to_string(), |d| d.name.clone());
    let sid = alloc_stable_id(world);
    let grow_pwr = crate::skills::effective_skill_power(crate::skills::skill_level(world, actor, crate::skills::SkillId::Farming));
    let start_growth = (grow_pwr / 4).min(6) as u8;
    crate::skills::practice(world, actor, crate::skills::SkillId::Farming, 3);
    world.spawn((
        sid,
        pos,
        DisplayName(format!("young {hname}")),
        Appearance { glyph: ',', palette_index: 20, sprite: Some("spirit_crop_sprout".to_string()) },
        SpiritCrop {
            herb_id: herb_id.to_string(),
            growth: start_growth,
            watered: false,
            spirit_infused: false,
            mutated: false,
        },
    ));
    if world.get::<DirectPlayerControl>(actor).is_some() {
        crate::tutorial::mark_milestone(world, crate::tutorial::MS_FARM_PLOT);
    }
    Ok(hname)
}

/// Deploy a construct puppet creature adjacent to `actor` as an allied companion.
pub fn deploy_puppet(world: &mut World, actor: Entity, creature_id: &str) -> Result<String, String> {
    let pos = world.get::<GridPos>(actor).copied().ok_or("Nowhere to unfold puppet.")?;
    let def = world.resource::<ContentRegistry>().creatures.get(creature_id).cloned().ok_or("Unknown puppet.")?;
    let owner_sid = world.get::<StableId>(actor).map_or(0, |s| s.0);
    let faction = world.get::<Faction>(actor).map_or_else(|| def.faction.clone(), |f| f.0.clone());
    let occupied: std::collections::BTreeSet<GridPos> = {
        let mut q = world.query_filtered::<&GridPos, (With<BlocksMovement>, Without<Dead>)>();
        q.iter(world).copied().collect()
    };
    let spot = Direction::ALL
        .iter()
        .map(|d| pos.step(*d))
        .find(|p| world.resource::<TileMap>().is_walkable(*p) && !occupied.contains(p))
        .unwrap_or(pos);
    let sid = alloc_stable_id(world);
    let body = Body {
        parts: def
            .body
            .as_ref()
            .and_then(|k| world.resource::<ContentRegistry>().body_plans.get(k))
            .map(|b| b.parts.iter().map(BodyPart::from_def).collect())
            .unwrap_or_default(),
    };
    let (base_tier, item_id) = match creature_id {
        "star_golem_puppet" => (3u8, "star_golem_core"),
        "jade_automaton_puppet" => (2u8, "jade_automaton_core"),
        _ => (1u8, "bronze_puppet_core"),
    };
    let craft_lv = crate::skills::skill_level(world, actor, crate::skills::SkillId::FurnaceTamer)
        .saturating_add(crate::skills::skill_level(world, actor, crate::skills::SkillId::SpiritForging));
    let craft_bonus = (craft_lv / 10).min(10) as u8;
    let p_ent = world
        .spawn((
            (
                sid,
                CreatureKind(def.id.clone()),
                DisplayName(def.name.clone()),
                Appearance { glyph: def.glyph, palette_index: def.palette_index.0, sprite: def.sprite.clone() },
                spot,
            ),
            (
                Energy { current: 0, speed: def.speed },
                Health { current: def.max_hp, max: def.max_hp },
                Combat { damage: def.damage, accuracy: def.accuracy, armor: def.armor },
                Faction(faction),
                Vision { radius: def.sight_radius },
            ),
            (
                BlocksMovement,
                Intent::default(),
                AutoTravel::default(),
                Viewshed::default(),
                body,
                Inventory { items: Vec::new(), capacity: def.carry_capacity },
                Companion { leader: owner_sid },
                crate::companions::CompanionOrder::default(),
                ConstructPuppet {
                    base_tier,
                    tier: base_tier,
                    core_charge: 100,
                    overclock_turns: 0,
                    craft_bonus,
                    item_id: item_id.to_string(),
                },
                crate::skills::LearnedSkills::default(),
            ),
        ))
        .id();
    if let Some(realm_id) = def.realm.clone() {
        world.entity_mut(p_ent).insert(Cultivation {
            realm: realm_id,
            ..Default::default()
        });
    }
    crate::cultivation::recompute_stats(world, p_ent);
    if let Some(mut hp) = world.get_mut::<Health>(p_ent) {
        hp.current = hp.max;
    }
    crate::skills::practice(world, actor, crate::skills::SkillId::SpiritForging, 2);
    push_craft_vfx(world, actor, "forge_spark", 29, Some("CONSTRUCT DEPLOYED!"));
    Ok(def.name)
}

fn derive_beast_affinity(creature_id: &str) -> &'static str {
    let c = creature_id.to_ascii_lowercase();
    if c.contains("crane") || c.contains("moth") || c.contains("bat") {
        "Gale"
    } else if c.contains("boar") || c.contains("spider") || c.contains("iron") {
        "Iron-Tusk"
    } else if c.contains("phoenix") || c.contains("flame") {
        "Empyrean-Flame"
    } else if c.contains("thunder") || c.contains("lion") {
        "Sky-Thunder"
    } else if c.contains("deer") || c.contains("fox") || c.contains("qilin") || c.contains("koi") {
        "Jade-Moon"
    } else {
        "Spirit-Wild"
    }
}

/// Attempt to tame a weakened beast or peaceful wild animal when hit with a `beast_contract_talisman`.
pub fn try_tame_beast(world: &mut World, thrower: Entity, victim: Entity) -> bool {
    let Some(t_id) = world.get::<StableId>(thrower).map(|s| s.0) else { return false };
    let is_beast = world
        .get::<Faction>(victim)
        .is_some_and(|f| f.0 == "beasts" || f.0 == "wildlife")
        || world.get::<WildlifeAi>(victim).is_some();
    let (v_name, _) = label(world, victim);
    if !is_beast {
        push_log_seen(world, &[thrower, victim], format!("The beast contract ignores {v_name}."));
        return false;
    }
    let bw_lv = crate::skills::skill_level(world, thrower, crate::skills::SkillId::BeastWhispering) as i32;
    let peaceful_bonus = if world.get::<HostileAi>(victim).is_none() { 15 } else { 0 };
    let threshold_pct = (45 + bw_lv + peaceful_bonus).clamp(45, 95);
    let weak = world
        .get::<Health>(victim)
        .is_some_and(|h| h.current * 100 <= h.max.max(1) * threshold_pct);
    if !weak {
        crate::skills::practice(world, thrower, crate::skills::SkillId::BeastWhispering, 2);
        push_log_seen(
            world,
            &[thrower, victim],
            format!("{} resists the seal, weaken it to <= {threshold_pct}% HP first!", capitalize(&v_name)),
        );
        return false;
    }
    let cid = world
        .get::<crate::components::CreatureKind>(victim)
        .map_or_else(|| "spirit_deer".to_string(), |k| k.0.clone());
    let faction = world.get::<Faction>(thrower).map_or_else(|| "jianghu".to_string(), |f| f.0.clone());
    world
        .entity_mut(victim)
        .remove::<(HostileAi, NeutralAi, WildlifeAi)>()
        .insert((
            Faction(faction),
            Companion { leader: t_id },
            crate::companions::CompanionOrder::default(),
            TamedBeast {
                bloodline_stage: 0,
                bloodline_xp: 0,
                bond_bonus: (bw_lv / 5).min(12) as u8,
                affinity: derive_beast_affinity(&cid).to_string(),
            },
        ));
    crate::cultivation::recompute_stats_preserve_vitals(world, victim);
    crate::skills::practice(world, thrower, crate::skills::SkillId::BeastWhispering, 6);
    push_craft_vfx(world, thrower, "beast_seal", 22, Some("BEAST BONDED!"));
    push_log_seen(
        world,
        &[thrower, victim],
        format!("Crimson script sinks into {}'s brow, it bows as your bonded spirit beast!", v_name),
    );
    crate::world_depth::register_tamed_mount(world, &cid, &v_name);
    true
}

/// Armor & meditation bonus granted by nearby allied formations (`SpiritGathering` %, `DefensiveWard` armor).
pub fn formation_bonuses_at(world: &World, actor: Entity) -> (i32, i32) {
    let Some(pos) = world.get::<GridPos>(actor).copied() else { return (0, 0) };
    let Some(pf_id) = world.components().component_id::<PlacedFormation>() else { return (0, 0) };
    let reg = world.resource::<ContentRegistry>();
    let actor_elem = world
        .get::<Cultivation>(actor)
        .and_then(|c| c.method.as_ref())
        .and_then(|m| crate::dao_creation::resolve_method(world, m))
        .map(|m| m.element);
    let resonances = detect_grand_resonances(world);
    let mut med_pct = 0i32;
    let mut ward_armor = 0i32;
    let mut in_five_elem = false;
    let mut in_bastion = false;
    for arch in world.archetypes().iter().filter(|a| a.contains(pf_id)) {
        for arch_e in arch.entities() {
            let e = arch_e.id();
            if let (Some(fpos), Some(pf)) = (world.get::<GridPos>(e), world.get::<PlacedFormation>(e))
                && !pf.hostile_array
                && let Some(def) = reg.formations.get(&pf.def_id)
                && pos.chebyshev(*fpos) <= def.radius
            {
                let sk_bonus = pf.array_skill as i32;
                match def.kind {
                    FormationKind::SpiritGathering => {
                        let base_p = def.power + (sk_bonus * 2).min(40);
                        let eff = match (def.element, actor_elem) {
                            (Some(fe), Some(ae)) if fe == ae => base_p + 20,
                            (Some(fe), Some(ae)) if fe.generates() == ae => base_p + 10,
                            (Some(fe), Some(ae)) if fe.overcomes() == ae || ae.overcomes() == fe => (base_p - 15).max(5),
                            _ => base_p,
                        };
                        med_pct = med_pct.max(eff);
                        if resonances.iter().any(|(r, ns)| *r == GrandResonance::FiveElementCycle && ns.iter().any(|(ne, _)| *ne == e)) {
                            in_five_elem = true;
                        }
                    }
                    FormationKind::DefensiveWard => {
                        ward_armor += def.power + (sk_bonus / 5).min(6);
                        if resonances.iter().any(|(r, ns)| *r == GrandResonance::IronThunderBastion && ns.iter().any(|(ne, _)| *ne == e)) {
                            in_bastion = true;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    if in_five_elem {
        med_pct += 60;
    }
    if in_bastion {
        ward_armor += 2;
    }
    if let Some(tab_id) = world.components().component_id::<SpiritTablet>() {
        for arch in world.archetypes().iter().filter(|a| a.contains(tab_id)) {
            for arch_e in arch.entities() {
                let e = arch_e.id();
                if let (Some(tpos), Some(tab)) = (world.get::<GridPos>(e), world.get::<SpiritTablet>(e))
                    && tab.incense_turns > 0
                    && pos.chebyshev(*tpos) <= 4
                {
                    med_pct = med_pct.max(20);
                }
            }
        }
    }
    med_pct += crate::sealing::siphon_bonus_at(world, actor);
    (med_pct, ward_armor)
}

/// Draw one charge from the strongest nearby Heaven-Grounding Rod Array within radius, returning mitigation percent.
pub fn absorb_lightning_rod_at(world: &mut World, pos: GridPos) -> i32 {
    let candidates: Vec<(Entity, i32)> = {
        let mut q = world.query::<(Entity, &GridPos, &PlacedFormation)>();
        let reg = world.resource::<ContentRegistry>();
        q.iter(world)
            .filter_map(|(e, p, pf)| {
                let def = reg.formations.get(&pf.def_id)?;
                (def.kind == FormationKind::LightningRod && pos.chebyshev(*p) <= def.radius).then_some((e, def.power))
            })
            .collect()
    };
    let Some((rod_e, pct)) = candidates.into_iter().max_by_key(|(_, power)| *power) else {
        return 0;
    };
    let despawn = if let Some(mut pf) = world.get_mut::<PlacedFormation>(rod_e) {
        if pf.charges > 1 {
            pf.charges -= 1;
            false
        } else {
            true
        }
    } else {
        false
    };
    if despawn && let Ok(ent) = world.get_entity_mut(rod_e) {
        ent.despawn();
    }
    pct.clamp(0, 75)
}

/// Total enchantment + socket bonuses for an [`ItemInstance`].
pub fn instance_gear_bonuses(reg: &ContentRegistry, inst: Option<&ItemInstance>) -> (i32, i32) {
    let Some(inst) = inst else { return (0, 0) };
    let mut dmg = 0i32;
    let mut arm = 0i32;
    for eid in &inst.enchantments {
        if let Some(e) = reg.enchantments.get(eid) {
            dmg += e.bonus_damage;
            arm += e.bonus_armor;
        }
    }
    for sid in &inst.sockets {
        if let Some(s) = reg.items.get(sid) {
            dmg += s.socket_bonus_damage;
            arm += s.socket_bonus_armor;
        }
    }
    (dmg, arm)
}

/// Mature crops & run formation traps / toxicity decay each tick.
pub fn tick_crafts(world: &mut World) {
    let ticks = world.resource::<GameTime>().ticks;

    // 1. Pill toxicity slowly clears.
    if ticks.is_multiple_of(20) {
        let mut q = world.query::<&mut PillToxicity>();
        for mut tox in q.iter_mut(world) {
            tox.0 = tox.0.saturating_sub(1);
        }
    }

    // 1b. Construct puppet overclock countdown & gentle core charge wear.
    let mut puppet_recompute: Vec<Entity> = Vec::new();
    {
        let mut q = world.query_filtered::<(Entity, &mut ConstructPuppet), Without<Dead>>();
        for (e, mut cp) in q.iter_mut(world) {
            let mut changed = false;
            if cp.overclock_turns > 0 {
                cp.overclock_turns -= 1;
                if cp.overclock_turns == 0 {
                    changed = true;
                }
                if ticks.is_multiple_of(3) && cp.core_charge > 0 {
                    cp.core_charge -= 1;
                    if cp.core_charge == 0 {
                        changed = true;
                    }
                }
            } else if ticks > 0 && ticks.is_multiple_of(40) && cp.core_charge > 0 {
                cp.core_charge -= 1;
                if cp.core_charge == 0 {
                    changed = true;
                }
            }
            if changed {
                puppet_recompute.push(e);
            }
        }
    }
    for e in puppet_recompute {
        crate::cultivation::recompute_stats_preserve_vitals(world, e);
    }

    // 2. Crops grow every 8 ticks, accelerated by springs, veins, paddy, herb beds, wood/water arrays, watering, and spirit infusion.
    if ticks.is_multiple_of(8) {
        let crop_entities: Vec<(Entity, GridPos)> = {
            let mut q = world.query::<(Entity, &GridPos, &SpiritCrop)>();
            q.iter(world).map(|(e, p, _)| (e, *p)).collect()
        };
        if !crop_entities.is_empty() {
            for (ce, pos) in crop_entities {
                let bonuses = crop_environment_bonuses(world, pos);
                let matured = if let Some(mut crop) = world.get_mut::<SpiritCrop>(ce) {
                    let was_ready = crop.growth >= MATURE_CROP_GROWTH;
                    let step = 1u8
                        .saturating_add(bonuses.step_bonus)
                        .saturating_add(u8::from(crop.watered))
                        .saturating_add(u8::from(crop.spirit_infused));
                    crop.growth = (crop.growth + step).min(MATURE_CROP_GROWTH);
                    !was_ready && crop.growth >= MATURE_CROP_GROWTH
                } else {
                    false
                };
                if matured && let Some((hname, mutated)) = bloom_crop_if_ripe(world, ce, pos, true) {
                    let msg = if mutated {
                        format!("A luminous golden mutation blooms! Your crop ripens into {hname}!")
                    } else {
                        format!("Your planted {hname} is ripe for harvest!")
                    };
                    push_log_seen(world, &[ce], msg);
                }
            }
        }
    }

    // 3. Lightning Trap & God-Slaying arrays strike ALL valid targets inside radius with VFX and multi-surge support.
    let resonances = detect_grand_resonances(world);
    let tick_now = world.resource::<GameTime>().ticks;
    // Grand Resonance periodic ticks: Five-Element Cycle Qi regen & Iron-Thunder Bastion trap recharge.
    if tick_now > 0 && tick_now.is_multiple_of(30) {
        for (res, nodes) in &resonances {
            if *res == GrandResonance::FiveElementCycle {
                let player_opt = world
                    .query_filtered::<(Entity, &GridPos), With<DirectPlayerControl>>()
                    .iter(world)
                    .next()
                    .map(|(e, p)| (e, *p));
                if let Some((pe, pp)) = player_opt
                    && nodes.iter().any(|(_, np)| pp.chebyshev(*np) <= 2)
                {
                    if let Some(mut qi) = world.get_mut::<Qi>(pe) {
                        qi.current = (qi.current + 2).min(qi.max);
                    }
                    if let Some(mut tox) = world.get_mut::<PillToxicity>(pe) {
                        tox.0 = tox.0.saturating_sub(1);
                    }
                }
            }
        }
    }
    if tick_now > 0 && tick_now.is_multiple_of(90) {
        for (res, nodes) in &resonances {
            if *res == GrandResonance::IronThunderBastion {
                for &(ne, _) in nodes {
                    let max_c = world
                        .get::<PlacedFormation>(ne)
                        .and_then(|pf| world.resource::<ContentRegistry>().formations.get(&pf.def_id))
                        .filter(|d| d.kind == FormationKind::LightningTrap)
                        .map(|d| if d.power >= 100 { 3u8 } else { 2u8 });
                    if let Some(mc) = max_c
                        && let Some(mut pf) = world.get_mut::<PlacedFormation>(ne)
                        && pf.charges < mc
                    {
                        pf.charges += 1;
                    }
                }
            }
        }
    }

    let traps_raw: Vec<(Entity, GridPos, String, u8, u8, bool)> = {
        let mut q = world.query::<(Entity, &GridPos, &PlacedFormation)>();
        q.iter(world)
            .map(|(e, p, pf)| (e, *p, pf.def_id.clone(), pf.charges, pf.array_skill, pf.hostile_array))
            .collect()
    };
    let traps: Vec<(Entity, GridPos, i32, i32, u8, u8, bool)> = {
        let reg = world.resource::<ContentRegistry>();
        traps_raw
            .into_iter()
            .filter_map(|(e, p, def_id, ch, sk, hostile)| {
                let d = reg.formations.get(&def_id)?;
                (d.kind == FormationKind::LightningTrap).then_some((e, p, d.radius, d.power, ch, sk, hostile))
            })
            .collect()
    };
    for (te, tpos, radius, power, charges, arr_skill, hostile) in traps {
        let targets: Vec<Entity> = if hostile {
            let mut q = world.query_filtered::<(Entity, &GridPos, Has<DirectPlayerControl>, Has<Companion>, Has<crate::sect::ColonistAi>), Without<Dead>>();
            q.iter(world)
                .filter(|(_, p, is_p, is_c, is_d)| (*is_p || *is_c || *is_d) && p.chebyshev(tpos) <= radius)
                .map(|(e, ..)| e)
                .collect()
        } else {
            let mut q = world.query_filtered::<(Entity, &GridPos), (With<HostileAi>, Without<Dead>)>();
            q.iter(world).filter(|(_, p)| p.chebyshev(tpos) <= radius).map(|(e, _)| e).collect()
        };
        if targets.is_empty() {
            continue;
        }
        let in_bastion = !hostile
            && resonances
                .iter()
                .any(|(r, ns)| *r == GrandResonance::IronThunderBastion && ns.iter().any(|(ne, _)| *ne == te));
        let mut dmg = power + (arr_skill as i32 * 2);
        if in_bastion {
            dmg = dmg * 135 / 100;
        }
        let god_tier = power >= 100;
        let mut cells = Vec::new();
        for &victim in &targets {
            let (vname, _) = label(world, victim);
            let pierce_tag = if power >= 35 { " [Array Pierces Weiya!]" } else { "" };
            push_log_seen(
                world,
                &[victim],
                format!("A thunder array blasts {} for {dmg} damage!{pierce_tag}", vname),
            );
            if let Some(vpos) = world.get::<GridPos>(victim).copied() {
                cells.push((vpos.x, vpos.y));
                if let Some(mut q) = world.get_resource_mut::<crate::scene_popups::ScenePopupQueue>() {
                    q.push_floating(
                        vpos,
                        format!("-{dmg}{}", if power >= 35 { " (Array!)" } else { "" }),
                        if power >= 35 { "pierce" } else { "dmg" },
                    );
                    if god_tier {
                        q.push_vfx(crate::scene_popups::VfxEvent::Beam {
                            from_x: tpos.x,
                            from_y: tpos.y,
                            to_x: vpos.x,
                            to_y: vpos.y,
                            motif: "jagged_lightning".to_string(),
                            color_slot: 29,
                        });
                    }
                }
            }
            world.resource_mut::<EventQueue>().push(SimEvent::Damage { target: victim, source: None, amount: dmg });
        }
        if let Some(mut q) = world.get_resource_mut::<crate::scene_popups::ScenePopupQueue>() {
            q.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
                cx: tpos.x,
                cy: tpos.y,
                cells: if cells.is_empty() { vec![(tpos.x, tpos.y)] } else { cells },
                motif: "jagged_lightning".to_string(),
                color_slot: if god_tier { 29 } else { 30 },
                shockwave: god_tier,
            });
            if god_tier {
                q.push_vfx(crate::scene_popups::VfxEvent::CameraPulse {
                    shake_px: 6,
                    duration_ms: 210,
                    flash_slot: 29,
                });
            }
        }
        let despawn = if charges > 1 {
            if let Some(mut pf) = world.get_mut::<PlacedFormation>(te) {
                pf.charges = charges - 1;
            }
            false
        } else {
            true
        };
        if despawn && let Ok(ent) = world.get_entity_mut(te) {
            ent.despawn();
        }
    }

    crate::oaths::tick_obsession_and_tablets(world);
    crate::organs::tick_corpses_and_stolen_qi(world);
    crate::sealing::tick_sealing_arrays(world);
    crate::mishaps::tick_mishaps_and_pills(world);
}

/// Immediately ripen all crops (called when a year passes during Seclusion).
pub fn mature_crops_on_floor(world: &mut World) {
    let list: Vec<(Entity, GridPos)> = {
        let mut q = world.query::<(Entity, &GridPos, &SpiritCrop)>();
        q.iter(world).map(|(e, p, _)| (e, *p)).collect()
    };
    for (ce, pos) in list {
        if let Some(mut crop) = world.get_mut::<SpiritCrop>(ce) {
            crop.growth = MATURE_CROP_GROWTH;
        }
        let _ = bloom_crop_if_ripe(world, ce, pos, true);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CraftRecipeView {
    pub index: u16,
    pub id: String,
    pub name: String,
    pub discipline: String,
    pub summary: String,
    pub ready: bool,
    pub blocked_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnchantmentView {
    pub index: u16,
    pub name: String,
    pub summary: String,
    pub ready: bool,
}

impl crate::sim::Simulation {
    /// Available crafting recipes for the protagonist.
    pub fn craft_recipes(&mut self) -> Vec<CraftRecipeView> {
        let player = self.player();
        let reg = self.content().clone();
        let world = self.world_mut();
        let actor_ord = player
            .and_then(|p| world.get::<Cultivation>(p))
            .and_then(|c| reg.realms.get(&c.realm))
            .map_or(0, |r| r.order);
        sorted_recipes(&reg)
            .into_iter()
            .enumerate()
            .map(|(i, r)| {
                let mut reason = None;
                if let Some(min) = &r.min_realm
                    && let Some(need) = reg.realms.get(min)
                    && actor_ord < need.order
                {
                    reason = Some(format!("requires {}", need.name));
                }
                if reason.is_none()
                    && let Some(st) = &r.station
                {
                    let (ok, _, fee, sname) = find_crafting_station(world, player.unwrap_or(Entity::PLACEHOLDER), st);
                    if !ok {
                        reason = Some(format!("needs {sname}"));
                    } else if fee > 0 && player.and_then(|p| world.get::<Wallet>(p)).is_some_and(|w| w.total_copper_value() < fee) {
                        reason = Some(format!("needs {fee}c fee"));
                    }
                }
                if reason.is_none() {
                    for inp in &r.inputs {
                        let (pack, chest) = player.map_or((0, 0), |p| count_craft_material(world, p, &inp.item));
                        let have = pack.saturating_add(chest);
                        if have < inp.count {
                            let iname = reg.items.get(&inp.item).map_or(inp.item.as_str(), |d| d.name.as_str());
                            reason = Some(format!("need {}x {iname} ({have}/{})", inp.count, inp.count));
                            break;
                        }
                    }
                }
                let inputs_desc: Vec<String> = r
                    .inputs
                    .iter()
                    .map(|inp| {
                        let n = reg.items.get(&inp.item).map_or(inp.item.as_str(), |d| d.name.as_str());
                        if inp.count > 1 { format!("{}x {n}", inp.count) } else { n.to_string() }
                    })
                    .collect();
                CraftRecipeView {
                    index: i as u16,
                    id: r.id.clone(),
                    name: r.name.clone(),
                    discipline: r.discipline.label().to_string(),
                    summary: inputs_desc.join(" + "),
                    ready: reason.is_none(),
                    blocked_reason: reason,
                }
            })
            .collect()
    }

    /// Available enchantments the protagonist could inscribe.
    pub fn enchantments_view(&self) -> Vec<EnchantmentView> {
        let player = self
            .world()
            .iter_entities()
            .filter(|e| e.contains::<DirectPlayerControl>())
            .min_by_key(|e| e.get::<StableId>().map(|s| s.0))
            .map(|e| e.id());
        let reg = self.content();
        sorted_enchantments(reg)
            .into_iter()
            .enumerate()
            .map(|(i, e)| {
                let (pack, chest) = player.map_or((0, 0), |p| count_craft_material(self.world(), p, &e.catalyst));
                let have = pack.saturating_add(chest) > 0;
                let cname = reg.items.get(&e.catalyst).map_or(e.catalyst.as_str(), |d| d.name.as_str());
                EnchantmentView {
                    index: i as u16,
                    name: e.name.clone(),
                    summary: format!("{} ({cname})", format_enchantment_summary(e)),
                    ready: have,
                }
            })
            .collect()
    }

    /// Ripe or growing crop on `pos`, if any.
    pub fn crop_at(&mut self, pos: GridPos) -> Option<(Entity, String, bool)> {
        let mut q = self.world_mut().query::<(Entity, &GridPos, &DisplayName, &SpiritCrop)>();
        q.iter(self.world())
            .find(|(_, p, _, _)| **p == pos)
            .map(|(e, _, dn, sc)| (e, dn.0.clone(), sc.growth >= MATURE_CROP_GROWTH))
    }

    /// Inspect, water, or infuse a planted `SpiritCrop` with a spirit stone.
    pub fn crop_action(&mut self, crop: Entity, act: CropAction) -> Result<String, String> {
        self.crop_action_inner(crop, act, true)
    }

    pub(crate) fn crop_action_inner(&mut self, crop: Entity, act: CropAction, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let cpos = self.world().get::<GridPos>(crop).copied().ok_or("Crop not found.")?;
        let sc = self.world().get::<SpiritCrop>(crop).cloned().ok_or("Nothing planted there.")?;
        let crop_sid = self.world().get::<StableId>(crop).map_or(0, |s| s.0);
        let bonuses = crop_environment_bonuses(self.world(), cpos);
        let hname = self
            .content()
            .items
            .get(&sc.herb_id)
            .map_or_else(|| sc.herb_id.clone(), |d| d.name.clone());
        let pct = ((sc.growth as u32 * 100) / MATURE_CROP_GROWTH as u32).min(100);
        let mut_chance = (bonuses.mutation_pct
            + if sc.watered { 12 } else { 0 }
            + if sc.spirit_infused { 18 } else { 0 })
            .min(85);
        match act {
            CropAction::Inspect => {
                let srcs = if bonuses.sources.is_empty() {
                    "Plain Soil".to_string()
                } else {
                    bonuses.sources.join(", ")
                };
                let mut flags = Vec::new();
                if sc.watered {
                    flags.push("Watered");
                }
                if sc.spirit_infused {
                    flags.push("Spirit-Infused");
                }
                if sc.mutated {
                    flags.push("Mutant Bloom");
                }
                let state = if flags.is_empty() { "Untended".to_string() } else { flags.join(", ") };
                let msg = format!(
                    "{hname} ({pct}%, {state}). Soil & Aura: {srcs} (+{} growth/tick, {mut_chance}% mutant odds).",
                    1 + bonuses.step_bonus + u8::from(sc.watered) + u8::from(sc.spirit_infused)
                );
                Ok(msg)
            }
            CropAction::Water => {
                if ppos.chebyshev(cpos) > 1 {
                    return Err("Step beside the spirit herb to water it.".to_string());
                }
                if sc.growth >= MATURE_CROP_GROWTH {
                    return Err(format!("The {hname} is already ripe for harvest."));
                }
                if sc.watered {
                    return Err(format!("The {hname} soil is already freshly watered."));
                }
                if let Some(mut comp) = self.world_mut().get_mut::<SpiritCrop>(crop) {
                    comp.watered = true;
                    comp.growth = (comp.growth + 2).min(MATURE_CROP_GROWTH);
                }
                crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::Farming, 2);
                let mut msg = format!("You water the {hname}; cool dew sinks into its roots (+2 growth).");
                if let Some((bname, mutated)) = bloom_crop_if_ripe(self.world_mut(), crop, cpos, true) {
                    msg = if mutated {
                        format!("Dew awakens a golden mutant bloom! Your crop ripens into {bname}!")
                    } else {
                        format!("Your watering brings the {bname} to full ripeness!")
                    };
                }
                push_log_seen(self.world_mut(), &[player], msg.clone());
                if record && crop_sid != 0 {
                    self.push_replay(crate::save::ReplayCommand::CropAction { crop: crop_sid, act });
                }
                Ok(msg)
            }
            CropAction::InfuseSpiritStone => {
                if ppos.chebyshev(cpos) > 1 {
                    return Err("Step beside the spirit herb to infuse it.".to_string());
                }
                if sc.growth >= MATURE_CROP_GROWTH {
                    return Err(format!("The {hname} is already ripe for harvest."));
                }
                if sc.spirit_infused {
                    return Err(format!("The {hname} is already glowing with infused spirit qi."));
                }
                let (pack, chest) = count_craft_material(self.world(), player, "spirit_stone");
                if pack + chest < 1 {
                    return Err("Need 1 Spirit Stone to infuse this crop.".to_string());
                }
                consume_craft_materials(self.world_mut(), player, "spirit_stone", 1);
                if let Some(mut comp) = self.world_mut().get_mut::<SpiritCrop>(crop) {
                    comp.spirit_infused = true;
                    comp.growth = (comp.growth + 4).min(MATURE_CROP_GROWTH);
                }
                crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::Farming, 4);
                push_craft_vfx(self.world_mut(), crop, "qi_bloom", 28, None);
                let mut msg = format!("You crumble a Spirit Stone over the {hname}; jade qi surges through it (+4 growth).");
                if let Some((bname, mutated)) = bloom_crop_if_ripe(self.world_mut(), crop, cpos, true) {
                    msg = if mutated {
                        format!("Spirit qi triggers a golden mutation! Your crop blooms into {bname}!")
                    } else {
                        format!("Spirit qi forces the {bname} into full bloom!")
                    };
                }
                push_log_seen(self.world_mut(), &[player], msg.clone());
                if record && crop_sid != 0 {
                    self.push_replay(crate::save::ReplayCommand::CropAction { crop: crop_sid, act });
                }
                Ok(msg)
            }
        }
    }

    /// True if a deployed Teleport Beacon sits beside `pos`.
    pub fn on_teleport_beacon(&mut self, pos: GridPos) -> bool {
        let reg = self.content().clone();
        let mut q = self.world_mut().query::<(&GridPos, &PlacedFormation)>();
        q.iter(self.world()).any(|(p, pf)| {
            p.chebyshev(pos) <= 1
                && reg.formations.get(&pf.def_id).is_some_and(|d| d.kind == FormationKind::TeleportBeacon)
        })
    }

    /// Unified right-click management for ANY deployed `PlacedFormation` (Inspect, Recharge, Dismantle, Beacon, Crack Array Eye).
    pub fn formation_action(&mut self, array: Entity, act: FormationAction) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let apos = self.world().get::<GridPos>(array).copied().ok_or("Formation not found.")?;
        let pf = self.world().get::<PlacedFormation>(array).cloned().ok_or("Not a deployed formation.")?;
        let def = self
            .content()
            .formations
            .get(&pf.def_id)
            .cloned()
            .ok_or("Unknown formation definition.")?;
        if ppos.chebyshev(apos) > def.radius + 2 {
            return Err("Move closer to manipulate this array.".to_string());
        }
        let arr_sid = self.world().get::<StableId>(array).map_or(0, |s| s.0);
        let arr_lv = crate::skills::skill_level(self.world(), player, crate::skills::SkillId::ArrayComprehension);
        let msg = match act {
            FormationAction::Inspect => {
                let res_tags: Vec<&str> = detect_grand_resonances(self.world())
                    .into_iter()
                    .filter(|(_, ns)| ns.iter().any(|(e, _)| *e == array))
                    .map(|(r, _)| r.label())
                    .collect();
                let res_str = if res_tags.is_empty() {
                    String::new()
                } else {
                    format!(" | Resonance: {}", res_tags.join(", "))
                };
                let status = if pf.hostile_array {
                    " [HOSTILE ARRAY EYE]"
                } else if pf.ancient_seal {
                    " [Ancient Seal]"
                } else {
                    ""
                };
                let charge_str = match def.kind {
                    FormationKind::SealingArray => format!("Stones: {}", pf.spirit_stones),
                    FormationKind::IllusionVeil | FormationKind::LightningRod | FormationKind::SealingCage | FormationKind::LightningTrap => {
                        format!("Charges: {}", pf.charges)
                    }
                    _ => "Passive".to_string(),
                };
                format!(
                    "{}{status}: radius {}, base {}, skill Lv.{}, {}{res_str}",
                    def.name, def.radius, def.power, pf.array_skill, charge_str
                )
            }
            FormationAction::Recharge(n) => {
                if pf.hostile_array {
                    return Err("You cannot recharge an enemy array.".to_string());
                }
                let count = n.max(1);
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.spend(CurrencyKind::SpiritStone, count));
                if !paid {
                    return Err(format!("Need {count} low-grade Spirit Stone(s) to recharge {}.", def.name));
                }
                let detail = if let Some(mut pfm) = self.world_mut().get_mut::<PlacedFormation>(array) {
                    match def.kind {
                        FormationKind::SealingArray => {
                            let gain = count * 10 + (arr_lv as u32) * 2;
                            pfm.spirit_stones = pfm.spirit_stones.saturating_add(gain);
                            format!("Stones: {}", pfm.spirit_stones)
                        }
                        FormationKind::IllusionVeil => {
                            let gain = (count * 6).min(24) as u8;
                            pfm.charges = pfm.charges.saturating_add(gain).min(30);
                            format!("Charges: {}", pfm.charges)
                        }
                        FormationKind::LightningRod | FormationKind::SealingCage => {
                            let gain = (count * 2).min(6) as u8;
                            pfm.charges = pfm.charges.saturating_add(gain).min(8);
                            format!("Charges: {}", pfm.charges)
                        }
                        FormationKind::LightningTrap => {
                            pfm.charges = pfm.charges.saturating_add(count.min(4) as u8).min(5);
                            format!("Surges: {}", pfm.charges)
                        }
                        _ => "Stabilized".to_string(),
                    }
                } else {
                    "Stabilized".to_string()
                };
                crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::ArrayComprehension, 2);
                format!("Recharged {} ({detail}).", def.name)
            }
            FormationAction::Dismantle => {
                if pf.ancient_seal {
                    return Err("Ancient seals cannot be dismantled casually.".to_string());
                }
                if pf.hostile_array {
                    return Err("Crack this hostile Array Eye instead of packing it up.".to_string());
                }
                let flag_id = formation_flag_item_for(self.world(), &pf.def_id);
                if self.world().get_entity(array).is_ok() {
                    self.world_mut().despawn(array);
                }
                let _ = self.spawn_item_entity(&flag_id, None).map(|item| {
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(item);
                    }
                });
                format!("Packed up {} and recovered [{flag_id}].", def.name)
            }
            FormationAction::ActivateBeacon => {
                use_teleport_array(self.world_mut(), player)?;
                "Space folds around you between the linked beacons!".to_string()
            }
            FormationAction::CrackArrayEye => {
                if !pf.hostile_array {
                    return Err("That formation is not a hostile Array Eye.".to_string());
                }
                let odds = (45 + arr_lv as u32 * 4).clamp(45, 100);
                let ok = self.world_mut().resource_mut::<crate::rng::SimRng>().chance(odds);
                if ok {
                    if self.world().get_entity(array).is_ok() {
                        self.world_mut().despawn(array);
                    }
                    let drop_n = 1 + if self.world_mut().resource_mut::<crate::rng::SimRng>().chance(50) { 1 } else { 0 };
                    if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                        w.add(CurrencyKind::SpiritStone, drop_n);
                    }
                    if let Some(mut dm) = self.world_mut().get_mut::<DaoMastery>(player) {
                        *dm.daos.entry("seal".to_string()).or_insert(0) += 15;
                    }
                    crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::ArrayComprehension, 6);
                    if let Some(mut pq) = self.world_mut().get_resource_mut::<crate::scene_popups::ScenePopupQueue>() {
                        pq.push_floating(apos, "ARRAY EYE SHATTERED!", "breakthrough");
                        pq.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
                            cx: apos.x,
                            cy: apos.y,
                            cells: vec![(apos.x, apos.y)],
                            motif: "ink_seal".to_string(),
                            color_slot: 29,
                            shockwave: true,
                        });
                    }
                    format!("Cracked the Array Eye of {}! Salvaged {drop_n} Spirit Stone(s) and +15 Seal Dao insight.", def.name)
                } else {
                    if let Some(mut hp) = self.world_mut().get_mut::<Health>(player) {
                        hp.current = (hp.current - 6).max(1);
                    }
                    if let Some(mut pq) = self.world_mut().get_resource_mut::<crate::scene_popups::ScenePopupQueue>() {
                        pq.push_floating(ppos, "ARRAY BACKLASH! -6", "danger");
                    }
                    format!("Your probe misfires against {}'s Array Eye (-6 HP backlash, {odds}% odds).", def.name)
                }
            }
        };
        if !matches!(act, FormationAction::Inspect | FormationAction::ActivateBeacon) {
            self.push_replay(crate::save::ReplayCommand::FormationAction { array: arr_sid, act });
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Socket a spirit stone or beast core directly by item id (draws from pack, pouch, or nearby chests).
    pub fn socket_item_by_kind(&mut self, item: Entity, gem_kind: &str) -> Result<String, String> {
        self.socket_item_by_kind_inner(item, gem_kind, true)
    }

    pub(crate) fn socket_item_by_kind_inner(&mut self, item: Entity, gem_kind: &str, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        if !actor_holds_item(self.world(), player, item) {
            return Err("You don't hold that item.".to_string());
        }
        let item_sid = self.world().get::<StableId>(item).map_or(0, |s| s.0);
        let cur_len = self
            .world()
            .get::<ItemInstance>(item)
            .ok_or("That item has no socket setting.")?
            .sockets
            .len();
        if cur_len >= 2 {
            return Err("Both spirit sockets on that treasure are already filled.".to_string());
        }
        let gem_name = {
            let def = self
                .content()
                .items
                .get(gem_kind)
                .ok_or("Unknown stone or beast core.")?;
            if def.socket_bonus_damage <= 0 && def.socket_bonus_armor <= 0 && def.socket_resonance_pct <= 0 {
                return Err("Only spirit stones or beast cores can be socketed.".to_string());
            }
            def.name.clone()
        };
        let (pack, chest) = count_craft_material(self.world(), player, gem_kind);
        if pack.saturating_add(chest) == 0 {
            return Err(format!("No unlocked {gem_name} found in bag, pouch, or nearby chests."));
        }
        consume_craft_materials(self.world_mut(), player, gem_kind, 1);
        if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(item) {
            inst.sockets.push(gem_kind.to_string());
        }
        crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::FurnaceTamer, 1);
        crate::cultivation::recompute_stats(self.world_mut(), player);
        push_craft_vfx(self.world_mut(), player, "jade_spark", 22, None);
        let item_name = crate::items::display_name(self.world(), item);
        let msg = format!("Seated {gem_name} into {item_name}!");
        push_log(self.world_mut(), msg.clone());
        if record && item_sid > 0 {
            self.push_replay(crate::save::ReplayCommand::SocketItemByKind {
                item: item_sid,
                gem_kind: gem_kind.to_string(),
            });
        }
        Ok(msg)
    }

    /// Remove a socketed spirit stone or beast core and return it to pouch/bag (free near anvil/desk, else 1 SS).
    pub fn unsocket_gem(&mut self, item: Entity, slot_idx: usize) -> Result<String, String> {
        self.unsocket_gem_inner(item, slot_idx, true)
    }

    pub(crate) fn unsocket_gem_inner(&mut self, item: Entity, slot_idx: usize, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        if !actor_holds_item(self.world(), player, item) {
            return Err("You don't hold that item.".to_string());
        }
        let item_sid = self.world().get::<StableId>(item).map_or(0, |s| s.0);
        let inst_len = self
            .world()
            .get::<ItemInstance>(item)
            .ok_or("That item has no socket setting.")?
            .sockets
            .len();
        if slot_idx >= inst_len {
            return Err("Socket slot is empty.".to_string());
        }
        let free = has_nearby_forge_station(self.world_mut(), player);
        if !free {
            let (pack, chest) = count_craft_material(self.world(), player, "spirit_stone");
            if pack.saturating_add(chest) == 0 {
                return Err("Unsocketing away from an Anvil/Desk requires 1 Spirit Stone.".to_string());
            }
            consume_craft_materials(self.world_mut(), player, "spirit_stone", 1);
        }
        let gem_id = self
            .world_mut()
            .get_mut::<ItemInstance>(item)
            .map(|mut inst| inst.sockets.remove(slot_idx))
            .ok_or("Failed to unsocket.")?;
        let gem_name = self
            .content()
            .items
            .get(&gem_id)
            .map_or_else(|| gem_id.clone(), |d| d.name.clone());
        if let Some(ck) = CurrencyKind::from_item_id(&gem_id) {
            if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                w.add(ck, 1);
            }
        } else if let Some(spawned) = crate::items::spawn_standard_item(self.world_mut(), &gem_id)
            && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
        {
            inv.items.push(spawned);
        }
        crate::cultivation::recompute_stats(self.world_mut(), player);
        let item_name = crate::items::display_name(self.world(), item);
        let fee_note = if free { "" } else { " (1 Spirit Stone)" };
        let msg = format!("Unsocketed {gem_name} from {item_name}{fee_note}.");
        push_log(self.world_mut(), msg.clone());
        if record && item_sid > 0 {
            self.push_replay(crate::save::ReplayCommand::UnsocketGem {
                item: item_sid,
                slot_idx: slot_idx as u8,
            });
        }
        Ok(msg)
    }

    /// Erase an inscribed rune from an item (free near anvil/desk, else 1 SS).
    pub fn erase_inscription(&mut self, item: Entity, slot_idx: usize) -> Result<String, String> {
        self.erase_inscription_inner(item, slot_idx, true)
    }

    pub(crate) fn erase_inscription_inner(&mut self, item: Entity, slot_idx: usize, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        if !actor_holds_item(self.world(), player, item) {
            return Err("You don't hold that item.".to_string());
        }
        let item_sid = self.world().get::<StableId>(item).map_or(0, |s| s.0);
        let inst_len = self
            .world()
            .get::<ItemInstance>(item)
            .ok_or("That item cannot bear inscriptions.")?
            .enchantments
            .len();
        if slot_idx >= inst_len {
            return Err("Inscription slot is empty.".to_string());
        }
        let free = has_nearby_forge_station(self.world_mut(), player);
        if !free {
            let (pack, chest) = count_craft_material(self.world(), player, "spirit_stone");
            if pack.saturating_add(chest) == 0 {
                return Err("Erasing a rune away from an Anvil/Desk requires 1 Spirit Stone.".to_string());
            }
            consume_craft_materials(self.world_mut(), player, "spirit_stone", 1);
        }
        let enc_id = self
            .world_mut()
            .get_mut::<ItemInstance>(item)
            .map(|mut inst| inst.enchantments.remove(slot_idx))
            .ok_or("Failed to erase inscription.")?;
        let enc_name = self
            .content()
            .enchantments
            .get(&enc_id)
            .map_or_else(|| enc_id.clone(), |d| d.name.clone());
        crate::cultivation::recompute_stats(self.world_mut(), player);
        let item_name = crate::items::display_name(self.world(), item);
        let fee_note = if free { "" } else { " (1 Spirit Stone)" };
        let msg = format!("Erased {enc_name} from {item_name}{fee_note}.");
        push_log(self.world_mut(), msg.clone());
        if record && item_sid > 0 {
            self.push_replay(crate::save::ReplayCommand::EraseInscription {
                item: item_sid,
                slot_idx: slot_idx as u8,
            });
        }
        Ok(msg)
    }

    /// Safely salvage unlocked Crude/Common weapons & armor in the player's bag into raw scrap.
    /// Strictly skips equipped gear, `[LOCKED]` items, `[CURIO]` relics, set pieces, and unique relics.
    pub fn salvage_unlocked_junk(&mut self) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let carried = self
            .world()
            .get::<Inventory>(player)
            .map(|i| i.items.clone())
            .unwrap_or_default();
        let reg = self.content().clone();
        let mut to_salvage: Vec<(Entity, &'static str)> = Vec::new();
        for e in carried {
            if crate::storage_stacking::item_locked(self.world(), e) {
                continue;
            }
            let Some(def) = crate::items::item_def(self.world(), e) else { continue };
            if !matches!(def.category, crate::content::ItemCategory::Weapon | crate::content::ItemCategory::Armor) {
                continue;
            }
            if def.set_id.is_some() || def.unique_relic || def.container_kind.is_some() {
                continue;
            }
            let inst = self.world().get::<ItemInstance>(e);
            if inst.is_some_and(|i| i.curio.is_some() || i.history.is_some() || i.refinement > 0) {
                continue;
            }
            let q_id = inst.map_or("common", |i| i.quality.as_str());
            if !matches!(q_id, "crude" | "common") {
                continue;
            }
            let scrap_id = match def.category {
                crate::content::ItemCategory::Weapon => {
                    let mat = inst.and_then(|i| i.material_id.as_deref()).unwrap_or("");
                    if mat.contains("wood") || mat.contains("bamboo") || mat.contains("timber") {
                        "timber_plank"
                    } else {
                        "spirit_iron_ore"
                    }
                }
                crate::content::ItemCategory::Armor => {
                    let mat = inst.and_then(|i| i.material_id.as_deref()).unwrap_or("");
                    if mat.contains("iron") || mat.contains("bronze") || mat.contains("steel") {
                        "spirit_iron_ore"
                    } else {
                        "raw_spirit_silk"
                    }
                }
                _ => "spirit_iron_ore",
            };
            let chosen = if reg.items.contains_key(scrap_id) {
                scrap_id
            } else if reg.items.contains_key("spirit_iron_ore") {
                "spirit_iron_ore"
            } else {
                continue;
            };
            to_salvage.push((e, chosen));
        }
        if to_salvage.is_empty() {
            return Err("No unlocked Crude/Common junk gear to salvage (locked, curio, set, refined & unique items are protected).".to_string());
        }
        let mut gained: std::collections::BTreeMap<&'static str, u32> = std::collections::BTreeMap::new();
        let salvaged_count = to_salvage.len();
        for (e, scrap_id) in to_salvage {
            if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                inv.items.retain(|&x| x != e);
            }
            if let Ok(em) = self.world_mut().get_entity_mut(e) {
                em.despawn();
            }
            if let Some(scrap) = crate::items::spawn_standard_item(self.world_mut(), scrap_id) {
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                    inv.items.push(scrap);
                }
                *gained.entry(scrap_id).or_default() += 1;
            }
        }
        let summary = gained
            .into_iter()
            .map(|(id, n)| {
                let name = reg.items.get(id).map_or(id, |d| d.name.as_str());
                format!("{n}x {name}")
            })
            .collect::<Vec<_>>()
            .join(", ");
        let msg = format!("Salvaged {salvaged_count} junk gear piece(s) into {summary}.");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
