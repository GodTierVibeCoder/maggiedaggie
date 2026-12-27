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

fn living_creature_at(world: &mut World, pos: GridPos, except: Entity) -> Option<Entity> {
    let mut q = world.query_filtered::<(Entity, &GridPos), (With<Health>, With<BlocksMovement>, Without<Dead>)>();
    q.iter(world).find(|(e, p)| **p == pos && *e != except).map(|(e, _)| e)
}

fn destructible_prop_at(world: &World, pos: GridPos) -> Option<Entity> {
    world.iter_entities().find_map(|er| {
        (er.get::<GridPos>().copied() == Some(pos)
            && crate::furniture::is_destructible_furniture(world, er.id()))
        .then_some(er.id())
    })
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
    if !is_physical_art && crate::martial_medicine::is_acupoint_muted(world, actor) {
        return Err("Your Tanzhong acupoint is sealed! Qi techniques are silenced.".to_string());
    }
    if !is_physical_art && crate::sealing::is_suppressed_by_sealing_array(world, actor) {
        return Err("Sealing Array runes crush your dantian qi, techniques cannot form!".to_string());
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
    if let Some(custom) = crate::dao_creation::custom_technique_def(world, &tech.id) {
        use crate::dao_creation::ArtVow;
        for vow in &custom.vows {
            match vow {
                ArtVow::WeaponLockedJian => {
                    let has_jian = world.get::<Body>(actor).is_some_and(|b| {
                        b.equipped().any(|it| {
                            world.get::<ItemKind>(it).is_some_and(|k| k.0.contains("jian") || k.0.contains("sword"))
                        })
                    });
                    if !has_jian {
                        return Err(format!("{} requires wielding a jian sword.", tech.name));
                    }
                }
                ArtVow::WeaponLockedDao => {
                    let has_dao = world.get::<Body>(actor).is_some_and(|b| {
                        b.equipped().any(|it| {
                            world.get::<ItemKind>(it).is_some_and(|k| k.0.contains("dao") || k.0.contains("sabre") || k.0.contains("saber"))
                        })
                    });
                    if !has_dao {
                        return Err(format!("{} requires wielding a dao saber.", tech.name));
                    }
                }
                ArtVow::BarehandOnly => {
                    let holding_weapon = world.get::<Body>(actor).is_some_and(|b| {
                        b.parts.iter().any(|p| p.kind == "hand" && p.equipped.is_some())
                    });
                    if holding_weapon {
                        return Err(format!("{} requires empty bare hands.", tech.name));
                    }
                }
                ArtVow::DesperateDao => {
                    let low = world.get::<Health>(actor).is_some_and(|h| h.current * 2 <= h.max);
                    if !low {
                        return Err(format!("{} can only be unleashed at 50% HP or below.", tech.name));
                    }
                }
                ArtVow::BloodSacrifice => {
                    let enough = world.get::<Health>(actor).is_some_and(|h| h.current > (h.max * 15 / 100).max(1));
                    if !enough {
                        return Err(format!("{} requires over 15% HP to pay its blood vow.", tech.name));
                    }
                }
                ArtVow::WindupStance => {}
                ArtVow::StanceFierceOnly => {
                    if crate::martial_arts::active_stance(world, actor) != crate::martial_arts::MartialStance::Fierce {
                        return Err(format!("{} requires Fierce (Gang) martial stance.", tech.name));
                    }
                }
                ArtVow::StanceStillOnly => {
                    if crate::martial_arts::active_stance(world, actor) != crate::martial_arts::MartialStance::Still {
                        return Err(format!("{} requires Still (Jing) martial stance.", tech.name));
                    }
                }
                ArtVow::NightMoonVow => {
                    let tod = world.resource::<crate::systems::GameTime>().time_of_day();
                    let underground = world.resource::<crate::dungeon::Dungeon>().floor > 0;
                    if !underground && !matches!(tod, crate::systems::TimeOfDay::Dusk | crate::systems::TimeOfDay::Night) {
                        return Err(format!("{} can only be cast at Dusk, Night, or underground.", tech.name));
                    }
                }
                ArtVow::UnleashedAuraVow => {
                    if crate::weiya::aura_stance_of(world, actor) != AuraStance::Unleashed {
                        return Err(format!("{} requires Unleashed aura stance.", tech.name));
                    }
                }
                ArtVow::HeavyCooldown => {
                    let actor_sid = world.get::<StableId>(actor).map_or(0, |s| s.0);
                    let key = format!("{actor_sid}:{}", tech.id);
                    let now = world.resource::<crate::systems::GameTime>().ticks;
                    if let Some(&ready) = world
                        .get_resource::<crate::dao_creation::CustomArtsRegistry>()
                        .and_then(|r| r.cooldown_until.get(&key))
                        && now < ready
                    {
                        let turns_left = (ready - now).div_ceil(10);
                        return Err(format!("{} is recovering ({turns_left} turn(s) remaining).", tech.name));
                    }
                }
            }
        }
    }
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
                && crate::dao_creation::custom_technique_def(world, &tech.id).is_none()
                && world.get::<Health>(actor).is_some_and(|h| h.current >= h.max)
            {
                return Err("You are not wounded.".to_string());
            }
        }
        TechniqueEffect::Strike => {
            let is_nova = crate::dao_creation::custom_technique_def(world, &tech.id)
                .is_some_and(|c| c.delivery == crate::dao_creation::ArtDelivery::NovaRing);
            if is_nova {
                if pos.chebyshev(target) > range {
                    return Err(format!("{} reaches {range} cells.", tech.name));
                }
            } else if pos.chebyshev(target) != 1
                || (living_creature_at(world, target, actor).is_none()
                    && crate::tactical_realms::setpiece_at(world, target).is_none()
                    && destructible_prop_at(world, target).is_none())
            {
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
    let (_, _, title_qi_disc, _) = crate::titles_epithets::active_official_title_perk(world, actor);
    let mut base_cost = if mastery_tier(exp).0 >= 3 { (tech.qi_cost - 1).max(1) } else { tech.qi_cost };
    if title_qi_disc > 0 {
        base_cost = (base_cost - title_qi_disc).max(1);
    }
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
    let sig_sword_bonus = if tech.dao.as_deref() == Some("sword") {
        crate::main_saga::signature_companion_sword_dmg_pct(world, actor)
    } else {
        0
    };
    let qi_skill_bonus = crate::skills::skill_level(world, actor, crate::skills::SkillId::QiControl) as i32 * 3 + sig_sword_bonus;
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
    let (title_dmg_pct, _, _, _) = crate::titles_epithets::active_official_title_perk(world, actor);
    let res_fire_pct = match crate::dongfu::dongfu_elemental_resonance(world, actor) {
        Some((Element::Fire, t)) if tech.element == Some(Element::Fire) => 5 * t as i32,
        _ => 0,
    };
    100 + tier * 12 + (dao_pts / 25) * 3 + evo_bonus + demonic_power_bonus_pct(world, actor) + rev_bonus + qi_skill_bonus + phys_bonus + mad_monk_bonus + title_dmg_pct + res_fire_pct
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
    let res_opt = crate::dongfu::dongfu_elemental_resonance(world, actor);
    if evo_special.as_deref() == Some("pierce_armor") || unbound_fist {
        armor /= 2;
    } else if eff_pierce == Some(crate::weiya::WeiyaPierceSource::ForbiddenBloodTalisman) {
        armor = armor * 30 / 100;
    }
    if let Some((Element::Metal, t)) = res_opt
        && (tech.element == Some(Element::Metal) || tech.dao.as_deref() == Some("sword"))
    {
        let pen = (8 * t as i32).min(40);
        armor = armor * (100 - pen) / 100;
    }
    if tech.effect == TechniqueEffect::Bolt
        && crate::cultivation::has_keystone(world, actor, crate::cultivation::BuildKeystone::SoulSovereign)
    {
        armor = armor * 75 / 100;
    }
    let meridian_broken_victim = world.get::<Body>(victim).is_some_and(|b| {
        b.parts.iter().any(|p| p.internal && matches!(p.condition, PartCondition::Damaged | PartCondition::Blocked))
    });
    let meridian_breaker_bonus = meridian_broken_victim
        && crate::cultivation::has_keystone(world, actor, crate::cultivation::BuildKeystone::MeridianBreaker);
    let power_pct = (technique_power_percent(world, actor, tech)
        + if meridian_breaker_bonus { 30 } else { 0 }
        + crate::cultivation::crucible::golden_core_tech_pct(world, actor)
        + crate::manuals::mode_combat_burst_pct(world, actor)) as i64;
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
    if tech.element == Some(Element::Fire)
        && world
            .get::<TacticalState>(victim)
            .is_some_and(|t| t.quirk == Some(EliteQuirk::FireImmune))
    {
        if let Some(mut h) = world.get_mut::<Health>(victim) {
            h.current = (h.current + 3).min(h.max);
        }
        if let Some(vp) = vpos {
            world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(vp, "FIRE IMMUNE! +3 HP", "heal");
        }
        push_log_seen(world, &[actor, victim], format!("{} drinks in {tech_name}'s flames (+3 HP)!", capitalize(&victim_name)));
        return;
    }
    if world.get::<TacticalState>(victim).is_some_and(|t| t.braced_turns > 0) {
        if let Some(mut ts) = world.get_mut::<TacticalState>(victim) {
            ts.braced_turns = 0;
            if ts.intent == Some(EnemyIntentKind::Brace) {
                ts.intent = None;
            }
        }
        crate::surfaces::apply_stun(world, victim, 1);
        if let Some(vp) = vpos {
            world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(vp, "GUARD BREAK!", "smash");
        }
        push_log_seen(world, &[actor, victim], format!("{tech_name} shatters {}'s Iron Brace!", victim_name));
    }
    if !hit {
        push_log_seen(world, &[actor, victim], format!("{tech_name} misses {victim_name}."));
        crate::dao_creation::apply_technique_flaws(world, actor, &tech.id, true);
    } else if roll == 0 {
        push_log_seen(world, &[actor, victim], format!("{tech_name} glances off {victim_name}."));
        crate::dao_creation::apply_technique_flaws(world, actor, &tech.id, false);
    } else {
        push_log_seen(world, &[actor, victim], format!("{tech_name} hits {victim_name} for {roll} damage!"));
        if meridian_breaker_bonus {
            if let Some(mut vq) = world.get_mut::<Qi>(victim) {
                vq.current = vq.current.saturating_sub(3);
            }
            if let Some(vp) = vpos {
                world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(vp, "MERIDIAN BREAK!", "qi");
            }
        }
        if let Some((re_elem, re_tier)) = res_opt {
            match re_elem {
                Element::Water if tech.element == Some(Element::Water) => {
                    let refund = 1 + (re_tier as i32 / 3);
                    if let Some(mut q) = world.get_mut::<Qi>(actor) {
                        q.current = (q.current + refund).min(q.max);
                    }
                }
                Element::Wood if tech.element == Some(Element::Wood) => {
                    let heal = 2 + re_tier as i32;
                    if let Some(mut h) = world.get_mut::<Health>(actor) {
                        h.current = (h.current + heal).min(h.max);
                    }
                    if let Some(mut tox) = world.get_mut::<PillToxicity>(actor) {
                        tox.0 = tox.0.saturating_sub(1);
                    }
                }
                Element::Earth if tech.element == Some(Element::Earth) || tech.qi_cost <= 0 => {
                    let poise = 2 + re_tier as i32;
                    if let Some(mut h) = world.get_mut::<Health>(actor) {
                        h.current = (h.current + poise).min(h.max);
                    }
                }
                _ => {}
            }
        }
        if crate::cultivation::has_keystone(world, actor, crate::cultivation::BuildKeystone::GuSwarmHost) {
            let gu_rank = world
                .get_resource::<crate::natal_alchemy::NatalAlchemyState>()
                .map_or(0, |na| na.gu_rank as i32);
            let venom = 4 + gu_rank * 2;
            world.resource_mut::<EventQueue>().push(SimEvent::Damage { target: victim, source: Some(actor), amount: venom });
            if let Some(vp) = vpos
                && world.resource::<SurfaceMap>().get(vp).is_some_and(|c| c.kind == SurfaceKind::PoisonMist)
                && let Some(mut h) = world.get_mut::<Health>(actor)
            {
                h.current = (h.current + 2).min(h.max);
            }
        }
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
        crate::manuals::on_reversed_hit(world, actor);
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
    if crate::martial_medicine::trigger_latent_flaw(world, actor) {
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

    // Full 5-layer Modular Custom Dao Art execution + Qud-style VFX emission.
    if let Some(custom) = crate::dao_creation::custom_technique_def(world, &tech.id) {
        execute_custom_technique(world, actor, &tech, &custom, from, target, cost, power_pct);
        record_technique_practice(world, actor, &tech.id, tech.dao.as_deref(), 10, 3);
        if is_player {
            crate::tutorial::mark_ch1_step(world, crate::tutorial::BIT_COMBAT_TECH);
        }
        return;
    }

    let actor_sid = world.get::<StableId>(actor).map_or(0, |s| s.0);
    let high_tier_vfx = is_unbound_fist_art(world, actor, &tech)
        || matches!(tech.min_realm.as_deref(), Some("core_formation" | "nascent_soul" | "soul_transformation" | "true_immortal"));
    let vfx_color = crate::dao_creation::default_color_for_element(tech.element, tech.dao.as_deref());
    let vfx_motif = crate::dao_creation::ArtVfxMotif::infer(
        match tech.effect {
            TechniqueEffect::Strike => crate::dao_creation::ArtDelivery::SingleStrike,
            TechniqueEffect::Bolt => crate::dao_creation::ArtDelivery::PiercingLine,
            TechniqueEffect::Leap => crate::dao_creation::ArtDelivery::DashThrough,
            TechniqueEffect::Heal => crate::dao_creation::ArtDelivery::SelfPulse,
        },
        tech.dao.as_deref().unwrap_or(""),
        tech.element,
    )
    .id()
    .to_string();
    {
        let mut q = world.resource_mut::<crate::scene_popups::ScenePopupQueue>();
        match tech.effect {
            TechniqueEffect::Strike => {
                q.push_vfx(crate::scene_popups::VfxEvent::Lunge {
                    actor_sid, from_x: from.x, from_y: from.y, to_x: target.x, to_y: target.y, color_slot: vfx_color,
                });
                q.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
                    cx: target.x, cy: target.y, cells: vec![(target.x, target.y)], motif: vfx_motif, color_slot: vfx_color, shockwave: high_tier_vfx,
                });
            }
            TechniqueEffect::Bolt => {
                q.push_vfx(crate::scene_popups::VfxEvent::Beam {
                    from_x: from.x, from_y: from.y, to_x: target.x, to_y: target.y, motif: vfx_motif.clone(), color_slot: vfx_color,
                });
                q.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
                    cx: target.x, cy: target.y, cells: vec![(target.x, target.y)], motif: vfx_motif, color_slot: vfx_color, shockwave: high_tier_vfx,
                });
            }
            TechniqueEffect::Leap => {
                q.push_vfx(crate::scene_popups::VfxEvent::Afterimage {
                    from_x: from.x, from_y: from.y, to_x: target.x, to_y: target.y, color_slot: vfx_color,
                });
                if high_tier_vfx {
                    q.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
                        cx: target.x, cy: target.y, cells: vec![(target.x, target.y)], motif: "void_shockwave".to_string(), color_slot: vfx_color, shockwave: true,
                    });
                }
            }
            TechniqueEffect::Heal => {
                q.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
                    cx: from.x, cy: from.y, cells: vec![(from.x, from.y)], motif: "lotus_bloom".to_string(), color_slot: 22, shockwave: high_tier_vfx,
                });
            }
        }
        if high_tier_vfx {
            q.push_vfx(crate::scene_popups::VfxEvent::CameraPulse { shake_px: 5, duration_ms: 160, flash_slot: vfx_color });
        }
    }

    let (base_t_xp, base_d_xp) = match tech.effect {
        TechniqueEffect::Strike => {
            if let Some(fe) = crate::tactical_realms::setpiece_at(world, target) {
                let _ = crate::tactical_realms::trigger_dungeon_setpiece(world, actor, fe, tech.element);
            } else if let Some(victim) = living_creature_at(world, target, actor) {
                technique_hit(world, actor, victim, &tech, None);
            } else {
                smash_destructible_prop_at(world, actor, target, 24);
            }
            (10, 3)
        }
        TechniqueEffect::Bolt => {
            let mut struck = None;
            let mut struck_prop = None;
            let mut struck_furniture = None;
            let mut stop_pos = target;
            for cell in TileMap::line(from, target) {
                if !world.resource::<TileMap>().is_walkable(cell) {
                    break;
                }
                stop_pos = cell;
                if let Some(fe) = crate::tactical_realms::setpiece_at(world, cell) {
                    struck_prop = Some(fe);
                    break;
                }
                if let Some(victim) = living_creature_at(world, cell, actor) {
                    struck = Some(victim);
                    break;
                }
                if let Some(fe) = destructible_prop_at(world, cell)
                    && (cell == target || world.get::<BlocksMovement>(fe).is_some())
                {
                    struck_furniture = Some(fe);
                    break;
                }
                if living_blocker_at(world, cell, actor).is_some() {
                    break;
                }
            }
            if let Some(fe) = struck_prop {
                let _ = crate::tactical_realms::trigger_dungeon_setpiece(world, actor, fe, tech.element);
            } else if let Some(fe) = struck_furniture {
                let _ = crate::furniture::damage_destructible_furniture(world, actor, fe, 24);
            } else {
                match struck {
                    Some(victim) => technique_hit(world, actor, victim, &tech, None),
                    None => {
                        if !smash_destructible_prop_at(world, actor, stop_pos, 24) {
                            if let Some(elem) = tech.element {
                                crate::surfaces::react_element_at(world, stop_pos, elem);
                            }
                            push_log_seen(world, &[actor], format!("{shown_name} dissipates into the air."));
                        }
                    }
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

/// Attempt to smash any destructible `PlacedFurniture` standing at `pos`.
fn smash_destructible_prop_at(world: &mut World, actor: Entity, pos: GridPos, dmg: i32) -> bool {
    if let Some(fe) = destructible_prop_at(world, pos) {
        return crate::furniture::damage_destructible_furniture(world, actor, fe, dmg).is_ok();
    }
    false
}

/// Execute a full 5-layer Modular Custom Dao Art with real delivery geometry, vows, payloads, and VFX.
#[allow(clippy::too_many_arguments)]
fn execute_custom_technique(
    world: &mut World,
    actor: Entity,
    tech: &crate::content::TechniqueDef,
    custom: &crate::dao_creation::CustomTechniqueDef,
    from: GridPos,
    target: GridPos,
    qi_spent: i32,
    power_pct: i32,
) {
    use crate::dao_creation::{ArtDelivery, ArtPayload, ArtVow, DaoSynergy, detect_synergy_for_technique};
    let synergy = detect_synergy_for_technique(custom);
    let now_tick = world.resource::<crate::systems::GameTime>().ticks;
    let actor_sid = world.get::<StableId>(actor).map_or(0, |s| s.0);
    if let Some(mut reg) = world.get_resource_mut::<crate::dao_creation::CustomArtsRegistry>() {
        if let Some(def) = reg.techniques.get_mut(&custom.id) {
            def.practice_uses = def.practice_uses.saturating_add(1);
        }
        if custom.vows.contains(&ArtVow::HeavyCooldown) {
            reg.cooldown_until.insert(format!("{actor_sid}:{}", custom.id), now_tick + 40);
        }
    }
    let my_fac = world.get::<Faction>(actor).map(|f| f.0.clone()).unwrap_or_default();
    let motif = custom.vfx_motif.id().to_string();
    let color = custom.resolved_vfx_color();
    let high_tier = matches!(custom.grade.as_str(), "earth" | "heaven" | "immortal")
        || custom.power_scale >= 120
        || matches!(custom.delivery, ArtDelivery::NovaRing | ArtDelivery::TargetedBlast | ArtDelivery::ChainArc);

    let mut dmg_mult: i64 = match custom.delivery {
        ArtDelivery::SingleStrike => 125,
        _ => 100,
    };
    if synergy == Some(DaoSynergy::CrimsonLotusDetonation) {
        dmg_mult = dmg_mult * 115 / 100;
    }
    for vow in &custom.vows {
        match vow {
            ArtVow::BloodSacrifice => {
                if let Some(mut h) = world.get_mut::<Health>(actor) {
                    let sac = (h.max * 15 / 100).max(1);
                    h.current = (h.current - sac).max(1);
                }
            }
            ArtVow::DesperateDao => {
                dmg_mult = dmg_mult * 125 / 100;
            }
            ArtVow::StanceStillOnly => {
                dmg_mult = dmg_mult * 115 / 100;
            }
            ArtVow::WindupStance => match world.get_mut::<CombatStatus>(actor) {
                Some(mut cs) => cs.rooted_turns = cs.rooted_turns.max(1),
                None => {
                    world.entity_mut(actor).insert(CombatStatus { stunned_turns: 0, rooted_turns: 1 });
                }
            },
            _ => {}
        }
    }

    if !custom.callout.is_empty() {
        world
            .resource_mut::<crate::scene_popups::ScenePopupQueue>()
            .push_floating(from, custom.callout.clone(), "callout");
    }

    let mut targets: Vec<Entity> = Vec::new();
    let mut impact_cells: Vec<(i32, i32)> = Vec::new();
    let is_enemy = |w: &World, e: Entity| -> bool {
        e != actor && w.get::<Faction>(e).is_none_or(|f| f.0 != my_fac)
    };

    match custom.delivery {
        ArtDelivery::SingleStrike => {
            impact_cells.push((target.x, target.y));
            if let Some(v) = living_creature_at(world, target, actor) {
                targets.push(v);
            }
            world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_vfx(
                crate::scene_popups::VfxEvent::Lunge { actor_sid, from_x: from.x, from_y: from.y, to_x: target.x, to_y: target.y, color_slot: color },
            );
        }
        ArtDelivery::CleaveArc => {
            let dx = (target.x - from.x).signum();
            let dy = (target.y - from.y).signum();
            let cells = [
                target,
                GridPos::new(from.x + dx - dy, from.y + dy + dx),
                GridPos::new(from.x + dx + dy, from.y + dy - dx),
            ];
            for c in cells {
                impact_cells.push((c.x, c.y));
                if let Some(v) = living_creature_at(world, c, actor)
                    && is_enemy(world, v)
                    && !targets.contains(&v)
                {
                    targets.push(v);
                }
            }
            world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_vfx(
                crate::scene_popups::VfxEvent::Lunge { actor_sid, from_x: from.x, from_y: from.y, to_x: target.x, to_y: target.y, color_slot: color },
            );
        }
        ArtDelivery::PiercingLine => {
            for cell in TileMap::line(from, target) {
                if !world.resource::<TileMap>().in_bounds(cell) || !world.resource::<TileMap>().is_walkable(cell) {
                    break;
                }
                impact_cells.push((cell.x, cell.y));
                if let Some(v) = living_creature_at(world, cell, actor)
                    && is_enemy(world, v)
                    && !targets.contains(&v)
                {
                    targets.push(v);
                }
            }
            world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_vfx(
                crate::scene_popups::VfxEvent::Beam { from_x: from.x, from_y: from.y, to_x: target.x, to_y: target.y, motif: motif.clone(), color_slot: color },
            );
        }
        ArtDelivery::NovaRing => {
            let mut rad = if matches!(custom.grade.as_str(), "earth" | "heaven" | "immortal") { 2 } else { 1 };
            if custom.evolution_milestone == "Grand Domain Pulse" {
                rad += 1;
            }
            let found: Vec<(Entity, GridPos)> = {
                let mut q = world.query_filtered::<(Entity, &GridPos, &Faction), (With<Health>, Without<Dead>)>();
                q.iter(world)
                    .filter(|(e, p, f)| *e != actor && f.0 != my_fac && p.chebyshev(from) <= rad)
                    .map(|(e, p, _)| (e, *p))
                    .collect()
            };
            for (e, p) in found {
                targets.push(e);
                impact_cells.push((p.x, p.y));
            }
            if impact_cells.is_empty() {
                impact_cells.push((from.x, from.y));
            }
        }
        ArtDelivery::TargetedBlast => {
            let full_sq = matches!(custom.grade.as_str(), "heaven" | "immortal");
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    if !full_sq && dx.abs() + dy.abs() > 1 {
                        continue;
                    }
                    let c = GridPos::new(target.x + dx, target.y + dy);
                    if !world.resource::<TileMap>().in_bounds(c) {
                        continue;
                    }
                    impact_cells.push((c.x, c.y));
                    if let Some(v) = living_creature_at(world, c, actor)
                        && is_enemy(world, v)
                        && !targets.contains(&v)
                    {
                        targets.push(v);
                    }
                }
            }
            world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_vfx(
                crate::scene_popups::VfxEvent::Beam { from_x: from.x, from_y: from.y, to_x: target.x, to_y: target.y, motif: motif.clone(), color_slot: color },
            );
        }
        ArtDelivery::DashThrough => {
            for cell in TileMap::line(from, target) {
                if !world.resource::<TileMap>().in_bounds(cell) {
                    break;
                }
                impact_cells.push((cell.x, cell.y));
                if let Some(v) = living_creature_at(world, cell, actor)
                    && is_enemy(world, v)
                    && !targets.contains(&v)
                {
                    targets.push(v);
                }
            }
            if world.resource::<TileMap>().is_walkable(target)
                && living_blocker_at(world, target, actor).is_none()
                && !crate::oaths::blocks_sealing_cage(world, actor, from, target)
                && crate::captivity::blocks_prison_door(world, actor, target).is_none()
                && let Some(mut gp) = world.get_mut::<GridPos>(actor)
            {
                *gp = target;
            }
            world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_vfx(
                crate::scene_popups::VfxEvent::Afterimage { from_x: from.x, from_y: from.y, to_x: target.x, to_y: target.y, color_slot: color },
            );
        }
        ArtDelivery::ChainArc => {
            if synergy == Some(DaoSynergy::ConductiveTempest) {
                crate::surfaces::place_surface(world, target, SurfaceKind::Water, Some(5));
            }
            let mut max_bounces = 3usize;
            if synergy == Some(DaoSynergy::ConductiveTempest) {
                max_bounces += 1;
            }
            if custom.evolution_milestone == "Nine-Heavens Storm" {
                max_bounces += 1;
            }
            let mut cur_pos = target;
            impact_cells.push((target.x, target.y));
            if let Some(first) = living_creature_at(world, target, actor) {
                targets.push(first);
                cur_pos = world.get::<GridPos>(first).copied().unwrap_or(target);
            }
            world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_vfx(
                crate::scene_popups::VfxEvent::Beam { from_x: from.x, from_y: from.y, to_x: cur_pos.x, to_y: cur_pos.y, motif: motif.clone(), color_slot: color },
            );
            for _ in 0..max_bounces {
                let wet = world.resource::<TileMap>().get(cur_pos).is_water()
                    || world
                        .get_resource::<crate::surfaces::SurfaceMap>()
                        .is_some_and(|sm| sm.0.get(&cur_pos).is_some_and(|c| c.kind == SurfaceKind::Water));
                let jump_r = if wet { 4 } else { 3 };
                let next_e = {
                    let mut q = world.query_filtered::<(Entity, &GridPos, &Faction), (With<Health>, Without<Dead>)>();
                    q.iter(world)
                        .filter(|(e, p, f)| *e != actor && f.0 != my_fac && !targets.contains(e) && p.chebyshev(cur_pos) <= jump_r)
                        .min_by_key(|(_, p, _)| p.chebyshev(cur_pos))
                        .map(|(e, p, _)| (e, *p))
                };
                let Some((ne, np)) = next_e else { break };
                world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_vfx(
                    crate::scene_popups::VfxEvent::Beam { from_x: cur_pos.x, from_y: cur_pos.y, to_x: np.x, to_y: np.y, motif: "jagged_lightning".to_string(), color_slot: color },
                );
                targets.push(ne);
                impact_cells.push((np.x, np.y));
                cur_pos = np;
            }
        }
        ArtDelivery::SelfPulse => {
            let base_heal = ((tech.heal as i64 * power_pct as i64 + 50) / 100).max(4) as i32;
            let has_life_siphon = custom.payloads.contains(&ArtPayload::LifeSiphon);
            let mut heal_amt = if has_life_siphon { base_heal * 135 / 100 } else { base_heal };
            let has_vajra = custom.payloads.contains(&ArtPayload::ArmorWeiyaPierce);
            if has_vajra {
                heal_amt += 3;
            }
            if synergy == Some(DaoSynergy::VajraSanctum) {
                heal_amt = heal_amt * 125 / 100;
                if let Some(mut ts) = world.get_mut::<TacticalState>(actor) {
                    ts.braced_turns = ts.braced_turns.max(2);
                }
            }
            if custom.payloads.contains(&ArtPayload::QiShieldGuard) {
                heal_amt += 8;
                if let Some(mut cs) = world.get_mut::<CombatStatus>(actor) {
                    cs.stunned_turns = 0;
                }
                if let Some(mut ts) = world.get_mut::<TacticalState>(actor) {
                    ts.braced_turns = ts.braced_turns.max(2);
                }
                world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(from, "QI WARD!", "qi");
            }
            if custom.payloads.contains(&ArtPayload::VenomBurnDot) {
                heal_amt += 4;
                if let Some(mut tox) = world.get_mut::<PillToxicity>(actor) {
                    tox.0 = tox.0.saturating_sub(4);
                }
            }
            if let Some(mut h) = world.get_mut::<Health>(actor) {
                h.current = (h.current + heal_amt).min(h.max);
            }
            if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
                let hd_drop = if has_vajra { 10 } else { 4 };
                cult.heart_demon = cult.heart_demon.saturating_sub(hd_drop);
            }
            let _ = crate::meridians::try_clear_blocked(world, actor);
            if has_life_siphon && world.resource_mut::<SimRng>().chance(30) {
                let _ = crate::meridians::mend(world, actor, 1);
            }
            if has_vajra {
                if let Some(mut cs) = world.get_mut::<CombatStatus>(actor) {
                    cs.rooted_turns = 0;
                }
                world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(from, "VAJRA WARD!", "qi");
            }
            if custom.payloads.contains(&ArtPayload::QiSiphon) {
                if let Some(mut q) = world.get_mut::<Qi>(actor) {
                    q.current = (q.current + 4).min(q.max);
                }
                if let Some(mut tox) = world.get_mut::<PillToxicity>(actor) {
                    tox.0 = tox.0.saturating_sub(2);
                }
                world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(from, "+4 Qi", "qi");
            }
            if custom.payloads.contains(&ArtPayload::PaintSurface) {
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let c = GridPos::new(from.x + dx, from.y + dy);
                        if world.resource::<TileMap>().in_bounds(c) {
                            impact_cells.push((c.x, c.y));
                        }
                    }
                }
            } else {
                impact_cells.push((from.x, from.y));
            }
            world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(from, format!("+{heal_amt} HP"), "heal");
            push_log_seen(world, &[actor], format!("Inner pulse from [{}] heals +{heal_amt} HP.", custom.name));
            if custom.payloads.contains(&ArtPayload::HeavyKnockback) {
                let adj: Vec<Entity> = {
                    let mut q = world.query_filtered::<(Entity, &GridPos, &Faction), (With<Health>, Without<Dead>)>();
                    q.iter(world)
                        .filter(|(e, p, f)| *e != actor && f.0 != my_fac && p.chebyshev(from) <= 1)
                        .map(|(e, _, _)| e)
                        .collect()
                };
                for foe in adj {
                    crate::systems::knockback_entity(world, actor, foe, 12, true);
                }
            }
            if custom.payloads.contains(&ArtPayload::RootBind) {
                let near: Vec<Entity> = {
                    let mut q = world.query_filtered::<(Entity, &GridPos, &Faction), (With<Health>, Without<Dead>)>();
                    q.iter(world)
                        .filter(|(e, p, f)| *e != actor && f.0 != my_fac && p.chebyshev(from) <= 2)
                        .map(|(e, _, _)| e)
                        .collect()
                };
                for foe in near {
                    match world.get_mut::<CombatStatus>(foe) {
                        Some(mut cs) => cs.rooted_turns = cs.rooted_turns.max(2),
                        None => {
                            world.entity_mut(foe).insert(CombatStatus { stunned_turns: 0, rooted_turns: 2 });
                        }
                    }
                    if let Some(fp) = world.get::<GridPos>(foe).copied() {
                        world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(fp, "ROOTED!", "qi");
                    }
                }
            }
        }
    }

    if custom.payloads.contains(&ArtPayload::PaintSurface) || synergy == Some(DaoSynergy::CrimsonLotusDetonation) {
        let skind = if synergy == Some(DaoSynergy::CrimsonLotusDetonation) {
            SurfaceKind::Fire
        } else {
            match custom.element {
                Some(Element::Fire) => SurfaceKind::Fire,
                Some(Element::Water) => SurfaceKind::Water,
                Some(Element::Wood) => SurfaceKind::PoisonMist,
                _ => SurfaceKind::SteamFog,
            }
        };
        let dur = if synergy == Some(DaoSynergy::CrimsonLotusDetonation) { 8 } else { 5 };
        for &(cx, cy) in &impact_cells {
            crate::surfaces::place_surface(world, GridPos::new(cx, cy), skind, Some(dur));
        }
    }

    let burst_cx = if custom.delivery == ArtDelivery::NovaRing || custom.delivery == ArtDelivery::SelfPulse { from.x } else { target.x };
    let burst_cy = if custom.delivery == ArtDelivery::NovaRing || custom.delivery == ArtDelivery::SelfPulse { from.y } else { target.y };
    {
        let mut q = world.resource_mut::<crate::scene_popups::ScenePopupQueue>();
        q.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
            cx: burst_cx, cy: burst_cy, cells: impact_cells.clone(), motif, color_slot: color, shockwave: high_tier,
        });
        if high_tier {
            q.push_vfx(crate::scene_popups::VfxEvent::CameraPulse { shake_px: 5, duration_ms: 170, flash_slot: color });
        }
    }

    let mut any_missed = false;
    if custom.delivery != ArtDelivery::SelfPulse {
        let shatter_terrain = custom.payloads.contains(&ArtPayload::TerrainShatter);
        let prop_dmg = if shatter_terrain { 60 } else { 24 };
        let (mw, mh) = {
            let m = world.resource::<TileMap>();
            (m.width(), m.height())
        };
        for &(cx, cy) in &impact_cells {
            let cpos = GridPos::new(cx, cy);
            if let Some(fe) = crate::tactical_realms::setpiece_at(world, cpos) {
                let _ = crate::tactical_realms::trigger_dungeon_setpiece(world, actor, fe, custom.element);
            } else {
                smash_destructible_prop_at(world, actor, cpos, prop_dmg);
            }
            if shatter_terrain && cx >= 2 && cx < mw - 2 && cy >= 2 && cy < mh - 2 {
                let cur_t = world.resource::<TileMap>().get(cpos);
                if matches!(cur_t, crate::grid::Tile::Wall | crate::grid::Tile::TimberFence) {
                    world.resource_mut::<TileMap>().set(cpos, crate::grid::Tile::Floor);
                    world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(cpos, "SHATTER!", "smash");
                }
            }
        }
        if custom.payloads.contains(&ArtPayload::QiShieldGuard) {
            if let Some(mut h) = world.get_mut::<Health>(actor) {
                h.current = (h.current + 5).min(h.max);
            }
            if let Some(mut ts) = world.get_mut::<TacticalState>(actor) {
                ts.braced_turns = ts.braced_turns.max(1);
            }
            world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(from, "QI WARD!", "qi");
        }
        let flurry = custom.payloads.contains(&ArtPayload::FlurryDouble);
        let hits = if flurry { 2 } else { 1 };
        let base_range = tech.damage.unwrap_or(crate::content::IntRange { min: 5, max: 9 });
        let pierce_armor = custom.payloads.contains(&ArtPayload::ArmorWeiyaPierce);
        let eff_pierce = pierce_armor.then_some(crate::weiya::WeiyaPierceSource::HeavenlyImmortalRelic);
        let innate_base = innate_attack_bonus(world, actor) as i64;
        let atk_res = crate::gear::equipped_gear_summary(world, actor).atk_resonance_pct as i64;
        let innate_atk = innate_base + (innate_base * atk_res / 100);
        let res_opt = crate::dongfu::dongfu_elemental_resonance(world, actor);
        let accuracy = (world.get::<Combat>(actor).map_or(70, |c| c.accuracy) as i32
            + tech.accuracy_bonus
            + (custom.perfection as i32 / 5))
            .clamp(20, 100) as u32;
        let mut killed_any = false;
        let mut notable_kill = false;

        for victim in targets {
            if !world.resource_mut::<SimRng>().chance(accuracy) {
                any_missed = true;
                let (vname, _) = label(world, victim);
                push_log_seen(world, &[actor, victim], format!("[{}] misses {vname}.", custom.name));
                if let Some(vp) = world.get::<GridPos>(victim).copied() {
                    world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(vp, "MISS", "miss");
                }
                continue;
            }
            if tech.element == Some(Element::Fire)
                && world
                    .get::<TacticalState>(victim)
                    .is_some_and(|t| t.quirk == Some(EliteQuirk::FireImmune))
            {
                if let Some(mut h) = world.get_mut::<Health>(victim) {
                    h.current = (h.current + 3).min(h.max);
                }
                if let Some(vp) = world.get::<GridPos>(victim).copied() {
                    world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(vp, "FIRE IMMUNE! +3 HP", "heal");
                }
                continue;
            }
            if world.get::<TacticalState>(victim).is_some_and(|t| t.braced_turns > 0) {
                if let Some(mut ts) = world.get_mut::<TacticalState>(victim) {
                    ts.braced_turns = 0;
                    if ts.intent == Some(EnemyIntentKind::Brace) {
                        ts.intent = None;
                    }
                }
                crate::surfaces::apply_stun(world, victim, 1);
                if let Some(vp) = world.get::<GridPos>(victim).copied() {
                    world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(vp, "GUARD BREAK!", "smash");
                }
            }
            let hp_before = world.get::<Health>(victim).map_or(0, |h| h.current);
            let victim_full_hp = world.get::<Health>(victim).is_some_and(|h| h.current >= h.max);
            let ambush_mult = if synergy == Some(DaoSynergy::ShadowlessFlash) && victim_full_hp { 125i64 } else { 100i64 };
            let armor = total_armor(world, victim);
            let mut eff_armor = if pierce_armor { armor / 2 } else { armor };
            if let Some((Element::Metal, t)) = crate::dongfu::dongfu_elemental_resonance(world, actor)
                && (tech.element == Some(Element::Metal) || tech.dao.as_deref() == Some("sword"))
            {
                let pen = (8 * t as i32).min(40);
                eff_armor = eff_armor * (100 - pen) / 100;
            }
            if tech.effect == TechniqueEffect::Bolt
                && crate::cultivation::has_keystone(world, actor, crate::cultivation::BuildKeystone::SoulSovereign)
            {
                eff_armor = eff_armor * 75 / 100;
            }
            let elem_pct = element_damage_percent(world, actor, victim, tech.element, tech.dao.as_deref()) as i64;
            let mut total_dmg = 0;

            for _ in 0..hits {
                let raw = world.resource_mut::<SimRng>().range_inclusive(base_range.min, base_range.max) as i64 + innate_atk;
                let mut amt = (raw * power_pct as i64 / 100 * dmg_mult / 100 * ambush_mult / 100 * elem_pct / 100).max(1);
                if flurry {
                    amt = (amt * 62 / 100).max(1);
                }
                let pre_armor = amt.clamp(1, i32::MAX as i64) as i32;
                let post_armor = (amt - eff_armor as i64).clamp(1, i32::MAX as i64) as i32;
                let final_dmg = crate::weiya::resolve_combat_weiya(
                    world,
                    actor,
                    victim,
                    post_armor,
                    pre_armor,
                    eff_pierce,
                )
                .0
                .max(1);
                total_dmg += final_dmg;
                world.resource_mut::<EventQueue>().push(SimEvent::Damage {
                    target: victim,
                    source: Some(actor),
                    amount: final_dmg,
                });
            }
            if let Some(vp) = world.get::<GridPos>(victim).copied() {
                world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(vp, format!("-{total_dmg}"), "dmg");
            }
            if let Some((re_elem, re_tier)) = res_opt {
                match re_elem {
                    Element::Water if tech.element == Some(Element::Water) => {
                        let refund = 1 + (re_tier as i32 / 3);
                        if let Some(mut q) = world.get_mut::<Qi>(actor) {
                            q.current = (q.current + refund).min(q.max);
                        }
                    }
                    Element::Wood if tech.element == Some(Element::Wood) => {
                        let heal = 2 + re_tier as i32;
                        if let Some(mut h) = world.get_mut::<Health>(actor) {
                            h.current = (h.current + heal).min(h.max);
                        }
                        if let Some(mut tox) = world.get_mut::<PillToxicity>(actor) {
                            tox.0 = tox.0.saturating_sub(1);
                        }
                    }
                    Element::Earth if tech.element == Some(Element::Earth) || tech.qi_cost <= 0 => {
                        let poise = 2 + re_tier as i32;
                        if let Some(mut h) = world.get_mut::<Health>(actor) {
                            h.current = (h.current + poise).min(h.max);
                        }
                    }
                    _ => {}
                }
            }
            if crate::cultivation::has_keystone(world, actor, crate::cultivation::BuildKeystone::GuSwarmHost) {
                let gu_rank = world
                    .get_resource::<crate::natal_alchemy::NatalAlchemyState>()
                    .map_or(0, |na| na.gu_rank as i32);
                let venom = 4 + gu_rank * 2;
                world.resource_mut::<EventQueue>().push(SimEvent::Damage { target: victim, source: Some(actor), amount: venom });
                if let Some(vp) = world.get::<GridPos>(victim).copied()
                    && world.resource::<SurfaceMap>().get(vp).is_some_and(|c| c.kind == SurfaceKind::PoisonMist)
                    && let Some(mut h) = world.get_mut::<Health>(actor)
                {
                    h.current = (h.current + 2).min(h.max);
                }
            }
            if let Some(elem) = tech.element {
                match world.get_mut::<ElementalDamageTaken>(victim) {
                    Some(mut track) => *track.0.entry(elem.label().to_string()).or_insert(0) += total_dmg,
                    None => {
                        let mut m = std::collections::BTreeMap::new();
                        m.insert(elem.label().to_string(), total_dmg);
                        world.entity_mut(victim).insert(ElementalDamageTaken(m));
                    }
                }
            }
            if total_dmg >= hp_before {
                killed_any = true;
                let is_notable = world.get::<crate::nemesis::NemesisMark>(victim).is_some()
                    || realm_order(world, victim) >= 3
                    || matches!(custom.grade.as_str(), "heaven" | "immortal");
                if is_notable {
                    notable_kill = true;
                }
            }
            for payload in &custom.payloads {
                match payload {
                    ArtPayload::HeavyKnockback => {
                        let kb_force = if synergy == Some(DaoSynergy::MountainBreaker) { 18 } else { 12 };
                        crate::systems::knockback_entity(world, actor, victim, kb_force, true);
                        if synergy == Some(DaoSynergy::MountainBreaker)
                            && let Some(vp) = world.get::<GridPos>(victim).copied()
                        {
                            for d in Direction::ALL {
                                smash_destructible_prop_at(world, actor, vp.step(d), 28);
                            }
                        }
                    }
                    ArtPayload::PullGrapple => {
                        if let Some(vp) = world.get::<GridPos>(victim).copied() {
                            let step = GridPos::new(vp.x + (from.x - vp.x).signum(), vp.y + (from.y - vp.y).signum());
                            if step != from
                                && world.resource::<TileMap>().is_walkable(step)
                                && living_blocker_at(world, step, victim).is_none()
                                && let Some(mut gp) = world.get_mut::<GridPos>(victim)
                            {
                                *gp = step;
                            }
                        }
                    }
                    ArtPayload::MeridianTear => {
                        if world.resource_mut::<SimRng>().chance(35) {
                            let _ = crate::meridians::injure_random_meridian(world, victim);
                        }
                    }
                    ArtPayload::LifeSiphon => {
                        let siphon_pct = if synergy == Some(DaoSynergy::SanguineCycle) { 45 } else { 30 };
                        let leach = (total_dmg * siphon_pct / 100).max(1);
                        let mut overhealed = false;
                        if let Some(mut h) = world.get_mut::<Health>(actor) {
                            overhealed = h.current + leach > h.max;
                            h.current = (h.current + leach).min(h.max);
                        }
                        if overhealed && synergy == Some(DaoSynergy::SanguineCycle)
                            && let Some(mut q) = world.get_mut::<Qi>(actor)
                        {
                            q.current = (q.current + 2).min(q.max);
                        }
                    }
                    ArtPayload::QiSiphon => {
                        if let Some(mut q) = world.get_mut::<Qi>(actor) {
                            q.current = (q.current + 3).min(q.max);
                        }
                    }
                    ArtPayload::StunImpact => match world.get_mut::<CombatStatus>(victim) {
                        Some(mut cs) => cs.stunned_turns = cs.stunned_turns.max(1),
                        None => {
                            world.entity_mut(victim).insert(CombatStatus { stunned_turns: 1, rooted_turns: 0 });
                        }
                    },
                    ArtPayload::RootBind => match world.get_mut::<CombatStatus>(victim) {
                        Some(mut cs) => cs.rooted_turns = cs.rooted_turns.max(2),
                        None => {
                            world.entity_mut(victim).insert(CombatStatus { stunned_turns: 0, rooted_turns: 2 });
                        }
                    },
                    ArtPayload::VenomBurnDot => {
                        world.resource_mut::<EventQueue>().push(SimEvent::Damage {
                            target: victim,
                            source: Some(actor),
                            amount: 4,
                        });
                        if let Some(vp) = world.get::<GridPos>(victim).copied() {
                            let sk = match custom.element {
                                Some(Element::Fire) => SurfaceKind::Fire,
                                Some(Element::Water) => SurfaceKind::Water,
                                Some(Element::Wood) => SurfaceKind::PoisonMist,
                                _ => SurfaceKind::SteamFog,
                            };
                            crate::surfaces::place_surface(world, vp, sk, Some(3));
                        }
                    }
                    _ => {}
                }
            }
        }
        if killed_any && custom.payloads.contains(&ArtPayload::KillRefund) && qi_spent > 0 {
            let mut refund = (qi_spent / 2).max(1);
            if synergy == Some(DaoSynergy::ShadowlessFlash) {
                refund += 1;
                if let Some(mut cs) = world.get_mut::<CombatStatus>(actor) {
                    cs.rooted_turns = 0;
                }
            }
            if let Some(mut q) = world.get_mut::<Qi>(actor) {
                q.current = (q.current + refund).min(q.max);
            }
            world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(from, format!("+{refund} Qi"), "heal");
        }
        if killed_any && world.get::<DirectPlayerControl>(actor).is_some() {
            let mut fame_now = 0u32;
            if let Some(mut reg) = world.get_resource_mut::<crate::dao_creation::CustomArtsRegistry>()
                && let Some(def) = reg.techniques.get_mut(&custom.id)
            {
                def.fame_kills = def.fame_kills.saturating_add(1);
                fame_now = def.fame_kills;
            }
            if (notable_kill && fame_now == 1) || fame_now.is_multiple_of(5) {
                let day = world.resource::<crate::systems::GameTime>().day() as u32;
                let cname = world.get::<DisplayName>(actor).map_or_else(|| "A cultivator".to_string(), |n| n.0.clone());
                if let Some(mut ws) = world.get_resource_mut::<crate::world_sim::WorldState>() {
                    ws.push_chronicle(
                        day,
                        "Dao Art",
                        format!("Jianghu murmurs as {cname}'s [{}] claims {fame_now} foe(s)!", custom.name),
                    );
                }
                if world.get_resource::<crate::sect::SectState>().is_some_and(|s| s.founded) {
                    world.resource_mut::<crate::sect::SectState>().prestige += 5;
                }
            }
        }
        if custom.payloads.contains(&ArtPayload::BlinkBack)
            && let Some(cur_pos) = world.get::<GridPos>(actor).copied()
            && cur_pos != from
            && world.resource::<TileMap>().is_walkable(from)
            && living_blocker_at(world, from, actor).is_none()
        {
            if let Some(mut gp) = world.get_mut::<GridPos>(actor) {
                *gp = from;
            }
            world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_vfx(
                crate::scene_popups::VfxEvent::Afterimage { from_x: cur_pos.x, from_y: cur_pos.y, to_x: from.x, to_y: from.y, color_slot: color },
            );
        }
    }
    crate::dao_creation::apply_technique_flaws(world, actor, &custom.id, any_missed);
}
