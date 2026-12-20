use super::*;

// ---------------------------------------------------------------------------
// Techniques
// ---------------------------------------------------------------------------

fn technique_at(world: &World, actor: Entity, slot: u8) -> Option<crate::content::TechniqueDef> {
    let id = world.get::<Techniques>(actor)?.0.get(slot as usize)?.clone();
    crate::dao_creation::resolve_technique(world, &id)
}

fn realm_order(world: &World, actor: Entity) -> u32 {
    let reg = world.resource::<ContentRegistry>();
    world.get::<Cultivation>(actor).and_then(|c| reg.realms.get(&c.realm)).map_or(0, |r| r.order)
}

fn living_blocker_at(world: &mut World, pos: GridPos, except: Entity) -> Option<Entity> {
    let mut q = world.query_filtered::<(Entity, &GridPos), (With<BlocksMovement>, Without<Dead>)>();
    q.iter(world).find(|(e, p)| **p == pos && *e != except).map(|(e, _)| e)
}

pub(super) fn chosen_evolution<'a>(
    world: &World,
    actor: Entity,
    tech: &'a crate::content::TechniqueDef,
) -> Option<&'a crate::content::TechniqueEvolutionDef> {
    let evo_id = world.get::<DaoMastery>(actor)?.evolutions.get(&tech.id)?;
    tech.evolutions.iter().find(|e| &e.id == evo_id)
}

pub fn choose_technique_evolution(world: &mut World, actor: Entity, slot: u8, choice: u8) -> Result<String, String> {
    let tech = technique_at(world, actor, slot).ok_or("No technique in that slot.")?;
    if tech.evolutions.is_empty() {
        return Err(format!("{} has no further Dao branches.", tech.name));
    }
    let exp = world.get::<DaoMastery>(actor).and_then(|d| d.techniques.get(&tech.id).copied()).unwrap_or(0);
    if mastery_tier(exp).0 < 4 {
        return Err(format!("Reach Tier 4 Dao Mastery ({exp}/1500) with {} first.", tech.name));
    }
    if world
        .get::<DaoMastery>(actor)
        .is_some_and(|d| d.evolutions.contains_key(&tech.id))
    {
        return Err(format!("{} has already crystallized its Dao evolution.", tech.name));
    }
    let evo = tech.evolutions.get(choice as usize).ok_or("Invalid evolution branch.")?;
    if world.get::<DaoMastery>(actor).is_none() {
        world.entity_mut(actor).insert(DaoMastery::default());
    }
    if let Some(mut dm) = world.get_mut::<DaoMastery>(actor) {
        dm.evolutions.insert(tech.id.clone(), evo.id.clone());
    }
    Ok(format!("{} undergoes Dao Metamorphosis -> {}! ({})", tech.name, evo.name, evo.description))
}

pub fn technique_range(world: &World, actor: Entity, tech: &crate::content::TechniqueDef) -> i32 {
    let unbound_bonus = if tech.qi_cost <= 0
        && tech.dao.as_deref() == Some("fist")
        && matches!(tech.effect, TechniqueEffect::Bolt | TechniqueEffect::Leap)
        && crate::ascension_paths::unbound_flesh_tier_of(world, actor) >= 1
    {
        2
    } else {
        0
    };
    (tech.range + chosen_evolution(world, actor, tech).map_or(0, |e| e.range_bonus) + unbound_bonus).max(1)
}

/// True when `actor` holds Unbound Flesh I+ and invokes a Zero-Qi Fist physical martial art.
pub fn is_unbound_fist_art(world: &World, actor: Entity, tech: &crate::content::TechniqueDef) -> bool {
    tech.qi_cost <= 0
        && tech.dao.as_deref() == Some("fist")
        && crate::ascension_paths::unbound_flesh_tier_of(world, actor) >= 1
}

/// Why `actor` can't use technique `slot` on `target` right now (`Ok` if it can).
pub fn technique_usable(world: &mut World, actor: Entity, slot: u8, target: GridPos) -> Result<(), String> {
    let tech = technique_at(world, actor, slot).ok_or("You don't know that technique.")?;
    let is_physical_art = tech.qi_cost <= 0 && tech.meridian.is_none();
    if !is_physical_art && crate::captivity::is_sealed(world, actor) {
        return Err("Silver meridian-sealing needles lock your dantian!".to_string());
    }
    if !is_physical_art && crate::sealing::is_suppressed_by_sealing_array(world, actor) {
        return Err("Sealing Array runes crush your dantian qi — techniques cannot form!".to_string());
    }
    if let Some(min) = &tech.min_realm {
        let reg = world.resource::<ContentRegistry>();
        let needed = reg.realms.get(min).map_or(0, |r| r.order);
        if realm_order(world, actor) < needed {
            let name = reg.realms.get(min).map_or(min.as_str(), |r| r.name.as_str()).to_string();
            return Err(format!("{} requires {name}.", tech.name));
        }
    }
    let qi = world.get::<Qi>(actor).map_or(0, |q| q.current);
    let cost = technique_cost(world, actor, &tech);
    if let Some(part) = &tech.meridian
        && let Some((name, condition)) = crate::meridians::part_condition(world, actor, part)
        && matches!(condition, PartCondition::Damaged | PartCondition::Severed)
    {
        return Err(format!("Your {name} is {}; {} cannot flow.", condition.label(), tech.name));
    }
    if qi < cost {
        return Err(format!("Not enough qi for {} ({qi}/{cost}).", tech.name));
    }
    let pos = *world.get::<GridPos>(actor).ok_or("You are nowhere.")?;
    let sees = world.get::<Viewshed>(actor).is_some_and(|v| v.visible.contains(target));
    let range = technique_range(world, actor, &tech);
    match tech.effect {
        TechniqueEffect::Heal => {
            if tech.id != "indestructible_vajra_bell"
                && world.get::<Health>(actor).is_some_and(|h| h.current >= h.max)
            {
                return Err("You are not wounded.".to_string());
            }
        }
        TechniqueEffect::Strike => {
            if pos.chebyshev(target) != 1 || living_blocker_at(world, target, actor).is_none() {
                return Err(format!("{} needs an adjacent target.", tech.name));
            }
        }
        TechniqueEffect::Bolt => {
            if target == pos || pos.chebyshev(target) > range {
                return Err(format!("{} reaches {range} cells.", tech.name));
            }
            if !sees {
                return Err("You can't see that spot.".to_string());
            }
        }
        TechniqueEffect::Leap => {
            let realm_order = world
                .get::<Cultivation>(actor)
                .and_then(|c| world.resource::<ContentRegistry>().realms.get(&c.realm))
                .map_or(0, |r| r.order);
            let severed_legs = world.get::<Body>(actor).is_some_and(|b| {
                b.parts
                    .iter()
                    .any(|p| !p.internal && matches!(p.kind.as_str(), "legs" | "feet") && p.condition == PartCondition::Severed)
            });
            let body_vault = is_physical_art
                || world
                    .get_resource::<crate::ascension_paths::AscensionPathsState>()
                    .is_some_and(|ap| world.get::<DirectPlayerControl>(actor).is_some() && ap.tixiu.realm.tier() >= 6);
            if severed_legs && realm_order < 3 && !body_vault {
                return Err("You cannot leap with severed legs before reaching Core Formation flight!".to_string());
            }
            if target == pos || pos.chebyshev(target) > range {
                return Err(format!("{} reaches {range} cells.", tech.name));
            }
            if !sees
                || !world.resource::<TileMap>().is_walkable(target)
                || living_blocker_at(world, target, actor).is_some()
                || crate::captivity::blocks_prison_door(world, actor, target).is_some()
            {
                return Err("You can't land there.".to_string());
            }
        }
    }
    Ok(())
}

pub(super) fn validate_technique(world: &mut World, actor: Entity, slot: u8, target: GridPos) -> Result<(), String> {
    technique_usable(world, actor, slot, target)
}

/// Display name of a technique for `actor`, switching to chosen branch or `evolved_name` at Dao mastery (tier 4)
/// or immediately for Zero-Qi Fist martial arts transcended past the Rootless Body-God ceiling.
pub fn technique_display_name(world: &World, actor: Entity, tech: &crate::content::TechniqueDef) -> String {
    if let Some(evo) = chosen_evolution(world, actor, tech) {
        return evo.name.clone();
    }
    if is_unbound_fist_art(world, actor, tech)
        && let Some(evo) = &tech.evolved_name
    {
        return evo.clone();
    }
    let exp = world.get::<DaoMastery>(actor).and_then(|dm| dm.techniques.get(&tech.id).copied()).unwrap_or(0);
    if mastery_tier(exp).0 >= 4 && let Some(evo) = &tech.evolved_name {
        evo.clone()
    } else {
        tech.name.clone()
    }
}

/// Qi cost of a technique for this actor: 0 for physical Zero-Qi arts, -1 at Perfect/Dao mastery, costlier when meridian is blocked.
pub fn technique_cost(world: &World, actor: Entity, tech: &crate::content::TechniqueDef) -> i32 {
    if tech.qi_cost <= 0 {
        return 0;
    }
    let exp = world.get::<DaoMastery>(actor).and_then(|dm| dm.techniques.get(&tech.id).copied()).unwrap_or(0);
    let mut base_cost = if mastery_tier(exp).0 >= 3 { (tech.qi_cost - 1).max(1) } else { tech.qi_cost };
    if let Some(evo) = chosen_evolution(world, actor, tech) {
        base_cost = (base_cost - evo.qi_discount).max(1);
    }
    let blocked = tech
        .meridian
        .as_ref()
        .and_then(|part| crate::meridians::part_condition(world, actor, part))
        .is_some_and(|(_, c)| c == PartCondition::Blocked);
    let final_cost = if blocked {
        let percent = world.resource::<ContentRegistry>().rules.blocked_technique_cost_percent as i32;
        (base_cost * percent + 99) / 100
    } else {
        base_cost
    };
    final_cost + crate::mortal_empire::longqi_qi_cost_surcharge(world, actor, final_cost)
}

fn technique_power_percent(world: &World, actor: Entity, tech: &crate::content::TechniqueDef) -> i32 {
    let dm = world.get::<DaoMastery>(actor);
    let t_exp = dm.and_then(|d| d.techniques.get(&tech.id).copied()).unwrap_or(0);
    let tier = mastery_tier(t_exp).0 as i32;
    let dao_pts = tech.dao.as_ref().and_then(|id| dm.and_then(|d| d.daos.get(id).copied())).unwrap_or(0) as i32;
    let evo_bonus = chosen_evolution(world, actor, tech).map_or(0, |e| e.power_bonus_pct);
    let rev_bonus = if world.get::<QiMishap>(actor).is_some_and(|m| m.reversed_turns > 0) { 35 } else { 0 };
    let qi_skill_bonus = crate::skills::skill_level(world, actor, crate::skills::SkillId::QiControl) as i32 * 3;
    let phys_bonus = if tech.qi_cost <= 0 && tech.dao.as_deref() == Some("fist") {
        let unarmed = crate::skills::effective_skill_power(crate::skills::skill_level(world, actor, crate::skills::SkillId::IronFist));
        let scar = crate::skills::effective_skill_power(crate::skills::skill_level(world, actor, crate::skills::SkillId::ScarBody));
        let lift = crate::skills::effective_skill_power(crate::skills::skill_level(world, actor, crate::skills::SkillId::Weightlifting));
        let (tx_tier, ut, scar_pen) = if world.get::<DirectPlayerControl>(actor).is_some()
            && let Some(ap) = world.get_resource::<crate::ascension_paths::AscensionPathsState>()
        {
            (ap.tixiu.realm.tier() as i32, ap.tixiu.unbound_flesh_tier as i32, ap.tixiu.hybrid_graft_scar)
        } else {
            (0, 0, false)
        };
        let mut b = (unarmed + scar) * 4 + lift * 3 + tx_tier * 8;
        if ut >= 1 {
            let ub = 100 + ut * 30;
            b += if scar_pen { ub / 2 } else { ub };
        }
        b
    } else {
        0
    };
    let mad_monk_bonus = if world.get::<DirectPlayerControl>(actor).is_some()
        && crate::sect_politics::is_mad_monk_asura(world)
        && tech.dao.as_deref() == Some("fist")
    {
        35
    } else {
        0
    };
    100 + tier * 12 + (dao_pts / 25) * 3 + evo_bonus + demonic_power_bonus_pct(world, actor) + rev_bonus + qi_skill_bonus + phys_bonus + mad_monk_bonus
}

fn technique_hit(
    world: &mut World,
    actor: Entity,
    victim: Entity,
    tech: &crate::content::TechniqueDef,
    weiya_pierce: Option<crate::weiya::WeiyaPierceSource>,
) {
    crate::oaths::check_direct_harm_oath_violation(world, actor, victim);
    crate::systems::provoke_on_attack(world, actor, victim);
    let tech_name = technique_display_name(world, actor, tech);
    let damage = tech.damage.expect("validated content");
    let evo = chosen_evolution(world, actor, tech).cloned();
    let evo_acc = evo.as_ref().map_or(0, |e| e.accuracy_bonus);
    let evo_special = evo.as_ref().and_then(|e| e.special.clone());
    let accuracy = (world.get::<Combat>(actor).map_or(50, |c| c.accuracy) as i32 + tech.accuracy_bonus + evo_acc)
        .clamp(5, 100) as u32;
    let unbound_fist = is_unbound_fist_art(world, actor, tech);
    let eff_pierce = weiya_pierce.or_else(|| {
        unbound_fist.then_some(crate::weiya::WeiyaPierceSource::EnvironmentalCataclysm)
    });
    let mut armor = total_armor(world, victim);
    if evo_special.as_deref() == Some("pierce_armor") || unbound_fist {
        armor /= 2;
    } else if eff_pierce == Some(crate::weiya::WeiyaPierceSource::ForbiddenBloodTalisman) {
        armor = armor * 30 / 100;
    }
    let power_pct = technique_power_percent(world, actor, tech) as i64;
    let elem_pct = element_damage_percent(world, actor, victim, tech.element, tech.dao.as_deref()) as i64;
    let combined_pct = (power_pct * elem_pct + 50) / 100;
    let vpos = world.get::<GridPos>(victim).copied();
    let reaction_dmg = match (tech.element, vpos) {
        (Some(elem), Some(p)) => crate::surfaces::react_element_at(world, p, elem) as i64,
        _ => 0,
    };
    let innate_atk = innate_attack_bonus(world, actor) as i64;
    let anti_qi_pct = if tech.qi_cost > 0 {
        crate::ascension_paths::unbound_anti_qi_reduction_pct(world, victim)
    } else {
        0
    };

    let (hit, pre_armor, post_armor, heavy_trauma) = {
        let victim_max = world.get::<Health>(victim).map_or(20, |h| h.max) as i64;
        let mut rng = world.resource_mut::<SimRng>();
        let hit = rng.chance(accuracy);
        let base_roll = rng.range_inclusive(damage.min, damage.max) as i64 + innate_atk;
        let scaled = ((base_roll * combined_pct + 50) / 100) + reaction_dmg;
        let after_anti_qi = if anti_qi_pct > 0 {
            (scaled * (100 - anti_qi_pct as i64) + 50) / 100
        } else {
            scaled
        };
        let amount = (after_anti_qi - armor as i64).clamp(0, i32::MAX as i64) as i32;
        let heavy = hit && (amount as i64) >= (victim_max * 35 / 100).max(6) && rng.chance(25);
        (hit, after_anti_qi.clamp(0, i32::MAX as i64) as i32, amount, heavy)
    };
    let roll = if hit && (post_armor > 0 || pre_armor > 0) {
        crate::weiya::resolve_combat_weiya(world, actor, victim, post_armor, pre_armor, eff_pierce).0
    } else {
        post_armor
    };
    let bell_turns = crate::ascension_paths::active_vajra_bell_turns(world, victim);
    let roll = if hit && roll > 0 && bell_turns > 0 {
        let v_unbound = crate::ascension_paths::unbound_flesh_tier_of(world, victim);
        let red = if v_unbound >= 1 { 50 + (v_unbound as i32 * 5).min(20) } else { 35 };
        ((roll as i64) * (100 - red as i64) / 100).max(1) as i32
    } else {
        roll
    };
    let (victim_name, _) = label(world, victim);
    if !hit {
        push_log_seen(world, &[actor, victim], format!("{tech_name} misses {victim_name}."));
        crate::dao_creation::apply_technique_flaws(world, actor, &tech.id, true);
    } else if roll == 0 {
        push_log_seen(world, &[actor, victim], format!("{tech_name} glances off {victim_name}."));
        crate::dao_creation::apply_technique_flaws(world, actor, &tech.id, false);
    } else {
        push_log_seen(world, &[actor, victim], format!("{tech_name} hits {victim_name} for {roll} damage!"));
        if anti_qi_pct > 0 {
            push_log_seen(
                world,
                &[actor, victim],
                format!("{}'s Unbound Flesh shrugs off -{anti_qi_pct}% of the spiritual qi!", capitalize(&victim_name)),
            );
        }
        if unbound_fist && world.get::<DirectPlayerControl>(actor).is_some()
            && let Some(mut ap) = world.get_resource_mut::<crate::ascension_paths::AscensionPathsState>()
        {
            ap.tixiu.blood_vitality = (ap.tixiu.blood_vitality + 4).min(ap.tixiu.max_blood_vitality);
        }
        crate::dao_creation::apply_technique_flaws(world, actor, &tech.id, false);
        if let Some(elem) = tech.element {
            let adapted = world
                .get::<crate::nemesis::NemesisMark>(victim)
                .and_then(|m| world.resource::<crate::nemesis::NemesisBoard>().get(m.0))
                .is_some_and(|r| r.adapted_element.as_deref() == Some(elem.label()));
            if adapted {
                push_log_seen(
                    world,
                    &[actor, victim],
                    format!("{}'s {}-warded body shrugs off half the force!", capitalize(&victim_name), elem.label()),
                );
            }
            match world.get_mut::<ElementalDamageTaken>(victim) {
                Some(mut track) => *track.0.entry(elem.label().to_string()).or_insert(0) += roll,
                None => {
                    let mut m = std::collections::BTreeMap::new();
                    m.insert(elem.label().to_string(), roll);
                    world.entity_mut(victim).insert(ElementalDamageTaken(m));
                }
            }
        }
        world.resource_mut::<EventQueue>().push(SimEvent::Damage { target: victim, source: Some(actor), amount: roll });
        record_technique_practice(world, actor, &tech.id, tech.dao.as_deref(), 12, 3);
        if tech.id == "star_plucking_suplex"
            && let (Some(apos), Some(vp)) = (world.get::<GridPos>(actor).copied(), vpos)
        {
            let dir_x = (apos.x - vp.x).signum();
            let dir_y = (apos.y - vp.y).signum();
            let ut = crate::ascension_paths::unbound_flesh_tier_of(world, actor);
            let max_dist = if unbound_fist { 2 + (ut as i32 / 2) } else { 1 };
            let mut land = vp;
            let mut slammed_wall = false;
            let mut slammed_foe: Option<Entity> = None;
            let (mw, mh) = {
                let m = world.resource::<TileMap>();
                (m.width(), m.height())
            };
            for step_i in 1..=max_dist {
                let cand = GridPos::new(apos.x + dir_x * step_i, apos.y + dir_y * step_i);
                if !world.resource::<TileMap>().in_bounds(cand) {
                    slammed_wall = true;
                    break;
                }
                if let Some(other) = living_blocker_at(world, cand, victim)
                    && other != actor
                {
                    slammed_foe = Some(other);
                    break;
                }
                if world.resource::<TileMap>().is_walkable(cand) {
                    land = cand;
                } else {
                    if unbound_fist && cand.x > 0 && cand.y > 0 && cand.x + 1 < mw && cand.y + 1 < mh
                        && world.resource::<TileMap>().get(cand) == crate::grid::Tile::Wall
                    {
                        world.resource_mut::<TileMap>().set(cand, crate::grid::Tile::Floor);
                        land = cand;
                    }
                    slammed_wall = true;
                    break;
                }
            }
            if land != vp
                && let Some(mut vp_mut) = world.get_mut::<GridPos>(victim)
            {
                *vp_mut = land;
            }
            if let Some(mut en) = world.get_mut::<Energy>(victim) {
                en.current -= if unbound_fist { 65 } else { 40 };
            }
            crate::skills::practice(world, actor, crate::skills::SkillId::Weightlifting, 2);
            crate::skills::practice(world, actor, crate::skills::SkillId::IronFist, 2);
            if slammed_wall || slammed_foe.is_some() {
                let pct = if unbound_fist { 45 } else { 35 };
                let slam = ((roll as i64) * pct / 100).max(5).min(i32::MAX as i64) as i32;
                world.resource_mut::<EventQueue>().push(SimEvent::Damage { target: victim, source: Some(actor), amount: slam });
                if let Some(other) = slammed_foe {
                    let splash = (slam / 2).max(3);
                    world.resource_mut::<EventQueue>().push(SimEvent::Damage { target: other, source: Some(actor), amount: splash });
                    let oname = label(world, other).0;
                    push_log_seen(world, &[actor, victim, other], format!("You seize {victim_name} and suplex-slam them over your shoulder into {oname} (+{slam} / +{splash} collision)!"));
                } else {
                    push_log_seen(world, &[actor, victim], format!("You seize {victim_name} and suplex-slam them overhead into solid stone (+{slam} crushing damage)!"));
                }
            } else {
                push_log_seen(world, &[actor, victim], format!("You seize {victim_name} and suplex-slam them over your shoulder ({max_dist} tile arc, staggered)!"));
            }
        } else if (evo_special.as_deref() == Some("knockback") || unbound_fist)
            && let (Some(apos), Some(vp)) = (world.get::<GridPos>(actor).copied(), vpos)
        {
            let step = GridPos::new(vp.x + (vp.x - apos.x).signum(), vp.y + (vp.y - apos.y).signum());
            if step != vp {
                if world.resource::<TileMap>().is_walkable(step) && living_blocker_at(world, step, victim).is_none() {
                    if let Some(mut vp_mut) = world.get_mut::<GridPos>(victim) {
                        *vp_mut = step;
                        push_log_seen(world, &[actor, victim], format!("{victim_name} is hurled back by the shockwave!"));
                    }
                } else if unbound_fist && !world.resource::<TileMap>().is_walkable(step) {
                    let slam = ((roll as i64) * 20 / 100).max(5).min(i32::MAX as i64) as i32;
                    world.resource_mut::<EventQueue>().push(SimEvent::Damage { target: victim, source: Some(actor), amount: slam });
                    push_log_seen(world, &[actor, victim], format!("{victim_name} is slammed into the stone wall for +{slam} crushing damage!"));
                }
            }
        }
        match evo_special.as_deref() {
            Some("burn") => {
                if let Some(p) = vpos {
                    crate::surfaces::place_surface(world, p, SurfaceKind::Fire, Some(3));
                    push_log_seen(world, &[actor, victim], format!("True fire clings to {victim_name}, igniting the ground!"));
                }
            }
            Some("freeze") => {
                if let Some(mut energy) = world.get_mut::<Energy>(victim) {
                    energy.current -= 40;
                    push_log_seen(world, &[actor, victim], format!("Glacial qi freezes {victim_name}'s steps!"));
                }
            }
            _ => {}
        }
        if tech.dao.as_deref() == Some("thunder") {
            crate::skills::practice(world, victim, crate::skills::SkillId::ThunderMarrow, 1);
        }
        if world.get::<DirectPlayerControl>(actor).is_some() {
            crate::knowledge::reveal_to_player(world, victim, crate::knowledge::KNOW_REALM_HP | crate::knowledge::KNOW_GEAR_WALLET);
        } else if crate::systems::witnessed(world, &[actor]) {
            crate::knowledge::reveal_to_player(world, actor, crate::knowledge::KNOW_SKILLS_ARTS);
        }
        if heavy_trauma && let Some((part, cond, ext)) = crate::meridians::injure_limb_or_meridian(world, victim) {
            let whose = if world.get::<DirectPlayerControl>(victim).is_some() {
                "Your".to_string()
            } else {
                format!("{}'s", capitalize(&victim_name))
            };
            let suffix = if ext && cond == PartCondition::Damaged { "crippled" } else { cond.label() };
            push_log_seen(world, &[actor, victim], format!("{whose} {part} is {suffix} by the blast!"));
        }
    }
}

pub fn handle_technique(world: &mut World, actor: Entity, slot: u8, target: GridPos) {
    if technique_usable(world, actor, slot, target).is_err() {
        return;
    }
    let tech = technique_at(world, actor, slot).expect("validated");
    let cost = technique_cost(world, actor, &tech);
    let shown_name = technique_display_name(world, actor, &tech);
    let power_pct = technique_power_percent(world, actor, &tech);
    let evo_special = chosen_evolution(world, actor, &tech).and_then(|e| e.special.clone());
    if let Some(mut qi) = world.get_mut::<Qi>(actor) {
        qi.current -= cost;
    }
    let (who, is_player) = label(world, actor);
    let verb = if is_player { "use" } else { "uses" };
    push_log_seen(world, &[actor], format!("{} {verb} {shown_name}.", capitalize(&who)));
    let from = *world.get::<GridPos>(actor).expect("validated");

    let (base_t_xp, base_d_xp) = match tech.effect {
        TechniqueEffect::Strike => {
            if let Some(victim) = living_blocker_at(world, target, actor) {
                technique_hit(world, actor, victim, &tech, None);
            }
            (10, 3)
        }
        TechniqueEffect::Bolt => {
            let mut struck = None;
            let mut stop_pos = target;
            for cell in TileMap::line(from, target) {
                if !world.resource::<TileMap>().is_walkable(cell) {
                    break;
                }
                stop_pos = cell;
                if let Some(victim) = living_blocker_at(world, cell, actor) {
                    struck = Some(victim);
                    break;
                }
            }
            match struck {
                Some(victim) => technique_hit(world, actor, victim, &tech, None),
                None => {
                    if let Some(elem) = tech.element {
                        crate::surfaces::react_element_at(world, stop_pos, elem);
                    }
                    push_log_seen(world, &[actor], format!("{shown_name} dissipates into the air."));
                }
            }
            (10, 3)
        }
        TechniqueEffect::Heal => {
            if tech.id == "indestructible_vajra_bell" {
                let unbound_t = crate::ascension_paths::unbound_flesh_tier_of(world, actor);
                let is_ub = is_unbound_fist_art(world, actor, &tech);
                let turns: u16 = if is_ub { 8 } else { 6 };
                if is_player
                    && let Some(mut ap) = world.get_resource_mut::<crate::ascension_paths::AscensionPathsState>()
                {
                    ap.tixiu.vajra_bell_turns = ap.tixiu.vajra_bell_turns.max(turns);
                }
                let poise_heal = ((tech.heal as i64 * power_pct as i64 + 50) / 100).clamp(1, i32::MAX as i64) as i32;
                let healed = if let Some(mut h) = world.get_mut::<Health>(actor) {
                    let before = h.current;
                    h.current = (h.current.saturating_add(poise_heal)).min(h.max);
                    h.current - before
                } else {
                    0
                };
                if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
                    cult.heart_demon = cult.heart_demon.saturating_sub(if is_ub { 15 } else { 5 });
                }
                let red_pct = if is_ub { 50 + (unbound_t as i32 * 5).min(20) } else { 35 };
                let heal_txt = if healed > 0 { format!(", +{healed} HP") } else { String::new() };
                push_log_seen(
                    world,
                    &[actor],
                    format!("Clang! You sink into {shown_name} ({turns}t: -{red_pct}% dmg & melee counter-shockwave{heal_txt})!"),
                );
                (6, 2)
            } else {
            let mut heal_amt = ((tech.heal as i64 * power_pct as i64 + 50) / 100).clamp(1, i32::MAX as i64) as i32;
            let mut spent_vit = false;
            if tech.id == "blood_furnace_breath"
                && is_player
                && let Some(mut ap) = world.get_resource_mut::<crate::ascension_paths::AscensionPathsState>()
                && ap.tixiu.blood_vitality >= 5
            {
                ap.tixiu.blood_vitality -= 5;
                heal_amt = ((heal_amt as i64) * 3 / 2).min(i32::MAX as i64) as i32;
                spent_vit = true;
            }
            let unbound_t = crate::ascension_paths::unbound_flesh_tier_of(world, actor);
            let is_unbound_heal = is_unbound_fist_art(world, actor, &tech);
            if is_unbound_heal {
                let hp_max = world.get::<Health>(actor).map_or(20, |h| h.max) as i64;
                let pct_heal = (hp_max * (25 + 5 * unbound_t as i64) / 100).clamp(1, i32::MAX as i64) as i32;
                heal_amt = heal_amt.max(pct_heal);
            }
            let healed = if let Some(mut h) = world.get_mut::<Health>(actor) {
                let before = h.current;
                h.current = (h.current.saturating_add(heal_amt)).min(h.max);
                h.current - before
            } else {
                0
            };
            if is_unbound_heal {
                if let Some(mut tox) = world.get_mut::<PillToxicity>(actor) {
                    tox.0 = tox.0.saturating_sub(20);
                }
                let _ = crate::meridians::mend_limbs(world, actor, 1);
                let _ = crate::meridians::mend(world, actor, 1);
                push_log_seen(world, &[actor], format!("Undying Asura Heartbeat surges! (+{healed} HP, limb & meridian knit, -20 pill toxicity)"));
            } else if evo_special.as_deref() == Some("cleanse") {
                if let Some(mut tox) = world.get_mut::<PillToxicity>(actor) {
                    tox.0 = tox.0.saturating_sub(15);
                }
                if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
                    cult.heart_demon = cult.heart_demon.saturating_sub(5);
                }
                let _ = crate::meridians::try_clear_blocked(world, actor);
                push_log_seen(world, &[actor], format!("Wounds close (+{healed} HP) and impurities dissolve (-15 pill toxicity)!"));
            } else if spent_vit {
                push_log_seen(world, &[actor], format!("Molten Blood-Vitality floods your frame (+{healed} HP, -5 Vitality)."));
            } else {
                push_log_seen(world, &[actor], format!("Wounds close (+{healed} HP)."));
            }
            (6, 2)
            }
        }
        TechniqueEffect::Leap => {
            if !crate::oaths::blocks_sealing_cage(world, actor, from, target)
                && crate::captivity::blocks_prison_door(world, actor, target).is_none()
                && let Some(mut pos) = world.get_mut::<GridPos>(actor)
            {
                *pos = target;
            }
            if is_unbound_fist_art(world, actor, &tech) {
                let my_fac = world.get::<Faction>(actor).map(|f| f.0.clone()).unwrap_or_default();
                let shock_dmg = (innate_attack_bonus(world, actor) / 2).max(25);
                let foes: Vec<Entity> = {
                    let mut q = world.query_filtered::<(Entity, &GridPos, &Faction), (With<Health>, Without<Dead>)>();
                    q.iter(world)
                        .filter(|(e, p, f)| *e != actor && f.0 != my_fac && p.chebyshev(target) == 1)
                        .map(|(e, _, _)| e)
                        .collect()
                };
                if !foes.is_empty() {
                    push_log_seen(world, &[actor], "Your landing shatters the stone in a seismic Titan Crater!".to_string());
                    for f in foes {
                        world.resource_mut::<EventQueue>().push(SimEvent::Damage {
                            target: f,
                            source: Some(actor),
                            amount: shock_dmg,
                        });
                        if let Some(fp) = world.get::<GridPos>(f).copied() {
                            let push = GridPos::new(fp.x + (fp.x - target.x).signum(), fp.y + (fp.y - target.y).signum());
                            if push != fp
                                && world.resource::<TileMap>().is_walkable(push)
                                && living_blocker_at(world, push, f).is_none()
                                && let Some(mut fp_mut) = world.get_mut::<GridPos>(f)
                            {
                                *fp_mut = push;
                            }
                        }
                    }
                }
            }
            (6, 2)
        }
    };
    record_technique_practice(world, actor, &tech.id, tech.dao.as_deref(), base_t_xp, base_d_xp);
    if is_player {
        crate::tutorial::mark_ch1_step(world, crate::tutorial::BIT_COMBAT_TECH);
        if matches!(tech.element, Some(Element::Fire | Element::Water | Element::Metal | Element::Wood | Element::Earth))
            || matches!(tech.id.as_str(), "thunder_palm" | "frost_needle")
        {
            crate::tutorial::mark_milestone(world, crate::tutorial::MS_ELEMENTAL_OR_STEAM);
        }
        if tech.qi_cost == 0 || matches!(tech.id.as_str(), "star_plucking_suplex" | "indestructible_vajra_bell") {
            crate::tutorial::mark_milestone(world, crate::tutorial::MS_ZERO_QI_MARTIAL);
        }
    }
}

/// Fire a technique from a single-use talisman for 0 qi (automatically picks nearest visible hostile or leap cell).
pub fn fire_talisman_technique(world: &mut World, actor: Entity, tech_id: &str) {
    let Some(tech) = world.resource::<ContentRegistry>().techniques.get(tech_id).cloned() else { return };
    let Some(from) = world.get::<GridPos>(actor).copied() else { return };
    let faction = world.get::<Faction>(actor).map(|f| f.0.clone()).unwrap_or_default();
    let visible = world.get::<Viewshed>(actor).map(|v| v.visible.clone());
    let shown = tech.name.clone();
    let eff_range = technique_range(world, actor, &tech);
    let is_forbidden = tech_id == "blood_lifespan_lance";
    let pierce = is_forbidden.then_some(crate::weiya::WeiyaPierceSource::ForbiddenBloodTalisman);
    if is_forbidden {
        if let Some(mut h) = world.get_mut::<Health>(actor) {
            let sac = ((h.current as i64) * 35 / 100).max(1) as i32;
            h.current = (h.current - sac).max(1);
        }
        if let Some(mut p) = world.get_mut::<Persona>(actor) {
            p.age = p.age.saturating_add(5);
        }
        push_log_seen(
            world,
            &[actor],
            format!("You burn 5 years of lifespan and crimson blood-essence, unleashing {shown}!"),
        );
    } else {
        push_log_seen(world, &[actor], format!("You crush the talisman, unleashing {shown}!"));
    }
    match tech.effect {
        TechniqueEffect::Heal => {
            if let Some(mut h) = world.get_mut::<Health>(actor) {
                h.current = (h.current + tech.heal).min(h.max);
            }
        }
        TechniqueEffect::Strike | TechniqueEffect::Bolt => {
            let range = if tech.effect == TechniqueEffect::Strike { 1 } else { eff_range };
            let mut q = world.query_filtered::<(Entity, &GridPos, &Faction), (With<HostileAi>, Without<Dead>)>();
            let victim = q
                .iter(world)
                .filter(|(_, p, f)| {
                    f.0 != faction
                        && from.chebyshev(**p) <= range
                        && visible.as_ref().is_none_or(|vis| vis.contains(**p))
                })
                .min_by_key(|(_, p, _)| from.chebyshev(**p))
                .map(|(e, _, _)| e);
            if let Some(v) = victim {
                technique_hit(world, actor, v, &tech, pierce);
            } else {
                push_log_seen(world, &[actor], format!("{shown} crackles without a target."));
            }
        }
        TechniqueEffect::Leap => {
            let map = world.resource::<TileMap>().clone();
            let occupied: std::collections::BTreeSet<GridPos> = {
                let mut q = world.query_filtered::<&GridPos, (With<BlocksMovement>, Without<Dead>)>();
                q.iter(world).copied().collect()
            };
            let best = (0..map.height())
                .flat_map(|y| (0..map.width()).map(move |x| GridPos::new(x, y)))
                .filter(|p| {
                    *p != from
                        && from.chebyshev(*p) <= eff_range
                        && map.is_walkable(*p)
                        && !occupied.contains(p)
                        && visible.as_ref().is_none_or(|vis| vis.contains(*p))
                })
                .max_by_key(|p| from.chebyshev(*p));
            if let Some(dest) = best
                && !crate::sealing::is_suppressed_by_sealing_array_ref(world, actor)
                && crate::captivity::blocks_prison_door(world, actor, dest).is_none()
                && let Some(mut p) = world.get_mut::<GridPos>(actor)
            {
                *p = dest;
            }
        }
    }
}
