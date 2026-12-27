//! Phase 2 (`v0.5.30`): Ranked *Biaoju* Mercenary Escort Tally & Tactical Local Caravan Ambush Skirmishes.
//!
//! Accepting a *Biaoju* escort contract from a physical `biaoju_escort_desk` starts an Overworld
//! caravan route. Passing near the ambush flashpoint (or reaching the destination before the
//! ambush triggers) pulls the player and their companions into a dedicated `44×26` Mountain-Pass
//! road skirmish defending a physical `spirit_ox_caravan_cart` entity across 2–3 raider waves.

use crate::components::*;
use crate::dungeon::Dungeon;
use crate::grid::{GridPos, Tile, TileMap};
use crate::overworld_map::freeze_current_chunk;
use crate::quests::{QuestLog, QuestObjectiveKind, QuestStatus};
use crate::scene_popups::ScenePopupQueue;
use crate::sim::{ActiveBiome, NextStableId, Simulation, ZoneName};
use crate::surfaces::SurfaceMap;
use crate::systems::{GameTime, PlayerVision, push_log};
use crate::world_sim::WorldState;
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BiaojuTallyRank {
    Iron,
    Bronze,
    Silver,
    Gold,
    Jade,
    Heaven,
}

impl BiaojuTallyRank {
    pub fn from_merit(merit: u32) -> Self {
        if merit >= 450 {
            Self::Heaven
        } else if merit >= 280 {
            Self::Jade
        } else if merit >= 160 {
            Self::Gold
        } else if merit >= 80 {
            Self::Silver
        } else if merit >= 30 {
            Self::Bronze
        } else {
            Self::Iron
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Iron => "Iron Tally",
            Self::Bronze => "Bronze Tally",
            Self::Silver => "Silver Tally",
            Self::Gold => "Gold Tally",
            Self::Jade => "Jade Tally",
            Self::Heaven => "Heaven Tally",
        }
    }

    pub const fn next_threshold(self) -> Option<u32> {
        match self {
            Self::Iron => Some(30),
            Self::Bronze => Some(80),
            Self::Silver => Some(160),
            Self::Gold => Some(280),
            Self::Jade => Some(450),
            Self::Heaven => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BiaojuCargoKind {
    #[default]
    StandardSilk,
    UnstablePillCask,
    DemonicBridePalanquin,
    RestlessAncestorCoffin,
    ImmortalSpiritRoosters,
}

impl BiaojuCargoKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::StandardSilk => "Standard Silk & Ledger",
            Self::UnstablePillCask => "Unstable Pill-Dreg Cask",
            Self::DemonicBridePalanquin => "Sealed Demonic Bride's Palanquin",
            Self::RestlessAncestorCoffin => "Restless Ancestor Coffin",
            Self::ImmortalSpiritRoosters => "Crate of Immortal Spirit-Roosters",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveBiaojuEscort {
    pub quest_id: u32,
    pub origin_xy: (i32, i32),
    pub dest_site_id: u16,
    pub dest_name: String,
    pub dest_xy: (i32, i32),
    pub ambush_xy: (i32, i32),
    pub star_rating: u8,
    pub cart_hp: i32,
    pub cart_max_hp: i32,
    pub in_skirmish: bool,
    pub ambush_resolved: bool,
    pub pristine_bonus: bool,
    pub wave: u8,
    pub total_waves: u8,
    pub cart_sid: Option<u64>,
    #[serde(default)]
    pub cargo_kind: BiaojuCargoKind,
    #[serde(default)]
    pub cargo_event_triggered: bool,
}

#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BiaojuState {
    pub tally_merit: u32,
    pub escorts_completed: u32,
    pub escorts_failed: u32,
    pub active_escort: Option<ActiveBiaojuEscort>,
}

impl BiaojuState {
    pub fn rank(&self) -> BiaojuTallyRank {
        BiaojuTallyRank::from_merit(self.tally_merit)
    }
}

fn build_caravan_pass_map() -> TileMap {
    let w = 44i32;
    let h = 26i32;
    let mut rows = vec![".".repeat(w as usize); h as usize];
    rows[0] = "#".repeat(w as usize);
    rows[(h - 1) as usize] = "#".repeat(w as usize);
    for row in rows.iter_mut().skip(1).take((h - 2) as usize) {
        let mut chars: Vec<char> = row.chars().collect();
        chars[0] = '#';
        chars[(w - 1) as usize] = '#';
        *row = chars.into_iter().collect();
    }
    let refs: Vec<&str> = rows.iter().map(String::as_str).collect();
    let mut map = TileMap::from_ascii(&refs);

    // East-West Mountain-Pass Highway corridor (y=11..=15).
    for y in 11..=15 {
        for x in 1..(w - 1) {
            map.set(GridPos::new(x, y), Tile::PavedRoad);
        }
    }
    // Tactical boulder cover outcrops north & south of the caravan choke point.
    for (ox, oy, rw, rh) in [
        (14i32, 6i32, 4, 2),
        (26, 6, 4, 2),
        (14, 18, 4, 2),
        (26, 18, 4, 2),
        (19, 9, 2, 1),
        (23, 16, 2, 1),
    ] {
        for dy in 0..rh {
            for dx in 0..rw {
                map.set(GridPos::new(ox + dx, oy + dy), Tile::Wall);
            }
        }
    }
    map
}

fn spawn_raider_wave(sim: &mut Simulation, wave: u8, total_waves: u8, star_rating: u8) {
    let is_boss_wave = wave >= total_waves;
    let base_count: usize = 2 + usize::from(star_rating >= 4) + usize::from(wave >= 2);
    let spawn_coords: [(i32, i32); 5] = [(9, 13), (35, 13), (10, 11), (34, 15), (22, 5)];
    for (i, &(sx, sy)) in spawn_coords.iter().enumerate().take(base_count) {
        let raw_pos = GridPos::new(sx, sy);
        let spot = sim.nearest_free_cell_except(raw_pos, &[]).unwrap_or(raw_pos);
        let is_boss = is_boss_wave && i == 0;
        let kind = if is_boss && sim.content().creatures.contains_key("bandit_chief") {
            "bandit_chief"
        } else if star_rating >= 5 && i % 2 == 1 && sim.content().creatures.contains_key("elder_spirit_boar") {
            "elder_spirit_boar"
        } else if i % 2 == 1 && sim.content().creatures.contains_key("wolf") {
            "wolf"
        } else {
            "jackal_bandit"
        };
        if let Ok(e) = sim.spawn_creature(kind, spot, false) {
            let mut em = sim.world_mut().entity_mut(e);
            em.remove::<NeutralAi>()
                .insert((HostileAi, Faction("black_wind_bandits".to_string())));
            if is_boss {
                em.insert((DisplayName("Black-Wind Caravan Hijacker".to_string()), ProperName));
                if let Some(mut hp) = em.get_mut::<Health>() {
                    let boost = 18 + (star_rating as i32) * 12;
                    hp.max += boost;
                    hp.current = hp.max;
                }
                if let Some(mut cmb) = em.get_mut::<Combat>() {
                    let bonus = 1 + (star_rating as i32 / 2);
                    cmb.damage.min += bonus;
                    cmb.damage.max += bonus + 2;
                }
            }
        }
    }
}

/// Begin tracking an active *Biaoju* escort route for an accepted escort contract.
pub fn start_biaoju_escort(sim: &mut Simulation, quest_id: u32) -> Result<String, String> {
    if sim
        .world()
        .resource::<BiaojuState>()
        .active_escort
        .is_some()
    {
        return Err("Complete or abandon your active Biaoju escort contract first.".to_string());
    }
    let (dest_site_id, star_rating, fallback_dest) = {
        let ql = sim.world().resource::<QuestLog>();
        let q = ql
            .quests
            .iter()
            .find(|q| q.id == quest_id)
            .ok_or("Unknown Biaoju escort contract.")?;
        if q.objective != QuestObjectiveKind::EscortBiaojuCaravan {
            return Err("That contract is not a Biaoju caravan escort.".to_string());
        }
        (q.biaoju_dest_site.unwrap_or(0), q.star_rating.clamp(1, 9), q.target_coords)
    };
    let ws = sim.world_state();
    let origin_xy = ws.player_overworld_pos();
    let (dest_name, dest_xy) = ws
        .sites
        .get(dest_site_id as usize)
        .map(|s| (s.name.clone(), (s.x, s.y)))
        .or_else(|| fallback_dest.map(|xy| ("Frontier Post".to_string(), xy)))
        .unwrap_or_else(|| ("Green Bamboo Market".to_string(), (origin_xy.0 + 12, origin_xy.1)));
    let ambush_xy = ((origin_xy.0 + dest_xy.0) / 2, (origin_xy.1 + dest_xy.1) / 2);
    let cart_max_hp = 120 + (star_rating as i32) * 40;
    let total_waves: u8 = if star_rating >= 4 { 3 } else { 2 };

    let cargo_kind = match (quest_id + dest_site_id as u32 + star_rating as u32) % 5 {
        0 => BiaojuCargoKind::StandardSilk,
        1 => BiaojuCargoKind::UnstablePillCask,
        2 => BiaojuCargoKind::DemonicBridePalanquin,
        3 => BiaojuCargoKind::RestlessAncestorCoffin,
        _ => BiaojuCargoKind::ImmortalSpiritRoosters,
    };
    sim.world_mut().resource_mut::<BiaojuState>().active_escort = Some(ActiveBiaojuEscort {
        quest_id,
        origin_xy,
        dest_site_id,
        dest_name: dest_name.clone(),
        dest_xy,
        ambush_xy,
        star_rating,
        cart_hp: cart_max_hp,
        cart_max_hp,
        in_skirmish: false,
        ambush_resolved: false,
        pristine_bonus: false,
        wave: 0,
        total_waves,
        cart_sid: None,
        cargo_kind,
        cargo_event_triggered: false,
    });
    sim.set_charted_atlas_route(Some(GridPos::new(dest_xy.0, dest_xy.1)));
    let msg = format!(
        "Biaoju Caravan formed [{}]! Escort the Spirit-Ox Cart to {dest_name} [{},{}] (Ambush watch near [{},{}]).",
        cargo_kind.label(), dest_xy.0, dest_xy.1, ambush_xy.0, ambush_xy.1
    );
    push_log(sim.world_mut(), msg.clone());
    Ok(msg)
}

/// Drop the player & active companions into the tactical `44×26` Mountain-Pass Caravan Skirmish.
pub fn enter_biaoju_ambush_skirmish(sim: &mut Simulation) -> Result<String, String> {
    let Some(mut escort) = sim
        .world()
        .resource::<BiaojuState>()
        .active_escort
        .clone()
    else {
        return Err("No active Biaoju caravan escort.".to_string());
    };
    if escort.in_skirmish {
        return Err("Already defending the Spirit-Ox Caravan Cart!".to_string());
    }
    let player = sim.player().ok_or("No active protagonist.")?;

    if sim.in_overworld_map() {
        crate::overworld_map::despawn_roving_markers(sim.world_mut());
        let mut ws = sim.world_mut().resource_mut::<WorldState>();
        ws.in_overworld_map = false;
        ws.active_skirmish = Some(escort.ambush_xy);
        ws.overworld_pos = Some(escort.ambush_xy);
        // Remove all non-traveller stray entities.
        let leader_sid = sim.world().get::<StableId>(player).map(|s| s.0);
        let mut keep = std::collections::BTreeSet::from([player]);
        let comps: Vec<Entity> = sim
            .world_mut()
            .query_filtered::<(Entity, &Companion), Without<Dead>>()
            .iter(sim.world())
            .filter(|(_, c)| Some(c.leader) == leader_sid)
            .map(|(e, _)| e)
            .collect();
        keep.extend(comps.iter().copied());
        for m in keep.clone() {
            if let Some(iv) = sim.world().get::<Inventory>(m) {
                keep.extend(iv.items.iter().copied());
            }
            if let Some(b) = sim.world().get::<Body>(m) {
                keep.extend(b.equipped());
            }
        }
        let despawn: Vec<Entity> = sim
            .world_mut()
            .query::<Entity>()
            .iter(sim.world())
            .filter(|e| !keep.contains(e) && sim.world().get::<StableId>(*e).is_some())
            .collect();
        for e in despawn {
            sim.world_mut().despawn(e);
        }
    } else {
        let _ = freeze_current_chunk(sim, false);
        let mut ws = sim.world_mut().resource_mut::<WorldState>();
        ws.active_skirmish = Some(escort.ambush_xy);
        ws.overworld_pos = Some(escort.ambush_xy);
    }

    let map = build_caravan_pass_map();
    let cart_pos = GridPos::new(22, 13);
    let p_spawn = GridPos::new(24, 13);
    let biome_id = if sim.content().biomes.contains_key("misty_bamboo_forest") {
        "misty_bamboo_forest"
    } else {
        "market_town"
    };
    {
        let w = sim.world_mut();
        w.insert_resource(ActiveBiome(biome_id.to_string()));
        w.insert_resource(ZoneName("Biaoju Escort Ambush, Protect the Caravan Cart!".to_string()));
        w.insert_resource(Dungeon::default());
        w.insert_resource(map.clone());
        w.insert_resource(SurfaceMap::default());
        w.insert_resource(PlayerVision::for_map(&map));
        crate::poi_directory::reset_floor_directory(w);
        w.entity_mut(player)
            .remove::<crate::poi_directory::ActivePursuit>()
            .insert((p_spawn, AutoTravel(None), Intent(None)));
    }

    // Bring companions beside player.
    let leader_sid = sim.world().get::<StableId>(player).map(|s| s.0);
    let comps: Vec<Entity> = sim
        .world_mut()
        .query_filtered::<(Entity, &Companion), Without<Dead>>()
        .iter(sim.world())
        .filter(|(_, c)| Some(c.leader) == leader_sid)
        .map(|(e, _)| e)
        .collect();
    for (i, comp) in comps.into_iter().enumerate() {
        let cp = GridPos::new(24, if i % 2 == 0 { 12 } else { 14 });
        sim.world_mut()
            .entity_mut(comp)
            .insert((cp, AutoTravel(None), Intent(None)));
    }

    // Spawn flanking cargo crates & stationary Spirit-Ox Caravan Cart.
    for crate_pos in [GridPos::new(21, 13), GridPos::new(23, 13)] {
        let _ = crate::furniture::spawn_furniture(
            sim.world_mut(),
            "wooden_chest",
            Some("ironwood"),
            crate_pos,
            Some("emerald_market"),
            false,
            None,
        );
    }
    let cart_kind = if sim.content().creatures.contains_key("spirit_ox_caravan_cart") {
        "spirit_ox_caravan_cart"
    } else {
        "emerald_caravan"
    };
    let cart_e = sim
        .spawn_creature(cart_kind, cart_pos, false)
        .map_err(|e| format!("{e}"))?;
    let cart_sid = sim.world().get::<StableId>(cart_e).map(|s| s.0);
    {
        let mut cem = sim.world_mut().entity_mut(cart_e);
        cem.remove::<HostileAi>().remove::<NpcSchedule>().insert((
            DisplayName("Biaoju Spirit-Ox Caravan Cart".to_string()),
            ProperName,
            NeutralAi,
            Faction("emerald_market".to_string()),
            Home(cart_pos),
            Health {
                current: escort.cart_max_hp,
                max: escort.cart_max_hp,
            },
        ));
    }

    escort.cart_hp = escort.cart_max_hp;
    escort.in_skirmish = true;
    escort.wave = 1;
    escort.cart_sid = cart_sid;
    let total_waves = escort.total_waves;
    sim.world_mut().resource_mut::<BiaojuState>().active_escort = Some(escort);

    spawn_raider_wave(sim, 1, total_waves, sim.biaoju_state().active_escort.as_ref().map_or(1, |e| e.star_rating));
    sim.refresh_vision();

    // Reveal the full mountain pass clearing so the player immediately sees approaching raiders.
    let mut vis = sim.world_mut().resource_mut::<PlayerVision>();
    for y in 4..22 {
        for x in 4..40 {
            vis.explored.insert(GridPos::new(x, y));
        }
    }

    let msg = format!(
        "Ambush! Raiders descend on the Spirit-Ox Caravan Cart, defend Wave 1/{total_waves}!"
    );
    sim.world_mut()
        .resource_mut::<ScenePopupQueue>()
        .push_toast(msg.clone(), "warn");
    push_log(sim.world_mut(), msg.clone());
    Ok(msg)
}

/// Check Overworld flashpoint trigger whenever the player travels near an active escort ambush point.
pub fn maybe_trigger_biaoju_ambush(sim: &mut Simulation, ow_pos: (i32, i32)) -> bool {
    let trigger = {
        let st = sim.world().resource::<BiaojuState>();
        st.active_escort.as_ref().is_some_and(|e| {
            !e.in_skirmish
                && !e.ambush_resolved
                && ((ow_pos.0 - e.ambush_xy.0).abs().max((ow_pos.1 - e.ambush_xy.1).abs()) <= 4
                    || (ow_pos.0 - e.dest_xy.0).abs().max((ow_pos.1 - e.dest_xy.1).abs()) <= 2)
        })
    };
    if trigger {
        enter_biaoju_ambush_skirmish(sim).is_ok()
    } else {
        // If ambush is already resolved and player arrives at destination, mark contract ready to claim!
        let arrived = {
            let st = sim.world().resource::<BiaojuState>();
            st.active_escort.as_ref().and_then(|e| {
                (!e.in_skirmish
                    && e.ambush_resolved
                    && (ow_pos.0 - e.dest_xy.0).abs().max((ow_pos.1 - e.dest_xy.1).abs()) <= 3)
                    .then_some(e.quest_id)
            })
        };
        if let Some(qid) = arrived {
            complete_escort_quest(sim.world_mut(), qid);
        }
        false
    }
}

fn complete_escort_quest(world: &mut World, qid: u32) {
    let mut ql = world.resource_mut::<QuestLog>();
    if let Some(q) = ql.quests.iter_mut().find(|q| q.id == qid)
        && q.status == QuestStatus::Active
    {
        q.progress = q.target_count;
        q.status = QuestStatus::Completed;
    }
}

/// Per-turn *Biaoju* skirmish monitor: syncs cart HP, advances waves, and awards victory/failure.
pub fn tick_biaoju_skirmish(sim: &mut Simulation) {
    let Some(escort) = sim.world().resource::<BiaojuState>().active_escort.clone() else {
        return;
    };
    if !escort.in_skirmish {
        return;
    }

    // 1. Sync live Spirit-Ox Caravan Cart HP.
    let cart_hp = escort
        .cart_sid
        .and_then(|csid| {
            sim.world().iter_entities().find_map(|er| {
                if er.get::<StableId>().is_some_and(|s| s.0 == csid) {
                    if er.get::<Dead>().is_some() {
                        Some(0)
                    } else {
                        er.get::<Health>().map(|h| h.current.max(0))
                    }
                } else {
                    None
                }
            })
        })
        .unwrap_or(0);

    // 2. Cart destroyed -> escort fails!
    if cart_hp <= 0 {
        {
            let mut st = sim.world_mut().resource_mut::<BiaojuState>();
            st.escorts_failed += 1;
            st.active_escort = None;
        }
        let qid = escort.quest_id;
        sim.world_mut()
            .resource_mut::<QuestLog>()
            .quests
            .retain(|q| q.id != qid);
        let msg = "The Spirit-Ox Caravan Cart was destroyed! Escort contract failed, press Tab to return to the Overworld.".to_string();
        sim.world_mut()
            .resource_mut::<ScenePopupQueue>()
            .push_toast(msg.clone(), "danger");
        push_log(sim.world_mut(), msg);
        return;
    }

    sim.world_mut()
        .resource_mut::<BiaojuState>()
        .active_escort
        .as_mut()
        .expect("escort active")
        .cart_hp = cart_hp;

    // 3. Check remaining living raiders.
    let hostiles_alive = sim.world().iter_entities().any(|er| {
        er.get::<HostileAi>().is_some() && er.get::<Dead>().is_none()
    });
    if hostiles_alive {
        return;
    }

    if escort.wave < escort.total_waves {
        let next_wave = escort.wave + 1;
        if let Some(ref mut e) = sim.world_mut().resource_mut::<BiaojuState>().active_escort {
            e.wave = next_wave;
        }
        spawn_raider_wave(sim, next_wave, escort.total_waves, escort.star_rating);
        let _ = trigger_biaoju_cargo_event(sim);
        let msg = format!(
            "Caravan Ambush Wave {next_wave}/{} incoming! Hold the Spirit-Ox Cart!",
            escort.total_waves
        );
        sim.world_mut()
            .resource_mut::<ScenePopupQueue>()
            .push_toast(msg.clone(), "warn");
        push_log(sim.world_mut(), msg);
    } else {
        let pristine = cart_hp * 100 >= escort.cart_max_hp * 75;
        let qid = escort.quest_id;
        if let Some(ref mut e) = sim.world_mut().resource_mut::<BiaojuState>().active_escort {
            e.in_skirmish = false;
            e.ambush_resolved = true;
            e.pristine_bonus = pristine;
            e.cart_hp = cart_hp;
        }
        complete_escort_quest(sim.world_mut(), qid);
        let p_note = if pristine { " [PRISTINE >75% BONUS!]" } else { "" };
        let msg = format!(
            "Ambush repelled! Spirit-Ox Cart survived ({cart_hp}/{} HP){p_note}, claim your Biaoju payout in Quests (J)!",
            escort.cart_max_hp
        );
        sim.world_mut()
            .resource_mut::<ScenePopupQueue>()
            .push_toast(msg.clone(), "gold");
        push_log(sim.world_mut(), msg);
    }
}

/// Phase 23: Fire the active Biaoju cargo manifest's chaotic mid-escort or border event!
pub fn trigger_biaoju_cargo_event(sim: &mut Simulation) -> Option<String> {
    let escort = sim.world().resource::<BiaojuState>().active_escort.clone()?;
    if escort.cargo_event_triggered {
        return None;
    }
    let cart_pos = escort
        .cart_sid
        .and_then(|csid| {
            sim.world().iter_entities().find_map(|er| {
                er.get::<StableId>()
                    .is_some_and(|s| s.0 == csid)
                    .then(|| er.get::<GridPos>().copied())
                    .flatten()
            })
        })
        .or_else(|| sim.player_pos())
        .unwrap_or(GridPos::new(22, 13));

    let msg = match escort.cargo_kind {
        BiaojuCargoKind::StandardSilk => return None,
        BiaojuCargoKind::UnstablePillCask => {
            crate::surfaces::place_surface(sim.world_mut(), cart_pos, crate::surfaces::SurfaceKind::Fire, Some(4));
            let raiders: Vec<Entity> = sim
                .world()
                .iter_entities()
                .filter_map(|er| {
                    (er.get::<Dead>().is_none()
                        && er.get::<HostileAi>().is_some()
                        && er.get::<GridPos>().is_some_and(|p| p.chebyshev(cart_pos) <= 3))
                    .then_some(er.id())
                })
                .collect();
            for re in raiders {
                if let Some(mut hp) = sim.world_mut().get_mut::<Health>(re) {
                    hp.current = (hp.current - 12).max(1);
                }
            }
            if let Some(e) = sim.world_mut().resource_mut::<BiaojuState>().active_escort.as_mut() {
                e.cart_hp = (e.cart_hp - 10).max(1);
            }
            "BOOM! The Unstable Pill-Dreg Cask cooks off mid-ambush (+12 fire dmg to nearby raiders, -10 Cart HP)!".to_string()
        }
        BiaojuCargoKind::DemonicBridePalanquin => {
            let spot = sim.nearest_free_cell_except(cart_pos.step(crate::grid::Direction::E), &[]).unwrap_or(cart_pos);
            let kind = if sim.content().creatures.contains_key("sect_disciple") {
                "sect_disciple"
            } else {
                "wanderer"
            };
            if let Ok(be) = sim.spawn_creature(kind, spot, false) {
                let mut em = sim.world_mut().entity_mut(be);
                em.remove::<HostileAi>().insert((
                    NeutralAi,
                    DisplayName("Escaping Demonic Bride".to_string()),
                    ProperName,
                    Faction("emerald_market".to_string()),
                ));
                if let Some(mut c) = em.get_mut::<Combat>() {
                    c.damage.min += 4;
                    c.damage.max += 6;
                }
            }
            "The Sealed Demonic Bride kicks open her palanquin: 'Your footwork is tragic, step aside!'".to_string()
        }
        BiaojuCargoKind::RestlessAncestorCoffin => {
            let spot = sim.nearest_free_cell_except(cart_pos.step(crate::grid::Direction::W), &[]).unwrap_or(cart_pos);
            let kind = if sim.content().creatures.contains_key("moss_jiangshi") {
                "moss_jiangshi"
            } else {
                "jackal_bandit"
            };
            if let Ok(je) = sim.spawn_creature(kind, spot, false) {
                sim.world_mut().entity_mut(je).remove::<NeutralAi>().insert((
                    HostileAi,
                    DisplayName("Restless Ancestor Jiangshi".to_string()),
                    ProperName,
                    Faction("undead".to_string()),
                ));
            }
            "Blood splatters wake the Restless Ancestor Coffin into a leaping Jiangshi!".to_string()
        }
        BiaojuCargoKind::ImmortalSpiritRoosters => {
            let prov = crate::world_depth::current_province_key(sim.world());
            sim.world_mut().resource_mut::<crate::world_depth::WorldDepthState>().pending_checkpoint =
                Some(crate::world_depth::PendingCheckpoint {
                    province: prov,
                    reason: "Sir, why is your crate of official tax bricks clucking?".to_string(),
                    bribe_copper: 25,
                    fine_copper: 40,
                    bounty_flagged: false,
                    contraband_flagged: true,
                    karma_flagged: false,
                });
            let _ = crate::wacky_mini::queue_checkpoint_world_event(sim.world_mut());
            "BORDER CLUCK! Your Crate of Immortal Spirit-Roosters crows loudly right at the tax checkpoint!".to_string()
        }
    };
    if let Some(e) = sim.world_mut().resource_mut::<BiaojuState>().active_escort.as_mut() {
        e.cargo_event_triggered = true;
    }
    push_log(sim.world_mut(), msg.clone());
    Some(msg)
}

/// World-only tick variant invoked from `systems.rs` after each simulation round.
pub fn tick_biaoju_skirmish_world(world: &mut World) {
    let Some(escort) = world
        .get_resource::<BiaojuState>()
        .and_then(|s| s.active_escort.as_ref())
        .filter(|e| e.in_skirmish)
        .cloned()
    else {
        return;
    };
    let cart_hp = escort
        .cart_sid
        .and_then(|csid| {
            world.iter_entities().find_map(|er| {
                if er.get::<StableId>().is_some_and(|s| s.0 == csid) {
                    if er.get::<Dead>().is_some() {
                        Some(0)
                    } else {
                        er.get::<Health>().map(|h| h.current.max(0))
                    }
                } else {
                    None
                }
            })
        })
        .unwrap_or(0);

    if cart_hp <= 0 {
        {
            let mut st = world.resource_mut::<BiaojuState>();
            st.escorts_failed += 1;
            st.active_escort = None;
        }
        world
            .resource_mut::<QuestLog>()
            .quests
            .retain(|q| q.id != escort.quest_id);
        let msg = "The Spirit-Ox Caravan Cart was destroyed! Escort contract failed, press Tab to return to the Overworld.".to_string();
        if let Some(mut pq) = world.get_resource_mut::<ScenePopupQueue>() {
            pq.push_toast(msg.clone(), "danger");
        }
        push_log(world, msg);
        return;
    }

    if let Some(ref mut e) = world.resource_mut::<BiaojuState>().active_escort {
        e.cart_hp = cart_hp;
    }

    let hostiles_alive = world.iter_entities().any(|er| {
        er.get::<HostileAi>().is_some() && er.get::<Dead>().is_none()
    });
    if hostiles_alive {
        return;
    }

    if escort.wave < escort.total_waves {
        let next_wave = escort.wave + 1;
        if let Some(ref mut e) = world.resource_mut::<BiaojuState>().active_escort {
            e.wave = next_wave;
        }
        // Record pending spawn via existing time-driven helper: spawn directly using ContentRegistry.
        let spawn_coords: [(i32, i32); 3] = [(9, 13), (35, 13), (22, 5)];
        let is_boss_wave = next_wave >= escort.total_waves;
        let count = if escort.star_rating >= 4 { 3 } else { 2 };
        let day = world.resource::<GameTime>().day();
        for (i, &(sx, sy)) in spawn_coords.iter().take(count).enumerate() {
            let is_boss = is_boss_wave && i == 0;
            let sid_val = {
                let mut ns = world.resource_mut::<NextStableId>();
                let v = ns.0;
                ns.0 += 1;
                v
            };
            let pos = GridPos::new(sx, sy);
            let hp_max = if is_boss { 36 + (escort.star_rating as i32) * 14 } else { 14 + (escort.star_rating as i32) * 6 };
            let dmg_min = if is_boss { 4 + (escort.star_rating as i32) } else { 2 + (escort.star_rating as i32 / 2) };
            let name = if is_boss {
                "Black-Wind Caravan Hijacker".to_string()
            } else {
                format!("Pass Raider #{next_wave}-{}", i + 1)
            };
            let sprite = if is_boss { "bandit_chief" } else { "jackal_bandit" };
            let body = world
                .resource::<crate::content::ContentRegistry>()
                .body_plans
                .get("humanoid")
                .map(|def| Body {
                    parts: def.parts.iter().map(BodyPart::from_def).collect(),
                })
                .unwrap_or_default();
            let _ = day;
            world
                .spawn((
                    StableId(sid_val),
                    pos,
                    DisplayName(name),
                    Appearance {
                        glyph: if is_boss { 'B' } else { 'b' },
                        palette_index: 26,
                        sprite: Some(sprite.to_string()),
                    },
                    BlocksMovement,
                    CreatureKind(if is_boss { "bandit_chief" } else { "jackal_bandit" }.to_string()),
                    Faction("black_wind_bandits".to_string()),
                    HostileAi,
                    Health { current: hp_max, max: hp_max },
                    Combat {
                        damage: crate::content::IntRange { min: dmg_min, max: dmg_min + 4 },
                        accuracy: 82,
                        armor: 1,
                    },
                    Energy { current: 0, speed: 100 },
                ))
                .insert((Vision { radius: 14 }, Viewshed::default(), Intent(None), body, Inventory::default()));
        }
        let msg = format!(
            "Caravan Ambush Wave {next_wave}/{} incoming! Hold the Spirit-Ox Cart!",
            escort.total_waves
        );
        if let Some(mut pq) = world.get_resource_mut::<ScenePopupQueue>() {
            pq.push_toast(msg.clone(), "warn");
        }
        push_log(world, msg);
    } else {
        let pristine = cart_hp * 100 >= escort.cart_max_hp * 75;
        if let Some(ref mut e) = world.resource_mut::<BiaojuState>().active_escort {
            e.in_skirmish = false;
            e.ambush_resolved = true;
            e.pristine_bonus = pristine;
            e.cart_hp = cart_hp;
        }
        complete_escort_quest(world, escort.quest_id);
        let p_note = if pristine { " [PRISTINE >75% BONUS!]" } else { "" };
        let msg = format!(
            "Ambush repelled! Spirit-Ox Cart survived ({cart_hp}/{} HP){p_note}, claim your Biaoju payout in Quests (J)!",
            escort.cart_max_hp
        );
        if let Some(mut pq) = world.get_resource_mut::<ScenePopupQueue>() {
            pq.push_toast(msg.clone(), "gold");
        }
        push_log(world, msg);
    }
}

impl Simulation {
    pub fn biaoju_state(&self) -> &BiaojuState {
        self.world().resource::<BiaojuState>()
    }
}
