//! V4.2 Living Furniture, Pre-Furnished Regional Interiors, Booby-Trapped Chests,
//! Concealed Basement Trapdoors, Town Sandbox Theft/Tickets, and Harvestable Resource Nodes.

use crate::components::*;
use crate::content::{ContentRegistry, FurnitureCategory};
use crate::dungeon::{floor_layout, rows_to_tileset, tileset_rows};
use crate::fov::TileSet;
use crate::grid::{GridPos, Tile, TileMap};
use crate::mapgen::{BuildingRole, GeneratedMap};
use crate::persona_stats::PersonaStats;
use crate::rng::{SimRng, streams};
use crate::save::{EntitySave, ReplayCommand, save_entity, spawn_entities};
use crate::sim::{ActiveBiome, NextStableId, Simulation, ZoneName};
use crate::skills::{SkillId, practice, skill_level};
use crate::surfaces::SurfaceMap;
use crate::systems::{PlayerVision, push_log};
use crate::world_sim::{SiteSnapshot, WorldState};
use crate::worldgen::ClimateProvince;
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FurnitureAction {
    ToggleDoor,
    OpenChest,
    DisarmTrap,
    RigTrap,
    RestBed,
    SoakBath,
    EnterTrapdoor,
    ExitBasement,
    ClaimWithTicket,
    StealOrSmash,
    TrainStoneLock,
    PrayAtAltar,
    TouchHeartMirror,
    ChannelSpiritPillar,
    CleanseAndRingBell,
    KneelIncenseBrazier,
    SweepStepDebris,
    ReadDirectorySignpost,
    InspectBulletinBoard,
    StrikeBookOfLifeAndDeath,
    MuffleAlarmGong,
    RingAlarmGong,
    UnlockWithKey,
    RestyleAtMirror,
    StepThroughCelestialGate,
    DefyCelestialGate,
    ComprehendAscensionStele,
    TemperAtGravityStele,
    LootYaochiPeachTree,
    LootBaguaPillFurnace,
    InspectAscensionPool,
    OpenFengshenStele,
    OpenClanTrialAltar,
    InspectFieldLedger,
    TriggerAscensionRelay,
    DecodeArrayNode,
    SmashArrayNode,
    InheritanceAcceptForbidden,
    InheritanceCopyRubbing,
    InheritancePlunderRelic,
}

fn mat_ramp_tag(reg: &ContentRegistry, mat_id: &str) -> Vec<String> {
    reg.materials
        .get(mat_id)
        .and_then(|m| m.mat_ramp)
        .map_or_else(Vec::new, |r| vec![format!("mat_ramp_{r}")])
}

/// Returns `true` when `pf` is a closed, unlocked `Door` furniture piece that actors can bump open.
pub fn is_unlocked_closed_door(reg: &ContentRegistry, pf: &PlacedFurniture) -> bool {
    pf.closed && !pf.locked && reg.furniture.get(&pf.def_id).is_some_and(|d| d.category == FurnitureCategory::Door)
}

/// Spawn a furniture entity in `world` from `furniture.toml` (`def_id` + optional material override).
pub fn spawn_furniture(
    world: &mut World,
    def_id: &str,
    material_override: Option<&str>,
    pos: GridPos,
    owner_faction: Option<&str>,
    closed: bool,
    trap: Option<ChestTrapKind>,
) -> Option<Entity> {
    let reg = world.resource::<ContentRegistry>().clone();
    let def = reg.furniture.get(def_id)?.clone();
    let mat_id = material_override
        .filter(|m| !m.is_empty())
        .unwrap_or(if def.default_material.is_empty() { "wood" } else { &def.default_material })
        .to_string();
    let hardness = reg.materials.get(&mat_id).map_or(100, |m| m.hardness);
    let max_hp = ((def.base_hp * hardness) / 100).max(20);
    let sid = {
        let mut n = world.resource_mut::<NextStableId>();
        n.0 += 1;
        StableId(n.0)
    };
    let pal = reg.materials.get(&mat_id).map_or(13, |m| m.palette_index.0);
    let mat_label = reg.materials.get(&mat_id).map_or(mat_id.as_str(), |m| m.name.as_str());
    let disp_name = if def.category == FurnitureCategory::Trapdoor {
        def.name.clone()
    } else {
        format!("{mat_label} {}", def.name.to_lowercase())
    };
    let fee_copper = if owner_faction.is_some()
        && matches!(
            def_id,
            "alchemy_tripod" | "smithing_anvil" | "smelting_furnace" | "stonecutter_table" | "wine_brewing_vat"
        )
    {
        8
    } else {
        0
    };
    let concealed = def.category == FurnitureCategory::Trapdoor && owner_faction.is_some();
    let mut e = world.spawn((
        sid,
        pos,
        DisplayName(disp_name),
        Appearance {
            glyph: match def.category {
                FurnitureCategory::Door => '+',
                FurnitureCategory::Storage => '=',
                FurnitureCategory::Bed => '#',
                FurnitureCategory::Bath => 'U',
                FurnitureCategory::Trapdoor => 'v',
                FurnitureCategory::Workstation => '&',
                FurnitureCategory::Decor => '*',
            },
            palette_index: pal,
            sprite: Some(if def.category == FurnitureCategory::Door && !closed {
                "furn_door_open".to_string()
            } else {
                def.sprite.clone()
            }),
        },
        PlacedFurniture {
            def_id: def.id,
            material: mat_id,
            hp: max_hp,
            max_hp,
            owner_faction: owner_faction.map(str::to_string),
            fee_copper,
            closed,
            locked: false,
            concealed,
            trap,
            trap_armed: trap.is_some(),
            basement_id: None,
            facing: 0,
        },
    ));
    if def.blocks_movement || (def.category == FurnitureCategory::Door && closed) {
        e.insert(BlocksMovement);
    }
    if def.storage_slots > 0 {
        e.insert(Inventory { items: Vec::new(), capacity: def.storage_slots as f32 * 5.0 });
    }
    Some(e.id())
}

/// Spawn a harvestable resource node (tree, bamboo, rock, ore, jade) on open outskirts/wilderness ground.
pub fn spawn_harvest_node(
    world: &mut World,
    node_kind: &str,
    material: &str,
    yield_item: &str,
    remaining: u8,
    pos: GridPos,
) -> Entity {
    let reg = world.resource::<ContentRegistry>().clone();
    let pal = reg.materials.get(material).map_or(19, |m| m.palette_index.0);
    let mat_name = reg.materials.get(material).map_or(material, |m| m.name.as_str());
    let (sprite, glyph, label) = match node_kind {
        "bamboo_grove" => ("node_bamboo", 'T', format!("{mat_name} grove")),
        "stone_outcrop" => ("node_rock", 'O', format!("{mat_name} outcrop")),
        "ore_vein" => ("node_ore", '*', format!("{mat_name} vein")),
        "jade_seam" => ("node_jade", ';', format!("{mat_name} crystal seam")),
        "herb_patch" => ("node_herb_patch", '"', format!("{mat_name} herb patch")),
        "fishing_spot" => ("node_fishing_spot", '~', format!("{mat_name} angling bank")),
        _ => ("node_tree", 'T', format!("{mat_name} tree")),
    };
    let sid = {
        let mut n = world.resource_mut::<NextStableId>();
        n.0 += 1;
        StableId(n.0)
    };
    world
        .spawn((
            sid,
            pos,
            DisplayName(label),
            Appearance { glyph, palette_index: pal, sprite: Some(sprite.to_string()) },
            BlocksMovement,
            HarvestableNode {
                node_kind: node_kind.to_string(),
                material: material.to_string(),
                yield_item: yield_item.to_string(),
                remaining: remaining.max(1),
            },
        ))
        .id()
}

/// Pre-furnish settlement buildings, doorways, chests (with traps), trapdoors, and province outskirts.
pub fn populate_floor_architecture(
    sim: &mut Simulation,
    layout: &GeneratedMap,
    floor: u8,
    province: ClimateProvince,
    owner_faction: Option<&str>,
) {
    if floor != 0 {
        return;
    }
    let reg = sim.content().clone();
    if reg.furniture.is_empty() {
        return;
    }
    let seed = sim.seed();
    let mut rng = SimRng::derive(seed ^ ((layout.map.width() as u64) << 16), streams::SPAWNING + 900);

    let is_tile_free_for_furn = |world: &World, p: GridPos| -> bool {
        let map = world.resource::<TileMap>();
        if !map.is_walkable(p)
            || map.get(p).is_water()
            || matches!(
                map.get(p),
                Tile::StairsDown | Tile::StairsUp | Tile::HotSpring | Tile::SpiritPaddy | Tile::StoneSteps
            )
        {
            return false;
        }
        let has_furn = world.iter_entities().any(|e| {
            e.get::<GridPos>().copied() == Some(p) && (e.get::<PlacedFurniture>().is_some() || e.get::<BlocksMovement>().is_some())
        });
        !has_furn
    };

    // 1. Place wooden/lattice doors at doorways (`closed = false` by default so day paths are open!).
    for &dp in &layout.doors {
        if is_tile_free_for_furn(sim.world(), dp) {
            let door_id = if province == ClimateProvince::CentralJadePlains || province == ClimateProvince::EasternDragonSea {
                "lattice_door"
            } else {
                "wooden_door"
            };
            let _ = spawn_furniture(sim.world_mut(), door_id, None, dp, owner_faction, false, None);
        }
    }

    // 2. Furnish each room according to its BuildingRole!
    let mut placed_trapdoor = false;
    for (idx, &(room, role)) in layout.buildings.iter().enumerate() {
        if matches!(role, BuildingRole::CaveMouth | BuildingRole::Square) {
            // Place a welcoming lantern, guardian lion, and directory signpost at the square edge.
            if role == BuildingRole::Square && room.w >= 7 && room.h >= 5 {
                let lantern_p = GridPos::new(room.x, room.y + 1);
                if is_tile_free_for_furn(sim.world(), lantern_p) {
                    let _ = spawn_furniture(sim.world_mut(), "street_lantern", None, lantern_p, owner_faction, false, None);
                }
                let lion_p = GridPos::new(room.x + room.w - 1, room.y + 1);
                if is_tile_free_for_furn(sim.world(), lion_p) {
                    let _ = spawn_furniture(sim.world_mut(), "stone_guardian_lion", Some("limestone"), lion_p, owner_faction, false, None);
                }
                // Place one Town & Sect Directory Signpost near the plaza entry without blocking walkways or stairs.
                let sign_candidates = [
                    GridPos::new(room.x + 1, room.y + 1),
                    GridPos::new(room.x + room.w - 2, room.y + 1),
                    GridPos::new(room.x + 1, room.y + room.h - 2),
                    GridPos::new(room.x, room.y + room.h - 2),
                ];
                for sp in sign_candidates {
                    if sim.tile_map().in_bounds(sp)
                        && !matches!(sim.tile_map().get(sp), Tile::StairsDown | Tile::StairsUp | Tile::Wall)
                        && sim.tile_map().is_walkable(sp)
                        && is_tile_free_for_furn(sim.world(), sp)
                    {
                        if let Some(se) = spawn_furniture(sim.world_mut(), "town_directory_signpost", Some("ironwood"), sp, owner_faction, false, None)
                            && let Some(mut dn) = sim.world_mut().get_mut::<DisplayName>(se)
                        {
                            dn.0 = "Town Gate Directory Signpost [ Read to Reveal All ]".to_string();
                        }
                        break;
                    }
                }
                // Place a physical Bulletin Board / Sect Task Stele in the plaza, plus a Biaoju Escort Desk in towns/capitals.
                let active_biome = sim.world().resource::<ActiveBiome>().0.clone();
                let is_sect = active_biome.contains("sect") || active_biome.contains("stronghold") || active_biome.contains("monastery");
                let (board_def, board_mat, board_title) = if is_sect {
                    ("sect_task_stele", "spirit_jade", "Sect Task Stele [ Inspect Contracts ]")
                } else {
                    ("town_bulletin_board", "ironwood", "Town Bulletin Board [ Inspect Contracts ]")
                };
                let board_candidates = [
                    GridPos::new(room.x + room.w - 2, room.y + 1),
                    GridPos::new(room.x + 2, room.y + 1),
                    GridPos::new(room.x + room.w - 2, room.y + room.h - 2),
                    GridPos::new(room.x + 1, room.y + room.h - 2),
                ];
                for bp in board_candidates {
                    if sim.tile_map().in_bounds(bp)
                        && !matches!(sim.tile_map().get(bp), Tile::StairsDown | Tile::StairsUp | Tile::Wall)
                        && sim.tile_map().is_walkable(bp)
                        && is_tile_free_for_furn(sim.world(), bp)
                    {
                        if let Some(be) = spawn_furniture(sim.world_mut(), board_def, Some(board_mat), bp, owner_faction, false, None)
                            && let Some(mut dn) = sim.world_mut().get_mut::<DisplayName>(be)
                        {
                            dn.0 = board_title.to_string();
                        }
                        break;
                    }
                }
                if matches!(active_biome.as_str(), "market_town" | "jade_imperial_capital" | "river_village") {
                    let desk_candidates = [
                        GridPos::new(room.x + room.w - 2, room.y + room.h - 2),
                        GridPos::new(room.x + 2, room.y + room.h - 2),
                        GridPos::new(room.x + room.w - 3, room.y + 1),
                        GridPos::new(room.x, room.y + room.h - 2),
                    ];
                    for dp in desk_candidates {
                        if sim.tile_map().in_bounds(dp)
                            && !matches!(sim.tile_map().get(dp), Tile::StairsDown | Tile::StairsUp | Tile::Wall)
                            && sim.tile_map().is_walkable(dp)
                            && is_tile_free_for_furn(sim.world(), dp)
                        {
                            if let Some(de) = spawn_furniture(sim.world_mut(), "biaoju_escort_desk", Some("ironwood"), dp, owner_faction, false, None)
                                && let Some(mut dn) = sim.world_mut().get_mut::<DisplayName>(de)
                            {
                                dn.0 = "Biaoju Escort Bureau Desk [ Caravan Contracts ]".to_string();
                            }
                            break;
                        }
                    }
                }
            }
            continue;
        }

        let tl = GridPos::new(room.x, room.y);
        let tr = GridPos::new(room.x + room.w - 1, room.y);
        let bl = GridPos::new(room.x, room.y + room.h - 1);
        let br = GridPos::new(room.x + room.w - 1, room.y + room.h - 1);
        let mid = room.center();

        let mat_wood = match province {
            ClimateProvince::SouthernMiasmaRainforest => "bamboo",
            ClimateProvince::NorthernFrozenPeaks => "pine_wood",
            _ => "ironwood",
        };
        let mat_stone = match province {
            ClimateProvince::WesternSaltDesert => "sandstone",
            ClimateProvince::SunderedHeavenfallBadlands => "basalt",
            _ => "limestone",
        };

        let try_place = |sim: &mut Simulation, def_id: &str, mat: Option<&str>, p: GridPos, trap: Option<ChestTrapKind>| -> Option<Entity> {
            if is_tile_free_for_furn(sim.world(), p) {
                spawn_furniture(sim.world_mut(), def_id, mat, p, owner_faction, false, trap)
            } else {
                None
            }
        };

        match role {
            BuildingRole::Teahouse => {
                try_place(sim, "cooking_hearth", Some(mat_stone), tl, None);
                try_place(sim, "spirit_bonsai", None, tr, None);
                try_place(sim, "teahouse_rumor_table", Some("bamboo"), mid, None);
                try_place(sim, "street_lantern", None, bl, None);
                try_place(sim, "folding_screen", Some("spirit_silk"), br, None);
            }
            BuildingRole::Bathhouse => {
                try_place(sim, "medicinal_bath_tub", Some(mat_wood), mid, None);
                try_place(sim, "medicinal_bath_tub", Some("spirit_jade"), tl, None);
                try_place(sim, "spirit_bonsai", None, tr, None);
                try_place(sim, "folding_screen", Some("spirit_silk"), bl, None);
            }
            BuildingRole::Smithy => {
                try_place(sim, "smelting_furnace", Some("basalt"), tl, None);
                try_place(sim, "smithing_anvil", Some("iron"), tr, None);
                try_place(sim, "weapon_rack", Some("iron"), bl, None);
                if let Some(chest) = try_place(sim, "iron_vault_chest", Some("iron"), br, Some(ChestTrapKind::ThunderTalisman)) {
                    stock_furniture_chest(sim, chest, &["spirit_iron_ore", "metal_ingot", "copper_cash"], &mut rng);
                }
            }
            BuildingRole::Apothecary => {
                try_place(sim, "alchemy_tripod", Some("bronze"), tl, None);
                try_place(sim, "herb_drying_rack", Some("bamboo"), mid, None);
                if let Some(cab) = try_place(sim, "medicine_cabinet", Some("pine_wood"), tr, None) {
                    stock_furniture_chest(sim, cab, &["lingzhi", "blood_ginseng", "minor_healing_pill"], &mut rng);
                }
                try_place(sim, "spirit_bonsai", None, bl, None);
            }
            BuildingRole::CarpentryWorkshop => {
                try_place(sim, "sawhorse_bench", Some(mat_wood), tl, None);
                try_place(sim, "carpentry_bench", Some(mat_wood), tr, None);
                try_place(sim, "stonecutter_table", Some(mat_stone), bl, None);
                if let Some(chest) = try_place(sim, "wooden_chest", Some(mat_wood), br, None) {
                    stock_furniture_chest(sim, chest, &["timber_plank", "cut_stone_block"], &mut rng);
                }
            }
            BuildingRole::SilkAtelier => {
                try_place(sim, "spirit_loom", Some(mat_wood), tl, None);
                if let Some(chest) = try_place(sim, "wooden_chest", Some(mat_wood), tr, None) {
                    stock_furniture_chest(sim, chest, &["spirit_silk", "cloth_roll"], &mut rng);
                }
                try_place(sim, "folding_screen", Some("spirit_silk"), bl, None);
            }
            BuildingRole::ScriptureLibrary => {
                try_place(sim, "dao_bookshelf", Some("ironwood"), tl, None);
                try_place(sim, "dao_bookshelf", Some("ironwood"), tr, None);
                try_place(sim, "inscription_desk", Some("ironwood"), mid, None);
                try_place(sim, "ancestral_altar", None, bl, None);
            }
            BuildingRole::GuardBarracks => {
                try_place(sim, "weapon_rack", Some("iron"), tl, None);
                try_place(sim, "armor_stand", Some("iron"), tr, None);
                try_place(sim, "stone_guardian_lion", Some(mat_stone), bl, None);
                if let Some(chest) = try_place(sim, "iron_vault_chest", Some("iron"), br, Some(ChestTrapKind::SoulAlarmBell)) {
                    stock_furniture_chest(sim, chest, &["flying_needle", "copper_cash"], &mut rng);
                }
            }
            BuildingRole::MerchantManor => {
                try_place(sim, "jade_meditation_bed", Some("spirit_jade"), tl, None);
                try_place(sim, "wine_brewing_vat", Some("stone"), tr, None);
                try_place(sim, "relic_pedestal", Some("spirit_jade"), mid, None);
                let trap = if idx.is_multiple_of(2) { Some(ChestTrapKind::PoisonNeedle) } else { Some(ChestTrapKind::NumbingMiasma) };
                if let Some(chest) = try_place(sim, "iron_vault_chest", Some("bronze"), bl, trap) {
                    stock_furniture_chest(sim, chest, &["spirit_stone", "spirit_silk", "town_furniture_ticket"], &mut rng);
                }
                if !placed_trapdoor
                    && let Some(td) = try_place(sim, "secret_trapdoor", Some("ironwood"), br, None)
                {
                    let bid = {
                        let mut ws = sim.world_mut().resource_mut::<WorldState>();
                        let id = ws.next_basement_id;
                        ws.next_basement_id = id.saturating_add(1);
                        id
                    };
                    if let Some(mut pf) = sim.world_mut().get_mut::<PlacedFurniture>(td) {
                        pf.basement_id = Some(bid);
                    }
                    placed_trapdoor = true;
                }
            }
            BuildingRole::Cottage => {
                let bed = if province == ClimateProvince::NorthernFrozenPeaks { "heated_kang_bed" } else { "carved_bed" };
                try_place(sim, bed, Some(mat_wood), tl, None);
                try_place(sim, "tea_table", Some("bamboo"), mid, None);
                let trap = if rng.chance(25) { Some(ChestTrapKind::PoisonNeedle) } else { None };
                if let Some(chest) = try_place(sim, "wooden_chest", Some(mat_wood), br, trap) {
                    stock_furniture_chest(sim, chest, &["meat_bun", "copper_cash"], &mut rng);
                }
            }
            BuildingRole::Square | BuildingRole::CaveMouth => {}
        }

        // Place carved guild signboards right outside key trade/workshop entrances for clear visual discovery.
        let sign_label = match role {
            BuildingRole::Smithy => Some("Smithy Sign [ Blades & Forge ]"),
            BuildingRole::Apothecary => Some("Apothecary Sign [ Herbs & Pills ]"),
            BuildingRole::Teahouse => Some("Teahouse Sign [ Broth & Rumors ]"),
            BuildingRole::MerchantManor => Some("Merchant Manor Sign [ Trade ]"),
            BuildingRole::Bathhouse => Some("Bathhouse Sign [ Soak & Rest ]"),
            _ => None,
        };
        if let Some(lbl) = sign_label {
            let candidates = [
                GridPos::new(room.x + room.w / 2, room.y + room.h + 1),
                GridPos::new(room.x + room.w / 2, room.y - 2),
                GridPos::new(room.x - 2, room.y + room.h / 2),
                GridPos::new(room.x + room.w + 1, room.y + room.h / 2),
            ];
            for sp in candidates {
                if sim.tile_map().in_bounds(sp)
                    && sim.tile_map().is_walkable(sp)
                    && is_tile_free_for_furn(sim.world(), sp)
                {
                    if let Some(se) = spawn_furniture(sim.world_mut(), "shop_signboard", Some(mat_wood), sp, owner_faction, false, None)
                        && let Some(mut dn) = sim.world_mut().get_mut::<DisplayName>(se)
                    {
                        dn.0 = lbl.to_string();
                    }
                    break;
                }
            }
        }
    }

    // 2b. Furnish open-front Bazaar Market Stalls & ensure visible staffed vendors in market avenues.
    if !layout.stalls.is_empty() {
        let vendor_cycle = ["merchant", "herbalist", "blacksmith"];
        for (s_idx, stall) in layout.stalls.iter().enumerate() {
            let sc = stall.center();
            if is_tile_free_for_furn(sim.world(), sc) {
                let stall_title = match s_idx % 3 {
                    0 => "Merchant Bazaar Stall",
                    1 => "Herb & Pill Stall",
                    _ => "Smithy & Relic Stall",
                };
                if let Some(se) = spawn_furniture(sim.world_mut(), "market_stall_counter", Some("ironwood"), sc, owner_faction, false, None)
                    && let Some(mut dn) = sim.world_mut().get_mut::<DisplayName>(se)
                {
                    dn.0 = stall_title.to_string();
                }
            }
            if s_idx < 3 {
                let target_kind = vendor_cycle[s_idx];
                let has_nearby = sim.world().iter_entities().any(|e| {
                    e.get::<Dead>().is_none()
                        && e.get::<HostileAi>().is_none()
                        && e.get::<CreatureKind>().is_some_and(|k| k.0 == target_kind)
                        && e.get::<GridPos>().is_some_and(|p| p.chebyshev(sc) <= 4)
                });
                if !has_nearby && sim.content().creatures.contains_key(target_kind) {
                    let adj_candidates = [
                        GridPos::new(sc.x + 1, sc.y),
                        GridPos::new(sc.x - 1, sc.y),
                        GridPos::new(sc.x, sc.y + 1),
                        GridPos::new(sc.x, sc.y - 1),
                    ];
                    if let Some(vp) = adj_candidates.into_iter().find(|&p| {
                        sim.tile_map().in_bounds(p)
                            && sim.tile_map().is_walkable(p)
                            && !sim.world().iter_entities().any(|e| e.get::<GridPos>() == Some(&p) && e.contains::<BlocksMovement>())
                    }) {
                        let _ = sim.spawn_creature(target_kind, vp, false);
                    }
                }
            }
        }
    }

    // 2c. Monumental Forbidden Dragon-Throne Hall, Locked City/Palace Gates & Wardens inside Jade Imperial Capital.
    if sim.world().resource::<ActiveBiome>().0 == "jade_imperial_capital" {
        let (w, h) = (layout.map.width(), layout.map.height());
        let mid_x = w / 2;
        let mid_y = h / 2;
        let (outer_open, palace_open) = {
            let emp = sim.mortal_empire();
            (
                emp.city_gate_cleared || emp.is_court_protected(),
                emp.palace_gate_cleared || emp.is_court_protected(),
            )
        };
        // Outer Vermilion City Gate doors (locked until Toll/Reputation/Bribe).
        let mut outer_gate_cells: Vec<GridPos> = Vec::new();
        for x in (mid_x - 2)..=(mid_x + 2) {
            outer_gate_cells.push(GridPos::new(x, h - 5));
            outer_gate_cells.push(GridPos::new(x, 5));
        }
        for y in (mid_y - 1)..=(mid_y + 1) {
            outer_gate_cells.push(GridPos::new(6, y));
            outer_gate_cells.push(GridPos::new(w - 7, y));
        }
        for gp in outer_gate_cells {
            if sim.tile_map().in_bounds(gp)
                && let Some(de) = spawn_furniture(sim.world_mut(), "lattice_door", Some("ironwood"), gp, owner_faction, !outer_open, None)
            {
                if let Some(mut dn) = sim.world_mut().get_mut::<DisplayName>(de) {
                    dn.0 = "Vermilion Imperial City Gate".to_string();
                }
                if let Some(mut pf) = sim.world_mut().get_mut::<PlacedFurniture>(de) {
                    pf.locked = !outer_open;
                }
            }
        }
        // Inner Forbidden Palace Dragon Gate doors along the 3 White-Jade bridgeheads (y = 30).
        let mut palace_gate_cells: Vec<GridPos> = Vec::new();
        for x in (mid_x - 2)..=(mid_x + 2) {
            palace_gate_cells.push(GridPos::new(x, 30));
        }
        for x in (mid_x - 20)..=(mid_x - 18) {
            palace_gate_cells.push(GridPos::new(x, 30));
        }
        for x in (mid_x + 18)..=(mid_x + 20) {
            palace_gate_cells.push(GridPos::new(x, 30));
        }
        for gp in palace_gate_cells {
            if sim.tile_map().in_bounds(gp)
                && let Some(de) = spawn_furniture(sim.world_mut(), "lattice_door", Some("spirit_jade"), gp, owner_faction, !palace_open, None)
            {
                if let Some(mut dn) = sim.world_mut().get_mut::<DisplayName>(de) {
                    dn.0 = "Forbidden Palace Dragon Gate".to_string();
                }
                if let Some(mut pf) = sim.world_mut().get_mut::<PlacedFurniture>(de) {
                    pf.locked = !palace_open;
                }
            }
        }
        for throne_pos in [GridPos::new(mid_x, 11), GridPos::new(mid_x, 10), GridPos::new(mid_x, 12)] {
            if is_tile_free_for_furn(sim.world(), throne_pos) {
                if let Some(te) = spawn_furniture(sim.world_mut(), "ancestral_altar", Some("spirit_jade"), throne_pos, owner_faction, false, None)
                    && let Some(mut dn) = sim.world_mut().get_mut::<DisplayName>(te)
                {
                    dn.0 = "Golden Dragon Throne of Heaven's Mandate".to_string();
                }
                break;
            }
        }
        for lion_pos in [GridPos::new(mid_x - 3, 16), GridPos::new(mid_x + 3, 16)] {
            if is_tile_free_for_furn(sim.world(), lion_pos) {
                let _ = spawn_furniture(sim.world_mut(), "stone_guardian_lion", Some("spirit_jade"), lion_pos, owner_faction, false, None);
            }
        }
        if sim.content().creatures.contains_key("imperial_guard") {
            for gp in [GridPos::new(mid_x - 3, 35), GridPos::new(mid_x + 3, 35)] {
                if sim.tile_map().in_bounds(gp)
                    && sim.tile_map().is_walkable(gp)
                    && !sim.world().iter_entities().any(|e| e.get::<GridPos>() == Some(&gp) && e.contains::<BlocksMovement>())
                    && let Ok(ge) = sim.spawn_creature("imperial_guard", gp, false)
                {
                    sim.world_mut().entity_mut(ge).insert((DisplayName("Forbidden Palace Warden".to_string()), Home(gp)));
                }
            }
            for gp in [GridPos::new(mid_x - 2, h - 4), GridPos::new(mid_x + 2, h - 4)] {
                if sim.tile_map().in_bounds(gp)
                    && sim.tile_map().is_walkable(gp)
                    && !sim.world().iter_entities().any(|e| e.get::<GridPos>() == Some(&gp) && e.contains::<BlocksMovement>())
                    && let Ok(ge) = sim.spawn_creature("imperial_guard", gp, false)
                {
                    sim.world_mut().entity_mut(ge).insert((DisplayName("Vermilion Gate Warden".to_string()), Home(gp)));
                }
            }
        }
    }

    // 3. Spawn denser regional harvestable resource nodes along settlement outskirts.
    let node_count = ((layout.map.width() * layout.map.height()) / 210).clamp(24, 48) as usize;
    populate_resource_nodes(sim, province, node_count, &mut rng);
    // 3.5. Spawn sabotagable alarm gongs/bells and baseline 4-tier guards on an isolated RNG stream.
    crate::crime_justice::populate_settlement_law_and_gongs(sim, owner_faction, floor);
    // 3.6. Place a Bronze Cloud-Dragon Vanity Mirror in peaceful settlements for mid-run restyling
    // (radius 2..=5 so it never occupies the 8 tiles immediately surrounding spawn).
    if owner_faction.is_some()
        && sim.content().furniture.contains_key("bronze_vanity_mirror")
        && let Some(ppos) = sim.player_pos()
    {
        let mpos = (2..=5i32).find_map(|r| {
            [(-r, -1), (r, -1), (-1, -r), (1, r)].into_iter().find_map(|(dx, dy)| {
                let gp = GridPos::new(ppos.x + dx, ppos.y + dy);
                (sim.tile_map().in_bounds(gp)
                    && sim.tile_map().get(gp).is_walkable()
                    && !sim.world().iter_entities().any(|er| {
                        er.get::<PlacedFurniture>().is_some() && er.get::<GridPos>() == Some(&gp)
                    }))
                .then_some(gp)
            })
        });
        if let Some(gp) = mpos {
            let _ = spawn_furniture(sim.world_mut(), "bronze_vanity_mirror", Some("bronze"), gp, owner_faction, false, None);
        }
    }
    // 4. Bind settlement NPCs to Dawn/Day work stations, Dusk gathering spots, Bed tiles & night watch.
    assign_settlement_schedules(sim);
}

/// Assign deterministic 4-phase daily schedules (`work_pos`, `leisure_pos`, `bed_pos`, `night_watch`)
/// to neutral settlement NPCs from the placed workshops, tea tables/hot springs, beds, and lanterns.
pub fn assign_settlement_schedules(sim: &mut Simulation) {
    let reg = sim.content().clone();
    let square = sim.tile_map().find(Tile::StairsDown).unwrap_or(GridPos::new(10, 10));
    let mut work_spots = Vec::new();
    let mut leisure_spots = Vec::new();
    let mut bed_spots = Vec::new();

    {
        let map = sim.tile_map();
        for y in 0..map.height() {
            for x in 0..map.width() {
                let p = GridPos::new(x, y);
                if map.get(p) == Tile::HotSpring {
                    leisure_spots.push(p);
                }
            }
        }
    }

    let mut furn_list: Vec<(GridPos, String)> = sim
        .world()
        .iter_entities()
        .filter_map(|e| Some((e.get::<GridPos>().copied()?, e.get::<PlacedFurniture>()?.def_id.clone())))
        .collect();
    furn_list.sort_by_key(|(p, id)| (p.y, p.x, id.clone()));

    for (pos, def_id) in furn_list {
        let Some(def) = reg.furniture.get(&def_id) else { continue };
        match def.category {
            FurnitureCategory::Workstation => work_spots.push(pos),
            FurnitureCategory::Bed => bed_spots.push(pos),
            FurnitureCategory::Bath => leisure_spots.push(pos),
            FurnitureCategory::Decor => {
                if matches!(def_id.as_str(), "tea_table" | "street_lantern") {
                    leisure_spots.push(pos);
                } else if def_id == "ancestral_altar" {
                    work_spots.push(pos);
                }
            }
            FurnitureCategory::Storage if def_id == "dao_bookshelf" => {
                work_spots.push(pos);
            }
            _ => {}
        }
    }
    if leisure_spots.is_empty() {
        leisure_spots.push(square);
    }

    let mut npcs: Vec<(Entity, u64, String, GridPos)> = sim
        .world()
        .iter_entities()
        .filter(|e| e.contains::<NeutralAi>() && !e.contains::<DirectPlayerControl>() && !e.contains::<Dead>())
        .filter_map(|e| {
            let sid = e.get::<StableId>()?.0;
            let kind = e.get::<CreatureKind>().map_or_else(String::new, |k| k.0.clone());
            let home = e.get::<Home>().map(|h| h.0).or_else(|| e.get::<GridPos>().copied())?;
            Some((e.id(), sid, kind, home))
        })
        .collect();
    npcs.sort_by_key(|(_, sid, _, _)| *sid);
    let total_npcs = npcs.len();

    for (idx, (entity, _sid, kind, home)) in npcs.into_iter().enumerate() {
        let night_watch = kind.contains("guard")
            || kind.contains("inquisitor")
            || kind.contains("sentinel")
            || (idx == 0 && total_npcs >= 3);
        let bed_pos = if bed_spots.is_empty() { home } else { bed_spots[idx % bed_spots.len()] };
        let work_pos = if work_spots.is_empty() { home } else { work_spots[idx % work_spots.len()] };
        let leisure_pos = leisure_spots[idx % leisure_spots.len()];
        let mut em = sim.world_mut().entity_mut(entity);
        em.insert((
            NpcSchedule { work_pos, leisure_pos, bed_pos, night_watch },
            Home(bed_pos),
        ));
    }
}

/// Spawn harvestable trees, bamboo groves, boulders, ore veins, and jade seams across a local map.
pub fn populate_resource_nodes(sim: &mut Simulation, province: ClimateProvince, count: usize, rng: &mut SimRng) {
    let (w, h) = (sim.tile_map().width(), sim.tile_map().height());
    let specs: &[(&str, &str, &str)] = match province {
        ClimateProvince::CentralJadePlains => &[
            ("tree", "pine_wood", "raw_timber_log"),
            ("bamboo_grove", "bamboo", "raw_bamboo_culm"),
            ("stone_outcrop", "limestone", "raw_stone_chunk"),
            ("ore_vein", "iron", "spirit_iron_ore"),
            ("herb_patch", "spirit_fungus", "lingzhi"),
            ("herb_patch", "spirit_fungus", "blood_ginseng"),
        ],
        ClimateProvince::WesternSaltDesert => &[
            ("stone_outcrop", "sandstone", "raw_stone_chunk"),
            ("jade_seam", "spirit_jade", "raw_jade_boulder"),
            ("ore_vein", "copper", "spirit_iron_ore"),
            ("tree", "ironwood", "raw_timber_log"),
            ("herb_patch", "spirit_fungus", "dried_spirit_herb"),
        ],
        ClimateProvince::NorthernFrozenPeaks => &[
            ("tree", "pine_wood", "raw_timber_log"),
            ("jade_seam", "frost_jade", "raw_jade_boulder"),
            ("stone_outcrop", "stone", "raw_stone_chunk"),
            ("ore_vein", "iron", "spirit_iron_ore"),
            ("herb_patch", "spirit_jade", "frost_lotus"),
        ],
        ClimateProvince::SouthernMiasmaRainforest => &[
            ("bamboo_grove", "bamboo", "raw_bamboo_culm"),
            ("tree", "ironwood", "raw_timber_log"),
            ("stone_outcrop", "limestone", "raw_stone_chunk"),
            ("herb_patch", "spirit_fungus", "blood_ginseng"),
            ("herb_patch", "spirit_fungus", "lingzhi"),
        ],
        ClimateProvince::SunderedHeavenfallBadlands => &[
            ("stone_outcrop", "basalt", "raw_stone_chunk"),
            ("ore_vein", "star_iron", "spirit_iron_ore"),
            ("ore_vein", "iron", "spirit_iron_ore"),
            ("jade_seam", "spirit_jade", "raw_jade_boulder"),
            ("herb_patch", "spirit_fungus", "dried_spirit_herb"),
        ],
        ClimateProvince::EasternDragonSea => &[
            ("bamboo_grove", "bamboo", "raw_bamboo_culm"),
            ("tree", "wood", "raw_timber_log"),
            ("stone_outcrop", "limestone", "raw_stone_chunk"),
            ("jade_seam", "spirit_jade", "raw_jade_boulder"),
            ("herb_patch", "spirit_jade", "frost_lotus"),
        ],
    };

    let mut placed = 0;
    for _ in 0..count * 12 {
        if placed >= count {
            break;
        }
        let x = rng.range_inclusive(2, (w - 3).max(2));
        let y = rng.range_inclusive(2, (h - 3).max(2));
        let p = GridPos::new(x, y);
        if sim.tile_map().get(p) != Tile::Floor {
            continue;
        }
        let occupied = sim.world().iter_entities().any(|e| {
            e.get::<GridPos>().copied() == Some(p)
                && (e.get::<BlocksMovement>().is_some() || e.get::<PlacedFurniture>().is_some() || e.get::<PlacedStructure>().is_some())
        });
        if occupied {
            continue;
        }
        let (kind, mat, yitem) = specs[placed % specs.len()];
        let rem = rng.range_inclusive(2, 4) as u8;
        spawn_harvest_node(sim.world_mut(), kind, mat, yitem, rem, p);
        placed += 1;
    }
}

fn stock_furniture_chest(sim: &mut Simulation, chest: Entity, pool: &[&str], rng: &mut SimRng) {
    let pick = pool[rng.below(pool.len() as u32) as usize];
    if !sim.content().items.contains_key(pick) {
        return;
    }
    if let Ok(item) = sim.spawn_item(pick, GridPos::new(1, 1)) {
        if let Ok(mut e) = sim.world_mut().get_entity_mut(item) {
            e.remove::<GridPos>();
        }
        if let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(chest) {
            inv.items.push(item);
        }
    }
}

/// Sprite tags for `PlacedFurniture` (material tinting + open door override) and `HarvestableNode`.
pub fn sprite_tags_for_furniture(reg: &ContentRegistry, pf: &PlacedFurniture) -> Vec<String> {
    mat_ramp_tag(reg, &pf.material)
}

pub fn sprite_tags_for_material_item(reg: &ContentRegistry, inst: Option<&ItemInstance>, kind_id: &str) -> Vec<String> {
    if let Some(mat_id) = inst.and_then(|i| i.material_id.as_deref()) {
        return mat_ramp_tag(reg, mat_id);
    }
    if let Some(def) = reg.items.get(kind_id)
        && (kind_id == "timber_plank"
            || kind_id == "cut_stone_block"
            || kind_id == "metal_ingot"
            || kind_id == "cloth_bolt"
            || kind_id == "polished_jade_slab"
            || kind_id == "furniture_kit"
            || kind_id == "raw_timber_log"
            || kind_id == "raw_bamboo_culm"
            || kind_id == "raw_stone_chunk"
            || kind_id == "raw_jade_boulder"
            || kind_id == "raw_spirit_silk")
    {
        return mat_ramp_tag(reg, &def.material);
    }
    Vec::new()
}

pub fn sprite_tags_for_harvest_node(reg: &ContentRegistry, hn: &HarvestableNode) -> Vec<String> {
    mat_ramp_tag(reg, &hn.material)
}

/// Used when bumping into a tile: opens an unlocked closed `PlacedFurniture` door automatically.
pub fn try_bump_open_door(world: &mut World, actor: Entity, pos: GridPos) -> Option<String> {
    let door = world.iter_entities().find_map(|e| {
        let p = e.get::<GridPos>().copied()?;
        let pf = e.get::<PlacedFurniture>()?;
        let is_door = world
            .resource::<ContentRegistry>()
            .furniture
            .get(&pf.def_id)
            .is_some_and(|d| d.category == FurnitureCategory::Door);
        (p == pos && is_door && pf.closed).then_some((e.id(), pf.locked))
    })?;
    let (door_e, locked) = door;
    let is_player = world.get::<DirectPlayerControl>(actor).is_some();
    if locked {
        let has_key = is_player && crate::crime_justice::player_has_item_kind(world, actor, "iron_prison_key");
        if !has_key {
            return Some(if is_player {
                "The door is bolted shut! Find a yamen master key or wait out the Gong Alarm.".to_string()
            } else {
                String::new()
            });
        }
        if let Some(mut pf) = world.get_mut::<PlacedFurniture>(door_e) {
            pf.locked = false;
            pf.closed = false;
        }
        if let Some(mut app) = world.get_mut::<Appearance>(door_e) {
            app.sprite = Some("furn_door_open".to_string());
        }
        world.entity_mut(door_e).remove::<BlocksMovement>();
        crate::systems::invalidate_all_viewsheds(world);
        return Some("Your yamen master key silently unbolts the locked shutter!".to_string());
    }
    if let Some(mut pf) = world.get_mut::<PlacedFurniture>(door_e) {
        pf.closed = false;
    }
    if let Some(mut app) = world.get_mut::<Appearance>(door_e) {
        app.sprite = Some("furn_door_open".to_string());
    }
    world.entity_mut(door_e).remove::<BlocksMovement>();
    crate::systems::invalidate_all_viewsheds(world);
    Some(if is_player {
        "You push the door open.".to_string()
    } else {
        String::new()
    })
}

/// Set of positions holding a closed opaque `PlacedFurniture` door or screen for FOV computation.
pub fn closed_opaque_furniture_cells(world: &World) -> std::collections::BTreeSet<GridPos> {
    let reg = world.resource::<ContentRegistry>();
    let mut set = std::collections::BTreeSet::new();
    for er in world.iter_entities() {
        if let (Some(p), Some(pf)) = (er.get::<GridPos>(), er.get::<PlacedFurniture>())
            && reg
                .furniture
                .get(&pf.def_id)
                .is_some_and(|d| d.blocks_sight_when_closed && (d.category != FurnitureCategory::Door || pf.closed))
        {
            set.insert(*p);
        }
    }
    set
}

fn furniture_at_or_adjacent(world: &mut World, ppos: GridPos, target_sid: u64) -> Result<(Entity, GridPos, PlacedFurniture), String> {
    let mut q = world.query::<(Entity, &StableId, &GridPos, &PlacedFurniture)>();
    q.iter(world)
        .find(|(_, sid, pos, _)| sid.0 == target_sid && pos.chebyshev(ppos) <= 1)
        .map(|(e, _, pos, pf)| (e, *pos, pf.clone()))
        .ok_or_else(|| "Stand next to that fixture to interact with it.".to_string())
}

fn any_faction_witness_sees(world: &mut World, faction: &str, player_pos: GridPos) -> bool {
    let mut q = world.query_filtered::<(&Faction, Option<&Viewshed>, &GridPos), (With<BlocksMovement>, Without<Dead>)>();
    q.iter(world).any(|(f, vs, pos)| {
        f.0 == faction
            && pos.chebyshev(player_pos) <= 12
            && vs.is_some_and(|v| v.visible.contains(player_pos))
    })
}

fn turn_nearby_faction_hostile(world: &mut World, faction: &str, origin: GridPos) {
    let witnesses: Vec<Entity> = {
        let mut q = world.query_filtered::<(Entity, &Faction, &GridPos), (With<NeutralAi>, Without<Dead>)>();
        q.iter(world)
            .filter(|(_, f, pos)| f.0 == faction && pos.chebyshev(origin) <= 16)
            .map(|(e, ..)| e)
            .collect()
    };
    for e in witnesses {
        world.entity_mut(e).remove::<NeutralAi>().insert(HostileAi);
    }
}

fn detonate_chest_trap(world: &mut World, actor: Entity, pos: GridPos, trap: ChestTrapKind, owner: Option<&str>) -> String {
    match trap {
        ChestTrapKind::PoisonNeedle => {
            if let Some(mut hp) = world.get_mut::<Health>(actor) {
                hp.current = (hp.current - 5).max(1);
            }
            if let Some(mut ps) = world.get_mut::<PersonaStats>(actor) {
                ps.sanity = ps.sanity.saturating_sub(4);
            }
            "SNAP! A hidden Poison-Needle Spring punctures your wrist! (-5 HP)".to_string()
        }
        ChestTrapKind::ThunderTalisman => {
            if let Some(mut hp) = world.get_mut::<Health>(actor) {
                hp.current = (hp.current - 8).max(1);
            }
            "BOOM! A Thunder-Seal Trap detonates in violet sparks! (-8 HP)".to_string()
        }
        ChestTrapKind::NumbingMiasma => {
            let _ = crate::meridians::injure_specific_part_kind(world, actor, &["arm", "hand"]);
            if let Some(mut en) = world.get_mut::<Energy>(actor) {
                en.current -= 100;
            }
            "HISSS! Numbing-Miasma fumes erupt from the clasp, locking your arm!".to_string()
        }
        ChestTrapKind::SoulAlarmBell => {
            if let Some(fac) = owner {
                turn_nearby_faction_hostile(world, fac, pos);
                crate::social::add_reputation(world, fac, -15);
            }
            "CLANG! A Soul-Alarm Bell chimes across the ward, guards rush toward you!".to_string()
        }
    }
}

impl Simulation {
    /// Reveal any concealed `secret_trapdoor` within Chebyshev distance 2 of the player.
    pub fn search_nearby_secrets(&mut self) -> Result<String, String> {
        self.search_nearby_secrets_inner(true)
    }

    pub(crate) fn search_nearby_secrets_inner(&mut self, record: bool) -> Result<String, String> {
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let hidden: Vec<(Entity, String)> = self
            .world_mut()
            .query::<(Entity, &GridPos, &mut PlacedFurniture)>()
            .iter(self.world())
            .filter(|(_, p, pf)| pf.concealed && p.chebyshev(ppos) <= 2)
            .map(|(e, _, pf)| (e, pf.def_id.clone()))
            .collect();
        let count = hidden.len();
        for (e, _) in hidden {
            if let Some(mut pf) = self.world_mut().get_mut::<PlacedFurniture>(e) {
                pf.concealed = false;
            }
        }
        if record {
            self.push_replay(ReplayCommand::SearchTrapdoors);
        }
        let msg = if count > 0 {
            format!("Tapping the flagstones reveals {count} concealed cellar trapdoor(s)!")
        } else {
            "You tap along the floor and walls, finding no hidden mechanisms nearby.".to_string()
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Harvest an adjacent tree, bamboo grove, boulder, ore vein, or jade seam.
    pub fn harvest_node(&mut self, node: Entity) -> Result<String, String> {
        let sid = self.world().get::<StableId>(node).map(|s| s.0).ok_or("Invalid resource node.")?;
        self.harvest_node_inner(sid, true)
    }

    pub(crate) fn harvest_node_inner(&mut self, target_sid: u64, record: bool) -> Result<String, String> {
        if self.in_overworld_map() {
            return Err("Step onto a local parcel first.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let (node_e, node_pos, data) = self
            .world_mut()
            .query::<(Entity, &StableId, &GridPos, &HarvestableNode)>()
            .iter(self.world())
            .find(|(_, sid, pos, _)| sid.0 == target_sid && pos.chebyshev(ppos) <= 1)
            .map(|(e, _, pos, h)| (e, *pos, h.clone()))
            .ok_or_else(|| "Stand next to the tree, rock, or ore vein to harvest it.".to_string())?;

        let g_skill = match data.node_kind.as_str() {
            "herb_patch" => SkillId::Herbalism,
            "ore_vein" | "jade_seam" | "stone_outcrop" => SkillId::Mining,
            "fishing_spot" => SkillId::Fishing,
            _ => SkillId::Logging,
        };
        let g_pwr = crate::skills::effective_skill_power(skill_level(self.world(), player, g_skill));
        let bonus_yield = self.world_mut().resource_mut::<SimRng>().chance((12 + g_pwr * 3).clamp(10, 85) as u32);
        let qty = if bonus_yield { 2 } else { 1 };
        let use_mat = data.node_kind != "herb_patch";
        let spawn_id = if self.content().items.contains_key(&data.yield_item) {
            data.yield_item.as_str()
        } else {
            "lingzhi"
        };
        let item_base_name = self.content().items[spawn_id].name.clone();
        let mat_name = self
            .content()
            .materials
            .get(&data.material)
            .map_or(data.material.as_str(), |m| m.name.as_str())
            .to_string();
        for _ in 0..qty {
            if let Ok(item_e) = self.spawn_item(spawn_id, ppos) {
                if use_mat {
                    if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(item_e) {
                        inst.material_id = Some(data.material.clone());
                    }
                    if let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(item_e) {
                        dn.0 = format!("{mat_name} {item_base_name}");
                    }
                }
                if let Ok(mut e) = self.world_mut().get_entity_mut(item_e) {
                    e.remove::<GridPos>();
                }
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                    inv.items.push(item_e);
                }
            }
        }
        // Small chance for Miners to uncover a raw spirit stone inside ore/jade seams.
        let mut extra_note = String::new();
        if matches!(data.node_kind.as_str(), "ore_vein" | "jade_seam")
            && self.world_mut().resource_mut::<SimRng>().chance((8 + g_pwr).min(35) as u32)
            && self.content().items.contains_key("spirit_stone")
            && let Ok(st_e) = self.spawn_item("spirit_stone", ppos)
        {
            if let Ok(mut e) = self.world_mut().get_entity_mut(st_e) {
                e.remove::<GridPos>();
            }
            if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                inv.items.push(st_e);
            }
            extra_note = " + 1 bonus spirit stone!".to_string();
        }

        practice(self.world_mut(), player, g_skill, 2);
        practice(self.world_mut(), player, SkillId::HeavyImpact, 1);
        crate::cultivation::gain_body_exp(self.world_mut(), player, 2);
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_HARVESTED_NODE);

        let exhausted = data.remaining <= 1;
        if exhausted {
            if self.world().get_entity(node_e).is_ok() {
                self.world_mut().despawn(node_e);
            }
        } else if let Some(mut hn) = self.world_mut().get_mut::<HarvestableNode>(node_e) {
            hn.remaining -= 1;
        }
        if record {
            self.push_replay(ReplayCommand::HarvestNode(target_sid));
        }
        let item_label = self
            .content()
            .items
            .get(spawn_id)
            .map_or_else(|| spawn_id.to_string(), |i| i.name.clone());
        let suffix = if exhausted { " (exhausted)" } else { "" };
        let disp_name = if use_mat {
            format!("{mat_name} {item_label}")
        } else {
            item_label.clone()
        };
        let qty_str = if qty > 1 { format!("{qty}× ") } else { String::new() };
        let msg = format!("Harvested {qty_str}{disp_name} at [{},{}]{extra_note}{suffix}.", node_pos.x, node_pos.y);
        self.world_mut()
            .resource_mut::<crate::scene_popups::ScenePopupQueue>()
            .push_floating(node_pos, format!("+{qty} {item_label}"), "loot");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Fish at an adjacent water tile (`CanalWater` / `SwiftRiver` / `HotSpring`) using a fishing rod or bare hands.
    pub fn fish_at_water(&mut self, water_pos: GridPos) -> Result<String, String> {
        self.fish_at_water_inner(water_pos, true)
    }

    pub(crate) fn fish_at_water_inner(&mut self, water_pos: GridPos, record: bool) -> Result<String, String> {
        if self.in_overworld_map() {
            return Err("Enter a local river or canal parcel first.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        if ppos.chebyshev(water_pos) > 1 {
            return Err("Stand beside the water bank to cast your line.".to_string());
        }
        let tile = self.tile_map().get(water_pos);
        if !matches!(tile, Tile::CanalWater | Tile::SwiftRiver | Tile::HotSpring) {
            return Err("That tile is not fishable water.".to_string());
        }
        let has_rod = self.world().get::<Inventory>(player).is_some_and(|inv| {
            inv.items.iter().any(|e| self.world().get::<ItemKind>(*e).is_some_and(|k| k.0 == "bamboo_fishing_rod"))
        }) || self.world().get::<Body>(player).is_some_and(|b| {
            b.equipped().any(|e| self.world().get::<ItemKind>(e).is_some_and(|k| k.0 == "bamboo_fishing_rod"))
        });
        let fish_lv = skill_level(self.world(), player, SkillId::Fishing);
        let pwr = crate::skills::effective_skill_power(fish_lv);
        let catch_chance = (if has_rod { 58 } else { 32 } + pwr * 2).min(95) as u32;
        self.world_mut().resource_mut::<crate::systems::GameTime>().ticks += 15;
        practice(self.world_mut(), player, SkillId::Fishing, if has_rod { 4 } else { 2 });

        let roll = self.world_mut().resource_mut::<SimRng>().range_inclusive(1, 100) as u32;
        let msg = if roll <= catch_chance {
            let rare_roll = self.world_mut().resource_mut::<SimRng>().range_inclusive(1, 100) as u32;
            let caught_id = if rare_roll <= (6 + pwr).min(30) as u32 && self.content().items.contains_key("golden_whisker_catfish") {
                "golden_whisker_catfish"
            } else if rare_roll <= 12 && self.content().items.contains_key("storage_pouch") {
                "storage_pouch"
            } else if self.content().items.contains_key("spirit_carp") {
                "spirit_carp"
            } else {
                "meat_bun"
            };
            let cname = self.content().items.get(caught_id).map_or(caught_id, |d| d.name.as_str()).to_string();
            if let Some(ie) = crate::items::spawn_standard_item(self.world_mut(), caught_id)
                && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
            {
                inv.items.push(ie);
            }
            self.world_mut().resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(ppos, format!("+{cname}"), "loot");
            let method = if has_rod { "Your bamboo rod bends, " } else { "Lunging bare-handed into the ripples, " };
            format!("{method} you land a {cname}!")
        } else {
            let hint = if has_rod { "" } else { " (Craft a fishing rod to improve odds.)" };
            format!("The water ripples quietly; nothing bites this cast.{hint}")
        };
        if record {
            self.push_replay(ReplayCommand::FishAtWater(water_pos));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Perform an action on an adjacent/underfoot `PlacedFurniture` (`StableId`), or `ExitBasement`.
    pub fn furniture_action(&mut self, target_sid: u64, act: FurnitureAction) -> Result<String, String> {
        self.furniture_action_inner(target_sid, act, true)
    }

    pub(crate) fn furniture_action_inner(&mut self, target_sid: u64, act: FurnitureAction, record: bool) -> Result<String, String> {
        if self.in_overworld_map() {
            return Err("Enter a local map first.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let reg = self.content().clone();

        if act == FurnitureAction::ExitBasement {
            let ret = self
                .world_mut()
                .resource_mut::<WorldState>()
                .basement_return
                .take()
                .ok_or("You are not inside an underground cellar.")?;
            let (bid, return_pos, surface_snap) = ret;
            let (travellers, basement_snap) = self.capture_and_despawn_non_travellers(player);
            self.world_mut().resource_mut::<WorldState>().basements.insert(bid, basement_snap);

            self.restore_site_snapshot(surface_snap, &travellers, return_pos);
            crate::poi_directory::reset_floor_directory(self.world_mut());
            if record {
                self.push_replay(ReplayCommand::FurnitureAct { target: target_sid, act });
            }
            let msg = "You climb back up the cellar trapdoor to the surface.".to_string();
            push_log(self.world_mut(), msg.clone());
            return Ok(msg);
        }

        let (fe, fpos, pf) = furniture_at_or_adjacent(self.world_mut(), ppos, target_sid)?;
        let def = reg
            .furniture
            .get(&pf.def_id)
            .cloned()
            .ok_or("Unknown furniture type.")?;

        let msg = match act {
            FurnitureAction::ToggleDoor => {
                if def.category != FurnitureCategory::Door {
                    return Err("That fixture is not a door.".to_string());
                }
                let next_closed = !pf.closed;
                if let Some(mut comp) = self.world_mut().get_mut::<PlacedFurniture>(fe) {
                    comp.closed = next_closed;
                }
                if let Some(mut app) = self.world_mut().get_mut::<Appearance>(fe) {
                    app.sprite = Some(if next_closed { def.sprite.clone() } else { "furn_door_open".to_string() });
                }
                if next_closed {
                    self.world_mut().entity_mut(fe).insert(BlocksMovement);
                } else {
                    self.world_mut().entity_mut(fe).remove::<BlocksMovement>();
                }
                crate::systems::invalidate_all_viewsheds(self.world_mut());
                self.refresh_vision();
                if next_closed {
                    "You shut the chamber door.".to_string()
                } else {
                    "You swing the chamber door open.".to_string()
                }
            }
            FurnitureAction::OpenChest => {
                if def.category != FurnitureCategory::Storage {
                    return Err("That fixture has no storage compartment.".to_string());
                }
                let mut note = String::new();
                let mut trap_was_alarm = false;
                if pf.trap_armed && let Some(trap) = pf.trap {
                    if let Some(mut comp) = self.world_mut().get_mut::<PlacedFurniture>(fe) {
                        comp.trap_armed = false;
                    }
                    trap_was_alarm = trap == ChestTrapKind::SoulAlarmBell;
                    note = format!("{} ", detonate_chest_trap(self.world_mut(), player, fpos, trap, pf.owner_faction.as_deref()));
                }
                let items: Vec<Entity> = self
                    .world()
                    .get::<Inventory>(fe)
                    .map(|i| i.items.clone())
                    .unwrap_or_default();
                let count = items.len();
                if let Some(mut cinv) = self.world_mut().get_mut::<Inventory>(fe) {
                    cinv.items.clear();
                }
                for &it in &items {
                    if let Some(fac) = pf.owner_faction.as_deref()
                        && let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(it)
                    {
                        inst.stolen_from = Some(fac.to_string());
                    }
                }
                if let Some(mut pinv) = self.world_mut().get_mut::<Inventory>(player) {
                    pinv.items.extend(items);
                }
                if let Some(fac) = pf.owner_faction.as_deref()
                    && (trap_was_alarm || (count > 0 && any_faction_witness_sees(self.world_mut(), fac, ppos)))
                {
                    let alarm_txt = crate::crime_justice::report_witnessed_crime(
                        self,
                        fac,
                        ppos,
                        &format!("Looting {}", def.name),
                        50,
                        2,
                    );
                    crate::social::add_reputation(self.world_mut(), fac, -20);
                    crate::cultivation::add_heart_demon(self.world_mut(), player, 5, -8);
                    note.push_str(&format!("{alarm_txt} "));
                }
                if count == 0 {
                    format!("{note}The {} is empty.", def.name)
                } else {
                    format!("{note}You loot {count} item(s) from the {}.", def.name)
                }
            }
            FurnitureAction::DisarmTrap => {
                if !pf.trap_armed || pf.trap.is_none() {
                    return Err("You find no armed trap on this fixture.".to_string());
                }
                let tamer = skill_level(self.world(), player, SkillId::FurnaceTamer) as i32;
                let stealth = skill_level(self.world(), player, SkillId::BreathStealth) as i32;
                let wit = self.world().get::<PersonaStats>(player).map_or(50, |p| p.wit as i32) / 10;
                let roll = self.world_mut().resource_mut::<SimRng>().range_inclusive(1, 20);
                let total = roll + tamer * 3 + stealth * 3 + wit;
                practice(self.world_mut(), player, SkillId::BreathStealth, 1);
                if total >= 16 {
                    if let Some(mut comp) = self.world_mut().get_mut::<PlacedFurniture>(fe) {
                        comp.trap_armed = false;
                        comp.trap = None;
                    }
                    format!("With steady fingers you unhook the hidden trap cleanly (roll {total} vs DC 16)!")
                } else {
                    let trap = pf.trap.expect("checked");
                    if let Some(mut comp) = self.world_mut().get_mut::<PlacedFurniture>(fe) {
                        comp.trap_armed = false;
                    }
                    format!("Your probe slips (roll {total})! {}", detonate_chest_trap(self.world_mut(), player, fpos, trap, pf.owner_faction.as_deref()))
                }
            }
            FurnitureAction::RigTrap => {
                if def.category != FurnitureCategory::Storage {
                    return Err("Only storage chests can be rigged with traps.".to_string());
                }
                let catalyst = self.world().get::<Inventory>(player).and_then(|inv| {
                    inv.items.iter().copied().find_map(|ie| {
                        let k = self.world().get::<ItemKind>(ie)?.0.as_str();
                        match k {
                            "flying_needle" => Some((ie, ChestTrapKind::PoisonNeedle)),
                            "thunder_talisman" => Some((ie, ChestTrapKind::ThunderTalisman)),
                            _ => None,
                        }
                    })
                });
                let (cat_e, kind) = catalyst.ok_or("Need a flying_needle or thunder_talisman in pack to rig a chest trap.")?;
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                    inv.items.retain(|&x| x != cat_e);
                }
                if self.world().get_entity(cat_e).is_ok() {
                    self.world_mut().despawn(cat_e);
                }
                if let Some(mut comp) = self.world_mut().get_mut::<PlacedFurniture>(fe) {
                    comp.trap = Some(kind);
                    comp.trap_armed = true;
                }
                format!("Rigged {} with a hidden {}!", def.name, kind.label())
            }
            FurnitureAction::RestBed => {
                if def.category != FurnitureCategory::Bed {
                    return Err("That is not a bed.".to_string());
                }
                let heal = 4 + def.comfort / 2;
                let qi_add = 5 + def.comfort;
                if let Some(mut hp) = self.world_mut().get_mut::<Health>(player) {
                    hp.current = (hp.current + heal).min(hp.max);
                }
                if let Some(mut qi) = self.world_mut().get_mut::<Qi>(player) {
                    qi.current = (qi.current + qi_add).min(qi.max);
                }
                if let Some(mut ps) = self.world_mut().get_mut::<PersonaStats>(player) {
                    ps.sanity = ps.sanity.saturating_add(4).min(100);
                }
                let d_lv = skill_level(self.world(), player, SkillId::DreamCultivation);
                let d_pwr = crate::skills::effective_skill_power(d_lv);
                practice(self.world_mut(), player, SkillId::DreamCultivation, 4);
                crate::skills::grant_inspiration(self.world_mut(), player, 150 + d_pwr as u32 * 15);
                if let Some(mut ap) = self.world_mut().get_resource_mut::<crate::ascension_paths::AscensionPathsState>() {
                    ap.soul.soul_exp = ap.soul.soul_exp.saturating_add(10 + d_pwr * 2);
                }
                if d_lv >= 25 {
                    let _ = crate::skills::trigger_fortuitous_encounter(
                        self.world_mut(),
                        player,
                        crate::skills::FortuitousTrigger::TabletDream,
                    );
                }
                format!("You rest cleanly upon the {} (+{heal} HP, +{qi_add} Qi, Lucid Dream Inspiration!).", def.name)
            }
            FurnitureAction::SoakBath => {
                if def.category != FurnitureCategory::Bath {
                    return Err("That fixture is not a soaking tub.".to_string());
                }
                crate::swimming::apply_bathhouse_soak(self.world_mut(), player);
                format!("You soak in the steaming {}, Radiant Spring Glow restores your spirit!", def.name)
            }
            FurnitureAction::EnterTrapdoor => {
                if def.category != FurnitureCategory::Trapdoor {
                    return Err("That is not a cellar trapdoor.".to_string());
                }
                if self.world().resource::<WorldState>().basement_return.is_some() {
                    return Err("You are already inside an underground cellar.".to_string());
                }
                let bid = match pf.basement_id {
                    Some(id) => id,
                    None => {
                        let id = {
                            let mut ws = self.world_mut().resource_mut::<WorldState>();
                            let i = ws.next_basement_id;
                            ws.next_basement_id = i.saturating_add(1);
                            i
                        };
                        if let Some(mut comp) = self.world_mut().get_mut::<PlacedFurniture>(fe) {
                            comp.basement_id = Some(id);
                            comp.concealed = false;
                        }
                        id
                    }
                };
                if let Some(mut comp) = self.world_mut().get_mut::<PlacedFurniture>(fe) {
                    comp.concealed = false;
                }
                let existing_basement = self.world_mut().resource_mut::<WorldState>().basements.remove(&bid);
                let (travellers, surface_snap) = self.capture_and_despawn_non_travellers(player);
                self.world_mut().resource_mut::<WorldState>().basement_return = Some((bid, fpos, surface_snap));
                match existing_basement {
                    Some(bsnap) => {
                        self.restore_site_snapshot(bsnap, &travellers, GridPos::new(14, 10));
                    }
                    None => {
                        self.build_fresh_basement(bid, &travellers, pf.owner_faction.as_deref());
                    }
                }
                crate::poi_directory::reset_floor_directory(self.world_mut());
                format!("You descend the hidden ladder beneath the {} into Basement Vault #{bid}!", def.name)
            }
            FurnitureAction::ClaimWithTicket => {
                let ticket = self.world().get::<Inventory>(player).and_then(|inv| {
                    inv.items.iter().copied().find(|&ie| self.world().get::<ItemKind>(ie).is_some_and(|k| k.0 == "town_furniture_ticket"))
                }).ok_or("Need a Town Steward's Claim Ticket in pack to legally requisition town furniture.")?;
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                    inv.items.retain(|&x| x != ticket);
                }
                if self.world().get_entity(ticket).is_ok() {
                    self.world_mut().despawn(ticket);
                }
                self.pack_furniture_into_inventory(fe, &def.id, &pf.material, player);
                format!("Stamping your Steward's Ticket, you legally pack the {} ({})!", def.name, pf.material)
            }
            FurnitureAction::StealOrSmash => {
                let stolen = pf.owner_faction.clone();
                if let Some(fac) = stolen.as_deref()
                    && any_faction_witness_sees(self.world_mut(), fac, ppos)
                {
                    // Phase 4 Fix: witnessed theft NEVER auto-pockets the furniture!
                    crate::social::add_reputation(self.world_mut(), fac, -20);
                    crate::cultivation::add_heart_demon(self.world_mut(), player, 6, -6);
                    let alarm_txt = crate::crime_justice::report_witnessed_crime(
                        self,
                        fac,
                        fpos,
                        &format!("Attempted theft of {}", def.name),
                        45,
                        2,
                    );
                    format!("STOP, THIEF! Witnesses catch you prying at the {} before you can haul it off! {alarm_txt}", def.name)
                } else {
                    let prev_ids: BTreeSet<Entity> = self
                        .world()
                        .get::<Inventory>(player)
                        .map(|i| i.items.iter().copied().collect())
                        .unwrap_or_default();
                    self.pack_furniture_into_inventory(fe, &def.id, &pf.material, player);
                    if let Some(fac) = stolen.as_deref() {
                        let new_items: Vec<Entity> = self
                            .world()
                            .get::<Inventory>(player)
                            .map(|i| {
                                i.items
                                    .iter()
                                    .copied()
                                    .filter(|e| !prev_ids.contains(e))
                                    .collect()
                            })
                            .unwrap_or_default();
                        for ne in new_items {
                            if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(ne) {
                                inst.stolen_from = Some(fac.to_string());
                            }
                        }
                        practice(self.world_mut(), player, SkillId::BreathStealth, 2);
                        format!("Under cover of shadow you dismantle and pocket the {} unseen (marked [STOLEN])!", def.name)
                    } else {
                        format!("Packed your {} ({}) into your inventory.", def.name, pf.material)
                    }
                }
            }
            FurnitureAction::MuffleAlarmGong | FurnitureAction::RingAlarmGong => {
                if !crate::crime_justice::is_alarm_gong_def(&def.id) {
                    return Err("That fixture is not an alarm gong or law bell.".to_string());
                }
                self.alarm_gong_action_inner(fe, fpos, &def.id, pf.owner_faction.as_deref(), act)
            }
            FurnitureAction::UnlockWithKey => {
                if def.category != FurnitureCategory::Door {
                    return Err("That fixture is not a locked door.".to_string());
                }
                if !pf.locked {
                    return Err("That door is not locked.".to_string());
                }
                if !crate::crime_justice::player_has_item_kind(self.world(), player, "iron_prison_key") {
                    return Err("Need a yamen spirit-iron master key to unlock bolted shutters.".to_string());
                }
                if let Some(mut comp) = self.world_mut().get_mut::<PlacedFurniture>(fe) {
                    comp.locked = false;
                    comp.closed = false;
                }
                if let Some(mut app) = self.world_mut().get_mut::<Appearance>(fe) {
                    app.sprite = Some("furn_door_open".to_string());
                }
                self.world_mut().entity_mut(fe).remove::<BlocksMovement>();
                crate::systems::invalidate_all_viewsheds(self.world_mut());
                self.refresh_vision();
                "Your yamen master key unbolts the shutter silently!".to_string()
            }
            FurnitureAction::TrainStoneLock => {
                if def.id != "stone_training_lock" {
                    return Err("That fixture is not a carved stone training lock.".to_string());
                }
                practice(self.world_mut(), player, SkillId::Weightlifting, 4);
                practice(self.world_mut(), player, SkillId::IronFist, 2);
                crate::cultivation::gain_body_exp(self.world_mut(), player, 4);
                if let Some(mut ap) = self.world_mut().get_resource_mut::<crate::ascension_paths::AscensionPathsState>() {
                    ap.tixiu.crucible_progress += 12;
                }
                if self.world_mut().resource_mut::<SimRng>().chance(20) {
                    crate::persona_stats::grow_persona_stat(
                        self.world_mut(),
                        player,
                        crate::persona_stats::PersonaAttr::Constitution,
                        1,
                        "hoisting carved stone training locks",
                    );
                }
                self.world_mut().resource_mut::<crate::systems::GameTime>().ticks += 20;
                format!("You hoist and swing the {} in thunderous arcs (+Weightlifting, +Body Crucible!).", def.name)
            }
            FurnitureAction::PrayAtAltar => {
                if def.id != "ancestral_altar" {
                    return Err("That fixture is not an ancestral incense altar.".to_string());
                }
                let incense = self.world().get::<Inventory>(player).and_then(|inv| {
                    inv.items.iter().copied().find(|&ie| self.world().get::<ItemKind>(ie).is_some_and(|k| k.0 == "soul_cleansing_incense"))
                });
                if let Some(ie) = incense {
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.retain(|&x| x != ie);
                    }
                    let _ = self.world_mut().despawn(ie);
                } else {
                    let paid = self.world_mut().get_mut::<Wallet>(player).is_some_and(|mut w| w.pay_copper_value(5));
                    if !paid {
                        return Err("Offer 5 copper or 1 sandalwood incense at the shrine altar.".to_string());
                    }
                }
                practice(self.world_mut(), player, SkillId::ShrineFaith, 4);
                crate::skills::grant_inspiration(self.world_mut(), player, 120);
                crate::skills::activate_tea_incense_buff(self.world_mut(), player, 120);
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    cult.heart_demon = cult.heart_demon.saturating_sub(10);
                }
                if self.world_mut().resource_mut::<SimRng>().chance(22) {
                    crate::persona_stats::grow_persona_stat(
                        self.world_mut(),
                        player,
                        crate::persona_stats::PersonaAttr::Fortune,
                        1,
                        "devout shrine offerings",
                    );
                }
                format!("Blue incense curls above the {}, serene clarity fills your mind (+Shrine Faith, +120 Inspiration, +40% XP buff!).", def.name)
            }
            FurnitureAction::TouchHeartMirror
            | FurnitureAction::ChannelSpiritPillar
            | FurnitureAction::CleanseAndRingBell
            | FurnitureAction::KneelIncenseBrazier
            | FurnitureAction::SweepStepDebris => {
                crate::sect_trials::handle_trial_furniture(self, player, fe, &def.id, act)?
            }
            FurnitureAction::ReadDirectorySignpost => {
                if def.id != "town_directory_signpost" {
                    return Err("That fixture is not a town directory signpost.".to_string());
                }
                crate::poi_directory::read_directory_signpost_effect(self.world_mut())
            }
            FurnitureAction::StrikeBookOfLifeAndDeath => {
                self.complete_diyu_revival()?
            }
            FurnitureAction::RestyleAtMirror => {
                self.world_mut()
                    .resource_mut::<crate::poi_directory::PoiDirectoryState>()
                    .pending_arrival_ui = Some(crate::poi_directory::ArrivalUiTrigger::OpenVanityMirror);
                "You step before the Bronze Cloud-Dragon Vanity Mirror.".to_string()
            }
            FurnitureAction::StepThroughCelestialGate => {
                self.phase8_action_inner(
                    crate::crucible_soul_depth::Phase8CultivationAction::StepThroughCelestialGate,
                    false,
                )?
            }
            FurnitureAction::DefyCelestialGate => {
                self.phase8_action_inner(
                    crate::crucible_soul_depth::Phase8CultivationAction::DefyCelestialGateEarthBound,
                    false,
                )?
            }
            FurnitureAction::ComprehendAscensionStele => {
                crate::crucible_soul_depth::comprehend_ascension_stele(self.world_mut(), player)
            }
            FurnitureAction::TemperAtGravityStele => {
                crate::crucible_soul_depth::temper_at_gravity_stele(self.world_mut(), player)
            }
            FurnitureAction::LootYaochiPeachTree
            | FurnitureAction::LootBaguaPillFurnace
            | FurnitureAction::InspectAscensionPool
            | FurnitureAction::OpenFengshenStele
            | FurnitureAction::OpenClanTrialAltar
            | FurnitureAction::InspectFieldLedger
            | FurnitureAction::TriggerAscensionRelay => {
                crate::heaven_court_depth::handle_heaven_furniture(self, player, fe, &def.id, act)?
            }
            FurnitureAction::DecodeArrayNode
            | FurnitureAction::SmashArrayNode
            | FurnitureAction::InheritanceAcceptForbidden
            | FurnitureAction::InheritanceCopyRubbing
            | FurnitureAction::InheritancePlunderRelic => {
                crate::tactical_realms::handle_secret_realm_furniture(self, player, fe, fpos, &def.id, act)?
            }
            FurnitureAction::InspectBulletinBoard => {
                let board_kind = match def.id.as_str() {
                    "town_bulletin_board" => "town_board",
                    "heavenly_bulletin_board" => "heavenly_board",
                    "sect_task_stele" => "sect_stele",
                    "teahouse_rumor_table" => "teahouse_rumor",
                    "biaoju_escort_desk" => "biaoju_desk",
                    _ => return Err("That fixture does not post contracts or commissions.".to_string()),
                };
                let added = self.discover_board_contracts(board_kind);
                self.world_mut()
                    .resource_mut::<crate::poi_directory::PoiDirectoryState>()
                    .pending_arrival_ui = Some(crate::poi_directory::ArrivalUiTrigger::OpenBulletinBoard(
                    board_kind.to_string(),
                ));
                if added > 0 {
                    format!("Examined {}, discovered {added} new posted commission(s)!", def.name)
                } else {
                    format!("Examined {}, opened posted contract board.", def.name)
                }
            }
            FurnitureAction::ExitBasement => unreachable!("handled above"),
        };

        if record {
            self.push_replay(ReplayCommand::FurnitureAct { target: target_sid, act });
        }
        push_log(self.world_mut(), msg.clone());
        crate::tutorial::tick_tutorial(self.world_mut());
        Ok(msg)
    }

    fn pack_furniture_into_inventory(&mut self, fe: Entity, def_id: &str, material_id: &str, player: Entity) {
        let chest_items: Vec<Entity> = self
            .world()
            .get::<Inventory>(fe)
            .map(|i| i.items.clone())
            .unwrap_or_default();
        if let Some(mut pinv) = self.world_mut().get_mut::<Inventory>(player) {
            pinv.items.extend(chest_items);
        }
        if self.world().get_entity(fe).is_ok() {
            self.world_mut().despawn(fe);
        }
        if self.content().items.contains_key("furniture_kit")
            && let Ok(kit) = self.spawn_item("furniture_kit", GridPos::new(1, 1))
        {
            if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(kit) {
                inst.material_id = Some(material_id.to_string());
                inst.furniture_def = Some(def_id.to_string());
            }
            let furn_name = self.content().furniture.get(def_id).map_or(def_id, |f| f.name.as_str()).to_string();
            let mat_name = self.content().materials.get(material_id).map_or(material_id, |m| m.name.as_str()).to_string();
            if let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(kit) {
                dn.0 = format!("{mat_name} {furn_name} (packed)");
            }
            if let Ok(mut ke) = self.world_mut().get_entity_mut(kit) {
                ke.remove::<GridPos>();
            }
            if let Some(mut pinv) = self.world_mut().get_mut::<Inventory>(player) {
                pinv.items.push(kit);
            }
        }
    }

    fn capture_and_despawn_non_travellers(&mut self, player: Entity) -> (BTreeSet<Entity>, SiteSnapshot) {
        let w = self.world_mut();
        let leader_id = w.get::<StableId>(player).map(|id| id.0);
        let companions: Vec<Entity> = w
            .query_filtered::<(Entity, &Companion), Without<Dead>>()
            .iter(w)
            .filter(|(_, c)| Some(c.leader) == leader_id)
            .map(|(e, _)| e)
            .collect();
        let mut travellers = BTreeSet::from([player]);
        for member in std::iter::once(player).chain(companions.iter().copied()) {
            travellers.insert(member);
            if let Some(inv) = w.get::<Inventory>(member) {
                travellers.extend(inv.items.iter().copied());
            }
            if let Some(body) = w.get::<Body>(member) {
                travellers.extend(body.equipped());
            }
        }
        let mut staying: Vec<(u64, Entity)> = w
            .query::<(Entity, &StableId)>()
            .iter(w)
            .filter(|(e, _)| !travellers.contains(e))
            .map(|(e, s)| (s.0, e))
            .collect();
        staying.sort();
        let active_entities: Vec<EntitySave> = staying.iter().map(|(id, e)| save_entity(w, *id, *e)).collect();
        for (_, e) in &staying {
            if w.get_entity(*e).is_ok() {
                w.despawn(*e);
            }
        }
        let map = w.resource::<TileMap>().clone();
        let explored = tileset_rows(&w.resource::<PlayerVision>().explored, &map);
        let snap = SiteSnapshot {
            biome: w.resource::<ActiveBiome>().0.clone(),
            zone_name: w.resource::<ZoneName>().0.clone(),
            dungeon: w.resource::<crate::dungeon::Dungeon>().clone(),
            active_map: map.to_ascii(),
            active_explored: explored,
            active_surfaces: std::mem::take(&mut *w.resource_mut::<SurfaceMap>()),
            active_entities,
        };
        (travellers, snap)
    }

    fn restore_site_snapshot(&mut self, snap: SiteSnapshot, travellers: &BTreeSet<Entity>, landing: GridPos) {
        let rows: Vec<&str> = snap.active_map.iter().map(String::as_str).collect();
        let map = TileMap::from_ascii(&rows);
        let explored = rows_to_tileset(&snap.active_explored, &map);
        let w = self.world_mut();
        w.insert_resource(ActiveBiome(snap.biome));
        w.insert_resource(ZoneName(snap.zone_name));
        w.insert_resource(snap.dungeon);
        w.insert_resource(map);
        w.insert_resource(snap.active_surfaces);
        w.resource_mut::<PlayerVision>().explored = explored;
        spawn_entities(w, &snap.active_entities);
        for &te in travellers {
            if (w.get::<DirectPlayerControl>(te).is_some() || w.get::<Companion>(te).is_some())
                && let Some(mut gp) = w.get_mut::<GridPos>(te)
            {
                *gp = landing;
            }
        }
        self.refresh_vision();
    }

    fn build_fresh_basement(&mut self, bid: u32, travellers: &BTreeSet<Entity>, owner_faction: Option<&str>) {
        let mut map = TileMap::new(28, 20, Tile::Wall);
        for y in 2..18 {
            for x in 2..26 {
                map.set(GridPos::new(x, y), Tile::WoodFloor);
            }
        }
        for y in 2..18 {
            map.set(GridPos::new(13, y), Tile::Wall);
        }
        map.set(GridPos::new(13, 10), Tile::WoodFloor);
        let stairs_up = GridPos::new(14, 10);
        map.set(stairs_up, Tile::StairsUp);

        let w = self.world_mut();
        w.insert_resource(ZoneName(format!("Secret Cellar Vault #{bid}")));
        w.insert_resource(map.clone());
        w.insert_resource(SurfaceMap::default());
        w.resource_mut::<PlayerVision>().explored = TileSet::for_map(&map);
        for &te in travellers {
            if (w.get::<DirectPlayerControl>(te).is_some() || w.get::<Companion>(te).is_some())
                && let Some(mut gp) = w.get_mut::<GridPos>(te)
            {
                *gp = stairs_up;
            }
        }
        let mut rng = SimRng::derive(self.seed() ^ (bid as u64 * 0x9E37_79B9), streams::SPAWNING + 950);
        let _ = spawn_furniture(self.world_mut(), "wine_cellar_rack", Some("wood"), GridPos::new(5, 4), owner_faction, false, None);
        let _ = spawn_furniture(self.world_mut(), "ancestral_altar", Some("ironwood"), GridPos::new(5, 14), owner_faction, false, None);
        let trap = if owner_faction.is_some() { Some(ChestTrapKind::PoisonNeedle) } else { None };
        if let Some(vault) = spawn_furniture(self.world_mut(), "iron_vault_chest", Some("bronze"), GridPos::new(22, 5), owner_faction, false, trap) {
            stock_furniture_chest(self, vault, &["mid_spirit_stone", "spirit_stone", "high_spirit_stone"], &mut rng);
        }
        self.refresh_vision();
    }
}

pub fn floor_layout_for_province(
    biome: &crate::content::BiomeDef,
    seed: u64,
    floor: u8,
    total: u8,
    province: ClimateProvince,
) -> GeneratedMap {
    floor_layout_for_site(biome, seed, floor, total, province, 2)
}

pub fn floor_layout_for_site(
    biome: &crate::content::BiomeDef,
    seed: u64,
    floor: u8,
    total: u8,
    province: ClimateProvince,
    site_span: usize,
) -> GeneratedMap {
    let _ = floor_layout;
    let mut rng = SimRng::derive(seed, streams::MAPGEN + 100 * (floor as u64 + 1));
    let mut layout = if biome.id == "jade_imperial_capital" {
        crate::mapgen::imperial_capital_metropolis(&biome.map, &mut rng)
    } else {
        match biome.map.style {
            crate::content::MapStyle::RoomsAndCorridors if floor == 0 && site_span >= 3 && biome.id == "black_wind_stronghold" => {
                crate::mapgen::sect_peaks_for_tier(&biome.map, site_span, &mut rng)
            }
            crate::content::MapStyle::RoomsAndCorridors => crate::mapgen::rooms_and_corridors(&biome.map, &mut rng),
            crate::content::MapStyle::Village => crate::mapgen::settlement_for_province(&biome.map, province, crate::content::MapStyle::Village, &mut rng),
            crate::content::MapStyle::Market => crate::mapgen::settlement_for_province(&biome.map, province, crate::content::MapStyle::Market, &mut rng),
            crate::content::MapStyle::Sect if floor == 0 => {
                let arch = crate::mapgen::sect_archetype_for(&biome.id, province, seed);
                crate::mapgen::sect_layout_for_archetype(&biome.map, site_span, arch, &mut rng)
            }
            crate::content::MapStyle::Sect => crate::mapgen::sect_courtyard(&biome.map, &mut rng),
        }
    };
    let last = layout.rooms.len().saturating_sub(1);
    if floor + 1 < total && last > 0 {
        layout.map.set(layout.rooms[last].center(), Tile::StairsDown);
    }
    if floor > 0 {
        layout.map.set(layout.rooms[0].center(), Tile::StairsUp);
    }
    layout
}
