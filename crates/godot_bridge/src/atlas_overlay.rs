//! Phase 2.5 (`v0.5.30`): Strictly read-only JSON overlay & colored sprite bridge for the
//! Detailed 3-Tier Fog-of-Intel Continental World Atlas.

use crate::XianluSim;
use godot::prelude::*;
use serde_json::{Value, json};
use sim_core::atlas_intel::{resolve_subject_true_pos, stealth_sense_penalty_for_roving};
use sim_core::nemesis::NemesisBoard;
use sim_core::overworld_map::RovingKind;
use sim_core::world_sim::{OverworldSite, SiteKind};
use sim_core::worldgen::{ClimateProvince, OverworldTerrain};
use std::collections::{BTreeMap, BTreeSet};

fn fac_color_rgb(fid: &str) -> [u8; 3] {
    sim_core::regional_factions::faction_heraldic_rgb(fid)
}

fn site_sprite_key(s: &OverworldSite, is_immortal: bool) -> &'static str {
    s.district_info(s.x, s.y, is_immortal)
        .map_or("ow_village", |(k, _)| k)
}

fn hex_of(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

/// Fast deterministic road-preferring route preview between `(px, py)` and `(gx, gy)`.
fn compute_route_preview(
    grid: &sim_core::worldgen::OverworldGrid,
    px: i32,
    py: i32,
    gx: i32,
    gy: i32,
    has_mount: bool,
    has_skiff: bool,
    sword_flight: bool,
    season: sim_core::world_depth::Season,
    weather: sim_core::world_depth::WeatherKind,
) -> Value {
    let (w, h) = (grid.width(), grid.height());
    let tx = gx.clamp(0, (w - 1).max(0));
    let ty = gy.clamp(0, (h - 1).max(0));
    let mut cx = px.clamp(0, (w - 1).max(0));
    let mut cy = py.clamp(0, (h - 1).max(0));
    let mut pts: Vec<Value> = vec![json!([cx, cy])];
    let mut steps = 0i32;
    let mut road_steps = 0i32;
    let mut rough_steps = 0i32;
    let mut water_steps = 0i32;
    let mut day_cost = 0.0f32;
    while (cx != tx || cy != ty) && steps < 180 {
        let mut best = (cx, cy);
        let mut best_score = f32::MAX;
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let nx = cx + dx;
                let ny = cy + dy;
                if nx < 0 || ny < 0 || nx >= w || ny >= h {
                    continue;
                }
                let t = grid.get(nx, ny);
                let step_cost = match t {
                    OverworldTerrain::Road => 0.42,
                    OverworldTerrain::Plains | OverworldTerrain::SpiritValley => 1.0,
                    OverworldTerrain::BambooForest | OverworldTerrain::Hills | OverworldTerrain::SpiritMarsh => 1.35,
                    OverworldTerrain::River => {
                        if has_skiff || sword_flight { 0.85 } else { 2.6 }
                    }
                    OverworldTerrain::DeepWater => {
                        if has_skiff || sword_flight { 0.9 } else { 8.0 }
                    }
                    OverworldTerrain::HighPeaks | OverworldTerrain::SnowPeaks => {
                        if sword_flight { 0.75 } else { 4.2 }
                    }
                };
                let rem = (((nx - tx) * (nx - tx) + (ny - ty) * (ny - ty)) as f32).sqrt();
                let sc = rem + step_cost * 0.65;
                if sc < best_score {
                    best_score = sc;
                    best = (nx, ny);
                }
            }
        }
        if best == (cx, cy) {
            break;
        }
        cx = best.0;
        cy = best.1;
        steps += 1;
        let t = grid.get(cx, cy);
        match t {
            OverworldTerrain::Road => {
                road_steps += 1;
                day_cost += 0.055;
            }
            OverworldTerrain::DeepWater | OverworldTerrain::River => {
                water_steps += 1;
                day_cost += if has_skiff || sword_flight { 0.11 } else { 0.28 };
            }
            OverworldTerrain::Hills | OverworldTerrain::HighPeaks | OverworldTerrain::SnowPeaks | OverworldTerrain::SpiritMarsh => {
                rough_steps += 1;
                day_cost += if sword_flight { 0.09 } else { 0.20 };
            }
            _ => day_cost += 0.13,
        }
        if steps % 2 == 0 || (cx == tx && cy == ty) {
            pts.push(json!([cx, cy]));
        }
    }
    if sword_flight {
        day_cost *= 0.48;
    } else if has_mount {
        day_cost *= 0.58;
    }
    let mut weather_notes: Vec<&'static str> = Vec::new();
    if water_steps * 3 >= steps && (has_skiff || sword_flight) {
        day_cost *= season.sailing_delay_mult();
        weather_notes.push(season.monsoon_note());
    }
    match weather {
        sim_core::world_depth::WeatherKind::Sandstorm => {
            day_cost *= 1.30;
            weather_notes.push("Sandstorm slows travel (+30% ETA).");
        }
        sim_core::world_depth::WeatherKind::Blizzard => {
            day_cost *= 1.30;
            weather_notes.push("Blizzard slows travel (+30% ETA).");
        }
        _ => {}
    }
    let weather_note = weather_notes.join(" ");
    let road_summary = if steps == 0 {
        "Here".to_string()
    } else if road_steps * 2 >= steps {
        "Post Road".to_string()
    } else if water_steps * 3 >= steps {
        if has_skiff || sword_flight { "River / Sea" } else { "Ford / Water" }.to_string()
    } else if rough_steps * 2 >= steps {
        "Rough Wilds".to_string()
    } else {
        "Plains Trail".to_string()
    };
    let ambush_risk: i32 = if steps == 0 {
        0
    } else {
        let base = if road_steps * 2 >= steps { 10 } else if rough_steps * 2 >= steps { 28 } else { 18 };
        (base + (steps / 12)).clamp(5, 65)
    };
    json!({
        "points": pts,
        "tiles": steps,
        "eta_days_str": format!("{day_cost:.1}d"),
        "road_summary": road_summary,
        "ambush_risk_pct": ambush_risk,
        "weather_note": weather_note,
    })
}

impl XianluSim {
    pub(crate) fn sprite_colored_rgba_impl(&self, key: GString) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_ref() else { return d };
        let k = key.to_string();
        if k.is_empty() {
            return d;
        }
        let pal = fe.game.palette_colors();
        let Some((w, h, idx_rgba)) = fe.sprites.index_rgba(&k, &[]) else {
            return d;
        };
        let mut out = vec![0u8; idx_rgba.len()];
        for i in (0..idx_rgba.len()).step_by(4) {
            let a = idx_rgba[i + 3];
            if a == 0 {
                continue;
            }
            let slot = (idx_rgba[i] as usize).min(pal.len().saturating_sub(1));
            let c = pal.get(slot).copied().unwrap_or(sim_core::content::Rgb8 { r: 220, g: 220, b: 220 });
            out[i] = c.r;
            out[i + 1] = c.g;
            out[i + 2] = c.b;
            out[i + 3] = a;
        }
        d.set("width", w as i64);
        d.set("height", h as i64);
        d.set("rgba", PackedByteArray::from(out.as_slice()));
        d
    }

    pub(crate) fn atlas_establish_outpost_impl(&mut self, x: i32, y: i32) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from(r#"{"ok":false,"message":"No active game."}"#);
        };
        let res = fe.game.sim.establish_sect_outpost(x, y);
        fe.game.revision += 1;
        fe.ui.revision = fe.ui.revision.saturating_add(1);
        let out = match res {
            Ok(msg) => json!({ "ok": true, "message": msg }).to_string(),
            Err(err) => json!({ "ok": false, "message": err }).to_string(),
        };
        GString::from(out.as_str())
    }

    pub(crate) fn atlas_intel_act_impl(&mut self, act: GString, rumor_id: i64) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from(r#"{"ok":false,"message":"No active game."}"#);
        };
        let res = fe.game.sim.atlas_intel_action(&act.to_string(), rumor_id.max(0) as u32);
        fe.game.revision += 1;
        fe.ui.revision = fe.ui.revision.saturating_add(1);
        let out = match res {
            Ok(msg) => json!({ "ok": true, "message": msg }).to_string(),
            Err(err) => json!({ "ok": false, "message": err }).to_string(),
        };
        GString::from(out.as_str())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn atlas_overlay_json_impl(
        &self,
        overlay_mode: i32,
        spotlight_faction: GString,
        sel_kind: GString,
        sel_id: i64,
        sel_x: i32,
        sel_y: i32,
    ) -> GString {
        let Some(fe) = self.fe.as_ref() else {
            return GString::from("{}");
        };
        let sim = &fe.game.sim;
        let ws = sim.world_state();
        let dip = sim.diplomacy();
        let eco = sim.ecology();
        let intel = sim.atlas_intel();
        let nem = sim.world().resource::<NemesisBoard>();
        let bj = sim.biaoju_state();
        let (w, h) = (ws.grid.width(), ws.grid.height());
        if w <= 0 || h <= 0 {
            return GString::from("{}");
        }
        let cur_day = (sim.world().resource::<sim_core::systems::GameTime>().ticks
            / sim_core::systems::TICKS_PER_DAY) as u32
            + 1;
        let (px, py) = ws.player_overworld_pos();
        let (sense_r, sense_label) = sim.overworld_divine_sense_radius();
        let has_skiff = sim.player_has_skiff();
        let has_mount = sim.player_has_mount();
        let is_immortal = sim.immortal_state().current_world != "mortal_jianghu";
        let spot_fac = spotlight_faction.to_string();
        let sel_kind_str = sel_kind.to_string();
        let player_fac = sim
            .sect_politics()
            .enrolled_faction
            .clone()
            .or_else(|| {
                let st = sim.world().get_resource::<sim_core::sect::SectState>()?;
                st.founded.then(|| st.faction.clone())
            })
            .unwrap_or_default();

        let is_explored = |x: i32, y: i32| -> bool {
            ws.overworld_explored
                .get(y as usize)
                .and_then(|r| r.as_bytes().get(x as usize))
                .is_some_and(|&b| b == b'1' || b == b'#')
        };
        let mut quest_coords: BTreeSet<(i32, i32)> = BTreeSet::new();
        let mut quest_counts: BTreeMap<(i32, i32), usize> = BTreeMap::new();
        for q in &sim.quest_log().quests {
            if let Some(xy) = q.target_coords {
                quest_coords.insert(xy);
                if q.status != sim_core::quests::QuestStatus::Claimed {
                    *quest_counts.entry(xy).or_insert(0) += 1;
                }
            }
        }
        let is_visible_site = |s: &OverworldSite| -> bool {
            if overlay_mode == 1 {
                sim_core::atlas_intel::is_faction_site_known_on_atlas(
                    s,
                    ws,
                    intel,
                    &quest_coords,
                    &player_fac,
                )
            } else {
                s.discovered
                    || s.id == ws.current_site
                    || s.snapshot.is_some()
                    || intel.pinpointed_keys.contains(&format!("site:{}", s.id))
                    || intel.known_factions.contains(&s.faction)
                    || (s.kind != SiteKind::BanditFortress
                        && sim_core::regional_factions::is_regional_minor_faction(&s.faction)
                        && intel.charted_provinces.contains(ws.grid.province_at(s.x, s.y).id()))
            }
        };

        // Visible sites + multi-tile districts
        let mut sites_json: Vec<Value> = Vec::new();
        let mut ticker: Vec<Value> = Vec::new();
        let mut selected_site: Option<&OverworldSite> = None;

        for s in &ws.sites {
            if !is_visible_site(s) {
                continue;
            }
            if sel_kind_str == "site" && sel_id == s.id as i64 {
                selected_site = Some(s);
            }
            let fc = fac_color_rgb(&s.faction);
            let fname = ws
                .factions
                .get(&s.faction)
                .map_or_else(|| s.faction.replace('_', " "), |f| f.name.clone());
            let is_array = s.procedural_tag.as_deref() == Some("provincial_teleport_array");
            let siege_info = dip.active_siege.as_ref().filter(|sg| sg.site_id == s.id);
            let qcnt = quest_counts.get(&(s.x, s.y)).copied().unwrap_or(0);
            let districts: Vec<Value> = s
                .footprint
                .iter()
                .filter_map(|&(fx, fy)| {
                    let (dk, dlbl) = s.district_info(fx, fy, is_immortal)?;
                    Some(json!({ "x": fx, "y": fy, "sprite": dk, "label": dlbl }))
                })
                .collect();
            let major = matches!(
                s.kind,
                SiteKind::ImperialCapital | SiteKind::Sect | SiteKind::MarketTown | SiteKind::BanditFortress
            ) || s.id == ws.current_site
                || is_array
                || s.tile_span() > 1;
            let dimmed = overlay_mode == 1 && !spot_fac.is_empty() && s.faction != spot_fac;
            sites_json.push(json!({
                "id": s.id,
                "name": s.name,
                "kind": s.kind.label(),
                "sprite": site_sprite_key(s, is_immortal),
                "x": s.x,
                "y": s.y,
                "tile_span": s.tile_span(),
                "danger": s.danger.clamp(1, 9),
                "prosperity": s.prosperity,
                "cleared": s.cleared,
                "faction": s.faction,
                "faction_name": fname,
                "color_hex": hex_of(fc),
                "is_array": is_array,
                "major": major,
                "dimmed": dimmed,
                "siege_wave": siege_info.map_or(0, |sg| sg.wave),
                "siege_max": siege_info.map_or(0, |sg| sg.max_waves),
                "quest_count": qcnt,
                "districts": districts,
            }));
            if let Some(sg) = siege_info {
                ticker.push(json!({
                    "label": format!("⚔ Siege: {} (W{}/{})", s.name, sg.wave, sg.max_waves),
                    "color": "#ea5c5c",
                    "kind": "site",
                    "id": s.id,
                    "x": s.x,
                    "y": s.y,
                }));
            }
        }

        // Player Dongfu parcels
        let dongfu_json: Vec<Value> = ws
            .dongfu_parcels
            .iter()
            .map(|&(dx, dy, _)| json!({ "x": dx, "y": dy, "sprite": "ow_dongfu_estate", "label": "Your Dongfu" }))
            .collect();

        // Active Biaoju contract route (always visible to the contractor!)
        let active_biaoju_json = bj.active_escort.as_ref().map(|e| {
            ticker.push(json!({
                "label": format!("🏮 Biaoju → {}", e.dest_name),
                "color": "#f2c85b",
                "kind": "tile",
                "id": 0,
                "x": e.dest_xy.0,
                "y": e.dest_xy.1,
            }));
            json!({
                "quest_id": e.quest_id,
                "dest_name": e.dest_name,
                "dest_x": e.dest_xy.0,
                "dest_y": e.dest_xy.1,
                "cart_hp": e.cart_hp,
                "cart_max_hp": e.cart_max_hp,
                "in_skirmish": e.in_skirmish,
            })
        });

        // TIER 2, PINPOINTED PARTIES ONLY (within effective Sense minus stealth OR explicitly pinpointed!)
        let mut parties_json: Vec<Value> = Vec::new();
        let mut sel_party: Option<Value> = None;
        for p in &ws.roving_parties {
            let sk = format!("roving:{}", p.id);
            let pen = stealth_sense_penalty_for_roving(p, nem);
            let eff_r = (sense_r - pen).max(1);
            let in_sense = (p.x - px).abs().max((p.y - py).abs()) <= eff_r;
            let confirmed = in_sense || intel.pinpointed_keys.contains(&sk);
            if !confirmed {
                continue; // Tier 0 / Tier 1, NEVER leak exact coordinates!
            }
            let (color_hex, cargo, threat) = match p.kind {
                RovingKind::Caravan => ("#5ee3a3", "Merchant Cargo Wagon", "Friendly / Raid Risk"),
                RovingKind::SectPatrol => ("#6cc0ff", "Armed Sect Escort", "Lawful Patrol"),
                RovingKind::BanditRaiders => ("#ff6b6b", "Plunder Loot Pack", "Hostile Ambushers"),
                RovingKind::NemesisHunter(_) => ("#e574f5", "Hunting Trophy Bounty", "DANGEROUS: Seeking You!"),
            };
            let pj = json!({
                "key": sk,
                "id": p.id,
                "name": p.name,
                "kind_label": p.kind.label(),
                "sprite": p.kind.sprite(),
                "faction": p.faction,
                "x": p.x,
                "y": p.y,
                "goal_x": p.goal.0,
                "goal_y": p.goal.1,
                "color_hex": color_hex,
                "in_sense": in_sense,
                "cargo": cargo,
                "threat": threat,
            });
            if sel_kind_str == "party" && sel_id == p.id as i64 {
                sel_party = Some(pj.clone());
            }
            if ticker.len() < 5 {
                ticker.push(json!({
                    "label": format!("{} {}", if in_sense { "👁" } else { "★" }, p.name),
                    "color": color_hex,
                    "kind": "party",
                    "id": p.id,
                    "x": p.x,
                    "y": p.y,
                }));
            }
            parties_json.push(pj);
        }
        for c in &dip.caravans {
            if c.arrived || c.intercepted {
                continue;
            }
            let sk = format!("supply_caravan:{}", c.id);
            let Some((cx, cy, _)) = resolve_subject_true_pos(&sk, ws, dip, eco) else {
                continue;
            };
            let in_sense = (cx - px).abs().max((cy - py).abs()) <= sense_r;
            if !in_sense && !intel.pinpointed_keys.contains(&sk) {
                continue; // Unheard or still Tier 1 `?` rumor zone!
            }
            let dest_xy = ws.sites.get(c.target_site as usize).map_or((cx, cy), |s| (s.x, s.y));
            let pid = 10_000 + c.id as i64;
            let pj = json!({
                "key": sk,
                "id": pid,
                "name": c.route_label,
                "kind_label": "Faction Supply Train",
                "sprite": "roving_caravan",
                "faction": c.faction,
                "x": cx,
                "y": cy,
                "goal_x": dest_xy.0,
                "goal_y": dest_xy.1,
                "color_hex": "#5ee3a3",
                "in_sense": in_sense,
                "cargo": format!("{} Spirit Stones · {}c", c.cargo_stones, c.cargo_copper),
                "threat": format!("~{}d remaining", c.days_left),
            });
            if sel_kind_str == "party" && sel_id == pid {
                sel_party = Some(pj.clone());
            }
            parties_json.push(pj);
        }

        // TIER 1, FUZZY `?` RUMOR ZONES (NEVER expose true_x/true_y/cargo!)
        let mut rumors_json: Vec<Value> = Vec::new();
        let mut sel_rumor: Option<&sim_core::atlas_intel::AtlasRumor> = None;
        for r in &intel.rumors {
            let age = cur_day.saturating_sub(r.heard_day);
            if r.pinpointed || age > 14 {
                continue;
            }
            if sel_kind_str == "rumor" && sel_id == r.id as i64 {
                sel_rumor = Some(r);
            }
            let col_hex = match r.kind.as_str() {
                "caravan" => "#f2c85b",
                "raiders" => "#ff6b6b",
                "nemesis" => "#e074f5",
                "stele" | "ruin" => "#7cf2dc",
                _ => "#f2a64c",
            };
            rumors_json.push(json!({
                "id": r.id,
                "subject_key": r.subject_key,
                "kind": r.kind,
                "title": r.title,
                "source": r.source,
                "quote": r.quote,
                "age_days": age,
                "confidence": r.confidence_label(cur_day),
                "cx": r.center_x,
                "cy": r.center_y,
                "radius": r.effective_radius(cur_day),
                "color_hex": col_hex,
            }));
            if ticker.len() < 5 {
                ticker.push(json!({
                    "label": r.title.clone(),
                    "color": col_hex,
                    "kind": "rumor",
                    "id": r.id,
                    "x": r.center_x,
                    "y": r.center_y,
                }));
            }
        }

        // Quest pins, Corpse pins (Phase 3), Retired PC pins (Phase 3), and Province Watermarks
        let quest_pins: Vec<Value> = sim
            .quest_log()
            .quests
            .iter()
            .filter(|q| q.status != sim_core::quests::QuestStatus::Claimed && q.target_coords.is_some())
            .map(|q| {
                let (qx, qy) = q.target_coords.unwrap_or((px, py));
                json!({
                    "x": qx,
                    "y": qy,
                    "label": format!("★{} {}", q.star_rating.clamp(1, 9), q.title.chars().take(18).collect::<String>()),
                    "pinned": q.pinned_on_atlas,
                })
            })
            .collect();
        let corpse_pins: Vec<Value> = intel
            .corpse_pins
            .iter()
            .map(|c| json!({ "x": c.x, "y": c.y, "label": c.label, "day": c.day }))
            .collect();
        let retired_pins: Vec<Value> = intel
            .retired_pins
            .iter()
            .map(|r| json!({ "x": r.x, "y": r.y, "name": r.name, "title": r.title }))
            .collect();

        let provinces_json: Vec<Value> = [
            (ClimateProvince::CentralJadePlains, 0.50f32, 0.45f32),
            (ClimateProvince::NorthernFrozenPeaks, 0.45, 0.14),
            (ClimateProvince::SouthernMiasmaRainforest, 0.30, 0.80),
            (ClimateProvince::WesternSaltDesert, 0.16, 0.48),
            (ClimateProvince::SunderedHeavenfallBadlands, 0.72, 0.78),
            (ClimateProvince::EasternDragonSea, 0.84, 0.34),
        ]
        .into_iter()
        .map(|(p, nx, ny)| {
            let tide = eco.active_beast_tide_province == Some(p);
            if tide && ticker.len() < 5 {
                ticker.push(json!({
                    "label": format!("🐾 Beast Tide: {}", p.name()),
                    "color": "#f2a64c",
                    "kind": "tile",
                    "id": 0,
                    "x": (nx * w as f32) as i32,
                    "y": (ny * h as f32) as i32,
                }));
            }
            json!({
                "name": p.name(),
                "x": (nx * w as f32) as i32,
                "y": (ny * h as f32) as i32,
                "beast_tide": tide,
            })
        })
        .collect();

        // Route preview to selected target
        let cur_season = sim_core::world_depth::season_for_day(cur_day);
        let cur_weather = sim_core::world_depth::active_weather_for_player(sim.world());
        let preview_route = if sel_x >= 0 && sel_y >= 0 && sel_x < w && sel_y < h {
            Some(compute_route_preview(
                &ws.grid,
                px,
                py,
                sel_x,
                sel_y,
                has_mount,
                has_skiff,
                ws.sword_flight,
                cur_season,
                cur_weather,
            ))
        } else {
            None
        };

        // Animated choreography arrays (trails, siege arcs, omen pins, monsoon wind lanes)
        let caravan_trails: Vec<Value> = parties_json
            .iter()
            .filter_map(|pj| {
                let fx = pj.get("x")?.as_i64()? as i32;
                let fy = pj.get("y")?.as_i64()? as i32;
                let tx = pj.get("goal_x")?.as_i64()? as i32;
                let ty = pj.get("goal_y")?.as_i64()? as i32;
                if fx == tx && fy == ty {
                    return None;
                }
                let dist = ((tx - fx) * (tx - fx) + (ty - fy) * (ty - fy)) as f32;
                let eta_days = (dist.sqrt() * 0.25).max(0.3);
                Some(json!({
                    "from_x": fx,
                    "from_y": fy,
                    "to_x": tx,
                    "to_y": ty,
                    "color_hex": pj.get("color_hex").and_then(|v| v.as_str()).unwrap_or("#5ee3a3"),
                    "label": pj.get("name").and_then(|v| v.as_str()).unwrap_or("Party"),
                    "eta_days": format!("{eta_days:.1}d"),
                }))
            })
            .collect();

        let siege_clashes: Vec<Value> = dip
            .active_siege
            .as_ref()
            .and_then(|sg| {
                let s = ws.sites.iter().find(|s| s.id == sg.site_id)?;
                Some(vec![json!({
                    "x": s.x,
                    "y": s.y,
                    "attacker_x": (s.x + 8).min(w - 2),
                    "attacker_y": (s.y - 5).max(2),
                    "wave": sg.wave,
                    "color_hex": "#ff5b54",
                })])
            })
            .unwrap_or_default();

        let omen_pins: Vec<Value> = intel
            .omen_pins
            .iter()
            .filter(|p| p.expires_day >= cur_day)
            .map(|p| {
                json!({
                    "id": p.id,
                    "kind": p.kind,
                    "label": p.label,
                    "x": p.x,
                    "y": p.y,
                    "days_left": p.expires_day.saturating_sub(cur_day),
                })
            })
            .collect();

        let (wind_dx, wind_dy): (f32, f32) = match cur_season {
            sim_core::world_depth::Season::Summer => (-0.85, -0.50),
            sim_core::world_depth::Season::Autumn => (-0.70, 0.55),
            sim_core::world_depth::Season::Spring => (0.60, -0.35),
            sim_core::world_depth::Season::Winter => (0.85, 0.45),
        };
        let wind_lanes: Vec<Value> = [
            (0.50f32, 0.45f32),
            (0.45, 0.14),
            (0.30, 0.80),
            (0.16, 0.48),
            (0.72, 0.78),
            (0.84, 0.34),
        ]
        .into_iter()
        .map(|(nx, ny)| {
            json!({
                "x": (nx * w as f32) as i32,
                "y": (ny * h as f32) as i32,
                "wx": wind_dx,
                "wy": wind_dy,
                "note": cur_season.label(),
                "mult": cur_season.sailing_delay_mult(),
            })
        })
        .collect();

        // Build Right-Sidebar Intelligence Card JSON
        let inspector = if let Some(r) = sel_rumor {
            let is_beggar = sim.sect_politics().enrolled_faction.as_deref() == Some("beggars_sect");
            json!({
                "kind": "rumor",
                "id": r.id,
                "title": r.title,
                "subtitle": format!("Unverified Rumor · Confidence: {}", r.confidence_label(cur_day)),
                "meta": format!("Approx. [{},{}] (~{}-Tile Search Area)", r.center_x, r.center_y, r.effective_radius(cur_day)),
                "source": format!("{} ({}d ago)", r.source, cur_day.saturating_sub(r.heard_day)),
                "quote": r.quote,
                "sense_note": format!("Outside your Divine Sense ({sense_label}). Raise Realm / Pure Soul Tier 2+, march in to scout, or pay an informant."),
                "informant_cost": if is_beggar { "Free (Gaibang)" } else { "35c" },
                "tx": r.center_x,
                "ty": r.center_y,
                "travel_label": "★ March to Search Area",
            })
        } else if let Some(p) = sel_party {
            let ptx = p["x"].as_i64().unwrap_or(px as i64) as i32;
            let pty = p["y"].as_i64().unwrap_or(py as i64) as i32;
            json!({
                "kind": "party",
                "id": p["id"],
                "sprite": p["sprite"],
                "title": p["name"],
                "subtitle": p["kind_label"],
                "meta": format!("Position [{ptx},{pty}] · {}", if p["in_sense"].as_bool().unwrap_or(false) { "In Divine Sense" } else { "Confirmed Intel" }),
                "lines": [
                    format!("Cargo: {}", p["cargo"].as_str().unwrap_or("")),
                    format!("Status: {}", p["threat"].as_str().unwrap_or("")),
                ],
                "tx": ptx,
                "ty": pty,
                "travel_label": "★ Intercept Party",
            })
        } else if let Some(s) = selected_site {
            let mut lines: Vec<String> = Vec::new();
            if let Some(sg) = dip.active_siege.as_ref().filter(|sg| sg.site_id == s.id) {
                lines.push(format!("⚔ Gate Siege: Wave {}/{} ({} Str)", sg.wave, sg.max_waves, sg.enemy_strength));
            }
            let qcnt = quest_counts.get(&(s.x, s.y)).copied().unwrap_or(0);
            if qcnt > 0 {
                lines.push(format!("📜 {qcnt} Active / Posted Contract(s) here"));
            }
            let locals: Vec<String> = ws
                .npcs
                .iter()
                .filter(|n| n.alive && n.site_id == s.id)
                .take(3)
                .map(|n| n.name.clone())
                .collect();
            if !locals.is_empty() {
                lines.push(format!("👥 Notable Figures: {}", locals.join(", ")));
            }
            if s.cleared {
                lines.push("✓ Previously cleared (check dungeon refresh)".to_string());
            }
            if lines.is_empty() {
                lines.push("No active sieges or rumored crises reported.".to_string());
            }
            let fname = ws
                .factions
                .get(&s.faction)
                .map_or_else(|| s.faction.replace('_', " "), |f| f.name.clone());
            let fpwr = sim.effective_faction_power(&s.faction);
            let ftier = sim_core::regional_factions::faction_tier_label(&s.faction);
            let is_array = s.procedural_tag.as_deref() == Some("provincial_teleport_array");
            let eta_s = preview_route
                .as_ref()
                .and_then(|pr| pr["eta_days_str"].as_str())
                .unwrap_or("?");
            json!({
                "kind": "site",
                "id": s.id,
                "sprite": site_sprite_key(s, is_immortal),
                "title": if s.tile_span() > 1 { format!("{} [{}-Tile]", s.name, s.tile_span()) } else { s.name.clone() },
                "subtitle": format!("{} · [{},{}] · {}★", s.kind.label(), s.x, s.y, s.danger.clamp(1, 9)),
                "meta": format!("{fname} ({ftier}, Pwr {fpwr}) · Prosperity {}", s.prosperity),
                "faction": s.faction,
                "tier": ftier,
                "is_array": is_array,
                "lines": lines,
                "tx": s.x,
                "ty": s.y,
                "travel_label": format!("★ Travel Here ({eta_s})"),
            })
        } else {
            let tx = sel_x.clamp(0, (w - 1).max(0));
            let ty = sel_y.clamp(0, (h - 1).max(0));
            let prov = ws.grid.province_at(tx, ty);
            let ter = ws.grid.get(tx, ty);
            let can_outpost = sim.sect_founded()
                && tx > 2
                && ty > 2
                && tx < w - 3
                && ty < h - 3
                && ter.walkable_on_foot()
                && ws.sites.iter().all(|s| (s.x - tx).abs().max((s.y - ty).abs()) >= 5)
                && ws
                    .sites
                    .iter()
                    .any(|s| s.faction == player_fac && (s.x - tx).abs().max((s.y - ty).abs()) <= 22);
            let eta_s = preview_route
                .as_ref()
                .and_then(|pr| pr["eta_days_str"].as_str())
                .unwrap_or("?");
            let prov_idx = sim_core::atlas_intel::ATLAS_PROVINCES
                .iter()
                .position(|p| *p == prov)
                .unwrap_or(0);
            let prov_charted = intel.charted_provinces.contains(prov.id());
            json!({
                "kind": "tile",
                "id": 0,
                "title": format!("Wilderness [{tx},{ty}]"),
                "subtitle": format!("{} · {}", prov.name(), ter.label()),
                "meta": if is_explored(tx, ty) { "Explored Terrain" } else { "Unexplored Frontier" },
                "can_establish_outpost": can_outpost,
                "province_idx": prov_idx,
                "province_charted": prov_charted,
                "lines": [
                    format!("Your Divine Sense: {sense_label}"),
                    "Distant caravans, Nemeses & steles remain hidden until rumored or sensed.".to_string(),
                ],
                "tx": tx,
                "ty": ty,
                "travel_label": format!("★ Travel Here ({eta_s})"),
            })
        };

        let out = json!({
            "width": w,
            "height": h,
            "player": {
                "x": px,
                "y": py,
                "sense_radius": sense_r,
                "sense_label": sense_label,
                "province": ws.grid.province_at(px, py).name(),
                "terrain": ws.grid.get(px, py).label(),
                "has_skiff": has_skiff,
                "has_mount": has_mount,
                "sword_flight": ws.sword_flight,
                "in_overworld": sim.in_overworld_map(),
            },
            "pinned_route": sim.poi_directory_state().charted_atlas_route.map(|p| json!({ "x": p.x, "y": p.y })),
            "provinces": provinces_json,
            "sites": sites_json,
            "dongfu": dongfu_json,
            "active_biaoju": active_biaoju_json,
            "pinpointed_parties": parties_json,
            "rumor_zones": rumors_json,
            "quest_pins": quest_pins,
            "corpse_pins": corpse_pins,
            "retired_pins": retired_pins,
            "caravan_trails": caravan_trails,
            "siege_clashes": siege_clashes,
            "omen_pins": omen_pins,
            "wind_lanes": wind_lanes,
            "ticker": ticker,
            "preview_route": preview_route,
            "inspector": inspector,
        })
        .to_string();
        GString::from(out.as_str())
    }
}
