//! M7 Sect Mode (colony management): `CommanderCursor`, `SettlementJobBoard`, `ColonistAi`,
//! founding a sect mid-run or at start, autonomous disciple jobs, rank promotion, loyalty,
//! betrayal, patriarch succession, and sect wars.

use crate::components::*;
use crate::content::ContentRegistry;
use crate::grid::{Direction, GridPos, Tile, TileMap};
use crate::save::ReplayCommand;
use crate::sim::Simulation;
use crate::systems::{CurrentActor, TICKS_PER_DAY, push_log, push_log_seen};
use crate::world_sim::WorldState;
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Player-controlled free-moving sect commander cursor when in Sect Focus mode.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommanderCursor;

/// Autonomous disciple jobs assigned through [`SettlementJobBoard`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SectJob {
    #[default]
    Cultivate,
    FarmHerbs,
    RefinePills,
    ForgeGear,
    PaintTalismans,
    MaintainFormation,
    Guard,
    Teach,
}

impl SectJob {
    pub const ALL: [Self; 8] = [
        Self::Cultivate,
        Self::FarmHerbs,
        Self::RefinePills,
        Self::ForgeGear,
        Self::PaintTalismans,
        Self::MaintainFormation,
        Self::Guard,
        Self::Teach,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Cultivate => "Cultivate",
            Self::FarmHerbs => "Farm Herbs",
            Self::RefinePills => "Refine Pills",
            Self::ForgeGear => "Forge Gear",
            Self::PaintTalismans => "Paint Talismans",
            Self::MaintainFormation => "Maintain Array",
            Self::Guard => "Guard",
            Self::Teach => "Teach",
        }
    }

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|j| *j == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn facility(self) -> Option<FacilityKind> {
        match self {
            Self::FarmHerbs => Some(FacilityKind::SpiritField),
            Self::RefinePills => Some(FacilityKind::AlchemyHall),
            Self::ForgeGear => Some(FacilityKind::ForgeHall),
            Self::PaintTalismans => Some(FacilityKind::TalismanDesk),
            Self::MaintainFormation => Some(FacilityKind::ProtectiveArray),
            Self::Guard => Some(FacilityKind::GuardPost),
            Self::Teach | Self::Cultivate => Some(FacilityKind::ScriptureHall),
        }
    }
}

/// Sect hierarchy rank (promoted by cultivation realm, merit & succession).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SectRank {
    Sweeper,
    #[default]
    OuterDisciple,
    InnerDisciple,
    CoreDisciple,
    Elder,
    YoungSectMaster,
    Patriarch,
}

impl SectRank {
    pub fn label(self) -> &'static str {
        match self {
            Self::Sweeper => "Sweeper / Servant",
            Self::OuterDisciple => "Outer Disciple",
            Self::InnerDisciple => "Inner Disciple",
            Self::CoreDisciple => "Core Disciple (Peak Direct)",
            Self::Elder => "Hall / Peak Elder",
            Self::YoungSectMaster => "Young Sect Master (Heir)",
            Self::Patriarch => "Sect Patriarch",
        }
    }

    pub fn pavilion_clearance(self) -> u8 {
        match self {
            Self::Sweeper => 1,
            Self::OuterDisciple => 2,
            Self::InnerDisciple => 3,
            Self::CoreDisciple | Self::Elder => 4,
            Self::YoungSectMaster | Self::Patriarch => 5,
        }
    }

    pub fn merit_cost(self) -> Option<(Self, u32, usize)> {
        match self {
            Self::Sweeper => Some((Self::OuterDisciple, 10, 0)),
            Self::OuterDisciple => Some((Self::InnerDisciple, 25, 1)),
            Self::InnerDisciple => Some((Self::CoreDisciple, 50, 2)),
            Self::CoreDisciple => Some((Self::Elder, 90, 3)),
            Self::Elder => Some((Self::YoungSectMaster, 150, 3)),
            Self::YoungSectMaster => Some((Self::Patriarch, 250, 4)),
            Self::Patriarch => None,
        }
    }
}

/// Component turning any disciple/companion/patriarch into an autonomous sect member when not
/// directly piloted via [`DirectPlayerControl`].
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColonistAi {
    pub job: SectJob,
    pub rank: SectRank,
    pub loyalty: i32,
}

impl Default for ColonistAi {
    fn default() -> Self {
        Self { job: SectJob::Cultivate, rank: SectRank::OuterDisciple, loyalty: 75 }
    }
}

/// Tile designations placed on the sect settlement map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FacilityKind {
    SpiritField,
    AlchemyHall,
    ForgeHall,
    TalismanDesk,
    ProtectiveArray,
    GuardPost,
    ScriptureHall,
}

impl FacilityKind {
    pub const ALL: [Self; 7] = [
        Self::SpiritField,
        Self::AlchemyHall,
        Self::ForgeHall,
        Self::TalismanDesk,
        Self::ProtectiveArray,
        Self::GuardPost,
        Self::ScriptureHall,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::SpiritField => "Spirit Field",
            Self::AlchemyHall => "Alchemy Hall",
            Self::ForgeHall => "Forge Hall",
            Self::TalismanDesk => "Talisman Desk",
            Self::ProtectiveArray => "Protective Array",
            Self::GuardPost => "Guard Post",
            Self::ScriptureHall => "Scripture Hall",
        }
    }

    pub fn glyph(self) -> char {
        match self {
            Self::SpiritField => '"',
            Self::AlchemyHall => '&',
            Self::ForgeHall => '*',
            Self::TalismanDesk => '=',
            Self::ProtectiveArray => '#',
            Self::GuardPost => 'G',
            Self::ScriptureHall => 'H',
        }
    }

    pub fn palette_index(self) -> u8 {
        match self {
            Self::SpiritField => 20,
            Self::AlchemyHall => 27,
            Self::ForgeHall => 28,
            Self::TalismanDesk => 30,
            Self::ProtectiveArray => 29,
            Self::GuardPost => 14,
            Self::ScriptureHall => 22,
        }
    }

    pub fn sprite_key(self) -> &'static str {
        match self {
            Self::SpiritField => "fac_spirit_field",
            Self::AlchemyHall => "fac_alchemy_hall",
            Self::ForgeHall => "fac_forge_hall",
            Self::TalismanDesk => "fac_talisman_desk",
            Self::ProtectiveArray => "fac_protective_array",
            Self::GuardPost => "fac_guard_post",
            Self::ScriptureHall => "fac_scripture_hall",
        }
    }
}

/// Shared settlement board tracking designated work facilities and alert flags.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettlementJobBoard {
    #[serde(with = "pos_map_serde")]
    pub facilities: BTreeMap<GridPos, FacilityKind>,
    pub alert_raid: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blueprints: Vec<(GridPos, Tile)>,
}

mod pos_map_serde {
    use super::{BTreeMap, FacilityKind, GridPos};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(map: &BTreeMap<GridPos, FacilityKind>, s: S) -> Result<S::Ok, S::Error> {
        let entries: Vec<(GridPos, FacilityKind)> = map.iter().map(|(&k, &v)| (k, v)).collect();
        entries.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<GridPos, FacilityKind>, D::Error> {
        let entries: Vec<(GridPos, FacilityKind)> = Vec::deserialize(d)?;
        Ok(entries.into_iter().collect())
    }
}

/// Persistent sect treasury, stockpiles, politics, and war status.
#[derive(Resource, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SectState {
    pub founded: bool,
    pub name: String,
    pub faction: String,
    pub spirit_stones: i32,
    pub herb_stock: i32,
    pub pill_stock: i32,
    pub ore_stock: i32,
    pub talisman_stock: i32,
    pub array_integrity: i32,
    pub prestige: i32,
    pub patriarch_id: Option<u64>,
    pub rival_faction: String,
    pub war_active: bool,
    pub last_upkeep_day: u32,
    pub work_counter: u32,
    #[serde(default)]
    pub embodied_member_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub treasury_chest_sid: Option<u64>,
    #[serde(default)]
    pub engraved_art_ids: Vec<String>,
}

impl Default for SectState {
    fn default() -> Self {
        Self {
            founded: false,
            name: "Unfounded Hall".to_string(),
            faction: "jianghu".to_string(),
            spirit_stones: 0,
            herb_stock: 0,
            pill_stock: 0,
            ore_stock: 0,
            talisman_stock: 0,
            array_integrity: 0,
            prestige: 0,
            patriarch_id: None,
            rival_faction: "black_wind_bandits".to_string(),
            war_active: false,
            last_upkeep_day: 0,
            work_counter: 0,
            embodied_member_id: None,
            treasury_chest_sid: None,
            engraved_art_ids: Vec::new(),
        }
    }
}

/// Impart every custom art/scripture engraved on the Sect Inheritance Stele to `disciple`.
pub fn teach_engraved_arts_to_disciple(world: &mut World, disciple: Entity) {
    let engraved = world
        .get_resource::<SectState>()
        .map(|s| s.engraved_art_ids.clone())
        .unwrap_or_default();
    if engraved.is_empty() {
        return;
    }
    let Some(reg) = world.get_resource::<crate::dao_creation::CustomArtsRegistry>().cloned() else {
        return;
    };
    let mut learned_method = false;
    for art_id in engraved {
        if reg.methods.contains_key(&art_id) {
            if let Some(mut c) = world.get_mut::<Cultivation>(disciple) {
                c.method = Some(art_id);
                learned_method = true;
            }
        } else if reg.techniques.contains_key(&art_id) {
            match world.get_mut::<Techniques>(disciple) {
                Some(mut ts) => {
                    if !ts.0.iter().any(|id| id == &art_id) {
                        ts.0.push(art_id);
                    }
                }
                None => {
                    world.entity_mut(disciple).insert(Techniques(vec![art_id]));
                }
            }
        }
    }
    if learned_method {
        crate::cultivation::recompute_stats(world, disciple);
    }
}

/// Ensure a physical `Sect Treasury Coffer` chest exists near `anchor` and record its `StableId`.
pub fn ensure_sect_treasury_chest(world: &mut World, anchor: GridPos) -> Option<u64> {
    let saved_sid = world.resource::<SectState>().treasury_chest_sid;
    let existing = world.iter_entities().find_map(|er| {
        let pf = er.get::<PlacedFurniture>()?;
        let sid = er.get::<StableId>()?.0;
        let matches = saved_sid == Some(sid)
            || (pf.owner_faction.as_deref() == Some("player_sect") && pf.def_id == "iron_vault_chest");
        matches.then_some(sid)
    });
    if let Some(sid) = existing {
        world.resource_mut::<SectState>().treasury_chest_sid = Some(sid);
        return Some(sid);
    }

    let map = world.resource::<TileMap>().clone();
    let occupied: BTreeSet<GridPos> = world
        .iter_entities()
        .filter(|er| er.get::<Dead>().is_none() && (er.get::<BlocksMovement>().is_some() || er.get::<PlacedFurniture>().is_some()))
        .filter_map(|er| er.get::<GridPos>().copied())
        .collect();
    let mut spot = None;
    'search: for r in 1..=3i32 {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs().max(dy.abs()) != r {
                    continue;
                }
                let p = GridPos::new(anchor.x + dx, anchor.y + dy);
                if map.is_walkable(p) && !occupied.contains(&p) {
                    spot = Some(p);
                    break 'search;
                }
            }
        }
    }
    let pos = spot.unwrap_or(anchor);
    let fe = crate::furniture::spawn_furniture(
        world,
        "iron_vault_chest",
        Some("iron"),
        pos,
        Some("player_sect"),
        false,
        None,
    )?;
    let sid = world.get::<StableId>(fe)?.0;
    world.entity_mut(fe).insert(DisplayName("Sect Treasury Coffer".to_string()));
    if world.get::<Inventory>(fe).is_none() {
        world.entity_mut(fe).insert(Inventory::default());
    }
    for (item_id, qty) in [("minor_healing_pill", 2usize), ("blood_ginseng", 2usize)] {
        if world.resource::<ContentRegistry>().items.contains_key(item_id) {
            for _ in 0..qty {
                if let Some(ie) = crate::items::spawn_standard_item(world, item_id)
                    && let Some(mut inv) = world.get_mut::<Inventory>(fe)
                {
                    inv.items.push(ie);
                }
            }
        }
    }
    world.resource_mut::<SectState>().treasury_chest_sid = Some(sid);
    Some(sid)
}

#[derive(Debug, Clone)]
pub struct DiscipleView {
    pub id: u64,
    pub entity: Entity,
    pub name: String,
    pub rank: String,
    pub job: SectJob,
    pub loyalty: i32,
    pub realm: String,
    pub hp: (i32, i32),
}

#[derive(Debug, Clone)]
pub struct SectOverviewView {
    pub state: SectState,
    pub in_cursor_mode: bool,
    pub facility_counts: BTreeMap<String, usize>,
    pub disciples: Vec<DiscipleView>,
}

/// Armor bonus granted to sect members when the protective mountain array stands strong.
pub fn sect_ward_armor(world: &World, entity: Entity) -> i32 {
    if world.get::<ColonistAi>(entity).is_none() {
        return 0;
    }
    let integ = world.resource::<SectState>().array_integrity;
    if integ >= 75 {
        2
    } else if integ >= 40 {
        1
    } else {
        0
    }
}

/// AI system driving living `ColonistAi` disciples when not directly piloted by `DirectPlayerControl`.
pub fn decide_colonist_action(world: &mut World) {
    let Some(actor) = world.resource::<CurrentActor>().0 else { return };
    if world.get::<DirectPlayerControl>(actor).is_some() || world.get::<Dead>(actor).is_some() {
        return;
    }
    let Some(colonist) = world.get::<ColonistAi>(actor).cloned() else { return };
    if world.get::<Intent>(actor).is_some_and(|i| i.0.is_some()) {
        return;
    }
    let Some(pos) = world.get::<GridPos>(actor).copied() else { return };
    let my_faction = world.get::<Faction>(actor).map_or_else(|| "jianghu".to_string(), |f| f.0.clone());

    // 1. Defend against any visible enemy in sight!
    let visible = world.get::<Viewshed>(actor).map(|v| v.visible.clone());
    let mut enemies: Vec<(Entity, GridPos, i32)> = Vec::new();
    {
        let mut q = world.query_filtered::<(Entity, &GridPos, &Faction, Has<HostileAi>), (With<BlocksMovement>, Without<Dead>)>();
        for (e, ep, fac, is_hostile) in q.iter(world) {
            if e != actor
                && is_hostile
                && fac.0 != my_faction
                && visible.as_ref().is_none_or(|v| v.contains(*ep))
            {
                enemies.push((e, *ep, pos.chebyshev(*ep)));
            }
        }
    }
    enemies.sort_by_key(|(_, _, d)| *d);
    if let Some(&(enemy, epos, dist)) = enemies.first() {
        // Prioritize casting a sect-engraved or known technique when usable & in range.
        let known = world.get::<Techniques>(actor).map(|t| t.0.clone()).unwrap_or_default();
        let engraved = world.get_resource::<SectState>().map(|s| s.engraved_art_ids.clone()).unwrap_or_default();
        let mut order: Vec<usize> = (0..known.len()).collect();
        order.sort_by_key(|&i| if engraved.contains(&known[i]) { 0u8 } else { 1u8 });
        for idx in order {
            if idx >= u8::MAX as usize {
                continue;
            }
            let Some(def) = crate::dao_creation::resolve_technique(world, &known[idx]) else {
                continue;
            };
            if def.damage.is_some()
                && def.range >= dist
                && crate::cultivation::technique_usable(world, actor, idx as u8, epos).is_ok()
            {
                if let Some(mut intent) = world.get_mut::<Intent>(actor) {
                    intent.0 = Some(Action::UseTechnique(idx as u8, epos));
                }
                return;
            }
        }
        if dist <= 1 {
            if let Some(mut intent) = world.get_mut::<Intent>(actor) {
                intent.0 = Some(Action::Attack(enemy));
            }
            return;
        }
        if let Some(step) = step_toward(world, actor, pos, epos) {
            if let Some(mut intent) = world.get_mut::<Intent>(actor) {
                intent.0 = Some(Action::Move(step));
            }
            return;
        }
    }

    // 1b. Haul & complete queued Architect Mode blueprints if any exist nearby.
    if let Some((bpos, btile)) = world
        .resource::<SettlementJobBoard>()
        .blueprints
        .iter()
        .copied()
        .min_by_key(|(p, _)| pos.distance_sq(*p))
    {
        if pos.chebyshev(bpos) <= 1 {
            world.resource_mut::<TileMap>().set(bpos, btile);
            world.resource_mut::<SettlementJobBoard>().blueprints.retain(|(p, _)| *p != bpos);
            if let Some(mut intent) = world.get_mut::<Intent>(actor) {
                intent.0 = Some(Action::Wait);
            }
            return;
        }
        if let Some(step) = step_toward(world, actor, pos, bpos) {
            if let Some(mut intent) = world.get_mut::<Intent>(actor) {
                intent.0 = Some(Action::Move(step));
            }
            return;
        }
    }

    // 2. Move toward the matching facility for this disciple's job if far away (> 1 tile).
    let target_facility = colonist.job.facility().and_then(|kind| {
        world
            .resource::<SettlementJobBoard>()
            .facilities
            .iter()
            .filter(|&(_, &k)| k == kind)
            .map(|(p, _)| *p)
            .min_by_key(|p| pos.distance_sq(*p))
    });

    if let Some(goal) = target_facility
        && pos.chebyshev(goal) > 1
        && let Some(step) = step_toward(world, actor, pos, goal)
    {
        if let Some(mut intent) = world.get_mut::<Intent>(actor) {
            intent.0 = Some(Action::Move(step));
        }
        return;
    }

    // 3. Perform the assigned job at the station (or anywhere if no facility required).
    perform_sect_job(world, actor, pos, colonist);
    if let Some(mut intent) = world.get_mut::<Intent>(actor) {
        intent.0 = Some(Action::Wait);
    }
}

fn step_toward(world: &mut World, actor: Entity, from: GridPos, goal: GridPos) -> Option<Direction> {
    let blocked: BTreeSet<GridPos> = {
        let reg = world.resource::<ContentRegistry>().clone();
        let mut q = world.query_filtered::<(Entity, &GridPos, Option<&PlacedFurniture>), (With<BlocksMovement>, Without<Dead>)>();
        q.iter(world)
            .filter(|(e, p, pf)| {
                let is_unlocked_door = pf.is_some_and(|f| {
                    !f.locked
                        && reg
                            .furniture
                            .get(&f.def_id)
                            .is_some_and(|d| d.category == crate::content::FurnitureCategory::Door)
                });
                *e != actor && **p != goal && !is_unlocked_door
            })
            .map(|(_, p, _)| *p)
            .collect()
    };
    let map = world.resource::<TileMap>();
    if let Some(path) = map.find_path(from, goal, |p| blocked.contains(&p))
        && let Some(&next) = path.first()
    {
        return Direction::toward(from, next);
    }
    Direction::toward(from, goal).filter(|d| {
        let next = from.step(*d);
        map.is_walkable(next) && !blocked.contains(&next)
    })
}

fn perform_sect_job(world: &mut World, actor: Entity, pos: GridPos, colonist: ColonistAi) {
    let phase = world
        .resource::<crate::systems::GameTime>()
        .ticks
        .wrapping_add(world.get::<StableId>(actor).map_or(0, |s| s.0));
    let tick_no = {
        let mut st = world.resource_mut::<SectState>();
        st.work_counter = st.work_counter.wrapping_add(1);
        st.work_counter
    };
    match colonist.job {
        SectJob::Cultivate => {
            if let Some(mut qi) = world.get_mut::<Qi>(actor) {
                qi.current = (qi.current + 2).min(qi.max);
            }
            if crate::cultivation::can_progress(world, actor) {
                let near_hall = world
                    .resource::<SettlementJobBoard>()
                    .facilities
                    .iter()
                    .any(|(p, k)| *k == FacilityKind::ScriptureHall && pos.chebyshev(*p) <= 3);
                let stage_req = world
                    .get::<Cultivation>(actor)
                    .and_then(|c| world.resource::<ContentRegistry>().realms.get(&c.realm))
                    .map_or(80, |r| r.progress_per_stage);
                let gain = ((stage_req * (if near_hall { 5 } else { 3 })) / 100).max(if near_hall { 5 } else { 3 });
                crate::cultivation::add_progress(world, actor, gain);
                let promote_to = {
                    let reg = world.resource::<ContentRegistry>();
                    world.get::<Cultivation>(actor).and_then(|c| {
                        let r = reg.realms.get(&c.realm)?;
                        if r.order < 4 && c.stage >= r.last_stage() && c.progress >= r.progress_per_stage {
                            reg.next_realm(&c.realm).map(|nr| (nr.id.clone(), nr.name.clone()))
                        } else {
                            None
                        }
                    })
                };
                if let Some((next_id, next_name)) = promote_to {
                    if let Some(mut c) = world.get_mut::<Cultivation>(actor) {
                        c.realm = next_id;
                        c.stage = 0;
                        c.progress = 0;
                    }
                    crate::cultivation::recompute_stats(world, actor);
                    let dname = world.get::<DisplayName>(actor).map_or_else(|| "A disciple".to_string(), |d| d.0.clone());
                    push_log(world, format!("Sect disciple {dname} breaks through to {next_name}!"));
                }
            }
        }
        SectJob::FarmHerbs => {
            // Find crop near `pos` or plant a wild herb crop when standing on SpiritField.
            let existing = world
                .iter_entities()
                .find(|e| e.contains::<SpiritCrop>() && e.get::<GridPos>().is_some_and(|p| p.chebyshev(pos) <= 1))
                .map(|e| e.id());
            match existing {
                Some(ce) => {
                    let Some(harvested) = world.get_mut::<SpiritCrop>(ce).map(|mut crop| {
                        crop.growth += 15;
                        crop.growth >= crate::crafts::MATURE_CROP_GROWTH
                    }) else {
                        return;
                    };
                    if harvested {
                        if let Ok(ent) = world.get_entity_mut(ce) {
                            ent.despawn();
                        }
                        world.resource_mut::<SectState>().herb_stock += 2;
                    }
                }
                None => {
                    if phase.is_multiple_of(3) || tick_no.is_multiple_of(3) {
                        world.resource_mut::<SectState>().herb_stock += 1;
                    }
                }
            }
        }
        SectJob::RefinePills => {
            let refined = {
                let mut st = world.resource_mut::<SectState>();
                if st.herb_stock >= 2 {
                    st.herb_stock -= 2;
                    st.pill_stock += 1;
                    true
                } else {
                    false
                }
            };
            if refined && tick_no.is_multiple_of(4) {
                let _ = crate::crafts::spawn_crafted_item(world, actor, "minor_healing_pill", 5);
            }
        }
        SectJob::ForgeGear => {
            let mut st = world.resource_mut::<SectState>();
            if st.ore_stock >= 2 {
                st.ore_stock -= 2;
                st.spirit_stones += 8;
                st.prestige += 2;
            } else if phase.is_multiple_of(3) || tick_no.is_multiple_of(3) {
                st.ore_stock += 1;
                st.spirit_stones += 2;
            }
        }
        SectJob::PaintTalismans => {
            let mut st = world.resource_mut::<SectState>();
            if st.spirit_stones >= 1 {
                st.spirit_stones -= 1;
                st.talisman_stock += 1;
            }
        }
        SectJob::MaintainFormation => {
            let mut st = world.resource_mut::<SectState>();
            st.array_integrity = (st.array_integrity + 4).min(100);
        }
        SectJob::Guard => {
            if let Some(mut hp) = world.get_mut::<Health>(actor) {
                hp.current = (hp.current + 1).min(hp.max);
            }
            if phase.is_multiple_of(5) || tick_no.is_multiple_of(5) {
                world.resource_mut::<SectState>().spirit_stones += 1;
            }
        }
        SectJob::Teach => {
            let targets: Vec<Entity> = world
                .iter_entities()
                .filter(|e| {
                    e.id() != actor
                        && !e.contains::<Dead>()
                        && e.get::<ColonistAi>().is_some_and(|c| c.rank < colonist.rank)
                        && e.get::<GridPos>().is_some_and(|p| pos.chebyshev(*p) <= 6)
                })
                .map(|e| e.id())
                .collect();
            for t in targets {
                if crate::cultivation::can_progress(world, t) {
                    crate::cultivation::add_progress(world, t, 4);
                }
                if let Some(mut c) = world.get_mut::<ColonistAi>(t) {
                    c.loyalty = (c.loyalty + 1).min(100);
                }
            }
        }
    }
}

/// Periodic sect governance: promotions, upkeep/loyalty, betrayals, succession, and war sweeps.
pub fn tick_sect(world: &mut World) {
    if !world.resource::<SectState>().founded {
        return;
    }

    // 1. War victory check (every tick): if war active and zero hostile raiders remain alive.
    let war_active = world.resource::<SectState>().war_active;
    if war_active {
        let enemy_fac = world.resource::<SectState>().rival_faction.clone();
        let remaining_raiders = world
            .iter_entities()
            .any(|e| !e.contains::<Dead>() && e.contains::<HostileAi>() && e.get::<Faction>().is_some_and(|f| f.0 == enemy_fac));
        if !remaining_raiders {
            let sect_name = {
                let mut st = world.resource_mut::<SectState>();
                st.war_active = false;
                st.prestige += 15;
                st.spirit_stones += 25;
                st.name.clone()
            };
            world.resource_mut::<SettlementJobBoard>().alert_raid = false;
            let day = (world.resource::<crate::systems::GameTime>().ticks / TICKS_PER_DAY + 1) as u32;
            world.resource_mut::<WorldState>().push_chronicle(
                day,
                "Sect War",
                format!("{sect_name} crushed an invading raid and seized 25 spirit stones!"),
            );
            push_log(world, "The raiding force is broken! Sect prestige swells (+15 prestige, +25 stones).");
        }
    }

    // 2. Realm-based rank promotion & betrayal & succession checks.
    promote_and_check_politics(world);

    // 3. Daily stipend / loyalty adjustment.
    let cur_day = (world.resource::<crate::systems::GameTime>().ticks / TICKS_PER_DAY) as u32;
    let last = world.resource::<SectState>().last_upkeep_day;
    if cur_day > last {
        world.resource_mut::<SectState>().last_upkeep_day = cur_day;
        let members: Vec<Entity> = world
            .iter_entities()
            .filter(|e| !e.contains::<Dead>() && e.contains::<ColonistAi>())
            .map(|e| e.id())
            .collect();
        let paid = {
            let mut st = world.resource_mut::<SectState>();
            if st.pill_stock > 0 {
                st.pill_stock -= 1;
                true
            } else if st.spirit_stones >= members.len() as i32 && !members.is_empty() {
                st.spirit_stones -= members.len() as i32;
                true
            } else {
                false
            }
        };
        for m in members {
            if let Some(mut c) = world.get_mut::<ColonistAi>(m) {
                if paid {
                    c.loyalty = (c.loyalty + 2).min(100);
                } else if c.rank != SectRank::Patriarch {
                    c.loyalty = (c.loyalty - 5).max(0);
                }
            }
        }
    }
}

pub(crate) fn promote_and_check_politics(world: &mut World) {
    let rival_fac = world.resource::<SectState>().rival_faction.clone();
    let patriarch_id = world.resource::<SectState>().patriarch_id;

    let mut betrayers: Vec<(Entity, String)> = Vec::new();
    let mut promotions: Vec<(Entity, String, SectRank)> = Vec::new();
    let mut patriarch_alive = false;

    {
        let reg = world.resource::<ContentRegistry>();
        for e in world.iter_entities() {
            let Some(c) = e.get::<ColonistAi>() else { continue };
            let dead = e.contains::<Dead>();
            if dead {
                continue;
            }
            let sid = e.get::<StableId>().map(|s| s.0);
            if sid == patriarch_id && c.rank == SectRank::Patriarch {
                patriarch_alive = true;
            }
            let name = e.get::<DisplayName>().map_or_else(|| "A disciple".to_string(), |n| n.0.clone());
            if c.rank != SectRank::Patriarch && c.loyalty < 20 {
                betrayers.push((e.id(), name));
                continue;
            }
            if c.rank != SectRank::Patriarch
                && let Some(cult) = e.get::<Cultivation>()
                && let Some(order) = reg.realms.get(&cult.realm).map(|r| r.order)
            {
                let target_rank = match order {
                    4.. => SectRank::Elder,
                    3 => SectRank::CoreDisciple,
                    2 => SectRank::InnerDisciple,
                    _ => SectRank::OuterDisciple,
                };
                if target_rank > c.rank {
                    promotions.push((e.id(), name, target_rank));
                }
            }
        }
    }

    for (e, name, new_rank) in promotions {
        if let Some(mut c) = world.get_mut::<ColonistAi>(e) {
            c.rank = new_rank;
            if new_rank == SectRank::Elder {
                push_log_seen(world, &[e], format!("{name} has ascended to Elder of the sect!"));
            }
        }
    }

    for (e, name) in betrayers {
        world
            .entity_mut(e)
            .remove::<(ColonistAi, Companion)>()
            .insert((Faction(rival_fac.clone()), HostileAi));
        let day = (world.resource::<crate::systems::GameTime>().ticks / TICKS_PER_DAY + 1) as u32;
        world.resource_mut::<WorldState>().push_chronicle(day, "Betrayal", format!("{name} betrayed the sect over bitter grievances!"));
        push_log(world, format!("Treason! {name} tears off the sect robes and joins {rival_fac}!"));
    }

    // Sect Succession: if Patriarch died, promote the highest-ranking loyal survivor!
    if patriarch_id.is_some() && !patriarch_alive {
        let next = world
            .iter_entities()
            .filter(|e| !e.contains::<Dead>())
            .filter_map(|e| {
                let c = e.get::<ColonistAi>()?;
                let sid = e.get::<StableId>()?.0;
                let name = e.get::<DisplayName>().map_or_else(|| "Elder".to_string(), |n| n.0.clone());
                Some((c.rank, c.loyalty, std::cmp::Reverse(sid), e.id(), sid, name))
            })
            .max();
        if let Some((_, _, _, new_ent, new_sid, new_name)) = next {
            if let Some(mut c) = world.get_mut::<ColonistAi>(new_ent) {
                c.rank = SectRank::Patriarch;
                c.loyalty = 100;
            }
            world.resource_mut::<SectState>().patriarch_id = Some(new_sid);
            let sect_name = world.resource::<SectState>().name.clone();
            let day = (world.resource::<crate::systems::GameTime>().ticks / TICKS_PER_DAY + 1) as u32;
            world.resource_mut::<WorldState>().push_chronicle(
                day,
                "Succession",
                format!("{new_name} took the Patriarch's seal of {sect_name}."),
            );
            push_log(world, format!("{new_name} inherits the Patriarch's seal and commands the sect!"));
        }
    }
}

impl Simulation {
    pub fn sect_founded(&self) -> bool {
        self.world().resource::<SectState>().founded
    }

    pub fn is_sect_mode(&self) -> bool {
        self.commander_cursor().is_some()
    }

    pub fn commander_cursor(&self) -> Option<Entity> {
        let cid = self.world().components().component_id::<CommanderCursor>()?;
        self.world()
            .archetypes()
            .iter()
            .filter(|a| a.contains(cid))
            .flat_map(|a| a.entities().iter())
            .next()
            .map(|ae| ae.id())
    }

    /// Living entity currently designated Sect Patriarch (whether piloted or under ColonistAI).
    pub fn patriarch_entity(&self) -> Option<Entity> {
        let pid = self.world().resource::<SectState>().patriarch_id?;
        let sid_comp = self.world().components().component_id::<StableId>()?;
        let dead_comp = self.world().components().component_id::<Dead>();
        for arch in self
            .world()
            .archetypes()
            .iter()
            .filter(|a| a.contains(sid_comp) && dead_comp.is_none_or(|d| !a.contains(d)))
        {
            for ae in arch.entities() {
                let e = ae.id();
                if self.world().get::<StableId>(e).is_some_and(|s| s.0 == pid) {
                    return Some(e);
                }
            }
        }
        None
    }

    /// Found a cultivation sect on the current floor/settlement, converting companions or
    /// welcoming starting outer disciples under `ColonistAi`.
    pub fn found_sect(&mut self, custom_name: Option<String>) -> Result<String, String> {
        self.found_sect_inner(custom_name, true)
    }

    /// Set up a bare-bones frontier wilderness parcel for Sect Mode starts (`config.sect_mode`),
    /// honoring an Overworld tile `(fx, fy)` picked in World Forge (or picking a scenic wild tile).
    pub fn setup_sect_frontier_start(&mut self, picked_xy: Option<(i32, i32)>) {
        use crate::mapgen::WildernessNeighbors;
        use crate::worldgen::OverworldTerrain as T;

        let (gw, gh, (fx, fy), terrain, prov, neighbors) = {
            let ws = self.world_state();
            let (gw, gh) = (ws.grid.width(), ws.grid.height());
            let mut chosen = None;
            if let Some((px, py)) = picked_xy
                && (0..gw).contains(&px)
                && (0..gh).contains(&py)
                && ws.grid.get(px, py).walkable_on_foot()
            {
                chosen = Some((px, py));
            }
            if chosen.is_none() {
                let mut best: Option<(i32, i32, i32)> = None;
                let step = (gw / 24).max(1);
                for y in (2..(gh - 2)).step_by(step as usize) {
                    for x in (2..(gw - 2)).step_by(step as usize) {
                        let t = ws.grid.get(x, y);
                        if !t.walkable_on_foot() {
                            continue;
                        }
                        let min_d = ws
                            .sites
                            .iter()
                            .map(|s| (s.x - x).abs() + (s.y - y).abs())
                            .min()
                            .unwrap_or(50);
                        if min_d < 5 {
                            continue;
                        }
                        let t_bonus = match t {
                            T::SpiritValley => 30,
                            T::BambooForest => 20,
                            T::Hills => 14,
                            T::Plains => 10,
                            _ => 0,
                        };
                        let score = t_bonus + min_d.min(20);
                        if best.is_none_or(|b| score > b.2) {
                            best = Some((x, y, score));
                        }
                    }
                }
                chosen = best.map(|(x, y, _)| (x, y)).or(Some((gw / 2, gh / 2)));
            }
            let (fx, fy) = chosen.unwrap_or((10, 10));
            let is_road = |x: i32, y: i32| ws.grid.get(x, y) == T::Road;
            let is_riv = |x: i32, y: i32| ws.grid.get(x, y).is_water();
            let nb = WildernessNeighbors {
                road_n: is_road(fx, fy - 1),
                road_s: is_road(fx, fy + 1),
                road_e: is_road(fx + 1, fy),
                road_w: is_road(fx - 1, fy),
                river_n: is_riv(fx, fy - 1),
                river_s: is_riv(fx, fy + 1),
                river_e: is_riv(fx + 1, fy),
                river_w: is_riv(fx - 1, fy),
            };
            (gw, gh, (fx, fy), ws.grid.get(fx, fy), ws.grid.province_at(fx, fy), nb)
        };
        let _ = (gw, gh);

        let biome_id = terrain.local_biome(false);
        let params = self
            .content()
            .biomes
            .get(biome_id)
            .map(|b| b.map)
            .unwrap_or_else(|| crate::content::MapParams {
                width: 84,
                height: 54,
                max_rooms: 12,
                room_min_size: 4,
                room_max_size: 8,
                style: Default::default(),
            });
        let parcel_seed = self.seed() ^ ((fx as u64).wrapping_mul(31) ^ (fy as u64).wrapping_mul(997)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut g = crate::mapgen::wilderness_for_terrain(
            &params,
            terrain,
            prov,
            neighbors,
            &mut crate::rng::SimRng::derive(parcel_seed, crate::rng::streams::MAPGEN + 16),
        );
        let (mw, mh) = (g.map.width(), g.map.height());
        let cx = mw / 2;
        let cy = mh / 2;
        // Clear a 7x7 raw camp clearing (zero pre-built buildings).
        for y in (cy - 3).max(1)..=(cy + 3).min(mh - 2) {
            for x in (cx - 3).max(1)..=(cx + 3).min(mw - 2) {
                g.map.set(GridPos::new(x, y), crate::grid::Tile::Floor);
            }
        }
        *self.world_mut().resource_mut::<crate::grid::TileMap>() = g.map;
        self.world_mut().resource_mut::<crate::sim::ActiveBiome>().0 = biome_id.to_string();
        self.world_mut().resource_mut::<crate::sim::ZoneName>().0 =
            format!("Unclaimed {} Frontier [{fx},{fy}]", terrain.label());
        {
            let mut vis = self.world_mut().resource_mut::<crate::systems::PlayerVision>();
            vis.visible = crate::fov::TileSet::new(mw, mh);
            vis.explored = crate::fov::TileSet::new(mw, mh);
        }

        // Despawn ambient village NPCs/furniture from initial settlement spawn.
        let purge: Vec<Entity> = self
            .world()
            .iter_entities()
            .filter(|e| {
                !e.contains::<DirectPlayerControl>()
                    && !e.contains::<Companion>()
                    && (e.contains::<PlacedFurniture>()
                        || (e.contains::<Health>() && !e.contains::<Dead>()))
            })
            .map(|e| e.id())
            .collect();
        for e in purge {
            if self.world().get_entity(e).is_ok() {
                self.world_mut().despawn(e);
            }
        }

        let center = GridPos::new(cx, cy);
        if let Some(p) = self.player() {
            self.world_mut().entity_mut(p).insert(center);
        }

        // Place Founding Banner Stele & modest starter supply chest.
        let stele_pos = GridPos::new(cx, (cy - 2).max(1));
        if self.content().furniture.contains_key("sect_task_stele") {
            let _ = crate::furniture::spawn_furniture(
                self.world_mut(),
                "sect_task_stele",
                Some("pine_wood"),
                stele_pos,
                Some("player_sect"),
                false,
                None,
            );
        }
        let chest_pos = GridPos::new((cx + 2).min(mw - 2), cy);
        if self.content().furniture.contains_key("wooden_chest") {
            let chest = crate::furniture::spawn_furniture(
                self.world_mut(),
                "wooden_chest",
                Some("pine_wood"),
                chest_pos,
                Some("player_sect"),
                false,
                None,
            );
            if let Some(ce) = chest {
                let starter_items = [
                    ("timber_plank", 12),
                    ("cut_stone_block", 12),
                    ("polished_jade_slab", 6),
                    ("meat_bun", 6),
                    ("spirit_stone", 4),
                ];
                let mut inv_ids = Vec::new();
                for (item_id, cnt) in starter_items {
                    if !self.content().items.contains_key(item_id) {
                        continue;
                    }
                    for _ in 0..cnt {
                        if let Ok(ie) = self.spawn_item(item_id, chest_pos) {
                            self.world_mut().entity_mut(ie).remove::<GridPos>();
                            inv_ids.push(ie);
                        }
                    }
                }
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(ce) {
                    inv.items.extend(inv_ids);
                } else {
                    self.world_mut().entity_mut(ce).insert(Inventory { items: inv_ids, capacity: 120.0 });
                }
            }
        }

        // Seed founder inventory with a modest starter building kit too.
        if let Some(p) = self.player() {
            for (item_id, cnt) in [("timber_plank", 8), ("cut_stone_block", 8), ("polished_jade_slab", 4)] {
                if !self.content().items.contains_key(item_id) {
                    continue;
                }
                for _ in 0..cnt {
                    if let Ok(ie) = self.spawn_item(item_id, center) {
                        self.world_mut().entity_mut(ie).remove::<GridPos>();
                        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(p) {
                            inv.items.push(ie);
                        }
                    }
                }
            }
        }

        {
            let mut ws = self.world_mut().resource_mut::<crate::world_sim::WorldState>();
            ws.overworld_pos = Some((fx, fy));
            ws.deeded_cells.insert((fx, fy));
            ws.overland_active = true;
            ws.in_overworld_map = false;
        }
        let _ = self.found_sect_inner(None, false);
        let _ = self.toggle_sect_control();
        self.refresh_vision();
    }

    pub(crate) fn found_sect_inner(&mut self, custom_name: Option<String>, record: bool) -> Result<String, String> {
        if self.sect_founded() {
            return Err(format!("{} is already founded.", self.world().resource::<SectState>().name));
        }
        let founder = self.patriarch_entity().or_else(|| self.player()).ok_or("No founder available.")?;
        let founder_id = self.world().get::<StableId>(founder).ok_or("No founder id.")?.0;
        let founder_pos = self.world().get::<GridPos>(founder).copied().unwrap_or(GridPos::new(2, 2));
        let cur_fac = self.world().get::<Faction>(founder).map_or_else(|| "jianghu".to_string(), |f| f.0.clone());
        let enrolled_pat = self
            .world()
            .get_resource::<crate::sect_politics::SectPoliticsState>()
            .is_some_and(|p| p.enrolled_faction.as_deref() == Some(cur_fac.as_str()) && p.rank == SectRank::Patriarch);
        let faction = if enrolled_pat
            && crate::regional_factions::is_political_faction(&cur_fac)
            && self.world_state().factions.contains_key(&cur_fac)
        {
            cur_fac
        } else {
            "player_sect".to_string()
        };
        self.world_mut().entity_mut(founder).insert(Faction(faction.clone()));
        let clan_name = self.world().resource::<crate::family::ClanState>().name.clone();
        let sect_name = custom_name.unwrap_or_else(|| {
            if clan_name.is_empty() || clan_name == "Wandering Lineage" {
                "Azure Mist Sect".to_string()
            } else {
                format!("{} Sect", clan_name.trim_end_matches(" Clan"))
            }
        });

        self.world_mut().entity_mut(founder).insert(ColonistAi {
            job: SectJob::Cultivate,
            rank: SectRank::Patriarch,
            loyalty: 100,
        });

        // Convert living companions into disciples.
        let comps: Vec<Entity> = self
            .world()
            .iter_entities()
            .filter(|e| !e.contains::<Dead>() && e.get::<Companion>().is_some_and(|c| c.leader == founder_id))
            .map(|e| e.id())
            .collect();
        let mut count = comps.len();
        for (i, c) in comps.into_iter().enumerate() {
            let job = if i == 0 { SectJob::Guard } else { SectJob::FarmHerbs };
            self.world_mut().entity_mut(c).remove::<NeutralAi>().insert((
                Faction(faction.clone()),
                ColonistAi { job, rank: SectRank::InnerDisciple, loyalty: 85 },
            ));
            teach_engraved_arts_to_disciple(self.world_mut(), c);
        }

        // Spawn starter disciples until at least 2 assist the founder.
        let jobs = [SectJob::FarmHerbs, SectJob::Guard, SectJob::RefinePills];
        while count < 2 {
            let spot = self.nearest_free_cell_except(founder_pos, &[]).unwrap_or(founder_pos);
            if let Ok(d) = self.spawn_creature("sect_disciple", spot, false) {
                self.world_mut().entity_mut(d).remove::<NeutralAi>().insert((
                    Faction(faction.clone()),
                    ColonistAi { job: jobs[count % jobs.len()], rank: SectRank::OuterDisciple, loyalty: 78 },
                ));
                teach_engraved_arts_to_disciple(self.world_mut(), d);
            }
            count += 1;
        }

        {
            let mut st = self.world_mut().resource_mut::<SectState>();
            st.founded = true;
            st.name = sect_name.clone();
            st.faction = faction.clone();
            st.spirit_stones = st.spirit_stones.max(85);
            st.herb_stock = st.herb_stock.max(8);
            st.ore_stock = st.ore_stock.max(6);
            st.array_integrity = st.array_integrity.max(50);
            st.prestige += 10;
            st.patriarch_id = Some(founder_id);
        }
        // Register the player's sect on the continental Faction Territory Atlas and stamp its HQ site.
        {
            let mut ws = self.world_mut().resource_mut::<WorldState>();
            ws.factions
                .entry(faction.clone())
                .and_modify(|f| {
                    if faction == "player_sect" {
                        f.name = sect_name.clone();
                    }
                    f.power = f.power.max(58);
                    f.wealth = f.wealth.max(75);
                })
                .or_insert_with(|| crate::world_sim::FactionState {
                    id: faction.clone(),
                    name: sect_name.clone(),
                    goal: crate::content::FactionGoal::SecludedDao,
                    power: 58,
                    wealth: 75,
                    grudges: BTreeMap::new(),
                    wars: BTreeSet::new(),
                });
            if faction == "player_sect" && !ws.grid.is_empty() {
                let (ox, oy) = ws.player_overworld_pos();
                let mut stamped = false;
                if let Some(site) = ws.sites.iter_mut().find(|s| s.x == ox && s.y == oy)
                    && !matches!(site.kind, crate::world_sim::SiteKind::ImperialCapital)
                    && !(matches!(site.kind, crate::world_sim::SiteKind::Sect)
                        && site.faction != "jianghu"
                        && site.faction != "willow_ford"
                        && site.faction != "player_sect")
                {
                    site.kind = crate::world_sim::SiteKind::Sect;
                    site.faction = faction.clone();
                    site.name = sect_name.clone();
                    site.discovered = true;
                    site.prosperity = site.prosperity.max(62);
                    stamped = true;
                }
                if !stamped && ws.sites.iter().all(|s| s.x != ox || s.y != oy) {
                    let sid = ws.sites.len() as u16;
                    ws.sites.push(crate::world_sim::OverworldSite {
                        id: sid,
                        name: sect_name.clone(),
                        kind: crate::world_sim::SiteKind::Sect,
                        faction: faction.clone(),
                        biome_id: "azure_cloud_sect".to_string(),
                        realm_biome: None,
                        x: ox,
                        y: oy,
                        danger: 2,
                        prosperity: 62,
                        cleared: false,
                        active_event: Some("Newly Founded Gate".to_string()),
                        snapshot: None,
                        discovered: true,
                        procedural_tag: Some("player_sect_hq".to_string()),
                        gate_rung_cleared: 0,
                        footprint: Vec::new(),
                    });
                    ws.current_site = sid;
                }
                let size = match ws.grid.width() {
                    ..=100 => crate::worldgen::ContinentSize::Compact,
                    101..=250 => crate::worldgen::ContinentSize::Continental,
                    251..=350 => crate::worldgen::ContinentSize::Grand,
                    _ => crate::worldgen::ContinentSize::Mythic,
                };
                let fac_snap = ws.factions.clone();
                let mut sites_tmp = std::mem::take(&mut ws.sites);
                crate::worldgen::refresh_site_footprints(&mut ws.grid, &mut sites_tmp, Some(&fac_snap), size, None);
                ws.sites = sites_tmp;
            }
        }
        // Seed an initial Spirit Field & Scripture Hall near the mountain gate.
        {
            let field_pos = founder_pos.step(Direction::E);
            let field_ok = self.tile_map().is_walkable(field_pos);
            let mut jb = self.world_mut().resource_mut::<SettlementJobBoard>();
            jb.facilities.entry(founder_pos).or_insert(FacilityKind::ScriptureHall);
            if field_ok {
                jb.facilities.entry(field_pos).or_insert(FacilityKind::SpiritField);
            }
        }
        let _ = ensure_sect_treasury_chest(self.world_mut(), founder_pos);

        let day = (self.world().resource::<crate::systems::GameTime>().ticks / TICKS_PER_DAY + 1) as u32;
        self.world_mut()
            .resource_mut::<WorldState>()
            .push_chronicle(day, "Sect Founded", format!("{sect_name} opened its mountain gates!"));
        push_log(self.world_mut(), format!("You proclaim the founding of {sect_name}! Press F6 to govern your disciples."));
        if record {
            self.push_replay(ReplayCommand::FoundSect);
        }
        Ok(format!("{sect_name} founded!"))
    }

    /// Live effective faction power used by natural border projection (scales `"player_sect"`
    /// borders organically with prestige, disciples, and built facilities).
    pub fn effective_faction_power(&self, fid: &str) -> i32 {
        let base = self.world_state().factions.get(fid).map_or(40, |f| f.power);
        if fid == "player_sect" {
            let st = self.world().resource::<SectState>();
            let facilities = self.world().resource::<SettlementJobBoard>().facilities.len() as i32;
            let disciples = self
                .world()
                .iter_entities()
                .filter(|e| !e.contains::<Dead>() && e.contains::<ColonistAi>())
                .count() as i32;
            return (base + st.prestige / 2 + disciples * 4 + facilities * 5).clamp(25, 220);
        }
        base.max(10)
    }

    /// Charter a road-linked branch outpost / market town for your founded sect on the Overworld.
    pub fn establish_sect_outpost(&mut self, tx: i32, ty: i32) -> Result<String, String> {
        self.establish_sect_outpost_inner(tx, ty, true)
    }

    pub(crate) fn establish_sect_outpost_inner(&mut self, tx: i32, ty: i32, record: bool) -> Result<String, String> {
        if !self.sect_founded() {
            return Err("Found a Sect before chartering branch outposts.".to_string());
        }
        let founder = self.patriarch_entity().or_else(|| self.player()).ok_or("No patriarch available.")?;
        let (pfac, sname) = {
            let st = self.world().resource::<SectState>();
            (st.faction.clone(), st.name.clone())
        };
        let (w, h) = self.world_state().ow_dims();
        if tx <= 2 || ty <= 2 || tx >= w - 3 || ty >= h - 3 {
            return Err("Outpost site is too close to the continental edge.".to_string());
        }
        if !self.world_state().grid.get(tx, ty).walkable_on_foot() {
            return Err("Branch outpost must be placed on walkable land.".to_string());
        }
        if self.world_state().sites.iter().any(|s| (s.x - tx).abs().max((s.y - ty).abs()) < 5) {
            return Err("Too close to an existing settlement (need 5+ tiles clearance).".to_string());
        }
        let nearest_owned = self
            .world_state()
            .sites
            .iter()
            .filter(|s| s.faction == pfac)
            .map(|s| ((s.x - tx).abs().max((s.y - ty).abs()), (s.x, s.y)))
            .min_by_key(|(d, _)| *d);
        let Some((dist, parent_xy)) = nearest_owned else {
            return Err("Your sect has no home site anchored on the Overworld yet.".to_string());
        };
        if dist > 22 {
            return Err("Outpost must be within 22 tiles of an existing sect territory anchor.".to_string());
        }
        // Pay 80c silver OR 4 Sect Spirit Stones.
        let paid_coin = self
            .world_mut()
            .get_mut::<Wallet>(founder)
            .is_some_and(|mut w| w.pay_copper_value(80));
        if !paid_coin {
            let has_stones = self.world().resource::<SectState>().spirit_stones >= 4;
            if !has_stones {
                return Err("Establishing a Branch Outpost costs 80c or 4 Sect Spirit Stones.".to_string());
            }
            self.world_mut().resource_mut::<SectState>().spirit_stones -= 4;
        }
        let day = (self.world().resource::<crate::systems::GameTime>().ticks / TICKS_PER_DAY + 1) as u32;
        let out_name = {
            let mut ws = self.world_mut().resource_mut::<WorldState>();
            let branch_num = ws.sites.iter().filter(|s| s.faction == pfac).count();
            let nm = format!("{sname} Branch #{branch_num}");
            let sid = ws.sites.len() as u16;
            ws.sites.push(crate::world_sim::OverworldSite {
                id: sid,
                name: nm.clone(),
                kind: crate::world_sim::SiteKind::MarketTown,
                faction: pfac.clone(),
                biome_id: "market_town".to_string(),
                realm_biome: None,
                x: tx,
                y: ty,
                danger: 2,
                prosperity: 52,
                cleared: false,
                active_event: Some("Newly Chartered Outpost".to_string()),
                snapshot: None,
                discovered: true,
                procedural_tag: Some("player_sect_outpost".to_string()),
                gate_rung_cleared: 0,
                footprint: Vec::new(),
            });
            let mut sc = crate::worldgen::RoadPathScratch::new(w, h);
            crate::worldgen::carve_overworld_road(&mut ws.grid, parent_xy, (tx, ty), &mut sc);
            if let Some(f) = ws.factions.get_mut(&pfac) {
                f.power += 8;
            }
            ws.push_chronicle(day, "Expansion", format!("{sname} chartered branch outpost {nm} at [{tx},{ty}]!"));
            nm
        };
        if record {
            self.push_replay(ReplayCommand::EstablishSectOutpost { x: tx, y: ty });
        }
        let msg = format!("Chartered {out_name} at [{tx},{ty}] (+8 Faction Power, borders expanded)!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Mid-run Sect founding from protagonist play: requires Foundation Establishment (or Body/Soul Tier 2+),
    /// +15 Jianghu Reputation/Fame or a Crimson Land Deed on unclaimed ground, and 100c (5 spirit stones).
    pub fn found_sect_midrun(&mut self, custom_name: Option<String>) -> Result<String, String> {
        self.found_sect_midrun_inner(custom_name, true)
    }

    pub(crate) fn found_sect_midrun_inner(&mut self, custom_name: Option<String>, record: bool) -> Result<String, String> {
        if self.sect_founded() {
            return Err(format!("{} is already founded.", self.world().resource::<SectState>().name));
        }
        let founder = self.patriarch_entity().or_else(|| self.player()).ok_or("No founder available.")?;
        let realm_order = self
            .world()
            .get::<Cultivation>(founder)
            .and_then(|c| self.content().realms.get(&c.realm))
            .map_or(0, |r| r.order);
        let paths = self.ascension_paths();
        if realm_order < 3 && paths.tixiu.realm.tier() < 2 && paths.soul.soul_tier < 2 {
            return Err("Founding a Sect requires Foundation Establishment (or Body/Soul Tier 2+), train further first.".to_string());
        }
        let (ox, oy) = self.world_state().player_overworld_pos();
        let in_major_hq = self.world_state().sites.iter().any(|s| {
            s.x == ox
                && s.y == oy
                && matches!(s.kind, crate::world_sim::SiteKind::Sect | crate::world_sim::SiteKind::ImperialCapital)
        });
        if in_major_hq {
            return Err("Cannot erect your own mountain gate inside an existing Sect HQ or Imperial Capital.".to_string());
        }
        let has_deed = self.world_state().deeded_cells.contains(&(ox, oy));
        let max_rep = self.reputation().0.values().copied().max().unwrap_or(0);
        let fame = self.tianji().street_fame.abs();
        if !has_deed && max_rep < 15 && fame < 15 {
            return Err("Need +15 Jianghu Reputation/Fame or a Crimson Land Deed on this parcel to found a Sect.".to_string());
        }
        let paid = self
            .world_mut()
            .get_mut::<Wallet>(founder)
            .is_some_and(|mut w| w.pay_copper_value(100));
        if !paid {
            return Err("Need 100c (1 Silver / 5 Spirit Stones) to erect your Sect Mountain Gate & treasury.".to_string());
        }
        let res = self.found_sect_inner(custom_name.clone(), false)?;
        if record {
            self.push_replay(ReplayCommand::FoundSectMidrun { custom_name });
        }
        Ok(res)
    }

    /// Swap control cleanly between `DirectPlayerControl` (protagonist) and
    /// `CommanderCursor` + `ColonistAi` (Sect Mode).
    pub fn toggle_sect_control(&mut self) -> Result<String, String> {
        if !self.sect_founded() {
            let _ = self.found_sect(None)?;
        }
        if let Some(cursor) = self.commander_cursor() {
            // Switch back to Protagonist Mode (`DirectPlayerControl`).
            promote_and_check_politics(self.world_mut());
            let target = self
                .patriarch_entity()
                .or_else(|| {
                    let w = self.world_mut();
                    let mut q = w.query_filtered::<(Entity, &StableId), (With<ColonistAi>, Without<Dead>)>();
                    q.iter(w).min_by_key(|(_, id)| **id).map(|(e, _)| e)
                })
                .ok_or("No living sect member remains to assume control.")?;
            let sid = self.world().get::<StableId>(target).map(|s| s.0);
            {
                let mut st = self.world_mut().resource_mut::<SectState>();
                st.patriarch_id = sid;
                st.embodied_member_id = sid;
            }
            if let Ok(ent) = self.world_mut().get_entity_mut(cursor) {
                ent.despawn();
            }
            self.world_mut().entity_mut(target).insert(DirectPlayerControl);
            self.refresh_vision();
            self.push_replay(ReplayCommand::ToggleSectControl);
            let name = self
                .world()
                .get::<DisplayName>(target)
                .map_or_else(|| "the Patriarch".to_string(), |n| n.0.clone());
            push_log(self.world_mut(), format!("You return to embodied control of {name}."));
            Ok(format!("Protagonist control restored ({name})."))
        } else {
            // Switch into Sect Mode (`CommanderCursor`).
            let controller = {
                let w = self.world_mut();
                let mut q = w.query_filtered::<Entity, With<DirectPlayerControl>>();
                q.iter(w).next()
            }
            .ok_or("No active protagonist to hand to ColonistAI.")?;
            let pos = self.world().get::<GridPos>(controller).copied().unwrap_or(GridPos::new(2, 2));
            let fac = self
                .world()
                .get::<Faction>(controller)
                .map_or_else(|| "jianghu".to_string(), |f| f.0.clone());
            let ctrl_sid = self.world().get::<StableId>(controller).map(|s| s.0);
            self.world_mut().entity_mut(controller).remove::<DirectPlayerControl>();
            if self.world().get::<ColonistAi>(controller).is_none() {
                self.world_mut().entity_mut(controller).insert(ColonistAi {
                    job: SectJob::Cultivate,
                    rank: SectRank::Patriarch,
                    loyalty: 100,
                });
            }
            {
                let mut st = self.world_mut().resource_mut::<SectState>();
                if st.patriarch_id.is_none() {
                    st.patriarch_id = ctrl_sid;
                }
                st.embodied_member_id = None;
            }
            let sid = self.alloc_stable_id_pub();
            self.world_mut().spawn((
                sid,
                pos,
                DisplayName("Sect Commander".to_string()),
                Appearance { glyph: 'X', palette_index: 29, sprite: Some("commander_cursor".to_string()) },
                Faction(fac),
                Energy { current: 100, speed: 120 },
                Intent::default(),
                AutoTravel::default(),
                CommanderCursor,
            ));
            self.refresh_vision();
            self.push_replay(ReplayCommand::ToggleSectControl);
            push_log(self.world_mut(), "Entered Sect Mode: move the Commander Cursor freely; disciples follow the Job Board.");
            Ok("Entered Sect Mode (CommanderCursor active).".to_string())
        }
    }

    pub fn designate_facility(&mut self, pos: GridPos, kind: Option<FacilityKind>) -> Result<String, String> {
        if !self.sect_founded() {
            return Err("Found a sect first (F6).".to_string());
        }
        let (w, h, tile) = {
            let map = self.tile_map();
            if !map.in_bounds(pos) {
                return Err("Facility out of bounds.".to_string());
            }
            (map.width(), map.height(), map.get(pos))
        };
        if pos.x == 0 || pos.y == 0 || pos.x >= w - 1 || pos.y >= h - 1 {
            return Err("Cannot designate facilities on the outer cliff boundary.".to_string());
        }
        if !tile.is_walkable() || tile.is_water() || matches!(tile, Tile::StairsDown | Tile::StairsUp) {
            return Err("Designate flat dry ground inside your sect (not water or stairs).".to_string());
        }
        if let Some(k) = kind {
            let already_same = self
                .world()
                .resource::<SettlementJobBoard>()
                .facilities
                .get(&pos)
                == Some(&k);
            if !already_same {
                let mut paid = false;
                if self.world().resource::<SectState>().spirit_stones >= 3 {
                    self.world_mut().resource_mut::<SectState>().spirit_stones -= 3;
                    paid = true;
                } else if let Some(payer) = self.patriarch_entity().or_else(|| self.player())
                    && let Some(mut wallet) = self.world_mut().get_mut::<Wallet>(payer)
                {
                    paid = wallet.pay_copper_value(60);
                }
                if !paid {
                    return Err(format!("Need 3 Sect Spirit Stones (or 60c) to establish a {}.", k.label()));
                }
            }
        }
        {
            let mut jb = self.world_mut().resource_mut::<SettlementJobBoard>();
            match kind {
                Some(k) => {
                    jb.facilities.insert(pos, k);
                }
                None => {
                    jb.facilities.remove(&pos);
                }
            }
        }
        self.push_replay(ReplayCommand::DesignateFacility { pos, kind });
        Ok(kind.map_or_else(|| "Facility cleared.".to_string(), |k| format!("Designated {} at ({}, {}).", k.label(), pos.x, pos.y)))
    }

    pub fn enqueue_sect_blueprint(&mut self, pos: GridPos, tile: Tile) -> Result<String, String> {
        if !self.sect_founded() {
            return Err("Found a sect first (F6).".to_string());
        }
        if !self.tile_map().in_bounds(pos) {
            return Err("Blueprint out of bounds.".to_string());
        }
        {
            let mut jb = self.world_mut().resource_mut::<SettlementJobBoard>();
            jb.blueprints.retain(|(p, _)| *p != pos);
            jb.blueprints.push((pos, tile));
        }
        Ok(format!("Disciples queued to construct {} at ({}, {}).", tile.label(), pos.x, pos.y))
    }

    pub fn assign_disciple_job(&mut self, disciple_id: u64, job: SectJob) -> Result<String, String> {
        let ent = self
            .world()
            .iter_entities()
            .find(|e| e.get::<StableId>().is_some_and(|s| s.0 == disciple_id) && e.contains::<ColonistAi>())
            .map(|e| e.id())
            .ok_or("No sect disciple with that id.")?;
        self.world_mut()
            .get_mut::<ColonistAi>(ent)
            .ok_or("No sect disciple with that id.")?
            .job = job;
        let name = self.world().get::<DisplayName>(ent).map_or_else(|| "Disciple".to_string(), |n| n.0.clone());
        self.push_replay(ReplayCommand::AssignDiscipleJob { id: disciple_id, job });
        Ok(format!("{name} assigned to {}.", job.label()))
    }

    pub fn recruit_outer_disciple(&mut self) -> Result<String, String> {
        if !self.sect_founded() {
            return Err("Found your sect first (F6).".to_string());
        }
        let cost = 10;
        let stones = self.world().resource::<SectState>().spirit_stones;
        let payer = self.patriarch_entity().or_else(|| self.player());
        let pouch_stones = payer.and_then(|e| self.world().get::<Wallet>(e).map(|w| w.low_stones as i32)).unwrap_or(0);
        if stones + pouch_stones < cost {
            return Err(format!("Need {cost} spirit stones (sect treasury or pouch) to recruit an outer disciple."));
        }
        let anchor = self
            .patriarch_entity()
            .and_then(|p| self.world().get::<GridPos>(p).copied())
            .or_else(|| self.player_pos())
            .unwrap_or(GridPos::new(2, 2));
        let spot = self.nearest_free_cell_except(anchor, &[]).unwrap_or(anchor);
        let faction = self.world().resource::<SectState>().faction.clone();
        let d = self.spawn_creature("sect_disciple", spot, false).map_err(|e| format!("{e}"))?;
        self.world_mut().entity_mut(d).remove::<NeutralAi>().insert((
            Faction(faction),
            ColonistAi { job: SectJob::FarmHerbs, rank: SectRank::OuterDisciple, loyalty: 75 },
        ));
        teach_engraved_arts_to_disciple(self.world_mut(), d);
        let from_sect = stones.min(cost).max(0);
        let from_pouch = (cost - from_sect).max(0) as u32;
        self.world_mut().resource_mut::<SectState>().spirit_stones -= from_sect;
        if from_pouch > 0
            && let Some(pe) = payer
            && let Some(mut w) = self.world_mut().get_mut::<Wallet>(pe)
        {
            w.spend(CurrencyKind::SpiritStone, from_pouch);
        }
        self.push_replay(ReplayCommand::RecruitOuterDisciple);
        let dname = self.world().get::<DisplayName>(d).map_or_else(|| "an outer disciple".to_string(), |n| n.0.clone());
        push_log(self.world_mut(), format!("{dname} joins the sect as an Outer Disciple!"));
        Ok(format!("Recruited {dname}."))
    }

    /// Launch a rival sect / bandit raid wave to test the mountain gate!
    pub fn trigger_sect_war(&mut self) -> Result<String, String> {
        if !self.sect_founded() {
            return Err("Found a sect first.".to_string());
        }
        let anchor = self
            .patriarch_entity()
            .and_then(|p| self.world().get::<GridPos>(p).copied())
            .unwrap_or(GridPos::new(3, 3));
        let mut spots: Vec<GridPos> = self
            .tile_map()
            .iter()
            .filter(|(p, t)| t.is_walkable() && p.chebyshev(anchor) >= 6)
            .map(|(p, _)| p)
            .collect();
        if spots.is_empty() {
            spots = self.tile_map().iter().filter(|(p, t)| t.is_walkable() && *p != anchor).map(|(p, _)| p).collect();
        }
        let rival = self.world().resource::<SectState>().rival_faction.clone();
        let mut spawned = 0;
        for s in spots.into_iter().take(2) {
            if let Ok(r) = self.spawn_creature("jackal_bandit", s, false) {
                self.world_mut().entity_mut(r).insert(Faction(rival.clone()));
                spawned += 1;
            }
        }
        self.world_mut().resource_mut::<SectState>().war_active = spawned > 0;
        self.world_mut().resource_mut::<SettlementJobBoard>().alert_raid = spawned > 0;
        self.push_replay(ReplayCommand::TriggerSectWar);
        push_log(self.world_mut(), "Warning bells toll at the mountain gate, rival raiders storm the sect!");
        Ok(format!("{spawned} raiders spotted on the perimeter!"))
    }

    /// Take direct physical control (`DirectPlayerControl`) of ANY living sect member while
    /// all other disciples keep running `ColonistAi` autonomously.
    pub fn embody_sect_member(&mut self, disciple_sid: u64) -> Result<String, String> {
        self.embody_sect_member_inner(disciple_sid, true)
    }

    pub(crate) fn embody_sect_member_inner(&mut self, disciple_sid: u64, record: bool) -> Result<String, String> {
        if !self.sect_founded() {
            return Err("Found a sect first (F6).".to_string());
        }
        let patriarch_sid = self.world().resource::<SectState>().patriarch_id;
        let target = self
            .world()
            .iter_entities()
            .find(|e| {
                !e.contains::<Dead>()
                    && e.get::<StableId>().is_some_and(|s| s.0 == disciple_sid)
                    && (e.contains::<ColonistAi>()
                        || Some(disciple_sid) == patriarch_sid
                        || e.contains::<DirectPlayerControl>())
            })
            .map(|e| e.id())
            .ok_or("No living sect member matches that id.")?;

        // Hand off previous direct controller back to autonomous ColonistAi.
        let prev_ctrls: Vec<Entity> = self
            .world()
            .iter_entities()
            .filter(|e| e.id() != target && e.contains::<DirectPlayerControl>() && !e.contains::<CommanderCursor>())
            .map(|e| e.id())
            .collect();
        for prev in prev_ctrls {
            self.world_mut().entity_mut(prev).remove::<DirectPlayerControl>();
            if self.world().get::<ColonistAi>(prev).is_none() {
                let rank = if self.world().get::<StableId>(prev).map(|s| s.0) == patriarch_sid {
                    SectRank::Patriarch
                } else {
                    SectRank::InnerDisciple
                };
                self.world_mut().entity_mut(prev).insert(ColonistAi {
                    job: SectJob::Cultivate,
                    rank,
                    loyalty: 95,
                });
            }
        }
        if let Some(cursor) = self.commander_cursor()
            && let Ok(ent) = self.world_mut().get_entity_mut(cursor)
        {
            ent.despawn();
        }
        if self.world().get::<ColonistAi>(target).is_none() {
            self.world_mut().entity_mut(target).insert(ColonistAi {
                job: SectJob::Cultivate,
                rank: SectRank::OuterDisciple,
                loyalty: 85,
            });
        }
        self.world_mut().entity_mut(target).insert(DirectPlayerControl);
        self.world_mut().resource_mut::<SectState>().embodied_member_id = Some(disciple_sid);
        self.refresh_vision();
        if record {
            self.push_replay(ReplayCommand::EmbodySectMember(disciple_sid));
        }
        let dname = self
            .world()
            .get::<DisplayName>(target)
            .map_or_else(|| "Disciple".to_string(), |n| n.0.clone());
        let rank_lbl = self
            .world()
            .get::<ColonistAi>(target)
            .map_or("Member", |c| c.rank.label());
        let msg = format!("You take direct physical control of {dname} ({rank_lbl})!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Return from embodying a sect member straight back to the Sect Commander HUD cursor.
    pub fn return_to_sect_commander(&mut self) -> Result<String, String> {
        if self.is_sect_mode() {
            return Ok("Already in Sect Commander Mode.".to_string());
        }
        self.world_mut().resource_mut::<SectState>().embodied_member_id = None;
        self.toggle_sect_control()
    }

    pub fn sect_overview(&mut self) -> SectOverviewView {
        let state = self.world().resource::<SectState>().clone();
        let in_cursor_mode = self.is_sect_mode();
        let facility_counts = {
            let jb = self.world().resource::<SettlementJobBoard>();
            let mut counts = BTreeMap::new();
            for k in jb.facilities.values() {
                *counts.entry(k.label().to_string()).or_insert(0) += 1;
            }
            counts
        };
        let mut disciples: Vec<DiscipleView> = {
            let w = self.world_mut();
            let mut q = w.query_filtered::<(
                Entity,
                &ColonistAi,
                &StableId,
                Option<&DisplayName>,
                Option<&Cultivation>,
                Option<&Health>,
            ), Without<Dead>>();
            q.iter(w)
                .map(|(entity, c, id, dn, cl, hp)| DiscipleView {
                    id: id.0,
                    entity,
                    name: dn.map_or_else(|| "Disciple".to_string(), |n| n.0.clone()),
                    rank: c.rank.label().to_string(),
                    job: c.job,
                    loyalty: c.loyalty,
                    realm: cl.map_or_else(|| "Mortal".to_string(), |v| v.realm.clone()),
                    hp: hp.map_or((0, 0), |h| (h.current, h.max)),
                })
                .collect()
        };
        disciples.sort_by_key(|d| d.id);
        SectOverviewView { state, in_cursor_mode, facility_counts, disciples }
    }
}
