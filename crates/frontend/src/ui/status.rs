use super::*;
use crate::game::Game;
use sim_core::{AdvanceOutcome, Entity};

pub fn build_hud(game: &mut Game, ui: &UiState) -> HudSnapshot {
    let views = game.sim.entity_views();
    let player = views.iter().find(|v| v.is_player).cloned();
    let time = game.sim.time();
    let biome = format!(
        "{} ({}), floor {}/{}",
        game.sim.zone_name(),
        game.sim.biome().name,
        game.sim.current_floor() + 1,
        game.sim.floor_count()
    );
    let player_dead = game.outcome == AdvanceOutcome::PlayerDead || player.as_ref().is_some_and(|p| p.dead);
    let status = match &player {
        Some(p) if player_dead => {
            let next = if game.permadeath {
                "Press F5 for a new world."
            } else {
                "Press F3 to load your last save, or F5 for a new world."
            };
            format!("The {} has died on turn {}.  {next}", p.name, time.ticks)
        }
        Some(p) => {
            let (hp, max) = p.health.unwrap_or((0, 0));
            let sect_tag = if game.sim.is_sect_mode() {
                " [SECT COMMANDER]".to_string()
            } else if game.sim.in_overworld_map() {
                let (ow_w, ow_h) = game.sim.world_state().ow_dims();
                if game.sim.sword_flight_active() {
                    format!(" [OVERWORLD {ow_w}x{ow_h}] [SWORD-FLIGHT]")
                } else {
                    format!(" [OVERWORLD {ow_w}x{ow_h}]")
                }
            } else {
                String::new()
            };
            let species_tag = game.sim.non_human_state().map_or_else(String::new, |st| {
                let disguised = sim_core::species::is_socially_disguised(game.sim.world(), p.entity);
                let b = st.hud_badge_with_world(game.sim.world(), disguised);
                if b.is_empty() { String::new() } else { format!(" {b}") }
            });
            let pouch = game
                .sim
                .wallet(p.entity)
                .map_or_else(|| "0c".to_string(), |w| w.short_label());
            let gear = game
                .sim
                .inventory(p.entity)
                .map(|inv| {
                    let weapon = inv.weapon.map_or("bare hands".to_string(), |(name, d)| format!("{name} {}-{}", d.min, d.max));
                    format!("   {weapon}   Armor {}   Load {:.1}/{:.1}   Pouch {pouch}", inv.armor, inv.weight, inv.capacity)
                })
                .unwrap_or_default();
            let weather = game.sim.weather_label();
            let weather_tag = if weather == "Clear" {
                String::new()
            } else {
                format!(" · {weather}")
            };
            let hint_line = game
                .sim
                .tutorial_state()
                .hud_banner_for(ui.touch_mode)
                .map_or_else(String::new, |h| format!("\n{h}"));
            format!(
                "{}{sect_tag}{species_tag}   HP {hp}/{max}{gear}   Day {} ({}{weather_tag})   Turn {}   {biome}   seed {}",
                capitalize(&p.name),
                time.day(),
                time.time_of_day().label(),
                time.ticks,
                game.seed
            )
                + &cultivation_line(game, p.entity)
                + &hint_line
        }
        None => format!("No one to control.   Turn {}   {biome}", time.ticks),
    };
    let help = if ui.menu.is_some() {
        HELP_MENU
    } else if ui.mode == InputMode::Look {
        HELP_LOOK
    } else if ui.mode == InputMode::Inventory {
        HELP_INVENTORY
    } else if matches!(ui.mode, InputMode::Targeting(_)) {
        HELP_TARGET
    } else if matches!(ui.mode, InputMode::Profile(_)) {
        HELP_PROFILE
    } else if matches!(ui.mode, InputMode::Modal(_)) {
        HELP_MODAL
    } else {
        HELP_NORMAL
    }
    .to_string();

    let log_lines: Vec<String> = game
        .sim
        .log()
        .entries()
        .rev()
        .take(LOG_LINES)
        .map(|e| e.text.clone())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();

    HudSnapshot { status, status_danger: player_dead, help, info: ui.info.join("\n"), log_lines }
}

fn cultivation_line(game: &mut Game, player: Entity) -> String {
    let Some(c) = game.sim.cultivation(player) else { return String::new() };
    let mut line = format!("\n{}   Qi {}/{}   Progress {}/{}", c.stage_label, c.qi, c.max_qi, c.progress, c.progress_required);
    if let Some(method) = &c.method {
        line.push_str(&format!("   {method} ({})", c.element.clone().unwrap_or_default()));
    }
    if let Some(chance) = c.breakthrough_chance {
        line.push_str(&format!("   READY: breakthrough {chance}%"));
    }
    if c.meditating {
        line.push_str("   (meditating)");
    }
    if !c.techniques.is_empty() {
        let list: Vec<String> = c.techniques.iter().map(|t| format!("{} {} ({})", t.slot + 1, t.name, t.qi_cost)).collect();
        line.push_str(&format!("\n{}", list.join("   ")));
    }
    if !c.mutations.is_empty() {
        let badges: Vec<String> = c.mutations.iter().map(|m| format!("[{}]", m.badge)).collect();
        line.push_str(&format!("   {}", badges.join(" ")));
    }
    line
}

pub fn refresh_inventory_cache(game: &mut Game, ui: &mut UiState, window: (f32, f32)) -> Option<InventorySnapshot> {
    ui.inventory_rows.clear();
    ui.inventory_letters.clear();
    if ui.mode != InputMode::Inventory {
        return None;
    }
    let player = game.sim.controlled_creature()?;
    let inv = game.sim.inventory(player)?;
    let roles = game.palette_roles();
    let text = roles.ui_text.0;
    let header = roles.ui_highlight.0;
    let dim = roles.ui_text_dim.0;

    let compact_inv = window.1 < 520.0;
    let empty_slot_names: Vec<&str> = inv
        .equipped
        .iter()
        .filter(|s| s.item.is_none())
        .map(|s| s.part_name.as_str())
        .collect();
    // V0.5.12: Emit ALL equipped and carried items without page truncation so mobile/desktop
    // ScrollContainers never hide items past the first slice.
    ui.inventory_page = 0;
    ui.inventory_pages = 1;
    let mut rows: Vec<(String, Option<Entity>, bool, Option<u8>)> = Vec::new();
    let mut letters: Vec<Entity> = Vec::new();
    let mut index = 0usize;
    let mut next_letter = |item: Entity| -> char {
        let i = index;
        index += 1;
        letters.push(item);
        if i < 26 {
            (b'a' + i as u8) as char
        } else if i < 52 {
            (b'A' + (i - 26) as u8) as char
        } else {
            '•'
        }
    };
    rows.push((format!("EQUIPMENT   armor {}", inv.armor), None, true, None));
    for slot in &inv.equipped {
        match &slot.item {
            Some(item) => {
                let letter = next_letter(item.entity);
                rows.push((
                    format!("{letter}) {}: {}{}", slot.part_name, item.display_name, stat_suffix(item)),
                    Some(item.entity),
                    false,
                    item.name_palette,
                ));
            }
            None if !compact_inv => rows.push((format!("   {}: -", slot.part_name), None, false, None)),
            None => {}
        }
    }
    if compact_inv && !empty_slot_names.is_empty() {
        rows.push((format!("   Empty: {}", empty_slot_names.join(", ")), None, false, None));
    }
    if !compact_inv {
        rows.push((String::new(), None, false, None));
    }
    let pouch_str = game
        .sim
        .wallet(player)
        .map_or_else(|| "0c".to_string(), |w| w.short_label());
    rows.push((format!("POUCH (0.0 wt)   {pouch_str}"), None, true, None));
    rows.push((format!("CARRIED   {:.1} / {:.1}", inv.weight, inv.capacity), None, true, None));
    if inv.carried.is_empty() {
        rows.push(("   (nothing)".to_string(), None, false, None));
    }
    for item in &inv.carried {
        let letter = next_letter(item.entity);
        let lock_tag = if sim_core::storage_stacking::item_locked(game.sim.world(), item.entity) {
            " [LOCK]"
        } else {
            ""
        };
        rows.push((
            format!("{letter}) {}{}{}  ({:.1})", item.display_name, lock_tag, stat_suffix(item), item.weight),
            Some(item.entity),
            false,
            item.name_palette,
        ));
    }
    ui.inventory_letters = letters;
    ui.inventory_rows = rows.iter().map(|(_, item, _, _)| *item).collect();

    let inv_width = inventory_width_for_window(window);
    let inv_row_h = inventory_row_height(ui);
    let (x, y) = inventory_origin_for_ui(ui, window, rows.len(), inv_width, inv_row_h);
    let snapshot_rows = rows
        .into_iter()
        .map(|(label, item, is_header, name_slot)| {
            let color = if is_header {
                header
            } else if item.is_some() {
                name_slot.unwrap_or(text)
            } else {
                dim
            };
            (label, color)
        })
        .collect();
    Some(InventorySnapshot { x, y, width: inv_width, row_height: inv_row_h, padding: INV_PADDING, rows: snapshot_rows })
}

fn stat_suffix(item: &sim_core::ItemView) -> String {
    let mut parts = Vec::new();
    if let Some((grade, _)) = &item.grade
        && grade != "Mortal"
    {
        parts.push(grade.clone());
    }
    if let Some(d) = item.damage {
        parts.push(format!("{}-{}", d.min, d.max));
    }
    if item.armor != 0 {
        parts.push(format!("+{} armor", item.armor));
    }
    if let Some((cur, max)) = item.durability {
        parts.push(if item.broken { "BROKEN".to_string() } else { format!("{cur}/{max}") });
    }
    if parts.is_empty() { String::new() } else { format!("  [{}]", parts.join(", ")) }
}

fn opinion_word(opinion: i32) -> &'static str {
    match opinion {
        o if o >= 60 => "devoted",
        o if o >= 25 => "warm",
        o if o > 0 => "friendly",
        0 => "indifferent",
        o if o > -25 => "wary",
        o if o > -60 => "hostile",
        _ => "hateful",
    }
}

fn relation_line(who: &str, view: &sim_core::social::RelationView) -> String {
    let mut line = format!("{who}: {} ({:+})", opinion_word(view.opinion), view.opinion);
    if !view.bonds.is_empty() {
        let bonds: Vec<&str> = view.bonds.iter().map(|b| b.label()).collect();
        line.push_str(&format!(" [{}]", bonds.join(", ")));
    }
    let reasons: Vec<String> = view.reasons.iter().take(3).map(|(r, w)| format!("{r} {w:+}")).collect();
    if !reasons.is_empty() {
        line.push_str(&format!(" - {}", reasons.join("; ")));
    }
    line
}

pub fn build_profile(
    game: &mut Game,
    sprites: &crate::sprites::SpriteIndexLibrary,
    target: Entity,
    active_tab: usize,
) -> Option<ProfileSnapshot> {
    use sim_core::components::PartCondition;
    use sim_core::knowledge::*;

    let profile = game.sim.profile(target)?;
    let roles = game.palette_roles();
    let text = roles.ui_text.0;
    let dim = roles.ui_text_dim.0;
    let highlight = roles.ui_highlight.0;
    let danger = roles.ui_danger.0;

    let portrait_rgba = crate::ui::profile_studio::render_entity_portrait_rgba_with(game, sprites, target);
    let portrait_size = if portrait_rgba.len() == 96 * 96 * 4 { 96 } else { 0 };

    let tab = active_tab.min(PROFILE_TABS.len() - 1);
    let known = if profile.is_player { KNOW_ALL } else { profile.knowledge_bits };
    let can_probe = !profile.is_player && (known & KNOW_ALL) != KNOW_ALL && profile.health.is_some();

    let mut title = capitalize(&profile.name);
    if profile.name != profile.species {
        title.push_str(&format!(", {}", profile.species));
    }
    if !profile.is_player {
        let count = count_known_sectors(known);
        title.push_str(&format!("  [Intel {count}/{TOTAL_KNOWLEDGE_SECTORS}]"));
    }

    let gauge = |lbl: &str, vtxt: String, cur: f32, max: f32, slot: u8| ProfileGauge {
        label: lbl.to_string(),
        value_text: vtxt,
        ratio: if max > 0.0 { (cur / max).clamp(0.0, 1.0) } else { 0.0 },
        slot,
    };

    let mut gauges: Vec<ProfileGauge> = Vec::new();
    let mut lines: Vec<(String, u8)> = Vec::new();

    match tab {
        0 => {
            if let Some((hp, max)) = profile.health {
                if (known & KNOW_REALM_HP) != 0 {
                    gauges.push(gauge("Health", format!("{hp}/{max}"), hp as f32, max as f32, if hp * 3 <= max { danger } else { highlight }));
                } else {
                    gauges.push(gauge("Health", "???".to_string(), 1.0, 1.0, dim));
                }
            }
            if let Some((qi, max_q)) = profile.qi
                && (known & KNOW_REALM_HP) != 0
            {
                gauges.push(gauge("Spiritual Qi", format!("{qi}/{max_q}"), qi as f32, max_q as f32, highlight));
            }
            if let Some((cur_p, req_p)) = profile.progress
                && (known & KNOW_REALM_HP) != 0
            {
                gauges.push(gauge("Stage Progress", format!("{cur_p}/{req_p}"), cur_p as f32, req_p as f32, text));
            }
            if let (Some(p), Some(span)) = (profile.persona, profile.lifespan) {
                let known_span = (known & KNOW_REALM_HP) != 0;
                gauges.push(if known_span {
                    gauge("Age / Lifespan", format!("{}/{span} yrs", p.age), p.age as f32, span as f32, text)
                } else {
                    gauge("Age / Lifespan", format!("{} / ??? yrs", p.age), 0.2, 1.0, dim)
                });
            }

            if let Some(p) = profile.persona {
                let span = if (known & KNOW_REALM_HP) != 0 {
                    profile.lifespan.map_or(String::new(), |l| format!(" (lifespan {l} yrs)"))
                } else {
                    " (lifespan ???)".to_string()
                };
                lines.push((format!("A {}-year-old {}{span}", p.age, p.sex.label()), text));
            }
            if !profile.traits.is_empty() {
                if (known & KNOW_TRAITS) != 0 {
                    let names: Vec<&str> = profile.traits.iter().map(|(n, _)| n.as_str()).collect();
                    lines.push((format!("Nature: {}", names.join(", ")), text));
                } else {
                    lines.push(("Nature: ??? (chat or probe to learn their temperament)".to_string(), dim));
                }
            }
            if (known & KNOW_ROOT_PHYSIQUE) != 0 {
                if !profile.physiques.is_empty() {
                    let names: Vec<&str> = profile.physiques.iter().map(|(n, _)| n.as_str()).collect();
                    lines.push((format!("Physique & bloodline: {}", names.join(", ")), highlight));
                }
                if let Some((root, percent)) = &profile.spirit_root {
                    lines.push((format!("Spirit root: {root} ({percent}% cultivation speed)"), text));
                }
            } else if profile.spirit_root.is_some() || !profile.physiques.is_empty() {
                lines.push(("Spirit root & physique: ??? (hidden behind spiritual fog)".to_string(), dim));
            }
            if (known & KNOW_REALM_HP) != 0 {
                if let Some(stage) = &profile.stage {
                    lines.push((format!("Cultivation: {stage}"), text));
                }
                if let Some(core) = &profile.golden_core {
                    lines.push((format!("Golden Core: {core}"), highlight));
                }
                if let Some(trib) = &profile.pending_tribulation {
                    lines.push((format!("Pending Tribulation: {trib}"), danger));
                }
                if let Some(mishap) = game.sim.world().get::<sim_core::components::QiMishap>(target)
                    && (mishap.reversed_turns > 0 || mishap.leaky_sword_turns > 0)
                {
                    let mut notes = Vec::new();
                    if mishap.reversed_turns > 0 {
                        notes.push(format!("Reversed Meridians ({}t)", mishap.reversed_turns));
                    }
                    if mishap.leaky_sword_turns > 0 {
                        notes.push(format!("Leaky Sword-Qi ({}t)", mishap.leaky_sword_turns));
                    }
                    lines.push((format!("Active Qi Mishap: {}", notes.join(", ")), danger));
                }
                if let Some((hp, max)) = profile.health {
                    let spd_val = profile.speed.unwrap_or(100);
    let spd_mult = spd_val as f32 / 100.0;
    lines.push((format!("Health: {hp}/{max}   Armor: {}   Speed: {spd_val} ({spd_mult:.2}x turns)", profile.armor), text));
                }
            } else {
                lines.push(("Cultivation & vitality: ??? (unfathomable aura, spar or Probe)".to_string(), dim));
            }
            if (known & KNOW_GEAR_WALLET) != 0 {
                lines.push((format!("Weapon: {}   Pouch: {}", profile.weapon.clone().unwrap_or_else(|| "bare hands".to_string()), profile.wallet_short), text));
            } else {
                lines.push(("Armed gear & pouch: ???".to_string(), dim));
            }
            if let Some(ps) = profile.persona_stats {
                if (known & KNOW_TRAITS) != 0 || profile.is_player {
                    lines.push((
                        format!(
                            "Visage: {}   Hygiene: {}/100 ({})",
                            sim_core::persona_stats::beauty_label(&ps, profile.face_veiled, profile.immortal_visage),
                            ps.hygiene,
                            sim_core::persona_stats::hygiene_label(ps.hygiene)
                        ),
                        if ps.beauty <= -60 && !profile.face_veiled && !profile.immortal_visage { danger } else { text },
                    ));
                    lines.push((
                        format!(
                            "Presence {}   Wit {}   Constitution {}   Willpower {}   Fortune {}",
                            ps.presence, ps.wit, ps.constitution, ps.willpower, ps.fortune
                        ),
                        text,
                    ));
                    lines.push((
                        format!(
                            "Sanity: {}/100 [{}]{}",
                            ps.sanity,
                            sim_core::persona_stats::sanity_label(ps.sanity),
                            if ps.sanity <= 35 { "  (+12..18% Mad Daoist Evasion)" } else { "" }
                        ),
                        if ps.sanity <= 35 { danger } else { text },
                    ));
                    if ps.sculpt_botches > 0 {
                        lines.push((format!("Bone-Sculpt Scars: {} botch(es)", ps.sculpt_botches), danger));
                    }
                } else {
                    lines.push(("Visage & Psyche: ??? (converse or Probe to read their bearing)".to_string(), dim));
                }
            }
            lines.push((format!("Allegiance: {}", profile.faction.replace('_', " ")), dim));
            let clan = game.sim.clan();
            if !clan.name.is_empty() && profile.is_player {
                lines.push((format!("Lineage: {} (Gen {})", clan.name, clan.generation), highlight));
            }
            if profile.companion {
                lines.push(("Travels with you.".to_string(), highlight));
            }
            if !profile.description.is_empty() {
                lines.push((profile.description.clone(), dim));
            }
        }
        1 => {
            if (known & KNOW_MERIDIANS_WOUNDS) == 0 {
                gauges.push(gauge("Meridian Flow", "???".to_string(), 0.5, 1.0, dim));
                lines.push(("Meridians & body integrity are veiled (spar, bond, or Probe with P).".to_string(), dim));
            } else {
                gauges.push(gauge(
                    "Qi Flow Capacity",
                    format!("{}%", profile.qi_capacity_pct),
                    profile.qi_capacity_pct as f32,
                    100.0,
                    if profile.qi_capacity_pct < 75 { danger } else { highlight },
                ));
                let (spd_d, acc_d) = profile.limb_penalties;
                if spd_d != 0 || acc_d != 0 {
                    lines.push((format!("Injury penalties: Speed {spd_d:+}   Accuracy {acc_d:+}"), danger));
                }
                if !profile.badges.is_empty() {
                    let badges: Vec<String> = profile.badges.iter().map(|b| format!("[{b}]")).collect();
                    lines.push((format!("Body marks & deviations: {}", badges.join(" ")), danger));
                }
                lines.push(("PAPER DOLL (External Limbs & Slots):".to_string(), highlight));
                if profile.external_parts.is_empty() {
                    lines.push(("  (no distinct physical limbs)".to_string(), dim));
                } else {
                    for (part, cond, eq) in &profile.external_parts {
                        let gear = eq.as_deref().unwrap_or("-");
                        let state = match cond {
                            PartCondition::Healthy => "ok",
                            PartCondition::Damaged => "CRIPPLED",
                            PartCondition::Severed => "SEVERED",
                            PartCondition::Blocked => "blocked",
                        };
                        let col = if matches!(cond, PartCondition::Damaged | PartCondition::Severed) { danger } else { text };
                        lines.push((format!("  {part:<14} [{state:<8}]  {gear}"), col));
                    }
                }
                lines.push((String::new(), text));
                lines.push(("INTERNAL MERIDIANS & DANTIAN:".to_string(), highlight));
                if profile.internal_parts.is_empty() {
                    lines.push(("  (no spiritual meridian network)".to_string(), dim));
                } else {
                    for (part, cond) in &profile.internal_parts {
                        let col = if *cond == PartCondition::Healthy { text } else { danger };
                        lines.push((format!("  {part:<26} [{}]", cond.label()), col));
                    }
                }
            }
        }
        2 => {
            if (known & KNOW_REALM_HP) == 0 {
                gauges.push(gauge("Cultivation", "???".to_string(), 0.5, 1.0, dim));
                lines.push(("Cultivation state, karma, and heart demons remain hidden.".to_string(), dim));
            } else {
                if let Some((cur_p, req_p)) = profile.progress {
                    gauges.push(gauge("Stage Progress", format!("{cur_p}/{req_p}"), cur_p as f32, req_p as f32, highlight));
                }
                gauges.push(gauge(
                    "Pill Toxicity",
                    format!("{}/100", profile.pill_toxicity),
                    profile.pill_toxicity as f32,
                    100.0,
                    if profile.pill_toxicity >= 50 { danger } else { text },
                ));
                gauges.push(gauge(
                    "Heart Demon",
                    format!("{}/100", profile.heart_demon),
                    profile.heart_demon as f32,
                    100.0,
                    if profile.heart_demon >= 25 { danger } else { text },
                ));
                let karma_norm = ((profile.karma.clamp(-100, 100) + 100) as f32) / 200.0;
                gauges.push(ProfileGauge {
                    label: "Karma Alignment".to_string(),
                    value_text: format!("{:+} ({})", profile.karma, if profile.karma >= 15 { "Virtuous" } else if profile.karma <= -15 { "Demonic" } else { "Balanced" }),
                    ratio: karma_norm,
                    slot: if profile.karma < -15 { danger } else { highlight },
                });
                if let Some(stage) = &profile.stage {
                    lines.push((format!("Qi Path Realm: {stage}"), highlight));
                }
                if let Some(core) = &profile.golden_core {
                    lines.push((format!("Golden Core: {core}"), highlight));
                }
                if let Some(trib) = &profile.pending_tribulation {
                    lines.push((format!("Pending Tribulation: {trib}"), danger));
                }
                if let Some(mishap) = game.sim.world().get::<sim_core::components::QiMishap>(target)
                    && (mishap.reversed_turns > 0 || mishap.leaky_sword_turns > 0)
                {
                    let mut notes = Vec::new();
                    if mishap.reversed_turns > 0 {
                        notes.push(format!("Reversed Meridians ({}t)", mishap.reversed_turns));
                    }
                    if mishap.leaky_sword_turns > 0 {
                        notes.push(format!("Leaky Sword-Qi ({}t)", mishap.leaky_sword_turns));
                    }
                    lines.push((format!("Active Qi Mishap: {}", notes.join(", ")), danger));
                }
                if let Some((m_name, elem)) = &profile.method {
                    lines.push((format!("Cultivation Method: {m_name} ({elem})"), text));
                }
                if let Some((body_st, soul_st)) = &profile.three_paths {
                    lines.push((format!("Three Paths: Body [{body_st}]   Soul [{soul_st}]"), text));
                }
                if profile.is_player {
                    let pol = game.sim.sect_politics();
                    if pol.precepts_active && !pol.mad_monk_asura {
                        lines.push((
                            format!(
                                "Monastic Precepts: Pure (Violations {}/3 · +25% Golden Arhat Armor, -50% Heart Demon)",
                                pol.precept_violations
                            ),
                            highlight,
                        ));
                    } else if pol.mad_monk_asura {
                        lines.push((
                            "Fallen Path: Mad Asura Monk (Po Jie, +35% Melee & 0-Qi Fist Power)".to_string(),
                            danger,
                        ));
                    }
                    if pol.beggar_knots > 0 {
                        lines.push((
                            format!("Gaibang Rank: {}-Knot Hemp Pouch (Crowd Eavesdropping Active)", pol.beggar_knots),
                            highlight,
                        ));
                    }
                    if pol.infiltrated_evil_heart {
                        lines.push((
                            "Orthodox Cover: Jasper Heart-Mirror Deceived [Covert Infiltrator]".to_string(),
                            danger,
                        ));
                    }
                }
                if (known & KNOW_ROOT_PHYSIQUE) != 0 {
                    if let Some((root, pct)) = &profile.spirit_root {
                        lines.push((format!("Spirit Root: {root} ({pct}% cultivation speed)"), text));
                    }
                    for (pname, pdesc) in &profile.physiques {
                        lines.push((format!("Physique: {pname}, {pdesc}"), highlight));
                    }
                }
                lines.push((format!("Pill Toxicity: {} (>=50 dulls healing/qi pills)", profile.pill_toxicity), if profile.pill_toxicity >= 50 { danger } else { dim }));
                lines.push((format!("Heart Demon: {}   Spiritual Karma: {:+}", profile.heart_demon, profile.karma), if profile.heart_demon >= 25 { danger } else { text }));
                if !profile.active_oaths.is_empty() {
                    lines.push(("Bound Heart-Demon Oaths:".to_string(), highlight));
                    for oath in &profile.active_oaths {
                        lines.push((format!("  * {oath}"), danger));
                    }
                }
            }
        }
        3 => {
            if (known & KNOW_SKILLS_ARTS) == 0 {
                lines.push(("Learned proficiencies, Daos, and techniques are hidden (spar, train, or Probe).".to_string(), dim));
            } else {
                for (dao_name, pts) in &profile.daos {
                    let lv = (*pts / 25).min(10);
                    gauges.push(gauge(&format!("Dao: {dao_name}"), format!("{pts} pts (+{}%)", lv * 3), (*pts % 100) as f32, 100.0, highlight));
                }
                for (tname, texp, tnext, mlabel) in &profile.technique_bars {
                    gauges.push(gauge(
                        &format!("Art: {tname}"),
                        format!("{mlabel} ({texp}/{tnext})"),
                        *texp as f32,
                        (*tnext).max(1) as f32,
                        highlight,
                    ));
                }
                for (sname, lv, xp, next_xp, _) in &profile.skills {
                    let m_tag = sim_core::skills::skill_milestone_tag(*lv)
                        .map_or(String::new(), |t| format!(" [{t}]"));
                    gauges.push(gauge(
                        sname,
                        format!("Lv {lv}/{}{m_tag} ({xp}/{next_xp})", sim_core::skills::MAX_SKILL_LEVEL),
                        *xp as f32,
                        (*next_xp).max(1) as f32,
                        if *lv >= 100 { highlight } else { text },
                    ));
                }
                if profile.is_player
                    && let Some(ls) = game.sim.world().get::<sim_core::skills::LearnedSkills>(target)
                {
                    let rate_pct = sim_core::skills::skill_xp_multiplier_pct(
                        game.sim.world(),
                        target,
                        sim_core::skills::SkillId::QiControl,
                    );
                    let saints: Vec<&str> = ls.saint_milestones.iter().map(|s| s.name()).collect();
                    lines.push((
                        format!(
                            "Skill XP Rate: {rate_pct}% (Cap Lv.{})  |  2× Inspiration: {} XP  |  Tea/Incense: {}t",
                            sim_core::skills::MAX_SKILL_LEVEL, ls.inspiration_xp, ls.tea_incense_xp_turns
                        ),
                        highlight,
                    ));
                    if !saints.is_empty() {
                        lines.push((format!("Dao Saint Titles: {}", saints.join(", ")), highlight));
                    }
                    lines.push((String::new(), text));
                }
                lines.push(("SKILLS:".to_string(), highlight));
                if profile.skills.is_empty() {
                    lines.push((format!("  None awakened yet, {} hidden skills awaken naturally through repeated practice!", profile.unawakened_skills), dim));
                } else {
                    for (sname, lv, xp, next_xp, desc) in &profile.skills {
                        let m_tag = sim_core::skills::skill_milestone_tag(*lv)
                            .map_or(String::new(), |t| format!(" [{t}]"));
                        lines.push((format!("  {sname} Lv {lv}/{}{m_tag} ({xp}/{next_xp} xp), {desc}", sim_core::skills::MAX_SKILL_LEVEL), text));
                    }
                    if profile.unawakened_skills > 0 {
                        lines.push((format!("  ({} dormant skills still undiscovered through practice)", profile.unawakened_skills), dim));
                    }
                }
                lines.push((String::new(), text));
                lines.push(("KNOWN CULTIVATION TECHNIQUES:".to_string(), highlight));
                if profile.techniques.is_empty() {
                    lines.push(("  (none)".to_string(), dim));
                } else {
                    for (tname, qcost, note) in &profile.techniques {
                        lines.push((format!("  {tname} ({qcost} qi), {note}"), text));
                    }
                }
                if profile.is_player {
                    lines.push((String::new(), text));
                    lines.push(("ORIGINAL DAO ARTS & SCRIPTURES:".to_string(), highlight));
                    let custom = game.sim.custom_arts_view();
                    if custom.is_empty() {
                        lines.push(("  (none founded yet, open Cultivate [v] at Foundation+)".to_string(), dim));
                    } else {
                        for art in &custom {
                            lines.push((format!("  {} [{}], {}", art.name, art.kind_label, art.summary), text));
                            if !art.flaws.is_empty() {
                                lines.push((format!("    Flaws: {}", art.flaws.join(", ")), danger));
                            }
                        }
                    }
                }
            }
        }
        4 => {
            if (known & KNOW_GEAR_WALLET) == 0 {
                lines.push(("Carried relics, packs, and spirit-stone pouch are masked.".to_string(), dim));
            } else {
                if let Some((w, cap)) = profile.carry_load {
                    gauges.push(gauge("Carry Load", format!("{w:.1}/{cap:.1}"), w, cap.max(1.0), if w > cap { danger } else { highlight }));
                }
                lines.push((format!("Currency Pouch (0.0 wt): {}", profile.wallet_short), highlight));
                if profile.wallet_detail.is_empty() {
                    lines.push(("  (no coins or stones stored)".to_string(), dim));
                } else {
                    for (cname, cnt) in &profile.wallet_detail {
                        lines.push((format!("  {cnt}x {cname}"), text));
                    }
                }
                lines.push((String::new(), text));
                lines.push((format!("Primary Weapon: {}", profile.weapon.clone().unwrap_or_else(|| "bare hands".to_string())), text));
                lines.push((format!("Total Armor: {}", profile.armor), text));
                if !profile.carried_items.is_empty() {
                    lines.push((String::new(), text));
                    lines.push(("Carried Inventory:".to_string(), highlight));
                    for item_s in &profile.carried_items {
                        lines.push((format!("  - {item_s}"), text));
                    }
                }
            }
        }
        _ => {
            if let Some(view) = &profile.toward_player {
                let op_norm = ((view.opinion.clamp(-100, 100) + 100) as f32) / 200.0;
                gauges.push(ProfileGauge {
                    label: "Attitude Toward You".to_string(),
                    value_text: format!("{:+} ({})", view.opinion, opinion_word(view.opinion)),
                    ratio: op_norm,
                    slot: if view.opinion < 0 { danger } else { highlight },
                });
                lines.push((relation_line("Feels toward you", view), highlight));
            } else if !profile.is_player {
                lines.push(("Has no history with you.".to_string(), dim));
            }
            if let Some(needed) = profile.recruit_threshold {
                let now = profile.toward_player.as_ref().map_or(0, |v| v.opinion);
                let line = if now >= needed {
                    "Would travel with you if asked.".to_string()
                } else {
                    format!("Would travel with you at opinion {needed:+} (now {now:+}).")
                };
                lines.push((line, dim));
            }
            if let Some(view) = &profile.from_player {
                lines.push((relation_line("You feel", view), highlight));
            }
            let clan = game.sim.clan();
            if !clan.name.is_empty() && profile.is_player {
                lines.push((format!("Clan Lineage: {} (Generation {}, Rep {})", clan.name, clan.generation, clan.reputation), highlight));
            }
            if !profile.reputation.is_empty() {
                let standing: Vec<String> = profile
                    .reputation
                    .iter()
                    .filter(|(_, v)| *v != 0)
                    .map(|(f, v)| format!("{} {:+}", f.replace('_', " "), v))
                    .collect();
                if !standing.is_empty() {
                    lines.push((format!("Faction Standing: {}", standing.join(", ")), highlight));
                }
            }
            if !profile.personal_disciples.is_empty() || profile.is_player {
                lines.push((
                    format!(
                        "Personal Inner Disciples ({}/{}):",
                        profile.personal_disciples.len(),
                        sim_core::oaths::MAX_PERSONAL_DISCIPLES
                    ),
                    highlight,
                ));
                if profile.personal_disciples.is_empty() {
                    lines.push(("  (none, mentor up to 3 disciples via Propose Bond)".to_string(), dim));
                } else {
                    for (dname, dstage) in &profile.personal_disciples {
                        lines.push((format!("  * {dname} ({dstage})"), text));
                    }
                }
            }
            if !profile.active_oaths.is_empty() {
                lines.push(("Heart-Demon Oaths:".to_string(), highlight));
                for oath in &profile.active_oaths {
                    lines.push((format!("  * {oath}"), danger));
                }
            }
            if let Some((obs, conc, slipped, res, keepsakes)) = &profile.obsession_view {
                gauges.push(ProfileGauge {
                    label: "Obsessive Fixation".to_string(),
                    value_text: format!("{obs}/100 (conceal {conc})"),
                    ratio: *obs as f32 / 100.0,
                    slot: if *slipped { danger } else { highlight },
                });
                let state = res.as_deref().unwrap_or(if *slipped { "Unmasked!" } else { "Veiled" });
                lines.push((format!("Obsessive Devotion: {obs}/100 [{state}]"), danger));
                if !keepsakes.is_empty() {
                    lines.push((format!("Pilfered keepsakes: {}", keepsakes.join(", ")), danger));
                }
            } else if !profile.is_player && (known & sim_core::knowledge::KNOW_INNER_HEART) == 0 {
                lines.push(("Hidden motives & true temperament: ??? (pierce veil with Probe or Spirit Tablet)".to_string(), dim));
            }
            if (known & KNOW_RELATIONS) == 0 && !profile.is_player {
                lines.push(("Third-party ties & faction secrets: ??? (earn trust or Probe)".to_string(), dim));
            } else if !profile.relations.is_empty() {
                lines.push((if profile.is_player { "Your history:" } else { "Their history:" }.to_string(), highlight));
                for (name, view) in &profile.relations {
                    lines.push((format!("  {}", relation_line(name, view)), text));
                }
            }
        }
    }

    if can_probe {
        lines.push((String::new(), text));
        lines.push(("Tip: Press (P) or click 'Probe Aura' to penetrate remaining ??? with Divine Sense.".to_string(), dim));
    }

    Some(ProfileSnapshot {
        title,
        portrait_size,
        portrait_rgba,
        tabs: PROFILE_TABS.iter().map(|s| s.to_string()).collect(),
        active_tab: tab,
        can_probe,
        gauges,
        lines,
        footer: HELP_PROFILE.to_string(),
    })
}

pub fn build_end_screen(game: &mut Game, ui: &UiState) -> Option<EndScreenSnapshot> {
    let dead = game.outcome == AdvanceOutcome::PlayerDead;
    let victory = game.sim.realm_cleared() && !ui.victory_dismissed && !dead;
    if !(dead || victory) {
        return None;
    }
    let roles = game.palette_roles();
    let views = game.sim.entity_views();
    let player = views.iter().find(|v| v.is_player).cloned();
    let stats = game.sim.run_stats();
    let stage = player.as_ref().and_then(|p| game.sim.cultivation(p.entity)).map(|c| c.stage_label).unwrap_or_default();
    let name = player.as_ref().map(|p| p.name.clone()).unwrap_or_default();
    let (title, title_slot, footer) = if dead {
        let footer = if game.permadeath {
            "Permadeath: this life is over.     F5 or click: new world"
        } else {
            "F3: load your last save     F5: new world     click: menu"
        };
        ("YOU HAVE DIED".to_string(), roles.ui_danger.0, footer.to_string())
    } else {
        (
            "SECRET REALM CONQUERED".to_string(),
            roles.ui_highlight.0,
            "Press any key or click to keep exploring     F5: new world".to_string(),
        )
    };
    let lines = vec![
        format!("{name}, {stage}"),
        format!("{} - {}", game.sim.zone_name(), game.sim.biome().name),
        format!("Deepest floor: {} of {}", stats.deepest_floor + 1, game.sim.floor_count()),
        format!("Turns survived: {}     Foes slain: {}", game.sim.time().ticks, stats.kills),
    ];
    Some(EndScreenSnapshot { title, title_slot, lines, footer })
}


