//! Furniture, harvest node, floor architecture, schedule, resource, and wildlife spawning.

use crate::components::*;
use crate::content::{ContentRegistry, FurnitureCategory};
use crate::grid::{Direction, GridPos, Tile, TileMap};
use crate::mapgen::{BuildingRole, GeneratedMap};
use crate::rng::{SimRng, streams};
use crate::sim::{ActiveBiome, NextStableId, Simulation};
use crate::world_sim::WorldState;
use crate::worldgen::ClimateProvince;
use bevy_ecs::prelude::*;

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
            HarvestableNode {
                node_kind: node_kind.to_string(),
                material: material.to_string(),
                yield_item: yield_item.to_string(),
                remaining: remaining.max(1),
                max_remaining: remaining.max(1),
                regrow_at_tick: 0,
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
                let lantern_stand_p = GridPos::new(room.x + 2, room.y + 1);
                if is_tile_free_for_furn(sim.world(), lantern_stand_p) {
                    let _ = spawn_furniture(sim.world_mut(), "sky_lantern_stand", Some("bamboo"), lantern_stand_p, owner_faction, false, None);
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
                // Place 1 physical Living Lore prop (`ancient_era_stele` / `shattered_sect_plaque` / `temple_mural`) near plaza.
                let lore_candidates = [
                    GridPos::new(room.x + 1, room.y + room.h - 2),
                    GridPos::new(room.x + room.w - 3, room.y + room.h - 2),
                    GridPos::new(room.x + 3, room.y + 1),
                ];
                let lore_id = match (sim.seed() as usize + room.x as usize) % 3 {
                    0 => "ancient_era_stele",
                    1 => "shattered_sect_plaque",
                    _ => "temple_mural",
                };
                for lp in lore_candidates {
                    if sim.tile_map().in_bounds(lp)
                        && !matches!(sim.tile_map().get(lp), Tile::StairsDown | Tile::StairsUp | Tile::Wall)
                        && sim.tile_map().is_walkable(lp)
                        && is_tile_free_for_furn(sim.world(), lp)
                    {
                        let _ = spawn_furniture(sim.world_mut(), lore_id, None, lp, owner_faction, false, None);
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
                // Phase 2: Rainy Inn Theater props & Live Storyteller (Shuoshu).
                let mut drum_pos = None;
                for off in [(1, 0), (-1, 0), (0, -1), (1, -1)] {
                    let cand = GridPos::new(mid.x + off.0, mid.y + off.1);
                    if room.contains(cand) && try_place(sim, "storyteller_drum_stand", Some("ironwood"), cand, None).is_some() {
                        drum_pos = Some(cand);
                        break;
                    }
                }
                for off in [(-1, 0), (0, 1), (1, 1)] {
                    let cand = GridPos::new(mid.x + off.0, mid.y + off.1);
                    if room.contains(cand) && cand != drum_pos.unwrap_or(GridPos::new(-99, -99)) {
                        try_place(sim, "tavern_stool", Some("ironwood"), cand, None);
                    }
                }
                for cand in [GridPos::new(tl.x + 1, tl.y), GridPos::new(bl.x + 1, bl.y)] {
                    if room.contains(cand) {
                        try_place(sim, "clay_wine_jar", Some("stone"), cand, None);
                    }
                }
                if sim.content().creatures.contains_key("storyteller")
                    && let Some(dp) = drum_pos
                {
                    let sp_cand = [(0, -1), (1, 0), (-1, 0), (0, 1)]
                        .into_iter()
                        .map(|(dx, dy)| GridPos::new(dp.x + dx, dp.y + dy))
                        .find(|&p| {
                            room.contains(p)
                                && sim.tile_map().is_walkable(p)
                                && !sim.world().iter_entities().any(|er| {
                                    er.get::<GridPos>().copied() == Some(p)
                                        && (er.contains::<CreatureKind>()
                                            || er.get::<PlacedFurniture>().is_some_and(|pf| {
                                                sim.content()
                                                    .furniture
                                                    .get(&pf.def_id)
                                                    .is_some_and(|d| d.blocks_movement)
                                            }))
                                })
                        });
                    if let Some(sp) = sp_cand {
                        let orig_rng = sim.world().resource::<SimRng>().clone();
                        let orig_name_rng = sim.world().resource::<crate::names::NameRng>().0.clone();
                        sim.world_mut().insert_resource(rng.clone());
                        if let Ok(se) = sim.spawn_creature("storyteller", sp, false) {
                            sim.world_mut().entity_mut(se).insert(Home(sp));
                        }
                        sim.world_mut().insert_resource(orig_rng);
                        sim.world_mut().resource_mut::<crate::names::NameRng>().0 = orig_name_rng;
                    }
                }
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
                try_place(sim, "guqin_zither_stand", Some("ironwood"), br, None);
                for off in [(1, 0), (-1, 0), (0, -1), (0, 1)] {
                    let cand = GridPos::new(mid.x + off.0, mid.y + off.1);
                    if room.contains(cand) && try_place(sim, "weiqi_stone_board", Some("limestone"), cand, None).is_some() {
                        break;
                    }
                }
                if sim.content().creatures.contains_key("hidden_sweeper_monk") && rng.chance(35) {
                    let sp_cand = [(0, 1), (1, 1), (-1, 1), (1, 0)]
                        .into_iter()
                        .map(|(dx, dy)| GridPos::new(bl.x + dx, bl.y + dy))
                        .find(|&p| {
                            room.contains(p)
                                && sim.tile_map().is_walkable(p)
                                && !sim.world().iter_entities().any(|er| {
                                    er.get::<GridPos>().copied() == Some(p)
                                        && (er.contains::<BlocksMovement>() || er.contains::<PlacedFurniture>())
                                })
                        });
                    if let Some(sp) = sp_cand {
                        let orig_rng = sim.world().resource::<SimRng>().clone();
                        let orig_name_rng = sim.world().resource::<crate::names::NameRng>().0.clone();
                        sim.world_mut().insert_resource(rng.clone());
                        if let Ok(me) = sim.spawn_creature("hidden_sweeper_monk", sp, false) {
                            sim.world_mut().entity_mut(me).insert(Home(sp));
                        }
                        sim.world_mut().insert_resource(orig_rng);
                        sim.world_mut().resource_mut::<crate::names::NameRng>().0 = orig_name_rng;
                    }
                }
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
            BuildingRole::AuctionHall => {
                if let Some(ce) = try_place(sim, "auction_velvet_curtain", Some("spirit_silk"), mid, None)
                    && let Some(mut dn) = sim.world_mut().get_mut::<DisplayName>(ce)
                {
                    dn.0 = "Velvet Auction Hall Curtain [ Step Inside ]".to_string();
                }
                if let Some(de) = try_place(sim, "auction_gavel_podium", Some("ironwood"), tl, None)
                    && let Some(mut dn) = sim.world_mut().get_mut::<DisplayName>(de)
                {
                    dn.0 = "Pavilion Consignment Desk".to_string();
                }
                try_place(sim, "street_lantern", None, tr, None);
                try_place(sim, "street_lantern", None, bl, None);
                if let Some(pe) = try_place(sim, "relic_pedestal", Some("spirit_jade"), br, None)
                    && let Some(mut dn) = sim.world_mut().get_mut::<DisplayName>(pe)
                {
                    dn.0 = "Auction Preview Pedestal".to_string();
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
            BuildingRole::AuctionHall => Some("Jade-Velvet Auction Pavilion [ Live Bidding ]"),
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
    // Ensure market hubs, Imperial Capital, and Black Wind Stronghold always feature a physical Auction Curtain.
    {
        let active_biome = sim.world().resource::<ActiveBiome>().0.clone();
        if floor == 0 && matches!(active_biome.as_str(), "market_town" | "jade_imperial_capital" | "black_wind_stronghold") {
            let has_curtain = sim
                .world()
                .iter_entities()
                .any(|e| e.get::<PlacedFurniture>().is_some_and(|p| p.def_id == "auction_velvet_curtain"));
            if !has_curtain
                && let Some(room) = layout.rooms.get(1).or_else(|| layout.rooms.first())
            {
                let mut placed_pos: Option<GridPos> = None;
                for y in room.y..(room.y + room.h) {
                    for x in room.x..(room.x + room.w) {
                        let p = GridPos::new(x, y);
                        if sim.tile_map().in_bounds(p)
                            && sim.tile_map().is_walkable(p)
                            && is_tile_free_for_furn(sim.world(), p)
                        {
                            placed_pos = Some(p);
                            break;
                        }
                    }
                    if placed_pos.is_some() {
                        break;
                    }
                }
                if let Some(cp) = placed_pos {
                    if let Some(ce) = spawn_furniture(sim.world_mut(), "auction_velvet_curtain", Some("spirit_silk"), cp, owner_faction, false, None)
                        && let Some(mut dn) = sim.world_mut().get_mut::<DisplayName>(ce)
                    {
                        dn.0 = "Velvet Auction Hall Curtain [ Step Inside ]".to_string();
                    }
                    for dir in Direction::ALL {
                        let sp = cp.step(dir);
                        if sim.tile_map().in_bounds(sp)
                            && sim.tile_map().is_walkable(sp)
                            && is_tile_free_for_furn(sim.world(), sp)
                        {
                            if let Some(se) = spawn_furniture(sim.world_mut(), "shop_signboard", Some("ironwood"), sp, owner_faction, false, None)
                                && let Some(mut dn) = sim.world_mut().get_mut::<DisplayName>(se)
                            {
                                dn.0 = "Black-Market Auction Pavilion [ Step Inside ]".to_string();
                            }
                            break;
                        }
                    }
                }
            }
        }
    }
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
    let node_count = ((layout.map.width() * layout.map.height()) / 120).clamp(32, 58) as usize;
    populate_resource_nodes(sim, province, node_count, &mut rng);
    // 3.2. Spawn ambient wildlife, roadside micro-life, and a disguised old monster on an isolated RNG stream.
    let mut life_rng = SimRng::derive(seed ^ ((layout.map.width() as u64) << 12), streams::SPAWNING + 975);
    populate_wildlife_and_microlife(sim, province, owner_faction.is_some(), &mut life_rng);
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
    let ppos = sim.player_pos();
    let is_realm = sim.biome().kind == crate::content::BiomeKind::Realm;
    let is_corridor_chokepoint = |map: &TileMap, p: GridPos| -> bool {
        let w_ok = map.is_walkable(p.step(Direction::W));
        let e_ok = map.is_walkable(p.step(Direction::E));
        let n_ok = map.is_walkable(p.step(Direction::N));
        let s_ok = map.is_walkable(p.step(Direction::S));
        (!w_ok && !e_ok) || (!n_ok && !s_ok)
    };
    // Clustered organic placement: anchor small groves/rings/veins around seed points.
    let cluster_count = (count / 4).max(1);
    for c_idx in 0..cluster_count {
        if placed >= count {
            break;
        }
        let ax = rng.range_inclusive(2, (w - 3).max(2));
        let ay = rng.range_inclusive(2, (h - 3).max(2));
        let (kind, mat, yitem) = specs[c_idx % specs.len()];
        let target_in_cluster = rng.range_inclusive(3, 5).min((count - placed) as i32);
        for _ in 0..target_in_cluster * 6 {
            if placed >= count {
                break;
            }
            let x = (ax + rng.range_inclusive(-3, 3)).clamp(2, (w - 3).max(2));
            let y = (ay + rng.range_inclusive(-3, 3)).clamp(2, (h - 3).max(2));
            let p = GridPos::new(x, y);
            let tile = sim.tile_map().get(p);
            if !matches!(tile, Tile::Floor | Tile::TallGrass) {
                continue;
            }
            if is_corridor_chokepoint(sim.tile_map(), p) {
                continue;
            }
            if ppos.is_some_and(|pp| pp.chebyshev(p) <= 2) {
                continue;
            }
            let occupied = sim.world().iter_entities().any(|e| {
                e.get::<GridPos>().copied() == Some(p)
                    && (e.get::<BlocksMovement>().is_some()
                        || e.get::<PlacedFurniture>().is_some()
                        || e.get::<PlacedStructure>().is_some()
                        || e.get::<HarvestableNode>().is_some())
            });
            if occupied {
                continue;
            }
            let rem = if is_realm { rng.range_inclusive(1, 2) } else { rng.range_inclusive(2, 4) } as u8;
            spawn_harvest_node(sim.world_mut(), kind, mat, yitem, rem, p);
            placed += 1;
        }
    }
    // Top up remainder deterministically across open ground if clustering fell short.
    for _ in 0..(count.saturating_sub(placed)) * 12 {
        if placed >= count {
            break;
        }
        let x = rng.range_inclusive(2, (w - 3).max(2));
        let y = rng.range_inclusive(2, (h - 3).max(2));
        let p = GridPos::new(x, y);
        let tile = sim.tile_map().get(p);
        if !matches!(tile, Tile::Floor | Tile::TallGrass) {
            continue;
        }
        if is_corridor_chokepoint(sim.tile_map(), p) {
            continue;
        }
        if ppos.is_some_and(|pp| pp.chebyshev(p) <= 2) {
            continue;
        }
        let occupied = sim.world().iter_entities().any(|e| {
            e.get::<GridPos>().copied() == Some(p)
                && (e.get::<BlocksMovement>().is_some()
                    || e.get::<PlacedFurniture>().is_some()
                    || e.get::<PlacedStructure>().is_some()
                    || e.get::<HarvestableNode>().is_some())
        });
        if occupied {
            continue;
        }
        let (kind, mat, yitem) = specs[placed % specs.len()];
        let rem = if is_realm { rng.range_inclusive(1, 2) } else { rng.range_inclusive(2, 4) } as u8;
        spawn_harvest_node(sim.world_mut(), kind, mat, yitem, rem, p);
        placed += 1;
    }
}

/// Populate ambient wildlife, roadside micro-life fixtures, and an optional disguised old monster.
pub fn populate_wildlife_and_microlife(
    sim: &mut Simulation,
    province: ClimateProvince,
    is_settlement: bool,
    rng: &mut SimRng,
) {
    let orig_rng = sim.world().resource::<SimRng>().clone();
    let orig_name_rng = sim.world().resource::<crate::names::NameRng>().0.clone();
    sim.world_mut().insert_resource(rng.clone());
    let (w, h) = (sim.tile_map().width(), sim.tile_map().height());
    let ppos = sim.player_pos();
    let is_open = |s: &Simulation, p: GridPos| -> bool {
        if !s.tile_map().in_bounds(p) || !matches!(s.tile_map().get(p), Tile::Floor | Tile::TallGrass | Tile::DirtTrail) {
            return false;
        }
        if ppos.is_some_and(|pp| pp.chebyshev(p) <= 2) {
            return false;
        }
        !s.world().iter_entities().any(|e| {
            e.get::<GridPos>().copied() == Some(p)
                && (e.get::<BlocksMovement>().is_some()
                    || e.get::<PlacedFurniture>().is_some()
                    || e.get::<HarvestableNode>().is_some())
        })
    };

    // 1. Ambient wildlife (4-8 creatures scaled to map size).
    let pool: &[(&str, bool)] = match province {
        ClimateProvince::NorthernFrozenPeaks => &[("mountain_crane", true), ("spirit_deer", true), ("cave_bat", false)],
        ClimateProvince::SouthernMiasmaRainforest => &[("wild_boar", true), ("canal_koi", true), ("cave_bat", false)],
        ClimateProvince::SunderedHeavenfallBadlands => &[("cave_bat", false), ("wild_boar", true)],
        _ => &[("spirit_deer", true), ("wild_boar", true), ("mountain_crane", true), ("cave_bat", false)],
    };
    let wild_target = if w * h >= 1200 { rng.range_inclusive(4, 8) as usize } else { 2 };
    let mut spawned = 0usize;
    for _ in 0..wild_target * 10 {
        if spawned >= wild_target {
            break;
        }
        let p = GridPos::new(rng.range_inclusive(2, (w - 3).max(2)), rng.range_inclusive(2, (h - 3).max(2)));
        if !is_open(sim, p) {
            continue;
        }
        let (cid, skittish) = pool[rng.below(pool.len() as u32) as usize];
        if !sim.content().creatures.contains_key(cid) {
            continue;
        }
        if let Ok(e) = sim.spawn_creature(cid, p, false) {
            sim.world_mut().entity_mut(e).insert(WildlifeAi {
                kind: cid.to_string(),
                skittish,
                fleeing_turns: 0,
                home_pos: Some(p),
                graze_cooldown: rng.range_inclusive(0, 3) as u8,
            });
            spawned += 1;
        }
    }

    // 2. Spawn canal_koi near water tiles if available.
    if sim.content().creatures.contains_key("canal_koi") {
        let water_spot = (2..(h - 2).max(3)).find_map(|y| {
            (2..(w - 2).max(3)).find_map(|x| {
                let p = GridPos::new(x, y);
                let t = sim.tile_map().get(p);
                (matches!(t, Tile::CanalWater | Tile::SwiftRiver)
                    && !sim.world().iter_entities().any(|e| e.get::<GridPos>().copied() == Some(p) && e.get::<BlocksMovement>().is_some()))
                .then_some(p)
            })
        });
        if let Some(wp) = water_spot
            && let Ok(ke) = sim.spawn_creature("canal_koi", wp, false)
        {
            sim.world_mut().entity_mut(ke).insert(WildlifeAi {
                kind: "canal_koi".to_string(),
                skittish: true,
                fleeing_turns: 0,
                home_pos: Some(wp),
                graze_cooldown: 1,
            });
        }
    }

    // 3. Roadside micro-life props (2-4 fixtures).
    let props = ["wayside_shrine", "sparring_dummy", "roadside_campfire"];
    let prop_target = if w * h >= 1200 { rng.range_inclusive(2, 4) as usize } else { 1 };
    let mut props_placed = 0usize;
    for _ in 0..prop_target * 12 {
        if props_placed >= prop_target {
            break;
        }
        let p = GridPos::new(rng.range_inclusive(2, (w - 3).max(2)), rng.range_inclusive(2, (h - 3).max(2)));
        if !is_open(sim, p) {
            continue;
        }
        let def_id = props[props_placed % props.len()];
        if sim.content().furniture.contains_key(def_id)
            && spawn_furniture(sim.world_mut(), def_id, None, p, None, false, None).is_some()
        {
            props_placed += 1;
        }
    }

    // 4. In settlements, seed 1 Disguised Old Monster.
    if is_settlement {
        for _ in 0..24 {
            let p = GridPos::new(rng.range_inclusive(3, (w - 4).max(3)), rng.range_inclusive(3, (h - 4).max(3)));
            if is_open(sim, p) {
                let _ = crate::chaos::spawn_disguised_old_monster(sim, p);
                break;
            }
        }
    }
    sim.world_mut().insert_resource(orig_rng);
    sim.world_mut().resource_mut::<crate::names::NameRng>().0 = orig_name_rng;
}

pub(super) fn stock_furniture_chest(sim: &mut Simulation, chest: Entity, pool: &[&str], rng: &mut SimRng) {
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
