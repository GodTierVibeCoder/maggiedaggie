use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveTribulation {
    pub target_id: u64,
    pub waves_left: u8,
    pub waves_done: u8,
    pub strikes: Vec<GridPos>,
    pub spawn_avatar: bool,
    /// Counts down on `tick_schedule` so a newly telegraphed Wave 1 sits on screen for 1 full
    /// player action before detonating.
    #[serde(default)]
    pub delay_ticks: u8,
    /// Realm id granted upon surviving all waves of this tribulation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_realm: Option<String>,
    /// Target realm order for bolt scaling.
    #[serde(default)]
    pub realm_order: u32,
    #[serde(default)]
    pub scarlet_karma: bool,
    #[serde(default)]
    pub spawned_heart_clone: bool,
    /// Batch F: Tactical tribulation calamity modifiers rolled when clouds gather.
    #[serde(default)]
    pub modifiers: Vec<crate::proc_systems::TribulationModifier>,
}

/// Ongoing Heavenly Tribulation storm across turns.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TribulationState {
    pub active: Option<ActiveTribulation>,
    /// True when the active storm is the 9-wave Ascension Tribulation.
    #[serde(default)]
    pub ascension_storm: bool,
    /// *Ti Xiu* bare-handed `[Fist-Shatter Sky-Thunder]` stance active during storm.
    #[serde(default)]
    pub fist_shatter_stance: bool,
    #[serde(default)]
    pub bolts_punched: u8,
    #[serde(default)]
    pub bolts_severed: u8,
    #[serde(default)]
    pub saboteur_spawned: bool,
    #[serde(default)]
    pub gate_pos: Option<GridPos>,
    #[serde(default)]
    pub last_bolt_report: String,
}

/// Coordinates and creature id queued for spawning during tribulation settlement.
#[derive(Resource, Debug, Clone, Default)]
pub struct PendingTribulationSpawn(pub Option<(GridPos, String)>);


fn pick_strike_cells(world: &mut World, center: GridPos, target_entity: Option<Entity>) -> Vec<GridPos> {
    let trespassers: Vec<GridPos> = {
        let mut q = world.query_filtered::<(Entity, &GridPos), (With<Health>, Without<Dead>)>();
        q.iter(world)
            .filter(|(e, p)| Some(*e) != target_entity && center.chebyshev(**p) <= 3)
            .map(|(_, p)| *p)
            .take(2)
            .collect()
    };
    let candidates: Vec<GridPos> = {
        let map = world.resource::<TileMap>();
        let mut list = Vec::new();
        for dy in -2..=2 {
            for dx in -2..=2 {
                let p = GridPos::new(center.x + dx, center.y + dy);
                if p != center && map.is_walkable(p) {
                    list.push(p);
                }
            }
        }
        list
    };
    let mut strikes = vec![center];
    for p in trespassers {
        if !strikes.contains(&p) {
            strikes.push(p);
        }
    }
    for _ in 0..3 {
        if strikes.len() >= 4 {
            break;
        }
        if let Some(p) = world.resource_mut::<SimRng>().pick_weighted(&candidates, |_| 1).copied()
            && !strikes.contains(&p)
        {
            strikes.push(p);
        }
    }
    strikes
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SacrificialWardTier {
    GroundingT1,
    LegacyWardJade,
    AegisT2,
    FateSubstituteT3,
}

impl SacrificialWardTier {
    fn from_tags(tags: &[String]) -> Self {
        if tags.iter().any(|t| t == "tribulation_insure_t3") {
            Self::FateSubstituteT3
        } else if tags.iter().any(|t| t == "tribulation_insure_t2") {
            Self::AegisT2
        } else if tags.iter().any(|t| t == "tribulation_insure_t1") {
            Self::GroundingT1
        } else {
            Self::LegacyWardJade
        }
    }

    fn rank(self) -> u8 {
        match self {
            Self::GroundingT1 => 1,
            Self::LegacyWardJade => 2,
            Self::AegisT2 => 3,
            Self::FateSubstituteT3 => 4,
        }
    }
}

fn consume_sacrificial_tribulation_item(
    world: &mut World,
    victim: Entity,
    incoming_dmg: i32,
    cur_hp: i32,
    max_hp: i32,
) -> Option<(String, SacrificialWardTier)> {
    let reg = world.resource::<ContentRegistry>();
    let mut candidates: Vec<(Entity, String, bool, SacrificialWardTier)> = Vec::new();
    if let Some(inv) = world.get::<Inventory>(victim) {
        for &item in &inv.items {
            if let Some(kind) = world.get::<ItemKind>(item)
                && let Some(def) = reg.items.get(&kind.0)
                && def.tags.iter().any(|t| t == "sacrificial_tribulation")
            {
                let tier = SacrificialWardTier::from_tags(&def.tags);
                candidates.push((item, def.name.clone(), false, tier));
            }
        }
    }
    if let Some(body) = world.get::<Body>(victim) {
        for item in body.equipped() {
            if let Some(kind) = world.get::<ItemKind>(item)
                && let Some(def) = reg.items.get(&kind.0)
                && def.tags.iter().any(|t| t == "sacrificial_tribulation")
            {
                let tier = SacrificialWardTier::from_tags(&def.tags);
                candidates.push((item, def.name.clone(), true, tier));
            }
        }
    }
    let is_lethal = incoming_dmg >= cur_hp;
    let is_massive = incoming_dmg.saturating_mul(100) >= max_hp.max(1).saturating_mul(35);
    candidates.retain(|(_, _, _, tier)| *tier != SacrificialWardTier::FateSubstituteT3 || is_lethal || is_massive);
    let chosen = if is_lethal {
        candidates.into_iter().max_by_key(|(_, _, _, tier)| tier.rank())
    } else {
        candidates.into_iter().min_by_key(|(_, _, _, tier)| tier.rank())
    };
    let (item, name, equipped, tier) = chosen?;
    if equipped {
        if let Some(mut body) = world.get_mut::<Body>(victim) {
            for part in &mut body.parts {
                if part.equipped == Some(item) {
                    part.equipped = None;
                }
            }
        }
    } else if let Some(mut inv) = world.get_mut::<Inventory>(victim) {
        inv.items.retain(|e| *e != item);
    }
    let _ = world.despawn(item);
    Some((name, tier))
}

/// Start a multi-wave Heavenly Tribulation storm around `actor`.
pub fn start_tribulation(
    world: &mut World,
    actor: Entity,
    base_waves: u8,
    karma: i32,
    pending_realm: Option<String>,
    realm_order: u32,
) {
    let Some(sid) = world.get::<StableId>(actor).map(|s| s.0) else { return };
    let Some(pos) = world.get::<GridPos>(actor).copied() else { return };
    let extra = if karma <= -60 {
        2
    } else if karma <= -20 {
        1
    } else {
        0
    };
    let thunder_magnet = world
        .get::<crate::destiny::DestinyFate>(actor)
        .is_some_and(|df| df.has_flaw("thunder_magnet"));
    let scarlet_karma = karma <= -20 || thunder_magnet;
    let total_waves = base_waves
        .saturating_add(extra)
        .saturating_add(u8::from(thunder_magnet))
        .saturating_add(u8::from(
            world.get::<DirectPlayerControl>(actor).is_some()
                && world
                    .get_resource::<crate::cultivation::crucible::CultivationRitualState>()
                    .is_some_and(|s| s.lightning_gamble_armed),
        ));
    let mod_count = if realm_order >= 11 { 3 } else if realm_order >= 5 { 2 } else { 1 };
    let seed = world.get_resource::<crate::rng::WorldSeed>().map_or(23, |s| s.0);
    let modifiers = crate::proc_systems::roll_tribulation_modifiers(seed, realm_order, mod_count);
    let mod_names = modifiers.iter().map(|m| m.label()).collect::<Vec<_>>().join(", ");
    let strikes = pick_strike_cells(world, pos, Some(actor));
    world.resource_mut::<TribulationState>().active = Some(ActiveTribulation {
        target_id: sid,
        waves_left: total_waves,
        waves_done: 0,
        strikes,
        spawn_avatar: total_waves >= 2 || scarlet_karma,
        delay_ticks: 1,
        pending_realm,
        realm_order,
        scarlet_karma,
        spawned_heart_clone: false,
        modifiers,
    });
    let cloud_desc = if scarlet_karma { "Scarlet Karma thunderclouds" } else { "Dark thunderclouds" };
    push_log_seen(
        world,
        &[actor],
        format!("{cloud_desc} gather overhead ({mod_names}), {total_waves} waves of Heavenly Tribulation descend!"),
    );
}

/// Advance the active Heavenly Tribulation by one turn.
pub fn tick_tribulation(world: &mut World) {
    let Some(mut active) = world.resource_mut::<TribulationState>().active.take() else { return };
    if active.delay_ticks > 0 {
        active.delay_ticks -= 1;
        world.resource_mut::<TribulationState>().active = Some(active);
        return;
    }
    let strikes = active.strikes.clone();
    let (is_ascension_storm, fist_shatter) = {
        let ts = world.resource::<TribulationState>();
        (ts.ascension_storm, ts.fist_shatter_stance)
    };
    let target_max_hp = world
        .resource::<crate::social::StableIndex>()
        .get(StableId(active.target_id))
        .and_then(|e| world.get::<Health>(e))
        .map_or(100, |h| h.max.max(20));
    let flat_floor = 6 + active.realm_order.saturating_sub(3) as i32 * 4 + active.waves_done as i32 * 3;
    let norm_pct = (12 + (active.waves_done as i32) * 3).min(24);
    let mut base_dmg = flat_floor.max(target_max_hp * norm_pct / 100);
    if is_ascension_storm {
        let pct = (30 + (active.waves_done as i32) * 35 / 10).min(58);
        base_dmg = base_dmg.max(target_max_hp * pct / 100);
    }
    if active.scarlet_karma {
        base_dmg = base_dmg * 125 / 100;
    }
    let strike_set: BTreeSet<GridPos> = strikes.iter().copied().collect();
    let hit_targets: Vec<Entity> = {
        let mut q = world.query_filtered::<(Entity, &GridPos), (With<Health>, Without<Dead>)>();
        q.iter(world).filter(|(_, p)| strike_set.contains(*p)).map(|(e, _)| e).collect()
    };
    let target_entity = world
        .resource::<crate::social::StableIndex>()
        .get(StableId(active.target_id))
        .filter(|e| world.get::<Dead>(*e).is_none());

    for &p in &strikes {
        crate::surfaces::place_surface(world, p, SurfaceKind::Fire, Some(3));
        world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_vfx(
            crate::scene_popups::VfxEvent::TribulationPillar { x: p.x, y: p.y, shockwave: true },
        );
    }
    if !strikes.is_empty() {
        world.resource_mut::<crate::scene_popups::ScenePopupQueue>().push_vfx(
            crate::scene_popups::VfxEvent::CameraPulse { shake_px: 6, duration_ms: 220, flash_slot: 30 },
        );
    }
    for victim in &hit_targets {
        let vpos = world.get::<GridPos>(*victim).copied().unwrap_or_default();
        if Some(*victim) == target_entity {
            let _ = crate::chaos::redirect_tribulation_bolt(world, *victim, base_dmg);
        }
        let rod_pct = crate::crafts::absorb_lightning_rod_at(world, vpos);
        let marrow_lv = crate::skills::skill_level(world, *victim, crate::skills::SkillId::ThunderMarrow) as i32;
        let marrow_pct = (marrow_lv * 5).min(40);
        let gear_ward_pct = crate::gear::equipped_gear_summary(world, *victim).tribulation_ward_pct;
        let scripture_ward_pct = if crate::dao_creation::active_custom_method(world, *victim)
            .is_some_and(|m| m.dao_law == crate::dao_creation::ScriptureLaw::TribulationWard)
        {
            15
        } else {
            0
        };
        let red_pct = (rod_pct + marrow_pct + gear_ward_pct + scripture_ward_pct).min(85);
        let mut eff_dmg = ((base_dmg * (100 - red_pct)) / 100).max(1);
        let is_trespasser = Some(*victim) != target_entity;
        let mut notes: Vec<String> = Vec::new();
        if rod_pct > 0 {
            notes.push("Lightning Rod grounded".to_string());
        }
        if gear_ward_pct > 0 {
            notes.push(format!("Gear Ward -{gear_ward_pct}%"));
        }
        let source = if is_trespasser {
            eff_dmg = (eff_dmg * 145 / 100).max(1);
            notes.push("Trespasser Wrath 145%!".to_string());
            if let (Some(te), Some(vic_sid)) = (target_entity, world.get::<StableId>(*victim).map(|s| s.0))
                && let Some(te_sid) = world.get::<StableId>(te).map(|s| s.0)
                && world
                    .resource::<crate::oaths::OathLedger>()
                    .has_non_aggression(te_sid, vic_sid, world.resource::<crate::systems::GameTime>().day() as u32)
            {
                notes.push("Literal 'own-hand' Oath holds".to_string());
            }
            target_entity
        } else {
            let karma = world.get::<Cultivation>(*victim).map_or(0, |c| c.karma);
            if karma >= 20 {
                let shield = (karma / 4).clamp(5, 30);
                eff_dmg = (eff_dmg - shield).max(1);
                notes.push(format!("Golden Merit -{shield}"));
            }
            let court_blessing = world.get::<DirectPlayerControl>(*victim).is_some()
                && world.resource::<crate::immortal::ImmortalState>().tribulation_blessings > 0;
            if court_blessing {
                eff_dmg = (eff_dmg * 75 / 100).max(1);
                notes.push("Rigged Court Thunder-Ward -25%".to_string());
            }
            let (cur_hp, max_hp) = world
                .get::<Health>(*victim)
                .map_or((1, 1), |h| (h.current, h.max));
            if let Some((ward_name, tier)) = consume_sacrificial_tribulation_item(world, *victim, eff_dmg, cur_hp, max_hp) {
                match tier {
                    SacrificialWardTier::GroundingT1 => {
                        eff_dmg = (eff_dmg * 40 / 100).max(1);
                        if let Some(mut qi) = world.get_mut::<Qi>(*victim) {
                            qi.current = (qi.current + 5).min(qi.max);
                        }
                        notes.push(format!("{ward_name} absorbed 60% (+5 Qi)"));
                    }
                    SacrificialWardTier::LegacyWardJade => {
                        eff_dmg = (eff_dmg / 4).max(1);
                        notes.push(format!("{ward_name} shattered"));
                    }
                    SacrificialWardTier::AegisT2 => {
                        eff_dmg = (eff_dmg * 20 / 100).max(1);
                        if cur_hp > 1 {
                            eff_dmg = eff_dmg.min(cur_hp - 1);
                        }
                        if let Some(mut c) = world.get_mut::<Cultivation>(*victim) {
                            c.heart_demon = c.heart_demon.saturating_sub(8);
                        }
                        notes.push(format!("{ward_name} absorbed 80% (Life-Ward, -8 Heart Demon)"));
                    }
                    SacrificialWardTier::FateSubstituteT3 => {
                        eff_dmg = (eff_dmg * 5 / 100).max(1);
                        if cur_hp > 1 {
                            eff_dmg = eff_dmg.min(cur_hp - 1);
                        }
                        let heal = (max_hp * 20 / 100).max(5);
                        if let Some(mut h) = world.get_mut::<Health>(*victim) {
                            h.current = (h.current + heal).min(h.max);
                        }
                        if let Some(mut c) = world.get_mut::<Cultivation>(*victim) {
                            c.heart_demon = c.heart_demon.saturating_sub(15);
                        }
                        notes.push(format!("{ward_name} deceived Heaven (-95%, +20% HP, -15 Heart Demon)"));
                    }
                }
            }
            if world.get::<DirectPlayerControl>(*victim).is_some() {
                let ap = world.resource::<crate::ascension_paths::AscensionPathsState>();
                if ap.tixiu.dharma_totem == crate::ascension_paths::YaoDharmaTotem::BasaltTortoise {
                    eff_dmg = (eff_dmg * 78 / 100).max(1);
                    notes.push("Basalt Tortoise -22%".to_string());
                }
                let bound_blades = ap.soul.bound_blade_sids.len();
                let is_fist = fist_shatter;
                let has_fabao = world
                    .get::<Body>(*victim)
                    .is_some_and(|b| b.equipped().next().is_some());
                if is_fist {
                    eff_dmg = (eff_dmg * 55 / 100).max(1);
                    notes.push("Fist-Shatter Sky-Thunder!".to_string());
                    let mut ts = world.resource_mut::<TribulationState>();
                    ts.bolts_punched = ts.bolts_punched.saturating_add(1);
                    world.resource_mut::<crate::ascension_paths::AscensionPathsState>().tixiu.crucible_progress += 35;
                    crate::crucible_soul_depth::gain_region_exp(
                        world,
                        crate::ascension_paths::BodyRegion::Arms,
                        18,
                    );
                } else if bound_blades >= 2 {
                    eff_dmg = (eff_dmg * 72 / 100).max(1);
                    notes.push("Spirit-Blades Sever Bolt!".to_string());
                    let mut ts = world.resource_mut::<TribulationState>();
                    ts.bolts_severed = ts.bolts_severed.saturating_add(1);
                } else if has_fabao && is_ascension_storm {
                    eff_dmg = (eff_dmg * 85 / 100).max(1);
                    notes.push("Fabao Baptism -15%".to_string());
                }
            }
            None
        };
        let (who, is_player) = label(world, *victim);
        let suffix = if notes.is_empty() { String::new() } else { format!(" [{}]", notes.join(", ")) };
        let msg = if is_player {
            format!("Tribulation lightning strikes you for {eff_dmg} damage!{suffix}")
        } else {
            format!("Tribulation lightning strikes {} for {eff_dmg} damage!{suffix}", capitalize(&who))
        };
        push_log_seen(world, &[*victim], msg);
        world.resource_mut::<EventQueue>().push(SimEvent::Damage { target: *victim, source, amount: eff_dmg });
        crate::skills::practice(world, *victim, crate::skills::SkillId::ThunderMarrow, 1);
    }
    if hit_targets.is_empty() && !strikes.is_empty() {
        push_log(world, "A bolt of tribulation lightning shatters the stone beside you.");
    }

    if active.waves_left <= 1 {
        let was_ascension = {
            let mut ts = world.resource_mut::<TribulationState>();
            let a = ts.ascension_storm;
            ts.ascension_storm = false;
            ts.fist_shatter_stance = false;
            a
        };
        if let Some(te) = target_entity {
            if let Some(next_id) = active.pending_realm.take() {
                complete_realm_promotion(world, te, &next_id);
            }
            if was_ascension && let Some(pos) = world.get::<GridPos>(te).copied() {
                let gpos = Direction::ALL
                    .iter()
                    .map(|d| pos.step(*d))
                    .find(|p| world.resource::<TileMap>().is_walkable(*p))
                    .unwrap_or(pos);
                if world.resource::<ContentRegistry>().furniture.contains_key("golden_celestial_gate") {
                    let _ = crate::furniture::spawn_furniture(
                        world,
                        "golden_celestial_gate",
                        Some("spirit_jade"),
                        gpos,
                        None,
                        false,
                        None,
                    );
                }
                world.resource_mut::<TribulationState>().gate_pos = Some(gpos);
                world.resource_mut::<crate::immortal::ImmortalState>().celestial_gate_open = true;
                push_log_seen(
                    world,
                    &[te],
                    "The Nine-Heavens storm breaks! A radiant Golden Celestial Gate descends before you (step through or defy it!).",
                );
            }
            if active.spawn_avatar
                && !active.spawned_heart_clone
                && let Some(pos) = world.get::<GridPos>(te).copied()
            {
                let spot = Direction::ALL
                    .iter()
                    .map(|d| pos.step(*d))
                    .find(|p| world.resource::<TileMap>().is_walkable(*p))
                    .unwrap_or(pos);
                world.resource_mut::<PendingTribulationSpawn>().0 = Some((spot, "tribulation_lightning_spirit".to_string()));
            }
            gain_body_exp(world, te, 20);
            gain_soul_exp(world, te, 20);
            if let Some(mut cult) = world.get_mut::<Cultivation>(te) {
                cult.heart_demon = cult.heart_demon.saturating_sub(10);
            }
            push_log_seen(world, &[te], "The thunderclouds part, Heaven's lightning tempers your body and soul!");
            if world.get::<DirectPlayerControl>(te).is_some() {
                crate::duels::record_deed(world, "defied Heaven's Tribulation lightning");
                crate::persona_stats::grow_persona_stat(
                    world,
                    te,
                    crate::persona_stats::PersonaAttr::Willpower,
                    1,
                    "surviving Heavenly Tribulation",
                );
            }
        }
        return;
    }

    // Phase 8: Wave 2 open-air saboteur ambusher during Ascension Tribulation.
    if is_ascension_storm
        && active.waves_done == 1
        && !world.resource::<TribulationState>().saboteur_spawned
        && let Some(te) = target_entity
        && let Some(pos) = world.get::<GridPos>(te).copied()
    {
        world.resource_mut::<TribulationState>().saboteur_spawned = true;
        let spot = Direction::ALL
            .iter()
            .map(|d| pos.step(*d))
            .find(|p| world.resource::<TileMap>().is_walkable(*p))
            .unwrap_or(pos);
        world.resource_mut::<PendingTribulationSpawn>().0 = Some((spot, "karma_chain_enforcer".to_string()));
        push_log_seen(world, &[te], "A hidden rival slips into the storm edge to ambush you mid-tribulation!");
    }

    if !active.spawned_heart_clone
        && let Some(te) = target_entity
        && world.get::<Cultivation>(te).is_some_and(|c| c.heart_demon >= 30)
        && let Some(pos) = world.get::<GridPos>(te).copied()
    {
        active.spawned_heart_clone = true;
        let spot = Direction::ALL
            .iter()
            .map(|d| pos.step(*d))
            .find(|p| world.resource::<TileMap>().is_walkable(*p))
            .unwrap_or(pos);
        world.resource_mut::<PendingTribulationSpawn>().0 = Some((spot, "heart_demon_shadow".to_string()));
        push_log_seen(world, &[te], "Your heart demons tear free and manifest in the storm!");
    }

    active.waves_left -= 1;
    active.waves_done += 1;
    let center = target_entity
        .and_then(|te| world.get::<GridPos>(te).copied())
        .or_else(|| strikes.first().copied())
        .unwrap_or_default();
    active.strikes = pick_strike_cells(world, center, target_entity);
    world.resource_mut::<TribulationState>().active = Some(active);
}
