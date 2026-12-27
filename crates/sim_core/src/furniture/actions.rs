//! `Simulation::furniture_action` dispatcher and basement/site snapshot transitions.

use crate::components::*;
use crate::content::FurnitureCategory;
use crate::dungeon::{rows_to_tileset, tileset_rows};
use crate::fov::TileSet;
use crate::grid::{GridPos, Tile, TileMap};
use crate::persona_stats::PersonaStats;
use crate::rng::{SimRng, streams};
use crate::save::{EntitySave, ReplayCommand, save_entity, spawn_entities};
use crate::sim::{ActiveBiome, Simulation, ZoneName};
use crate::skills::{SkillId, practice, skill_level};
use crate::surfaces::SurfaceMap;
use crate::systems::{PlayerVision, push_log};
use crate::world_sim::{SiteSnapshot, WorldState};
use bevy_ecs::prelude::*;
use std::collections::BTreeSet;
use super::*;
use super::homestead::{any_faction_witness_sees, detonate_chest_trap, furniture_at_or_adjacent};
use super::spawn::stock_furniture_chest;

pub(crate) fn storage_chest_at_or_adjacent(
    world: &mut World,
    ppos: GridPos,
    target_sid: u64,
) -> Result<(Entity, GridPos, PlacedFurniture, crate::content::FurnitureDef), String> {
    let (fe, fpos, pf) = furniture_at_or_adjacent(world, ppos, target_sid)?;
    let def = world
        .resource::<ContentRegistry>()
        .furniture
        .get(&pf.def_id)
        .cloned()
        .ok_or_else(|| "Unknown furniture type.".to_string())?;
    if def.category != FurnitureCategory::Storage {
        return Err("That fixture has no storage compartment.".to_string());
    }
    Ok((fe, fpos, pf, def))
}

/// True if a furniture definition ID is a protected fixture that cannot be destroyed by mundane force.
pub fn is_protected_furniture_id(id: &str) -> bool {
    id.starts_with("auction_")
        || id.starts_with("palace_")
        || id.starts_with("portal_")
        || id.starts_with("exit_")
        || matches!(
            id,
            "imperial_edict_archive"
                | "ancient_inheritance_altar"
                | "vault_array_node"
                | "vault_spirit_barrier"
                | "immortal_ascension_pool"
                | "ascension_dao_stele"
                | "ascension_relay_altar"
                | "fengshen_investiture_stele"
                | "clan_bloodline_trial_altar"
                | "golden_celestial_gate"
                | "yaochi_peach_tree"
                | "book_of_life_and_death_pedestal"
                | "meng_po_cauldron"
                | "six_paths_wheel"
                | "prisoner_iron_cage"
                | "storyteller_drum_stand"
        )
}

/// True if a placed furniture fixture can be smashed and destroyed by mundane force or techniques.
/// Protected story/auction/palace/puzzle/portal fixtures and basement trapdoors are indestructible.
pub fn is_destructible_furniture(world: &World, fe: Entity) -> bool {
    let Some(pf) = world.get::<PlacedFurniture>(fe) else {
        return false;
    };
    if pf.basement_id.is_some() {
        return false;
    }
    let id = pf.def_id.as_str();
    if is_protected_furniture_id(id) {
        return false;
    }
    let reg = world.resource::<ContentRegistry>();
    if let Some(def) = reg.furniture.get(id)
        && def.category == FurnitureCategory::Trapdoor
    {
        return false;
    }
    true
}

/// Apply damage to a destructible furniture prop. Returns `Ok((destroyed, log_msg))`.
pub fn damage_destructible_furniture(
    world: &mut World,
    attacker: Entity,
    fe: Entity,
    raw_dmg: i32,
) -> Result<(bool, String), String> {
    let Some(pf_snap) = world.get::<PlacedFurniture>(fe).cloned() else {
        return Err("There is nothing destructible there.".to_string());
    };
    let (fname, fpos, fsid) = (
        world
            .get::<DisplayName>(fe)
            .map_or_else(|| pf_snap.def_id.clone(), |d| d.0.clone()),
        world.get::<GridPos>(fe).copied().unwrap_or(GridPos::new(0, 0)),
        world.get::<StableId>(fe).map_or(0, |s| s.0),
    );
    if !is_destructible_furniture(world, fe) {
        return Err(format!("Ancient wards protect the {fname} from mundane force."));
    }
    let base_hp = world
        .resource::<ContentRegistry>()
        .furniture
        .get(&pf_snap.def_id)
        .map_or(20, |d| d.base_hp.max(20));
    let dmg = raw_dmg.max(1);
    let (hp_left, max_hp) = {
        let mut pf = world.get_mut::<PlacedFurniture>(fe).expect("checked");
        if pf.max_hp <= 0 {
            pf.max_hp = base_hp;
            pf.hp = base_hp;
        }
        pf.hp = (pf.hp - dmg).max(0);
        (pf.hp, pf.max_hp)
    };
    let is_stone = matches!(
        pf_snap.material.as_str(),
        "stone" | "basalt" | "jade" | "spirit_jade" | "frost_jade" | "limestone" | "sandstone"
    );
    let is_metal = matches!(
        pf_snap.material.as_str(),
        "metal" | "iron" | "spirit_iron" | "star_iron" | "copper" | "bronze"
    );

    if hp_left > 0 {
        let mut pq = world.resource_mut::<crate::scene_popups::ScenePopupQueue>();
        pq.push_floating(fpos, format!("-{dmg}"), "damage");
        pq.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
            cx: fpos.x,
            cy: fpos.y,
            cells: vec![(fpos.x, fpos.y)],
            motif: if is_stone { "earth_crack" } else { "sword_crescent" }.to_string(),
            color_slot: if is_stone { 14 } else { 28 },
            shockwave: false,
        });
        let msg = format!("You strike the {fname} (-{dmg} HP, {hp_left}/{max_hp} left).");
        push_log(world, msg.clone());
        return Ok((false, msg));
    }

    // Spill any stored inventory onto the floor tile before despawning.
    let contents: Vec<Entity> = world
        .get::<Inventory>(fe)
        .map(|i| i.items.clone())
        .unwrap_or_default();
    let spilled = contents.len();
    for it in contents {
        if let Ok(mut e) = world.get_entity_mut(it) {
            e.insert(fpos);
        }
    }

    // 50% salvage drop in unowned / Secret Realm zones.
    let mut dropped_salvage = None;
    if pf_snap.owner_faction.is_none() && world.resource_mut::<SimRng>().chance(50) {
        let salvage_id = if is_stone {
            "raw_stone_chunk"
        } else if is_metal {
            "metal_ingot"
        } else {
            "timber_plank"
        };
        let def_opt = world.resource::<ContentRegistry>().items.get(salvage_id).cloned();
        if let Some(def) = def_opt {
            let sid = {
                let mut n = world.resource_mut::<crate::sim::NextStableId>();
                n.0 += 1;
                StableId(n.0)
            };
            world.spawn((
                sid,
                fpos,
                DisplayName(def.name.clone()),
                Appearance {
                    glyph: def.glyph,
                    palette_index: def.palette_index.0,
                    sprite: def.sprite.clone(),
                },
                ItemKind(def.id.clone()),
            ));
            dropped_salvage = Some(def.name);
        }
    }

    if world.get_entity(fe).is_ok() {
        let _ = world.despawn(fe);
    }
    crate::systems::invalidate_all_viewsheds(world);

    {
        let mut pq = world.resource_mut::<crate::scene_popups::ScenePopupQueue>();
        pq.push_vfx(crate::scene_popups::VfxEvent::Slide {
            entity_sid: fsid,
            from_x: fpos.x,
            from_y: fpos.y,
            to_x: fpos.x,
            to_y: fpos.y,
            impact: if is_stone { "wall" } else { "door" }.to_string(),
        });
        pq.push_floating(fpos, "SMASHED!", "smash");
    }

    let mut note = String::new();
    if spilled > 0 {
        note.push_str(&format!(" {spilled} item(s) spill out!"));
    }
    if let Some(sname) = dropped_salvage {
        note.push_str(&format!(" Salvaged 1x {sname}."));
    }

    // Witnessed vandalism penalty if owned by a faction.
    if let Some(fac) = pf_snap.owner_faction.as_deref()
        && world.get::<DirectPlayerControl>(attacker).is_some()
        && any_faction_witness_sees(world, fac, fpos)
    {
        crate::social::add_reputation(world, fac, -12);
        note.push_str(&format!(" Witnesses condemn your vandalism (-12 {fac} standing)."));
    }

    let msg = format!("You smash the {fname} to pieces!{note}");
    push_log(world, msg.clone());
    Ok((true, msg))
}

impl Simulation {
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

        if act == FurnitureAction::ExitAuctionHall {
            return self.exit_auction_hall_inner(record);
        }

        if act == FurnitureAction::ExitJadePalace {
            return self.exit_jade_palace_inner(record);
        }

        match act {
            FurnitureAction::EnterWulinPeak => return self.enter_wulin_assembly(record),
            FurnitureAction::ExitWulinPeak => return self.exit_wulin_assembly(record),
            FurnitureAction::WulinBanquetSpotPoison => {
                return self.wulin_banquet_action(crate::wulin_assembly::WulinBanquetAction::SpotPoisonPlot, record);
            }
            FurnitureAction::WulinBanquetToast => {
                return self.wulin_banquet_action(crate::wulin_assembly::WulinBanquetAction::ToastElders, record);
            }
            FurnitureAction::WulinBanquetExpose => {
                return self.wulin_banquet_action(crate::wulin_assembly::WulinBanquetAction::ExposeHypocriteGuest, record);
            }
            FurnitureAction::WulinDaoDebate => return self.wulin_dao_debate(record),
            FurnitureAction::WulinCloudDuel => return self.wulin_cloud_duel_bout(record),
            FurnitureAction::WulinClaimFiveGreats(idx) => {
                return self.wulin_claim_five_greats(crate::wulin_assembly::FiveGreatsTitle::from_idx(idx), record);
            }
            FurnitureAction::PlayWeiqiMatch => return self.play_weiqi_match(record),
            FurnitureAction::PlayMoonlitGuqinDuet => return self.play_moonlit_guqin_duet(record),
            FurnitureAction::CarveCliffPoem => return self.carve_cliff_poem("", "", record),
            FurnitureAction::AdmireCliffPoem => return self.admire_cliff_poem(0, record),
            FurnitureAction::ReleaseSkyLantern => return self.festival_release_lantern(record),
            FurnitureAction::QingmingTombOffering => return self.festival_qingming_offering(record),
            FurnitureAction::MidAutumnMoonToast => return self.festival_mid_autumn_toast(record),
            FurnitureAction::GhostMarketTrade(idx) => {
                return self.festival_ghost_market_trade(crate::festivals::GhostTradeOffer::from_idx(idx), record);
            }
            FurnitureAction::CarveInheritanceCave => return self.carve_inheritance_cave("", record),
            FurnitureAction::ClaimInheritanceCave => return self.claim_inheritance_cave(0, record),
            _ => {}
        }

        if act == FurnitureAction::EnterAuctionHall {
            if target_sid != 0 {
                let (_fe, _fpos, pf) = furniture_at_or_adjacent(self.world_mut(), ppos, target_sid)?;
                if pf.def_id != "auction_velvet_curtain" {
                    return Err("Step beside the Velvet Auction Hall Curtain to enter.".to_string());
                }
            }
            return self.enter_auction_hall_inner(record);
        }

        match act {
            FurnitureAction::SipLongjingTea => {
                return self.order_teahouse_drink_and_eavesdrop(target_sid, crate::teahouse::TeahouseDrink::LongjingTea, record);
            }
            FurnitureAction::SipBambooWine => {
                return self.order_teahouse_drink_and_eavesdrop(target_sid, crate::teahouse::TeahouseDrink::BambooLeafGreen, record);
            }
            FurnitureAction::SipSorghumLiquor => {
                return self.order_teahouse_drink_and_eavesdrop(target_sid, crate::teahouse::TeahouseDrink::ScorchingSorghum, record);
            }
            FurnitureAction::TavernDrinkingDuel => {
                return self.challenge_drinking_duel_inner(target_sid, record);
            }
            FurnitureAction::HurlFurniture => {
                return self.hurl_tavern_furniture(target_sid, record);
            }
            FurnitureAction::StorytellerListen => {
                return self.storyteller_action_inner(target_sid, crate::teahouse::StorytellerAction::Listen, record);
            }
            FurnitureAction::StorytellerPraise => {
                return self.storyteller_action_inner(target_sid, crate::teahouse::StorytellerAction::TipPraiseSelf, record);
            }
            FurnitureAction::StorytellerSmear => {
                return self.storyteller_action_inner(target_sid, crate::teahouse::StorytellerAction::TipSmearRival, record);
            }
            FurnitureAction::StorytellerLegend => {
                return self.storyteller_action_inner(target_sid, crate::teahouse::StorytellerAction::AskLegend, record);
            }
            _ => {}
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
                if pf.locked {
                    let barrier_up = self.world().iter_entities().any(|e| {
                        e.get::<PlacedFurniture>().is_some_and(|p| p.def_id == "vault_spirit_barrier")
                    });
                    if barrier_up {
                        return Err("A glowing Vault Spirit-Barrier seals this chest! Disable the Elemental Array Nodes first.".to_string());
                    }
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
                let looted_copper = self
                    .world_mut()
                    .get_mut::<Wallet>(fe)
                    .map_or(0, |mut w| {
                        let c = w.copper;
                        w.copper = 0;
                        c
                    });
                if looted_copper > 0
                    && let Some(mut pw) = self.world_mut().get_mut::<Wallet>(player)
                {
                    pw.copper += looted_copper;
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
                let coin_note = if looted_copper > 0 {
                    format!(" and {looted_copper} copper cash")
                } else {
                    String::new()
                };
                if count == 0 && looted_copper == 0 {
                    format!("{note}The {} is empty.", def.name)
                } else if count == 0 {
                    format!("{note}You recover {looted_copper} copper cash from the {}.", def.name)
                } else {
                    format!("{note}You loot {count} item(s){coin_note} from the {}.", def.name)
                }
            }
            FurnitureAction::InspectStorage => {
                if def.category != FurnitureCategory::Storage {
                    return Err("That fixture has no storage compartment.".to_string());
                }
                if pf.locked {
                    let barrier_up = self.world().iter_entities().any(|e| {
                        e.get::<PlacedFurniture>().is_some_and(|p| p.def_id == "vault_spirit_barrier")
                    });
                    if barrier_up {
                        return Err("A glowing Vault Spirit-Barrier seals this chest! Disable the Elemental Array Nodes first.".to_string());
                    }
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
                if trap_was_alarm && let Some(fac) = pf.owner_faction.as_deref() {
                    let alarm_txt = crate::crime_justice::report_witnessed_crime(
                        self,
                        fac,
                        ppos,
                        &format!("Opening {}", def.name),
                        50,
                        2,
                    );
                    crate::social::add_reputation(self.world_mut(), fac, -20);
                    crate::cultivation::add_heart_demon(self.world_mut(), player, 5, -8);
                    note.push_str(&format!("{alarm_txt} "));
                }
                let count = self.world().get::<Inventory>(fe).map_or(0, |i| i.items.len());
                let (copper, low_stones) = self.world().get::<Wallet>(fe).map_or((0, 0), |w| (w.copper, w.low_stones));
                let mut coin_parts = Vec::new();
                if copper > 0 {
                    coin_parts.push(format!("{copper}c"));
                }
                if low_stones > 0 {
                    coin_parts.push(format!("{low_stones} SS"));
                }
                let coin_summary = if coin_parts.is_empty() {
                    String::new()
                } else {
                    format!(", {}", coin_parts.join(" / "))
                };
                format!("{note}Opened {} ({count} item(s){coin_summary}).", def.name)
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
                if matches!(
                    pf.def_id.as_str(),
                    "auction_velvet_curtain" | "auction_gavel_podium" | "auction_lot_pedestal" | "auction_exit_curtain"
                ) {
                    return Err("Pavilion wards bolt this auction fixture firmly into the jade floor.".to_string());
                }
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
                if matches!(
                    pf.def_id.as_str(),
                    "auction_velvet_curtain" | "auction_gavel_podium" | "auction_lot_pedestal" | "auction_exit_curtain"
                ) {
                    return Err("Pavilion wards bolt this auction fixture firmly into the jade floor.".to_string());
                }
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
            FurnitureAction::SmashProp => {
                let innate = crate::cultivation::innate_attack_bonus(self.world(), player);
                let hi_lv = skill_level(self.world(), player, SkillId::HeavyImpact) as i32;
                let wpn_avg = self
                    .world()
                    .get::<Body>(player)
                    .and_then(|b| {
                        b.equipped().find_map(|e| {
                            crate::items::effective_damage(self.world(), e, Some(player))
                                .map(|r| (r.min + r.max) / 2)
                        })
                    })
                    .unwrap_or(0);
                let smash_dmg = (18 + innate + hi_lv * 4 + wpn_avg).max(12);
                let (_destroyed, smash_msg) =
                    damage_destructible_furniture(self.world_mut(), player, fe, smash_dmg)?;
                practice(self.world_mut(), player, SkillId::HeavyImpact, 1);
                self.world_mut().resource_mut::<crate::systems::GameTime>().ticks += 10;
                self.refresh_vision();
                smash_msg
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
            FurnitureAction::TouchHeartMirror => {
                if self.world().resource::<crate::continuity::DiyuContinuityState>().in_diyu_trial {
                    self.trigger_karmic_sin_mirror_roast()?
                } else {
                    crate::sect_trials::handle_trial_furniture(self, player, fe, &def.id, act)?
                }
            }
            FurnitureAction::ChannelSpiritPillar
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
            FurnitureAction::VandalizeAscensionStele => {
                crate::crucible_soul_depth::vandalize_ascension_stele(self, player, fpos)?
            }
            FurnitureAction::ReadLoreInscription => {
                crate::lore_codex::read_lore_inscription(self.world_mut(), player, fpos)?
            }
            FurnitureAction::TogglePalaceLongqiLantern => {
                let mut emp = self.world_mut().resource_mut::<crate::mortal_empire::MortalEmpireState>();
                emp.palace_longqi_suppressed = !emp.palace_longqi_suppressed;
                if emp.palace_longqi_suppressed {
                    emp.dragon_qi = (emp.dragon_qi - 3).max(0);
                    emp.eunuch_influence = (emp.eunuch_influence + 4).min(100);
                    emp.push_edict("East Wing Longqi Suppression Lantern dimmed (-75% Dragon-Vein Qi surcharge).".to_string());
                    "You dim the jade flame of the Longqi Suppression Lantern. Capital Qi suppression drops by 75% (Dragon-Qi -3, Eunuchs +4).".to_string()
                } else {
                    emp.dragon_qi = (emp.dragon_qi + 3).min(100);
                    emp.push_edict("East Wing Longqi Suppression Lantern relit (full Dragon-Vein suppression).".to_string());
                    "You relight the Longqi Suppression Lantern. The Jade Seal's Dragon-Qi hum returns to full strength (+3 Dragon-Qi).".to_string()
                }
            }
            FurnitureAction::InspectPalaceArchive => {
                let day = self.world().resource::<crate::systems::GameTime>().day() as u32;
                let already = self.mortal_empire().palace_archive_read_day == day && day > 0;
                if already {
                    "You already audited today's Six-Ministries docket scrolls. Return tomorrow for fresh dispatches.".to_string()
                } else {
                    {
                        let mut emp = self.world_mut().resource_mut::<crate::mortal_empire::MortalEmpireState>();
                        emp.palace_archive_read_day = day;
                        emp.imperial_merit += 8;
                        emp.ministries_influence = (emp.ministries_influence + 4).min(100);
                        emp.push_edict("Audited Six-Ministries Edict Archive (+8 merit, Ministries +4).".to_string());
                    }
                    let discovered = self
                        .world_mut()
                        .resource_mut::<WorldState>()
                        .sites
                        .iter_mut()
                        .find(|s| !s.discovered)
                        .map(|s| {
                            s.discovered = true;
                            format!("{} [{},{}]", s.name, s.x, s.y)
                        });
                    if let Some(site_txt) = discovered {
                        format!("Archive ledger reveals uncharted imperial records for {site_txt}! (+8 merit, Ministries +4)")
                    } else {
                        crate::cultivation::add_progress(self.world_mut(), player, 4);
                        "Archive statecraft scrolls sharpen your Dao comprehension! (+8 merit, Ministries +4, +4 Dao progress)".to_string()
                    }
                }
            }
            FurnitureAction::BuyTeahouseTabloid => self.buy_jianghu_tabloid()?,
            FurnitureAction::ConsultWeatherBookie => {
                if self.wacky_mini().pending_event.is_some() {
                    "Resolve your active encounter first.".to_string()
                } else {
                    crate::wacky_mini::trigger_specific_world_event(
                        self.world_mut(),
                        crate::wacky_mini::WorldEventKind::WeatherBookie,
                    );
                    "The squinting teahouse bookie slides an abacus across the table...".to_string()
                }
            }
            FurnitureAction::InvokeRainstormRitual => self.summon_cartel_rainstorm()?,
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
            FurnitureAction::TriggerSetPiece => {
                crate::tactical_realms::trigger_dungeon_setpiece(self.world_mut(), player, fe, None)?
            }
            FurnitureAction::PlantHerbBed => {
                let seed_candidates = [
                    ("mutant_lotus_seed", "golden_mutant_spirit_herb"),
                    ("frost_lotus_seed", "frost_lotus"),
                    ("lingzhi_spore_packet", "lingzhi"),
                    ("spirit_herb_seed", "blood_ginseng"),
                ];
                let picked = seed_candidates.into_iter().find(|(sid, _)| {
                    let (pack, chest) = crate::crafts::count_craft_material(self.world(), player, sid);
                    pack + chest > 0
                });
                let (herb_id, used_seed_msg) = if let Some((sid, hid)) = picked {
                    crate::crafts::consume_craft_materials(self.world_mut(), player, sid, 1);
                    let sname = self
                        .content()
                        .items
                        .get(sid)
                        .map_or(sid, |d| d.name.as_str())
                        .to_string();
                    (hid.to_string(), format!("using 1 {sname}"))
                } else {
                    ("dried_spirit_herb".to_string(), "using starter herb cuttings".to_string())
                };
                let w = self.world_mut();
                if w.get_resource::<HomesteadState>().is_none() {
                    w.insert_resource(HomesteadState::default());
                }
                let mut hs = w.resource_mut::<HomesteadState>();
                if let Some(plot) = hs.herb_plots.iter_mut().find(|p| p.pos == fpos) {
                    plot.herb_id = herb_id.clone();
                    plot.growth = plot.growth.max(10);
                    plot.spirit_infused = false;
                } else {
                    hs.herb_plots.push(HerbPlot {
                        pos: fpos,
                        herb_id: herb_id.clone(),
                        growth: 10,
                        tended_today: false,
                        spirit_infused: false,
                    });
                }
                crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::Farming, 3);
                let hname = self
                    .content()
                    .items
                    .get(&herb_id)
                    .map_or(herb_id.as_str(), |d| d.name.as_str())
                    .to_string();
                format!("You press {hname} into the rich herb bed at [{},{}] ({used_seed_msg}).", fpos.x, fpos.y)
            }
            FurnitureAction::TendHerbBed => {
                let bonuses = crate::crafts::crop_environment_bonuses(self.world(), fpos);
                let farm_lv = crate::skills::skill_level(self.world(), player, crate::skills::SkillId::Farming);
                let skill_boost = (crate::skills::effective_skill_power(farm_lv) / 3).min(20) as u8;
                let w = self.world_mut();
                if w.get_resource::<HomesteadState>().is_none() {
                    w.insert_resource(HomesteadState::default());
                }
                let mut ready: Option<(String, bool)> = None;
                let mut cur_growth = 0u8;
                {
                    let mut hs = w.resource_mut::<HomesteadState>();
                    if hs.herb_plots.iter().all(|p| p.pos != fpos) {
                        hs.herb_plots.push(HerbPlot {
                            pos: fpos,
                            herb_id: "dried_spirit_herb".to_string(),
                            growth: 35,
                            tended_today: true,
                            spirit_infused: false,
                        });
                    }
                    if let Some(plot) = hs.herb_plots.iter_mut().find(|p| p.pos == fpos) {
                        let boost = 40u8
                            .saturating_add(bonuses.step_bonus.saturating_mul(8))
                            .saturating_add(skill_boost)
                            .saturating_add(if plot.spirit_infused { 12 } else { 0 });
                        plot.growth = plot.growth.saturating_add(boost).min(100);
                        plot.tended_today = true;
                        cur_growth = plot.growth;
                        if plot.growth >= 100 {
                            ready = Some((plot.herb_id.clone(), plot.spirit_infused));
                            plot.growth = 0;
                            plot.tended_today = false;
                            plot.spirit_infused = false;
                        }
                    }
                }
                if let Some((mut hid, infused)) = ready {
                    let mut mutated = false;
                    let mut_pct = (bonuses.mutation_pct + if infused { 18 } else { 0 }).min(85);
                    if hid != "golden_mutant_spirit_herb"
                        && mut_pct > 0
                        && self.content().items.contains_key("golden_mutant_spirit_herb")
                        && self.world_mut().resource_mut::<crate::rng::SimRng>().chance(mut_pct)
                    {
                        hid = "golden_mutant_spirit_herb".to_string();
                        mutated = true;
                    }
                    let qty = 1 + usize::from(infused);
                    for _ in 0..qty {
                        let _ = crate::crafts::spawn_crafted_item(self.world_mut(), player, &hid, 30 + if infused { 15 } else { 0 });
                    }
                    let mut seed_note = String::new();
                    let seed_id = crate::crafts::seed_item_for_herb(&hid);
                    if (infused || farm_lv >= 15) && self.content().items.contains_key(seed_id) {
                        let _ = crate::crafts::spawn_crafted_item(self.world_mut(), player, seed_id, 0);
                        seed_note = format!(" + 1 {seed_id}");
                    }
                    crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::Farming, 6);
                    let hname = self.content().items.get(&hid).map_or(hid.as_str(), |d| d.name.as_str()).to_string();
                    let tag = if mutated { " mutant bloom" } else { "" };
                    format!("Your tending brings the herb bed at [{},{}] to full{tag} bloom (+{qty} {hname}{seed_note}).", fpos.x, fpos.y)
                } else {
                    crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::Farming, 2);
                    let env_note = if bonuses.sources.is_empty() {
                        String::new()
                    } else {
                        format!(" Aura: {}.", bonuses.sources.join(", "))
                    };
                    format!("You water and weed the spirit herb bed ({cur_growth}%).{env_note}")
                }
            }
            FurnitureAction::InfuseHerbBed => {
                let (pack, chest) = crate::crafts::count_craft_material(self.world(), player, "spirit_stone");
                if pack + chest < 1 {
                    return Err("Need 1 Spirit Stone to infuse the herb bed.".to_string());
                }
                let already = self
                    .world()
                    .get_resource::<HomesteadState>()
                    .is_some_and(|hs| hs.herb_plots.iter().any(|p| p.pos == fpos && p.spirit_infused));
                if already {
                    return Err("This herb bed is already glowing with spirit-stone qi.".to_string());
                }
                crate::crafts::consume_craft_materials(self.world_mut(), player, "spirit_stone", 1);
                let w = self.world_mut();
                if w.get_resource::<HomesteadState>().is_none() {
                    w.insert_resource(HomesteadState::default());
                }
                let cur_growth = {
                    let mut hs = w.resource_mut::<HomesteadState>();
                    if hs.herb_plots.iter().all(|p| p.pos != fpos) {
                        hs.herb_plots.push(HerbPlot {
                            pos: fpos,
                            herb_id: "dried_spirit_herb".to_string(),
                            growth: 10,
                            tended_today: false,
                            spirit_infused: false,
                        });
                    }
                    let plot = hs.herb_plots.iter_mut().find(|p| p.pos == fpos).expect("inserted");
                    plot.spirit_infused = true;
                    plot.growth = plot.growth.saturating_add(30).min(100);
                    plot.growth
                };
                crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::Farming, 4);
                format!("You scatter a crushed Spirit Stone across the herb bed at [{},{}] ({cur_growth}%, Spirit-Infused).", fpos.x, fpos.y)
            }
            FurnitureAction::FeedKoiPond => {
                let w = self.world_mut();
                if w.get_resource::<HomesteadState>().is_none() {
                    w.insert_resource(HomesteadState::default());
                }
                w.resource_mut::<HomesteadState>().koi_harmony =
                    w.resource::<HomesteadState>().koi_harmony.saturating_add(1);
                if let Some(mut ps) = w.get_mut::<PersonaStats>(player) {
                    ps.sanity = (ps.sanity + 6).min(100);
                }
                if let Some(mut cult) = w.get_mut::<Cultivation>(player) {
                    cult.heart_demon = cult.heart_demon.saturating_sub(4);
                }
                "Vermilion koi ripple eagerly around your fingertips (+6 sanity, -4 heart demon).".to_string()
            }
            FurnitureAction::DisplayRelic => {
                let item_pick = self.world().get::<Inventory>(player).and_then(|inv| {
                    inv.items.iter().copied().find(|&it| {
                        !crate::storage_stacking::item_locked(self.world(), it)
                            && self.world().get::<ItemKind>(it).is_some_and(|k| !k.0.is_empty())
                    })
                });
                let (label, gained_prestige) = if let Some(it) = item_pick {
                    let kind = self.world().get::<ItemKind>(it).map_or("relic".to_string(), |k| k.0.clone());
                    let nm = self.world().get::<DisplayName>(it).map_or(kind.clone(), |d| d.0.clone());
                    let w = self.world_mut();
                    if let Some(mut pinv) = w.get_mut::<Inventory>(player) {
                        pinv.items.retain(|&x| x != it);
                    }
                    if let Some(mut rinv) = w.get_mut::<Inventory>(fe) {
                        rinv.items.push(it);
                    } else {
                        w.entity_mut(fe).insert(Inventory { items: vec![it], ..Default::default() });
                    }
                    if w.get_resource::<HomesteadState>().is_none() {
                        w.insert_resource(HomesteadState::default());
                    }
                    let is_new = !w.resource::<HomesteadState>().displayed_relics.contains(&nm);
                    if is_new {
                        w.resource_mut::<HomesteadState>().displayed_relics.push(nm.clone());
                        if let Some(mut sect) = w.get_resource_mut::<crate::sect::SectState>() {
                            sect.prestige = sect.prestige.saturating_add(5);
                        }
                    }
                    (nm, is_new)
                } else {
                    ("ancestral keepsake".to_string(), false)
                };
                if gained_prestige {
                    format!("You place '{label}' onto the relic display rack (+5 sect prestige).")
                } else {
                    format!("You arrange '{label}' on the relic display rack.")
                }
            }
            FurnitureAction::TrainAtDummy => {
                let w = self.world_mut();
                if w.get_resource::<HomesteadState>().is_none() {
                    w.insert_resource(HomesteadState::default());
                }
                w.resource_mut::<HomesteadState>().sparring_sessions =
                    w.resource::<HomesteadState>().sparring_sessions.saturating_add(1);
                practice(w, player, SkillId::HeavyImpact, 2);
                crate::cultivation::gain_body_exp(w, player, 8);
                "You trade crisp palm strikes with the wooden sparring dummy (+8 body EXP).".to_string()
            }
            FurnitureAction::RestAtCampfire => {
                let w = self.world_mut();
                if let Some(mut hp) = w.get_mut::<Health>(player) {
                    hp.current = (hp.current + 12).min(hp.max);
                }
                if let Some(mut qi) = w.get_mut::<Qi>(player) {
                    qi.current = (qi.current + 10).min(qi.max);
                }
                "You warm your palms beside the roadside campfire (+12 HP, +10 Qi).".to_string()
            }
            FurnitureAction::CookWithHeavenlyFlame => {
                if !matches!(
                    def.id.as_str(),
                    "cooking_hearth" | "roadside_campfire" | "iron_brazier" | "alchemy_tripod" | "bagua_pill_furnace"
                ) {
                    return Err("Step beside a hearth, campfire, brazier, or pill furnace to cook with a Heavenly Flame.".to_string());
                }
                self.cook_with_heavenly_flame()?
            }
            FurnitureAction::EnterGuPitMatch => {
                if !matches!(def.id.as_str(), "teahouse_rumor_table" | "tea_table") {
                    return Err("Find a teahouse table to place a Gu-Pit wager.".to_string());
                }
                self.enter_gu_pit_match(30, false)?
            }
            FurnitureAction::EnterGuPitMatchSpiked => {
                if !matches!(def.id.as_str(), "teahouse_rumor_table" | "tea_table") {
                    return Err("Find a teahouse table to place a Gu-Pit wager.".to_string());
                }
                self.enter_gu_pit_match(30, true)?
            }
            FurnitureAction::BottleMengPoSoup => {
                if def.id != "meng_po_cauldron" {
                    return Err("Stand beside Meng Po's Soup Cauldron in Diyu to bottle soup.".to_string());
                }
                self.bottle_meng_po_soup()?
            }
            FurnitureAction::SpilledSleeveReincarnate => {
                if def.id != "meng_po_cauldron" {
                    return Err("Stand beside Meng Po's Soup Cauldron in Diyu to spill the soup into your sleeve.".to_string());
                }
                self.death_drink_meng_po_spilled_sleeve()?
            }
            FurnitureAction::SixPathsReincarnate => {
                if def.id != "six_paths_wheel" {
                    return Err("Step before the Six-Paths Reincarnation Wheel in Diyu.".to_string());
                }
                if self.all_players_dead() {
                    self.death_drink_meng_po()?
                } else {
                    let res = self.celestial_diyu_action_inner(
                        crate::diyu_celestial::CelestialDiyuAction::ReincarnateWithSealedMemories,
                        false,
                    )?;
                    let (in_diyu, return_site, death_xy) = {
                        let st = self.world().resource::<crate::continuity::DiyuContinuityState>();
                        (st.in_diyu_trial, st.return_site_id, st.death_overworld_xy)
                    };
                    if in_diyu {
                        {
                            let mut st = self.world_mut().resource_mut::<crate::continuity::DiyuContinuityState>();
                            st.in_diyu_trial = false;
                            st.living_rescue_mode = false;
                            st.diyu_stage = 0;
                        }
                        self.world_mut().resource_mut::<WorldState>().active_skirmish = Some(death_xy);
                        let _ = self.travel_to_site_with(return_site, false, false);
                    }
                    res
                }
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
            FurnitureAction::OpenAuctionPodium => {
                if !matches!(def.id.as_str(), "auction_gavel_podium" | "auction_lot_pedestal") {
                    return Err("Step up to the Jade-Gavel Auction Podium to open bidding.".to_string());
                }
                let msg = self.open_auction_inner(false)?;
                let broker_sid = self
                    .world()
                    .iter_entities()
                    .filter_map(|er| {
                        if er.get::<Dead>().is_some() || er.get::<HostileAi>().is_some() {
                            return None;
                        }
                        let k = er.get::<CreatureKind>()?;
                        let pos = er.get::<GridPos>()?;
                        let sid = er.get::<StableId>()?.0;
                        (k.0 == "shadow_broker").then_some((pos.chebyshev(ppos), sid))
                    })
                    .min_by_key(|(d, _)| *d)
                    .map_or(0, |(_, sid)| sid);
                self.world_mut()
                    .resource_mut::<crate::poi_directory::PoiDirectoryState>()
                    .pending_arrival_ui = Some(crate::poi_directory::ArrivalUiTrigger::OpenAuction(broker_sid));
                msg
            }
            FurnitureAction::ExitBasement
            | FurnitureAction::EnterAuctionHall
            | FurnitureAction::ExitAuctionHall
            | FurnitureAction::ExitJadePalace
            | FurnitureAction::SipLongjingTea
            | FurnitureAction::SipBambooWine
            | FurnitureAction::SipSorghumLiquor
            | FurnitureAction::TavernDrinkingDuel
            | FurnitureAction::HurlFurniture
            | FurnitureAction::StorytellerListen
            | FurnitureAction::StorytellerPraise
            | FurnitureAction::StorytellerSmear
            | FurnitureAction::StorytellerLegend
            | FurnitureAction::EnterWulinPeak
            | FurnitureAction::ExitWulinPeak
            | FurnitureAction::WulinBanquetSpotPoison
            | FurnitureAction::WulinBanquetToast
            | FurnitureAction::WulinBanquetExpose
            | FurnitureAction::WulinDaoDebate
            | FurnitureAction::WulinCloudDuel
            | FurnitureAction::WulinClaimFiveGreats(_)
            | FurnitureAction::PlayWeiqiMatch
            | FurnitureAction::PlayMoonlitGuqinDuet
            | FurnitureAction::CarveCliffPoem
            | FurnitureAction::AdmireCliffPoem
            | FurnitureAction::ReleaseSkyLantern
            | FurnitureAction::QingmingTombOffering
            | FurnitureAction::MidAutumnMoonToast
            | FurnitureAction::GhostMarketTrade(_)
            | FurnitureAction::CarveInheritanceCave
            | FurnitureAction::ClaimInheritanceCave => unreachable!("handled above"),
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

    pub(crate) fn capture_and_despawn_non_travellers(&mut self, player: Entity) -> (BTreeSet<Entity>, SiteSnapshot) {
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

    pub(crate) fn restore_site_snapshot(&mut self, snap: SiteSnapshot, travellers: &BTreeSet<Entity>, landing: GridPos) {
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
