//! Runtime planar laws, heritage bonuses, faith shields, shrines, death hooks, and furniture dispatch.

use crate::components::*;
use crate::content::ContentRegistry;
use crate::diyu_celestial::CelestialDiyuState;
use crate::grid::{Direction, GridPos, Tile, TileMap};
use crate::immortal::ImmortalState;
use crate::sim::Simulation;
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use bevy_ecs::prelude::*;
use super::*;

/// Sum stat bonuses from all claimed Mystical Clan heritages, scaled by realm order so
/// heritages stay impactful from True Immortal through Immortal Monarch.
pub fn heaven_heritage_bonuses(world: &World, entity: Entity) -> (i32, i32, i32, i32) {
    if world.get::<DirectPlayerControl>(entity).is_none() {
        return (0, 0, 0, 0);
    }
    let Some(hd) = world.get_resource::<HeavenCourtDepthState>() else {
        return (0, 0, 0, 0);
    };
    let realm_order = world
        .get::<Cultivation>(entity)
        .and_then(|c| world.resource::<ContentRegistry>().realms.get(&c.realm))
        .map_or(0, |r| r.order);
    let (hp_scale, dmg_scale, arm_scale) = if realm_order >= 11 {
        let extra = (realm_order - 10) as i32;
        (80 + extra * 95, 65 + extra * 80, 45 + extra * 55)
    } else if realm_order >= 4 {
        (8 + realm_order as i32 * 4, 6 + realm_order as i32 * 3, 4 + realm_order as i32 * 2)
    } else {
        (1, 1, 1)
    };
    let (mut hp, mut dmg, mut arm, mut spd) = (0, 0, 0, 0);
    for hid in &hd.claimed_heritages {
        if let Some(tpl) = IMMORTAL_CLANS.iter().find(|t| t.heritage_id == hid.as_str()) {
            hp += tpl.hp_bonus * hp_scale;
            dmg += tpl.dmg_bonus * dmg_scale;
            arm += tpl.armor_bonus * arm_scale;
            spd += tpl.speed_bonus;
        }
    }
    (hp, dmg, arm, spd)
}

/// Absorb incoming damage with the player's Faith Golden-Body Shield. Returns remaining damage.
pub fn absorb_faith_shield(world: &mut World, target: Entity, amount: i32) -> i32 {
    if amount <= 0 || world.get::<DirectPlayerControl>(target).is_none() {
        return amount;
    }
    let Some(mut hd) = world.get_resource_mut::<HeavenCourtDepthState>() else {
        return amount;
    };
    if hd.faith_shield_hp <= 0 {
        return amount;
    }
    let absorbed = amount.min(hd.faith_shield_hp);
    hd.faith_shield_hp -= absorbed;
    let left = hd.faith_shield_hp;
    push_log(world, format!("Faith Golden-Body Shield absorbs {absorbed} damage ({left} shield left)."));
    amount - absorbed
}

/// Phoenix Nirvana Flame lethal-blow auto-revive (once per 14 days when heritage is claimed).
pub fn try_phoenix_nirvana_revive(world: &mut World, target: Entity) -> bool {
    if world.get::<DirectPlayerControl>(target).is_none() {
        return false;
    }
    let cur_day = (world.resource::<GameTime>().ticks / TICKS_PER_DAY) as u32;
    let can_revive = {
        let Some(hd) = world.get_resource::<HeavenCourtDepthState>() else {
            return false;
        };
        hd.claimed_heritages.iter().any(|h| h == "phoenix_nirvana_flame")
            && (hd.phoenix_nirvana_ready || cur_day >= hd.phoenix_nirvana_cd_day)
    };
    if !can_revive {
        return false;
    }
    {
        let mut hd = world.resource_mut::<HeavenCourtDepthState>();
        hd.phoenix_nirvana_ready = false;
        hd.phoenix_nirvana_cd_day = cur_day + 14;
    }
    if let Some(mut hp) = world.get_mut::<Health>(target) {
        hp.current = (hp.max * 45 / 100).max(1);
    }
    push_log(world, "Phoenix Nirvana Flame erupts! You rise from ember-ash at 45% HP!");
    true
}

/// Per-turn planar law effects while roaming Immortal planes.
pub fn tick_heaven_planar_laws(world: &mut World) {
    let cur_day = (world.resource::<GameTime>().ticks / TICKS_PER_DAY) as u32;
    let cur_world = world.resource::<ImmortalState>().current_world.clone();
    if cur_world == "mortal_jianghu" {
        return;
    }
    let do_tick = {
        let Some(mut hd) = world.get_resource_mut::<HeavenCourtDepthState>() else {
            return;
        };
        if cur_day > hd.last_law_tick_day {
            hd.last_law_tick_day = cur_day;
            true
        } else {
            false
        }
    };
    if !do_tick {
        return;
    }
    let player = world
        .query_filtered::<Entity, With<DirectPlayerControl>>()
        .iter(world)
        .next();
    let Some(player) = player else { return };
    match cur_world.as_str() {
        "star_iron_battlefield" => {
            if let Some(mut ap) = world.get_resource_mut::<crate::ascension_paths::AscensionPathsState>() {
                ap.tixiu.crucible_progress += 15;
            }
            push_log(world, "10x Titan-Gravity compresses your marrow (+15 Ti Xiu Crucible).");
        }
        "eternal_night_nether_heaven" => {
            if let Some(mut ap) = world.get_resource_mut::<crate::ascension_paths::AscensionPathsState>() {
                ap.soul.soul_force = (ap.soul.soul_force + 6).min(ap.soul.max_soul_force.max(6));
            }
        }
        "empyrean_court_capital" => {
            if let Some(mut cult) = world.get_mut::<Cultivation>(player) {
                cult.progress += 10;
            }
        }
        _ => {}
    }
    // Check Feisheng Quota deadline & Fengshen daily merit.
    let feng_bonus: i32 = world
        .resource::<HeavenCourtDepthState>()
        .fengshen_appointments
        .iter()
        .map(|a| a.daily_merit_bonus)
        .sum();
    if feng_bonus > 0 {
        world.resource_mut::<ImmortalState>().merit += feng_bonus;
    }
    let overdue = {
        let mut hd = world.resource_mut::<HeavenCourtDepthState>();
        if cur_day >= hd.planar_quota_due_day && hd.quota_enforcer_heat < 100 {
            hd.quota_enforcer_heat = (hd.quota_enforcer_heat + 15).min(100);
            hd.planar_quota_due_day = cur_day + 30;
            true
        } else {
            false
        }
    };
    if overdue {
        push_log(world, "Feisheng Jade Quota overdue! Celestial tax enforcers take note (+15 Quota Heat).");
    }
    let spawn_irs = {
        let hd = world.resource::<HeavenCourtDepthState>();
        hd.quota_enforcer_heat >= 60 && !hd.tax_exempt_shrine_active
    };
    if spawn_irs {
        let has_auditor = world.iter_entities().any(|er| {
            er.get::<Dead>().is_none()
                && er.get::<DisplayName>().is_some_and(|dn| dn.0 == "Celestial IRS Tax Auditor")
        });
        if !has_auditor {
            let ppos = world.get::<GridPos>(player).copied().unwrap_or(GridPos::new(10, 10));
            let spot = Direction::ALL
                .iter()
                .map(|d| ppos.step(*d))
                .find(|p| world.resource::<TileMap>().is_walkable(*p))
                .unwrap_or(ppos);
            let reg = world.resource::<ContentRegistry>().clone();
            if reg.creatures.contains_key("tianbing_guard") {
                let sid_val = {
                    let mut ns = world.resource_mut::<crate::sim::NextStableId>();
                    ns.0 += 1;
                    ns.0
                };
                let body = reg
                    .body_plans
                    .get("humanoid")
                    .map(|def| Body { parts: def.parts.iter().map(BodyPart::from_def).collect() })
                    .unwrap_or_default();
                world
                    .spawn((
                        StableId(sid_val),
                        spot,
                        DisplayName("Celestial IRS Tax Auditor".to_string()),
                        ProperName,
                        CreatureKind("tianbing_guard".to_string()),
                        Appearance {
                            glyph: 'T',
                            palette_index: 29,
                            sprite: Some("tianbing_guard".to_string()),
                        },
                        Energy { current: 0, speed: 100 },
                        Health { current: 60, max: 60 },
                        Combat { damage: crate::content::IntRange { min: 6, max: 10 }, accuracy: 85, armor: 4 },
                        Faction("orthodox_court".to_string()),
                        body,
                    ))
                    .insert((NeutralAi, BlocksMovement, Intent(None)));
            }
            let seal_target = world.iter_entities().find_map(|er| {
                let pf = er.get::<PlacedFurniture>()?;
                let dn = er.get::<DisplayName>()?;
                if pf.max_hp >= 5000 || pf.def_id.starts_with("auction_") || dn.0.contains("[SEIZURE SEAL]") {
                    return None;
                }
                let gp = er.get::<GridPos>()?;
                (gp.chebyshev(ppos) <= 10).then_some(er.id())
            });
            if let Some(fe) = seal_target
                && let Some(mut dn) = world.get_mut::<DisplayName>(fe)
            {
                dn.0.push_str(" [SEIZURE SEAL]");
            }
            push_log(
                world,
                "A Celestial IRS Tax Auditor arrives with glowing golden Seizure Seals! Claim Tax-Exempt Shrine status to waive them.",
            );
        }
    }
}

/// Phase 24: True-Body unsuppressed mortals suffer cracked wood floors, splashed bridges, and frantic tributes.
pub fn on_true_body_step(world: &mut World, actor: Entity, to: GridPos) {
    if world.get::<DirectPlayerControl>(actor).is_none() {
        return;
    }
    let is_true_body = world
        .get_resource::<HeavenCourtDepthState>()
        .is_some_and(|hd| matches!(hd.descent_mode, MortalDescentMode::TrueBodyUnsuppressed));
    if !is_true_body || world.resource::<ImmortalState>().current_world != "mortal_jianghu" {
        return;
    }
    let tile = world.resource::<TileMap>().get(to);
    if tile == Tile::WoodFloor {
        world.resource_mut::<TileMap>().set(to, Tile::Floor);
        push_log(world, "Your unsuppressed immortal weight cracks the wooden floorboards beneath your boots!");
    } else if tile == Tile::Bridge {
        crate::surfaces::place_surface(world, to, crate::surfaces::SurfaceKind::Water, Some(8));
        push_log(world, "The canal bridge groans and splashes under your True Body!");
    }
    let ticks = world.resource::<GameTime>().ticks;
    if ticks.is_multiple_of(5) {
        let has_mortal = world.iter_entities().any(|er| {
            er.id() != actor
                && er.get::<Dead>().is_none()
                && er.contains::<NeutralAi>()
                && er.get::<GridPos>().is_some_and(|gp| gp.chebyshev(to) <= 4)
        });
        if has_mortal {
            if let Some(mut w) = world.get_mut::<Wallet>(actor) {
                w.add(CurrencyKind::CopperCash, 10);
            }
            push_log(
                world,
                "Panicked mortals toss +10c tribute at your feet begging you to descend in a polite Avatar!",
            );
        }
    }
}

/// Daily tick for grounded Mortal Faith Shrines (Xianghuo) and True-Body Rejection Lightning.
pub fn tick_faith_shrines_and_rejection_day(world: &mut World, next_day: u32) {
    let mut total_gain = 0i32;
    let mut new_crisis = None;
    let mut rejection_hit = false;
    {
        let Some(mut hd) = world.get_resource_mut::<HeavenCourtDepthState>() else {
            return;
        };
        let franchised = hd.franchised_weasel_shrines.clone();
        for (idx, shrine) in hd.faith_shrines.iter_mut().enumerate() {
            let mult = if shrine.crisis.is_some() { 1 } else { 3 };
            let mut gain = (shrine.devotees as i32 / 10).max(2) * mult;
            if franchised.contains(&shrine.site_id) {
                gain += (gain * 40) / 100;
            }
            total_gain += gain;
            if shrine.crisis.is_none() && (next_day + idx as u32).is_multiple_of(12) {
                let kind = match (next_day + idx as u32) % 3 {
                    0 => "Drought & River Drying",
                    1 => "Bandit Tribute Raid",
                    _ => "False-God Heresy",
                };
                shrine.crisis = Some(kind.to_string());
                new_crisis = Some((shrine.site_name.clone(), kind.to_string()));
            }
        }
        if matches!(hd.descent_mode, MortalDescentMode::TrueBodyUnsuppressed)
            && next_day > hd.rejection_lightning_day
        {
            hd.rejection_lightning_day = next_day;
            hd.rejection_strikes += 1;
            rejection_hit = true;
        }
    }
    if total_gain > 0
        && let Some(mut cd) = world.get_resource_mut::<CelestialDiyuState>()
    {
        cd.incense_power += total_gain;
    }
    if let Some((site, kind)) = new_crisis {
        push_log(world, format!("Faith Shrine Crisis at {site}: {kind}!"));
    }
    if rejection_hit {
        let player = world
            .query_filtered::<Entity, With<DirectPlayerControl>>()
            .iter(world)
            .next();
        if let Some(p) = player {
            let strikes = world.resource::<HeavenCourtDepthState>().rejection_strikes as i32;
            let dmg = 12 + strikes * 8;
            if let Some(mut hp) = world.get_mut::<Health>(p) {
                hp.current = (hp.current - dmg).max(1);
            }
            push_log(world, format!("Planar Rejection Lightning strikes your unsuppressed True Body (-{dmg} HP)!"));
        }
    }
}

/// Record slain 2x2 Apex Bosses or advance Lingxiao Gauntlet when defenders fall.
pub fn on_celestial_boss_or_raid_slain(world: &mut World, victim: Entity, killer: Option<Entity>) {
    let from_player = killer.is_some_and(|k| {
        world.get::<DirectPlayerControl>(k).is_some()
            || world.get::<Companion>(k).is_some()
    });
    if !from_player {
        return;
    }
    let Some(ckind) = world.get::<CreatureKind>(victim).map(|k| k.0.clone()) else {
        return;
    };
    if matches!(
        ckind.as_str(),
        "nine_plume_astral_roc"
            | "star_iron_void_behemoth"
            | "abyssal_nether_qilin"
            | "primordial_jade_horn_dragon"
    ) {
        let mut hd = world.resource_mut::<HeavenCourtDepthState>();
        if !hd.apex_bosses_slain.contains(&ckind) {
            hd.apex_bosses_slain.push(ckind.clone());
        }
        push_log(world, format!("Apex Immortal Boss [{ckind}] slain! Planar Trophy recorded!"));
        world.resource_mut::<ImmortalState>().merit += 120;
    }
    if ckind == "jade_sovereign_haotian" {
        let mut hd = world.resource_mut::<HeavenCourtDepthState>();
        hd.sovereign_crowned = true;
        hd.lingxiao_gauntlet_stage = 3;
        world.resource_mut::<CelestialDiyuState>().is_celestial_emperor = true;
        world.resource_mut::<ImmortalState>().merit += 300;
        world.resource_mut::<ImmortalState>().office = Some("empyrean_grand_regent".to_string());
        world.resource_mut::<ImmortalState>().purge_heat = 0;
        push_log(world, "Jade Sovereign Haotian falls! You claim the Thirty-Third Empyrean Throne (+300 Merit)!");
    }
}

/// Restore suppressed Lower-Realm Avatar cultivation when ascending back from Mortal Jianghu.
pub fn restore_avatar_if_ascending(world: &mut World) {
    let saved = {
        let mut hd = world.resource_mut::<HeavenCourtDepthState>();
        match std::mem::take(&mut hd.descent_mode) {
            MortalDescentMode::LowerRealmAvatar {
                saved_realm,
                saved_stage,
                saved_method,
            } => Some((saved_realm, saved_stage, saved_method)),
            MortalDescentMode::TrueBodyUnsuppressed | MortalDescentMode::None => None,
        }
    };
    if let Some((realm, stage, method)) = saved {
        let player = world
            .query_filtered::<Entity, With<DirectPlayerControl>>()
            .iter(world)
            .next();
        if let Some(p) = player {
            if let Some(mut cult) = world.get_mut::<Cultivation>(p) {
                cult.realm = realm;
                cult.stage = stage;
                cult.method = method;
            }
            crate::cultivation::recompute_stats(world, p);
            push_log(world, "Your Mortal Avatar dissolves back into Immortal Essence; full cultivation restored!");
        }
    }
}

pub fn handle_heaven_furniture(
    sim: &mut Simulation,
    _player: Entity,
    _fe: Entity,
    def_id: &str,
    _act: crate::furniture::FurnitureAction,
) -> Result<String, String> {
    match def_id {
        "yaochi_peach_tree" | "bagua_pill_furnace" => {
            sim.heaven_court_action_inner(HeavenCourtAction::LootCelestialVaultFixture, false)
        }
        "immortal_ascension_pool" => {
            sim.heaven_court_action_inner(HeavenCourtAction::SpawnAscensionPoolArrivals, false)
        }
        "fengshen_investiture_stele" => {
            let cnt = sim.world().resource::<HeavenCourtDepthState>().fengshen_appointments.len();
            Ok(format!("Fengshen Investiture Stele glows ({cnt} mortal kin appointed to Court posts)."))
        }
        "clan_bloodline_trial_altar" => {
            let hd = sim.world().resource::<HeavenCourtDepthState>();
            if hd.active_clan_trial.as_ref().is_some_and(|t| !t.completed) {
                sim.heaven_court_action_inner(HeavenCourtAction::CompleteClanBloodlineTrial, false)
            } else {
                let plane = sim.immortal_state().current_world.clone();
                let first_clan = clans_for_plane(&plane)
                    .into_iter()
                    .find(|c| !hd.completed_clan_trials.iter().any(|x| x == c.id))
                    .map(|c| c.id.to_string())
                    .unwrap_or_else(|| "imm_clan_phoenix_zhuque".to_string());
                sim.heaven_court_action_inner(HeavenCourtAction::StartClanBloodlineTrial(first_clan), false)
            }
        }
        "censorate_field_ledger" => {
            sim.heaven_court_action_inner(HeavenCourtAction::CensorInspectDossier(0), false)
        }
        "ascension_relay_altar" => {
            sim.heaven_court_action_inner(HeavenCourtAction::PullMortalRosterUpward, false)
        }
        _ => Err("Not a celestial landmark fixture.".to_string()),
    }
}

/// Prompt the player immediately when they slay an active Bloodline Trial Guardian or
/// Celestial Exam Examiner Guard (without breaking callers that invoke completion afterward).
pub(crate) fn on_heaven_court_entity_death(world: &mut World, entity: Entity) {
    let Some(sid) = world.get::<StableId>(entity).map(|s| s.0) else {
        return;
    };
    let (trial_hit, exam_hit) = {
        let Some(hd) = world.get_resource::<HeavenCourtDepthState>() else {
            return;
        };
        let th = hd
            .active_clan_trial
            .as_ref()
            .filter(|t| !t.completed && t.guardian_sid == Some(sid))
            .map(|t| t.clan_id.clone());
        let eh = hd.exam_stage == 2 && hd.exam_duel_sid == Some(sid);
        (th, eh)
    };
    if let Some(cid) = trial_hit {
        let cname = immortal_clan_template(&cid).map_or(cid.as_str(), |t| t.name);
        let msg = format!(
            "Bloodline Trial Guardian defeated for {cname}! Open Heaven Court (U) or touch the Trial Altar to claim your heritage."
        );
        push_log(world, msg.clone());
        if let Some(mut pq) = world.get_resource_mut::<crate::scene_popups::ScenePopupQueue>() {
            pq.push_toast(msg, "gold");
        }
    }
    if exam_hit {
        let msg = "Celestial Examiner Guard defeated! Open Heaven Court (U) to complete Stage 2 of the Celestial Exam.".to_string();
        push_log(world, msg.clone());
        if let Some(mut pq) = world.get_resource_mut::<crate::scene_popups::ScenePopupQueue>() {
            pq.push_toast(msg, "gold");
        }
    }
}
