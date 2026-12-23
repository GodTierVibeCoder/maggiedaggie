//! M5 Cultivation Crafts & Treasures:
//! - Alchemy (cauldrons, special flames, pill toxicity, rolled quality & grade boost)
//! - Forging, +1..+9 Refinement, Enchantments, Sockets, Blood-Binding & Artifact Spirits
//! - Storage pouches/rings, Deployable Formations, Herb Farming, Beast Taming, Puppetry

use crate::components::*;
use crate::content::{ContentRegistry, CraftDiscipline, EnchantmentDef, FormationKind, QualityDef, RecipeDef};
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
        if count_inventory_item(world, actor, &inp.item) < inp.count {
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
        consume_inventory_items(world, actor, &inp.item, inp.count);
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

fn find_refinement_catalyst(world: &World, actor: Entity) -> Option<(Entity, String)> {
    let inv = world.get::<Inventory>(actor)?;
    for &id in ["spirit_stone", "spirit_iron_ore", "mid_spirit_stone"].iter() {
        if let Some(&e) = inv.items.iter().find(|e| world.get::<ItemKind>(**e).is_some_and(|k| k.0 == id)) {
            return Some((e, id.to_string()));
        }
    }
    None
}

fn refine_item(world: &mut World, actor: Entity, item: Entity) -> Result<(), String> {
    if !world.get::<Inventory>(actor).is_some_and(|i| i.items.contains(&item))
        && world.get::<Body>(actor).and_then(|b| b.part_holding(item)).is_none()
    {
        return Err("You don't hold that item.".to_string());
    }
    let cur = world.get::<ItemInstance>(item).map(|i| i.refinement).ok_or("That item cannot be refined.")?;
    if cur >= 9 {
        return Err("That treasure is already refined to +9.".to_string());
    }
    if let Some((cat_e, _)) = find_refinement_catalyst(world, actor) {
        if let Some(mut inv) = world.get_mut::<Inventory>(actor) {
            inv.items.retain(|e| *e != cat_e);
        }
        if let Ok(ent) = world.get_entity_mut(cat_e) {
            ent.despawn();
        }
    } else if world.get_mut::<Wallet>(actor).is_some_and(|mut w| w.spend(CurrencyKind::SpiritStone, 1) || w.spend(CurrencyKind::MidSpiritStone, 1)) {
        // Paid directly from weightless pouch.
    } else {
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
    if count_inventory_item(world, actor, &enc.catalyst) == 0 {
        let cname = world.resource::<ContentRegistry>().items.get(&enc.catalyst).map_or(enc.catalyst.as_str(), |d| d.name.as_str());
        return Err(format!("Inscribing {} requires a {cname}.", enc.name));
    }
    consume_inventory_items(world, actor, &enc.catalyst, 1);
    if let Some(mut inst) = world.get_mut::<ItemInstance>(item) {
        inst.enchantments.push(enc.id.clone());
    }
    crate::cultivation::gain_soul_exp(world, actor, 6);
    let name = crate::items::display_name(world, item);
    push_log_seen(world, &[actor], format!("Runes flare across the metal, {} is complete ({name})!", enc.name));
    Ok(())
}

fn socket_item(world: &mut World, actor: Entity, item: Entity, gem: Entity) -> Result<(), String> {
    if item == gem {
        return Err("Choose a weapon/armor piece and a gem or beast core.".to_string());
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
        .is_some_and(|d| d.socket_bonus_damage > 0 || d.socket_bonus_armor > 0);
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
    let name = crate::items::display_name(world, item);
    push_log_seen(world, &[actor], format!("You seat the core cleanly into its setting ({name})!"));
    Ok(())
}

fn blood_bind(world: &mut World, actor: Entity, item: Entity) -> Result<(), String> {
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
    if let Some(mut h) = world.get_mut::<Health>(actor) {
        h.current -= 4;
    }
    if let Some(mut inst) = world.get_mut::<ItemInstance>(item) {
        inst.bound_to = Some(actor_id.0);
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
        }
        push_log_seen(world, &[actor], format!("Your blood wakes a slumbering Artifact Spirit inside {item_name}: {spirit_name}!"));
    } else {
        push_log_seen(world, &[actor], format!("Drops of blood sink into {item_name}; it hums at your pulse."));
    }
    Ok(())
}

fn commune_spirit(world: &mut World, actor: Entity, item: Entity) -> Result<(), String> {
    let spirit_sid = world
        .get::<ItemInstance>(item)
        .and_then(|i| i.spirit_id)
        .map(StableId)
        .ok_or("This treasure holds no awakened spirit yet (blood-bind a Spirit-grade or +4+ relic).")?;
    let actor_sid = world.get::<StableId>(actor).copied().ok_or("No identity.")?;
    let now = world.resource::<GameTime>().ticks;
    let s_name = {
        let mut g = world.resource_mut::<SocialGraph>();
        g.remember(
            spirit_sid,
            actor_sid,
            Memory {
                tick: now,
                reason: "communed in dao contemplation".to_string(),
                opinion: 12,
                fades: true,
            },
        );
        g.names.get(&spirit_sid.0).cloned().unwrap_or_else(|| "the artifact spirit".to_string())
    };
    crate::cultivation::gain_soul_exp(world, actor, 4);
    push_log_seen(world, &[actor], format!("{s_name} answers in warm resonance within your sea of consciousness."));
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
    if let Ok(ent) = world.get_entity_mut(crop) {
        ent.despawn();
    }
    let farm_lv = crate::skills::skill_level(world, actor, crate::skills::SkillId::Farming);
    let farm_pwr = crate::skills::effective_skill_power(farm_lv);
    let qty = 2 + (farm_pwr / 12).min(4) as usize;
    for _ in 0..qty {
        let _ = spawn_crafted_item(world, actor, &sc.herb_id, 10 + farm_pwr);
    }
    let mut bonus_note = String::new();
    if farm_lv >= 25 && world.resource::<crate::content::ContentRegistry>().items.contains_key("spirit_herb_seed") {
        let _ = spawn_crafted_item(world, actor, "spirit_herb_seed", 0);
        bonus_note = " + 1 bonus spirit seed".to_string();
    }
    crate::skills::practice(world, actor, crate::skills::SkillId::Farming, 4);
    let hname = world.resource::<ContentRegistry>().items.get(&sc.herb_id).map_or(sc.herb_id.as_str(), |d| d.name.as_str());
    push_log_seen(world, &[actor], format!("You harvest {qty} vibrant {hname}{bonus_note}!"));
    Ok(())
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
    push_log_seen(world, &[actor], "Silver array lines flash, space folds around you!");
    Ok(())
}

/// Deploy a formation flag at `actor`'s position.
pub fn deploy_formation(world: &mut World, actor: Entity, def_id: &str) -> Result<String, String> {
    let pos = world.get::<GridPos>(actor).copied().ok_or("Cannot deploy here.")?;
    let def = world.resource::<ContentRegistry>().formations.get(def_id).cloned().ok_or("Unknown formation.")?;
    let owner_id = world.get::<StableId>(actor).map_or(0, |s| s.0);
    let sid = alloc_stable_id(world);
    let charges = if matches!(def.kind, FormationKind::LightningRod | FormationKind::SealingCage) { 3 } else { 0 };
    let spirit_stones = if def.kind == FormationKind::SealingArray {
        (def.power.max(10) as u32) + crate::skills::skill_level(world, actor, crate::skills::SkillId::ArrayComprehension) as u32 * 4
    } else {
        0
    };
    let sprite = match def.id.as_str() {
        "spirit_gathering_array" => "spirit_array_flag",
        "defensive_ward_array" => "ward_array_flag",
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
        },
    ));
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
        SpiritCrop { herb_id: herb_id.to_string(), growth: start_growth },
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
                crate::skills::LearnedSkills::default(),
            ),
        ))
        .id();
    crate::cultivation::recompute_stats(world, p_ent);
    Ok(def.name)
}

/// Attempt to tame a weakened beast when hit with a `beast_contract_talisman`.
pub fn try_tame_beast(world: &mut World, thrower: Entity, victim: Entity) -> bool {
    let Some(t_id) = world.get::<StableId>(thrower).map(|s| s.0) else { return false };
    let is_beast = world.get::<Faction>(victim).is_some_and(|f| f.0 == "beasts");
    let weak = world.get::<Health>(victim).is_some_and(|h| h.current * 100 <= h.max * 45);
    let (v_name, _) = label(world, victim);
    if !is_beast {
        push_log_seen(world, &[thrower, victim], format!("The beast contract ignores {v_name}."));
        return false;
    }
    if !weak {
        push_log_seen(world, &[thrower, victim], format!("{} resists the seal, weaken it below 45% HP first!", capitalize(&v_name)));
        return false;
    }
    let faction = world.get::<Faction>(thrower).map_or_else(|| "jianghu".to_string(), |f| f.0.clone());
    world
        .entity_mut(victim)
        .remove::<(HostileAi, NeutralAi)>()
        .insert((Faction(faction), Companion { leader: t_id }));
    push_log_seen(world, &[thrower, victim], format!("Crimson script sinks into {}'s brow, it bows as your bonded spirit beast!", v_name));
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
        .and_then(|m| reg.methods.get(m))
        .map(|m| m.element);
    let mut med_pct = 0i32;
    let mut ward_armor = 0i32;
    for arch in world.archetypes().iter().filter(|a| a.contains(pf_id)) {
        for arch_e in arch.entities() {
            let e = arch_e.id();
            if let (Some(fpos), Some(pf)) = (world.get::<GridPos>(e), world.get::<PlacedFormation>(e))
                && let Some(def) = reg.formations.get(&pf.def_id)
                && pos.chebyshev(*fpos) <= def.radius
            {
                match def.kind {
                    FormationKind::SpiritGathering => {
                        let eff = match (def.element, actor_elem) {
                            (Some(fe), Some(ae)) if fe == ae => def.power + 20,
                            (Some(fe), Some(ae)) if fe.generates() == ae => def.power + 10,
                            (Some(fe), Some(ae)) if fe.overcomes() == ae || ae.overcomes() == fe => (def.power - 15).max(5),
                            _ => def.power,
                        };
                        med_pct = med_pct.max(eff);
                    }
                    FormationKind::DefensiveWard => ward_armor += def.power,
                    _ => {}
                }
            }
        }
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

    // 2. Crops grow every 8 ticks (twice as fast near a SpiritSpring).
    if ticks.is_multiple_of(8) {
        let crop_entities: Vec<(Entity, GridPos, String)> = {
            let mut q = world.query::<(Entity, &GridPos, &SpiritCrop)>();
            q.iter(world).map(|(e, p, s)| (e, *p, s.herb_id.clone())).collect()
        };
        if !crop_entities.is_empty() {
            let springs: Vec<GridPos> = world
                .resource::<SurfaceMap>()
                .0
                .iter()
                .filter(|(_, c)| c.kind == SurfaceKind::SpiritSpring)
                .map(|(p, _)| *p)
                .collect();
            let reg = world.resource::<ContentRegistry>().clone();
            for (ce, pos, herb_id) in crop_entities {
                let near_spring = springs.iter().any(|sp| sp.chebyshev(pos) <= 2);
                let step = (if near_spring { 2 } else { 1 }) + crate::species::plant_growth_boost_at(world, pos) as u8;
                let matured = if let Some(mut crop) = world.get_mut::<SpiritCrop>(ce) {
                    let was_ready = crop.growth >= MATURE_CROP_GROWTH;
                    crop.growth = (crop.growth + step).min(MATURE_CROP_GROWTH);
                    !was_ready && crop.growth >= MATURE_CROP_GROWTH
                } else {
                    false
                };
                if matured {
                    let hname = reg.items.get(&herb_id).map_or(herb_id.as_str(), |d| d.name.as_str());
                    if let Some(mut dn) = world.get_mut::<DisplayName>(ce) {
                        dn.0 = format!("ripe {hname}");
                    }
                    if let Some(mut app) = world.get_mut::<Appearance>(ce) {
                        app.palette_index = 27;
                    }
                    push_log_seen(world, &[ce], format!("Your planted {hname} is ripe for harvest!"));
                }
            }
        }
    }

    // 3. Lightning Trap formations snap at nearby hostiles.
    let traps_raw: Vec<(Entity, GridPos, String)> = {
        let mut q = world.query::<(Entity, &GridPos, &PlacedFormation)>();
        q.iter(world).map(|(e, p, pf)| (e, *p, pf.def_id.clone())).collect()
    };
    let traps: Vec<(Entity, GridPos, i32, i32)> = {
        let reg = world.resource::<ContentRegistry>();
        traps_raw
            .into_iter()
            .filter_map(|(e, p, def_id)| {
                let d = reg.formations.get(&def_id)?;
                (d.kind == FormationKind::LightningTrap).then_some((e, p, d.radius, d.power))
            })
            .collect()
    };
    for (te, tpos, radius, power) in traps {
        let target: Option<Entity> = {
            let mut q = world.query_filtered::<(Entity, &GridPos), (With<HostileAi>, Without<Dead>)>();
            q.iter(world).find(|(_, p)| p.chebyshev(tpos) <= radius).map(|(e, _)| e)
        };
        if let Some(victim) = target {
            let (vname, _) = label(world, victim);
            let pierce_tag = if power >= 35 { " [Array Pierces Weiya!]" } else { "" };
            push_log_seen(
                world,
                &[victim],
                format!("A hidden thunder array detonates beneath {} for {power} damage!{pierce_tag}", vname),
            );
            if let Some(vpos) = world.get::<GridPos>(victim).copied()
                && let Some(mut q) = world.get_resource_mut::<crate::scene_popups::ScenePopupQueue>()
            {
                q.push_floating(
                    vpos,
                    format!("-{power}{}", if power >= 35 { " (Array!)" } else { "" }),
                    if power >= 35 { "pierce" } else { "dmg" },
                );
            }
            world.resource_mut::<EventQueue>().push(SimEvent::Damage { target: victim, source: None, amount: power });
            if let Ok(ent) = world.get_entity_mut(te) {
                ent.despawn();
            }
        }
    }

    crate::oaths::tick_obsession_and_tablets(world);
    crate::organs::tick_corpses_and_stolen_qi(world);
    crate::sealing::tick_sealing_arrays(world);
    crate::mishaps::tick_mishaps_and_pills(world);
}

/// Immediately ripen all crops (called when a year passes during Seclusion).
pub fn mature_crops_on_floor(world: &mut World) {
    let reg = world.resource::<ContentRegistry>().clone();
    let list: Vec<(Entity, String)> = {
        let mut q = world.query::<(Entity, &SpiritCrop)>();
        q.iter(world).map(|(e, c)| (e, c.herb_id.clone())).collect()
    };
    for (ce, herb_id) in list {
        if let Some(mut crop) = world.get_mut::<SpiritCrop>(ce) {
            crop.growth = MATURE_CROP_GROWTH;
        }
        let hname = reg.items.get(&herb_id).map_or(herb_id.as_str(), |d| d.name.as_str());
        if let Some(mut dn) = world.get_mut::<DisplayName>(ce) {
            dn.0 = format!("ripe {hname}");
        }
        if let Some(mut app) = world.get_mut::<Appearance>(ce) {
            app.palette_index = 27;
        }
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
                        let have = player.map_or(0, |p| count_inventory_item(world, p, &inp.item));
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
                let have = player.is_some_and(|p| count_inventory_item(self.world(), p, &e.catalyst) > 0);
                let cname = reg.items.get(&e.catalyst).map_or(e.catalyst.as_str(), |d| d.name.as_str());
                EnchantmentView {
                    index: i as u16,
                    name: e.name.clone(),
                    summary: format!("+{} dmg / +{} arm ({cname})", e.bonus_damage, e.bonus_armor),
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

    /// True if a deployed Teleport Beacon sits beside `pos`.
    pub fn on_teleport_beacon(&mut self, pos: GridPos) -> bool {
        let reg = self.content().clone();
        let mut q = self.world_mut().query::<(&GridPos, &PlacedFormation)>();
        q.iter(self.world()).any(|(p, pf)| {
            p.chebyshev(pos) <= 1
                && reg.formations.get(&pf.def_id).is_some_and(|d| d.kind == FormationKind::TeleportBeacon)
        })
    }
}
