//! Local POI directory, atlas waypoints/routing, and Species Studio JSON & actions.

use crate::input::Frontend;
use serde_json::{Value, json};
use sim_core::components::{Body, Cultivation, PartCondition, StableId};
use sim_core::Entity;

impl Frontend {
    /// JSON snapshot of the fog-gated local POI Directory (`Backspace` / `Find`).
    pub fn poi_directory_json(&mut self) -> String {
        let entries = self.game.sim.list_known_pois();
        let dir = self.game.sim.poi_directory_state();
        let ds_rad = self.game.sim.active_divine_sense_radius();
        json!({
            "revealed": dir.current_floor_revealed,
            "divine_sense": ds_rad.unwrap_or(0),
            "zone_name": self.game.sim.zone_name(),
            "entries": entries,
        })
        .to_string()
    }

    /// Start a local POI auto-walk / dynamic pursuit action from the Finder panel.
    pub fn poi_directory_action(&mut self, action: &str, sid: u64, x: i32, y: i32) -> String {
        use sim_core::poi_directory::{PursuitArrivalAction, TravelTarget};
        use sim_core::GridPos;
        let target = match action {
            "go_talk" => TravelTarget::Entity { sid, on_arrival: PursuitArrivalAction::Talk },
            "go_trade" => {
                if sid > 0 {
                    TravelTarget::Entity { sid, on_arrival: PursuitArrivalAction::Trade }
                } else {
                    TravelTarget::Tile { pos: GridPos::new(x, y), interact_prop_sid: None, arrival: PursuitArrivalAction::Trade }
                }
            }
            "read_sign" => TravelTarget::Tile {
                pos: GridPos::new(x, y),
                interact_prop_sid: (sid > 0).then_some(sid),
                arrival: PursuitArrivalAction::ReadSignpost,
            },
            "open_board" => TravelTarget::Tile {
                pos: GridPos::new(x, y),
                interact_prop_sid: (sid > 0).then_some(sid),
                arrival: PursuitArrivalAction::OpenBoard,
            },
            "go_prop" => TravelTarget::Tile {
                pos: GridPos::new(x, y),
                interact_prop_sid: (sid > 0).then_some(sid),
                arrival: PursuitArrivalAction::None,
            },
            _ => {
                if sid > 0 {
                    // Check if sid matches a living creature vs static prop.
                    let is_creature = self
                        .game
                        .sim
                        .world()
                        .iter_entities()
                        .any(|er| er.get::<sim_core::components::StableId>().is_some_and(|s| s.0 == sid) && er.contains::<sim_core::components::CreatureKind>());
                    if is_creature {
                        TravelTarget::Entity { sid, on_arrival: PursuitArrivalAction::None }
                    } else {
                        TravelTarget::Tile { pos: GridPos::new(x, y), interact_prop_sid: Some(sid), arrival: PursuitArrivalAction::None }
                    }
                } else {
                    TravelTarget::Tile { pos: GridPos::new(x, y), interact_prop_sid: None, arrival: PursuitArrivalAction::None }
                }
            }
        };
        let res = self.game.sim.start_poi_pursuit(target);
        if self.game.sim.is_auto_running() {
            self.game.outcome = sim_core::AdvanceOutcome::AutoStepping;
        } else {
            self.game.outcome = sim_core::AdvanceOutcome::AwaitingInput;
        }
        self.game.revision += 1;
        self.ui.revision = self.ui.revision.saturating_add(1);
        match res {
            Ok(msg) => json!({ "ok": true, "message": msg }).to_string(),
            Err(err) => json!({ "ok": false, "message": err }).to_string(),
        }
    }

    /// JSON list of Overworld waypoints for World Atlas "Chart Route".
    pub fn atlas_waypoints_json(&self) -> String {
        let pinned = self.game.sim.poi_directory_state().charted_atlas_route;
        let waypoints = self.game.sim.known_atlas_waypoints();
        json!({
            "pinned": pinned.map(|p| json!({ "x": p.x, "y": p.y })),
            "waypoints": waypoints,
        })
        .to_string()
    }

    /// Pin an Overworld waypoint on the World Atlas.
    pub fn atlas_chart_route(&mut self, x: i32, y: i32) -> String {
        let pos = sim_core::GridPos::new(x, y);
        self.game.sim.set_charted_atlas_route(Some(pos));
        self.ui.revision = self.ui.revision.saturating_add(1);
        format!("Pinned route waypoint at [{x},{y}].")
    }

    /// Phase 20A: Snapshot for the dedicated Species & Kin Studio tab inside CultivationStudioUI.
    pub fn species_studio_json(&mut self) -> String {
        use sim_core::components::{Companion, DirectPlayerControl, DisplayName};
        use sim_core::species::PlayableSpecies;
        if self.game.sim.tutorial_state().active
            && self.game.sim.tutorial_ui_milestone("inspect_npc")
        {
            self.ui.revision = self.ui.revision.saturating_add(1);
        }
        let sim = &mut self.game.sim;
        let Some(player) = sim.player() else {
            return json!({ "ok": false, "message": "No active protagonist." }).to_string();
        };
        let sp = sim.player_species();
        let nh = sim.non_human_state().cloned();
        let disguised = sim_core::species::is_socially_disguised(sim.world(), player);
        let site_fac = {
            let ws = sim.world_state();
            ws.sites
                .get(ws.current_site as usize)
                .map(|s| (s.faction.clone(), s.name.clone()))
                .unwrap_or_default()
        };
        let in_enclave = sim_core::non_human_world::is_non_human_enclave_faction(&site_fac.0);
        let hud_badge = nh.as_ref().map_or_else(String::new, |s| s.hud_badge_with_world(sim.world(), disguised));
        let ppos = sim.player_pos().unwrap_or_default();
        let anatomy_summary = sim.world().get::<Body>(player).map_or_else(
            || "Standard anatomy".to_string(),
            |b| {
                let hands = b.parts.iter().filter(|p| !p.internal && p.kind == "hand").count();
                let open_m = b
                    .parts
                    .iter()
                    .filter(|p| p.internal && p.kind == "meridian" && p.condition == PartCondition::Healthy)
                    .count();
                let tot_m = b.parts.iter().filter(|p| p.internal && p.kind == "meridian").count();
                let core = b
                    .parts
                    .iter()
                    .find(|p| p.internal && p.kind == "dantian")
                    .map_or("Core", |p| p.name.as_str());
                format!("{core} · {hands} hands/claws · {open_m}/{tot_m} veins open")
            },
        );
        let ap = sim.ascension_paths();
        let metal_items: Vec<Value> = sim
            .metallic_inventory_items()
            .into_iter()
            .take(8)
            .map(|(e, nm)| json!({ "sid": sim.world().get::<StableId>(e).map_or(0, |s| s.0), "name": nm }))
            .collect();
        let fuel_items: Vec<Value> = sim
            .fuel_inventory_items()
            .into_iter()
            .take(8)
            .map(|(e, nm)| json!({ "sid": sim.world().get::<StableId>(e).map_or(0, |s| s.0), "name": nm }))
            .collect();
        let has_nearby_corpse = sim
            .world()
            .iter_entities()
            .any(|e| {
                e.contains::<sim_core::components::Dead>()
                    && e.contains::<sim_core::components::Corpse>()
                    && e.get::<sim_core::GridPos>().is_some_and(|cp| cp.chebyshev(ppos) <= 1)
            });
        let enclaves: Vec<Value> = sim_core::non_human_world::NON_HUMAN_ENCLAVES
            .iter()
            .map(|tpl| {
                let s_opt = sim.world_state().sites.iter().find(|s| s.faction == tpl.id);
                let disc = s_opt.is_some_and(|s| s.discovered);
                let (x, y) = s_opt.map_or((0, 0), |s| (s.x, s.y));
                let rep = sim.world().resource::<sim_core::social::Reputation>().get(tpl.id);
                json!({
                    "id": tpl.id,
                    "name": tpl.name,
                    "species_label": tpl.species.label(),
                    "discovered": disc,
                    "x": x,
                    "y": y,
                    "rep": rep,
                    "chart_cost": if sp == tpl.species { 0 } else { 25 },
                })
            })
            .collect();
        let psid = sim.world().get::<StableId>(player).map_or(0, |s| s.0);
        let mut non_human_allies: Vec<Value> = Vec::new();
        let mut revealed_npcs: Vec<Value> = Vec::new();
        {
            let ents: Vec<(u64, String, PlayableSpecies, bool, bool, bool, bool, bool)> = sim
                .world()
                .iter_entities()
                .filter_map(|er| {
                    if er.contains::<sim_core::components::Dead>() || er.contains::<DirectPlayerControl>() {
                        return None;
                    }
                    let sid = er.get::<StableId>()?;
                    let st = er.get::<sim_core::species::NonHumanState>()?;
                    let dn = er.get::<DisplayName>();
                    let hid = er.get::<sim_core::non_human_world::HiddenNonHuman>();
                    let comp = er.get::<Companion>();
                    let col = er.get::<sim_core::sect::ColonistAi>();
                    let is_comp = comp.is_some_and(|c| c.leader == psid);
                    let is_col = col.is_some();
                    let dis = sim_core::species::is_socially_disguised(sim.world(), er.id());
                    let rev = hid.is_none_or(|h| h.revealed);
                    let kept = hid.is_some_and(|h| h.secret_kept);
                    Some((
                        sid.0,
                        dn.map_or_else(|| "Wayfarer".to_string(), |d| d.0.clone()),
                        st.species,
                        dis,
                        is_comp,
                        is_col,
                        rev,
                        kept,
                    ))
                })
                .collect();
            for (sid, nm, esp, dis, is_comp, is_col, rev, kept) in ents {
                if is_comp || is_col {
                    non_human_allies.push(json!({
                        "sid": sid,
                        "name": nm,
                        "species_label": esp.label(),
                        "disguised": dis,
                        "role": if is_comp { "Party Ally" } else { "Sect Disciple" },
                    }));
                } else if rev {
                    revealed_npcs.push(json!({
                        "sid": sid,
                        "name": nm,
                        "species_label": esp.label(),
                        "secret_kept": kept,
                    }));
                }
            }
        }
        let racial_skill_bound = sim_core::species::racial_skill_id(sp).is_some_and(|tid| {
            sim.world()
                .get::<sim_core::components::Techniques>(player)
                .is_some_and(|t| t.0.iter().any(|x| x == tid))
        });
        let xinmo_seeded_hosts: Vec<Value> = ap
            .xinmo
            .seeded_hosts
            .iter()
            .map(|sh| {
                let on_map = sh.sid != 0
                    && sim.world().iter_entities().any(|er| {
                        er.get::<sim_core::components::Dead>().is_none()
                            && er.get::<StableId>().is_some_and(|s| s.0 == sh.sid)
                    });
                let rname = sim
                    .content()
                    .realms
                    .get(&sh.realm)
                    .map_or_else(|| sh.realm.clone(), |r| r.name.clone());
                json!({
                    "sid": sh.sid,
                    "name": sh.name,
                    "realm": rname,
                    "site_name": sh.site_name,
                    "ripeness": sh.ripeness,
                    "on_map": on_map,
                })
            })
            .collect();
        let xinmo_nearby_vessels: Vec<Value> = if sp == PlayableSpecies::HeartDemon {
            let mut list: Vec<(i32, u64, String, String, bool, bool)> = sim
                .world()
                .iter_entities()
                .filter_map(|er| {
                    if er.id() == player
                        || er.contains::<sim_core::components::Dead>()
                        || er.get::<sim_core::components::NeutralAi>().is_none()
                        || er.get::<sim_core::dungeon::RealmGuardian>().is_some()
                        || er.get::<Companion>().is_some()
                    {
                        return None;
                    }
                    let sid = er.get::<StableId>()?.0;
                    let dist = er.get::<sim_core::GridPos>().map_or(999, |gp| gp.chebyshev(ppos));
                    let nm = er.get::<DisplayName>().map_or_else(|| "Wayfarer".to_string(), |d| d.0.clone());
                    let r_id = er.get::<Cultivation>().map_or("mortal", |c| c.realm.as_str());
                    let rname = sim.content().realms.get(r_id).map_or_else(|| r_id.to_string(), |r| r.name.clone());
                    let is_host = ap.xinmo.host_sid == Some(sid);
                    let is_seeded = ap.xinmo.seeded_hosts.iter().any(|s| s.sid == sid);
                    Some((dist, sid, nm, rname, is_host, is_seeded))
                })
                .collect();
            list.sort_by_key(|(d, sid, ..)| (*d, *sid));
            list.into_iter()
                .take(5)
                .map(|(_, sid, nm, rname, is_host, is_seeded)| {
                    json!({
                        "sid": sid,
                        "name": nm,
                        "realm": rname,
                        "is_host": is_host,
                        "is_seeded": is_seeded,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        let xinmo_host_realm_label = sim
            .content()
            .realms
            .get(&ap.xinmo.host_realm)
            .map_or_else(|| ap.xinmo.host_realm.clone(), |r| r.name.clone());
        let mut metrics = json!({
            "human_form": nh.as_ref().is_some_and(|s| s.human_form),
            "disguise_turns": nh.as_ref().map_or(0, |s| s.disguise_turns),
            "rooted": nh.as_ref().is_some_and(|s| s.rooted),
            "blade_integrity": nh.as_ref().map_or(100, |s| s.blade_integrity),
            "metal_absorbed": nh.as_ref().map_or(0, |s| s.metal_absorbed),
            "riding_wielder": nh.as_ref().is_some_and(|s| s.riding_wielder),
            "has_wielder": nh.as_ref().is_some_and(|s| s.bonded_wielder.is_some()),
            "stitched_hp": nh.as_ref().map_or(0, |s| s.stitched_hp),
            "furnace_fuel": nh.as_ref().map_or(0, |s| s.furnace_fuel),
            "arms_count": nh.as_ref().map_or(2, |s| 4 + s.extra_arms_installed),
            "xinmo_erosion": ap.xinmo.erosion,
            "xinmo_masquerade": ap.xinmo.masquerade,
            "xinmo_seeds": ap.xinmo.demon_seeds,
            // Phase 20B deep evolution metrics
            "racial_skill_bound": racial_skill_bound,
            "yao_lineage": nh.as_ref().map_or("unawakened", |s| s.yao_lineage.id()),
            "yao_lineage_label": nh.as_ref().map_or("Unawakened Cub", |s| s.yao_lineage.label()),
            "huaxing_cleared": nh.as_ref().is_some_and(|s| s.huaxing_tribulation_cleared),
            "yao_parley_active": nh.as_ref().is_some_and(|s| s.yao_parley_active),
            "shrine_incense": nh.as_ref().map_or(0, |s| s.shrine_incense),
            "shrine_claimed": nh.as_ref().is_some_and(|s| s.shrine_claimed),
            "plant_ring": nh.as_ref().map_or("Sapling Spirit", |s| s.plant_ring.label()),
            "plant_ring_next_cost": nh.as_ref().and_then(|s| s.plant_ring.next_cost()),
            "has_seed_clone": nh.as_ref().is_some_and(|s| s.seed_clone_pos.is_some()),
            "jiangshi_rank": nh.as_ref().map_or("White-Hair Jiangshi", |s| s.jiangshi_rank.label()),
            "jiangshi_next_cost": nh.as_ref().and_then(|s| s.jiangshi_rank.next_cost()),
            "blood_qi": nh.as_ref().map_or(0, |s| s.blood_qi),
            "thralls_count": nh.as_ref().map_or(0, |s| s.corpse_thrall_sids.len()),
            "automaton_modules": nh.as_ref().map_or_else(Vec::new, |s| s.automaton_modules.iter().map(|m| m.id().to_string()).collect()),
            "overclock_turns": nh.as_ref().map_or(0, |s| s.overclock_turns),
            "blade_tier": nh.as_ref().map_or(1, |s| s.blade_tier),
            "blade_inscriptions": nh.as_ref().map_or_else(Vec::new, |s| s.blade_inscriptions.clone()),
            "live_host_name": if nh.as_ref().is_some_and(|s| s.live_host_sid.is_some()) || ap.xinmo.riding_host || ap.xinmo.seized_body { ap.xinmo.host_name.clone() } else { String::new() },
            "host_temptations_done": nh.as_ref().map_or(0, |s| s.host_temptations_done),
        });
        if let Some(m) = metrics.as_object_mut() {
            // Phase 20D Xinmo deep overhaul metrics
            m.insert("xinmo_riding_host".to_string(), json!(ap.xinmo.riding_host));
            m.insert("xinmo_seized_body".to_string(), json!(ap.xinmo.seized_body));
            m.insert("xinmo_stolen_identity".to_string(), json!(ap.xinmo.stolen_identity_active));
            m.insert("xinmo_host_sid".to_string(), json!(ap.xinmo.host_sid.unwrap_or(0)));
            m.insert("xinmo_host_name".to_string(), json!(ap.xinmo.host_name));
            m.insert("xinmo_host_realm".to_string(), json!(xinmo_host_realm_label));
            m.insert("xinmo_host_faction".to_string(), json!(ap.xinmo.host_faction));
            m.insert("xinmo_host_obsession".to_string(), json!(ap.xinmo.host_obsession));
            m.insert("xinmo_impulse".to_string(), json!(ap.xinmo.whisper_impulse.id()));
            m.insert("xinmo_vessels_claimed".to_string(), json!(ap.xinmo.vessels_claimed));
            m.insert("xinmo_in_mind_sea".to_string(), json!(ap.xinmo.in_mind_sea));
            m.insert("xinmo_seeded_hosts".to_string(), json!(xinmo_seeded_hosts));
            m.insert("xinmo_nearby_vessels".to_string(), json!(xinmo_nearby_vessels));
        }
        json!({
            "ok": true,
            "species_id": sp.id(),
            "species_label": sp.label(),
            "description": sp.description(),
            "is_human": sp == PlayableSpecies::Human,
            "disguised": disguised,
            "in_enclave": in_enclave,
            "enclave_name": if in_enclave { site_fac.1 } else { String::new() },
            "hud_badge": hud_badge,
            "anatomy_summary": anatomy_summary,
            "metrics": metrics,
            "metal_items": metal_items,
            "fuel_items": fuel_items,
            "has_nearby_corpse": has_nearby_corpse,
            "enclaves": enclaves,
            "non_human_allies": non_human_allies,
            "revealed_npcs": revealed_npcs,
        })
        .to_string()
    }

    /// Phase 20A: Dispatch an action from the Species & Kin Studio tab.
    pub fn species_studio_action(&mut self, act: &str, arg1: i64, arg2: &str) -> String {
        let find_ent = |sim: &mut sim_core::Simulation, sid: u64| -> Option<Entity> {
            sim.world()
                .iter_entities()
                .find(|er| er.get::<StableId>().is_some_and(|s| s.0 == sid))
                .map(|er| er.id())
        };
        let res = match act {
            "toggle_form" => self.game.sim.toggle_species_form(),
            "devour_metal" => {
                if let Some(e) = find_ent(&mut self.game.sim, arg1.max(0) as u64) {
                    self.game.sim.devour_metal_item(e)
                } else {
                    Err("Metal item not found in pack.".to_string())
                }
            }
            "stoke_pouch" => self.game.sim.stoke_chest_furnace_from_pouch(),
            "stoke_item" => {
                if let Some(e) = find_ent(&mut self.game.sim, arg1.max(0) as u64) {
                    self.game.sim.stoke_chest_furnace(e)
                } else {
                    Err("Fuel item not found in pack.".to_string())
                }
            }
            "stitch_nearby" => {
                let ppos = self.game.sim.player_pos().unwrap_or_default();
                let c_opt = self
                    .game
                    .sim
                    .world()
                    .iter_entities()
                    .find(|er| {
                        er.contains::<sim_core::components::Dead>()
                            && er.contains::<sim_core::components::Corpse>()
                            && er.get::<sim_core::GridPos>().is_some_and(|cp| cp.chebyshev(ppos) <= 1)
                    })
                    .map(|er| er.id());
                if let Some(ce) = c_opt {
                    self.game.sim.stitch_corpse_flesh(ce)
                } else {
                    Err("Stand beside an intact corpse to stitch its tendons.".to_string())
                }
            }
            "phase_step" => {
                let dir = match arg2 {
                    "n" => sim_core::Direction::N,
                    "s" => sim_core::Direction::S,
                    "w" => sim_core::Direction::W,
                    _ => sim_core::Direction::E,
                };
                self.game.sim.species_phase_step(dir)
            }
            "whisper_wielder" => self.game.sim.wielder_whisper_dao(),
            "chart_enclave" => self.game.sim.chart_non_human_enclave_rumor(arg2),
            "probe_npc" => self.game.sim.probe_npc_true_form(arg1.max(0) as u64),
            "recruit_npc" => self.game.sim.recruit_non_human_ally(arg1.max(0) as u64),
            // Phase 20B deep evolution actions
            "bind_racial_skill" => self.game.sim.bind_racial_hotbar_skill(),
            "yao_lineage" => self.game.sim.select_yao_lineage(sim_core::species::YaoLineage::from_id(arg2)),
            "huaxing_tribulation" => self.game.sim.attempt_huaxing_tribulation(),
            "parley_beasts" => self.game.sim.parley_wild_beasts(),
            "claim_shrine" => self.game.sim.claim_plant_shrine(),
            "ascend_ring" => self.game.sim.ascend_plant_ring(),
            "plant_seed" => self.game.sim.plant_seed_clone(),
            "seed_revive" => self.game.sim.trigger_seed_clone_revive(),
            "vine_snare" => self.game.sim.cast_plant_vine_snare(),
            "spore_cloud" => self.game.sim.cast_plant_spore_cloud(),
            "feed_blood" => self.game.sim.feed_blood_qi(),
            "evolve_jiangshi" => self.game.sim.evolve_jiangshi_rank(),
            "raise_thrall" => self.game.sim.raise_corpse_thrall(),
            "install_module" => self.game.sim.install_automaton_module(sim_core::species::AutomatonModule::from_id(arg2)),
            "overclock" => self.game.sim.activate_steam_overclock(),
            "chest_cannon" => self.game.sim.fire_chest_cannon(),
            "repair_ore" => self.game.sim.repair_chassis_ore(),
            "self_quench" => self.game.sim.self_quench_blade(),
            "carve_rune" => self.game.sim.carve_self_inscription(arg2),
            "sword_clones" => self.game.sim.project_thousand_sword_clones(),
            "anchor_host" => self.game.sim.anchor_live_host(),
            "anchor_host_sid" => self.game.sim.anchor_live_host_target(arg1.max(0) as u64),
            "detach_host" => self.game.sim.detach_from_live_host(),
            "set_impulse" => self.game.sim.set_xinmo_host_impulse(sim_core::ascension_paths::XinmoHostImpulse::from_id(arg2)),
            "plant_seed_sid" => self.game.sim.plant_demon_seed_on(arg1.max(0) as u64),
            "body_hop_sid" => self.game.sim.body_hop_to_seed(arg1.max(0) as u64),
            "enter_mind_sea" => self.game.sim.ascension_path_action(sim_core::ascension_paths::AscensionPathAction::EnterMindSea),
            "conquer_mind_sea" => self.game.sim.ascension_path_action(sim_core::ascension_paths::AscensionPathAction::ConquerOrExitMindSea),
            "maintain_masquerade" => self.game.sim.ascension_path_action(sim_core::ascension_paths::AscensionPathAction::MaintainMasquerade),
            "tempt_host" => self.game.sim.tempt_live_host(),
            "mass_whisper" => self.game.sim.cast_mass_whisper_aura(),
            "sign_mohist_accord" => self.game.sim.sign_mohist_non_consumption_accord(),
            "bolt_into_automaton" => self.game.sim.bolt_sword_spirit_into_automaton(arg1.max(0) as u64),
            _ => Err(format!("Unknown species action: {act}")),
        };
        self.game.revision += 1;
        self.ui.revision = self.ui.revision.saturating_add(1);
        match res {
            Ok(msg) => json!({ "ok": true, "message": msg }).to_string(),
            Err(err) => json!({ "ok": false, "message": err }).to_string(),
        }
    }
}
