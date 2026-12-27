//! Phase 3 (v0.5.30): Nine-Grade Golden Core Crucible (*Jindan Pinjie*),
//! Core Re-Tempering, and True *Biguan* Seclusion Chronicle.

use super::*;
use crate::dongfu::{dongfu_vein_tier_at, evaluate_feng_shui};
use crate::dungeon::Dungeon;
use crate::grid::{GridPos, Tile};
use crate::rng::SimRng;
use crate::save::ReplayCommand;
use crate::scene_popups::{ScenePopupData, ScenePopupQueue, VfxEvent};
use crate::sim::Simulation;
use crate::surfaces::{SurfaceKind, SurfaceMap};
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use crate::world_depth::{WeatherKind, WorldDepthState};
use crate::world_sim::WorldState;
use serde::{Deserialize, Serialize};

/// Persisted Phase 3 cultivation ritual state (`#[serde(default)]` on `SaveGame`).
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CultivationRitualState {
    pub lightning_gamble_armed: bool,
    pub core_retempers_done: u32,
    pub biguan_sessions: u32,
    pub biguan_total_days: u32,
    pub biguan_epiphanies: u32,
    pub last_biguan_summary: Vec<String>,
    pub pending_gate_challenges: Vec<String>,
}

/// Live breakdown of Golden Core Breakthrough Crucible factors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrucibleReport {
    pub base_aptitude: i32,
    pub feng_shui_bonus: i32,
    pub vein_bonus: i32,
    pub weather_season_bonus: i32,
    pub meridian_bonus: i32,
    pub serenity_bonus: i32,
    pub gamble_bonus: i32,
    pub environment_score: i32,
    pub total_score: i32,
    pub projected_grade: u8,
    pub projected_label: String,
    pub can_retemper: bool,
    pub retemper_item_name: String,
}

/// Map total crucible score onto Grade `0..=9` (`0` = Heaven-Defying Dao Core).
pub fn grade_from_score(score: i32) -> u8 {
    match score {
        150.. => 0,
        120..=149 => 1,
        102..=119 => 2,
        86..=101 => 3,
        70..=85 => 4,
        56..=69 => 5,
        42..=55 => 6,
        28..=41 => 7,
        16..=27 => 8,
        _ => 9,
    }
}

/// Technique potency bonus percent granted by Golden Core quality (`0..=9`).
pub fn golden_core_tech_pct(world: &World, actor: Entity) -> i32 {
    match world.get::<Cultivation>(actor).and_then(|c| c.golden_core_grade) {
        Some(0) => 18,
        Some(1) => 14,
        Some(2) => 11,
        Some(3) => 8,
        Some(4) => 6,
        Some(5) => 4,
        _ => 0,
    }
}

fn find_retemper_elixir(world: &World, actor: Entity) -> Option<(Entity, &'static str)> {
    let inv = world.get::<Inventory>(actor)?;
    for target in [
        ("heaven_mending_elixir", "Heaven-Mending Core Elixir"),
        ("crimson_core_elixir", "Crimson Nine-Turn Core Elixir"),
        ("forbidden_marrow_pill", "Forbidden Marrow-Tempering Pill"),
    ] {
        if let Some(&item) = inv.items.iter().find(|&&ie| {
            world.get::<ItemKind>(ie).is_some_and(|k| k.0 == target.0)
        }) {
            return Some((item, target.1));
        }
    }
    None
}

/// Evaluate live Breakthrough Environment & Aptitude Crucible score (`Grade 0..=9`).
pub fn evaluate_crucible(world: &World, actor: Entity) -> CrucibleReport {
    let root_score = (root_percent(world, actor) / 3) as i32;
    let path_score = world
        .get::<ThreePaths>(actor)
        .map_or(0, |p| (p.body_stage as i32 + p.soul_stage as i32) * 6);
    let dao_total: u32 = world
        .get::<DaoMastery>(actor)
        .map_or(0, |d| d.daos.values().sum());
    let dao_score = (dao_total as i32 / 4).min(25);
    let phys_score = world
        .get::<InnatePhysiques>(actor)
        .map_or(0, |p| p.0.len() as i32 * 12);
    let cult_opt = world.get::<Cultivation>(actor);
    let conviction = (cult_opt.map_or(0, |c| c.karma.abs()) / 5).min(12);
    let base_aptitude = root_score + path_score + dao_score + phys_score + conviction;

    let pos_opt = world.get::<GridPos>(actor).copied();

    // 1. Feng Shui room score (-10..=24).
    let feng_shui_bonus = pos_opt
        .map(|pos| {
            let fs = evaluate_feng_shui(world, pos);
            let mut b = (fs.score / 2).clamp(-10, 20);
            if fs.enclosed && !fs.element_clash {
                b += 4;
            }
            b.clamp(-10, 24)
        })
        .unwrap_or(0);

    // 2. Spirit Vein / Spring / Dongfu vein tier (0..=22).
    let mut vein_bonus = 0i32;
    if let Some(pos) = pos_opt {
        let surf_map = world.get_resource::<SurfaceMap>();
        if let Some(sm) = surf_map {
            let mut best = 0i32;
            for dy in -3..=3 {
                for dx in -3..=3 {
                    let cp = GridPos::new(pos.x + dx, pos.y + dy);
                    if let Some(cell) = sm.get(cp) {
                        match cell.kind {
                            SurfaceKind::SpiritVein => best = best.max(14),
                            SurfaceKind::SpiritSpring => best = best.max(10),
                            _ => {}
                        }
                    }
                }
            }
            vein_bonus += best;
        }
        let near_dais = world.iter_entities().any(|er| {
            er.get::<PlacedStructure>().is_some_and(|s| s.kind == BuildKind::MeditationDais)
                && er.get::<GridPos>().is_some_and(|p| p.chebyshev(pos) <= 2)
        });
        if near_dais {
            vein_bonus += 6;
        }
    }
    if let Some(ws) = world.get_resource::<WorldState>() {
        let (ox, oy) = ws.player_overworld_pos();
        let tier = dongfu_vein_tier_at(ws, ox, oy) as i32;
        vein_bonus += (tier * 2).min(8);
    }
    vein_bonus = vein_bonus.clamp(0, 22);

    // 3. Weather / Season resonance (0..=14).
    let weather_season_bonus = {
        let wk = world
            .get_resource::<WorldDepthState>()
            .map(|wd| {
                wd.weather_override
                    .or_else(|| wd.province_weather.values().next().copied())
                    .unwrap_or(WeatherKind::Clear)
            })
            .unwrap_or(WeatherKind::Clear);
        (match wk {
            WeatherKind::SpiritMist => 14,
            WeatherKind::Thunderstorm => 10,
            WeatherKind::Rainstorm => 6,
            WeatherKind::Blizzard | WeatherKind::Sandstorm => 4,
            WeatherKind::Clear => 2,
        }) + crate::festivals::mid_autumn_crucible_bonus(world)
    };

    // 4. Meridian integrity (-15..=12).
    let qi_pct = crate::meridians::qi_capacity_percent(world, actor) as i32;
    let meridian_bonus = if qi_pct >= 100 {
        12
    } else if qi_pct >= 80 {
        4
    } else if qi_pct >= 55 {
        -6
    } else {
        -15
    };

    // 5. Serenity: low heart demon & pill toxicity (-75..=10).
    let demon = cult_opt.map_or(0, |c| c.heart_demon as i32);
    let tox = world.get::<PillToxicity>(actor).map_or(0, |t| t.0 as i32);
    let serenity_bonus = (10 - (demon * 2 / 3) - (tox / 2)).clamp(-75, 10);

    // 6. Optional Lightning-Wave Gamble (+20 score, +1 extra tribulation wave).
    let gamble_armed = world
        .get::<DirectPlayerControl>(actor)
        .is_some()
        && world
            .get_resource::<CultivationRitualState>()
            .is_some_and(|s| s.lightning_gamble_armed);
    let gamble_bonus = if gamble_armed { 20 } else { 0 };

    let environment_score = feng_shui_bonus
        + vein_bonus
        + weather_season_bonus
        + meridian_bonus
        + serenity_bonus
        + gamble_bonus;
    let total_score = base_aptitude + environment_score;
    let projected_grade = grade_from_score(total_score);

    let (can_retemper, retemper_item_name) = if cult_opt.and_then(|c| c.golden_core_grade).is_some_and(|g| g >= 2) {
        find_retemper_elixir(world, actor)
            .map_or((false, String::new()), |(_, name)| (true, name.to_string()))
    } else {
        (false, String::new())
    };

    CrucibleReport {
        base_aptitude,
        feng_shui_bonus,
        vein_bonus,
        weather_season_bonus,
        meridian_bonus,
        serenity_bonus,
        gamble_bonus,
        environment_score,
        total_score,
        projected_grade,
        projected_label: golden_core_label(projected_grade).to_string(),
        can_retemper,
        retemper_item_name,
    }
}

fn nearby_epiphany_catalyst(world: &World, pos: GridPos) -> Option<&'static str> {
    let map = world.resource::<TileMap>();
    let surf = world.get_resource::<SurfaceMap>();
    let mut saw_water = false;
    let mut saw_vein = false;
    let mut saw_flora = false;
    for dy in -5..=5 {
        for dx in -5..=5 {
            let p = GridPos::new(pos.x + dx, pos.y + dy);
            if !map.in_bounds(p) {
                continue;
            }
            let t = map.get(p);
            if t.is_water() || t == Tile::LotusPond {
                saw_water = true;
            }
            if matches!(t, Tile::Wall) && surf.is_some_and(|s| s.get(p).is_some_and(|c| c.kind == SurfaceKind::SpiritVein)) {
                saw_vein = true;
            }
            if surf.is_some_and(|s| {
                s.get(p)
                    .is_some_and(|c| matches!(c.kind, SurfaceKind::SpiritVein | SurfaceKind::SpiritSpring))
            }) {
                saw_vein = true;
            }
            if matches!(t, Tile::BambooGrove | Tile::TallGrass) {
                saw_flora = true;
            }
        }
    }
    if saw_vein {
        Some("dragon-vein spirit aura")
    } else if saw_water {
        Some("rippling lotus water")
    } else if saw_flora {
        Some("swaying spirit foliage")
    } else {
        Some("still cavern echoes")
    }
}

impl Simulation {
    pub fn cultivation_rituals(&self) -> &CultivationRitualState {
        self.world().resource::<CultivationRitualState>()
    }

    pub fn toggle_lightning_gamble(&mut self, record: bool) -> Result<String, String> {
        let now_on = {
            let mut st = self.world_mut().resource_mut::<CultivationRitualState>();
            st.lightning_gamble_armed = !st.lightning_gamble_armed;
            st.lightning_gamble_armed
        };
        if record {
            self.push_replay(ReplayCommand::ToggleLightningGamble);
        }
        let msg = if now_on {
            "Heavenly Gamble armed: +20 Crucible Score on your next Golden Core condensation, at the cost of +1 extra lightning wave!".to_string()
        } else {
            "Heavenly Gamble disarmed. Your next breakthrough returns to standard tribulation waves.".to_string()
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn retemper_golden_core(&mut self, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or(GridPos::new(0, 0));
        let cur_grade = self
            .world()
            .get::<Cultivation>(player)
            .and_then(|c| c.golden_core_grade)
            .ok_or("You have not yet condensed a Golden Core.")?;
        if cur_grade <= 1 {
            return Err("Your Golden Core is already flawless or transcendent.".to_string());
        }
        let (elixir_e, elixir_name) = find_retemper_elixir(self.world(), player)
            .ok_or("Carry a Heaven-Mending Core Elixir, Crimson Nine-Turn Core Elixir, or Forbidden Marrow Pill to re-temper your core.")?;
        let report = evaluate_crucible(self.world(), player);
        let new_grade = if cur_grade <= 2 && report.environment_score >= 45 {
            0
        } else {
            cur_grade.saturating_sub(2).max(1)
        };

        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
            inv.items.retain(|&e| e != elixir_e);
        }
        if self.world().get_entity(elixir_e).is_ok() {
            let _ = self.world_mut().despawn(elixir_e);
        }
        if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
            cult.golden_core_grade = Some(new_grade);
        }
        recompute_stats(self.world_mut(), player);
        if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
            q.current = q.max;
        }
        self.world_mut()
            .resource_mut::<CultivationRitualState>()
            .core_retempers_done += 1;

        let new_lbl = golden_core_label(new_grade);
        {
            let mut pq = self.world_mut().resource_mut::<ScenePopupQueue>();
            pq.push_vfx(VfxEvent::CellBurst {
                cx: ppos.x,
                cy: ppos.y,
                cells: vec![(ppos.x, ppos.y)],
                motif: "core_condense".to_string(),
                color_slot: 29,
                shockwave: true,
            });
            pq.push_scene(ScenePopupData {
                kind: "core_retemper".to_string(),
                icon: "qi".to_string(),
                title: format!("Golden Core Re-Tempered: {new_lbl}"),
                subtitle: format!("Consumed {elixir_name}"),
                flavor: "Hairline cracks melt beneath nine-turn celestial fire.".to_string(),
                lines: vec![
                    format!("Previous Grade: {}", golden_core_label(cur_grade)),
                    format!("New Core Grade: {new_lbl}"),
                ],
                badges: vec![
                    format!("Grade {cur_grade} -> {new_grade}"),
                    "Max Qi & HP Raised".to_string(),
                ],
            });
        }
        if record {
            self.push_replay(ReplayCommand::RetemperGoldenCore);
        }
        let msg = format!("Consumed {elixir_name}! Your Golden Core ascends from Grade {cur_grade} to {new_lbl}!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// True *Biguan* Secluded Cultivation (`30`, `90`, `360`, or `1080` days).
    /// Advances world simulation, checks epiphany catalysts, records chronicle entries & gate letters.
    pub fn biguan_seclude(&mut self, days: u32, record: bool) -> Result<String, String> {
        if self.in_overworld_map() {
            return Err("Enter a Dongfu, sect peak, or quiet room to begin Biguan seclusion.".to_string());
        }
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().unwrap_or(GridPos::new(0, 0));
        if let Some(hostile) = hostile_in_view(self.world_mut(), player) {
            return Err(format!("You cannot enter Biguan seclusion with {hostile} nearby."));
        }
        let days = match days {
            0..=45 => 30,
            46..=180 => 90,
            181..=720 => 360,
            _ => 1080,
        };
        let label_dur = match days {
            30 => "30 Days",
            90 => "90 Days",
            360 => "1 Year",
            _ => "3 Years",
        };
        let chron_before = self.world().resource::<WorldState>().chronicles.len();

        // Advance clock & background Jianghu simulation cleanly.
        self.world_mut().resource_mut::<GameTime>().ticks += days as u64 * TICKS_PER_DAY;
        crate::crafts::mature_crops_on_floor(self.world_mut());
        let sim_steps = (days / 30).clamp(1, 12);
        for _ in 0..sim_steps {
            crate::world_sim::tick_world_sim(self.world_mut());
        }
        crate::immortal::tick_immortal(self.world_mut());

        // Age live & stored creatures strictly by completed years so 30d/90d retreats are fair.
        let whole_years = days / 360;
        if whole_years > 0 {
            {
                let mut d = self.world_mut().resource_mut::<Dungeon>();
                for snap in &mut d.stored {
                    for ent in &mut snap.entities {
                        if let Some(p) = &mut ent.persona {
                            p.age = p.age.saturating_add(whole_years);
                        }
                    }
                }
            }
            let mut q = self.world_mut().query_filtered::<&mut Persona, Without<Dead>>();
            for mut p in q.iter_mut(self.world_mut()) {
                p.age = p.age.saturating_add(whole_years);
            }
        }

        // Scaled cultivation progress boosted by environment Feng Shui / spirit vein.
        let report = evaluate_crucible(self.world(), player);
        let env_mult = if report.environment_score >= 30 { 125 } else { 100 };
        let per_turn = meditation_progress_rate(self.world(), player).max(3);
        let base_gain = per_turn * days * 12;
        let final_gain = base_gain * env_mult / 100;
        let can_prog = can_progress(self.world(), player);
        if can_prog {
            add_progress(self.world_mut(), player, final_gain);
        }
        if let Some(mut tox) = self.world_mut().get_mut::<PillToxicity>(player) {
            tox.0 = tox.0.saturating_sub((days / 10).min(100));
        }
        let demon_calm = (days / 30).max(1) * 2;
        if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
            cult.heart_demon = cult.heart_demon.saturating_sub(demon_calm);
        }
        crate::skills::practice(
            self.world_mut(),
            player,
            crate::skills::SkillId::DreamCultivation,
            (days / 15).max(2),
        );
        crate::skills::grant_inspiration(self.world_mut(), player, 40 + days / 3);

        // Roll for Natural Dao Epiphany tied to nearby scenery.
        let catalyst = nearby_epiphany_catalyst(self.world(), ppos).unwrap_or("still air");
        let ep_chance = (35 + days / 20).min(85);
        let got_epiphany = self.world_mut().resource_mut::<SimRng>().chance(ep_chance);
        let mut lines = Vec::new();
        let mut badges = vec![label_dur.to_string()];
        if can_prog {
            badges.push(format!("+{final_gain} Cult XP"));
        }
        badges.push(format!("-{demon_calm} Demon"));

        if got_epiphany {
            let dao_id = {
                let reg = self.world().resource::<ContentRegistry>();
                self.world()
                    .get::<Cultivation>(player)
                    .and_then(|c| c.method.as_ref())
                    .and_then(|m| reg.methods.get(m))
                    .and_then(|m| reg.daos.values().find(|d| d.element == Some(m.element)).map(|d| d.id.clone()))
                    .or_else(|| reg.daos.keys().next().cloned())
            };
            let dao_bonus = 8 + (days / 180) * 4;
            if let Some(dao) = dao_id {
                if self.world().get::<DaoMastery>(player).is_none() {
                    self.world_mut().entity_mut(player).insert(DaoMastery::default());
                }
                if let Some(mut dm) = self.world_mut().get_mut::<DaoMastery>(player) {
                    *dm.daos.entry(dao).or_insert(0) += dao_bonus;
                }
            }
            self.world_mut()
                .resource_mut::<CultivationRitualState>()
                .biguan_epiphanies += 1;
            badges.push(format!("Epiphany +{dao_bonus} Dao"));
            lines.push(format!(
                "Dao Epiphany: Listening to {catalyst}, you shatter a subtle mental knot (+{dao_bonus} Dao Mastery)!"
            ));
        } else {
            lines.push(format!(
                "Your breath settles smoothly beside {catalyst}, purifying meridians and flushing pill residue."
            ));
        }

        // Gather up to 2 fresh world chronicle lines that occurred while secluded.
        let new_chrons: Vec<String> = self
            .world()
            .resource::<WorldState>()
            .chronicles
            .iter()
            .skip(chron_before)
            .rev()
            .take(2)
            .map(|c| c.text.clone())
            .collect();
        for ct in new_chrons {
            lines.push(format!("Jianghu: {ct}"));
        }

        // Waiting Nemesis challenge letter at the gate on >= 90d retreats.
        let mut gate_letter = None;
        if days >= 90
            && self.world_mut().resource_mut::<SimRng>().chance(35)
            && let Some(nname) = self
                .world()
                .get_resource::<crate::nemesis::NemesisBoard>()
                .and_then(|nb| {
                    nb.records
                        .iter()
                        .find(|n| n.status == crate::nemesis::NemesisStatus::Active)
                        .map(|n| n.name.clone())
                })
        {
            let note = format!("{nname} pinned a crimson challenge writ outside your gate!");
            gate_letter = Some(note.clone());
            lines.push(note);
        }

        {
            let mut st = self.world_mut().resource_mut::<CultivationRitualState>();
            st.biguan_sessions += 1;
            st.biguan_total_days += days;
            st.last_biguan_summary = lines.clone();
            if let Some(gl) = gate_letter {
                st.pending_gate_challenges.push(gl);
                if st.pending_gate_challenges.len() > 6 {
                    st.pending_gate_challenges.remove(0);
                }
            }
        }

        {
            let mut pq = self.world_mut().resource_mut::<ScenePopupQueue>();
            pq.push_vfx(VfxEvent::CellBurst {
                cx: ppos.x,
                cy: ppos.y,
                cells: vec![(ppos.x, ppos.y)],
                motif: "biguan_chime".to_string(),
                color_slot: 30,
                shockwave: false,
            });
            pq.push_scene(ScenePopupData {
                kind: "biguan_chronicle".to_string(),
                icon: "scroll".to_string(),
                title: format!("While You Were in Seclusion ({label_dur})"),
                subtitle: "Biguan Seclusion Chronicle".to_string(),
                flavor: "Seasons turn beyond the stone gate while your core hums in stillness.".to_string(),
                lines,
                badges,
            });
        }

        if record {
            self.push_replay(ReplayCommand::BiguanSeclude(days));
        }
        let msg = format!(
            "You emerge from {label_dur} of Biguan seclusion{}",
            if got_epiphany { " enlightened by a natural Dao Epiphany!" } else { " with clearer qi." }
        );
        push_log(self.world_mut(), msg.clone());
        crate::tutorial::tick_tutorial(self.world_mut());
        Ok(msg)
    }
}
