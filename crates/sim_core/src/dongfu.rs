//! Freeform *Dongfu* ("Build Anywhere") digging & construction, faction land jurisdiction,
//! Crimson Land Deeds, Hermit Illusion Array squatting, Tax Collectors, Ancestral Estates,
//! and *Amazing Cultivation Simulator*-style Five-Element Room Feng Shui.

use crate::components::*;
use crate::content::{ContentRegistry, Element, FormationKind};
use crate::grid::{Direction, GridPos, Tile, TileMap};
use crate::rng::SimRng;
use crate::surfaces::{SurfaceKind, SurfaceMap};
use crate::systems::{GameTime, push_log, push_log_seen};
use crate::world_sim::{SiteKind, WorldState};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FengShuiGrade {
    SupremeGrottoHeaven,
    AuspiciousAbode,
    BalancedChamber,
    BalefulYinLair,
}

impl FengShuiGrade {
    pub fn label(self) -> &'static str {
        match self {
            Self::SupremeGrottoHeaven => "Supreme Grotto-Heaven",
            Self::AuspiciousAbode => "Auspicious Abode",
            Self::BalancedChamber => "Balanced Chamber",
            Self::BalefulYinLair => "Baleful Yin Lair",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FengShuiReport {
    pub enclosed: bool,
    pub room_tiles: usize,
    pub score: i32,
    pub grade: FengShuiGrade,
    pub meditation_pct: i32,
    pub alchemy_bonus: i32,
    pub scorching_wood_clash: bool,
    pub molten_slag_clash: bool,
    pub notes: Vec<String>,
}

/// Faction claiming jurisdiction within Chebyshev distance `<= 6` of an anchored settlement/sect/fortress.
pub fn jurisdiction_at(ws: &WorldState, ox: i32, oy: i32) -> Option<(u16, String, String)> {
    ws.sites
        .iter()
        .filter(|s| {
            s.procedural_tag.is_none()
                && matches!(
                    s.kind,
                    SiteKind::Village
                        | SiteKind::MarketTown
                        | SiteKind::ImperialCapital
                        | SiteKind::Sect
                        | SiteKind::BanditFortress
                )
        })
        .filter_map(|s| {
            let d = (s.x - ox).abs().max((s.y - oy).abs());
            (d <= 6).then_some((d, s.id, s.name.clone(), s.faction.clone()))
        })
        .min_by_key(|(d, id, ..)| (*d, *id))
        .map(|(_, id, name, fac)| (id, name, fac))
}

fn record_dongfu_parcel(ws: &mut WorldState, ox: i32, oy: i32) {
    ws.mark_wilderness_dirty();
    if let Some(entry) = ws.dongfu_parcels.iter_mut().find(|(x, y, _)| *x == ox && *y == oy) {
        entry.2 = entry.2.saturating_add(1);
    } else {
        ws.dongfu_parcels.push((ox, oy, 1));
    }
}

pub fn parcel_build_count(ws: &WorldState, ox: i32, oy: i32) -> u16 {
    ws.dongfu_parcels
        .iter()
        .find(|(x, y, _)| *x == ox && *y == oy)
        .map_or(0, |(_, _, c)| *c)
}

pub fn has_active_illusion_veil(world: &World) -> bool {
    let reg = world.resource::<ContentRegistry>();
    world.iter_entities().any(|e| {
        e.get::<PlacedFormation>().is_some_and(|pf| {
            reg.formations
                .get(&pf.def_id)
                .is_some_and(|d| d.kind == FormationKind::IllusionVeil)
                && (pf.charges > 0 || pf.spirit_stones > 0 || on_vein_near(world, e.get::<GridPos>().copied()))
        })
    })
}

fn on_vein_near(world: &World, pos: Option<GridPos>) -> bool {
    let Some(p) = pos else { return false };
    let surfaces = world.resource::<SurfaceMap>();
    for dy in -2..=2 {
        for dx in -2..=2 {
            if surfaces.get(GridPos::new(p.x + dx, p.y + dy)).is_some_and(|c| c.kind == SurfaceKind::SpiritVein) {
                return true;
            }
        }
    }
    false
}

/// Evaluate Five-Element room enclosure, doorway aspect, spirit veins, and elemental harmony/clashes at `origin`.
pub fn evaluate_feng_shui(world: &World, origin: GridPos) -> FengShuiReport {
    let map = world.resource::<TileMap>();
    let surfaces = world.resource::<SurfaceMap>();
    let mut visited: BTreeSet<GridPos> = BTreeSet::new();
    let mut border_walls: BTreeSet<GridPos> = BTreeSet::new();
    let mut doors: Vec<GridPos> = Vec::new();
    let mut q = VecDeque::new();
    let mut hit_outside = !map.in_bounds(origin) || !map.is_walkable(origin);

    let mut structures: Vec<(GridPos, BuildKind)> = Vec::new();
    let mut corpse_positions: Vec<GridPos> = Vec::new();
    for er in world.iter_entities() {
        if let (Some(p), Some(ps)) = (er.get::<GridPos>(), er.get::<PlacedStructure>()) {
            structures.push((*p, ps.kind));
        }
        if let (Some(p), Some(_)) = (er.get::<GridPos>(), er.get::<Corpse>()) {
            corpse_positions.push(*p);
        }
    }

    if !hit_outside {
        visited.insert(origin);
        q.push_back(origin);
    }
    let (w, h) = (map.width(), map.height());
    while let Some(cur) = q.pop_front() {
        if visited.len() > 120 {
            hit_outside = true;
            break;
        }
        if cur.x == 0 || cur.y == 0 || cur.x == w - 1 || cur.y == h - 1 {
            hit_outside = true;
            break;
        }
        for d in [Direction::N, Direction::E, Direction::S, Direction::W] {
            let next = cur.step(d);
            if !map.in_bounds(next) {
                hit_outside = true;
                break;
            }
            if map.get(next) == Tile::Wall {
                border_walls.insert(next);
                continue;
            }
            // Doors terminate room enclosure so hallways/outdoors don't leak in!
            let is_door = structures
                .iter()
                .any(|(p, k)| *p == next && *k == BuildKind::CaveDoor);
            if is_door {
                if !doors.contains(&next) {
                    doors.push(next);
                }
                continue;
            }
            if visited.insert(next) {
                q.push_back(next);
            }
        }
        if hit_outside {
            break;
        }
    }

    let enclosed = !hit_outside && !visited.is_empty() && !border_walls.is_empty();
    let mut notes = Vec::new();
    let mut score = 0i32;
    let mut scorching_wood_clash = false;
    let mut molten_slag_clash = false;

    if !enclosed {
        if on_vein_near(world, Some(origin)) {
            score += 20;
            notes.push("Open-air Spirit Vein (+20)".to_string());
        } else {
            notes.push("Unenclosed ground — build walls & cave door to gather chamber qi".to_string());
        }
    } else {
        score += 15;
        notes.push(format!("Enclosed Chamber ({} tiles, +15)", visited.len()));

        // Count wall elements around perimeter.
        let mut wall_counts: [i32; 5] = [0; 5]; // Metal, Wood, Water, Fire, Earth
        let idx_of = |e: Element| match e {
            Element::Metal => 0,
            Element::Wood => 1,
            Element::Water => 2,
            Element::Fire => 3,
            Element::Earth => 4,
        };
        for &wp in &border_walls {
            let elem = structures
                .iter()
                .find(|(p, k)| *p == wp && k.is_wall())
                .map_or(Element::Earth, |(_, k)| k.element());
            wall_counts[idx_of(elem)] += 1;
        }
        let dom_elem = [Element::Metal, Element::Wood, Element::Water, Element::Fire, Element::Earth]
            .into_iter()
            .max_by_key(|e| wall_counts[idx_of(*e)])
            .unwrap_or(Element::Earth);

        // Doorway Feng Shui aspect.
        if doors.is_empty() {
            score -= 10;
            notes.push("No Cave Door — stagnant tomb qi (-10)".to_string());
        } else if doors.len() >= 4 {
            score -= 20;
            notes.push("Too many doors scatter chamber qi (-20)".to_string());
        } else {
            let min_y = visited.iter().map(|p| p.y).min().unwrap_or(origin.y);
            let max_y = visited.iter().map(|p| p.y).max().unwrap_or(origin.y);
            if doors.iter().any(|d| d.y >= max_y) {
                score += 15;
                notes.push("South-facing Cave Door draws warm yang qi (+15)".to_string());
            } else if doors.iter().all(|d| d.y <= min_y) {
                score -= 15;
                notes.push("North-only doorway invites biting陰 drafts (-15)".to_string());
            }
        }

        // Interior Spirit Veins, Springs, Corpses & Workshop Stations.
        let has_vein = visited.iter().any(|p| {
            surfaces
                .get(*p)
                .is_some_and(|c| matches!(c.kind, SurfaceKind::SpiritVein | SurfaceKind::SpiritSpring))
        });
        if has_vein {
            score += 35;
            notes.push("Chamber straddles a live Spirit Vein / Spring (+35)".to_string());
        }
        let corpse_count = corpse_positions.iter().filter(|p| visited.contains(p)).count();
        if corpse_count > 0 {
            score -= 30;
            notes.push("Rotting corpses fill chamber with Baleful Yin (-30)".to_string());
        }

        let interior_kinds: Vec<(GridPos, BuildKind)> = structures
            .iter()
            .filter(|(p, k)| !k.is_wall() && *k != BuildKind::CaveDoor && visited.contains(p))
            .copied()
            .collect();
        let has_furnace = interior_kinds.iter().any(|(_, k)| *k == BuildKind::PillFurnace);
        let has_anvil = interior_kinds.iter().any(|(_, k)| *k == BuildKind::ForgeAnvil);
        let has_well = interior_kinds.iter().any(|(_, k)| *k == BuildKind::SpiritWell);
        let has_dais = interior_kinds.iter().any(|(_, k)| *k == BuildKind::MeditationDais);
        let has_plot = interior_kinds.iter().any(|(_, k)| *k == BuildKind::HerbPlot);

        if has_dais {
            score += 12;
            notes.push("Meditation Dais anchors center qi (+12)".to_string());
        }
        if (dom_elem == Element::Earth && (has_furnace || has_anvil))
            || (dom_elem == Element::Wood && (has_plot || has_dais))
            || (dom_elem == Element::Metal && (has_well || has_anvil))
        {
            score += 25;
            notes.push(format!("Five-Element Harmony: {} walls nourish chamber fixtures (+25)", dom_elem.label()));
        }
        if has_well && has_plot {
            score += 15;
            notes.push("Water nourishes Wood Spirit Herbs (+15)".to_string());
        }

        // Clashes!
        if has_furnace && dom_elem == Element::Wood {
            score -= 35;
            scorching_wood_clash = true;
            notes.push("CLASH: Pill Furnace inside Spirit-Wood walls risks fire (-35)!".to_string());
        }
        if has_furnace && dom_elem == Element::Metal {
            score -= 20;
            molten_slag_clash = true;
            notes.push("CLASH: Fire melts Metal walls — scorching slag qi (-20)".to_string());
        }
        if has_furnace && has_well {
            for (fp, fk) in &interior_kinds {
                if *fk == BuildKind::PillFurnace
                    && interior_kinds
                        .iter()
                        .any(|(wp, wk)| *wk == BuildKind::SpiritWell && fp.chebyshev(*wp) <= 2)
                {
                    score -= 20;
                    notes.push("CLASH: Spirit Well adjacent to Pill Furnace quenches flame (-20)".to_string());
                    break;
                }
            }
        }
    }

    let grade = if score >= 60 {
        FengShuiGrade::SupremeGrottoHeaven
    } else if score >= 30 {
        FengShuiGrade::AuspiciousAbode
    } else if score >= -25 {
        FengShuiGrade::BalancedChamber
    } else {
        FengShuiGrade::BalefulYinLair
    };
    let (meditation_pct, alchemy_bonus) = match grade {
        FengShuiGrade::SupremeGrottoHeaven => (45, 25),
        FengShuiGrade::AuspiciousAbode => (25, 12),
        FengShuiGrade::BalancedChamber => (0, 0),
        FengShuiGrade::BalefulYinLair => (-10, -10),
    };

    FengShuiReport {
        enclosed,
        room_tiles: if enclosed { visited.len() } else { 0 },
        score,
        grade,
        meditation_pct,
        alchemy_bonus,
        scorching_wood_clash,
        molten_slag_clash,
        notes,
    }
}

pub fn meditation_feng_shui_bonus(world: &World, pos: GridPos) -> (i32, i32) {
    let report = evaluate_feng_shui(world, pos);
    let dais = world.iter_entities().any(|er| {
        er.get::<PlacedStructure>().is_some_and(|s| s.kind == BuildKind::MeditationDais)
            && er.get::<GridPos>().is_some_and(|p| p.chebyshev(pos) <= 1)
    });
    let speed = report.meditation_pct + if dais { 25 } else { 0 };
    let hd_delta = match report.grade {
        FengShuiGrade::SupremeGrottoHeaven | FengShuiGrade::AuspiciousAbode => -1,
        FengShuiGrade::BalefulYinLair => 2,
        FengShuiGrade::BalancedChamber => 0,
    };
    (speed, hd_delta)
}

pub fn has_built_station_near(world: &World, pos: GridPos, kind: BuildKind) -> bool {
    world.iter_entities().any(|er| {
        er.get::<PlacedStructure>().is_some_and(|s| s.kind == kind)
            && er.get::<GridPos>().is_some_and(|p| p.chebyshev(pos) <= 2)
    })
}

pub fn grant_deed_for_current_parcel(world: &mut World) {
    let (ox, oy) = world.resource::<WorldState>().player_overworld_pos();
    world.resource_mut::<WorldState>().deeded_cells.insert((ox, oy));
}

/// Scheduled tick: territory patrol / tax collectors, illusion-veil charge drain, herb boost & Baleful haunts.
pub fn tick_dongfu(world: &mut World) {
    if world.resource::<WorldState>().in_overworld_map {
        return;
    }
    let tick = world.resource::<GameTime>().ticks;
    if tick == 0 || !tick.is_multiple_of(120) {
        return;
    }

    let Some(player) = world
        .query_filtered::<Entity, With<DirectPlayerControl>>()
        .iter(world)
        .next()
    else {
        return;
    };
    let Some(ppos) = world.get::<GridPos>(player).copied() else { return };

    // 1. SpiritWell accelerates nearby SpiritCrop growth.
    if tick.is_multiple_of(240) {
        let wells: Vec<GridPos> = world
            .iter_entities()
            .filter_map(|e| {
                e.get::<PlacedStructure>()
                    .is_some_and(|s| s.kind == BuildKind::SpiritWell)
                    .then_some(e.get::<GridPos>().copied())
                    .flatten()
            })
            .collect();
        if !wells.is_empty() {
            let crops: Vec<Entity> = world
                .iter_entities()
                .filter_map(|e| {
                    let cp = e.get::<GridPos>()?;
                    e.get::<SpiritCrop>()?;
                    wells.iter().any(|w| w.chebyshev(*cp) <= 3).then_some(e.id())
                })
                .collect();
            for ce in crops {
                if let Some(mut sc) = world.get_mut::<SpiritCrop>(ce) {
                    sc.growth = sc.growth.saturating_add(1).min(crate::crafts::MATURE_CROP_GROWTH);
                }
            }
        }
    }

    // 2. Baleful Yin room haunts!
    let fs = evaluate_feng_shui(world, ppos);
    if fs.grade == FengShuiGrade::BalefulYinLair && tick.is_multiple_of(360) && world.resource_mut::<SimRng>().chance(35) {
        let has_yin = world
            .query_filtered::<&CreatureKind, Without<Dead>>()
            .iter(world)
            .any(|k| k.0 == "moss_jiangshi");
        if !has_yin && let Some(def) = world.resource::<ContentRegistry>().creatures.get("moss_jiangshi").cloned() {
            let sid = {
                let mut n = world.resource_mut::<crate::sim::NextStableId>();
                n.0 += 1;
                StableId(n.0)
            };
            let spot = Direction::ALL
                .iter()
                .map(|d| ppos.step(*d))
                .find(|p| world.resource::<TileMap>().is_walkable(*p))
                .unwrap_or(ppos);
            let ghost = world
                .spawn((
                    (
                        sid,
                        CreatureKind(def.id.clone()),
                        DisplayName("baleful-yin haunt".to_string()),
                        Appearance { glyph: def.glyph, palette_index: def.palette_index.0, sprite: def.sprite.clone() },
                        spot,
                    ),
                    (
                        Energy { current: 0, speed: def.speed },
                        Health { current: def.max_hp, max: def.max_hp },
                        Combat { damage: def.damage, accuracy: def.accuracy, armor: def.armor },
                        Faction("undead".to_string()),
                        Vision { radius: 8 },
                    ),
                    (BlocksMovement, HostileAi, Intent::default(), AutoTravel::default(), Viewshed::default()),
                ))
                .id();
            push_log_seen(world, &[ghost, player], "Foul Baleful Feng Shui gathers dark mist — a Yin corpse-haunt rises in the corner!");
        }
    }

    // 3. Faction Land Jurisdiction Patrol / Illusion-Array squatting check every 360 ticks!
    if !tick.is_multiple_of(360) {
        return;
    }
    let (ox, oy, built, deeded, jur) = {
        let ws = world.resource::<WorldState>();
        let (ox, oy) = ws.player_overworld_pos();
        (ox, oy, parcel_build_count(ws, ox, oy), ws.deeded_cells.contains(&(ox, oy)), jurisdiction_at(ws, ox, oy))
    };
    if built < 3 || deeded {
        return;
    }
    let Some((_, site_name, fac)) = jur else {
        let _ = (ox, oy);
        return;
    };

    if has_active_illusion_veil(world) {
        // Illusion veil absorbs patrol notice and drains 1 charge if present.
        let reg = world.resource::<ContentRegistry>().clone();
        let veil_e = world.iter_entities().find_map(|e| {
            let pf = e.get::<PlacedFormation>()?;
            reg.formations
                .get(&pf.def_id)
                .is_some_and(|d| d.kind == FormationKind::IllusionVeil && pf.charges > 0)
                .then_some(e.id())
        });
        if let Some(ve) = veil_e
            && let Some(mut pf) = world.get_mut::<PlacedFormation>(ve)
        {
            pf.charges -= 1;
        }
        return;
    }

    let collector_present = world
        .query_filtered::<&LandTaxCollector, Without<Dead>>()
        .iter(world)
        .any(|c| !c.paid);
    if collector_present {
        return;
    }

    let spot = Direction::ALL
        .iter()
        .map(|d| GridPos::new(ppos.x + d.delta().0 * 2, ppos.y + d.delta().1 * 2))
        .find(|p| world.resource::<TileMap>().is_walkable(*p))
        .unwrap_or(ppos);
    let def = world
        .resource::<ContentRegistry>()
        .creatures
        .get("sect_disciple")
        .cloned()
        .or_else(|| world.resource::<ContentRegistry>().creatures.values().next().cloned());
    let Some(def) = def else { return };
    let sid = {
        let mut n = world.resource_mut::<crate::sim::NextStableId>();
        n.0 += 1;
        StableId(n.0)
    };
    let patrol = world
        .spawn((
            (
                sid,
                CreatureKind(def.id.clone()),
                DisplayName(format!("{} bailiff", fac.replace('_', " "))),
                Appearance { glyph: def.glyph, palette_index: 29, sprite: def.sprite.clone() },
                spot,
            ),
            (
                Energy { current: 0, speed: def.speed },
                Health { current: def.max_hp, max: def.max_hp },
                Combat { damage: def.damage, accuracy: def.accuracy, armor: def.armor },
                Faction(fac.clone()),
                Vision { radius: 8 },
            ),
            (
                BlocksMovement,
                NeutralAi,
                Home(spot),
                Intent::default(),
                AutoTravel(Some(ppos)),
                Viewshed::default(),
                LandTaxCollector { faction: fac, amount_copper: 60, paid: false },
            ),
        ))
        .id();
    push_log_seen(
        world,
        &[patrol, player],
        format!("A land patrol from {site_name} spots your unlicensed Dongfu and demands 60c land tax (or a Land Deed)!"),
    );
}

impl crate::sim::Simulation {
    pub fn feng_shui_at(&self, pos: GridPos) -> FengShuiReport {
        evaluate_feng_shui(self.world(), pos)
    }

    pub fn current_jurisdiction_label(&self) -> String {
        let ws = self.world_state();
        let (ox, oy) = ws.player_overworld_pos();
        if ws.deeded_cells.contains(&(ox, oy)) {
            return "Private Deeded Estate".to_string();
        }
        match jurisdiction_at(ws, ox, oy) {
            Some((_, name, _)) => format!("Claimed Territory ({name})"),
            None => "Unclaimed Secluded Wilds".to_string(),
        }
    }

    pub fn dig_wall(&mut self, pos: GridPos) -> Result<String, String> {
        if self.in_overworld_map() {
            return Err("Step down onto a local map before excavating cave rock.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        if ppos.chebyshev(pos) > 1 {
            return Err("Step beside a wall tile to carve out your cave-abode.".to_string());
        }
        let (w, h, tile) = {
            let map = self.tile_map();
            if !map.in_bounds(pos) {
                return Err("Out of bounds.".to_string());
            }
            (map.width(), map.height(), map.get(pos))
        };
        if pos.x == 0 || pos.y == 0 || pos.x >= w - 1 || pos.y >= h - 1 {
            return Err("Cannot breach the outer boundary cliffs of the zone.".to_string());
        }
        if tile != Tile::Wall {
            return Err("Choose a rock or wall tile to excavate.".to_string());
        }

        self.world_mut().resource_mut::<TileMap>().set(pos, Tile::Floor);
        let old_walls: Vec<Entity> = self
            .world_mut()
            .query::<(Entity, &GridPos, &PlacedStructure)>()
            .iter(self.world())
            .filter(|(_, p, ps)| **p == pos && ps.kind.is_wall())
            .map(|(e, ..)| e)
            .collect();
        for we in old_walls {
            if self.world().get_entity(we).is_ok() {
                self.world_mut().despawn(we);
            }
        }
        {
            let mut ws = self.world_mut().resource_mut::<WorldState>();
            let (ox, oy) = ws.player_overworld_pos();
            record_dongfu_parcel(&mut ws, ox, oy);
        }
        crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::HeavyImpact, 1);
        crate::cultivation::gain_body_exp(self.world_mut(), player, 3);
        let found_ore = self.world_mut().resource_mut::<SimRng>().chance(20);
        if found_ore {
            let _ = self.spawn_item("spirit_iron_ore", pos);
        }
        self.refresh_vision();
        self.push_replay(crate::save::ReplayCommand::DigWall(pos));
        let msg = if found_ore {
            "You carve open the rock wall and strike a vein of Spirit Iron Ore!".to_string()
        } else {
            "You cleave open the cave wall into a smooth chamber tile.".to_string()
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn construct_dongfu(&mut self, pos: GridPos, kind: BuildKind) -> Result<String, String> {
        if self.in_overworld_map() {
            return Err("Enter a local parcel (>) before building your Dongfu.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        if ppos.chebyshev(pos) > 1 {
            return Err("Stand at or beside the build site.".to_string());
        }
        if kind.is_wall() && pos == ppos {
            return Err("Step off that tile before raising a wall on it.".to_string());
        }
        let (w, h, tile) = {
            let map = self.tile_map();
            if !map.in_bounds(pos) {
                return Err("Out of bounds.".to_string());
            }
            (map.width(), map.height(), map.get(pos))
        };
        if pos.x == 0 || pos.y == 0 || pos.x >= w - 1 || pos.y >= h - 1 {
            return Err("Cannot build over the outer map boundary.".to_string());
        }
        if !tile.is_walkable() {
            return Err("Excavate that wall first before placing structures there.".to_string());
        }
        let cost = kind.cost_copper();
        let paid = self
            .world_mut()
            .get_mut::<Wallet>(player)
            .is_some_and(|mut w| w.pay_copper_value(cost));
        if !paid {
            return Err(format!("Need {cost}c worth of coin/stones to build {}.", kind.label()));
        }

        if kind.is_wall() {
            self.world_mut().resource_mut::<TileMap>().set(pos, Tile::Wall);
        }
        let builder_id = self.world().get::<StableId>(player).map_or(1, |s| s.0);
        let sid = self.next_stable_id();
        self.world_mut().spawn((
            sid,
            pos,
            DisplayName(kind.label().to_string()),
            Appearance {
                glyph: kind.glyph(),
                palette_index: kind.palette_index(),
                sprite: Some(kind.sprite().to_string()),
            },
            PlacedStructure { kind, builder_id },
        ));
        {
            let mut ws = self.world_mut().resource_mut::<WorldState>();
            let (ox, oy) = ws.player_overworld_pos();
            record_dongfu_parcel(&mut ws, ox, oy);
        }
        self.refresh_vision();
        self.push_replay(crate::save::ReplayCommand::ConstructDongfu { pos, kind });
        let msg = format!("Constructed {} ({}) for {cost}c.", kind.label(), kind.element().label());
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn buy_land_deed(&mut self) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let (ox, oy, already) = {
            let ws = self.world_state();
            let (ox, oy) = ws.player_overworld_pos();
            (ox, oy, ws.deeded_cells.contains(&(ox, oy)))
        };
        if already {
            return Err(format!("Parcel [{ox},{oy}] is already registered under your Crimson Land Deed."));
        }
        let paid = self
            .world_mut()
            .get_mut::<Wallet>(player)
            .is_some_and(|mut w| w.pay_copper_value(60));
        if !paid {
            return Err("Need 3 Spirit Stones (60c) to purchase an official Land Deed.".to_string());
        }
        self.world_mut().resource_mut::<WorldState>().deeded_cells.insert((ox, oy));
        self.push_replay(crate::save::ReplayCommand::BuyLandDeed);
        let msg = format!("You seal an official Crimson Land Deed claiming Dongfu parcel [{ox},{oy}] legally!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn pay_land_tax(&mut self, collector: Entity) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let tc = self
            .world()
            .get::<LandTaxCollector>(collector)
            .cloned()
            .ok_or("That person is not collecting land tax.")?;
        if tc.paid {
            return Err("You have already paid this patrol.".to_string());
        }
        let paid = self
            .world_mut()
            .get_mut::<Wallet>(player)
            .is_some_and(|mut w| w.pay_copper_value(tc.amount_copper));
        if !paid {
            return Err(format!("Need {}c to settle the land tax.", tc.amount_copper));
        }
        let csid = self.world().get::<StableId>(collector).map_or(0, |s| s.0);
        if let Some(mut comp) = self.world_mut().get_mut::<LandTaxCollector>(collector) {
            comp.paid = true;
        }
        crate::social::add_reputation(self.world_mut(), &tc.faction, 2);
        self.push_replay(crate::save::ReplayCommand::PayLandTax(csid));
        let msg = format!("You pay {}c land tax; the {} bailiff nods and leaves your walls undisturbed.", tc.amount_copper, tc.faction.replace('_', " "));
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
