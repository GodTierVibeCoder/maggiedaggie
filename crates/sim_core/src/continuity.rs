//! Phase 3 (`v0.5.30`): Living-World Continuity & Playable Ten-Hall *Diyu* Underworld Trial.
//!
//! - Lossless fallen corpse remains (`FallenRemainsWallet` preserving 100% of coins & stones
//!   alongside dropped gear & Storage Rings, pinned onto `AtlasIntelState.corpse_pins`).
//! - Playable 3-room `52×24` `yellow_springs_diyu` gauntlet (allowed on Permadeath too!) with
//!   6 dissolving spectral starter weapons, realm-scaled Wardens, escalating Hell Grudge
//!   (*Niutou/Mamian → Heibai Wuchang → Yama Judge*), Option A `25% HP` (`Yin-Chilled`) revival,
//!   and strict one-shot defiance (dying *inside* *Diyu* exhausts revival for that life).
//! - 3 Accept-Fate same-world continuation paths (**Living Heir**, **Meng Po Age-16 Reincarnation**,
//!   **New Wanderer in This World** with `+0/+5/+20 Yr` skip) + **One-Way While-Alive Retirement**.

use crate::atlas_intel::{AtlasCorpsePin, AtlasIntelState, AtlasRetiredPin};
use crate::components::*;
use crate::diyu_celestial::CelestialDiyuState;
use crate::dungeon::{Dungeon, tileset_rows};
use crate::grid::{GridPos, Tile, TileMap};
use crate::save::{EntitySave, ReplayCommand, save_entity};
use crate::scene_popups::{ScenePopupData, ScenePopupQueue};
use crate::sim::{ActiveBiome, CharacterSpec, Simulation, ZoneName};
use crate::surfaces::SurfaceMap;
use crate::systems::{GameTime, PlayerVision, TICKS_PER_DAY, push_log};
use crate::world_sim::{BackgroundNpc, SiteKind, SiteSnapshot, WorldState, step_background_days};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

/// The 6 dissolving spectral starter weapons lent to naked souls entering *Diyu*.
pub const SPECTRAL_WEAPONS: &[(&str, &str, &str)] = &[
    ("spectral_jian", "Nether-Jian", "Balanced straight sword of yin mist"),
    ("spectral_dao", "Ghost-Cleaver Dao", "Heavy single-edged spectral saber"),
    ("spectral_staff", "Bodhi Staff", "Pale monastic staff warding ghosts"),
    ("spectral_halberd", "Soul-Hook Halberd", "2H sweeping bailiff halberd"),
    ("spectral_needles", "Yin-Frost Needles", "Fast chilling needle barrage"),
    ("spectral_fist_wraps", "Iron-Soul Wraps", "Bare-hand wraps for defiant fists"),
];

/// Component attached to a fallen player's grave-tablet marker so 100% of currency is recoverable.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FallenRemainsWallet(pub Wallet);

/// Persistent resource tracking the active *Diyu* trial, corpse-run pins, Hell Grudge & retirements.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiyuContinuityState {
    pub in_diyu_trial: bool,
    pub diyu_stage: u8,
    pub diyu_revival_exhausted: bool,
    pub hell_grudge_escapes: u32,
    pub return_site_id: u16,
    pub death_site_id: u16,
    pub death_overworld_xy: (i32, i32),
    pub death_zone_label: String,
    pub yin_chilled_turns: u32,
    pub pending_revival_trigger: bool,
    pub retired_cultivators_count: u32,
    #[serde(default)]
    pub living_rescue_mode: bool,
    #[serde(default)]
    pub sin_mirror_roasted: bool,
    #[serde(default)]
    pub meng_po_bottles_taken: u32,
    #[serde(default)]
    pub spilled_sleeve_reincarnation: bool,
    #[serde(default)]
    pub tax_liability_resurrected: bool,
    /// Batch F: Procedural Ten-Hall decree active during this Diyu corpse-run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_hall_decree: Option<crate::proc_systems::DiyuHallDecree>,
}

/// Phase 24: True while the player has escaped Diyu without a Censor resurrecting their tax liability.
pub fn is_legally_dead_tax_exempt(world: &World) -> bool {
    world
        .get_resource::<DiyuContinuityState>()
        .is_some_and(|st| st.hell_grudge_escapes >= 1 && !st.tax_liability_resurrected)
}

impl DiyuContinuityState {
    pub fn warden_tier_label(&self) -> &'static str {
        match self.hell_grudge_escapes {
            0 => "Ox-Head & Horse-Face + Chief Bailiff Cui",
            1 => "Heibai Wuchang (+40%) + Nether Judge Lu",
            _ => "Heibai Wuchang + Ten-Hall Yama Sovereign (+85%)",
        }
    }
}

pub fn is_yin_chilled(world: &World, e: Entity) -> bool {
    world.get::<DirectPlayerControl>(e).is_some()
        && world
            .get_resource::<DiyuContinuityState>()
            .is_some_and(|st| st.yin_chilled_turns > 0)
}

pub fn is_spectral_diyu_item(world: &World, item: Entity) -> bool {
    if let Some(kind) = world.get::<ItemKind>(item) {
        if kind.0.starts_with("spectral_") {
            return true;
        }
        if let Some(def) = world.resource::<crate::content::ContentRegistry>().items.get(&kind.0)
            && def.tags.iter().any(|t| t == "spectral_diyu")
        {
            return true;
        }
    }
    false
}

/// Called from `systems::kill` whenever a `DirectPlayerControl` protagonist dies.
pub fn on_player_death(world: &mut World, entity: Entity) {
    let in_diyu = world.resource::<DiyuContinuityState>().in_diyu_trial;
    if in_diyu {
        let mut st = world.resource_mut::<DiyuContinuityState>();
        st.diyu_revival_exhausted = true;
        st.diyu_stage = 0;
        push_log(
            world,
            "Your Ghost-Soul shatters beneath Yama's judgment, Diyu defiance is exhausted for this life!",
        );
        return;
    }

    let (name, cur_site, ow_xy, zone_label, day) = {
        let name = world
            .get::<DisplayName>(entity)
            .map_or_else(|| "Fallen Wanderer".to_string(), |d| d.0.clone());
        let ws = world.resource::<WorldState>();
        let cur_site = ws.current_site;
        let ow_xy = ws.player_overworld_pos();
        let zone = world.resource::<ZoneName>().0.clone();
        let floor = world.resource::<Dungeon>().floor + 1;
        let day = (world.resource::<GameTime>().ticks / TICKS_PER_DAY + 1) as u32;
        (name, cur_site, ow_xy, format!("{zone} (F{floor})"), day)
    };
    {
        let mut st = world.resource_mut::<DiyuContinuityState>();
        st.death_site_id = cur_site;
        st.death_overworld_xy = ow_xy;
        st.death_zone_label = zone_label.clone();
    }
    if let Some(mut intel) = world.get_resource_mut::<AtlasIntelState>() {
        intel.corpse_pins.retain(|p| (p.x, p.y) != ow_xy);
        intel.corpse_pins.push(AtlasCorpsePin {
            x: ow_xy.0,
            y: ow_xy.1,
            label: format!("{name}'s Remains"),
            day,
        });
    }
    if let Some(mut bj) = world.get_resource_mut::<crate::biaoju_caravan::BiaojuState>()
        && bj.active_escort.as_ref().is_some_and(|e| e.in_skirmish)
    {
        bj.active_escort = None;
        bj.escorts_failed += 1;
    }
}

/// Deterministic `52×24` 3-Room Ten-Hall *Diyu* gauntlet layout.
/// Gates at `(18, 12)` and `(35, 12)` unseal as each room's wardens fall.
pub fn build_diyu_trial_map() -> TileMap {
    let w = 52usize;
    let h = 24usize;
    let mut rows = vec![".".repeat(w); h];
    rows[0] = "#".repeat(w);
    rows[h - 1] = "#".repeat(w);
    for row in rows.iter_mut().skip(1).take(h - 2) {
        let mut chars: Vec<char> = row.chars().collect();
        chars[0] = '#';
        chars[w - 1] = '#';
        chars[18] = '#';
        chars[35] = '#';
        *row = chars.into_iter().collect();
    }
    let refs: Vec<&str> = rows.iter().map(String::as_str).collect();
    let mut map = TileMap::from_ascii(&refs);

    // Room 1: Yellow Springs & Naihe Bridge.
    for y in 1..23 {
        for x in 8..=10 {
            map.set(GridPos::new(x, y), if (11..=13).contains(&y) { Tile::Bridge } else { Tile::CanalWater });
        }
        map.set(GridPos::new(1, y), Tile::PavedRoad);
    }
    for x in 1..=7 {
        map.set(GridPos::new(x, 12), Tile::PavedRoad);
    }
    for x in 11..=17 {
        map.set(GridPos::new(x, 12), Tile::PavedRoad);
    }
    // Room 2: Terrace of the Karmic Sin-Mirror.
    for y in 1..23 {
        for x in 19..=34 {
            map.set(GridPos::new(x, y), Tile::JadeFloor);
        }
    }
    // Room 3: Yama's Judgment Hall.
    for y in 1..23 {
        for x in 36..=50 {
            map.set(GridPos::new(x, y), Tile::WoodFloor);
        }
    }
    for x in 36..=49 {
        map.set(GridPos::new(x, 12), Tile::JadeFloor);
    }
    map
}

fn scale_diyu_warden(world: &mut World, warden: Entity, target_hp: i32, min_dmg: i32, max_dmg: i32, custom_name: Option<&str>) {
    if let Some(nm) = custom_name
        && let Some(mut dn) = world.get_mut::<DisplayName>(warden)
    {
        dn.0 = nm.to_string();
        world.entity_mut(warden).insert(ProperName);
    }
    if let Some(mut hp) = world.get_mut::<Health>(warden) {
        hp.max = target_hp.max(8);
        hp.current = hp.max;
    }
    if let Some(mut cmb) = world.get_mut::<Combat>(warden) {
        cmb.damage.min = min_dmg.max(1);
        cmb.damage.max = max_dmg.max(min_dmg + 1);
    }
    world
        .entity_mut(warden)
        .remove::<NeutralAi>()
        .insert((HostileAi, Faction("undead".to_string())));
}

fn choose_sanctuary_site(ws: &WorldState, death_xy: (i32, i32), player_fac: &str) -> u16 {
    if let Some(&(dx, dy, _)) = ws.dongfu_parcels.first()
        && let Some(s) = ws.sites.iter().find(|s| s.x == dx && s.y == dy)
    {
        return s.id;
    }
    if !player_fac.is_empty()
        && let Some(s) = ws
            .sites
            .iter()
            .find(|s| s.faction == player_fac && matches!(s.kind, SiteKind::Sect | SiteKind::ImperialCapital))
    {
        return s.id;
    }
    ws.sites
        .iter()
        .filter(|s| matches!(s.kind, SiteKind::Village | SiteKind::MarketTown | SiteKind::Sect))
        .min_by_key(|s| (s.x - death_xy.0).abs() + (s.y - death_xy.1).abs())
        .map_or(0, |s| s.id)
}

fn freeze_current_local_snapshot(world: &mut World) {
    freeze_current_local_snapshot_keeping(world, &std::collections::BTreeSet::new());
}

fn freeze_current_local_snapshot_keeping(world: &mut World, keep: &std::collections::BTreeSet<Entity>) {
    let old_map = world.resource::<TileMap>().clone();
    let active_explored = tileset_rows(&world.resource::<PlayerVision>().explored, &old_map);
    let active_surfaces = std::mem::take(&mut *world.resource_mut::<SurfaceMap>());
    let old_dungeon = world.resource::<Dungeon>().clone();
    let cur_biome = world.resource::<ActiveBiome>().0.clone();
    let cur_zone = world.resource::<ZoneName>().0.clone();

    let mut staying: Vec<(u64, Entity)> = world
        .query::<(Entity, &StableId)>()
        .iter(world)
        .filter(|(e, _)| world.get::<DirectPlayerControl>(*e).is_none() && !keep.contains(e))
        .map(|(e, id)| (id.0, e))
        .collect();
    staying.sort();
    let active_entities: Vec<EntitySave> = staying.iter().map(|(id, e)| save_entity(world, *id, *e)).collect();
    for (_, e) in staying {
        world.despawn(e);
    }
    let extra_refs: Vec<Entity> = world
        .query_filtered::<Entity, With<OverworldRovingRef>>()
        .iter(world)
        .collect();
    for e in extra_refs {
        world.despawn(e);
    }
    let snap = SiteSnapshot {
        biome: cur_biome,
        zone_name: cur_zone,
        dungeon: old_dungeon,
        active_map: old_map.to_ascii(),
        active_explored,
        active_entities,
        active_surfaces,
    };
    let mut ws = world.resource_mut::<WorldState>();
    if let Some((bid, _fpos, surface_snap)) = ws.basement_return.take() {
        let cur_id = ws.current_site as usize;
        ws.basements.insert(bid, snap);
        if let Some(site) = ws.sites.get_mut(cur_id) {
            site.snapshot = Some(surface_snap);
        }
        return;
    }
    if let Some((sx, sy)) = ws.active_skirmish.take() {
        let mut kept = snap;
        kept.active_entities.retain(|e| !(e.hostile_ai && !e.dead));
        let has_remains = kept.active_entities.iter().any(|e| {
            e.item.is_some() || e.dead || e.fallen_wallet.is_some() || e.creature.is_some()
        });
        if has_remains {
            ws.wilderness_dirty = true;
            ws.upsert_wilderness_snapshot(sx, sy, kept);
        }
        return;
    }
    if ws.in_overworld_map {
        ws.overworld_explored = snap.active_explored;
        ws.in_overworld_map = false;
        return;
    }
    if let Some((wx, wy)) = ws.overworld_pos {
        ws.wilderness_dirty = true;
        ws.upsert_wilderness_snapshot(wx, wy, snap);
    } else {
        let cur_id = ws.current_site as usize;
        if let Some(site) = ws.sites.get_mut(cur_id) {
            site.snapshot = Some(snap);
        }
    }
}

/// Reset protagonist-specific world resources when embarking a brand-new soul or reincarnating
/// in the same living world, preserving world history, factions, sites, graves, and chronicles.
fn reset_personal_protagonist_resources(world: &mut World) {
    world.insert_resource(crate::quests::QuestLog::default());
    world.insert_resource(crate::poi_directory::PoiDirectoryState::default());
    world.insert_resource(crate::sect_politics::SectPoliticsState::default());
    world.insert_resource(crate::cultivation::TribulationState::default());
    if let Some(mut bj) = world.get_resource_mut::<crate::biaoju_caravan::BiaojuState>() {
        bj.active_escort = None;
    }
    if let Some(mut tj) = world.get_resource_mut::<crate::tianji_scrolls::TianjiState>() {
        tj.mask_active = false;
        tj.unmasked_bounty = 0;
        tj.masked_bounty = 0;
    }
    if let Some(mut cj) = world.get_resource_mut::<crate::crime_justice::CrimeJusticeState>() {
        cj.pending_arrest = None;
        cj.active_sentence = None;
        cj.pending_capture_guard = None;
        cj.snared_until_tick = 0;
        cj.resist_cooldown_until_tick = 0;
        cj.ledgers.clear();
    }
    if let Some(mut jc) = world.get_resource_mut::<crate::jianghu_code::JianghuCodeState>() {
        jc.face = 50;
        jc.public_renown = 20;
        jc.secret_karma = 0;
        jc.unmasked_hypocrite = false;
        jc.evidence.clear();
        jc.life_debts.clear();
        jc.blood_feuds.clear();
    }
}

/// Per-turn *Diyu* chamber progression & Yin-Chill / Hell Grudge night hunter tick.
pub fn tick_diyu_trial_world(world: &mut World) {
    let (in_diyu, stage, escapes) = {
        let Some(st) = world.get_resource::<DiyuContinuityState>() else { return };
        (st.in_diyu_trial, st.diyu_stage, st.hell_grudge_escapes)
    };
    if in_diyu {
        let r1_alive = world.iter_entities().any(|er| {
            er.get::<HostileAi>().is_some()
                && er.get::<Dead>().is_none()
                && er.get::<GridPos>().is_some_and(|p| p.x <= 17)
        });
        let r2_alive = world.iter_entities().any(|er| {
            er.get::<HostileAi>().is_some()
                && er.get::<Dead>().is_none()
                && er.get::<GridPos>().is_some_and(|p| p.x <= 34)
        });
        if stage == 1 && !r1_alive {
            world.resource_mut::<TileMap>().set(GridPos::new(18, 12), Tile::JadeFloor);
            world.resource_mut::<DiyuContinuityState>().diyu_stage = 2;
            let msg = "Naihe Bridge crossed! The Terrace of the Karmic Sin-Mirror unseals ahead.".to_string();
            if let Some(mut pq) = world.get_resource_mut::<ScenePopupQueue>() {
                pq.push_toast(msg.clone(), "info");
            }
            push_log(world, msg);
            let _ = crate::proc_events::maybe_trigger_proc_event(
                world,
                crate::proc_events::EventTriggerContext::DiyuUnderworld,
            );
        }
        if world.resource::<DiyuContinuityState>().diyu_stage == 2 && !r2_alive {
            world.resource_mut::<TileMap>().set(GridPos::new(35, 12), Tile::JadeFloor);
            world.resource_mut::<DiyuContinuityState>().diyu_stage = 3;
            let msg = "The Hell Wardens fall! Yama's Judgment Hall opens, strike your name from the Book of Life & Death!".to_string();
            if let Some(mut pq) = world.get_resource_mut::<ScenePopupQueue>() {
                pq.push_toast(msg.clone(), "gold");
            }
            push_log(world, msg);
        }
        return;
    }

    // Living-world Yin-Chilled countdown (Hot Springs melt it instantly!)
    let living_player = world
        .iter_entities()
        .find_map(|er| er.contains::<DirectPlayerControl>().then_some(er.id()));
    if let Some(player) = living_player {
        let on_spring = world
            .get::<GridPos>(player)
            .is_some_and(|p| world.resource::<TileMap>().get(*p) == Tile::HotSpring);
        let chill_msg = {
            let mut st = world.resource_mut::<DiyuContinuityState>();
            if st.yin_chilled_turns > 0 {
                if on_spring {
                    st.yin_chilled_turns = 0;
                    Some("Warm spirit-spring waters drive the Underworld Yin-Chill from your bones!")
                } else {
                    st.yin_chilled_turns -= 1;
                    (st.yin_chilled_turns == 0)
                        .then_some("The icy chill of the Yellow Springs finally fades from your meridians.")
                }
            } else {
                None
            }
        };
        if let Some(m) = chill_msg {
            push_log(world, m);
        }
    }

    // 3+ Diyu escapes trigger periodic night-time Soul-Hook Envoys hunting you in the living world.
    if escapes >= 3 {
        let ticks = world.resource::<GameTime>().ticks;
        let is_night = (ticks % TICKS_PER_DAY) >= (TICKS_PER_DAY * 3 / 4);
        if is_night && ticks.is_multiple_of(120) {
            let has_envoy = world.iter_entities().any(|er| {
                er.get::<Dead>().is_none()
                    && er.get::<DisplayName>().is_some_and(|d| d.0.contains("Soul-Hook Envoy"))
            });
            if !has_envoy && !world.resource::<WorldState>().in_overworld_map {
                let ppos = world
                    .iter_entities()
                    .find_map(|er| er.contains::<DirectPlayerControl>().then(|| er.get::<GridPos>().copied()).flatten());
                if let Some(pp) = ppos {
                    let map = world.resource::<TileMap>();
                    let spot = [(pp.x + 6, pp.y), (pp.x - 6, pp.y), (pp.x, pp.y + 5), (pp.x, pp.y - 5)]
                        .into_iter()
                        .map(|(x, y)| GridPos::new(x, y))
                        .find(|gp| map.is_walkable(*gp));
                    if let Some(sp) = spot {
                        let sid_val = {
                            let mut ns = world.resource_mut::<crate::sim::NextStableId>();
                            let v = ns.0;
                            ns.0 += 1;
                            v
                        };
                        let has_wuchang = world.resource::<crate::content::ContentRegistry>().creatures.contains_key("diyu_heibai_wuchang");
                        if has_wuchang {
                            let body = world
                                .resource::<crate::content::ContentRegistry>()
                                .body_plans
                                .get("humanoid")
                                .map(|def| Body { parts: def.parts.iter().map(BodyPart::from_def).collect() })
                                .unwrap_or_default();
                            world.spawn((
                                StableId(sid_val),
                                sp,
                                DisplayName("Soul-Hook Envoy of Yama".to_string()),
                                ProperName,
                                CreatureKind("diyu_heibai_wuchang".to_string()),
                                Appearance {
                                    glyph: 'W',
                                    palette_index: 27,
                                    sprite: Some("masked_elder_assassin".to_string()),
                                },
                                Energy { current: 0, speed: 115 },
                                Health { current: 72, max: 72 },
                                Combat { damage: crate::content::IntRange { min: 7, max: 12 }, accuracy: 86, armor: 2 },
                                Faction("undead".to_string()),
                                body,
                            ))
                            .insert((HostileAi, Vision { radius: 14 }, Viewshed::default(), BlocksMovement, Intent(None)));
                            push_log(world, "Cold bells chime in the dark, a Soul-Hook Envoy of Yama stalks you for defying the Book of Life & Death!");
                        }
                    }
                }
            }
        }
    }
}

/// Remove any dissolving `spectral_*` *Diyu* weapons carried or worn by `actor`.
pub fn strip_spectral_diyu_weapons(world: &mut World, actor: Entity) {
    let mut to_despawn: Vec<Entity> = Vec::new();
    let inv_items = world.get::<Inventory>(actor).map(|i| i.items.clone()).unwrap_or_default();
    let inv_remove: Vec<Entity> = inv_items
        .into_iter()
        .filter(|&it| is_spectral_diyu_item(world, it))
        .collect();
    if !inv_remove.is_empty()
        && let Some(mut inv) = world.get_mut::<Inventory>(actor)
    {
        inv.items.retain(|it| !inv_remove.contains(it));
    }
    to_despawn.extend(inv_remove);

    let eq_items: Vec<(usize, Entity)> = world
        .get::<Body>(actor)
        .map(|b| {
            b.parts
                .iter()
                .enumerate()
                .filter_map(|(idx, p)| p.equipped.map(|e| (idx, e)))
                .collect()
        })
        .unwrap_or_default();
    let eq_remove: Vec<(usize, Entity)> = eq_items
        .into_iter()
        .filter(|&(_, eq)| is_spectral_diyu_item(world, eq))
        .collect();
    if !eq_remove.is_empty()
        && let Some(mut body) = world.get_mut::<Body>(actor)
    {
        for (idx, eq) in &eq_remove {
            if let Some(p) = body.parts.get_mut(*idx)
                && p.equipped == Some(*eq)
            {
                p.equipped = None;
            }
        }
    }
    for (_, eq) in eq_remove {
        if !to_despawn.contains(&eq) {
            to_despawn.push(eq);
        }
    }
    for e in to_despawn {
        if let Ok(em) = world.get_entity_mut(e) {
            em.despawn();
        }
    }
}

impl Simulation {
    pub fn diyu_continuity(&self) -> &DiyuContinuityState {
        self.world().resource::<DiyuContinuityState>()
    }

    /// Enter the playable 3-room `52×24` Ten-Hall *Diyu* Underworld trial (allowed on Permadeath!).
    pub fn enter_diyu_underworld_trial(&mut self, weapon_id: &str) -> Result<String, String> {
        self.enter_diyu_underworld_trial_inner(weapon_id, true)
    }

    pub(crate) fn enter_diyu_underworld_trial_inner(&mut self, weapon_id: &str, record: bool) -> Result<String, String> {
        if !self.all_players_dead() {
            return Err("Only a departed soul can descend to defy the Ten Halls of Diyu.".to_string());
        }
        let st = self.world().resource::<DiyuContinuityState>().clone();
        if st.diyu_revival_exhausted {
            return Err("Your soul already shattered inside Diyu, no further revival remains for this life.".to_string());
        }
        if st.in_diyu_trial {
            return Err("Already battling inside the Ten Halls of Diyu.".to_string());
        }
        let player = self.player().ok_or("No departed protagonist found.")?;
        let chosen_wid = if SPECTRAL_WEAPONS.iter().any(|(id, _, _)| *id == weapon_id)
            && self.content().items.contains_key(weapon_id)
        {
            weapon_id.to_string()
        } else {
            "spectral_jian".to_string()
        };

        let player_fac = self.world().get::<Faction>(player).map_or_else(String::new, |f| f.0.clone());
        let karma = self.world().get::<Cultivation>(player).map_or(0, |c| c.karma);
        let death_xy = self.world_state().player_overworld_pos();
        let return_site = choose_sanctuary_site(self.world_state(), death_xy, &player_fac);

        // Save living world snapshot (including fallen body, dropped gear, Storage Ring & Wallet!).
        freeze_current_local_snapshot(self.world_mut());

        // Re-embody Ghost Soul (naked, zero items, keeping realm, skills, techniques & karma).
        let (p_max_hp, p_dmg_min, p_dmg_max) = {
            let w = self.world_mut();
            w.entity_mut(player)
                .remove::<(Dead, Meditating, crate::explore::AutoExplore, crate::poi_directory::ActivePursuit)>()
                .insert((BlocksMovement, GridPos::new(3, 12), AutoTravel(None), Intent(None)));
            if let Some(mut inv) = w.get_mut::<Inventory>(player) {
                inv.items.clear();
            }
            if let Some(mut body) = w.get_mut::<Body>(player) {
                for part in &mut body.parts {
                    part.equipped = None;
                }
            }
            if let Some(mut wallet) = w.get_mut::<Wallet>(player) {
                *wallet = Wallet::default();
            }
            crate::cultivation::recompute_stats(w, player);
            let max_hp = w.get::<Health>(player).map_or(24, |h| h.max);
            if let Some(mut hp) = w.get_mut::<Health>(player) {
                hp.current = hp.max;
            }
            if let Some(mut qi) = w.get_mut::<Qi>(player) {
                if karma >= 15 {
                    qi.current = qi.max;
                } else {
                    qi.current = (qi.max * 4 / 5).max(qi.current);
                }
            }
            let cmb = w.get::<Combat>(player).map(|c| (c.damage.min, c.damage.max)).unwrap_or((3, 6));
            (max_hp, cmb.0, cmb.1)
        };

        // Build 3-room yellow_springs_diyu chamber map & switch active resources.
        let map = build_diyu_trial_map();
        {
            let w = self.world_mut();
            w.insert_resource(ActiveBiome("yellow_springs_diyu".to_string()));
            w.insert_resource(ZoneName("Ten-Hall Diyu, Defy the Book of Life & Death".to_string()));
            w.insert_resource(Dungeon::default());
            w.insert_resource(map.clone());
            w.insert_resource(SurfaceMap::default());
            w.insert_resource(PlayerVision::for_map(&map));
            crate::poi_directory::reset_floor_directory(w);
            let mut dst = w.resource_mut::<DiyuContinuityState>();
            dst.in_diyu_trial = true;
            dst.diyu_stage = 1;
            dst.return_site_id = return_site;
            dst.pending_revival_trigger = false;
        }
        let _ = crate::main_saga::trigger_companion_setpiece_banter(self.world_mut(), "diyu");

        // Lend & auto-equip the chosen dissolving spectral starter weapon.
        if let Ok(weap) = self.spawn_item(&chosen_wid, GridPos::new(3, 12)) {
            let w = self.world_mut();
            w.entity_mut(weap).remove::<GridPos>();
            if let Some(mut inv) = w.get_mut::<Inventory>(player) {
                inv.items.push(weap);
            }
            if let Some(part) = w
                .get::<Body>(player)
                .and_then(|b| b.parts.iter().position(|p| p.kind == "hand" && p.equipped.is_none()))
                && let Some(mut body) = w.get_mut::<Body>(player)
            {
                body.parts[part].equipped = Some(weap);
            }
        }

        // Place iconic Underworld fixtures: Karmic Sin-Mirror & Book of Life & Death Pedestal.
        let _ = crate::furniture::spawn_furniture(
            self.world_mut(),
            "jasper_heart_mirror",
            Some("spirit_jade"),
            GridPos::new(26, 7),
            Some("undead"),
            false,
            None,
        );
        if let Some(ped) = crate::furniture::spawn_furniture(
            self.world_mut(),
            "book_of_life_and_death_pedestal",
            Some("spirit_jade"),
            GridPos::new(47, 12),
            Some("undead"),
            false,
            None,
        ) && let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(ped)
        {
            dn.0 = "Book of Life & Death Pedestal [ Interact to Revive ]".to_string();
        }
        let _ = crate::furniture::spawn_furniture(
            self.world_mut(),
            "meng_po_cauldron",
            Some("bronze"),
            GridPos::new(7, 10),
            Some("undead"),
            false,
            None,
        );
        let _ = crate::furniture::spawn_furniture(
            self.world_mut(),
            "six_paths_wheel",
            Some("spirit_jade"),
            GridPos::new(47, 15),
            Some("undead"),
            false,
            None,
        );

        // Realm-scaled Underworld Wardens across the 3 halls!
        let escapes = st.hell_grudge_escapes;
        let decree = crate::proc_systems::roll_diyu_hall_decree(self.seed(), escapes);
        let decree_surf = decree.floor_surface();
        self.world_mut().resource_mut::<DiyuContinuityState>().active_hall_decree = Some(decree);
        crate::surfaces::place_surface(self.world_mut(), GridPos::new(26, 12), decree_surf, Some(60));
        push_log(self.world_mut(), format!("[Ten Halls Decree] Entering the {}!", decree.label()));
        let w_hp = (p_max_hp * 42 / 100).max(12);
        let base_lo = (p_dmg_min * 65 / 100).max(2);
        let base_hi = (p_dmg_max * 75 / 100).max(base_lo + 2);
        for (i, pos) in [GridPos::new(13, 10), GridPos::new(13, 14)].into_iter().enumerate() {
            if let Ok(e) = self.spawn_creature("diyu_yin_wraith", pos, false) {
                scale_diyu_warden(
                    self.world_mut(),
                    e,
                    w_hp,
                    base_lo,
                    base_hi,
                    Some(if i == 0 { "Naihe Bridge Wraith" } else { "Cold-Lantern Shade" }),
                );
            }
        }
        if karma <= -15
            && let Ok(e) = self.spawn_creature("diyu_yin_wraith", GridPos::new(15, 12), false)
        {
            scale_diyu_warden(
                self.world_mut(),
                e,
                (w_hp * 125 / 100).max(16),
                base_lo + 1,
                base_hi + 2,
                Some("Vengeful Scarlet-Karma Wraith"),
            );
        }

        // Room 2 Wardens (escalating at 1+ prior escapes).
        let r2_mult = if escapes == 0 { 100 } else { 140 };
        let r2_hp = (p_max_hp * 62 / 100) * r2_mult / 100;
        if escapes == 0 {
            if let Ok(ox) = self.spawn_creature("diyu_ox_head_warden", GridPos::new(28, 10), false) {
                scale_diyu_warden(self.world_mut(), ox, r2_hp, base_lo + 1, base_hi + 2, None);
            }
            if let Ok(hf) = self.spawn_creature("diyu_horse_face_warden", GridPos::new(28, 14), false) {
                scale_diyu_warden(self.world_mut(), hf, r2_hp, base_lo + 1, base_hi + 2, None);
            }
        } else {
            if let Ok(bk) = self.spawn_creature("diyu_heibai_wuchang", GridPos::new(28, 10), false) {
                scale_diyu_warden(self.world_mut(), bk, r2_hp, base_lo + 2, base_hi + 3, Some("Black Impermanence (Fan Wujiu)"));
            }
            if let Ok(wh) = self.spawn_creature("diyu_heibai_wuchang", GridPos::new(28, 14), false) {
                scale_diyu_warden(self.world_mut(), wh, r2_hp, base_lo + 2, base_hi + 3, Some("White Impermanence (Xie Bi'an)"));
            }
        }

        // Room 3 Hall Boss (escalating across 0 / 1 / 2+ escapes).
        let (boss_id, boss_name, boss_pct) = match escapes {
            0 => ("diyu_horse_face_warden", "Chief Bailiff Cui of the Book", 82),
            1 => ("diyu_heibai_wuchang", "Nether Judge Lu (+40% Grudge)", 115),
            _ => ("diyu_yama_judge", "Ten-Hall Yama Sovereign (+85% Grudge)", 155),
        };
        if let Ok(boss) = self.spawn_creature(boss_id, GridPos::new(43, 12), false) {
            let bhp = (p_max_hp * boss_pct / 100).max(20);
            scale_diyu_warden(self.world_mut(), boss, bhp, base_lo + 2, base_hi + 4, Some(boss_name));
        }

        let msg = format!(
            "You shatter Meng Po's bowl and march naked across Naihe Bridge with your {chosen_wid}! Clear all 3 Halls to strike your name from the Book of Life & Death."
        );
        if record {
            self.push_replay(ReplayCommand::EnterDiyuTrial { weapon_id: chosen_wid });
        }
        self.world_mut().resource_mut::<ScenePopupQueue>().push_toast(msg.clone(), "warn");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Strike your name from the Book of Life & Death to revive at `25% HP` (`Yin-Chilled`) at
    /// your nearest sanctuary, leaving all real gear & coins waiting at your fallen corpse pin!
    pub fn complete_diyu_revival(&mut self) -> Result<String, String> {
        self.complete_diyu_revival_inner(true)
    }

    pub(crate) fn complete_diyu_revival_inner(&mut self, record: bool) -> Result<String, String> {
        if !self.world().resource::<DiyuContinuityState>().in_diyu_trial {
            return Err("Not currently inside the Ten Halls of Diyu.".to_string());
        }
        let boss_alive = self.world().iter_entities().any(|er| {
            er.get::<HostileAi>().is_some()
                && er.get::<Dead>().is_none()
                && er.get::<GridPos>().is_some_and(|p| p.x >= 35)
        });
        if boss_alive {
            return Err("Defeat the Hall Warden guarding the Book of Life & Death first!".to_string());
        }
        let player = self.player().ok_or("No soul entity found.")?;
        strip_spectral_diyu_weapons(self.world_mut(), player);

        let (return_site, death_xy, death_zone, new_escapes, was_living_rescue) = {
            let mut st = self.world_mut().resource_mut::<DiyuContinuityState>();
            let was_lr = st.living_rescue_mode;
            st.in_diyu_trial = false;
            st.living_rescue_mode = false;
            st.diyu_stage = 0;
            st.pending_revival_trigger = false;
            st.hell_grudge_escapes += 1;
            st.yin_chilled_turns = 45;
            (
                st.return_site_id,
                st.death_overworld_xy,
                st.death_zone_label.clone(),
                st.hell_grudge_escapes,
                was_lr,
            )
        };
        // Mark active_skirmish so travel_to_site_with discards the temporary Diyu map cleanly.
        self.world_mut().resource_mut::<WorldState>().active_skirmish = Some(death_xy);
        let _ = self.travel_to_site_with(return_site, false, false);

        if was_living_rescue {
            let rescued_name = {
                let mut clan = self.world_mut().resource_mut::<crate::family::ClanState>();
                clan.ancestors
                    .pop()
                    .map(|a| a.name)
                    .unwrap_or_else(|| "Restless Clan Ancestor Spirit".to_string())
            };
            self.world_mut()
                .resource_mut::<CelestialDiyuState>()
                .souls_rescued_book_of_life += 1;
            self.world_mut()
                .resource_mut::<CelestialDiyuState>()
                .in_diyu_yellow_springs = false;
            if let Some(p) = self.player() {
                let ppos = self.world().get::<GridPos>(p).copied().unwrap_or(GridPos::new(10, 10));
                let psid = self.world().get::<StableId>(p).map_or(1, |s| s.0);
                let cur_comps = self
                    .world()
                    .iter_entities()
                    .filter(|er| er.get::<Dead>().is_none() && er.get::<Companion>().is_some_and(|c| c.leader == psid))
                    .count();
                let cap = crate::companions::max_companion_party_cap(self.world(), p).0;
                if cur_comps < cap && self.content().creatures.contains_key("sect_disciple") {
                    let spot = self.nearest_free_cell_except(ppos, &[p]).unwrap_or(ppos);
                    if let Ok(ce) = self.spawn_creature("sect_disciple", spot, false) {
                        if let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(ce) {
                            dn.0 = format!("Rescued Ancestor Spirit ({rescued_name})");
                        }
                        self.world_mut()
                            .entity_mut(ce)
                            .remove::<HostileAi>()
                            .remove::<NeutralAi>()
                            .insert((ProperName, Companion { leader: psid }));
                    }
                }
            }
            crate::titles_epithets::award_player_epithet(self.world_mut(), "ghost_gate_defier");
            let msg = format!(
                "Living Diyu jailbreak complete! Rescued [{rescued_name}] from the Book of Life & Death (Escape #{new_escapes})!"
            );
            push_log(self.world_mut(), msg.clone());
            return Ok(msg);
        }

        if let Some(p) = self.player() {
            crate::cultivation::recompute_stats(self.world_mut(), p);
            if let Some(mut hp) = self.world_mut().get_mut::<Health>(p) {
                hp.current = (hp.max / 4).max(4);
            }
            if let Some(mut qi) = self.world_mut().get_mut::<Qi>(p) {
                qi.current = (qi.max / 3).max(2);
            }
        }
        crate::titles_epithets::award_player_epithet(self.world_mut(), "ghost_gate_defier");
        self.set_charted_atlas_route(Some(GridPos::new(death_xy.0, death_xy.1)));
        let day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY + 1) as u32;
        self.world_mut().resource_mut::<WorldState>().push_chronicle(
            day,
            "Defied Diyu",
            format!("Returned from the Yellow Springs (Escape #{new_escapes})! Corpse & relics await at {death_zone}."),
        );
        let next_warden_tier = self.diyu_continuity().warden_tier_label();
        self.world_mut()
            .resource_mut::<ScenePopupQueue>()
            .push_scene(ScenePopupData {
                kind: "breakthrough".to_string(),
                icon: "soul".to_string(),
                title: "Defied the Book of Life & Death!".to_string(),
                subtitle: format!("Corpse-Run Revival · 25% HP · Escape #{new_escapes}"),
                flavor: "Your spectral blade dissolves into river-mist as you gasp awake beneath mortal skies, frost clinging to your marrow.".to_string(),
                lines: vec![
                    "Status: Yin-Chilled (45 turns, soak in a Hot Spring to clear early).".to_string(),
                    format!("Real Gear & Coins wait at: {death_zone} [{},{}] (pinned on Atlas).", death_xy.0, death_xy.1),
                    format!("Next Hell Grudge Tier: {next_warden_tier}"),
                ],
                badges: vec!["Yin-Chilled".to_string(), "Corpse Pinned".to_string()],
            });
        if record {
            self.push_replay(ReplayCommand::CompleteDiyuRevival);
        }
        let msg = format!("Defied Diyu (Escape #{new_escapes})! Awoke at 25% HP, recover your corpse & gear at {death_zone}.");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Exit *Diyu* cleanly if the player chooses to give up and accept a living heir / reincarnation.
    fn exit_diyu_discarding_if_active(&mut self) {
        let (in_diyu, return_site, death_xy) = {
            let st = self.world().resource::<DiyuContinuityState>();
            (st.in_diyu_trial, st.return_site_id, st.death_overworld_xy)
        };
        if !in_diyu {
            return;
        }
        if let Some(p) = self.player() {
            strip_spectral_diyu_weapons(self.world_mut(), p);
        }
        {
            let mut st = self.world_mut().resource_mut::<DiyuContinuityState>();
            st.in_diyu_trial = false;
            st.diyu_stage = 0;
            st.pending_revival_trigger = false;
        }
        self.world_mut().resource_mut::<WorldState>().active_skirmish = Some(death_xy);
        let _ = self.travel_to_site_with(return_site, false, false);
    }

    /// Death Screen Path 2: Drink *Meng Po*'s Soup and reincarnate at Age 16 in the exact same world.
    pub fn death_drink_meng_po(&mut self) -> Result<String, String> {
        self.death_drink_meng_po_inner(true)
    }

    pub(crate) fn death_drink_meng_po_inner(&mut self, record: bool) -> Result<String, String> {
        if !self.all_players_dead() {
            return Err("Only a fallen soul drinks from Meng Po's cauldron.".to_string());
        }
        self.exit_diyu_discarding_if_active();
        let old_player = self.player().ok_or("No fallen protagonist found.")?;
        let old_name = self.world().get::<DisplayName>(old_player).map_or_else(|| "Wanderer".to_string(), |d| d.0.clone());
        let old_pos = self.world().get::<GridPos>(old_player).copied().unwrap_or(GridPos::new(10, 10));
        let old_species = crate::species::species_of(self.world(), old_player);
        let old_creature_id = self
            .world()
            .get::<CreatureKind>(old_player)
            .map(|k| k.0.clone())
            .filter(|id| self.content().creatures.contains_key(id))
            .unwrap_or_else(|| "wanderer".to_string());
        self.world_mut().entity_mut(old_player).remove::<DirectPlayerControl>();
        self.world_mut().resource_mut::<WorldState>().overworld_party.clear();
        freeze_current_local_snapshot(self.world_mut());
        reset_personal_protagonist_resources(self.world_mut());

        // Move to Site 0 (starting village sanctuary) and spawn a fresh Age-16 vessel.
        self.load_site_for_new_soul(0);
        let spawn = self.nearest_free_cell_except(GridPos::new(10, 10), &[]).unwrap_or(old_pos);
        let new_p = self
            .spawn_creature(&old_creature_id, spawn, true)
            .or_else(|_| self.spawn_creature("wanderer", spawn, true))
            .map_err(|e| format!("{e}"))?;
        if old_species != crate::species::PlayableSpecies::Human {
            self.world_mut()
                .entity_mut(new_p)
                .insert(crate::species::NonHumanState::new(old_species));
        }
        let lowest = self.content().lowest_realm().map_or_else(|| "qi_condensation".to_string(), |r| r.id.clone());
        if let Some(mut persona) = self.world_mut().get_mut::<Persona>(new_p) {
            persona.age = 16;
        }
        let (cycle, pct) = {
            let mut cd = self.world_mut().resource_mut::<CelestialDiyuState>();
            cd.reincarnation_cycle += 1;
            cd.sealed_past_life_memories = true;
            cd.awakened_memory_pct = (cd.awakened_memory_pct + 25).min(100);
            (cd.reincarnation_cycle, cd.awakened_memory_pct)
        };
        if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(new_p) {
            cult.realm = lowest;
            cult.stage = 0;
            let mem_bonus = if pct >= 50 { pct as u32 } else { 0 };
            cult.progress = 20 + (cycle.min(4) * 10) + mem_bonus;
        }
        let mem_note = if pct >= 50 {
            format!(" Past-life insight surges back (+{pct} cultivation progress)! (Past-life technique memory ready to awaken in Ten-Hall Diyu!)")
        } else if pct >= 25 {
            " (Past-life technique memory ready to awaken in Ten-Hall Diyu!)".to_string()
        } else {
            String::new()
        };
        {
            let mut st = self.world_mut().resource_mut::<DiyuContinuityState>();
            st.in_diyu_trial = false;
            st.diyu_stage = 0;
            st.diyu_revival_exhausted = false;
            st.hell_grudge_escapes = 0;
            st.yin_chilled_turns = 0;
        }
        crate::cultivation::recompute_stats(self.world_mut(), new_p);
        let day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY + 1) as u32;
        self.world_mut().resource_mut::<WorldState>().push_chronicle(
            day,
            "Reincarnation",
            format!("{old_name} drank Meng Po's soup and awoke anew at Age 16 (Cycle #{cycle}, {pct}% memory)."),
        );
        if record {
            self.push_replay(ReplayCommand::DeathDrinkMengPo);
        }
        let msg = format!("Drank Meng Po's soup, reborn at Age 16 in the same living world (Cycle #{cycle}, {pct}% memory awakened)!{mem_note}");
        push_log(self.world_mut(), msg.clone());
        if let Some(clue) = self
            .world()
            .get_resource::<crate::legacy_arts::LegacyArtsState>()
            .and_then(|la| {
                la.inheritance_caves
                    .iter()
                    .find(|c| c.claimed_by.is_none())
                    .map(|c| format!("A lingering dream points to an unclaimed Inheritance Cave at {} [{},{}].", c.site_name, c.overworld_xy.0, c.overworld_xy.1))
            })
        {
            push_log(self.world_mut(), clue);
        }
        Ok(msg)
    }

    /// Phase 24: Walk into the playable 52x24 Ten-Hall Diyu alive to jailbreak a soul.
    pub fn enter_living_diyu_jailbreak(&mut self) -> Result<String, String> {
        if self.all_players_dead() {
            return Err("Fallen souls should use the Death Screen Diyu defiance path.".to_string());
        }
        if self.world().resource::<DiyuContinuityState>().in_diyu_trial {
            return Err("Already inside the Ten Halls of Diyu.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let is_yin_ghost = crate::species::species_of(self.world(), player) == crate::species::PlayableSpecies::YinGhost;
        let has_soul = self.world().get::<ThreePaths>(player).is_some_and(|p| p.soul_stage >= 1);
        let has_escape = self.world().resource::<DiyuContinuityState>().hell_grudge_escapes >= 1;
        let in_ys = self.world().resource::<CelestialDiyuState>().in_diyu_yellow_springs;
        let has_pass = self.world().get::<Inventory>(player).is_some_and(|inv| {
            inv.items.iter().any(|&it| {
                self.world()
                    .get::<ItemKind>(it)
                    .is_some_and(|k| matches!(k.0.as_str(), "counterfeit_joss_paper" | "soul_cleansing_incense"))
            })
        });
        if !(is_yin_ghost || has_soul || has_escape || in_ys || has_pass) {
            return Err(
                "Need Yin-Ghost nature, Soul Stage 1+, prior Diyu escape, or Counterfeit Joss Paper / Soul-Cleansing Incense to enter Diyu alive."
                    .to_string(),
            );
        }
        let return_site = self.world_state().current_site;
        let ow_xy = self.world_state().player_overworld_pos();
        let p_max_hp = self.world().get::<Health>(player).map_or(24, |h| h.max);
        let (base_lo, base_hi) = self
            .world()
            .get::<Combat>(player)
            .map(|c| ((c.damage.min * 65 / 100).max(2), (c.damage.max * 75 / 100).max(4)))
            .unwrap_or((2, 5));

        let mut keep = std::collections::BTreeSet::new();
        keep.insert(player);
        if let Some(inv) = self.world().get::<Inventory>(player) {
            keep.extend(inv.items.iter().copied());
        }
        if let Some(body) = self.world().get::<Body>(player) {
            keep.extend(body.equipped());
        }
        freeze_current_local_snapshot_keeping(self.world_mut(), &keep);

        let map = build_diyu_trial_map();
        {
            let w = self.world_mut();
            w.entity_mut(player).insert((GridPos::new(3, 12), AutoTravel(None), Intent(None)));
            w.insert_resource(ActiveBiome("yellow_springs_diyu".to_string()));
            w.insert_resource(ZoneName("Ten-Hall Diyu (Living Soul Rescue)".to_string()));
            w.insert_resource(Dungeon::default());
            w.insert_resource(map.clone());
            w.insert_resource(SurfaceMap::default());
            w.insert_resource(PlayerVision::for_map(&map));
            crate::poi_directory::reset_floor_directory(w);
            let mut dst = w.resource_mut::<DiyuContinuityState>();
            dst.in_diyu_trial = true;
            dst.living_rescue_mode = true;
            dst.diyu_stage = 1;
            dst.return_site_id = return_site;
            dst.death_overworld_xy = ow_xy;
            dst.sin_mirror_roasted = false;
            dst.meng_po_bottles_taken = 0;
            w.resource_mut::<CelestialDiyuState>().in_diyu_yellow_springs = true;
            crate::tutorial::mark_milestone(w, crate::tutorial::MS_HEAVEN_OR_DIYU_ACT);
        }
        let _ = crate::main_saga::trigger_companion_setpiece_banter(self.world_mut(), "diyu");
        let _ = crate::furniture::spawn_furniture(
            self.world_mut(),
            "jasper_heart_mirror",
            Some("spirit_jade"),
            GridPos::new(26, 7),
            Some("undead"),
            false,
            None,
        );
        let _ = crate::furniture::spawn_furniture(
            self.world_mut(),
            "book_of_life_and_death_pedestal",
            Some("spirit_jade"),
            GridPos::new(47, 12),
            Some("undead"),
            false,
            None,
        );
        let _ = crate::furniture::spawn_furniture(
            self.world_mut(),
            "meng_po_cauldron",
            Some("bronze"),
            GridPos::new(7, 10),
            Some("undead"),
            false,
            None,
        );
        let _ = crate::furniture::spawn_furniture(
            self.world_mut(),
            "six_paths_wheel",
            Some("spirit_jade"),
            GridPos::new(47, 15),
            Some("undead"),
            false,
            None,
        );
        let w_hp = (p_max_hp * 42 / 100).max(12);
        for (i, pos) in [GridPos::new(13, 10), GridPos::new(13, 14)].into_iter().enumerate() {
            if let Ok(e) = self.spawn_creature("diyu_yin_wraith", pos, false) {
                scale_diyu_warden(
                    self.world_mut(),
                    e,
                    w_hp,
                    base_lo,
                    base_hi,
                    Some(if i == 0 { "Naihe Bridge Wraith" } else { "Cold-Lantern Shade" }),
                );
            }
        }
        let r2_hp = (p_max_hp * 62 / 100).max(18);
        if let Ok(ox) = self.spawn_creature("diyu_ox_head_warden", GridPos::new(28, 10), false) {
            scale_diyu_warden(self.world_mut(), ox, r2_hp, base_lo + 1, base_hi + 2, None);
        }
        if let Ok(hf) = self.spawn_creature("diyu_horse_face_warden", GridPos::new(28, 14), false) {
            scale_diyu_warden(self.world_mut(), hf, r2_hp, base_lo + 1, base_hi + 2, None);
        }
        if let Ok(boss) = self.spawn_creature("diyu_horse_face_warden", GridPos::new(43, 12), false) {
            let bhp = (p_max_hp * 82 / 100).max(20);
            scale_diyu_warden(
                self.world_mut(),
                boss,
                bhp,
                base_lo + 2,
                base_hi + 4,
                Some("Chief Bailiff Cui of the Book"),
            );
        }
        self.refresh_vision();
        let msg = "You slip alive across Naihe Bridge into the 52x24 Ten Halls of Diyu! Keep all your gear, bribe bailiffs, bottle Meng Po's soup, and strike your ancestor from the Book!".to_string();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Phase 24: Trigger Room 2's Karmic Sin-Mirror Roast reading real player karma, heat & grudges.
    pub fn trigger_karmic_sin_mirror_roast(&mut self) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let karma = self.world().get::<Cultivation>(player).map_or(0, |c| c.karma);
        let heat: u64 = self
            .world()
            .get_resource::<crate::crime_justice::CrimeJusticeState>()
            .map_or(0, |cj| {
                cj.ledgers
                    .values()
                    .map(|l| l.unmasked_heat_copper + l.masked_heat_copper)
                    .sum()
            });
        let sticky_count = self
            .world()
            .get::<crate::titles_epithets::EarnedTitles>(player)
            .map_or(0, |et| {
                et.true_epithets.iter().filter(|e| e.sticky).count()
                    + et.masked_epithets.iter().filter(|e| e.sticky).count()
            });
        let bad_memories: i32 = {
            let psid = self.world().get::<StableId>(player).copied().unwrap_or(StableId(1));
            let now = self.world().resource::<GameTime>().ticks;
            let fade = TICKS_PER_DAY * 30;
            self.world()
                .resource::<crate::social::SocialGraph>()
                .relations
                .values()
                .filter_map(|m| m.get(&psid.0))
                .map(|r| r.opinion(now, fade))
                .filter(|&op| op < 0)
                .sum()
        };
        self.world_mut().resource_mut::<DiyuContinuityState>().sin_mirror_roasted = true;
        if karma < 20 || heat > 0 {
            let ppos = self.player_pos().unwrap_or(GridPos::new(26, 8));
            let spot = self.nearest_free_cell_except(ppos, &[player]).unwrap_or(ppos);
            if self.content().creatures.contains_key("diyu_yin_wraith")
                && let Ok(we) = self.spawn_creature("diyu_yin_wraith", spot, false)
            {
                scale_diyu_warden(self.world_mut(), we, 16, 2, 5, Some("Ghostly Sin-Witness"));
            }
            let msg = format!(
                "SIN-MIRROR ROAST! Karma {karma}, Heat {heat}c, {sticky_count} sticky blunder(s), grudge score {bad_memories}: a Ghostly Sin-Witness leaps from the mirror reciting your stolen buns!"
            );
            push_log(self.world_mut(), msg.clone());
            Ok(msg)
        } else {
            if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                cult.progress = cult.progress.saturating_add(20);
            }
            let msg = format!(
                "The Karmic Sin-Mirror gleams warmly over your clean conscience (Karma {karma}, Heat 0c): +20 Dao progress!"
            );
            push_log(self.world_mut(), msg.clone());
            Ok(msg)
        }
    }

    /// Phase 24: Bribe Ox-Head and Horse-Face with Counterfeit Joss Paper or 25c to unseal Diyu gates.
    pub fn bribe_diyu_warden_joss(&mut self) -> Result<String, String> {
        if !self.world().resource::<DiyuContinuityState>().in_diyu_trial {
            return Err("Enter the Ten Halls of Diyu first.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let joss_opt = self.world().get::<Inventory>(player).and_then(|inv| {
            inv.items.iter().copied().find(|&it| {
                self.world()
                    .get::<ItemKind>(it)
                    .is_some_and(|k| k.0 == "counterfeit_joss_paper")
            })
        });
        let used = if let Some(je) = joss_opt {
            if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                inv.items.retain(|&x| x != je);
            }
            let _ = self.world_mut().despawn(je);
            "a fistful of Counterfeit Joss Paper"
        } else {
            let paid = self
                .world_mut()
                .get_mut::<Wallet>(player)
                .is_some_and(|mut w| w.pay_copper_value(25));
            if !paid {
                return Err("Need Counterfeit Joss Paper or 25c copper to bribe the Diyu wardens.".to_string());
            }
            "25c copper"
        };
        let wardens: Vec<Entity> = self
            .world()
            .iter_entities()
            .filter(|er| {
                er.contains::<HostileAi>()
                    && er.get::<Dead>().is_none()
                    && er.get::<GridPos>().is_some_and(|p| p.x < 35)
            })
            .map(|er| er.id())
            .collect();
        let n = wardens.len();
        for we in wardens {
            self.world_mut()
                .entity_mut(we)
                .remove::<HostileAi>()
                .insert(NeutralAi);
        }
        tick_diyu_trial_world(self.world_mut());
        let msg = format!(
            "You slip {used} into Ox-Head's sleeve! {n} warden(s) look away pretending to inspect paperwork, unsealing the gates!"
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Phase 24: Bottle smuggled Meng Po Soup to throw at Nemeses and wipe their grudges.
    pub fn bottle_meng_po_soup(&mut self) -> Result<String, String> {
        let allowed = {
            let st = self.world().resource::<DiyuContinuityState>();
            let in_ys = self.world().resource::<CelestialDiyuState>().in_diyu_yellow_springs;
            (st.in_diyu_trial || in_ys || st.hell_grudge_escapes >= 1) && st.meng_po_bottles_taken < 2
        };
        if !allowed {
            return Err("Visit Diyu's Yellow Springs (or escape once) and keep under 2 bottled scoops per trip.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or(GridPos::new(10, 10));
        let bottle = self
            .spawn_item("bottled_meng_po_soup", ppos)
            .map_err(|e| format!("{e}"))?;
        self.world_mut().entity_mut(bottle).remove::<GridPos>();
        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
            inv.items.push(bottle);
        }
        let cnt = {
            let mut st = self.world_mut().resource_mut::<DiyuContinuityState>();
            st.meng_po_bottles_taken += 1;
            st.meng_po_bottles_taken
        };
        let msg = format!("You quietly ladled Bottled Meng Po Soup into a jade gourd ({cnt}/2 taken)!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Phase 24: Spilled-Sleeve Reincarnation keeps all skills/techniques at 100% memory, but puts Heibai Wuchang on your tail.
    pub fn death_drink_meng_po_spilled_sleeve(&mut self) -> Result<String, String> {
        let in_diyu = self.world().resource::<DiyuContinuityState>().in_diyu_trial;
        if !self.all_players_dead() && !in_diyu {
            return Err("Only a soul at Meng Po's cauldron (dead or inside Diyu) can dump the soup into their sleeve.".to_string());
        }
        let old_p = self.player().ok_or("No protagonist found.")?;
        let saved_techs = self.world().get::<Techniques>(old_p).cloned();
        let saved_skills = self.world().get::<crate::skills::LearnedSkills>(old_p).cloned();
        if !self.all_players_dead() {
            if let Some(mut hp) = self.world_mut().get_mut::<Health>(old_p) {
                hp.current = 0;
            }
            self.world_mut().entity_mut(old_p).insert(Dead);
        }
        let _ = self.death_drink_meng_po_inner(false)?;
        if let Some(new_p) = self.player() {
            if let Some(t) = saved_techs {
                self.world_mut().entity_mut(new_p).insert(t);
            }
            if let Some(sk) = saved_skills {
                self.world_mut().entity_mut(new_p).insert(sk);
            }
        }
        self.world_mut()
            .resource_mut::<CelestialDiyuState>()
            .awakened_memory_pct = 100;
        {
            let mut st = self.world_mut().resource_mut::<DiyuContinuityState>();
            st.spilled_sleeve_reincarnation = true;
            st.hell_grudge_escapes = 3;
        }
        let msg = "Sleight-of-hand! You dumped Meng Po's soup into your sleeve! Reborn at Age 16 with 100% memories, skills & arts intact (Heibai Wuchang warranty hunters dispatched!).".to_string();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Death Screen Path 3 AND One-Way While-Alive Retirement into the exact same living world.
    pub fn embark_same_world_wanderer(
        &mut self,
        spec: CharacterSpec,
        skip_years: u32,
        retire_living: bool,
    ) -> Result<String, String> {
        self.embark_same_world_wanderer_inner(spec, skip_years, retire_living, true)
    }

    pub(crate) fn embark_same_world_wanderer_inner(
        &mut self,
        spec: CharacterSpec,
        skip_years: u32,
        retire_living: bool,
        record: bool,
    ) -> Result<String, String> {
        if retire_living {
            if self.all_players_dead() {
                return Err("Cannot retire a fallen cultivator, choose a Death Continuation path instead.".to_string());
            }
            if self.world().resource::<DiyuContinuityState>().in_diyu_trial {
                return Err("Finish or leave the Ten Halls of Diyu before retiring.".to_string());
            }
            if self.is_sect_mode() {
                let _ = self.toggle_sect_control();
            }
            if self.in_overworld_map() {
                let _ = self.enter_local_tile();
            }
        } else {
            self.exit_diyu_discarding_if_active();
            self.world_mut().resource_mut::<WorldState>().overworld_party.clear();
        }

        let old_player = self.player().ok_or("No current protagonist found.")?;
        let old_id = self.world().get::<StableId>(old_player).map_or(0, |s| s.0);
        let old_name = self.world().get::<DisplayName>(old_player).map_or_else(|| "Former Cultivator".to_string(), |d| d.0.clone());
        let old_pos = self.world().get::<GridPos>(old_player).copied().unwrap_or(GridPos::new(10, 10));
        let old_age = self.world().get::<Persona>(old_player).map_or(20, |p| p.age);
        let old_fac = self.world().get::<Faction>(old_player).map_or_else(|| "jianghu".to_string(), |f| f.0.clone());
        let old_realm = self
            .world()
            .get::<Cultivation>(old_player)
            .and_then(|c| self.content().realms.get(&c.realm))
            .map_or_else(|| "Mortal".to_string(), |r| r.name.clone());
        let (ox, oy) = self.world_state().player_overworld_pos();
        let cur_site = self.world_state().current_site;
        let day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY + 1) as u32;

        if retire_living {
            // Permanent one-way handoff into autonomous living NPC on the current town/Dongfu map.
            self.world_mut()
                .entity_mut(old_player)
                .remove::<(DirectPlayerControl, AutoTravel, crate::poi_directory::ActivePursuit, Meditating, crate::explore::AutoExplore)>()
                .insert((
                    NeutralAi,
                    Home(old_pos),
                    NpcSchedule {
                        work_pos: old_pos,
                        leisure_pos: old_pos,
                        bed_pos: old_pos,
                        night_watch: false,
                    },
                ));
            // Release companions to remain beside their retired leader.
            let old_comps: Vec<Entity> = self
                .world_mut()
                .query_filtered::<(Entity, &Companion), Without<Dead>>()
                .iter(self.world())
                .filter(|(_, c)| c.leader == old_id)
                .map(|(e, _)| e)
                .collect();
            for ce in old_comps {
                let cpos = self.world().get::<GridPos>(ce).copied().unwrap_or(old_pos);
                self.world_mut()
                    .entity_mut(ce)
                    .remove::<(Companion, crate::companions::CompanionOrder)>()
                    .insert((NeutralAi, Home(cpos)));
            }
            if let Some(mut intel) = self.world_mut().get_resource_mut::<AtlasIntelState>() {
                intel.retired_pins.push(AtlasRetiredPin {
                    x: ox,
                    y: oy,
                    name: old_name.clone(),
                    title: old_realm.clone(),
                });
            }
            {
                let mut ws = self.world_mut().resource_mut::<WorldState>();
                let nid = ws.next_npc_id;
                ws.next_npc_id += 1;
                ws.npcs.push(BackgroundNpc {
                    id: nid,
                    name: old_name.clone(),
                    faction: old_fac,
                    site_id: cur_site,
                    realm_idx: 2,
                    age: old_age,
                    lifespan: 240,
                    spouse: None,
                    children: Vec::new(),
                    rival: None,
                    alive: true,
                    titles: vec![format!("Retired {old_realm}")],
                });
                ws.push_chronicle(day, "Retirement", format!("{old_name} ({old_realm}) retired from active wandering to live quietly at [{ox},{oy}]."));
            }
            self.world_mut().resource_mut::<DiyuContinuityState>().retired_cultivators_count += 1;
        } else {
            // Detach player control from dead body so the corpse + loot persist on the frozen map.
            self.world_mut().entity_mut(old_player).remove::<DirectPlayerControl>();
        }

        // Freeze map preserving either the retired NPC or the dead corpse + dropped gear!
        freeze_current_local_snapshot(self.world_mut());
        reset_personal_protagonist_resources(self.world_mut());

        // Optional world-history fast-forward (+0 / +5 / +20 / up to 50 yrs).
        let clamped_yrs = skip_years.min(50);
        if clamped_yrs > 0 {
            let skip_days = clamped_yrs * 30;
            self.world_mut().resource_mut::<GameTime>().ticks += (skip_days as u64) * TICKS_PER_DAY;
            step_background_days(self.world_mut(), skip_days);
        }

        // Load target starting site (Site 0 village sanctuary) and spawn brand-new protagonist.
        self.load_site_for_new_soul(0);
        let spawn = self.nearest_free_cell_except(GridPos::new(10, 10), &[]).unwrap_or(GridPos::new(4, 4));
        let new_p = self.spawn_creature("wanderer", spawn, true).map_err(|e| format!("{e}"))?;
        let world_seed = self.world().resource::<crate::rng::WorldSeed>().0;
        self.apply_character_spec(new_p, world_seed, &spec);
        crate::scenarios::apply_scenario_setup_with_mode(self, Some(&spec), true);
        let new_name = self.world().get::<DisplayName>(new_p).map_or_else(|| "New Wanderer".to_string(), |d| d.0.clone());

        {
            let mut st = self.world_mut().resource_mut::<DiyuContinuityState>();
            st.in_diyu_trial = false;
            st.diyu_stage = 0;
            st.diyu_revival_exhausted = false;
            st.hell_grudge_escapes = 0;
            st.yin_chilled_turns = 0;
        }
        let next_day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY + 1) as u32;
        self.world_mut().resource_mut::<WorldState>().push_chronicle(
            next_day,
            "New Wanderer",
            format!(
                "{new_name} steps into the living world{} (previous: {old_name}).",
                if clamped_yrs > 0 { format!(" {clamped_yrs} years later") } else { String::new() }
            ),
        );
        if record {
            self.push_replay(ReplayCommand::EmbarkSameWorldWanderer {
                spec: Box::new(spec),
                skip_years: clamped_yrs,
                retire_living,
            });
        }
        let msg = if retire_living {
            format!("{old_name} retired peacefully into the world! You now play as {new_name}.")
        } else {
            format!("{new_name} enters the exact same world{}.", if clamped_yrs > 0 { format!(" (+{clamped_yrs} yrs)") } else { String::new() })
        };
        push_log(self.world_mut(), msg.clone());
        if let Some(clue) = self
            .world()
            .get_resource::<crate::legacy_arts::LegacyArtsState>()
            .and_then(|la| {
                la.inheritance_caves
                    .iter()
                    .find(|c| c.claimed_by.is_none())
                    .map(|c| format!("Travelers speak of a sealed Inheritance Cave at {} [{},{}].", c.site_name, c.overworld_xy.0, c.overworld_xy.1))
            })
        {
            push_log(self.world_mut(), clue);
        }
        Ok(msg)
    }

    /// Load a site snapshot (or regenerate fresh biome floor 0) cleanly for a new protagonist soul.
    fn load_site_for_new_soul(&mut self, site_id: u16) {
        let (biome_id, site_name, site_prov, site_span, realm_biome, restored) = {
            let mut ws = self.world_mut().resource_mut::<WorldState>();
            let idx = (site_id as usize).min(ws.sites.len().saturating_sub(1));
            ws.in_overworld_map = false;
            ws.active_skirmish = None;
            ws.overworld_pos = None;
            ws.current_site = ws.sites.get(idx).map_or(0, |s| s.id);
            if let Some((sx, sy, span, bid, sname, rbiome)) = ws
                .sites
                .get(idx)
                .map(|s| (s.x, s.y, s.tile_span().max(1), s.biome_id.clone(), s.name.clone(), s.realm_biome.clone()))
            {
                let prov = ws.grid.province_at(sx, sy);
                let snap = if let Some(s) = ws.sites.get_mut(idx) {
                    s.discovered = true;
                    s.snapshot.take()
                } else {
                    None
                };
                (bid, sname, prov, span, rbiome, snap)
            } else {
                ("river_village".to_string(), "Willow Ford".to_string(), crate::worldgen::ClimateProvince::CentralJadePlains, 2, None, None)
            }
        };
        if let Some(mut snap) = restored {
            // Always land a newly reincarnated/embarked soul on surface Floor 0, never deep in F2+.
            if snap.dungeon.floor > 0
                && let Some(pos) = snap.dungeon.stored.iter().position(|f| f.floor == 0)
            {
                let surf = snap.dungeon.stored.remove(pos);
                let deep = crate::dungeon::FloorSnapshot {
                    floor: snap.dungeon.floor,
                    map: std::mem::replace(&mut snap.active_map, surf.map),
                    explored: std::mem::replace(&mut snap.active_explored, surf.explored),
                    entities: std::mem::replace(&mut snap.active_entities, surf.entities),
                    surfaces: std::mem::replace(&mut snap.active_surfaces, surf.surfaces),
                };
                snap.dungeon.floor = 0;
                if let Some(b) = snap.dungeon.biomes.first().cloned() {
                    snap.biome = b;
                }
                if let Some(zn) = snap.dungeon.zone_names.first().cloned() {
                    snap.zone_name = zn;
                }
                snap.dungeon.stored.push(deep);
            }
            let map = TileMap::from_ascii(&snap.active_map.iter().map(String::as_str).collect::<Vec<_>>());
            let mut vis = PlayerVision::for_map(&map);
            vis.explored = crate::dungeon::rows_to_tileset(&snap.active_explored, &map);
            {
                let w = self.world_mut();
                w.insert_resource(ActiveBiome(snap.biome));
                w.insert_resource(ZoneName(snap.zone_name));
                w.insert_resource(snap.dungeon);
                w.insert_resource(map);
                w.insert_resource(snap.active_surfaces);
                w.insert_resource(vis);
                crate::poi_directory::reset_floor_directory(w);
            }
            let _ = crate::save::spawn_entities(self.world_mut(), &snap.active_entities);
        } else if let Some(bdef) = self.content().biomes.get(&biome_id).cloned() {
            let mut biomes = vec![biome_id.clone(); if realm_biome.is_some() { 1 } else { bdef.floors.max(1) as usize }];
            let mut zone_names = vec![site_name.clone(); biomes.len()];
            if let Some(rb_id) = &realm_biome
                && let Some(rb) = self.content().biomes.get(rb_id)
            {
                let n = rb.floors.max(1) as usize;
                biomes.extend(std::iter::repeat_n(rb_id.clone(), n));
                zone_names.extend(std::iter::repeat_n(rb.name.clone(), n));
            }
            let total = biomes.len().min(u8::MAX as usize) as u8;
            let site_seed = self.world().resource::<crate::rng::WorldSeed>().0.wrapping_add(site_id as u64);
            let mut layout = crate::furniture::floor_layout_for_site(&bdef, site_seed, 0, total, site_prov, site_span);
            if bdef.map.style == crate::content::MapStyle::RoomsAndCorridors {
                crate::mapgen::carve_surface_edge_trails(&mut layout.map);
            }
            let map = layout.map.clone();
            {
                let w = self.world_mut();
                w.insert_resource(ActiveBiome(biome_id.clone()));
                w.insert_resource(ZoneName(site_name));
                w.insert_resource(Dungeon {
                    floor: 0,
                    total,
                    cleared: false,
                    stored: Vec::new(),
                    biomes,
                    zone_names,
                    seed_offset: site_id as u64,
                    cleared_at_tick: None,
                    last_surface_tick: None,
                    refresh_cycle: 0,
                    realm_profile: None,
                });
                w.insert_resource(map.clone());
                w.insert_resource(SurfaceMap::default());
                w.insert_resource(PlayerVision::for_map(&map));
                crate::poi_directory::reset_floor_directory(w);
            }
            let _ = self.populate_floor(&bdef, &layout, 0, total);
        }
    }
}
