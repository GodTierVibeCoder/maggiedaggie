//! Freeform *Dongfu* ("Build Anywhere") digging & construction, faction land jurisdiction,
//! Crimson Land Deeds, Hermit Illusion Array squatting, Tax Collectors, Ancestral Estates,
//! and *Amazing Cultivation Simulator*-style Five-Element Room Feng Shui.

use crate::components::*;
use crate::content::{ContentRegistry, Element, FormationKind, FurnitureCategory};
use crate::grid::{Direction, GridPos, Tile, TileMap};
use crate::rng::SimRng;
use crate::surfaces::{SurfaceKind, SurfaceMap};
use crate::systems::{GameTime, push_log, push_log_seen};
use crate::world_sim::{SiteKind, WorldState};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RoomRole {
    #[default]
    Unassigned,
    Bedroom,
    Bathhouse,
    Smithy,
    AlchemyChamber,
    CarpentryWorkshop,
    ScriptureLibrary,
    TeaParlor,
    Treasury,
    AncestralShrine,
    SpiritGreenhouse,
}

impl RoomRole {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unassigned => "Chamber",
            Self::Bedroom => "Bedchamber",
            Self::Bathhouse => "Bathhouse",
            Self::Smithy => "Smithy",
            Self::AlchemyChamber => "Alchemy Hall",
            Self::CarpentryWorkshop => "Workshop",
            Self::ScriptureLibrary => "Scripture Hall",
            Self::TeaParlor => "Tea Parlor",
            Self::Treasury => "Treasury Vault",
            Self::AncestralShrine => "Ancestral Shrine",
            Self::SpiritGreenhouse => "Spirit Conservatory",
        }
    }
}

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

    pub fn short_label(self) -> &'static str {
        match self {
            Self::SupremeGrottoHeaven => "Supreme",
            Self::AuspiciousAbode => "Auspicious",
            Self::BalancedChamber => "Balanced",
            Self::BalefulYinLair => "Baleful",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FengShuiReport {
    pub enclosed: bool,
    pub room_tiles: usize,
    pub score: i32,
    pub grade: FengShuiGrade,
    pub room_role: RoomRole,
    pub meditation_pct: i32,
    pub alchemy_bonus: i32,
    pub scorching_wood_clash: bool,
    pub molten_slag_clash: bool,
    pub element_clash: bool,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FengShuiRoomView {
    pub cells: Vec<GridPos>,
    pub center: GridPos,
    pub report: FengShuiReport,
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

/// Evaluate Five-Element room enclosure, doorway aspect, spirit veins, furniture, and elemental harmony/clashes at `origin`.
pub fn evaluate_feng_shui(world: &World, origin: GridPos) -> FengShuiReport {
    evaluate_feng_shui_with_cells(world, origin).0
}

pub fn evaluate_feng_shui_with_cells(world: &World, origin: GridPos) -> (FengShuiReport, Vec<GridPos>) {
    let map = world.resource::<TileMap>();
    let surfaces = world.resource::<SurfaceMap>();
    let reg = world.resource::<ContentRegistry>();
    let mut visited: BTreeSet<GridPos> = BTreeSet::new();
    let mut border_walls: BTreeSet<GridPos> = BTreeSet::new();
    let mut doors: Vec<GridPos> = Vec::new();
    let mut q = VecDeque::new();
    let mut hit_outside = !map.in_bounds(origin) || !map.is_walkable(origin);

    let mut structures: Vec<(GridPos, BuildKind)> = Vec::new();
    let mut furniture: Vec<(GridPos, PlacedFurniture)> = Vec::new();
    let mut corpse_positions: Vec<GridPos> = Vec::new();
    for er in world.iter_entities() {
        if let (Some(p), Some(ps)) = (er.get::<GridPos>(), er.get::<PlacedStructure>()) {
            structures.push((*p, ps.kind));
        }
        if let (Some(p), Some(pf)) = (er.get::<GridPos>(), er.get::<PlacedFurniture>())
            && !pf.concealed
        {
            furniture.push((*p, pf.clone()));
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
        if visited.len() > 160 {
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
            let next_tile = map.get(next);
            if !next_tile.is_walkable() {
                border_walls.insert(next);
                continue;
            }
            // Doors (CaveDoor structures or Door-category furniture) terminate room enclosure.
            let is_struct_door = structures
                .iter()
                .any(|(p, k)| *p == next && *k == BuildKind::CaveDoor);
            let is_furn_door = furniture.iter().any(|(p, pf)| {
                *p == next
                    && reg
                        .furniture
                        .get(&pf.def_id)
                        .is_some_and(|d| d.category == FurnitureCategory::Door)
            });
            if is_struct_door || is_furn_door {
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
    let mut element_clash = false;
    let mut room_role = RoomRole::Unassigned;

    if !enclosed {
        if on_vein_near(world, Some(origin)) {
            score += 20;
            notes.push("Open-air Spirit Vein (+20)".to_string());
        } else {
            notes.push("Unenclosed ground, build walls & doors to gather chamber qi".to_string());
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
            notes.push("No Door, stagnant tomb qi (-10)".to_string());
        } else if doors.len() >= 4 {
            score -= 20;
            notes.push("Too many doors scatter chamber qi (-20)".to_string());
        } else {
            let min_y = visited.iter().map(|p| p.y).min().unwrap_or(origin.y);
            let max_y = visited.iter().map(|p| p.y).max().unwrap_or(origin.y);
            if doors.iter().any(|d| d.y >= max_y) {
                score += 15;
                notes.push("South-facing Door draws warm yang qi (+15)".to_string());
            } else if doors.iter().all(|d| d.y <= min_y) {
                score -= 15;
                notes.push("North-only doorway invites biting yin drafts (-15)".to_string());
            }
        }

        // Architectural floor & spring bonuses.
        let jade_tiles = visited.iter().filter(|p| map.get(**p) == Tile::JadeFloor).count() as i32;
        if jade_tiles > 0 {
            let b = (jade_tiles * 2).min(12);
            score += b;
            notes.push(format!("Spirit Jade flooring calms qi (+{b})"));
        }
        if visited.iter().any(|p| map.get(*p) == Tile::HotSpring) {
            score += 8;
            notes.push("Geothermal Hot Spring enriches water/yang harmony (+8)".to_string());
            room_role = RoomRole::Bathhouse;
        }
        if visited.iter().any(|p| map.get(*p) == Tile::LotusPond) {
            score += 6;
            notes.push("Lotus Pond serenity balances yin-yang qi (+6)".to_string());
        }
        if visited.iter().any(|p| map.get(*p) == Tile::SpiritPaddy) {
            score += 5;
            notes.push("Spirit Paddy nourishes living wood qi (+5)".to_string());
        }

        // Interior Spirit Veins, Springs, Corpses & Workshop Structures.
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

        // Clashes on Dongfu structures!
        if has_furnace && dom_elem == Element::Wood {
            score -= 35;
            scorching_wood_clash = true;
            notes.push("CLASH: Pill Furnace inside Spirit-Wood walls risks fire (-35)!".to_string());
        }
        if has_furnace && dom_elem == Element::Metal {
            score -= 20;
            molten_slag_clash = true;
            notes.push("CLASH: Fire melts Metal walls, scorching slag qi (-20)".to_string());
        }
        if has_furnace && has_well {
            for (fp, fk) in &interior_kinds {
                if *fk == BuildKind::PillFurnace
                    && interior_kinds
                        .iter()
                        .any(|(wp, wk)| *wk == BuildKind::SpiritWell && fp.chebyshev(*wp) <= 2)
                {
                    score -= 20;
                    element_clash = true;
                    notes.push("CLASH: Spirit Well adjacent to Pill Furnace quenches flame (-20)".to_string());
                    break;
                }
            }
        }

        // V4.4 PlacedFurniture contributions, Five-Element furniture clashes, and RoomRole classification.
        let interior_furn: Vec<(GridPos, &PlacedFurniture)> = furniture
            .iter()
            .filter(|(p, pf)| {
                visited.contains(p)
                    && reg
                        .furniture
                        .get(&pf.def_id)
                        .is_some_and(|d| d.category != FurnitureCategory::Door)
            })
            .map(|(p, pf)| (*p, pf))
            .collect();

        let mut furn_elems: Vec<(Element, GridPos, String, String)> = Vec::new();
        let mut furn_bonus_sum = 0i32;
        let mut role_rank = 0u8;
        for (fp, pf) in &interior_furn {
            if let Some(fdef) = reg.furniture.get(&pf.def_id) {
                let mat_fs = reg.materials.get(&pf.material).map_or(0, |m| m.feng_shui_bonus);
                furn_bonus_sum += fdef.feng_shui_score + mat_fs;
                if let Some(elem) = fdef.element.or_else(|| reg.materials.get(&pf.material).and_then(|m| m.element)) {
                    let fname = fdef.name.clone();
                    furn_elems.push((elem, *fp, fname, pf.def_id.clone()));
                }
                let (cand_role, cand_rank) = match pf.def_id.as_str() {
                    "medicinal_bath_tub" => (RoomRole::Bathhouse, 10),
                    "alchemy_tripod" | "herb_drying_rack" => (RoomRole::AlchemyChamber, 9),
                    "smelting_furnace" | "smithing_anvil" => (RoomRole::Smithy, 8),
                    "sawhorse_bench" | "carpentry_bench" | "stonecutter_table" => (RoomRole::CarpentryWorkshop, 7),
                    "dao_bookshelf" | "inscription_desk" => (RoomRole::ScriptureLibrary, 6),
                    "ancestral_altar" => (RoomRole::AncestralShrine, 5),
                    "iron_vault_chest" | "relic_pedestal" => (RoomRole::Treasury, 4),
                    "tea_table" | "cooking_hearth" | "wine_brewing_vat" => (RoomRole::TeaParlor, 3),
                    "straw_bed" | "carved_bed" | "heated_kang_bed" | "jade_meditation_bed" => (RoomRole::Bedroom, 2),
                    "spirit_bonsai" => (RoomRole::SpiritGreenhouse, 1),
                    _ => (RoomRole::Unassigned, 0),
                };
                if cand_rank > role_rank {
                    role_rank = cand_rank;
                    room_role = cand_role;
                }
            }
        }
        if furn_bonus_sum != 0 {
            score += furn_bonus_sum;
            notes.push(format!("Furnishings & material aura ({furn_bonus_sum:+})"));
        }

        // Five-Element overcoming clashes & generative harmony between interior furniture pieces!
        let mut harmony_pts = 0i32;
        let mut clash_pts = 0i32;
        for i in 0..furn_elems.len() {
            for j in (i + 1)..furn_elems.len() {
                let (e1, p1, ref n1, ref id1) = furn_elems[i];
                let (e2, p2, ref n2, ref id2) = furn_elems[j];
                if p1.chebyshev(p2) > 4 {
                    continue;
                }
                let is_smithy_pair = matches!(
                    (id1.as_str(), id2.as_str()),
                    ("smelting_furnace", "smithing_anvil" | "weapon_rack" | "iron_vault_chest")
                        | ("smithing_anvil" | "weapon_rack" | "iron_vault_chest", "smelting_furnace")
                );
                let generates = matches!(
                    (e1, e2),
                    (Element::Wood, Element::Fire)
                        | (Element::Fire, Element::Earth)
                        | (Element::Earth, Element::Metal)
                        | (Element::Metal, Element::Water)
                        | (Element::Water, Element::Wood)
                        | (Element::Fire, Element::Wood)
                        | (Element::Earth, Element::Fire)
                        | (Element::Metal, Element::Earth)
                        | (Element::Water, Element::Metal)
                        | (Element::Wood, Element::Water)
                );
                let clashes = !is_smithy_pair
                    && matches!(
                        (e1, e2),
                        (Element::Water, Element::Fire)
                            | (Element::Fire, Element::Water)
                            | (Element::Fire, Element::Metal)
                            | (Element::Metal, Element::Fire)
                            | (Element::Metal, Element::Wood)
                            | (Element::Wood, Element::Metal)
                    );
                if generates && harmony_pts < 12 {
                    harmony_pts += 6;
                } else if clashes {
                    clash_pts += 12;
                    element_clash = true;
                    notes.push(format!("CLASH: {n1} ({}) opposes {n2} ({}) (-12)", e1.label(), e2.label()));
                }
            }
        }
        if harmony_pts > 0 {
            score += harmony_pts;
            notes.push(format!("Furniture Five-Element Generation (+{harmony_pts})"));
        }
        if clash_pts > 0 {
            score -= clash_pts;
        }

        if room_role == RoomRole::Unassigned {
            if has_furnace {
                room_role = RoomRole::AlchemyChamber;
            } else if has_anvil {
                room_role = RoomRole::Smithy;
            } else if has_plot {
                room_role = RoomRole::SpiritGreenhouse;
            } else if has_dais {
                room_role = RoomRole::Bedroom;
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
    let role_med = match room_role {
        RoomRole::Bedroom | RoomRole::Bathhouse => 8,
        RoomRole::ScriptureLibrary | RoomRole::AncestralShrine => 10,
        _ => 0,
    };
    let (mut meditation_pct, alchemy_bonus) = match grade {
        FengShuiGrade::SupremeGrottoHeaven => (45, 25),
        FengShuiGrade::AuspiciousAbode => (25, 12),
        FengShuiGrade::BalancedChamber => (0, 0),
        FengShuiGrade::BalefulYinLair => (-10, -10),
    };
    meditation_pct += role_med;

    let cells: Vec<GridPos> = visited.into_iter().collect();
    (
        FengShuiReport {
            enclosed,
            room_tiles: if enclosed { cells.len() } else { 0 },
            score,
            grade,
            room_role,
            meditation_pct,
            alchemy_bonus,
            scorching_wood_clash,
            molten_slag_clash,
            element_clash,
            notes,
        },
        cells,
    )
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
    // Scheduled tick step (every 120 ticks handles wells/haunts/land tax above; return early for off-cadence exposure-only ticks).
    let tick = world.resource::<GameTime>().ticks;
    if tick == 0 || !tick.is_multiple_of(20) {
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

    // Chronic Feng Shui exposure ticks (every 20 ticks) for player & any meditating actors.
    if tick.is_multiple_of(20) {
        tick_feng_shui_exposure(world, player, world.get::<Meditating>(player).is_some());
    }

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
        if tick.is_multiple_of(120) {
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
            push_log_seen(world, &[ghost, player], "Foul Baleful Feng Shui gathers dark mist, a Yin corpse-haunt rises in the corner!");
        }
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
        let sect_mode = self.is_sect_mode();
        let player = self
            .player()
            .or_else(|| self.patriarch_entity())
            .ok_or("No active protagonist.")?;
        let ppos = self.world().get::<GridPos>(player).copied().ok_or("Nowhere to stand.")?;
        if !sect_mode && ppos.chebyshev(pos) > 1 {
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
        if !matches!(tile, Tile::Wall | Tile::Window) {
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
        let sect_mode = self.is_sect_mode();
        let player = self
            .player()
            .or_else(|| self.patriarch_entity())
            .ok_or("No active protagonist.")?;
        let ppos = self.world().get::<GridPos>(player).copied().ok_or("Nowhere to stand.")?;
        if !sect_mode && ppos.chebyshev(pos) > 1 {
            return Err("Stand at or beside the build site.".to_string());
        }
        if kind.is_wall() && pos == ppos && !sect_mode {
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
        if matches!(tile, Tile::StairsDown | Tile::StairsUp) {
            return Err("Cannot build over stairs or map transitions.".to_string());
        }
        if !tile.is_walkable() || tile.is_water() {
            return Err("Excavate that wall or cross to dry ground before placing structures there.".to_string());
        }
        let occupied = self.world().iter_entities().any(|e| {
            e.get::<GridPos>() == Some(&pos)
                && (e.contains::<PlacedStructure>()
                    || e.contains::<PlacedFurniture>()
                    || e.contains::<HarvestableNode>()
                    || (!e.contains::<Dead>() && e.contains::<Health>() && pos != ppos))
        });
        if occupied {
            return Err("That tile already holds a structure, furniture, obstacle, or creature.".to_string());
        }
        let (mat_opts, mat_label) = kind.required_materials();
        let chosen_mat = mat_opts
            .iter()
            .find(|id| crate::crafts::count_inventory_item(self.world(), player, id) >= 1)
            .copied();
        let cost = kind.cost_copper();
        if sect_mode && chosen_mat.is_none() {
            let stone_cost = ((cost / 20).max(1)) as i32;
            let mut st = self.world_mut().resource_mut::<crate::sect::SectState>();
            if st.spirit_stones < stone_cost {
                return Err(format!("Sect Treasury needs {stone_cost} Spirit Stones (or {mat_label}) to build {}.", kind.label()));
            }
            st.spirit_stones -= stone_cost;
        } else {
            let mat = chosen_mat
                .ok_or_else(|| format!("Building {} requires {mat_label} in your pack.", kind.label()))?;
            let paid = self
                .world_mut()
                .get_mut::<Wallet>(player)
                .is_some_and(|mut w| w.pay_copper_value(cost));
            if !paid {
                return Err(format!("Need {cost}c worth of coin/stones (plus {mat_label}) to build {}.", kind.label()));
            }
            crate::crafts::consume_inventory_items(self.world_mut(), player, mat, 1);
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
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_ARCHITECT_OR_KIT);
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

    /// Scan all explored enclosed rooms on the current local map for the `Shift+F` Feng Shui overlay.
    pub fn inspect_feng_shui_rooms(&self) -> Vec<FengShuiRoomView> {
        if self.in_overworld_map() {
            return Vec::new();
        }
        let map = self.world().resource::<TileMap>();
        let explored = self.world().resource::<crate::systems::PlayerVision>();
        let reg = self.world().resource::<ContentRegistry>();
        let door_cells: BTreeSet<GridPos> = self
            .world()
            .iter_entities()
            .filter_map(|e| {
                let p = e.get::<GridPos>()?;
                let is_sdoor = e.get::<PlacedStructure>().is_some_and(|s| s.kind == BuildKind::CaveDoor);
                let is_fdoor = e
                    .get::<PlacedFurniture>()
                    .is_some_and(|pf| reg.furniture.get(&pf.def_id).is_some_and(|d| d.category == FurnitureCategory::Door));
                (is_sdoor || is_fdoor).then_some(*p)
            })
            .collect();
        let (w, h) = (map.width(), map.height());
        let mut seen: BTreeSet<GridPos> = BTreeSet::new();
        let mut rooms = Vec::new();
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let p = GridPos::new(x, y);
                if seen.contains(&p) || door_cells.contains(&p) || !map.is_walkable(p) || !explored.explored.contains(p) {
                    continue;
                }
                let (report, cells) = evaluate_feng_shui_with_cells(self.world(), p);
                if report.enclosed && cells.len() >= 4 {
                    for &c in &cells {
                        seen.insert(c);
                    }
                    let sx: i32 = cells.iter().map(|c| c.x).sum();
                    let sy: i32 = cells.iter().map(|c| c.y).sum();
                    let n = cells.len() as i32;
                    let avg = GridPos::new(sx / n, sy / n);
                    let center = *cells.iter().min_by_key(|c| c.distance_sq(avg)).unwrap_or(&cells[0]);
                    rooms.push(FengShuiRoomView { cells, center, report });
                } else {
                    for &c in &cells {
                        seen.insert(c);
                    }
                }
            }
        }
        rooms.sort_by_key(|r| (r.center.y, r.center.x));
        rooms
    }

    /// Architect Mode (`F9` / `Dongfu` menu): pave refined floor planks/stone/jade or span a bridge across water.
    pub fn lay_architect_floor(&mut self, pos: GridPos, tile: Tile) -> Result<String, String> {
        self.lay_architect_floor_inner(pos, tile, true)
    }

    pub(crate) fn lay_architect_floor_inner(&mut self, pos: GridPos, tile: Tile, record: bool) -> Result<String, String> {
        if self.in_overworld_map() {
            return Err("Step onto a local parcel before laying floors.".to_string());
        }
        let sect_mode = self.is_sect_mode();
        let player = self
            .player()
            .or_else(|| self.patriarch_entity())
            .ok_or("No active protagonist.")?;
        let ppos = self.world().get::<GridPos>(player).copied().ok_or("Nowhere to stand.")?;
        if !sect_mode && ppos.chebyshev(pos) > 2 {
            return Err("Stand within 2 tiles of the floor site.".to_string());
        }
        let cur = self.tile_map().get(pos);
        if matches!(cur, Tile::StairsDown | Tile::StairsUp) {
            return Err("Cannot pave over stairs or map transitions.".to_string());
        }
        if cur == tile {
            return Err(format!("This spot already has {}.", tile.label()));
        }
        let (req_item, req_count) = match tile {
            Tile::WoodFloor => {
                if !cur.is_walkable() || cur.is_water() {
                    return Err("Wood floors require dry walkable ground.".to_string());
                }
                ("timber_plank", 1u32)
            }
            Tile::PavedRoad => {
                if !cur.is_walkable() || cur.is_water() {
                    return Err("Flagstone paving requires dry walkable ground.".to_string());
                }
                ("cut_stone_block", 1u32)
            }
            Tile::JadeFloor => {
                if !cur.is_walkable() || cur.is_water() {
                    return Err("Spirit Jade tiling requires dry walkable ground.".to_string());
                }
                ("polished_jade_slab", 1u32)
            }
            Tile::StoneSteps => {
                if !cur.is_walkable() || cur.is_water() {
                    return Err("Stone steps require dry walkable ground.".to_string());
                }
                ("cut_stone_block", 1u32)
            }
            Tile::TimberFence => {
                if !cur.is_walkable() || cur.is_water() {
                    return Err("Timber fences require dry walkable ground.".to_string());
                }
                ("timber_plank", 1u32)
            }
            Tile::Bridge => {
                if !cur.is_water() {
                    return Err("Bridges must span Canal or River water tiles.".to_string());
                }
                ("timber_plank", 2u32)
            }
            _ => return Err("Unsupported Architect floor material.".to_string()),
        };
        if crate::crafts::count_inventory_item(self.world(), player, req_item) >= req_count {
            crate::crafts::consume_inventory_items(self.world_mut(), player, req_item, req_count);
        } else if sect_mode {
            let stone_cost = if tile == Tile::JadeFloor { 2 } else { 1 };
            let mut st = self.world_mut().resource_mut::<crate::sect::SectState>();
            if st.spirit_stones < stone_cost {
                return Err(format!("Sect Treasury needs {stone_cost} Spirit Stone(s) for {}.", tile.label()));
            }
            st.spirit_stones -= stone_cost;
        } else {
            let iname = self.content().items.get(req_item).map_or(req_item, |d| d.name.as_str()).to_string();
            return Err(format!("Architect build needs {}x {iname}.", req_count));
        }
        self.world_mut().resource_mut::<TileMap>().set(pos, tile);
        {
            let mut ws = self.world_mut().resource_mut::<WorldState>();
            let (ox, oy) = ws.player_overworld_pos();
            record_dongfu_parcel(&mut ws, ox, oy);
        }
        self.refresh_vision();
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_ARCHITECT_OR_KIT);
        if record {
            self.push_replay(crate::save::ReplayCommand::ArchitectFloor { pos, tile });
        }
        let msg = format!("Architect crew lays {} at ({}, {}).", tile.label(), pos.x, pos.y);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Architect Mode: raise an enclosure Wall (`cut_stone_block`/`timber_plank`) or Lattice Window (`timber_plank`).
    pub fn build_architect_wall(&mut self, pos: GridPos, is_window: bool) -> Result<String, String> {
        self.build_architect_wall_inner(pos, is_window, true)
    }

    pub(crate) fn build_architect_wall_inner(&mut self, pos: GridPos, is_window: bool, record: bool) -> Result<String, String> {
        if self.in_overworld_map() {
            return Err("Step onto a local parcel before raising walls.".to_string());
        }
        let sect_mode = self.is_sect_mode();
        let player = self
            .player()
            .or_else(|| self.patriarch_entity())
            .ok_or("No active protagonist.")?;
        let ppos = self.world().get::<GridPos>(player).copied().ok_or("Nowhere to stand.")?;
        if !sect_mode && (ppos.chebyshev(pos) > 2 || pos == ppos) {
            return Err("Choose an adjacent empty tile (not your own feet).".to_string());
        }
        {
            let map = self.tile_map();
            if !map.in_bounds(pos) || pos.x == 0 || pos.y == 0 || pos.x == map.width() - 1 || pos.y == map.height() - 1 {
                return Err("Cannot build on border cliffs.".to_string());
            }
            let cur = map.get(pos);
            if !map.is_walkable(pos) || cur.is_water() || matches!(cur, Tile::StairsDown | Tile::StairsUp) {
                return Err("Walls & windows require dry walkable tiles (not water or stairs).".to_string());
            }
        }
        let blocked = self.world().iter_entities().any(|e| {
            e.get::<GridPos>() == Some(&pos)
                && (e.contains::<PlacedStructure>()
                    || e.contains::<PlacedFurniture>()
                    || e.contains::<HarvestableNode>()
                    || (!e.contains::<Dead>() && e.contains::<Health>()))
        });
        if blocked {
            return Err("Clear creatures, furniture, and structures from that tile before raising a wall.".to_string());
        }
        let mat_item = if is_window {
            if crate::crafts::count_inventory_item(self.world(), player, "timber_plank") >= 1 {
                Some("timber_plank")
            } else if sect_mode {
                None
            } else {
                return Err("Lattice Window requires 1x Timber Plank.".to_string());
            }
        } else if crate::crafts::count_inventory_item(self.world(), player, "cut_stone_block") >= 1 {
            Some("cut_stone_block")
        } else if crate::crafts::count_inventory_item(self.world(), player, "timber_plank") >= 1 {
            Some("timber_plank")
        } else if sect_mode {
            None
        } else {
            return Err("Wall construction requires 1x Cut Stone Block or Timber Plank.".to_string());
        };
        if let Some(m) = mat_item {
            crate::crafts::consume_inventory_items(self.world_mut(), player, m, 1);
        } else {
            let mut st = self.world_mut().resource_mut::<crate::sect::SectState>();
            if st.spirit_stones < 1 {
                return Err("Sect Treasury needs 1 Spirit Stone for wall construction.".to_string());
            }
            st.spirit_stones -= 1;
        }
        let tile = if is_window { Tile::Window } else { Tile::Wall };
        self.world_mut().resource_mut::<TileMap>().set(pos, tile);
        {
            let mut ws = self.world_mut().resource_mut::<WorldState>();
            let (ox, oy) = ws.player_overworld_pos();
            record_dongfu_parcel(&mut ws, ox, oy);
        }
        self.refresh_vision();
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_ARCHITECT_OR_KIT);
        if record {
            self.push_replay(crate::save::ReplayCommand::ArchitectWall { pos, is_window });
        }
        let kind_lbl = if is_window { "Lattice Window" } else { "Chamber Wall" };
        let msg = format!("Constructed {kind_lbl} at ({}, {}).", pos.x, pos.y);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Architect Mode: place a carried `furniture_kit` onto a chosen nearby walkable tile.
    pub fn place_furniture_kit(&mut self, kit_item: Entity, pos: GridPos) -> Result<String, String> {
        let sid = self.world().get::<StableId>(kit_item).map(|s| s.0).ok_or("Invalid furniture kit.")?;
        self.place_furniture_kit_inner(sid, pos, true)
    }

    pub(crate) fn place_furniture_kit_inner(&mut self, item_sid: u64, pos: GridPos, record: bool) -> Result<String, String> {
        if self.in_overworld_map() {
            return Err("Enter a local parcel first.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        if ppos.chebyshev(pos) > 2 {
            return Err("Stand within 2 tiles of placement spot.".to_string());
        }
        if !self.tile_map().is_walkable(pos) || self.tile_map().get(pos).is_water() {
            return Err("Furniture requires dry walkable flooring.".to_string());
        }
        let kit_e = self
            .world()
            .get::<Inventory>(player)
            .and_then(|inv| {
                inv.items
                    .iter()
                    .copied()
                    .find(|&ie| self.world().get::<StableId>(ie).is_some_and(|s| s.0 == item_sid))
            })
            .ok_or("Furniture kit not in pack.")?;
        let (fdef_id, mat_id) = self
            .world()
            .get::<ItemInstance>(kit_e)
            .and_then(|i| i.furniture_def.clone().map(|fd| (fd, i.material_id.clone())))
            .ok_or("Item is not an assembled furniture kit.")?;
        let occupied = self.world().iter_entities().any(|e| e.get::<GridPos>() == Some(&pos) && e.contains::<PlacedFurniture>());
        if occupied {
            return Err("That tile already holds a fixture.".to_string());
        }
        crate::furniture::spawn_furniture(self.world_mut(), &fdef_id, mat_id.as_deref(), pos, None, false, None)
            .ok_or("Unknown furniture type.")?;
        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
            inv.items.retain(|&x| x != kit_e);
        }
        if self.world().get_entity(kit_e).is_ok() {
            self.world_mut().despawn(kit_e);
        }
        self.refresh_vision();
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_ARCHITECT_OR_KIT);
        if record {
            self.push_replay(crate::save::ReplayCommand::PlaceFurnitureKit { item_sid, pos });
        }
        let fname = self.content().furniture.get(&fdef_id).map_or(fdef_id.as_str(), |f| f.name.as_str()).to_string();
        let msg = format!("Placed {fname} at ({}, {}).", pos.x, pos.y);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Phase 7 (`E1`): Preview validity, cost, and Feng Shui delta for placing a brush at `pos`.
    pub fn preview_architect_brush(
        &mut self,
        category: &str,
        arg: &str,
        pos: GridPos,
    ) -> ArchitectPreview {
        let cur_report = evaluate_feng_shui(self.world(), pos);
        let cur_grade = cur_report.grade.label().to_string();
        let cur_role = cur_report.room_role.label().to_string();
        let cur_score = cur_report.score;

        let Some(player) = self.player().or_else(|| self.patriarch_entity()) else {
            return ArchitectPreview {
                valid: false,
                reason: "No active protagonist.".into(),
                cost_label: "--".into(),
                cur_grade,
                cur_role,
                cur_score,
                delta_score: 0,
                delta_note: String::new(),
            };
        };
        if self.in_overworld_map() {
            return ArchitectPreview {
                valid: false,
                reason: "Enter a local parcel first.".into(),
                cost_label: "--".into(),
                cur_grade,
                cur_role,
                cur_score,
                delta_score: 0,
                delta_note: String::new(),
            };
        }
        let sect_mode = self.is_sect_mode();
        let ppos = self.player_pos().unwrap_or(pos);
        let in_reach = sect_mode || ppos.chebyshev(pos) <= 2;
        let tile = self.tile_map().get(pos);

        let (valid, reason, cost_label, delta_score, delta_note) = match category {
            "floor" => {
                let (target, mat, cnt) = match arg {
                    "wood" => (Tile::WoodFloor, "timber_plank", 1u32),
                    "paved" => (Tile::PavedRoad, "cut_stone_block", 1u32),
                    "jade" => (Tile::JadeFloor, "polished_jade_slab", 1u32),
                    "steps" => (Tile::StoneSteps, "cut_stone_block", 1u32),
                    "fence" => (Tile::TimberFence, "timber_plank", 1u32),
                    "bridge" => (Tile::Bridge, "timber_plank", 2u32),
                    _ => (Tile::WoodFloor, "timber_plank", 1u32),
                };
                let have = crate::crafts::count_inventory_item(self.world(), player, mat);
                let ok_tile = if target == Tile::Bridge {
                    tile.is_water()
                } else {
                    tile.is_walkable() && !tile.is_water() && tile != target
                };
                let d = match target {
                    Tile::JadeFloor => 6,
                    Tile::WoodFloor => 2,
                    Tile::PavedRoad | Tile::StoneSteps => 1,
                    _ => 0,
                };
                let stone_fb = if target == Tile::JadeFloor { 2 } else { 1 };
                let can_pay = have >= cnt || (sect_mode && self.world().resource::<crate::sect::SectState>().spirit_stones >= stone_fb);
                let v = in_reach && ok_tile && can_pay;
                let r = if !in_reach {
                    "Too far (move within 2 tiles)."
                } else if !ok_tile {
                    "Terrain incompatible or already paved."
                } else if have < cnt {
                    "Missing floor materials."
                } else {
                    "Ready to lay floor."
                };
                (v, r.to_string(), format!("{cnt}x {mat} (have {have})"), d, if d > 0 { format!("Spirit floor harmony +{d}") } else { "Walkway link".into() })
            }
            "wall" => {
                if arg == "dig" {
                    let v = in_reach && tile == Tile::Wall;
                    (v, if v { "Dig wall open." } else { "Target must be an adjacent Wall." }.into(), "Free".into(), -2, "Opens enclosure".into())
                } else {
                    let is_win = arg == "window";
                    let planks = crate::crafts::count_inventory_item(self.world(), player, "timber_plank");
                    let stones = crate::crafts::count_inventory_item(self.world(), player, "cut_stone_block");
                    let have = if is_win { planks } else { planks + stones };
                    let ok_tile = tile.is_walkable() && !tile.is_water() && pos != ppos;
                    let v = in_reach && ok_tile && have >= 1;
                    let d = if is_win { 4 } else { 3 };
                    (
                        v,
                        if !in_reach { "Too far (within 2 tiles)." } else if !ok_tile { "Requires dry empty tile." } else if have < 1 { "Need Timber Plank or Cut Stone." } else { "Ready to enclose." }.into(),
                        if is_win { format!("1x timber_plank (have {planks})") } else { format!("1x stone/plank (have {have})") },
                        d,
                        if is_win { "Ventilation & light +4" } else { "Seals chamber +3" }.into(),
                    )
                }
            }
            "station" => {
                let idx = arg.parse::<usize>().unwrap_or(0);
                let bk = BuildKind::ALL.get(idx).copied().unwrap_or(BuildKind::MeditationDais);
                let cost = bk.cost_copper();
                let cop = self.world().get::<Wallet>(player).map_or(0, |w| w.copper);
                let v = in_reach && tile.is_walkable() && !tile.is_water() && cop >= cost;
                let d = match bk {
                    BuildKind::MeditationDais | BuildKind::SpiritWell => 8,
                    BuildKind::PillFurnace | BuildKind::ForgeAnvil => 5,
                    _ => 3,
                };
                (
                    v,
                    if !in_reach { "Move within 2 tiles." } else if cop < cost { "Insufficient copper." } else { "Ready to construct." }.into(),
                    format!("{cost}c (have {cop}c)"),
                    d,
                    format!("{} Qi resonance +{d}", bk.element().label()),
                )
            }
            "kit" => {
                let sid = arg.parse::<u64>().unwrap_or(0);
                let v = in_reach && sid > 0 && tile.is_walkable() && !tile.is_water();
                (v, if v { "Place carried kit." } else { "Select kit & dry tile within 2 tiles." }.into(), "1x Kit".into(), 6, "Improves Room Role & Grade".into())
            }
            _ => (false, "Select a brush tool.".into(), "--".into(), 0, String::new()),
        };

        ArchitectPreview {
            valid,
            reason,
            cost_label,
            cur_grade,
            cur_role,
            cur_score,
            delta_score,
            delta_note,
        }
    }

    /// Phase 7 (`E1`): Unified brush paint entry point for the dockable Architect Palette.
    pub fn apply_architect_brush(&mut self, category: &str, arg: &str, pos: GridPos) -> Result<String, String> {
        match category {
            "floor" => {
                let tile = match arg {
                    "wood" => Tile::WoodFloor,
                    "paved" => Tile::PavedRoad,
                    "jade" => Tile::JadeFloor,
                    "steps" => Tile::StoneSteps,
                    "fence" => Tile::TimberFence,
                    "bridge" => Tile::Bridge,
                    _ => return Err(format!("Unknown floor brush: {arg}")),
                };
                self.lay_architect_floor(pos, tile)
            }
            "wall" => match arg {
                "dig" => self.dig_wall(pos),
                "window" => self.build_architect_wall(pos, true),
                _ => self.build_architect_wall(pos, false),
            },
            "station" => {
                let idx = arg.parse::<usize>().unwrap_or(0);
                let bk = BuildKind::ALL.get(idx).copied().ok_or("Invalid station brush.")?;
                self.construct_dongfu(pos, bk)
            }
            "kit" => {
                let sid = arg.parse::<u64>().map_err(|_| "Invalid kit ID.".to_string())?;
                self.place_furniture_kit_inner(sid, pos, true)
            }
            _ => Err(format!("Unknown architect category: {category}")),
        }
    }
}

/// Live Architect hover preview returned to the dockable brush palette.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchitectPreview {
    pub valid: bool,
    pub reason: String,
    pub cost_label: String,
    pub cur_grade: String,
    pub cur_role: String,
    pub cur_score: i32,
    pub delta_score: i32,
    pub delta_note: String,
}

/// Apply chronic Feng Shui room-aura consequences on `actor` (Baleful clash exposure vs Auspicious nurture).
pub fn tick_feng_shui_exposure(world: &mut World, actor: Entity, bonus_meditation_step: bool) {
    if world.get::<Dead>(actor).is_some() {
        return;
    }
    let Some(pos) = world.get::<GridPos>(actor).copied() else { return };
    let report = evaluate_feng_shui(world, pos);
    let step = if bonus_meditation_step { 10 } else { 5 };
    let bad_room = report.enclosed
        && (report.grade == FengShuiGrade::BalefulYinLair
            || report.element_clash
            || report.scorching_wood_clash
            || report.molten_slag_clash);
    let good_room = matches!(report.grade, FengShuiGrade::SupremeGrottoHeaven | FengShuiGrade::AuspiciousAbode);

    let (prev_baleful, prev_auspicious, baleful_now, auspicious_now) = {
        if world.get::<FengShuiExposure>(actor).is_none() {
            world.entity_mut(actor).insert(FengShuiExposure::default());
        }
        let mut exp = world.get_mut::<FengShuiExposure>(actor).unwrap();
        let prev_b = exp.baleful_ticks;
        let prev_a = exp.auspicious_ticks;
        if bad_room {
            exp.baleful_ticks = exp.baleful_ticks.saturating_add(step);
            exp.auspicious_ticks = exp.auspicious_ticks.saturating_sub(step);
        } else if good_room {
            exp.baleful_ticks = exp.baleful_ticks.saturating_sub(step * 2);
            exp.auspicious_ticks = exp.auspicious_ticks.saturating_add(step);
        } else {
            exp.baleful_ticks = exp.baleful_ticks.saturating_sub(2);
        }
        (prev_b, prev_a, exp.baleful_ticks, exp.auspicious_ticks)
    };

    let crossed_interval = |prev: u32, now: u32, start: u32, period: u32| -> bool {
        if now <= prev || now < start || period == 0 {
            return false;
        }
        let prev_k = if prev < start { None } else { Some((prev - start) / period) };
        let now_k = (now - start) / period;
        prev_k.is_none_or(|k| now_k > k)
    };

    if bad_room {
        let mut triggered_harm = false;
        if crossed_interval(prev_baleful, baleful_now, 25, 15) {
            crate::cultivation::add_heart_demon(world, actor, 4, 0);
            if let Some(mut ps) = world.get_mut::<crate::persona_stats::PersonaStats>(actor) {
                ps.sanity = ps.sanity.saturating_sub(4);
            }
            push_log_seen(world, &[actor], "Noxious Baleful Feng Shui in this chamber erodes your Dao-heart! (+4 Heart-Demon)");
            triggered_harm = true;
        }
        if crossed_interval(prev_baleful, baleful_now, 55, 20) {
            if let Some((mname, cond)) = crate::meridians::injure_random_meridian(world, actor) {
                push_log_seen(world, &[actor], format!("Elemental room clash twists your {mname} ({})!", cond.label()));
            }
            let died = if let Some(mut h) = world.get_mut::<Health>(actor) {
                h.current -= 4;
                h.current <= 0
            } else {
                false
            };
            if died {
                crate::tutorial::safe_practice_guard_hazard(world, actor, "Elemental Feng Shui clash");
                if world.get::<Health>(actor).is_some_and(|h| h.current <= 0) {
                    world.resource_mut::<crate::events::EventQueue>().push(crate::events::SimEvent::Died { entity: actor, killer: None });
                }
            }
            triggered_harm = true;
        }
        if crossed_interval(prev_baleful, baleful_now, 90, 15) {
            push_log_seen(world, &[actor], "Fatal Baleful Feng Shui collapse ruptures your dantian channels!");
            let died = if let Some(mut h) = world.get_mut::<Health>(actor) {
                h.current -= 14;
                h.current <= 0
            } else {
                false
            };
            if died {
                crate::tutorial::safe_practice_guard_hazard(world, actor, "Baleful Feng Shui collapse");
                if world.get::<Health>(actor).is_some_and(|h| h.current <= 0) {
                    world.resource_mut::<crate::events::EventQueue>().push(crate::events::SimEvent::Died { entity: actor, killer: None });
                }
            }
            triggered_harm = true;
        }
        if triggered_harm && world.get::<crate::components::Meditating>(actor).is_some() {
            world.entity_mut(actor).remove::<crate::components::Meditating>();
            push_log_seen(
                world,
                &[actor],
                "You break off meditation as foul Feng Shui threatens your dantian!",
            );
        }
    } else if good_room && crossed_interval(prev_auspicious, auspicious_now, 10, 10) {
        if let Some(mut qi) = world.get_mut::<Qi>(actor) {
            qi.current = (qi.current + 2).min(qi.max);
        }
        if let Some(mut h) = world.get_mut::<Health>(actor)
            && h.current > 0
            && h.current < h.max
        {
            h.current = (h.current + 1).min(h.max);
        }
        if let Some(mut ps) = world.get_mut::<crate::persona_stats::PersonaStats>(actor) {
            ps.sanity = ps.sanity.saturating_add(2).min(100);
        }
        if report.room_role == RoomRole::ScriptureLibrary {
            crate::skills::practice(world, actor, crate::skills::SkillId::QiControl, 1);
        }
    }
}
