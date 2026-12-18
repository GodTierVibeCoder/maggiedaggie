use super::*;
use crate::game::Game;
use sim_core::content::TechniqueEffect;
use sim_core::{Action, AdvanceOutcome, Entity, GridPos};

pub fn build_menu_snapshot(menu: &ContextMenu) -> MenuSnapshot {
    let visible = menu.visible();
    let mut rows = Vec::with_capacity(visible.len());
    for i in visible.clone() {
        let item = &menu.items[i];
        let num = (i - menu.scroll + 1) % 10;
        rows.push((format!("{num}. {}", item.label), menu.hovered == Some(i)));
    }
    let footer = (menu.items.len() > menu.max_rows).then(|| {
        format!("{}-{} of {}  (scroll for more)", visible.start + 1, visible.end, menu.items.len())
    });
    MenuSnapshot {
        kind: menu.slot.key().to_string(),
        title: menu.title.clone(),
        x: menu.origin.0,
        y: menu.origin.1,
        width: menu.width,
        row_height: menu.row_height,
        padding: MENU_PADDING,
        rows,
        footer,
    }
}

pub fn finalize_open_menu(game: &Game, ui: &mut UiState) {
    let tut = game.sim.tutorial_state();
    let tut_active = tut.active && !tut.completed;
    ui.tutorial_banner_active = tut_active;
    let override_pos = ui.menu.as_ref().and_then(|m| match m.slot {
        WindowSlot::Crafting => ui.crafting_menu_origin,
        WindowSlot::ActionMenu => ui.floating_menu_origin,
        WindowSlot::ContextPopup => ui.popup_menu_origin,
    });
    if let Some(menu) = ui.menu.as_mut() {
        menu.apply_layout_with(ui.last_window, ui.touch_mode, tut_active, override_pos);
    }
}

fn short_label(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}..", s.chars().take(max.saturating_sub(2)).collect::<String>())
    }
}

fn nearby_sealing_array(game: &Game, player_pos: GridPos, tile: GridPos) -> Option<Entity> {
    let world = game.sim.world();
    let reg = game.sim.content();
    for er in world.iter_entities() {
        if let (Some(pos), Some(pf)) = (er.get::<GridPos>(), er.get::<sim_core::components::PlacedFormation>())
            && let Some(def) = reg.formations.get(&pf.def_id)
            && def.kind == sim_core::content::FormationKind::SealingArray
            && player_pos.chebyshev(*pos) <= def.radius + 1
            && (*pos == tile || (tile == player_pos && tile.chebyshev(*pos) <= def.radius))
        {
            return Some(er.id());
        }
    }
    None
}

fn nearby_stele_at(game: &Game, player_pos: GridPos, tile: GridPos) -> Option<Entity> {
    if player_pos.chebyshev(tile) > 1 {
        return None;
    }
    game.sim.world().iter_entities().find_map(|er| {
        (er.get::<GridPos>() == Some(&tile)
            && er.get::<sim_core::components::ItemKind>().is_some_and(|k| k.0 == "sword_scar_stele"))
        .then_some(er.id())
    })
}

fn furniture_at(game: &Game, tile: GridPos) -> Option<(u64, String, sim_core::components::PlacedFurniture)> {
    game.sim.world().iter_entities().find_map(|er| {
        let pos = er.get::<GridPos>()?;
        let pf = er.get::<sim_core::components::PlacedFurniture>()?;
        if *pos != tile || pf.concealed {
            return None;
        }
        let sid = er.get::<sim_core::components::StableId>()?.0;
        let name = er
            .get::<sim_core::components::DisplayName>()
            .map_or_else(|| pf.def_id.clone(), |d| d.0.clone());
        Some((sid, name, pf.clone()))
    })
}

fn harvest_node_at(game: &Game, tile: GridPos) -> Option<(Entity, String, sim_core::components::HarvestableNode)> {
    game.sim.world().iter_entities().find_map(|er| {
        let pos = er.get::<GridPos>()?;
        let hn = er.get::<sim_core::components::HarvestableNode>()?;
        if *pos != tile || hn.remaining == 0 {
            return None;
        }
        let name = er
            .get::<sim_core::components::DisplayName>()
            .map_or_else(|| hn.node_kind.clone(), |d| d.0.clone());
        Some((er.id(), name, hn.clone()))
    })
}

fn can_possess_body(game: &Game, player: Entity, target: Entity, player_pos: GridPos, tile: GridPos) -> bool {
    if target == player || player_pos.chebyshev(tile) > 3 {
        return false;
    }
    let world = game.sim.world();
    let reg = game.sim.content();
    let nascent_ord = reg.realms.get("nascent_soul").map_or(5, |r| r.order);
    let player_ord = world
        .get::<sim_core::components::Cultivation>(player)
        .and_then(|c| reg.realms.get(&c.realm))
        .map_or(0, |r| r.order);
    if player_ord < nascent_ord || world.get::<sim_core::dungeon::RealmGuardian>(target).is_some() {
        return false;
    }
    world.get::<sim_core::components::CorpsePuppet>(target).is_some()
        || world.get::<sim_core::components::Health>(target).is_some_and(|h| h.current * 100 <= h.max * 40)
}

/// Context-sensitive root actions for a tile, organized into clean expandable subcategories.
pub fn build_tile_menu(game: &mut Game, tile: GridPos) -> Vec<MenuItem> {
    let views = game.sim.entity_views();
    let player = views.iter().find(|v| v.is_player && !v.dead);
    let mut items = Vec::new();

    if let Some(player) = player {
        if game.sim.in_overworld_map() {
            if tile == player.pos {
                items.push(MenuItem::new("Enter local area here (>)", MenuCommand::EnterLocalTile));
            }
            items.push(MenuItem::new("Toggle Sword-Flight", MenuCommand::ToggleSwordFlight));
            if tile != player.pos && game.sim.tile_map().is_walkable(tile) && game.sim.is_explored(tile) {
                items.push(MenuItem::new("March here", MenuCommand::Act(Action::TravelTo(tile))));
            }
            items.push(MenuItem::new("Overworld Sites & Fast-Travel ▸", MenuCommand::OpenOverworld));
            items.push(MenuItem::new("Inspect", MenuCommand::Inspect(tile)));
            items.push(MenuItem::new("Cancel", MenuCommand::Close));
            return items;
        }
        let creature = views.iter().find(|v| v.pos == tile && v.is_creature && !v.dead && !v.is_player && v.visible);
        let corpse = views
            .iter()
            .find(|v| v.pos == tile && v.is_creature && v.dead && !v.is_player && v.visible && game.sim.world().get::<sim_core::components::Corpse>(v.entity).is_some());
        let has_prison_door = game
            .sim
            .world()
            .iter_entities()
            .any(|e| e.contains::<sim_core::components::PrisonDoor>() && e.get::<GridPos>() == Some(&tile));
        let adj = player.pos.chebyshev(tile) == 1;
        if let Some(c) = creature {
            let is_captive = game.sim.world().get::<sim_core::components::CagedCaptive>(c.entity).is_some();
            if adj && game.sim.world().get::<sim_core::components::SentientPill>(c.entity).is_some() {
                items.push(MenuItem::new("Snatch Sentient Elixir!", MenuCommand::SnatchSentientPill(c.entity)));
            }
            if player.pos.chebyshev(tile) <= 3 && game.sim.world().get::<sim_core::components::AncientPrisoner>(c.entity).is_some() {
                items.push(MenuItem::new(
                    "Ancient Sealed Being ▸",
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::AncientPrisoner(c.entity)),
                ));
            }
            if can_possess_body(game, player.entity, c.entity, player.pos, tile) {
                items.push(MenuItem::new("Possess Vessel (Duoshe)", MenuCommand::PossessBody(c.entity)));
            }
            if !c.hostile {
                if is_captive && adj {
                    items.push(MenuItem::new("Captive Actions ▸", MenuCommand::OpenTileSubmenu(tile, TileSubcategory::CaptiveMenu(c.entity))));
                    items.push(MenuItem::new(
                        "Status & Aura ▸",
                        MenuCommand::OpenTileSubmenu(tile, TileSubcategory::NpcStatus(c.entity)),
                    ));
                } else if adj {
                    let is_elder = c.kind.as_deref() == Some("sect_elder");
                    let is_broker = c.kind.as_deref() == Some("shadow_broker");
                    let is_warden = game.sim.world().get::<sim_core::components::PrisonWarden>(c.entity).is_some();
                    let is_tax_collector = game
                        .sim
                        .world()
                        .get::<sim_core::components::LandTaxCollector>(c.entity)
                        .is_some_and(|t| !t.paid);
                    let is_impostor = game
                        .sim
                        .world()
                        .get::<sim_core::components::ImpostorState>(c.entity)
                        .is_some_and(|im| !im.settled);
                    if is_warden && sim_core::captivity::is_sealed(game.sim.world(), player.entity) {
                        use sim_core::components::PrisonAction as P;
                        items.push(MenuItem::new("Bribe jailer (40% ransom)", MenuCommand::PrisonAct(P::BribeWarden)));
                        items.push(MenuItem::new("Pay full ransom to jailer", MenuCommand::PrisonAct(P::PayRansom)));
                    } else if is_tax_collector {
                        items.push(MenuItem::new("Pay Land Tax (60c)", MenuCommand::PayLandTax(c.entity)));
                        items.push(MenuItem::new(format!("Talk to {}", c.name), MenuCommand::Act(Action::Talk(c.entity))));
                    } else {
                        items.push(MenuItem::new(format!("Talk to {}", c.name), MenuCommand::Act(Action::Talk(c.entity))));
                        if game.sim.can_trade_with(player.entity, c.entity) {
                            items.push(MenuItem::new(format!("Trade with {} ▸", c.name), MenuCommand::BeginTrade(c.entity)));
                        }
                    }
                    if is_elder {
                        items.push(MenuItem::new("Sect Merit Exchange ▸", MenuCommand::OpenSectMerit));
                    }
                    if is_broker {
                        items.push(MenuItem::new("Black-Market Auction ▸", MenuCommand::OpenAuction));
                    }
                    items.push(MenuItem::new(
                        "Interact & Train ▸",
                        MenuCommand::OpenTileSubmenu(tile, TileSubcategory::NpcInteract(c.entity)),
                    ));
                    items.push(MenuItem::new(
                        "Bonds, Romance & Oaths ▸",
                        MenuCommand::OpenTileSubmenu(tile, TileSubcategory::NpcBonds(c.entity)),
                    ));
                    if is_impostor {
                        items.push(MenuItem::new(
                            "Confront Impostor ▸",
                            MenuCommand::OpenTileSubmenu(tile, TileSubcategory::ImpostorMenu(c.entity)),
                        ));
                    } else {
                        items.push(MenuItem::new(
                            "Combat & Provoke ▸",
                            MenuCommand::OpenTileSubmenu(tile, TileSubcategory::NpcCombat(c.entity)),
                        ));
                    }
                } else {
                    if let Some(ai) = game.sim.world().get::<sim_core::sect::ColonistAi>(c.entity) {
                        items.push(MenuItem::new(
                            format!("Cycle disciple job ({} -> {})", ai.job.label(), ai.job.next().label()),
                            MenuCommand::CycleDiscipleJob(c.id.0),
                        ));
                    }
                    let techs = usable_tile_techniques(game, player.entity, tile, Some(c.name.as_str()));
                    if techs.len() == 1 {
                        items.push(techs.into_iter().next().unwrap());
                    } else if techs.len() > 1 {
                        items.push(MenuItem::new(
                            format!("Techniques ({}) ▸", techs.len()),
                            MenuCommand::OpenTileSubmenu(tile, TileSubcategory::TileTechniques(tile)),
                        ));
                    }
                }
            } else {
                if adj {
                    items.push(MenuItem::new(format!("Attack {}", c.name), MenuCommand::Act(Action::Attack(c.entity))));
                    items.push(MenuItem::new("Aimed strike ▸", MenuCommand::BeginAimedAttack(c.entity)));
                    let weak = c.health.is_some_and(|(cur, max)| cur * 4 <= max);
                    let trapped_by_player = game
                        .sim
                        .world()
                        .get::<sim_core::components::StableId>(player.entity)
                        .is_some_and(|pid| sim_core::sealing::is_entity_trapped_by(game.sim.world(), c.entity, pid.0));
                    if weak || game.sim.nemesis_verdict_available(c.entity) || trapped_by_player || can_possess_body(game, player.entity, c.entity, player.pos, tile) {
                        items.push(MenuItem::new(
                            "Subdue & Verdict ▸",
                            MenuCommand::OpenTileSubmenu(tile, TileSubcategory::SubdueHostile(c.entity)),
                        ));
                    }
                }
                let techs = usable_tile_techniques(game, player.entity, tile, Some(c.name.as_str()));
                if techs.len() == 1 {
                    items.push(techs.into_iter().next().unwrap());
                } else if techs.len() > 1 {
                    items.push(MenuItem::new(
                        format!("Techniques ({}) ▸", techs.len()),
                        MenuCommand::OpenTileSubmenu(tile, TileSubcategory::TileTechniques(tile)),
                    ));
                }
                if adj {
                    items.push(MenuItem::new("Parley & Oaths ▸", MenuCommand::BeginOath(c.entity)));
                }
            }
            if !(is_captive && adj) {
                items.push(MenuItem::new(
                    "Status & Aura ▸",
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::NpcStatus(c.entity)),
                ));
            }
        } else if tile == player.pos {
            if sim_core::captivity::is_sealed(game.sim.world(), player.entity) {
                items.push(MenuItem::new("Meditate (erode meridian seal)", MenuCommand::Act(Action::Meditate)));
            }
            match game.sim.tile_map().get(tile) {
                sim_core::Tile::StairsDown => items.push(MenuItem::new("Descend the stairs", MenuCommand::Act(Action::Descend))),
                sim_core::Tile::StairsUp => items.push(MenuItem::new("Climb the stairs", MenuCommand::Act(Action::Ascend))),
                _ => {}
            }
            if game.sim.world_state().basement_return.is_some() {
                items.push(MenuItem::new(
                    "Climb out of Secret Cellar",
                    MenuCommand::FurnitureAct(0, sim_core::furniture::FurnitureAction::ExitBasement),
                ));
            }
            if let Some((sid, name, _)) = furniture_at(game, tile) {
                items.push(MenuItem::new(
                    format!("{name} ▸"),
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::FurnitureMenu(tile, sid)),
                ));
            }
            if let Some((tab_e, anc_name, anc_realm, turns)) = game.sim.nearby_spirit_tablet(tile) {
                items.push(MenuItem::new(
                    format!("Offer incense at {anc_name}'s Tablet ({anc_realm}, {turns}t)"),
                    MenuCommand::Act(Action::OfferIncense(tab_e)),
                ));
            }
            if let Some(stele_e) = nearby_stele_at(game, player.pos, tile) {
                items.push(MenuItem::new("Ponder Sword-Scar Stele", MenuCommand::PonderStele(stele_e)));
            }
            if adj && let Some((sid, name, _)) = furniture_at(game, tile) {
                items.push(MenuItem::new(
                    format!("{name} ▸"),
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::FurnitureMenu(tile, sid)),
                ));
            }
            if adj && let Some((node_e, name, hn)) = harvest_node_at(game, tile) {
                items.push(MenuItem::new(
                    format!("Harvest {name} ({} left)", hn.remaining),
                    MenuCommand::HarvestNode(node_e),
                ));
            }
            if let Some(arr_e) = nearby_sealing_array(game, player.pos, tile) {
                items.push(MenuItem::new(
                    "Sealing Array Pillars ▸",
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::SealingArray(arr_e)),
                ));
            }
            if let Some((crop_e, cname, ready)) = game.sim.crop_at(tile) {
                let lbl = if ready { format!("Harvest {cname}") } else { format!("Inspect {cname} (growing)") };
                let cmd = if ready { MenuCommand::Act(Action::HarvestCrop(crop_e)) } else { MenuCommand::Inspect(tile) };
                items.push(MenuItem::new(lbl, cmd));
            }
            let ground = game.sim.items_at(tile);
            if ground.len() == 1 {
                items.push(MenuItem::new(
                    format!("Pick up the {}", ground[0].display_name),
                    MenuCommand::Act(Action::PickUp(ground[0].entity)),
                ));
            } else if ground.len() > 1 {
                items.push(MenuItem::new(
                    format!("Pick up items ({}) ▸", ground.len()),
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::GroundItems(tile)),
                ));
            }
            items.push(MenuItem::new(
                "Actions & Meditation ▸",
                MenuCommand::OpenTileSubmenu(tile, TileSubcategory::SelfActions(tile)),
            ));
            if game.sim.player_species() != sim_core::species::PlayableSpecies::Human {
                items.push(MenuItem::new(
                    "Species Arts ▸",
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::SpeciesMenu(tile)),
                ));
            }
            items.push(MenuItem::new("Character profile... (f)", MenuCommand::OpenProfile(player.entity)));
            items.push(MenuItem::new(
                "Menus & Panels ▸",
                MenuCommand::OpenTileSubmenu(tile, TileSubcategory::SelfPanels(tile)),
            ));
            items.push(MenuItem::new(
                "Dongfu Build & Feng Shui ▸",
                MenuCommand::OpenTileSubmenu(tile, TileSubcategory::DongfuMenu(tile)),
            ));
            if game.sim.sect_founded() && game.sim.tile_map().is_walkable(tile) {
                items.push(MenuItem::new("Sect facility ▸", MenuCommand::OpenDesignate(tile)));
            }
            items.push(MenuItem::new("Inspect", MenuCommand::Inspect(tile)));
        } else {
            if adj && has_prison_door {
                use sim_core::components::PrisonAction as P;
                items.push(MenuItem::new("Pick cell lock (stealth)", MenuCommand::PrisonAct(P::PickLock)));
                items.push(MenuItem::new("Smash cell bars (loud)", MenuCommand::PrisonAct(P::SmashDoor)));
            }
            if player.pos.chebyshev(tile) <= 1
                && let Some(dead_ent) = corpse
            {
                items.push(MenuItem::new(
                    "Corpse & Organ Arts ▸",
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::CorpseArts(dead_ent.entity)),
                ));
            }
            if let Some((dx, dy, dir_word, dest)) = game.sim.border_overland_exit(tile) {
                if player.pos.chebyshev(tile) == 1 {
                    items.push(MenuItem::new(
                        format!("Cross overland {dir_word} -> {dest}"),
                        MenuCommand::WalkOverland(dx, dy),
                    ));
                } else {
                    let (w, h) = (game.sim.tile_map().width(), game.sim.tile_map().height());
                    let goal = GridPos::new(tile.x.clamp(1, (w - 2).max(1)), tile.y.clamp(1, (h - 2).max(1)));
                    if game.sim.tile_map().is_walkable(goal) && game.sim.is_explored(goal) {
                        items.push(MenuItem::new(
                            format!("Walk to {dir_word} border (toward {dest})"),
                            MenuCommand::Act(Action::TravelTo(goal)),
                        ));
                    }
                }
            }
            if player.pos.chebyshev(tile) <= 1
                && let Some((tab_e, anc_name, anc_realm, turns)) = game.sim.nearby_spirit_tablet(tile)
            {
                items.push(MenuItem::new(
                    format!("Offer incense at {anc_name}'s Tablet ({anc_realm}, {turns}t)"),
                    MenuCommand::Act(Action::OfferIncense(tab_e)),
                ));
            }
            if player.pos.chebyshev(tile) <= 1
                && let Some((crop_e, cname, ready)) = game.sim.crop_at(tile)
            {
                let lbl = if ready { format!("Harvest {cname}") } else { format!("Inspect {cname} (growing)") };
                let cmd = if ready { MenuCommand::Act(Action::HarvestCrop(crop_e)) } else { MenuCommand::Inspect(tile) };
                items.push(MenuItem::new(lbl, cmd));
            }
            if let Some(stele_e) = nearby_stele_at(game, player.pos, tile) {
                items.push(MenuItem::new("Ponder Sword-Scar Stele", MenuCommand::PonderStele(stele_e)));
            }
            if adj && let Some((sid, name, _)) = furniture_at(game, tile) {
                items.push(MenuItem::new(
                    format!("{name} ▸"),
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::FurnitureMenu(tile, sid)),
                ));
            }
            if adj && let Some((node_e, name, hn)) = harvest_node_at(game, tile) {
                items.push(MenuItem::new(
                    format!("Harvest {name} ({} left)", hn.remaining),
                    MenuCommand::HarvestNode(node_e),
                ));
            }
            if let Some(arr_e) = nearby_sealing_array(game, player.pos, tile) {
                items.push(MenuItem::new(
                    "Sealing Array Pillars ▸",
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::SealingArray(arr_e)),
                ));
            }
            if game.sim.tile_map().is_walkable(tile) && game.sim.is_explored(tile) {
                let label = if player.pos.chebyshev(tile) == 1 { "Step here" } else { "Walk here" };
                items.push(MenuItem::new(label, MenuCommand::Act(Action::TravelTo(tile))));
            } else if adj
                && game.sim.player_species() == sim_core::species::PlayableSpecies::YinGhost
                && game.sim.tile_map().get(tile) == sim_core::Tile::Wall
                && let Some(dir) = sim_core::Direction::ALL.into_iter().find(|d| player.pos.step(*d) == tile)
            {
                items.push(MenuItem::new("Yin Phase Through Barrier (2 Qi)", MenuCommand::GhostPhase(dir)));
            }
            let techs = usable_tile_techniques(game, player.entity, tile, None);
            if techs.len() == 1 {
                items.push(techs.into_iter().next().unwrap());
            } else if techs.len() > 1 {
                items.push(MenuItem::new(
                    format!("Techniques ({}) ▸", techs.len()),
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::TileTechniques(tile)),
                ));
            }
            if player.pos.chebyshev(tile) <= 1 {
                items.push(MenuItem::new(
                    "Dongfu Build & Dig ▸",
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::DongfuMenu(tile)),
                ));
            }
            if game.sim.sect_founded() && game.sim.tile_map().is_walkable(tile) && game.sim.is_explored(tile) {
                items.push(MenuItem::new("Sect facility ▸", MenuCommand::OpenDesignate(tile)));
            }
            items.push(MenuItem::new("Inspect", MenuCommand::Inspect(tile)));
        }
    } else {
        items.push(MenuItem::new("Inspect", MenuCommand::Inspect(tile)));
    }
    items.push(MenuItem::new("Cancel", MenuCommand::Close));
    items
}

fn usable_tile_techniques(game: &mut Game, player: Entity, tile: GridPos, target_name: Option<&str>) -> Vec<MenuItem> {
    let mut out = Vec::new();
    if let Some(view) = game.sim.cultivation(player) {
        for t in &view.techniques {
            if game.sim.technique_usable(player, t.slot, tile).is_ok() {
                let label = match target_name {
                    Some(name) => format!("{} the {name} ({} qi)", t.name, t.qi_cost),
                    None => format!("{} ({} qi)", t.name, t.qi_cost),
                };
                out.push(MenuItem::new(label, MenuCommand::Act(Action::UseTechnique(t.slot, tile))));
            }
        }
    }
    out
}

pub fn build_tile_submenu(game: &mut Game, tile: GridPos, sub: TileSubcategory) -> Vec<MenuItem> {
    let views = game.sim.entity_views();
    let player = views.iter().find(|v| v.is_player && !v.dead).map(|v| v.entity);
    let creature_name = |ent: Entity| -> String {
        views.iter().find(|v| v.entity == ent).map_or_else(|| "them".to_string(), |v| v.name.clone())
    };
    let mut items = Vec::new();

    match sub {
        TileSubcategory::NpcInteract(npc) => {
            let name = creature_name(npc);
            items.push(MenuItem::new(format!("Ask {name} about the realm"), MenuCommand::Act(Action::AskAbout(npc))));
            items.push(MenuItem::new(format!("Give {name} something ▸"), MenuCommand::BeginGive(npc)));
            items.push(MenuItem::new(format!("Spar with {name}"), MenuCommand::Act(Action::Spar(npc))));
            items.push(MenuItem::new(format!("Train with {name}"), MenuCommand::Act(Action::Train(npc))));
            items.push(MenuItem::new("Learn Skills & Secret Arts ▸", MenuCommand::OpenLearnSkills(npc)));
            if game.sim.player_species() == sim_core::species::PlayableSpecies::SwordSpirit {
                items.push(MenuItem::new("Forge Wielder Symbiosis", MenuCommand::BondWielder(npc)));
            }
            if player.is_some_and(|p| game.sim.is_personal_disciple_of(p, npc)) {
                items.push(MenuItem::new(format!("Impart Dao to {name} (5 qi)"), MenuCommand::Act(Action::ImpartDao(npc))));
            }
            let is_companion = game.sim.profile(npc).is_some_and(|p| p.companion);
            if is_companion {
                items.push(MenuItem::new(format!("Part ways with {name}"), MenuCommand::Act(Action::Dismiss(npc))));
            } else {
                items.push(MenuItem::new(format!("Invite {name} to travel with you"), MenuCommand::Act(Action::Recruit(npc))));
            }
        }
        TileSubcategory::NpcBonds(npc) => {
            let name = creature_name(npc);
            items.push(MenuItem::new(format!("Propose bond with {name} ▸"), MenuCommand::BeginBond(npc)));
            items.push(MenuItem::new(format!("Romance & family with {name} ▸"), MenuCommand::BeginRomance(npc)));
            items.push(MenuItem::new("Heart-Demon Oaths & parley ▸", MenuCommand::BeginOath(npc)));
            if let Some(ai) = game.sim.world().get::<sim_core::sect::ColonistAi>(npc)
                && let Some(sid) = game.sim.world().get::<sim_core::components::StableId>(npc)
            {
                items.push(MenuItem::new(
                    format!("Cycle disciple job ({} -> {})", ai.job.label(), ai.job.next().label()),
                    MenuCommand::CycleDiscipleJob(sid.0),
                ));
            }
        }
        TileSubcategory::NpcCombat(npc) => {
            let name = creature_name(npc);
            items.push(MenuItem::new(format!("Attack {name} (peaceful)"), MenuCommand::Act(Action::Attack(npc))));
            items.push(MenuItem::new(format!("Aimed strike on {name} ▸"), MenuCommand::BeginAimedAttack(npc)));
            if let Some(p) = player {
                items.extend(usable_tile_techniques(game, p, tile, Some(name.as_str())));
            }
            items.push(MenuItem::new(format!("Threaten {name}"), MenuCommand::Act(Action::Threaten(npc))));
            items.push(MenuItem::new(format!("Insult {name}"), MenuCommand::Act(Action::Insult(npc))));
            if game.sim.nemesis_verdict_available(npc) {
                use sim_core::nemesis::NemesisVerdict as V;
                items.push(MenuItem::new(format!("Subjugate {name} (soul-brand, -karma)"), MenuCommand::NemesisVerdict(npc, V::Subjugate)));
                items.push(MenuItem::new(format!("Humiliate & cast out {name}"), MenuCommand::NemesisVerdict(npc, V::Humiliate)));
                items.push(MenuItem::new(format!("Show mercy to {name} (+karma)"), MenuCommand::NemesisVerdict(npc, V::Mercy)));
            }
        }
        TileSubcategory::NpcStatus(npc) => {
            let name = creature_name(npc);
            items.push(MenuItem::new(format!("Status window of {name}"), MenuCommand::OpenProfile(npc)));
            items.push(MenuItem::new(format!("Probe aura of {name} (Divine Sense)"), MenuCommand::Act(Action::Probe(npc))));
            items.push(MenuItem::new("Inspect tile", MenuCommand::Inspect(tile)));
        }
        TileSubcategory::TileTechniques(target_tile) => {
            let tname = views
                .iter()
                .find(|v| v.pos == target_tile && v.is_creature && !v.dead && !v.is_player && v.visible)
                .map(|v| v.name.clone());
            if let Some(p) = player {
                items.extend(usable_tile_techniques(game, p, target_tile, tname.as_deref()));
            }
        }
        TileSubcategory::GroundItems(pos) => {
            for item in game.sim.items_at(pos).into_iter().take(9) {
                items.push(MenuItem::new(
                    format!("Pick up the {}", item.display_name),
                    MenuCommand::Act(Action::PickUp(item.entity)),
                ));
            }
        }
        TileSubcategory::SelfActions(pos) => {
            items.push(MenuItem::new("Meditate", MenuCommand::Act(Action::Meditate)));
            if let Some(p) = player
                && let Some(view) = game.sim.cultivation(p)
                && let Some(chance) = view.breakthrough_chance
            {
                items.push(MenuItem::new(
                    format!("Attempt breakthrough ({chance}%)"),
                    MenuCommand::Act(Action::Breakthrough),
                ));
            }
            if game.sim.on_teleport_beacon(pos) {
                items.push(MenuItem::new("Step through Space-Folding Beacon", MenuCommand::Act(Action::UseTeleportArray)));
            }
            let site_kind = {
                let ws = game.sim.world_state();
                if ws.overworld_pos.is_none() {
                    ws.sites.get(ws.current_site as usize).map(|s| s.kind)
                } else {
                    None
                }
            };
            match site_kind {
                Some(sim_core::world_sim::SiteKind::Sect) => {
                    let next_rung = (game.sim.gate_rung_cleared() + 1).min(4);
                    items.push(MenuItem::new(
                        format!("Mountain-Gate Duel (Rung {next_rung}/4)"),
                        MenuCommand::StartGateChallenge,
                    ));
                    items.push(MenuItem::new("Enter 8-Fighter Tournament", MenuCommand::EnterTournament));
                }
                Some(sim_core::world_sim::SiteKind::MarketTown) => {
                    items.push(MenuItem::new("Enter 8-Fighter Tournament", MenuCommand::EnterTournament));
                    items.push(MenuItem::new("Visit Teahouse (5c — Rumors)", MenuCommand::VisitTeahouse));
                }
                Some(sim_core::world_sim::SiteKind::Village) => {
                    items.push(MenuItem::new("Visit Teahouse (5c — Rumors)", MenuCommand::VisitTeahouse));
                }
                _ => {}
            }
            items.push(MenuItem::new("Explore (auto)", MenuCommand::Act(Action::Explore)));
            items.push(MenuItem::new("Wait a turn", MenuCommand::Act(Action::Wait)));
            items.push(MenuItem::new("Search nearby for secret trapdoors", MenuCommand::SearchTrapdoors));
            items.push(MenuItem::new("Wash at Spirit Spring / Water", MenuCommand::WashSpiritSpring));
            if let Some(p) = player {
                if sim_core::persona_stats::is_foundation_or_higher(game.sim.world(), p) {
                    items.push(MenuItem::new("Sculpt Bone Visage (4 Qi)", MenuCommand::SculptVisage));
                }
                if let Some(ps) = game.sim.world().get::<sim_core::persona_stats::PersonaStats>(p)
                    && (ps.beauty <= -60 || ps.sculpt_botches > 0)
                {
                    items.push(MenuItem::new("Unmask & Horrify Foes", MenuCommand::UnmaskHorrify));
                }
            }
            if let Some(p) = player {
                items.extend(usable_tile_techniques(game, p, pos, None));
            }
        }
        TileSubcategory::SelfPanels(_) => {
            items.push(MenuItem::new("Inventory... (i)", MenuCommand::OpenInventory));
            items.push(MenuItem::new("Cultivation... (v)", MenuCommand::OpenCultivation));
            items.push(MenuItem::new("Craft & refine... (r)", MenuCommand::OpenCrafting));
            items.push(MenuItem::new("Clan & family tree... (t)", MenuCommand::OpenFamilyTree));
            items.push(MenuItem::new("Jianghu overworld... (Tab)", MenuCommand::OpenOverworld));
            items.push(MenuItem::new("Jianghu chronicles & map... (F7)", MenuCommand::OpenChronicles));
            items.push(MenuItem::new("Nemesis hierarchy board... (F8)", MenuCommand::OpenNemesisBoard));
            items.push(MenuItem::new("Sect command & colony... (F6)", MenuCommand::OpenSectMenu));
            items.push(MenuItem::new("Heavenly Court & planes... (])", MenuCommand::OpenHeavenlyCourtMenu));
            if game.sim.in_auction_hub() {
                items.push(MenuItem::new("Black-Market Auction... ", MenuCommand::OpenAuction));
            }
            items.push(MenuItem::new("Auto-collect rules... (p)", MenuCommand::OpenCollectSettings));
            items.push(MenuItem::new("System... (Esc)", MenuCommand::OpenSystem));
        }
        TileSubcategory::CorpseArts(target) => {
            let kinds = sim_core::organs::extractable_organs(game.sim.world(), target);
            for k in kinds {
                items.push(MenuItem::new(format!("Extract {}", k.label()), MenuCommand::HarvestOrgan(target, k)));
            }
            items.push(MenuItem::new("Refine Corpse Puppet (talisman)", MenuCommand::RefineCorpsePuppet(target)));
            if game.sim.player_species() == sim_core::species::PlayableSpecies::YinGhost {
                items.push(MenuItem::new("Stitch Corpse Flesh (+HP)", MenuCommand::StitchCorpse(target)));
            }
            if items.is_empty() {
                items.push(MenuItem::new("(No extractable organs remain)", MenuCommand::Close));
            }
        }
        TileSubcategory::CaptiveMenu(target) => {
            use sim_core::components::CaptiveAction as C;
            items.push(MenuItem::new("Ransom prisoner to faction", MenuCommand::CaptiveAct(target, C::Ransom)));
            items.push(MenuItem::new("Interrogate for faction intel", MenuCommand::CaptiveAct(target, C::Interrogate)));
            items.push(MenuItem::new("Indoctrinate into follower", MenuCommand::CaptiveAct(target, C::Indoctrinate)));
            items.push(MenuItem::new("Extort Skills & Secret Arts ▸", MenuCommand::OpenLearnSkills(target)));
            for k in sim_core::organs::extractable_organs(game.sim.world(), target) {
                items.push(MenuItem::new(format!("Extract {} alive (-karma)", k.label()), MenuCommand::HarvestOrgan(target, k)));
            }
        }
        TileSubcategory::SubdueHostile(target) => {
            let name = creature_name(target);
            items.push(MenuItem::new(format!("Shackle {name} in chains"), MenuCommand::ShackleCaptive(target)));
            if let Some(p) = player
                && let Some(pid) = game.sim.world().get::<sim_core::components::StableId>(p)
                && sim_core::sealing::is_entity_trapped_by(game.sim.world(), target, pid.0)
            {
                items.push(MenuItem::new("Extort Skills (Sealed) ▸", MenuCommand::OpenLearnSkills(target)));
            }
            if game.sim.nemesis_verdict_available(target) {
                use sim_core::nemesis::NemesisVerdict as V;
                items.push(MenuItem::new(format!("Subjugate {name} (-karma)"), MenuCommand::NemesisVerdict(target, V::Subjugate)));
                items.push(MenuItem::new(format!("Humiliate & cast out {name}"), MenuCommand::NemesisVerdict(target, V::Humiliate)));
                items.push(MenuItem::new(format!("Show mercy to {name} (+karma)"), MenuCommand::NemesisVerdict(target, V::Mercy)));
            }
        }
        TileSubcategory::SealingArray(arr_e) => {
            use sim_core::sealing::SealingArrayAction as S;
            items.push(MenuItem::new("Feed 3 Spirit Stones", MenuCommand::SealingArrayAct(arr_e, S::FeedStones(3))));
            items.push(MenuItem::new("Toggle Captive Qi Siphon (-Karma)", MenuCommand::SealingArrayAct(arr_e, S::ToggleSiphon)));
            items.push(MenuItem::new("Dismantle Sealing Array", MenuCommand::SealingArrayAct(arr_e, S::Dismantle)));
        }
        TileSubcategory::AncientPrisoner(prisoner) => {
            use sim_core::sealing::AncientPrisonerAction as A;
            items.push(MenuItem::new("Bargain for Lost Art (2S)", MenuCommand::AncientPrisonerAct(prisoner, A::BargainSkill)));
            items.push(MenuItem::new("Reinforce Seal (2S, +Karma)", MenuCommand::AncientPrisonerAct(prisoner, A::ReinforceSeal)));
            items.push(MenuItem::new("Break Nine-Chain Seal!", MenuCommand::AncientPrisonerAct(prisoner, A::BreakSeal)));
        }
        TileSubcategory::DongfuMenu(pos) => {
            use sim_core::components::BuildKind;
            items.push(MenuItem::new("Inspect Room Feng Shui & Land", MenuCommand::InspectFengShui(pos)));
            items.push(MenuItem::new("Toggle Feng Shui Overlay (Shift+F)", MenuCommand::ToggleFengShuiOverlay));
            items.push(MenuItem::new("Architect Mode: Floors/Windows ▸", MenuCommand::OpenArchitectMenu));
            let ppos = player.and_then(|p| views.iter().find(|v| v.entity == p).map(|v| v.pos));
            let walkable = game.sim.tile_map().get(pos).is_walkable();
            if !walkable && ppos.is_some_and(|pp| pp != pos) {
                items.push(MenuItem::new("Excavate Rock Wall", MenuCommand::DigWall(pos)));
            } else {
                for k in BuildKind::ALL {
                    if k.is_wall() && ppos == Some(pos) {
                        continue;
                    }
                    let lbl = short_label(&format!("Build {} ({}c)", k.label(), k.cost_copper()), 54);
                    items.push(MenuItem::new(lbl, MenuCommand::ConstructDongfu(pos, k)));
                }
            }
            items.push(MenuItem::new("Buy Land Deed (120c)", MenuCommand::BuyLandDeed));
        }
        TileSubcategory::FurnitureMenu(_pos, sid) => {
            use sim_core::content::FurnitureCategory as FC;
            use sim_core::furniture::FurnitureAction as FA;
            if let Some((_, _name, pf)) = game.sim.world().iter_entities().find_map(|er| {
                let s = er.get::<sim_core::components::StableId>()?;
                if s.0 != sid {
                    return None;
                }
                let pf = er.get::<sim_core::components::PlacedFurniture>()?.clone();
                let dn = er.get::<sim_core::components::DisplayName>().map_or_else(|| pf.def_id.clone(), |d| d.0.clone());
                Some((s.0, dn, pf))
            }) {
                let cat = game.sim.content().furniture.get(&pf.def_id).map(|d| d.category);
                match cat {
                    Some(FC::Door) => {
                        let lbl = if pf.closed { "Open door" } else { "Close door" };
                        items.push(MenuItem::new(lbl, MenuCommand::FurnitureAct(sid, FA::ToggleDoor)));
                    }
                    Some(FC::Storage) => {
                        items.push(MenuItem::new("Open / loot container", MenuCommand::FurnitureAct(sid, FA::OpenChest)));
                        if pf.trap.is_some() && pf.trap_armed {
                            items.push(MenuItem::new("Disarm chest trap", MenuCommand::FurnitureAct(sid, FA::DisarmTrap)));
                        } else if pf.trap.is_none() {
                            items.push(MenuItem::new("Rig needle trap", MenuCommand::FurnitureAct(sid, FA::RigTrap)));
                        }
                    }
                    Some(FC::Bed) => {
                        items.push(MenuItem::new("Rest / sleep in bed", MenuCommand::FurnitureAct(sid, FA::RestBed)));
                    }
                    Some(FC::Bath) => {
                        items.push(MenuItem::new("Soak in bathhouse tub", MenuCommand::FurnitureAct(sid, FA::SoakBath)));
                    }
                    Some(FC::Trapdoor) => {
                        items.push(MenuItem::new("Descend through Secret Trapdoor", MenuCommand::FurnitureAct(sid, FA::EnterTrapdoor)));
                    }
                    Some(FC::Workstation) => {
                        items.push(MenuItem::new("Open Crafting & Refining (r)", MenuCommand::OpenCrafting));
                    }
                    _ => {}
                }
                if pf.owner_faction.is_some() {
                    items.push(MenuItem::new("Claim with Furniture Ticket", MenuCommand::FurnitureAct(sid, FA::ClaimWithTicket)));
                    items.push(MenuItem::new("Steal / Smash Furniture (-Karma)", MenuCommand::FurnitureAct(sid, FA::StealOrSmash)));
                } else {
                    items.push(MenuItem::new("Reclaim / Smash Furniture", MenuCommand::FurnitureAct(sid, FA::StealOrSmash)));
                }
            }
        }
        TileSubcategory::ImpostorMenu(target) => {
            use sim_core::duels::ImpostorAction as I;
            items.push(MenuItem::new("Expose & Slap Impostor (+Face)", MenuCommand::ImpostorAct(target, I::ExposeAndSlap)));
            items.push(MenuItem::new("Extort Franchise Royalties (+80c)", MenuCommand::ImpostorAct(target, I::ExtortRoyalties)));
            items.push(MenuItem::new("Recruit as Shadow Decoy", MenuCommand::ImpostorAct(target, I::RecruitDecoy)));
        }
        TileSubcategory::SpeciesMenu(_) => {
            use sim_core::species::PlayableSpecies as PS;
            match game.sim.player_species() {
                PS::SpiritBeast => {
                    items.push(MenuItem::new("Toggle Huaxing Human Form", MenuCommand::ToggleSpeciesForm));
                }
                PS::SwordSpirit => {
                    items.push(MenuItem::new("Devour Metallic Gear ▸", MenuCommand::OpenDevourMetal));
                    if game.sim.non_human_state().and_then(|s| s.bonded_wielder).is_some() {
                        items.push(MenuItem::new("Whisper Sword-Dao to Wielder", MenuCommand::WhisperWielderDao));
                        items.push(MenuItem::new("Detach from Bonded Wielder", MenuCommand::DetachWielder));
                    }
                    if game.sim.in_overworld_map() {
                        items.push(MenuItem::new("Toggle Natural Sword-Flight", MenuCommand::ToggleSwordFlight));
                    }
                }
                PS::YinGhost => {
                    if let Some(ppos) = player.and_then(|p| views.iter().find(|v| v.entity == p).map(|v| v.pos))
                        && let Some(dir) = sim_core::Direction::ALL
                            .into_iter()
                            .find(|d| game.sim.tile_map().get(ppos.step(*d)) == sim_core::Tile::Wall)
                    {
                        items.push(MenuItem::new("Phase Through Adjacent Barrier (2 Qi)", MenuCommand::GhostPhase(dir)));
                    }
                    if items.is_empty() {
                        items.push(MenuItem::new("Right-click adjacent wall or corpse", MenuCommand::Close));
                    }
                }
                PS::PlantSpirit => {
                    items.push(MenuItem::new("Toggle Rooted Photosynthesis", MenuCommand::ToggleSpeciesForm));
                }
                PS::BronzeAutomaton => {
                    items.push(MenuItem::new("Stoke Chest Furnace ▸", MenuCommand::OpenStokeFurnace));
                }
                PS::HeartDemon => {
                    use sim_core::ascension_paths::AscensionPathAction as A;
                    items.push(MenuItem::new("Whisper Host Obsession (+Erosion)", MenuCommand::AscensionPathAct(A::WhisperHostFlaw)));
                    items.push(MenuItem::new("Enter / Conquer Mind-Sea Arena", MenuCommand::AscensionPathAct(A::EnterMindSea)));
                    items.push(MenuItem::new("Maintain Social Masquerade (+22%)", MenuCommand::AscensionPathAct(A::MaintainMasquerade)));
                    items.push(MenuItem::new("Plant Dormant Demon-Seed", MenuCommand::AscensionPathAct(A::PlantDemonSeed)));
                }
                PS::Human => {
                    items.push(MenuItem::new("(No non-human species arts)", MenuCommand::Close));
                }
            }
        }
    }

    items.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(tile)));
    items.push(MenuItem::new("Cancel", MenuCommand::Close));
    items
}

/// Actions for an item in the player's inventory or equipment (root options + Treasure Arts subcategory).
pub fn build_item_menu(game: &mut Game, item: Entity) -> Vec<MenuItem> {
    let mut items = Vec::new();
    if let Some(player) = game.sim.controlled_creature()
        && let Some(inv) = game.sim.inventory(player)
    {
        let equipped = inv.equipped.iter().any(|s| s.item.as_ref().is_some_and(|i| i.entity == item));
        let is_weapon = game.sim.item_view(item).is_some_and(|v| v.damage.is_some());
        if equipped {
            let label = if is_weapon { "Put away" } else { "Take off" };
            items.push(MenuItem::new(label, MenuCommand::Act(Action::Unequip(item))));
        } else if game.sim.can_equip(player, item) {
            let label = if is_weapon { "Wield" } else { "Wear" };
            items.push(MenuItem::new(label, MenuCommand::Act(Action::Equip(item))));
        }
        if let Some(verb) = game.sim.item_view(item).and_then(|v| v.use_verb) {
            items.push(MenuItem::new(capitalize(&verb), MenuCommand::Act(Action::Use(item))));
        }
        items.push(MenuItem::new("Throw", MenuCommand::BeginThrow(item)));
        items.push(MenuItem::new("Forge & Treasure Arts ▸", MenuCommand::OpenItemSubmenu(item)));
        if game
            .sim
            .world()
            .get::<sim_core::components::ItemInstance>(item)
            .and_then(|i| i.ring_soul.as_ref())
            .is_some_and(|r| !r.exorcised)
        {
            items.push(MenuItem::new("Commune with Ring Soul ▸", MenuCommand::OpenRingSoulMenu(item)));
        }
        items.push(MenuItem::new("Drop", MenuCommand::Act(Action::Drop(item))));
    }
    items.push(MenuItem::new("Inspect", MenuCommand::InspectItem(item)));
    items.push(MenuItem::new("Cancel", MenuCommand::Close));
    items
}

pub fn build_item_submenu(game: &mut Game, item: Entity) -> Vec<MenuItem> {
    let mut items = Vec::new();
    if let Some(iv) = game.sim.item_view(item)
        && iv.grade.is_some()
        && iv.equip.is_some()
    {
        items.push(MenuItem::new("Refine (+1)", MenuCommand::Act(Action::RefineItem(item))));
        items.push(MenuItem::new("Inscribe enchantment ▸", MenuCommand::BeginInscribe(item)));
        items.push(MenuItem::new("Socket beast core / spirit stone ▸", MenuCommand::BeginSocket(item)));
        items.push(MenuItem::new("Blood-bind treasure (-4 HP)", MenuCommand::Act(Action::BloodBind(item))));
        if iv.display_name.contains("[Spirit]") {
            items.push(MenuItem::new("Commune with artifact spirit", MenuCommand::Act(Action::CommuneSpirit(item))));
        }
    }
    items.push(MenuItem::new("Toggle heirloom mark", MenuCommand::Act(Action::ToggleHeirloom(item))));
    items.push(MenuItem::new("← Back", MenuCommand::OpenItemMenu(item)));
    items.push(MenuItem::new("Cancel", MenuCommand::Close));
    items
}

pub fn collect_settings_menu(game: &Game) -> Vec<MenuItem> {
    let rules = game.sim.auto_collect_rules();
    let mut items: Vec<MenuItem> = sim_core::content::ItemCategory::ALL
        .iter()
        .map(|c| {
            let mark = if rules.categories.contains(c) { "[x]" } else { "[ ]" };
            MenuItem::new(format!("{mark} {}", c.label()), MenuCommand::ToggleCollect(*c))
        })
        .collect();
    items.push(MenuItem::new(
        format!("Min value per weight: {:.0} (cycle)", rules.min_value_per_weight),
        MenuCommand::CycleCollectRatio,
    ));
    items
}

pub fn system_menu(game: &mut Game) -> Vec<MenuItem> {
    let mode = if game.permadeath { "permadeath" } else { "checkpoint" };
    let dead = game.outcome == AdvanceOutcome::PlayerDead;
    let mut items = Vec::new();
    if dead && !game.permadeath {
        let has_heirs = game.sim.family_tree_view().members.iter().any(|m| m.can_succeed);
        if has_heirs {
            items.push(MenuItem::new("Continue lineage as heir...", MenuCommand::BeginSuccession));
        }
    }
    if !dead {
        items.push(MenuItem::new("Save game (F2)", MenuCommand::Save));
        items.push(MenuItem::new("Draw currency from pouch...", MenuCommand::OpenPouchMenu));
    }
    if !(dead && game.permadeath) {
        items.push(MenuItem::new("Load game (F3)", MenuCommand::Load));
    }
    items.push(MenuItem::new("Controls & mechanics guide (F1 / ?)", MenuCommand::OpenControls));
    items.push(MenuItem::new("New world (F5)", MenuCommand::NewWorld));
    if !dead {
        items.push(MenuItem::new("Sect command & colony (F6)", MenuCommand::OpenSectMenu));
        items.push(MenuItem::new("Heavenly Court & planes (])", MenuCommand::OpenHeavenlyCourtMenu));
        items.push(MenuItem::new("Jianghu overworld (Tab)", MenuCommand::OpenOverworld));
        items.push(MenuItem::new("Jianghu chronicles & map (F7)", MenuCommand::OpenChronicles));
        items.push(MenuItem::new("Nemesis hierarchy board (F8)", MenuCommand::OpenNemesisBoard));
        items.push(MenuItem::new("Clan & family tree (t)", MenuCommand::OpenFamilyTree));
        items.push(MenuItem::new("Auto-collect settings (p)", MenuCommand::OpenCollectSettings));
        items.push(MenuItem::new("Mod load & validation report ([)", MenuCommand::OpenModReport));
        items.push(MenuItem::new(
            format!("Romance preference: {} (cycle)", game.sim.romance_pref_label()),
            MenuCommand::CycleRomancePref,
        ));
    }
    items.push(MenuItem::new(format!("Death mode: {mode}"), MenuCommand::Close));
    items.push(MenuItem::new("Cancel", MenuCommand::Close));
    items
}

pub fn build_cultivation_menu(game: &mut Game) -> Vec<MenuItem> {
    let mut items = vec![
        MenuItem::new("Meditate", MenuCommand::Act(Action::Meditate)),
        MenuItem::new("Create / Revise Custom Art ▸", MenuCommand::OpenCustomArtMenu),
        MenuItem::new("Enter seclusion (1 year)", MenuCommand::Act(Action::Seclude(1))),
        MenuItem::new("Enter seclusion (3 years)", MenuCommand::Act(Action::Seclude(3))),
        MenuItem::new("Enter seclusion (5 years)", MenuCommand::Act(Action::Seclude(5))),
        MenuItem::new("Enter seclusion (10 years)", MenuCommand::Act(Action::Seclude(10))),
    ];
    if let Some(player) = game.sim.controlled_creature()
        && let Some(view) = game.sim.cultivation(player)
    {
        items.push(MenuItem::new(
            format!("Body: {} | Soul: {} | Heart demon: {} | Karma: {:+}", view.body_stage_label, view.soul_stage_label, view.heart_demon, view.karma),
            MenuCommand::Close,
        ));
        if let Some(gc) = &view.golden_core_label {
            items.push(MenuItem::new(format!("Golden Core: {gc}"), MenuCommand::Close));
        }
        if let Some(pt) = &view.pending_tribulation {
            items.push(MenuItem::new(format!("Tribulation Descending -> {pt}"), MenuCommand::Close));
        }
        if !view.wounds.is_empty() {
            items.push(MenuItem::new(format!("Wounds: {}", view.wounds.join(", ")), MenuCommand::Close));
        }
        match (view.breakthrough_chance, &view.breakthrough_blocked) {
            (Some(chance), _) => items.push(MenuItem::new(
                format!("Attempt breakthrough to {} ({chance}%)", view.next_realm.clone().unwrap_or_default()),
                MenuCommand::Act(Action::Breakthrough),
            )),
            (None, Some(reason)) => items.push(MenuItem::new(format!("Breakthrough: {reason}"), MenuCommand::Close)),
            _ => {}
        }
        for t in view.techniques.iter() {
            let tag = if let Some(evo) = &t.chosen_evolution {
                format!(" [{evo}]")
            } else if t.mastery_label == "Dao" {
                " [Dao]".to_string()
            } else {
                format!(" [{} {}/{}]", t.mastery_label, t.exp, t.next_exp)
            };
            let label = match &t.blocked {
                None => format!("{}{tag} ({} qi)", t.name, t.qi_cost),
                Some(reason) => format!("{}{tag} - {reason}", t.name),
            };
            let command = if t.blocked.is_none() { MenuCommand::BeginTechnique(t.slot) } else { MenuCommand::Close };
            items.push(MenuItem::new(label, command));
            if !t.available_evolutions.is_empty() {
                items.push(MenuItem::new(
                    format!("* Evolve {} (Dao Metamorphosis)...", t.name),
                    MenuCommand::BeginEvolveTechnique(t.slot),
                ));
            }
        }
    }
    items.push(MenuItem::new("Cancel", MenuCommand::Close));
    items
}

pub fn execute(game: &mut Game, ui: &mut UiState, command: MenuCommand) {
    match command {
        MenuCommand::Act(action) => {
            game.act(action);
            if !matches!(action, Action::Wait) {
                ui.info.clear();
            }
            if ui.mode == InputMode::Look {
                ui.mode = InputMode::Normal;
            }
        }
        MenuCommand::Inspect(tile) => ui.info = game.sim.describe_tile(tile),
        MenuCommand::InspectItem(item) => ui.info = game.sim.describe_item(item),
        MenuCommand::OpenTileMenu(tile) => {
            ui.menu = Some(ContextMenu::sub(ui, Some(tile), build_tile_menu(game, tile)));
        }
        MenuCommand::OpenTileSubmenu(tile, sub) => {
            ui.menu = Some(ContextMenu::sub(ui, Some(tile), build_tile_submenu(game, tile, sub)));
        }
        MenuCommand::OpenItemMenu(item) => {
            ui.menu = Some(ContextMenu::sub(ui, None, build_item_menu(game, item)));
        }
        MenuCommand::OpenItemSubmenu(item) => {
            ui.menu = Some(ContextMenu::sub(ui, None, build_item_submenu(game, item)));
        }
        MenuCommand::WalkOverland(dx, dy) => match game.sim.walk_overland(dx, dy) {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::BeginThrow(item) => {
            let Some(start) = game.sim.player_pos() else { return };
            ui.mode = InputMode::Targeting(TargetPurpose::Throw(item));
            ui.look_cursor = next_target(game, start).unwrap_or(start);
            let name = game.sim.item_view(item).map_or("item".to_string(), |v| v.display_name);
            ui.info = vec![format!("Throw the {name} where?")];
        }
        MenuCommand::BeginTechnique(slot) => {
            let Some(player) = game.sim.controlled_creature() else { return };
            let Some(start) = game.sim.player_pos() else { return };
            let Some(technique) = game.sim.cultivation(player).and_then(|c| c.techniques.into_iter().find(|t| t.slot == slot))
            else {
                ui.info = vec![format!("You know no technique in slot {}.", slot + 1)];
                return;
            };
            match technique.effect {
                TechniqueEffect::Heal => execute(game, ui, MenuCommand::Act(Action::UseTechnique(slot, start))),
                effect => {
                    ui.mode = InputMode::Targeting(TargetPurpose::Technique(slot));
                    ui.look_cursor = match effect {
                        TechniqueEffect::Leap => start,
                        _ => next_target(game, start).unwrap_or(start),
                    };
                    ui.info = vec![format!("{} (range {}, {} qi): choose a target.", technique.name, technique.range, technique.qi_cost)];
                }
            }
        }
        MenuCommand::BeginEvolveTechnique(slot) => {
            let Some(player) = game.sim.controlled_creature() else { return };
            let Some(tech) = game.sim.cultivation(player).and_then(|c| c.techniques.into_iter().find(|t| t.slot == slot))
            else {
                ui.info = vec!["No technique found in that slot.".to_string()];
                return;
            };
            let mut items: Vec<MenuItem> = tech
                .available_evolutions
                .into_iter()
                .map(|(idx, name, desc)| {
                    MenuItem::new(
                        format!("{name} — {desc}"),
                        MenuCommand::Act(Action::ChooseTechniqueEvolution(slot, idx)),
                    )
                })
                .collect();
            items.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::new(None, None, items));
        }
        MenuCommand::Save => {
            ui.info = vec![game.save().unwrap_or_else(|e| format!("Save failed: {e}"))];
        }
        MenuCommand::Load => match game.load() {
            Ok(msg) => ui.reset_with_info(vec![msg]),
            Err(e) => ui.info = vec![format!("Load failed: {e}")],
        },
        MenuCommand::NewWorld => {
            let seed = game.seed.wrapping_add(1);
            match game.restart(seed) {
                Ok(()) => ui.reset_with_info(Vec::new()),
                Err(e) => ui.info = vec![format!("Could not generate world: {e}")],
            }
        }
        MenuCommand::OpenCollectSettings => {
            ui.menu = Some(
                ContextMenu::new(None, None, collect_settings_menu(game))
                    .with_slot_and_title(WindowSlot::ActionMenu, "Auto-Collect Rules"),
            );
            ui.info = vec!["Auto-explore (o) picks up items that pass these rules.".to_string()];
        }
        MenuCommand::ToggleCollect(category) => {
            let mut rules = game.sim.auto_collect_rules().clone();
            if let Some(i) = rules.categories.iter().position(|c| *c == category) {
                rules.categories.remove(i);
            } else {
                rules.categories.push(category);
            }
            game.sim.set_auto_collect_rules(rules);
            ui.menu = Some(
                ContextMenu::new(None, None, collect_settings_menu(game))
                    .with_slot_and_title(WindowSlot::ActionMenu, "Auto-Collect Rules"),
            );
        }
        MenuCommand::CycleCollectRatio => {
            let mut rules = game.sim.auto_collect_rules().clone();
            const STEPS: [f32; 5] = [0.0, 1.0, 2.0, 5.0, 10.0];
            let next = STEPS.iter().position(|s| *s > rules.min_value_per_weight).unwrap_or(0);
            rules.min_value_per_weight = STEPS[next];
            game.sim.set_auto_collect_rules(rules);
            ui.menu = Some(
                ContextMenu::new(None, None, collect_settings_menu(game))
                    .with_slot_and_title(WindowSlot::ActionMenu, "Auto-Collect Rules"),
            );
        }
        MenuCommand::OpenInventory => {
            ui.mode = InputMode::Inventory;
            ui.inventory_page = 0;
        }
        MenuCommand::OpenCultivation => {
            let items = build_cultivation_menu(game);
            ui.menu = Some(
                ContextMenu::new(None, None, items)
                    .with_slot_and_title(WindowSlot::ActionMenu, "Cultivation & Arts"),
            );
        }
        MenuCommand::OpenSystem => {
            ui.menu = Some(
                ContextMenu::new(None, None, system_menu(game))
                    .with_slot_and_title(WindowSlot::ActionMenu, "System"),
            );
        }
        MenuCommand::OpenProfile(who) => {
            if Some(who) != game.sim.player() && game.sim.tutorial_state().active {
                game.sim.tutorial_ui_milestone("inspect_npc");
            }
            ui.mode = InputMode::Profile(who);
            ui.menu = None;
        }
        MenuCommand::BeginGive(target) => {
            let mut entries: Vec<MenuItem> = Vec::new();
            if let Some(player) = game.sim.controlled_creature()
                && let Some(inv) = game.sim.inventory(player)
            {
                for item in &inv.carried {
                    entries.push(MenuItem::new(format!("Give the {}", item.display_name), MenuCommand::Act(Action::Give(item.entity, target))));
                }
            }
            if entries.is_empty() {
                ui.info = vec!["You carry nothing to give (equipped items must be taken off first).".to_string()];
                return;
            }
            if let Some(tile) = ui.last_menu_anchor.and_then(|(t, _)| t) {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(tile)));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::BeginBond(target) => {
            use sim_core::social::Bond;
            let mut entries = vec![
                MenuItem::new("Become friends", MenuCommand::Act(Action::ProposeBond(target, Bond::Friend))),
                MenuItem::new("Swear sibling oath", MenuCommand::Act(Action::ProposeBond(target, Bond::SwornSibling))),
                MenuItem::new("Ask them to be your master", MenuCommand::Act(Action::ProposeBond(target, Bond::Master))),
                MenuItem::new("Take them as your disciple", MenuCommand::Act(Action::ProposeBond(target, Bond::Disciple))),
            ];
            if let Some(tile) = ui.last_menu_anchor.and_then(|(t, _)| t) {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(tile)));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::BeginRomance(target) => {
            let mut entries = vec![
                MenuItem::new("Court warmly", MenuCommand::Act(Action::Court(target))),
                MenuItem::new("Confess affection", MenuCommand::Act(Action::Confess(target))),
                MenuItem::new("Propose marriage", MenuCommand::Act(Action::Marry(target))),
                MenuItem::new("Welcome a child", MenuCommand::Act(Action::HaveChild(target))),
            ];
            if let Some(player) = game.sim.controlled_creature()
                && game.sim.known_obsession(player, target).is_some_and(|obs| obs >= 40)
            {
                entries.push(MenuItem::new(
                    "Embrace obsessive devotion (Ride-or-Die)",
                    MenuCommand::Act(Action::EmbraceDevotion(target)),
                ));
                entries.push(MenuItem::new(
                    "Confront & rebuke obsession",
                    MenuCommand::Act(Action::RebukeObsession(target)),
                ));
            }
            if let Some(tile) = ui.last_menu_anchor.and_then(|(t, _)| t) {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(tile)));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::BeginOath(target) => {
            use sim_core::oaths::OathKind;
            let mut entries = vec![
                MenuItem::new(
                    format!("Swear {} — {}", OathKind::NonAggression.label(), OathKind::NonAggression.clause_summary()),
                    MenuCommand::Act(Action::SwearOath(target, OathKind::NonAggression)),
                ),
                MenuItem::new(
                    format!("Swear {} — {}", OathKind::SpareOnSurrender.label(), OathKind::SpareOnSurrender.clause_summary()),
                    MenuCommand::Act(Action::SwearOath(target, OathKind::SpareOnSurrender)),
                ),
                MenuItem::new(
                    format!("Swear {} — {}", OathKind::BloodTradePact.label(), OathKind::BloodTradePact.clause_summary()),
                    MenuCommand::Act(Action::SwearOath(target, OathKind::BloodTradePact)),
                ),
                MenuItem::new(
                    format!("Swear {} — {}", OathKind::FidelityVow.label(), OathKind::FidelityVow.clause_summary()),
                    MenuCommand::Act(Action::SwearOath(target, OathKind::FidelityVow)),
                ),
            ];
            if let Some(tile) = ui.last_menu_anchor.and_then(|(t, _)| t) {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(tile)));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::OpenFamilyTree => {
            ui.mode = InputMode::Modal(PanelKind::FamilyTree);
            ui.menu = None;
        }
        MenuCommand::CycleRomancePref => {
            if let Some(msg) = game.sim.cycle_romance_pref() {
                ui.info = vec![msg];
            }
            ui.menu = Some(ContextMenu::new(None, None, system_menu(game)));
        }
        MenuCommand::BeginSuccession => {
            let view = game.sim.family_tree_view();
            let mut entries: Vec<MenuItem> = view
                .members
                .into_iter()
                .filter(|m| m.can_succeed)
                .map(|m| {
                    let age = m.age.map_or(String::new(), |a| format!(", {a} yrs"));
                    MenuItem::new(
                        format!("Continue as {} ({}{age}, {})", m.name, m.bond, m.stage),
                        MenuCommand::SucceedAs(m.id),
                    )
                })
                .collect();
            if entries.is_empty() {
                ui.info = vec!["You have no living heir or sworn kin to inherit your path.".to_string()];
                return;
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(
                ContextMenu::new(None, None, entries)
                    .with_slot_and_title(WindowSlot::Crafting, "Crafting & Refinement"),
            );
        }
        MenuCommand::SucceedAs(heir_id) => match game.sim.succeed_as(heir_id) {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![format!("Succession failed: {e}")],
        },
        MenuCommand::OpenCrafting => {
            let mut recipes = game.sim.craft_recipes();
            recipes.sort_by_key(|r| (!r.ready, r.discipline.clone(), r.name.clone()));
            let mut entries: Vec<MenuItem> = recipes
                .into_iter()
                .map(|r| match r.blocked_reason {
                    None => MenuItem::new(
                        short_label(&format!("[{}] {} ({})", r.discipline, r.name, r.summary), 54),
                        MenuCommand::Act(Action::Craft(r.index)),
                    ),
                    Some(why) => MenuItem::new(
                        short_label(&format!("[{}] {} — {why}", r.discipline, r.name), 54),
                        MenuCommand::Close,
                    ),
                })
                .collect();
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(
                ContextMenu::new(None, None, entries)
                    .with_slot_and_title(WindowSlot::Crafting, "Crafting & Refinement"),
            );
        }
        MenuCommand::BeginInscribe(item) => {
            let mut entries: Vec<MenuItem> = game
                .sim
                .enchantments_view()
                .into_iter()
                .map(|e| {
                    let cmd = if e.ready { MenuCommand::Act(Action::InscribeItem(item, e.index)) } else { MenuCommand::Close };
                    let tag = if e.ready { "" } else { " (missing catalyst)" };
                    MenuItem::new(format!("{} — {}{tag}", e.name, e.summary), cmd)
                })
                .collect();
            entries.push(MenuItem::new("← Back", MenuCommand::OpenItemSubmenu(item)));
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::BeginSocket(item) => {
            let mut entries: Vec<MenuItem> = Vec::new();
            if let Some(player) = game.sim.controlled_creature() {
                if let Some(inv) = game.sim.inventory(player) {
                    let world = game.sim.world();
                    let reg = game.sim.content();
                    for carried in &inv.carried {
                        let socketable = world
                            .get::<sim_core::components::ItemKind>(carried.entity)
                            .and_then(|k| reg.items.get(&k.0))
                            .is_some_and(|d| d.socket_bonus_damage > 0 || d.socket_bonus_armor > 0);
                        if socketable {
                            entries.push(MenuItem::new(
                                format!("Socket {}", carried.display_name),
                                MenuCommand::Act(Action::SocketItem(item, carried.entity)),
                            ));
                        }
                    }
                }
                if let Some(w) = game.sim.wallet(player) {
                    for ck in [
                        sim_core::components::CurrencyKind::SpiritStone,
                        sim_core::components::CurrencyKind::MidSpiritStone,
                        sim_core::components::CurrencyKind::HighSpiritStone,
                        sim_core::components::CurrencyKind::ImmortalSpiritJade,
                    ] {
                        let cnt = w.count(ck);
                        if cnt > 0 {
                            entries.push(MenuItem::new(
                                format!("Draw 1 {} from pouch ({cnt})", ck.label()),
                                MenuCommand::WithdrawCurrency(ck),
                            ));
                        }
                    }
                }
            }
            if entries.is_empty() {
                ui.info = vec!["Carry a spirit stone or beast core to socket.".to_string()];
                return;
            }
            entries.push(MenuItem::new("← Back", MenuCommand::OpenItemSubmenu(item)));
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::OpenOverworld => {
            let in_ow = game.sim.in_overworld_map();
            let cur_floor = game.sim.current_floor();
            let ws = game.sim.world_state();
            let cur = ws.player_overworld_pos();
            let in_wilds = ws.overworld_pos.is_some();
            let mut entries = Vec::new();
            if in_ow {
                entries.push(MenuItem::new("Enter local area here (>)", MenuCommand::EnterLocalTile));
                entries.push(MenuItem::new("Toggle Sword-Flight", MenuCommand::ToggleSwordFlight));
            } else if cur_floor == 0 && !ws.grid.is_empty() {
                entries.push(MenuItem::new(
                    format!("Step onto {}x{} Overworld Map", ws.grid.width(), ws.grid.height()),
                    MenuCommand::EnterOverworld,
                ));
            }
            entries.push(MenuItem::new("Open Continental World Atlas (Shift+M)", MenuCommand::OpenWorldAtlas));
            for s in ws.sites.iter().filter(|s| s.discovered && s.procedural_tag.as_deref() == Some("provincial_teleport_array")) {
                entries.push(MenuItem::new(
                    short_label(&format!("Teleport Array -> {} [{},{}]", s.name, s.x, s.y), 54),
                    MenuCommand::TravelProvincialArray(s.id),
                ));
            }
            for s in ws.sites.iter().filter(|s| s.discovered) {
                let dist = ((cur.0 - s.x).abs().max((cur.1 - s.y).abs()) / 3).max(1);
                let here = if !in_ow && !in_wilds && s.id == ws.current_site { " [Here]" } else { "" };
                let ev = s.active_event.as_deref().map_or(String::new(), |e| format!(" <{e}>"));
                let clr = if s.cleared { " *" } else { "" };
                if in_ow && (s.x, s.y) != cur && entries.len() < 8 {
                    let mlbl = short_label(&format!("March -> {} [{},{}]", s.name, s.x, s.y), 54);
                    entries.push(MenuItem::new(mlbl, MenuCommand::MarchOverworld(s.id)));
                }
                let label = short_label(
                    &format!("{} [{},{}]{here}{clr}{ev} ({dist}d)", s.name, s.x, s.y),
                    54,
                );
                let cmd = if !in_ow && !in_wilds && s.id == ws.current_site {
                    MenuCommand::Close
                } else {
                    MenuCommand::TravelSite(s.id)
                };
                entries.push(MenuItem::new(label, cmd));
            }
            entries.push(MenuItem::new("View Jianghu Chronicles & Map (F7)", MenuCommand::OpenChronicles));
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(
                ContextMenu::new(None, None, entries)
                    .with_slot_and_title(WindowSlot::Crafting, "Crafting & Refinement"),
            );
        }
        MenuCommand::OpenWorldAtlas => {
            if game.sim.tutorial_state().active {
                game.sim.tutorial_ui_milestone("world_atlas");
            }
            ui.mode = InputMode::Modal(PanelKind::WorldAtlas);
            ui.menu = None;
        }
        MenuCommand::TravelProvincialArray(site_id) => match game.sim.travel_provincial_array(site_id) {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::TravelSite(site_id) => match game.sim.travel_to_site(site_id) {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenChronicles => {
            ui.mode = InputMode::Modal(PanelKind::Chronicles);
            ui.menu = None;
        }
        MenuCommand::OpenNemesisBoard => {
            ui.mode = InputMode::Modal(PanelKind::NemesisBoard);
            ui.menu = None;
        }
        MenuCommand::NemesisVerdict(target, verdict) => match game.sim.nemesis_verdict(target, verdict) {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenSectMenu => {
            if game.sim.tutorial_state().active {
                game.sim.tutorial_ui_milestone("social_panel");
            }
            let ov = game.sim.sect_overview();
            let pol = game.sim.sect_politics().clone();
            let mut entries = Vec::new();
            entries.push(MenuItem::new(
                short_label(&format!("Sect Politics & Career [{}] ▸", pol.rank.label()), 54),
                MenuCommand::OpenSectPolitics,
            ));
            entries.push(MenuItem::new("Sect Hall, Peaks & Politics overview (F6 Modal)", MenuCommand::OpenSectOverview));
            entries.push(MenuItem::new("Quest Log & Commissions ▸", MenuCommand::OpenQuestLog));
            entries.push(MenuItem::new("Jade Imperial Palace & Throne ▸", MenuCommand::OpenImperialCourt));
            entries.push(MenuItem::new("Ti Xiu Body, Soul & Xinmo Paths ▸", MenuCommand::OpenAscensionPaths));
            entries.push(MenuItem::new("Tianji Scrolls, Bounties & Masks ▸", MenuCommand::OpenTianjiScrolls));
            entries.push(MenuItem::new("Faction Wars, Treaties & Sieges ▸", MenuCommand::OpenFactionDiplomacy));
            entries.push(MenuItem::new("Natal Fabao, Alchemy & Gu Jars ▸", MenuCommand::OpenAlchemyNatal));
            entries.push(MenuItem::new("Dianxue, Chemistry, Medicine & Bloodline ▸", MenuCommand::OpenPhysicianArts));
            if !ov.state.founded {
                entries.push(MenuItem::new("Found Sect on this ground", MenuCommand::FoundSect));
            } else {
                let toggle_lbl = if ov.in_cursor_mode {
                    "Switch to Patriarch Embodiment (DirectControl)"
                } else {
                    "Switch to Sect Commander Cursor (Colony Mode)"
                };
                entries.push(MenuItem::new(toggle_lbl, MenuCommand::ToggleSectControl));
                entries.push(MenuItem::new("Sect Merit Exchange ▸", MenuCommand::OpenSectMerit));
                entries.push(MenuItem::new(
                    format!("Recruit Outer Disciple (10 spirit stones, have {})", ov.state.spirit_stones),
                    MenuCommand::RecruitDisciple,
                ));
                for d in &ov.disciples {
                    entries.push(MenuItem::new(
                        format!("Cycle job: {} [{}] ({} -> {})", d.name, d.rank, d.job.label(), d.job.next().label()),
                        MenuCommand::CycleDiscipleJob(d.id),
                    ));
                }
                entries.push(MenuItem::new("Provoke / defend Sect War raid wave", MenuCommand::TriggerSectWar));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(
                ContextMenu::new(None, None, entries)
                    .with_slot_and_title(WindowSlot::Crafting, "Crafting & Refinement"),
            );
        }
        MenuCommand::OpenSectPolitics => {
            use sim_core::sect_politics::{CouncilMotion, SectDoctrine, SectPoliticsAction};
            let pol = game.sim.sect_politics().clone();
            let mut entries = Vec::new();
            if pol.enrolled_faction.is_none() {
                entries.push(MenuItem::new("Join Azure Cloud Sect (Outer Disciple)", MenuCommand::EnrollSect("azure_cloud_sect")));
                entries.push(MenuItem::new("Join Black Wind Stronghold (Initiate)", MenuCommand::EnrollSect("black_wind_bandits")));
            } else {
                entries.push(MenuItem::new("Take 7-Year Recruitment Trial (+20 Merit)", MenuCommand::SectPoliticsAct(SectPoliticsAction::TakeRecruitmentTrial)));
                entries.push(MenuItem::new("Claim Next Rank Promotion", MenuCommand::SectPoliticsAct(SectPoliticsAction::PromoteRank)));
                entries.push(MenuItem::new(
                    format!("Study Scripture Pavilion Floor {}", pol.rank.pavilion_clearance()),
                    MenuCommand::SectPoliticsAct(SectPoliticsAction::StudyScriptureFloor(pol.rank.pavilion_clearance())),
                ));
                entries.push(MenuItem::new(format!("Contest {} Vein Budget", pol.peak.label()), MenuCommand::ContestPeakBudget(pol.peak)));
                entries.push(MenuItem::new("Council Vote: Confirm Heir Succession (5 stones)", MenuCommand::CouncilVote(CouncilMotion::ConfirmHeirSuccession, 5)));
                entries.push(MenuItem::new("Council Vote: Adopt Expansionist Doctrine", MenuCommand::CouncilVote(CouncilMotion::ShiftDoctrine(SectDoctrine::ExpansionistHegemon), 0)));
                entries.push(MenuItem::new("Law-Enforcement: Frame Rival Elder", MenuCommand::SectPoliticsAct(SectPoliticsAction::FrameRivalElder(0))));
                if pol.bully_name.is_some() {
                    entries.push(MenuItem::new("Defy Senior Bully (+12 Merit)", MenuCommand::SectPoliticsAct(SectPoliticsAction::DefyBully)));
                }
                entries.push(MenuItem::new("Broker Political Marriage Alliance", MenuCommand::SectPoliticsAct(SectPoliticsAction::PoliticalMarriage)));
                entries.push(MenuItem::new("Launch Patriarch Succession Coup", MenuCommand::SectPoliticsAct(SectPoliticsAction::LaunchSuccessionCoup)));
                entries.push(MenuItem::new("Defect & Found Breakaway Sect", MenuCommand::SectPoliticsAct(SectPoliticsAction::DefectBreakaway)));
            }
            entries.push(MenuItem::new("← Back", MenuCommand::OpenSectMenu));
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::EnrollSect(fac) => match game.sim.enroll_in_sect(fac, sim_core::sect::SectRank::OuterDisciple, sim_core::sect_politics::SectPeak::SwordPeak) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::SectPoliticsAct(act) => match game.sim.sect_politics_act(act) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ContestPeakBudget(peak) => match game.sim.contest_peak_budget(peak) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::CouncilVote(motion, bribe) => match game.sim.council_vote(motion, bribe) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenQuestLog => {
            if game.sim.tutorial_state().active {
                game.sim.tutorial_ui_milestone("social_panel");
            }
            ui.mode = InputMode::Modal(PanelKind::QuestLog);
            ui.menu = None;
        }
        MenuCommand::OpenImperialCourt => {
            ui.mode = InputMode::Modal(PanelKind::ImperialCourt);
            ui.menu = None;
        }
        MenuCommand::ImperialAct(act) => match game.sim.imperial_action(act) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenAscensionPaths => {
            ui.mode = InputMode::Modal(PanelKind::AscensionPaths);
            ui.menu = None;
        }
        MenuCommand::AscensionPathAct(act) => match game.sim.ascension_path_action(act) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenTianjiScrolls => {
            ui.mode = InputMode::Modal(PanelKind::TianjiScrolls);
            ui.menu = None;
        }
        MenuCommand::TianjiAct(act) => match game.sim.tianji_action(act) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenFactionDiplomacy => {
            ui.mode = InputMode::Modal(PanelKind::FactionDiplomacy);
            ui.menu = None;
        }
        MenuCommand::WarDiplomacyAct(act) => match game.sim.war_diplomacy_action(act) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenAlchemyNatal => {
            ui.mode = InputMode::Modal(PanelKind::AlchemyNatal);
            ui.menu = None;
        }
        MenuCommand::NatalAlchemyAct(act) => match game.sim.natal_alchemy_action(act) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenPhysicianArts => {
            ui.mode = InputMode::Modal(PanelKind::PhysicianArts);
            ui.menu = None;
        }
        MenuCommand::MartialMedicineAct(act) => match game.sim.martial_medicine_action(act) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenEcologyDivination => {
            ui.mode = InputMode::Modal(PanelKind::EcologyDivination);
            ui.menu = None;
        }
        MenuCommand::EcologyPhenomenaAct(act) => match game.sim.ecology_action(act) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenCelestialDiyu => {
            ui.mode = InputMode::Modal(PanelKind::CelestialDiyu);
            ui.menu = None;
        }
        MenuCommand::CelestialDiyuAct(act) => match game.sim.celestial_diyu_action(act) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::AcceptQuest(qid) => match game.sim.accept_quest(qid) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ClaimQuestReward(qid) => match game.sim.claim_quest_reward(qid) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenSectOverview => {
            if game.sim.tutorial_state().active {
                game.sim.tutorial_ui_milestone("social_panel");
            }
            ui.mode = InputMode::Modal(PanelKind::SectOverview);
            ui.menu = None;
        }
        MenuCommand::FoundSect => match game.sim.found_sect(None) {
            Ok(msg) => {
                ui.info = vec![msg];
                game.revision += 1;
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ToggleSectControl => match game.sim.toggle_sect_control() {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::RecruitDisciple => match game.sim.recruit_outer_disciple() {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::TriggerSectWar => match game.sim.trigger_sect_war() {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenDesignate(pos) => {
            let mut entries: Vec<MenuItem> = sim_core::sect::FacilityKind::ALL
                .iter()
                .map(|&k| MenuItem::new(format!("Designate {} ({})", k.label(), k.glyph()), MenuCommand::Designate(pos, Some(k))))
                .collect();
            entries.push(MenuItem::new("Clear facility designation", MenuCommand::Designate(pos, None)));
            if ui.last_menu_anchor.and_then(|(t, _)| t).is_some() {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(pos)));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, Some(pos), entries));
        }
        MenuCommand::Designate(pos, kind) => match game.sim.designate_facility(pos, kind) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::CycleDiscipleJob(id) => {
            let next_job = game
                .sim
                .sect_overview()
                .disciples
                .into_iter()
                .find(|d| d.id == id)
                .map(|d| d.job.next());
            if let Some(job) = next_job {
                match game.sim.assign_disciple_job(id, job) {
                    Ok(msg) => {
                        game.revision += 1;
                        ui.info = vec![msg];
                    }
                    Err(e) => ui.info = vec![e],
                }
            }
        }
        MenuCommand::OpenHeavenlyCourtMenu => {
            let ov = game.sim.immortal_overview();
            let mut entries = Vec::new();
            if !ov.ascended {
                entries.push(MenuItem::new("Challenge Ascension Tribulation", MenuCommand::AscendImmortal));
            } else {
                entries.push(MenuItem::new("Heavenly Court & Worlds Chronicle", MenuCommand::OpenHeavenlyCourtPanel));
                entries.push(MenuItem::new(
                    short_label(&format!("Sit Celestial Exam (Merit: {})", ov.merit), 54),
                    MenuCommand::TakeCelestialExam,
                ));
                entries.push(MenuItem::new("Travel Across 5 Realms & Planes ▸", MenuCommand::OpenCourtWorldsMenu));
                entries.push(MenuItem::new("Court Offices, Factions & Edicts ▸", MenuCommand::OpenCourtOfficesMenu));
                entries.push(MenuItem::new("Corrupt Bureaucracy & Altar ▸", MenuCommand::OpenCourtCorruptionMenu));
                let audit_lbl = if ov.pending_audit {
                    "! Imperial Censorate Audit Defense ▸"
                } else {
                    "Imperial Censorate & Audits ▸"
                };
                entries.push(MenuItem::new(audit_lbl, MenuCommand::OpenCourtAuditMenu));
            }
            if !ov.ascended {
                entries.push(MenuItem::new("Heavenly Court & Worlds Chronicle", MenuCommand::OpenHeavenlyCourtPanel));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(
                ContextMenu::new(None, None, entries)
                    .with_slot_and_title(WindowSlot::Crafting, "Crafting & Refinement"),
            );
        }
        MenuCommand::OpenCourtWorldsMenu => {
            let ov = game.sim.immortal_overview();
            let mut entries = Vec::new();
            for (i, (_, name, ratio, qi)) in ov.available_worlds.iter().enumerate() {
                entries.push(MenuItem::new(
                    short_label(&format!("Travel: {name} ({ratio}x, {qi}% qi)"), 54),
                    MenuCommand::TravelWorld(i as u16),
                ));
            }
            entries.push(MenuItem::new("← Back", MenuCommand::OpenHeavenlyCourtMenu));
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::OpenCourtOfficesMenu => {
            let ov = game.sim.immortal_overview();
            let mut entries = Vec::new();
            for (i, (_, name, _ministry, rank, merit_req, held)) in ov.offices.iter().enumerate() {
                let tag = if *held { " [Held]" } else { "" };
                entries.push(MenuItem::new(
                    short_label(&format!("Office R{rank}: {name} ({merit_req}m){tag}"), 54),
                    MenuCommand::ClaimOffice(i as u16),
                ));
            }
            entries.push(MenuItem::new("Pledge: Heavenly Court Ministries", MenuCommand::PledgeCourtFaction(0)));
            entries.push(MenuItem::new("Pledge: Imperial Censorate Clique", MenuCommand::PledgeCourtFaction(1)));
            entries.push(MenuItem::new("Pledge: Shattered Heaven Rebels", MenuCommand::PledgeCourtFaction(2)));
            entries.push(MenuItem::new("Edict: Decree of Immortal Rain", MenuCommand::IssueEdict(0)));
            entries.push(MenuItem::new("Edict: Astral Crusade Decree", MenuCommand::IssueEdict(1)));
            entries.push(MenuItem::new("Edict: Imperial Amnesty Seal", MenuCommand::IssueEdict(2)));
            entries.push(MenuItem::new("← Back", MenuCommand::OpenHeavenlyCourtMenu));
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::OpenCourtCorruptionMenu => {
            use sim_core::immortal::CourtCorruptionAction as C;
            let ov = game.sim.immortal_overview();
            let mut entries = vec![
                MenuItem::new("Bless Mortal Kin Tribulations (+Ward)", MenuCommand::CourtCorruptionAct(C::BlessKinTribulation)),
            ];
            if let Some((nid, nname, nrank)) = ov.mortal_nemeses.first() {
                entries.push(MenuItem::new(
                    short_label(&format!("Orbital-Smite {nname} (R{nrank})"), 54),
                    MenuCommand::CourtCorruptionAct(C::OrbitalSmiteNemesis(*nid)),
                ));
            } else {
                entries.push(MenuItem::new("Orbital-Smite Top Mortal Nemesis", MenuCommand::CourtCorruptionAct(C::OrbitalSmiteNemesis(0))));
            }
            entries.push(MenuItem::new("Whitewash Own Jade Karmic Ledger", MenuCommand::CourtCorruptionAct(C::WhitewashOwnKarma)));
            entries.push(MenuItem::new("Frame Black Wind Bandits (+1 Jade)", MenuCommand::CourtCorruptionAct(C::PlantFabricatedBounty(0))));
            entries.push(MenuItem::new("Frame Azure Cloud Sect (+1 Jade)", MenuCommand::CourtCorruptionAct(C::PlantFabricatedBounty(1))));
            entries.push(MenuItem::new("Smuggle Jade Down Ancestral Altar", MenuCommand::CourtCorruptionAct(C::SmuggleAltarJade)));
            entries.push(MenuItem::new("Smuggle Scripture Down Altar (10m)", MenuCommand::CourtCorruptionAct(C::SmuggleAltarScripture)));
            entries.push(MenuItem::new("← Back", MenuCommand::OpenHeavenlyCourtMenu));
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::OpenCourtAuditMenu => {
            use sim_core::immortal::CourtCorruptionAction as C;
            let ov = game.sim.immortal_overview();
            let mut entries = vec![
                MenuItem::new(
                    short_label(
                        &format!(
                            "Status: Evidence {}% | Heat {}%{}",
                            ov.corruption_evidence,
                            ov.purge_heat,
                            if ov.pending_audit { " [AUDIT!]" } else { "" }
                        ),
                        54,
                    ),
                    MenuCommand::Close,
                ),
                MenuItem::new("Bribe Censorate Auditor (-Evidence)", MenuCommand::CourtCorruptionAct(C::BribeCensorAuditor)),
                MenuItem::new("Burn Archive Jade Ledgers (6 Qi)", MenuCommand::CourtCorruptionAct(C::BurnJadeLedgers)),
                MenuItem::new("Frame Rival Court Official (+Merit)", MenuCommand::CourtCorruptionAct(C::FrameRivalOfficial)),
                MenuItem::new("Defy Warrant & Fight Inquisitors!", MenuCommand::CourtCorruptionAct(C::DefyAuditSquad)),
                MenuItem::new("Extort Corrupt Lords (Censor R6+)", MenuCommand::CourtCorruptionAct(C::ExtortCorruptLords)),
                MenuItem::new("← Back", MenuCommand::OpenHeavenlyCourtMenu),
                MenuItem::new("Cancel", MenuCommand::Close),
            ];
            let _ = &mut entries;
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::CourtCorruptionAct(act) => match game.sim.court_corruption_action(act) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenHeavenlyCourtPanel => {
            ui.mode = InputMode::Modal(PanelKind::HeavenlyCourt);
            ui.menu = None;
        }
        MenuCommand::AscendImmortal => match game.sim.ascend_to_immortal_realm() {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::TravelWorld(idx) => {
            let worlds = game.sim.immortal_overview().available_worlds;
            if let Some((wid, ..)) = worlds.get(idx as usize) {
                match game.sim.travel_world(wid) {
                    Ok(msg) => {
                        game.outcome = game.sim.advance_until_input();
                        game.generation += 1;
                        game.revision += 1;
                        ui.reset_with_info(vec![msg]);
                    }
                    Err(e) => ui.info = vec![e],
                }
            }
        }
        MenuCommand::TakeCelestialExam => match game.sim.take_celestial_exam() {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ClaimOffice(idx) => {
            let offices = game.sim.immortal_overview().offices;
            if let Some((oid, ..)) = offices.get(idx as usize) {
                match game.sim.claim_court_office(oid) {
                    Ok(msg) => {
                        game.revision += 1;
                        ui.info = vec![msg];
                    }
                    Err(e) => ui.info = vec![e],
                }
            }
        }
        MenuCommand::PledgeCourtFaction(which) => {
            let fid = match which {
                0 => "orthodox_court",
                1 => "censorate_clique",
                _ => "void_rebel_host",
            };
            match game.sim.pledge_court_faction(fid) {
                Ok(msg) => {
                    game.revision += 1;
                    ui.info = vec![msg];
                }
                Err(e) => ui.info = vec![e],
            }
        }
        MenuCommand::IssueEdict(kind) => match game.sim.issue_heavenly_edict(kind) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenModReport => {
            ui.mode = InputMode::Modal(PanelKind::ModReport);
            ui.menu = None;
        }
        MenuCommand::OpenControls => {
            ui.mode = InputMode::Modal(PanelKind::Controls);
            ui.menu = None;
        }
        MenuCommand::WithdrawCurrency(kind) => {
            execute(game, ui, MenuCommand::Act(Action::WithdrawCurrency(kind)));
        }
        MenuCommand::OpenPouchMenu => {
            let mut entries = Vec::new();
            if let Some(player) = game.sim.controlled_creature()
                && let Some(w) = game.sim.wallet(player)
            {
                for ck in sim_core::components::CurrencyKind::ALL {
                    let cnt = w.count(ck);
                    if cnt > 0 {
                        entries.push(MenuItem::new(
                            format!("Draw 1 {} (have {cnt})", ck.label()),
                            MenuCommand::WithdrawCurrency(ck),
                        ));
                    }
                }
            }
            if entries.is_empty() {
                ui.info = vec!["Your currency pouch is empty.".to_string()];
                return;
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(
                ContextMenu::new(None, None, entries)
                    .with_slot_and_title(WindowSlot::Crafting, "Crafting & Refinement"),
            );
        }
        MenuCommand::BeginAimedAttack(target) => {
            use sim_core::components::AimTarget;
            let mut entries = vec![
                MenuItem::new("Strike Arm (disarm / cripple) [2 qi]", MenuCommand::Act(Action::AimedAttack(target, AimTarget::Arm))),
                MenuItem::new("Sweep Legs (cripple movement) [2 qi]", MenuCommand::Act(Action::AimedAttack(target, AimTarget::Legs))),
                MenuItem::new("Crack Skull (daze + wall knockback) [2 qi]", MenuCommand::Act(Action::AimedAttack(target, AimTarget::Head))),
                MenuItem::new("Shatter Lower Dantian (ruin qi) [4 qi]", MenuCommand::Act(Action::AimedAttack(target, AimTarget::Dantian))),
            ];
            if let Some(tile) = ui.last_menu_anchor.and_then(|(t, _)| t) {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(tile)));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::BeginTrade(merchant) => {
            let Some(player) = game.sim.controlled_creature() else { return };
            let Some(view) = game.sim.trade_view(player, merchant) else {
                ui.info = vec!["They have nothing to buy or sell right now.".to_string()];
                return;
            };
            let mut entries = vec![
                MenuItem::new(
                    format!(
                        "Buy wares from {} ({} stocked | pouch {} = {}c)...",
                        view.merchant_name,
                        view.for_sale.len(),
                        view.buyer_pouch,
                        view.buyer_total_copper
                    ),
                    MenuCommand::BeginBuyFrom(merchant),
                ),
                MenuItem::new(
                    format!(
                        "Sell carried items to {} ({} sellable | their purse {} = {}c)...",
                        view.merchant_name,
                        view.can_sell.len(),
                        view.merchant_pouch,
                        view.merchant_total_copper
                    ),
                    MenuCommand::BeginSellTo(merchant),
                ),
            ];
            if let Some(tile) = ui.last_menu_anchor.and_then(|(t, _)| t) {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(tile)));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::BeginBuyFrom(merchant) => {
            let Some(player) = game.sim.controlled_creature() else { return };
            let Some(view) = game.sim.trade_view(player, merchant) else {
                ui.info = vec!["They have nothing to trade right now.".to_string()];
                return;
            };
            let mut entries: Vec<MenuItem> = view
                .for_sale
                .into_iter()
                .map(|offer| {
                    MenuItem::new(
                        format!("Buy {} ({:.1} wt) — {}c", offer.name, offer.weight, offer.price_copper),
                        MenuCommand::Act(Action::BuyItem(merchant, offer.item)),
                    )
                })
                .collect();
            if entries.is_empty() {
                entries.push(MenuItem::new(format!("({} has nothing left for sale)", view.merchant_name), MenuCommand::BeginTrade(merchant)));
            }
            entries.push(MenuItem::new("← Back", MenuCommand::BeginTrade(merchant)));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::BeginSellTo(merchant) => {
            let Some(player) = game.sim.controlled_creature() else { return };
            let Some(view) = game.sim.trade_view(player, merchant) else {
                ui.info = vec!["They have nothing to trade right now.".to_string()];
                return;
            };
            let mut entries: Vec<MenuItem> = view
                .can_sell
                .into_iter()
                .map(|offer| {
                    MenuItem::new(
                        format!("Sell {} ({:.1} wt) — +{}c", offer.name, offer.weight, offer.price_copper),
                        MenuCommand::Act(Action::SellItem(merchant, offer.item)),
                    )
                })
                .collect();
            if entries.is_empty() {
                entries.push(MenuItem::new("(No unequipped tradeable items in pack)", MenuCommand::BeginTrade(merchant)));
            }
            entries.push(MenuItem::new("← Back", MenuCommand::BeginTrade(merchant)));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::HarvestOrgan(target, kind) => match game.sim.harvest_organ(target, kind) {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::RefineCorpsePuppet(target) => match game.sim.refine_corpse_puppet(target) {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::PrisonAct(act) => match game.sim.prison_action(act) {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ShackleCaptive(target) => match game.sim.shackle_captive(target) {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::CaptiveAct(target, act) => match game.sim.captive_action(target, act) {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenSectMerit => {
            if let Err(e) = game.sim.can_use_sect_exchange() {
                ui.info = vec![e];
            } else {
                let merit = game.sim.sect_merit();
                ui.info = vec![format!("SECT MERIT EXCHANGE — Current Merit: {merit}")];
                let mut entries = vec![
                    MenuItem::new("Donate 2 spirit stones (+10 merit)", MenuCommand::SectDonateStones(2)),
                    MenuItem::new("Donate contraband/herbs from pack ▸", MenuCommand::OpenSectDonateItem),
                ];
                for (i, offer) in sim_core::commerce::sect_merit_catalog().iter().enumerate() {
                    entries.push(MenuItem::new(
                        format!("{} ({}m)", offer.name, offer.merit_cost),
                        MenuCommand::SectExchange(i as u8),
                    ));
                }
                entries.push(MenuItem::new("Close", MenuCommand::Close));
                ui.menu = Some(ContextMenu::sub(ui, None, entries));
            }
        }
        MenuCommand::SectDonateStones(n) => {
            match game.sim.sect_merit_donate_stones(n) {
                Ok(msg) => {
                    game.revision += 1;
                    ui.info = vec![msg];
                }
                Err(e) => ui.info = vec![e],
            }
            execute(game, ui, MenuCommand::OpenSectMerit);
        }
        MenuCommand::OpenSectDonateItem => {
            let mut entries = Vec::new();
            if let Some(p) = game.sim.controlled_creature()
                && let Some(inv) = game.sim.inventory(p)
            {
                for item in inv.carried.iter().take(9) {
                    entries.push(MenuItem::new(
                        format!("Donate {}", item.display_name),
                        MenuCommand::SectDonateItem(item.entity),
                    ));
                }
            }
            if entries.is_empty() {
                entries.push(MenuItem::new("(No items in pack)", MenuCommand::OpenSectMerit));
            }
            entries.push(MenuItem::new("← Back", MenuCommand::OpenSectMerit));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::SectDonateItem(item) => {
            match game.sim.sect_merit_donate_item(item) {
                Ok(msg) => {
                    game.revision += 1;
                    ui.info = vec![msg];
                }
                Err(e) => ui.info = vec![e],
            }
            execute(game, ui, MenuCommand::OpenSectMerit);
        }
        MenuCommand::SectExchange(idx) => match game.sim.sect_merit_exchange(idx) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => {
                ui.info = vec![e];
                execute(game, ui, MenuCommand::OpenSectMerit);
            }
        },
        MenuCommand::OpenAuction => match game.sim.open_auction() {
            Ok(banner) => {
                game.revision += 1;
                show_auction_menu(game, ui, Some(banner));
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::AuctionRefresh => show_auction_menu(game, ui, None),
        MenuCommand::AuctionBid(jump) => match game.sim.auction_bid(jump) {
            Ok(msg) => {
                game.revision += 1;
                show_auction_menu(game, ui, Some(msg));
            }
            Err(e) => show_auction_menu(game, ui, Some(e)),
        },
        MenuCommand::AuctionIntimidate => match game.sim.auction_intimidate() {
            Ok(msg) => {
                game.revision += 1;
                show_auction_menu(game, ui, Some(msg));
            }
            Err(e) => show_auction_menu(game, ui, Some(e)),
        },
        MenuCommand::AuctionPass => match game.sim.auction_pass() {
            Ok(msg) => {
                game.revision += 1;
                show_auction_menu(game, ui, Some(msg));
            }
            Err(e) => show_auction_menu(game, ui, Some(e)),
        },
        MenuCommand::OpenAuctionConsign => {
            let mut entries = Vec::new();
            if let Some(p) = game.sim.controlled_creature()
                && let Some(inv) = game.sim.inventory(p)
            {
                for item in inv.carried.iter().take(9) {
                    entries.push(MenuItem::new(
                        format!("Consign {}", item.display_name),
                        MenuCommand::AuctionConsign(item.entity),
                    ));
                }
            }
            if entries.is_empty() {
                entries.push(MenuItem::new("(No items in pack)", MenuCommand::AuctionRefresh));
            }
            entries.push(MenuItem::new("← Back", MenuCommand::AuctionRefresh));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::AuctionConsign(item) => match game.sim.auction_consign(item) {
            Ok(msg) => {
                game.revision += 1;
                show_auction_menu(game, ui, Some(msg));
            }
            Err(e) => show_auction_menu(game, ui, Some(e)),
        },
        MenuCommand::AuctionStalk(idx) => match game.sim.auction_stalk_winner(idx) {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => show_auction_menu(game, ui, Some(e)),
        },
        MenuCommand::OpenLearnSkills(npc) => {
            let offers = game.sim.teachable_skills(npc);
            let mut entries: Vec<MenuItem> = offers
                .into_iter()
                .map(|o| {
                    let lbl = format!("{} Lv{} ({})", short_label(&o.name, 26), o.teacher_level, short_label(&o.access_note, 16));
                    MenuItem::new(lbl, MenuCommand::LearnSkillFromNpc(npc, o.skill_ref))
                })
                .collect();
            if entries.is_empty() {
                entries.push(MenuItem::new("(No unfamiliar skills available)", MenuCommand::Close));
            }
            if let Some(tile) = ui.last_menu_anchor.and_then(|(t, _)| t) {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(tile)));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::LearnSkillFromNpc(npc, skill) => match game.sim.learn_skill_from_npc(npc, skill) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
                execute(game, ui, MenuCommand::OpenLearnSkills(npc));
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenCustomArtMenu => {
            use sim_core::dao_creation::CustomArtKind as K;
            let mut entries = vec![
                MenuItem::new("Found Martial Strike ▸", MenuCommand::OpenCustomArtDaoMenu(K::MartialStrike)),
                MenuItem::new("Found Qi Projection ▸", MenuCommand::OpenCustomArtDaoMenu(K::QiBolt)),
                MenuItem::new("Found Footwork Art ▸", MenuCommand::OpenCustomArtDaoMenu(K::FootworkLeap)),
                MenuItem::new("Found Breathing Recovery ▸", MenuCommand::OpenCustomArtDaoMenu(K::GuardHeal)),
                MenuItem::new("Found Cultivation Scripture ▸", MenuCommand::OpenCustomArtDaoMenu(K::CultivationMethod)),
            ];
            for (idx, art) in game.sim.custom_arts_view().into_iter().enumerate() {
                let sname = short_label(&art.name, 24);
                entries.push(MenuItem::new(
                    format!("Revise {sname} ({}%)", art.perfection),
                    MenuCommand::ReviseCustomArt(idx as u16),
                ));
                entries.push(MenuItem::new(
                    format!("Transcribe {sname} (Jade Slip)"),
                    MenuCommand::TranscribeCustomArt(idx as u16),
                ));
            }
            entries.push(MenuItem::new("← Back", MenuCommand::OpenCultivation));
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(
                ContextMenu::new(None, None, entries)
                    .with_slot_and_title(WindowSlot::Crafting, "Crafting & Refinement"),
            );
        }
        MenuCommand::OpenCustomArtDaoMenu(kind) => {
            let player_daos = game
                .sim
                .controlled_creature()
                .and_then(|p| game.sim.world().get::<sim_core::components::DaoMastery>(p))
                .map(|dm| dm.daos.clone())
                .unwrap_or_default();
            let dao_ids: Vec<String> = game.sim.content().daos.keys().cloned().collect();
            let mut indexed: Vec<(usize, String, u32)> = dao_ids
                .into_iter()
                .enumerate()
                .map(|(i, id)| {
                    let pts = player_daos.get(&id).copied().unwrap_or(0);
                    (i, id, pts)
                })
                .collect();
            indexed.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.1.cmp(&b.1)));
            let mut entries: Vec<MenuItem> = indexed
                .into_iter()
                .map(|(idx, id, pts)| {
                    MenuItem::new(
                        format!("{} ({pts} pts)", short_label(&capitalize(&id), 24)),
                        MenuCommand::CreateCustomArt(kind, idx as u16),
                    )
                })
                .collect();
            entries.push(MenuItem::new("← Back", MenuCommand::OpenCustomArtMenu));
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(
                ContextMenu::new(None, None, entries)
                    .with_slot_and_title(WindowSlot::Crafting, "Crafting & Refinement"),
            );
        }
        MenuCommand::CreateCustomArt(kind, dao_idx) => {
            let dao_id = game.sim.content().daos.keys().nth(dao_idx as usize).cloned();
            if let Some(dao) = dao_id {
                let spec = sim_core::dao_creation::CustomArtSpec {
                    name: String::new(),
                    kind,
                    dao,
                    element: None,
                };
                match game.sim.create_custom_art(spec) {
                    Ok(msg) => {
                        game.revision += 1;
                        ui.info = vec![msg];
                        execute(game, ui, MenuCommand::OpenCustomArtMenu);
                    }
                    Err(e) => ui.info = vec![e],
                }
            }
        }
        MenuCommand::ReviseCustomArt(idx) => {
            let art_id = game.sim.custom_arts_view().get(idx as usize).map(|a| a.id.clone());
            if let Some(id) = art_id {
                match game.sim.revise_custom_art(&id) {
                    Ok(msg) => {
                        game.revision += 1;
                        ui.info = vec![msg];
                        execute(game, ui, MenuCommand::OpenCustomArtMenu);
                    }
                    Err(e) => ui.info = vec![e],
                }
            }
        }
        MenuCommand::TranscribeCustomArt(idx) => {
            let art_id = game.sim.custom_arts_view().get(idx as usize).map(|a| a.id.clone());
            if let Some(id) = art_id {
                match game.sim.transcribe_art_manual(&id) {
                    Ok(_) => {
                        game.revision += 1;
                        ui.info = vec!["Inscribed Jade Slip created in your bag.".to_string()];
                    }
                    Err(e) => ui.info = vec![e],
                }
            }
        }
        MenuCommand::SealingArrayAct(array, act) => match game.sim.sealing_array_action(array, act) {
            Ok(msg) => {
                game.revision += 1;
                if game.sim.all_players_dead() {
                    game.outcome = AdvanceOutcome::PlayerDead;
                }
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::AncientPrisonerAct(prisoner, act) => match game.sim.ancient_prisoner_action(prisoner, act) {
            Ok(msg) => {
                game.revision += 1;
                if game.sim.all_players_dead() {
                    game.outcome = AdvanceOutcome::PlayerDead;
                }
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenRingSoulMenu(ring) => {
            use sim_core::possession::RingSoulAction as R;
            let note = game
                .sim
                .world()
                .get::<sim_core::components::ItemInstance>(ring)
                .and_then(|i| i.ring_soul.as_ref())
                .map(|r| format!("{} [{}] ({}% erosion)", short_label(&r.mentor_name, 22), r.dao, r.erosion));
            let mut entries = Vec::new();
            if let Some(header) = note {
                entries.push(MenuItem::new(header, MenuCommand::Close));
            }
            entries.push(MenuItem::new("Seek Dao Guidance (+Dao/+Soul)", MenuCommand::RingSoulAct(ring, R::SeekGuidance)));
            entries.push(MenuItem::new("Learn Ring's Secret Art", MenuCommand::RingSoulAct(ring, R::LearnSecretSkill)));
            entries.push(MenuItem::new("Borrow Ring Power (+Qi/+HP)", MenuCommand::RingSoulAct(ring, R::BorrowPower)));
            entries.push(MenuItem::new("Exorcise Remnant Soul", MenuCommand::RingSoulAct(ring, R::Exorcise)));
            entries.push(MenuItem::new("← Back", MenuCommand::OpenItemMenu(ring)));
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::RingSoulAct(ring, act) => match game.sim.ring_soul_action(ring, act) {
            Ok(msg) => {
                game.revision += 1;
                if game.sim.all_players_dead() {
                    game.outcome = AdvanceOutcome::PlayerDead;
                    ui.reset_with_info(vec![msg]);
                } else {
                    let exorcised = game
                        .sim
                        .world()
                        .get::<sim_core::components::ItemInstance>(ring)
                        .and_then(|i| i.ring_soul.as_ref())
                        .is_none_or(|r| r.exorcised);
                    ui.info = vec![msg];
                    if exorcised {
                        ui.menu = None;
                    } else {
                        execute(game, ui, MenuCommand::OpenRingSoulMenu(ring));
                    }
                }
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::PonderStele(stele) => match game.sim.ponder_stele(stele) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::SnatchSentientPill(pill) => match game.sim.snatch_sentient_pill(pill) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::PossessBody(target) => match game.sim.possess_body(target) {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::EnterOverworld => match game.sim.enter_overworld() {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(_) => {
                execute(game, ui, MenuCommand::OpenOverworld);
            }
        },
        MenuCommand::EnterLocalTile => match game.sim.enter_local_tile() {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ToggleSwordFlight => match game.sim.toggle_sword_flight() {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::MarchOverworld(site_id) => {
            if !game.sim.in_overworld_map() {
                let _ = game.sim.enter_overworld();
            }
            if let Some((x, y, sname)) = game
                .sim
                .world_state()
                .sites
                .iter()
                .find(|s| s.id == site_id)
                .map(|s| (s.x, s.y, s.name.clone()))
            {
                game.generation += 1;
                game.revision += 1;
                game.act(Action::TravelTo(GridPos::new(x, y)));
                ui.reset_with_info(vec![format!("Marching toward {sname} [{x},{y}]...")]);
            } else {
                ui.info = vec!["Unknown site destination.".to_string()];
            }
        }
        MenuCommand::DigWall(pos) => match game.sim.dig_wall(pos) {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ConstructDongfu(pos, kind) => match game.sim.construct_dongfu(pos, kind) {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::InspectFengShui(pos) => {
            let fs = game.sim.feng_shui_at(pos);
            let jur = game.sim.current_jurisdiction_label();
            let mut info = vec![
                format!(
                    "Feng Shui: {} (score {:+}) | Med {:+}% | Alch {:+}",
                    fs.grade.label(),
                    fs.score,
                    fs.meditation_pct,
                    fs.alchemy_bonus
                ),
                format!(
                    "Parcel: {jur} | Enclosed: {} ({} tiles)",
                    if fs.enclosed { "yes" } else { "no" },
                    fs.room_tiles
                ),
            ];
            for n in fs.notes {
                info.push(format!("  - {n}"));
            }
            ui.info = info;
        }
        MenuCommand::BuyLandDeed => match game.sim.buy_land_deed() {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::PayLandTax(target) => match game.sim.pay_land_tax(target) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::StartGateChallenge => match game.sim.start_gate_challenge() {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::EnterTournament => match game.sim.enter_tournament() {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::VisitTeahouse => match game.sim.visit_teahouse() {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ImpostorAct(target, act) => match game.sim.impostor_action(target, act) {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ToggleSpeciesForm => match game.sim.toggle_species_form() {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::SculptVisage => match game.sim.sculpt_bone_visage() {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::UnmaskHorrify => match game.sim.unmask_horrify() {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::WashSpiritSpring => match game.sim.wash_in_spirit_spring() {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenDevourMetal => {
            let mut entries: Vec<MenuItem> = game
                .sim
                .metallic_inventory_items()
                .into_iter()
                .take(8)
                .map(|(it, name)| MenuItem::new(short_label(&format!("Devour {name}"), 54), MenuCommand::DevourMetal(it)))
                .collect();
            if entries.is_empty() {
                entries.push(MenuItem::new("(No metallic gear in pack)", MenuCommand::Close));
            }
            let ppos = game.sim.player_pos();
            if let Some(pos) = ppos {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileSubmenu(pos, TileSubcategory::SpeciesMenu(pos))));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, ppos, entries));
        }
        MenuCommand::DevourMetal(item) => match game.sim.devour_metal_item(item) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::BondWielder(target) => match game.sim.bond_wielder(target) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::DetachWielder => match game.sim.detach_wielder() {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::WhisperWielderDao => match game.sim.wielder_whisper_dao() {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::StitchCorpse(target) => match game.sim.stitch_corpse_flesh(target) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenStokeFurnace => {
            let mut entries = vec![MenuItem::new("Burn 1 Spirit Stone from Pouch", MenuCommand::StokeFurnacePouch)];
            for (it, name) in game.sim.fuel_inventory_items().into_iter().take(7) {
                entries.push(MenuItem::new(short_label(&format!("Burn {name}"), 54), MenuCommand::StokeFurnace(it)));
            }
            let ppos = game.sim.player_pos();
            if let Some(pos) = ppos {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileSubmenu(pos, TileSubcategory::SpeciesMenu(pos))));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, ppos, entries));
        }
        MenuCommand::StokeFurnace(item) => match game.sim.stoke_chest_furnace(item) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::StokeFurnacePouch => match game.sim.stoke_chest_furnace_from_pouch() {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::GhostPhase(dir) => match game.sim.species_phase_step(dir) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::FurnitureAct(sid, act) => match game.sim.furniture_action(sid, act) {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::HarvestNode(node) => match game.sim.harvest_node(node) {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::SearchTrapdoors => match game.sim.search_nearby_secrets() {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ToggleFengShuiOverlay => {
            if game.sim.tutorial_state().active {
                game.sim.tutorial_ui_milestone("feng_shui_overlay");
            }
            ui.feng_shui_overlay = !ui.feng_shui_overlay;
            game.revision += 1;
            let state = if ui.feng_shui_overlay {
                let rooms = game.sim.inspect_feng_shui_rooms();
                let cur = game.sim.player_pos().map(|p| game.sim.feng_shui_at(p));
                let cur_note = cur.map_or_else(String::new, |r| {
                    format!(" Here: {} [{} {:+}]", r.room_role.label(), r.grade.short_label(), r.score)
                });
                format!("Feng Shui Room Overlay ON ({} enclosed room(s)).{cur_note}", rooms.len())
            } else {
                "Feng Shui Room Overlay OFF.".to_string()
            };
            ui.info = vec![state];
        }
        MenuCommand::OpenArchitectMenu => {
            let Some(ppos) = game.sim.player_pos() else { return };
            let cur_tile = game.sim.tile_map().get(ppos);
            let adj_water = sim_core::Direction::ALL
                .into_iter()
                .map(|d| ppos.step(d))
                .find(|p| game.sim.tile_map().get(*p).is_water());
            let adj_empty = sim_core::Direction::ALL
                .into_iter()
                .map(|d| ppos.step(d))
                .find(|p| game.sim.tile_map().is_walkable(*p) && !game.sim.tile_map().get(*p).is_water());
            let mut entries = vec![
                MenuItem::new("Toggle Feng Shui Overlay (Shift+F)", MenuCommand::ToggleFengShuiOverlay),
                MenuItem::new("Lay Wood Floor here (1x Timber Plank)", MenuCommand::ArchitectFloor(ppos, sim_core::Tile::WoodFloor)),
                MenuItem::new("Lay Flagstone Road here (1x Cut Stone)", MenuCommand::ArchitectFloor(ppos, sim_core::Tile::PavedRoad)),
                MenuItem::new("Lay Jade Chamber Tile here (1x Jade Slab)", MenuCommand::ArchitectFloor(ppos, sim_core::Tile::JadeFloor)),
            ];
            if let Some(wpos) = adj_water {
                entries.push(MenuItem::new("Build Timber Bridge (2x Timber Plank)", MenuCommand::ArchitectFloor(wpos, sim_core::Tile::Bridge)));
            }
            if let Some(epos) = adj_empty {
                entries.push(MenuItem::new("Build Lattice Window East/Adj (1x Plank)", MenuCommand::ArchitectWall(epos, true)));
                entries.push(MenuItem::new("Build Stone/Wood Wall Adj (1x Block/Plank)", MenuCommand::ArchitectWall(epos, false)));
                if let Some(player) = game.sim.player()
                    && let Some(inv) = game.sim.inventory(player)
                {
                    for it in inv.carried {
                        if let Some(inst) = game.sim.world().get::<sim_core::components::ItemInstance>(it.entity)
                            && inst.furniture_def.is_some()
                        {
                            entries.push(MenuItem::new(
                                short_label(&format!("Place {}", it.display_name), 54),
                                MenuCommand::PlaceFurnitureKit(it.entity, epos),
                            ));
                        }
                    }
                }
            }
            let _ = cur_tile;
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(
                ContextMenu::new(Some(ppos), None, entries)
                    .with_slot_and_title(WindowSlot::ActionMenu, "Dongfu Architect"),
            );
        }
        MenuCommand::ArchitectFloor(pos, tile) => match game.sim.lay_architect_floor(pos, tile) {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ArchitectWall(pos, is_window) => match game.sim.build_architect_wall(pos, is_window) {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::PlaceFurnitureKit(kit, pos) => match game.sim.place_furniture_kit(kit, pos) {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::Close => {}
    }
    finalize_open_menu(game, ui);
    ui.revision += 1;
}

pub fn show_auction_menu(game: &mut Game, ui: &mut UiState, banner_note: Option<String>) {
    let Some(av) = game.sim.auction_view() else {
        ui.info = vec!["No active black-market auction right now.".to_string()];
        return;
    };
    ui.mode = InputMode::Normal;
    let mut info = vec![format!(
        "BLACK-MARKET AUCTION — Lot {}/{} (R{}) | Pouch: {}c",
        av.active_lot.min(av.total_lots),
        av.total_lots,
        av.round,
        av.player_copper
    )];
    info.push(format!(
        "Lot: {} ({}){}  [High Bid: {}c — {}]",
        av.lot_title,
        av.category_note,
        if av.contraband { " [Contraband]" } else { "" },
        av.high_bid,
        av.high_bidder_label
    ));
    if let Some(note) = banner_note {
        info.push(note);
    } else {
        info.push(av.status_line.clone());
    }
    ui.info = info;
    let mut entries = Vec::new();
    if !av.finished {
        entries.push(MenuItem::new(
            format!("[Lot {}/{} R{}] Bid {}c ({})", av.active_lot, av.total_lots, av.round, av.high_bid, av.high_bidder_label),
            MenuCommand::AuctionRefresh,
        ));
        entries.push(MenuItem::new(format!("Raise bid -> {}c", av.min_raise), MenuCommand::AuctionBid(false)));
        entries.push(MenuItem::new(format!("Jump bid -> {}c (shock)", av.jump_bid), MenuCommand::AuctionBid(true)));
        entries.push(MenuItem::new("Intimidate bidders (-karma)", MenuCommand::AuctionIntimidate));
        entries.push(MenuItem::new("Pass / settle current lot", MenuCommand::AuctionPass));
    } else {
        entries.push(MenuItem::new("(Today's auction lots concluded)", MenuCommand::AuctionRefresh));
    }
    entries.push(MenuItem::new("Consign organ / contraband ▸", MenuCommand::OpenAuctionConsign));
    for (idx, w) in av.won_by_npcs.iter().enumerate() {
        if !w.stalked {
            entries.push(MenuItem::new(
                format!("Stalk winner: {}", w.winner_name),
                MenuCommand::AuctionStalk(idx as u8),
            ));
        }
    }
    entries.push(MenuItem::new("Leave Auction Hall", MenuCommand::Close));
    ui.menu = Some(
        ContextMenu::new(None, None, entries)
            .with_slot_and_title(WindowSlot::ActionMenu, "Black-Market Auction"),
    );
    finalize_open_menu(game, ui);
}

/// Next visible hostile after `from`, ordered by distance from player.
pub fn next_target(game: &mut Game, from: GridPos) -> Option<GridPos> {
    let views = game.sim.entity_views();
    let player = views.iter().find(|v| v.is_player)?.pos;
    let mut targets: Vec<GridPos> = views.iter().filter(|v| v.hostile && v.visible && !v.dead).map(|v| v.pos).collect();
    targets.sort_by_key(|p| (player.chebyshev(*p), p.y, p.x));
    let current = targets.iter().position(|p| *p == from);
    match current {
        Some(i) => targets.get((i + 1) % targets.len()).copied(),
        None => targets.first().copied(),
    }
}

pub fn pick_up_here(game: &mut Game, ui: &mut UiState) {
    let Some(pos) = game.sim.player_pos() else { return };
    let items = game.sim.items_at(pos);
    match items.len() {
        0 => {
            ui.info = vec!["There is nothing here to pick up.".to_string()];
            ui.revision += 1;
        }
        1 => execute(game, ui, MenuCommand::Act(Action::PickUp(items[0].entity))),
        _ => {
            let mut entries: Vec<MenuItem> = items
                .iter()
                .take(8)
                .map(|i| MenuItem::new(format!("Pick up the {}", i.display_name), MenuCommand::Act(Action::PickUp(i.entity))))
                .collect();
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(
                ContextMenu::new(Some(pos), None, entries)
                    .with_slot_and_title(WindowSlot::ContextPopup, "Pick Up"),
            );
            finalize_open_menu(game, ui);
            ui.revision += 1;
        }
    }
}


