//! Phase 5 (`v0.5.30`): Split-Pane Graphical Character Status & Lineage Profile Studio (`f`).
//!
//! Replaces the plain-text `profile_panel` with a structured JSON view supporting:
//! - Persistent Hero Column (3-state identity portrait, vitals, aura stance, combat chips, badges)
//! - Tab 0: Overview & 5-Stat Persona, Spirit Root, Innate Physiques, Traits & Origin
//! - Tab 1: Body Paper-Doll with direct **Unequip** & inline **Gear Swap** (`[±ATK / ±DEF / Δwt]`) + 14 Meridians
//! - Tab 2: Three Paths (Qi / Body / Soul), bipolar Karma (`-100..+100`), Toxicity, Heart Demon & Oaths
//! - Tab 3: Category-filtered Skills (`Lv X/100`), XP Rate/Inspiration, Techniques, Daos & Custom Arts
//! - Tab 4: Currency Pouch, Spatial Rings & Auto-Sort Containers, Stacked Pack Preview
//! - Tab 5: Attitude / Obsession, Clan Lineage, Personal Disciples, `-100..+100` Faction Standing & History

use crate::game::Game;
use crate::input::Frontend;
use crate::sprites::SpriteIndexLibrary;
use crate::ui::InputMode;
use serde_json::{Value, json};
use sim_core::components::{
    Body, CorpsePuppet, CreatureKind, Dead, HarvestableNode, HostileAi, InnatePhysiques,
    ItemInstance, ItemKind, Mutations, PartCondition, PlacedFurniture, QiMishap, StableId,
};
use sim_core::items::{display_name, effective_armor, effective_damage, item_def};
use sim_core::knowledge::{
    KNOW_ALL, KNOW_GEAR_WALLET, KNOW_MERIDIANS_WOUNDS, KNOW_REALM_HP,
    KNOW_RELATIONS, KNOW_ROOT_PHYSIQUE, KNOW_SKILLS_ARTS, KNOW_TRAITS, TOTAL_KNOWLEDGE_SECTORS,
    count_known_sectors,
};
use sim_core::skills::{LearnedSkills, MAX_SKILL_LEVEL, SkillId, skill_milestone_tag, skill_xp_multiplier_pct};
use sim_core::storage_stacking::spatial_ring_bonus;
use sim_core::{Action, Entity};

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn opinion_word(opinion: i32) -> &'static str {
    match opinion {
        o if o >= 60 => "Devoted",
        o if o >= 25 => "Warm",
        o if o > 0 => "Friendly",
        0 => "Indifferent",
        o if o > -25 => "Wary",
        o if o > -60 => "Hostile",
        _ => "Hateful",
    }
}

fn item_sprite_and_tags(fe: &Frontend, e: Entity) -> (String, String) {
    let world = fe.game.sim.world();
    let Some(kind) = world.get::<ItemKind>(e).map(|k| k.0.as_str()) else {
        return (String::new(), String::new());
    };
    let sprite_key = world
        .resource::<sim_core::content::ContentRegistry>()
        .items
        .get(kind)
        .and_then(|d| d.sprite.as_deref())
        .unwrap_or(kind)
        .to_string();
    let mut tags = Vec::new();
    if let Some(mat_id) = world.get::<ItemInstance>(e).and_then(|i| i.material_id.as_deref())
        && let Some(mat) = world.resource::<sim_core::content::ContentRegistry>().materials.get(mat_id)
        && let Some(mr) = mat.mat_ramp
    {
        tags.push(format!("mat_ramp_{mr}"));
    }
    (sprite_key, tags.join(","))
}

fn item_stats_text(sim: &sim_core::Simulation, e: Entity, actor: Entity) -> String {
    let world = sim.world();
    let mut parts = Vec::new();
    if let Some(d) = effective_damage(world, e, Some(actor)) {
        parts.push(format!("ATK {}-{}", d.min, d.max));
    }
    let def = effective_armor(world, e, Some(actor));
    if def != 0 {
        parts.push(format!("DEF +{def}"));
    }
    if let Some(id) = item_def(world, e) {
        if id.carry_bonus > 0.0 {
            parts.push(format!("+{:.0} cap", id.carry_bonus));
        }
        parts.push(format!("{:.1} wt", id.weight));
    }
    if let Some(inst) = world.get::<ItemInstance>(e) {
        if !inst.quality.is_empty() && inst.quality != "standard" && inst.quality != "common" {
            parts.push(capitalize(&inst.quality));
        }
        if inst.refinement > 0 {
            parts.push(format!("+{}", inst.refinement));
        }
        if let Some(dur) = inst.durability {
            if dur.current == 0 {
                parts.push("BROKEN".to_string());
            } else {
                parts.push(format!("{}/{}", dur.current, dur.max));
            }
        }
    }
    let gear_mods = sim_core::gear::item_passive_summary(world, e, Some(actor));
    if !gear_mods.is_empty() {
        parts.push(gear_mods);
    }
    if item_def(world, e).is_some_and(|d| d.unique_relic) {
        parts.push("Unique".to_string());
    }
    if let Some((sname, scnt, _)) = sim_core::gear::item_set_info(world, e, actor) {
        parts.push(format!("Set: {sname} ({scnt}/4)"));
    }
    parts.join(" · ")
}

fn skill_category_key(cat_label: &str) -> &'static str {
    let low = cat_label.to_ascii_lowercase();
    if low.contains("martial") {
        "martial"
    } else if low.contains("footwork") {
        "footwork"
    } else if low.contains("cultivation") {
        "cultivation"
    } else if low.contains("craft") {
        "crafts"
    } else {
        "other"
    }
}

/// Render a 96x96 RGBA portrait for any entity.
/// Preserves the 24-layer humanoid 3-state identity portrait when present, and otherwise
/// synthesizes a framed pixel-art portrait card from the entity's sprite (beast, monster,
/// automaton, puppet, furniture, harvest node, or item).
pub fn render_entity_portrait_rgba_with(
    game: &Game,
    sprites: &SpriteIndexLibrary,
    target: Entity,
) -> Vec<u8> {
    if let Some(style) = game.sim.content().portrait_style.as_ref()
        && let Some((_, img)) = game.sim.portrait_image_viewed(target)
    {
        return img.to_rgba(&style.palette);
    }

    const SZ: usize = 96;
    let world = game.sim.world();
    let reg = game.sim.content();

    let is_hostile = world.get::<HostileAi>(target).is_some()
        || world.get::<sim_core::dungeon::RealmGuardian>(target).is_some()
        || world.get::<sim_core::nemesis::NemesisMark>(target).is_some();
    let is_creature = world.get::<CreatureKind>(target).is_some();
    let is_undead = world.get::<CorpsePuppet>(target).is_some()
        || world.get::<Dead>(target).is_some()
        || world
            .get::<CreatureKind>(target)
            .and_then(|ck| reg.creatures.get(&ck.0))
            .is_some_and(|def| {
                def.tags
                    .iter()
                    .any(|t| matches!(t.as_str(), "undead" | "spirit" | "ghost"))
            });

    let (bg_edge, bg_core, border_col): ([u8; 3], [u8; 3], [u8; 3]) = if is_hostile {
        ([0x13, 0x0b, 0x10], [0x2a, 0x14, 0x1d], [0xa0, 0x52, 0x52])
    } else if is_undead {
        ([0x0c, 0x0e, 0x1a], [0x1b, 0x20, 0x38], [0x72, 0x7e, 0xb0])
    } else {
        ([0x0b, 0x13, 0x18], [0x17, 0x28, 0x30], [0x52, 0x90, 0x88])
    };
    let corner_col: [u8; 3] = [0xc8, 0xa6, 0x5a];

    let mut rgba = vec![0u8; SZ * SZ * 4];
    for y in 0..SZ {
        let dy = (y as f32 - 46.0) / 48.0;
        for x in 0..SZ {
            let dx = (x as f32 - 48.0) / 48.0;
            let dist = (dx * dx + dy * dy).sqrt().clamp(0.0, 1.0);
            let t = 1.0 - dist;
            let idx = (y * SZ + x) * 4;
            rgba[idx] = (bg_edge[0] as f32 + (bg_core[0] as f32 - bg_edge[0] as f32) * t) as u8;
            rgba[idx + 1] = (bg_edge[1] as f32 + (bg_core[1] as f32 - bg_edge[1] as f32) * t) as u8;
            rgba[idx + 2] = (bg_edge[2] as f32 + (bg_core[2] as f32 - bg_edge[2] as f32) * t) as u8;
            rgba[idx + 3] = 255;
        }
    }

    // 1px inner border at inset 2..94 + silk-gold corner ticks.
    for i in 2..94 {
        for &(bx, by) in &[(i, 2), (i, 93), (2, i), (93, i)] {
            let idx = (by * SZ + bx) * 4;
            rgba[idx] = border_col[0];
            rgba[idx + 1] = border_col[1];
            rgba[idx + 2] = border_col[2];
        }
    }
    for d in 2..8 {
        for &(cx, cy) in &[
            (d, 2),
            (2, d),
            (93 - (d - 2), 2),
            (93, d),
            (d, 93),
            (2, 93 - (d - 2)),
            (93 - (d - 2), 93),
            (93, 93 - (d - 2)),
        ] {
            let idx = (cy * SZ + cx) * 4;
            rgba[idx] = corner_col[0];
            rgba[idx + 1] = corner_col[1];
            rgba[idx + 2] = corner_col[2];
        }
    }

    // Grounded soft shadow ellipse for creatures.
    if is_creature {
        for y in 72..=84 {
            let dy = (y as f32 - 78.0) / 5.0;
            for x in 24..=72 {
                let dx = (x as f32 - 48.0) / 22.0;
                let r2 = dx * dx + dy * dy;
                if r2 < 1.0 {
                    let a = (1.0 - r2) * 0.48;
                    let idx = (y * SZ + x) * 4;
                    rgba[idx] = (rgba[idx] as f32 * (1.0 - a)) as u8;
                    rgba[idx + 1] = (rgba[idx + 1] as f32 * (1.0 - a)) as u8;
                    rgba[idx + 2] = (rgba[idx + 2] as f32 * (1.0 - a)) as u8;
                }
            }
        }
    }

    // Resolve sprite key & dynamic tags.
    let (sprite_key, sprite_tags): (String, Vec<String>) = if let Some(ck) = world.get::<CreatureKind>(target) {
        let sk = reg
            .creatures
            .get(&ck.0)
            .and_then(|d| d.sprite.clone())
            .unwrap_or_else(|| ck.0.clone());
        let mut tags: Vec<String> = world
            .get::<Mutations>(target)
            .map(|m| {
                m.0.iter()
                    .filter_map(|id| reg.mutations.get(id).and_then(|d| d.sprite_tag.clone()))
                    .collect()
            })
            .unwrap_or_default();
        if let Some(phys) = world.get::<InnatePhysiques>(target) {
            tags.extend(
                phys.0
                    .iter()
                    .filter_map(|id| reg.physiques.get(id).and_then(|d| d.sprite_tag.clone())),
            );
        }
        if world.get::<CorpsePuppet>(target).is_some() {
            tags.push("withered_tint".to_string());
            tags.push("eye_tint".to_string());
        }
        (sk, tags)
    } else if let Some(pf) = world.get::<PlacedFurniture>(target) {
        let sk = reg
            .furniture
            .get(&pf.def_id)
            .map(|d| d.sprite.clone())
            .unwrap_or_else(|| pf.def_id.clone());
        (sk, sim_core::furniture::sprite_tags_for_furniture(reg, pf))
    } else if let Some(hn) = world.get::<HarvestableNode>(target) {
        (hn.node_kind.clone(), sim_core::furniture::sprite_tags_for_harvest_node(reg, hn))
    } else if let Some(ik) = world.get::<ItemKind>(target) {
        let sk = reg
            .items
            .get(&ik.0)
            .and_then(|d| d.sprite.clone())
            .unwrap_or_else(|| ik.0.clone());
        let inst = world.get::<ItemInstance>(target);
        (sk, sim_core::furniture::sprite_tags_for_material_item(reg, inst, &ik.0))
    } else {
        (String::new(), Vec::new())
    };

    let pal = game.palette_colors();
    let is_silhouette = game.sim.portrait_identity_state(target)
        == sim_core::portrait::PortraitIdentityState::UnknownSilhouette;

    if !sprite_key.is_empty()
        && let Some((sw, sh, idx_rgba)) = sprites.index_rgba(&sprite_key, &sprite_tags)
    {
        let sw_u = sw as usize;
        let sh_u = sh as usize;
        let mut min_x = sw_u;
        let mut min_y = sh_u;
        let mut max_x = 0usize;
        let mut max_y = 0usize;
        for sy in 0..sh_u {
            for sx in 0..sw_u {
                if idx_rgba[(sy * sw_u + sx) * 4 + 3] > 0 {
                    min_x = min_x.min(sx);
                    min_y = min_y.min(sy);
                    max_x = max_x.max(sx);
                    max_y = max_y.max(sy);
                }
            }
        }
        if min_x <= max_x && min_y <= max_y {
            let bw = max_x - min_x + 1;
            let bh = max_y - min_y + 1;
            let scale = (68 / bw.max(bh).max(1)).clamp(1, 4);
            let dst_x0 = (SZ.saturating_sub(bw * scale)) / 2;
            let dst_y0 = if is_creature {
                77usize.saturating_sub(bh * scale).max(6)
            } else {
                (SZ.saturating_sub(bh * scale)) / 2
            };
            let is_opaque = |sx: isize, sy: isize| -> bool {
                if sx < 0 || sy < 0 || sx >= sw_u as isize || sy >= sh_u as isize {
                    return false;
                }
                idx_rgba[(sy as usize * sw_u + sx as usize) * 4 + 3] > 0
            };
            for by in 0..bh {
                for bx in 0..bw {
                    let sx = min_x + bx;
                    let sy = min_y + by;
                    let sidx = (sy * sw_u + sx) * 4;
                    let sa = idx_rgba[sidx + 3];
                    if sa == 0 {
                        continue;
                    }
                    let (cr, cg, cb) = if is_silhouette {
                        let edge = !is_opaque(sx as isize - 1, sy as isize)
                            || !is_opaque(sx as isize + 1, sy as isize)
                            || !is_opaque(sx as isize, sy as isize - 1)
                            || !is_opaque(sx as isize, sy as isize + 1);
                        if edge { (0x64, 0x78, 0x8c) } else { (0x18, 0x20, 0x2c) }
                    } else {
                        let slot = (idx_rgba[sidx] as usize).min(pal.len().saturating_sub(1));
                        let c = pal.get(slot).copied().unwrap_or(sim_core::content::Rgb8 {
                            r: 220,
                            g: 220,
                            b: 220,
                        });
                        (c.r, c.g, c.b)
                    };
                    for oy in 0..scale {
                        let py = dst_y0 + by * scale + oy;
                        if py >= SZ - 3 {
                            continue;
                        }
                        for ox in 0..scale {
                            let px = dst_x0 + bx * scale + ox;
                            if !(3..SZ - 3).contains(&px) {
                                continue;
                            }
                            let didx = (py * SZ + px) * 4;
                            rgba[didx] = cr;
                            rgba[didx + 1] = cg;
                            rgba[didx + 2] = cb;
                            rgba[didx + 3] = 255;
                        }
                    }
                }
            }
            return rgba;
        }
    }

    // Fallback centered diamond Dao emblem if no sprite exists.
    for y in 26..=66 {
        let dy = (y as i32 - 46).abs();
        for x in 28..=68 {
            let dx = (x as i32 - 48).abs();
            let manh = dx + dy;
            if (14..=18).contains(&manh) || manh <= 5 {
                let col = if manh <= 5 { corner_col } else { border_col };
                let idx = (y * SZ + x) * 4;
                rgba[idx] = col[0];
                rgba[idx + 1] = col[1];
                rgba[idx + 2] = col[2];
            }
        }
    }
    rgba
}

impl Frontend {
    /// Render a 96x96 RGBA portrait for any entity (humanoid 24-layer portrait or framed sprite card).
    pub fn render_entity_portrait_rgba(&self, target: Entity) -> Vec<u8> {
        render_entity_portrait_rgba_with(&self.game, &self.sprites, target)
    }

    /// Currently open `InputMode::Profile(entity)` entity if still alive.
    pub fn active_profile_target(&self) -> Option<Entity> {
        let InputMode::Profile(e) = self.ui.mode else {
            return None;
        };
        self.game.sim.world().get_entity(e).ok().map(|_| e)
    }

    /// 96x96 RGBA portrait bytes for the currently inspected profile target using
    /// Phase 5's 3-State Identity Engine, falling back to a framed sprite portrait card
    /// for beasts, monsters, automatons, puppets, items, and props.
    pub fn character_profile_portrait_rgba(&mut self) -> Vec<u8> {
        let Some(target) = self.active_profile_target() else {
            return Vec::new();
        };
        self.render_entity_portrait_rgba(target)
    }

    /// Full split-pane JSON snapshot for `CharacterProfileUI` (`Status [f]`).
    pub fn character_profile_studio_json(&mut self, skill_filter: &str, swap_slot_idx: i32) -> String {
        let Some(target) = self.active_profile_target() else {
            return json!({ "active": false }).to_string();
        };
        let Some(profile) = self.game.sim.profile(target) else {
            return json!({ "active": false }).to_string();
        };

        let id_state = self.game.sim.portrait_identity_state(target);
        let target_sid = profile.id.0;
        let is_player = profile.is_player;
        let known = if is_player { KNOW_ALL } else { profile.knowledge_bits };
        let can_probe = !is_player && (known & KNOW_ALL) != KNOW_ALL && profile.health.is_some();
        let near_vanity_mirror = is_player && self.game.sim.can_use_vanity_mirror();

        let display_name_str = match id_state {
            sim_core::portrait::PortraitIdentityState::UnknownSilhouette if !is_player => {
                "Unknown Cultivator (???)".to_string()
            }
            sim_core::portrait::PortraitIdentityState::MaskedFigure if !is_player => {
                format!("Masked Figure ({})", profile.species)
            }
            _ => capitalize(&profile.name),
        };

        if is_player {
            sim_core::titles_epithets::sync_player_official_titles(self.game.sim.world_mut());
        }
        let (official_title, street_epithet) = sim_core::titles_epithets::display_title_and_epithet(
            self.game.sim.world(),
            target,
        );
        let epithet = if !is_player && id_state == sim_core::portrait::PortraitIdentityState::UnknownSilhouette {
            String::new()
        } else if let Some(se) = street_epithet.clone() {
            se
        } else if is_player {
            self.game.sim.tianji().player_epithet.clone().unwrap_or_default()
        } else {
            self.game
                .sim
                .nemesis_of(target)
                .map(|r| r.epithet.clone())
                .unwrap_or_default()
        };
        let official_title_text = if !is_player && id_state == sim_core::portrait::PortraitIdentityState::UnknownSilhouette {
            String::new()
        } else {
            official_title.unwrap_or_default()
        };
        let titles_ledger = {
            let et = self
                .game
                .sim
                .world()
                .get::<sim_core::titles_epithets::EarnedTitles>(target)
                .cloned()
                .unwrap_or_default();
            let mask_on = is_player && self.game.sim.tianji().mask_active;
            let spin_cost = sim_core::titles_epithets::spin_legend_cost_copper(self.game.sim.world());
            let official_list: Vec<Value> = et
                .official_titles
                .iter()
                .map(|t| {
                    json!({
                        "id": t.id,
                        "label": t.label,
                        "source": t.source,
                        "active": et.active_official.as_deref() == Some(t.id.as_str()),
                    })
                })
                .collect();
            let epi_src = if mask_on { &et.masked_epithets } else { &et.true_epithets };
            let epi_active = if mask_on {
                et.active_masked_epithet.as_deref()
            } else {
                et.active_true_epithet.as_deref()
            };
            let epithets_list: Vec<Value> = epi_src
                .iter()
                .map(|e| {
                    json!({
                        "id": e.id,
                        "label": e.label,
                        "reason": e.reason,
                        "sticky": e.sticky,
                        "prestige": e.prestige,
                        "modifiers": e.modifiers.summary(),
                        "active": epi_active == Some(e.id.as_str()),
                    })
                })
                .collect();
            let mod_summary = sim_core::titles_epithets::active_epithet_modifiers(self.game.sim.world(), target).summary();
            json!({
                "masked_view": mask_on,
                "active_official": et.active_official,
                "active_official_label": official_title_text,
                "active_epithet": epi_active,
                "active_epithet_label": epithet,
                "active_modifiers": mod_summary,
                "spin_cost": spin_cost,
                "officials": official_list,
                "epithets": epithets_list,
            })
        };

        let realm_badge = if (known & KNOW_REALM_HP) != 0 {
            profile.stage.clone().unwrap_or_else(|| "Mortal".to_string())
        } else {
            "??? Realm".to_string()
        };

        let age_sex_lifespan = profile.persona.map_or_else(String::new, |p| {
            let span = if (known & KNOW_REALM_HP) != 0 {
                profile.lifespan.map_or_else(String::new, |l| format!("/{l}"))
            } else {
                "/???".to_string()
            };
            format!("{} · Age {}{} yrs", p.sex.label(), p.age, span)
        });

        let clan = self.game.sim.clan().clone();
        let clan_line = if is_player && !clan.name.is_empty() {
            format!("{} (Gen {} · Rep {})", clan.name, clan.generation, clan.reputation)
        } else {
            String::new()
        };

        let aura_stance = if is_player {
            let st = sim_core::weiya::aura_stance_of(self.game.sim.world(), target);
            st.label().to_string()
        } else {
            String::new()
        };

        let (hp_cur, hp_max, hp_text) = if (known & KNOW_REALM_HP) != 0 {
            profile
                .health
                .map_or((0, 1, ", ".to_string()), |(c, m)| (c, m.max(1), format!("{c}/{m}")))
        } else {
            (1, 1, "???".to_string())
        };
        let (qi_cur, qi_max, qi_text) = if (known & KNOW_REALM_HP) != 0 {
            profile
                .qi
                .map_or((0, 0, ", ".to_string()), |(c, m)| (c, m, format!("{c}/{m}")))
        } else {
            (0, 1, "???".to_string())
        };
        let (prog_cur, prog_max, prog_text) = if (known & KNOW_REALM_HP) != 0 {
            profile
                .progress
                .map_or((0, 1, ", ".to_string()), |(c, m)| (c, m.max(1), format!("{c}/{m}")))
        } else {
            (0, 1, "???".to_string())
        };

        let (sanity_val, sanity_label, hygiene_val, hygiene_label, beauty_text, sculpt_botches) =
            if let Some(ps) = profile.persona_stats {
                (
                    ps.sanity as i32,
                    sim_core::persona_stats::sanity_label(ps.sanity).to_string(),
                    ps.hygiene as i32,
                    sim_core::persona_stats::hygiene_label(ps.hygiene).to_string(),
                    sim_core::persona_stats::beauty_label(&ps, profile.face_veiled, profile.immortal_visage),
                    ps.sculpt_botches as i32,
                )
            } else {
                (100, "Steady".to_string(), 100, "Clean".to_string(), "Ordinary".to_string(), 0)
            };

        let atk_text = if (known & KNOW_GEAR_WALLET) != 0 {
            profile
                .damage_range
                .map_or_else(|| ", ".to_string(), |(a, b)| format!("{a}-{b}"))
        } else {
            "???".to_string()
        };
        let load_text = if (known & KNOW_GEAR_WALLET) != 0 {
            profile
                .carry_load
                .map_or_else(|| ", ".to_string(), |(w, cap)| format!("{w:.1}/{cap:.0}"))
        } else {
            "???".to_string()
        };

        // --- Tab 0: Overview & Persona ---
        let persona_known = is_player || (known & KNOW_TRAITS) != 0;
        let root_known = (known & KNOW_ROOT_PHYSIQUE) != 0;
        let mut five_stats = Vec::new();
        if persona_known && let Some(ps) = profile.persona_stats {
            five_stats = vec![
                json!({ "key": "Presence", "value": ps.presence, "note": "Aura, leadership & party cap" }),
                json!({ "key": "Wit", "value": ps.wit, "note": "Comprehension, haggle & appraisal" }),
                json!({ "key": "Constitution", "value": ps.constitution, "note": "Vitality, HP & body tempering" }),
                json!({ "key": "Willpower", "value": ps.willpower, "note": "Heart-demon & tribulation resist" }),
                json!({ "key": "Fortune", "value": ps.fortune, "note": "Qiyu encounters, drops & pill luck" }),
            ];
        }
        let mishap_opt = self.game.sim.world().get::<QiMishap>(target).copied();
        let mishap_warning = mishap_opt
            .map(|m| {
                let mut notes = Vec::new();
                if m.reversed_turns > 0 {
                    notes.push(format!("Reversed Meridians ({}t)", m.reversed_turns));
                }
                if m.leaky_sword_turns > 0 {
                    notes.push(format!("Leaky Sword-Qi ({}t)", m.leaky_sword_turns));
                }
                notes.join(" · ")
            })
            .unwrap_or_default();
        let active_mishap_json = {
            let active = mishap_opt.is_some();
            let rev_t = mishap_opt.map_or(0, |m| m.reversed_turns);
            let leak_t = mishap_opt.map_or(0, |m| m.leaky_sword_turns);
            let can_stab = is_player && (active || profile.heart_demon >= 15);
            json!({
                "active": active,
                "reversed_turns": rev_t,
                "leaky_sword_turns": leak_t,
                "summary": mishap_warning,
                "can_stabilize": can_stab,
            })
        };
        let mutations_json: Vec<Value> = {
            let reg = self.game.sim.content();
            let owned_ids: Vec<String> = self
                .game
                .sim
                .world()
                .get::<Mutations>(target)
                .map(|m| m.0.clone())
                .unwrap_or_default();
            owned_ids
                .iter()
                .enumerate()
                .filter_map(|(idx, mid)| {
                    let def = reg.mutations.get(mid)?;
                    let mut mp = Vec::new();
                    if def.modifiers.max_hp != 0 {
                        mp.push(format!("{:+} HP", def.modifiers.max_hp));
                    }
                    if def.modifiers.attack != 0 {
                        mp.push(format!("{:+} ATK", def.modifiers.attack));
                    }
                    if def.modifiers.defense != 0 {
                        mp.push(format!("{:+} DEF", def.modifiers.defense));
                    }
                    if def.modifiers.speed != 0 {
                        mp.push(format!("{:+} SPD", def.modifiers.speed));
                    }
                    if def.modifiers.accuracy != 0 {
                        mp.push(format!("{:+} ACC", def.modifiers.accuracy));
                    }
                    if def.modifiers.sight_radius != 0 {
                        mp.push(format!("{:+} Sight", def.modifiers.sight_radius));
                    }
                    if def.qi_pct_bonus != 0 {
                        mp.push(format!("{:+}% Qi", def.qi_pct_bonus));
                    }
                    let mods_txt = if mp.is_empty() { "Special Trait".to_string() } else { mp.join(" · ") };
                    let (refines_into_id, refines_into_name, can_refine) = match def.refines_into.as_deref() {
                        Some(nid) => {
                            let nname = reg.mutations.get(nid).map_or_else(|| nid.to_string(), |nd| nd.name.clone());
                            let already = owned_ids.iter().any(|x| x == nid);
                            (nid.to_string(), nname, is_player && !already)
                        }
                        None => (String::new(), String::new(), false),
                    };
                    let kind_str = match def.kind {
                        sim_core::content::MutationKind::Physical => "physical",
                        sim_core::content::MutationKind::Mental => "mental",
                    };
                    Some(json!({
                        "idx": idx,
                        "id": mid,
                        "name": def.name,
                        "badge": def.badge,
                        "kind": kind_str,
                        "harmful": def.harmful,
                        "description": def.description,
                        "modifiers_text": mods_txt,
                        "refines_into_id": refines_into_id,
                        "refines_into_name": refines_into_name,
                        "can_purge": is_player && def.harmful,
                        "can_refine": can_refine,
                    }))
                })
                .collect()
        };

        let physiques_json: Vec<Value> = if root_known {
            profile
                .physiques
                .iter()
                .map(|(n, d)| json!({ "name": n, "desc": d }))
                .collect()
        } else {
            Vec::new()
        };
        let traits_json: Vec<Value> = if persona_known {
            profile
                .traits
                .iter()
                .map(|(n, d)| json!({ "name": n, "desc": d }))
                .collect()
        } else {
            Vec::new()
        };

        // --- Tab 1: Body & Paper-Doll (+ inline Swap Candidates with slot-specific deltas) ---
        let meridians_known = (known & KNOW_MERIDIANS_WOUNDS) != 0;
        let mut paper_doll_slots = Vec::new();
        let mut swap_candidates = Vec::new();
        let mut swap_slot_name = String::new();
        let mut swap_slot_kind = String::new();

        if meridians_known {
            let ext_rows: Vec<(usize, String, String, PartCondition, Option<Entity>)> = self
                .game
                .sim
                .world()
                .get::<Body>(target)
                .map(|b| {
                    b.parts
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| !p.internal)
                        .map(|(idx, p)| (idx, p.name.clone(), p.kind.clone(), p.condition, p.equipped))
                        .collect()
                })
                .unwrap_or_default();

            for (idx, pname, pkind, cond, eq_opt) in ext_rows {
                let (eq_sid, eq_name, eq_stats, sp_key, sp_tags) = if let Some(eq_e) = eq_opt {
                    let esid = self.game.sim.world().get::<StableId>(eq_e).map_or(0, |s| s.0);
                    let ename = display_name(self.game.sim.world(), eq_e);
                    let estats = item_stats_text(&self.game.sim, eq_e, target);
                    let (sk, st) = item_sprite_and_tags(self, eq_e);
                    (esid, ename, estats, sk, st)
                } else {
                    (0, String::new(), String::new(), String::new(), String::new())
                };
                paper_doll_slots.push(json!({
                    "part_idx": idx,
                    "part_name": pname,
                    "slot_kind": pkind,
                    "condition": cond.label(),
                    "healthy": cond == PartCondition::Healthy,
                    "severed": cond == PartCondition::Severed,
                    "equipped_sid": eq_sid,
                    "equipped_name": eq_name,
                    "equipped_stats": eq_stats,
                    "sprite_key": sp_key,
                    "sprite_tags": sp_tags,
                    "can_unequip": is_player && eq_opt.is_some(),
                    "can_swap": is_player && cond != PartCondition::Severed,
                }));
            }

            if is_player && swap_slot_idx >= 0 {
                let slot_info = self
                    .game
                    .sim
                    .world()
                    .get::<Body>(target)
                    .and_then(|b| b.parts.get(swap_slot_idx as usize))
                    .filter(|p| !p.internal && p.condition != PartCondition::Severed)
                    .map(|p| (p.name.clone(), p.kind.clone(), p.equipped));

                if let Some((sname, skind, cur_eq)) = slot_info {
                    swap_slot_name = sname;
                    swap_slot_kind = skind.clone();
                    let (old_atk, old_def, old_wt) = match cur_eq {
                        Some(eq) => (
                            effective_damage(self.game.sim.world(), eq, Some(target))
                                .map_or(0, |d| (d.min + d.max) / 2),
                            effective_armor(self.game.sim.world(), eq, Some(target)),
                            item_def(self.game.sim.world(), eq).map_or(0.0, |d| d.weight),
                        ),
                        None => (0, 0, 0.0),
                    };
                    let stacked = self.game.sim.stacked_carried_items(target);
                    for st in stacked {
                        let Some(rep_e) = st.entities.first().copied() else {
                            continue;
                        };
                        let Some(def) = item_def(self.game.sim.world(), rep_e) else {
                            continue;
                        };
                        if def.equip.as_deref() != Some(skind.as_str()) {
                            continue;
                        }
                        let new_atk = effective_damage(self.game.sim.world(), rep_e, Some(target))
                            .map_or(0, |d| (d.min + d.max) / 2);
                        let new_def = effective_armor(self.game.sim.world(), rep_e, Some(target));
                        let new_wt = def.weight;
                        let da = new_atk - old_atk;
                        let dd = new_def - old_def;
                        // Unequipping/swapping moves item out of pack/ring onto body; positive wt_delta = heavier equipped slot.
                        let dw = new_wt - old_wt;
                        let (sk, stags) = item_sprite_and_tags(self, rep_e);
                        let estats = item_stats_text(&self.game.sim, rep_e, target);
                        let mut dparts = Vec::new();
                        if da != 0 || new_atk != 0 || old_atk != 0 {
                            dparts.push(format!("{da:+} ATK"));
                        }
                        if dd != 0 || new_def != 0 || old_def != 0 {
                            dparts.push(format!("{dd:+} DEF"));
                        }
                        dparts.push(format!("{dw:+.1} wt"));
                        swap_candidates.push(json!({
                            "item_sid": st.representative.id.0,
                            "name": st.representative.display_name,
                            "count": st.count,
                            "source": st.container_name.unwrap_or_else(|| "Pack".to_string()),
                            "sprite_key": sk,
                            "sprite_tags": stags,
                            "atk_delta": da,
                            "def_delta": dd,
                            "wt_delta": dw,
                            "delta_text": format!("[{}]", dparts.join(" / ")),
                            "stats_text": estats,
                            "locked": st.locked,
                        }));
                    }
                }
            }
        }

        let internal_meridians: Vec<Value> = if meridians_known {
            profile
                .internal_parts
                .iter()
                .map(|(n, c)| {
                    json!({
                        "name": n,
                        "condition": c.label(),
                        "healthy": *c == PartCondition::Healthy,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };

        // --- Tab 2: Three Paths & Karma ---
        let mut sect_ethos_notes = Vec::new();
        if is_player {
            let pol = self.game.sim.sect_politics();
            if pol.precepts_active && !pol.mad_monk_asura {
                sect_ethos_notes.push(format!(
                    "Monastic Precepts Pure ({}/3 violations · +25% Golden Arhat Armor, -50% Xinmo)",
                    pol.precept_violations
                ));
            } else if pol.mad_monk_asura {
                sect_ethos_notes.push("Fallen Path: Mad Asura Monk (Po Jie, +35% Melee & 0-Qi Fist Power)".to_string());
            }
            if pol.beggar_knots > 0 {
                sect_ethos_notes.push(format!(
                    "Gaibang Rank: {}-Knot Hemp Pouch (Crowd Eavesdropping Active)",
                    pol.beggar_knots
                ));
            }
            if pol.infiltrated_evil_heart {
                sect_ethos_notes.push("Orthodox Cover: Jasper Heart-Mirror Deceived [Infiltrator]".to_string());
            }
        }
        let karma_label = if profile.karma >= 15 {
            "Virtuous"
        } else if profile.karma <= -15 {
            "Demonic"
        } else {
            "Balanced"
        };

        // --- Tab 3: Skills, Arts & Daos ---
        let skills_known = (known & KNOW_SKILLS_ARTS) != 0;
        let filter_low = skill_filter.trim().to_ascii_lowercase();
        let mut skills_json = Vec::new();
        let mut xp_rate_pct = 100u32;
        let mut inspiration_xp = 0u32;
        let mut tea_turns = 0u32;
        let mut saint_titles: Vec<String> = Vec::new();

        if skills_known {
            if is_player
                && let Some(ls) = self.game.sim.world().get::<LearnedSkills>(target)
            {
                xp_rate_pct = skill_xp_multiplier_pct(self.game.sim.world(), target, SkillId::QiControl);
                inspiration_xp = ls.inspiration_xp;
                tea_turns = ls.tea_incense_xp_turns as u32;
                saint_titles = ls.saint_milestones.iter().map(|s| s.name().to_string()).collect();
            }
            for (sname, lv, xp, next_xp, desc) in &profile.skills {
                let cat_key = if let Some(rest) = desc.strip_prefix('[')
                    && let Some(end) = rest.find(']')
                {
                    skill_category_key(&rest[..end])
                } else {
                    "martial"
                };
                if !filter_low.is_empty() && filter_low != "all" && cat_key != filter_low {
                    continue;
                }
                let milestone = skill_milestone_tag(*lv).unwrap_or("");
                let cat_label = match cat_key {
                    "martial" => "Martial",
                    "footwork" => "Footwork",
                    "cultivation" => "Cultivation",
                    "crafts" => "Crafts",
                    _ => "Signature",
                };
                skills_json.push(json!({
                    "name": sname,
                    "category": cat_label,
                    "level": lv,
                    "max_level": MAX_SKILL_LEVEL,
                    "xp": xp,
                    "next_xp": (*next_xp).max(1),
                    "milestone": milestone,
                    "desc": desc,
                }));
            }
        }
        let techniques_json: Vec<Value> = if skills_known {
            profile
                .techniques
                .iter()
                .enumerate()
                .map(|(i, (tname, qcost, note))| {
                    let (texp, tnext, mlabel) = profile
                        .technique_bars
                        .get(i)
                        .map(|(_, e, n, m)| (*e, (*n).max(1), m.clone()))
                        .unwrap_or((0, 1, "Novice".to_string()));
                    json!({
                        "name": tname,
                        "qi_cost": qcost,
                        "mastery": mlabel,
                        "exp": texp,
                        "next_exp": tnext,
                        "note": note,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        let daos_json: Vec<Value> = if skills_known {
            profile
                .daos
                .iter()
                .map(|(dname, pts)| {
                    let lv = (*pts / 25).min(10);
                    json!({ "name": dname, "points": pts, "bonus_pct": lv * 3 })
                })
                .collect()
        } else {
            Vec::new()
        };
        let custom_arts_json: Vec<Value> = if skills_known && is_player {
            self.game
                .sim
                .custom_arts_view()
                .into_iter()
                .map(|art| {
                    json!({
                        "name": art.name,
                        "kind": art.kind_label,
                        "summary": art.summary,
                        "flaws": art.flaws,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };

        // --- Tab 4: Wealth, Rings & Pack ---
        let gear_known = (known & KNOW_GEAR_WALLET) != 0;
        let wallet_coins: Vec<Value> = if gear_known {
            profile
                .wallet_detail
                .iter()
                .map(|(cname, cnt)| json!({ "name": cname, "count": cnt }))
                .collect()
        } else {
            Vec::new()
        };
        let spatial_bonus = if is_player {
            spatial_ring_bonus(self.game.sim.world(), target)
        } else {
            0.0
        };
        let containers_json: Vec<Value> = if gear_known && is_player {
            self.game
                .sim
                .container_summaries(target)
                .into_iter()
                .map(|c| {
                    json!({
                        "sid": c.stable_id,
                        "name": c.name,
                        "kind": c.kind,
                        "item_count": c.item_count,
                        "saved_weight": c.saved_weight,
                        "weight_mult": c.weight_mult,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        let carried_json: Vec<Value> = if gear_known {
            if is_player {
                self.game
                    .sim
                    .stacked_carried_items(target)
                    .into_iter()
                    .take(40)
                    .map(|st| {
                        let (sk, stags) = st
                            .entities
                            .first()
                            .copied()
                            .map(|e| item_sprite_and_tags(self, e))
                            .unwrap_or_default();
                        json!({
                            "name": st.representative.display_name,
                            "count": st.count,
                            "weight": st.total_weight,
                            "container_name": st.container_name.unwrap_or_default(),
                            "locked": st.locked,
                            "sprite_key": sk,
                            "sprite_tags": stags,
                        })
                    })
                    .collect()
            } else {
                profile
                    .carried_items
                    .iter()
                    .map(|s| {
                        json!({
                            "name": s,
                            "count": 1,
                            "weight": 0.0,
                            "container_name": "",
                            "locked": false,
                            "sprite_key": "",
                            "sprite_tags": "",
                        })
                    })
                    .collect()
            }
        } else {
            Vec::new()
        };

        // --- Tab 5: Bonds, Clan & Standing ---
        let attitude_json = profile.toward_player.as_ref().map(|v| {
            let recruit_note = profile.recruit_threshold.map_or_else(String::new, |needed| {
                if v.opinion >= needed {
                    "Would travel with you if asked.".to_string()
                } else {
                    format!("Recruitable at opinion {needed:+} (now {:+}).", v.opinion)
                }
            });
            json!({
                "opinion": v.opinion,
                "word": opinion_word(v.opinion),
                "bonds": v.bonds.iter().map(|b| b.label()).collect::<Vec<_>>(),
                "reasons": v.reasons.iter().take(4).map(|(r, w)| format!("{r} {w:+}")).collect::<Vec<_>>(),
                "recruit_note": recruit_note,
            })
        });
        let player_feels_json = profile.from_player.as_ref().map(|v| {
            json!({
                "opinion": v.opinion,
                "word": opinion_word(v.opinion),
                "bonds": v.bonds.iter().map(|b| b.label()).collect::<Vec<_>>(),
            })
        });
        let obsession_json = profile.obsession_view.as_ref().map(|(obs, conc, slipped, res, keepsakes)| {
            json!({
                "val": obs,
                "conceal": conc,
                "unmasked": slipped,
                "state": res.as_deref().unwrap_or(if *slipped { "Unmasked!" } else { "Veiled" }),
                "keepsakes": keepsakes,
            })
        });
        let mut factions_sorted: Vec<(String, i32)> = profile
            .reputation
            .iter()
            .filter(|(_, v)| *v != 0)
            .cloned()
            .collect();
        factions_sorted.sort_by(|a, b| b.1.abs().cmp(&a.1.abs()).then_with(|| a.0.cmp(&b.0)));
        let factions_json: Vec<Value> = factions_sorted
            .into_iter()
            .map(|(f, v)| {
                let norm = ((v.clamp(-100, 100) + 100) as f32) / 200.0;
                json!({
                    "name": f.replace('_', " "),
                    "value": v,
                    "ratio": norm,
                })
            })
            .collect();
        let relations_json: Vec<Value> = if is_player || (known & KNOW_RELATIONS) != 0 {
            profile
                .relations
                .iter()
                .map(|(rname, v)| {
                    json!({
                        "name": rname,
                        "opinion": v.opinion,
                        "word": opinion_word(v.opinion),
                        "bonds": v.bonds.iter().map(|b| b.label()).collect::<Vec<_>>(),
                        "reasons": v.reasons.iter().take(2).map(|(r, w)| format!("{r} {w:+}")).collect::<Vec<_>>(),
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        let disciples_json: Vec<Value> = profile
            .personal_disciples
            .iter()
            .map(|(n, st)| json!({ "name": n, "stage": st }))
            .collect();

        let (m_name, m_elem) = profile
            .method
            .clone()
            .unwrap_or_else(|| ("(No method cultivated)".to_string(), "Neutral".to_string()));
        let (body_stage, soul_stage) = profile
            .three_paths
            .clone()
            .unwrap_or_else(|| ("Unawakened".to_string(), "Dormant".to_string()));

        let overview = json!({
            "persona_known": persona_known,
            "root_known": root_known,
            "five_stats": five_stats,
            "beauty_text": beauty_text,
            "sanity_text": format!("{sanity_val}/100 ({sanity_label})"),
            "hygiene_text": format!("{hygiene_val}/100 ({hygiene_label})"),
            "sculpt_botches": sculpt_botches,
            "spirit_root": profile.spirit_root.as_ref().filter(|_| root_known).map(|(n, p)| json!({ "name": n, "speed_pct": p })),
            "physiques": physiques_json,
            "traits": traits_json,
            "origin_desc": profile.description,
            "mishap_warning": mishap_warning,
            "mutations": mutations_json.clone(),
            "pending_tribulation": if (known & KNOW_REALM_HP) != 0 { profile.pending_tribulation.clone().unwrap_or_default() } else { String::new() },
            "golden_core": if (known & KNOW_REALM_HP) != 0 { profile.golden_core.clone().unwrap_or_default() } else { String::new() },
        });
        let gsum = sim_core::gear::equipped_gear_summary(self.game.sim.world(), target);
        let active_sets_json: Vec<Value> = gsum
            .active_sets
            .iter()
            .map(|s| json!({ "name": s.name, "count": s.count, "bonuses": s.active_summaries }))
            .collect();
        let body_tab_gear_summary = json!({
            "atk_res": gsum.atk_resonance_pct,
            "def_res": gsum.def_resonance_pct,
            "hp_pct": gsum.hp_pct,
            "qi_pct": gsum.qi_pct,
            "crit": gsum.crit_chance,
            "lifesteal": gsum.lifesteal_pct,
            "rend": gsum.armor_rend_pct,
            "trib_ward": gsum.tribulation_ward_pct,
            "weiya_pierce": gsum.weiya_pierce,
        });
        let body_tab = json!({
            "known": meridians_known,
            "qi_flow_pct": profile.qi_capacity_pct,
            "speed_penalty": profile.limb_penalties.0,
            "acc_penalty": profile.limb_penalties.1,
            "paper_doll_slots": paper_doll_slots,
            "swap_slot_idx": swap_slot_idx,
            "swap_slot_name": swap_slot_name,
            "swap_slot_kind": swap_slot_kind,
            "swap_candidates": swap_candidates,
            "internal_meridians": internal_meridians,
            "mutations": mutations_json,
            "active_mishap": active_mishap_json,
            "active_sets": active_sets_json,
            "gear_summary": body_tab_gear_summary,
        });
        let paths_tab = json!({
            "known": (known & KNOW_REALM_HP) != 0,
            "qi_realm": profile.stage.clone().unwrap_or_else(|| "Mortal".to_string()),
            "method_name": m_name,
            "method_elem": m_elem,
            "golden_core": profile.golden_core.clone().unwrap_or_default(),
            "cultivation_mode": self.game.sim.manual_fragments().mode.label(),
            "biguan_epiphanies": self.game.sim.cultivation_rituals().biguan_epiphanies,
            "body_stage": body_stage,
            "soul_stage": soul_stage,
            "karma": profile.karma,
            "karma_label": karma_label,
            "pill_toxicity": profile.pill_toxicity,
            "heart_demon": profile.heart_demon,
            "sect_ethos_notes": sect_ethos_notes,
            "oaths": profile.active_oaths,
        });
        let martial_json = {
            let world = self.game.sim.world();
            let stance = sim_core::martial_arts::active_stance(world, target);
            let draw_charges = sim_core::martial_arts::still_draw_charges(world, target);
            let momentum = sim_core::martial_arts::swift_momentum_turns(world, target);
            let can_vault = sim_core::martial_arts::can_cloud_vault(world, target);
            let can_water = sim_core::swimming::can_skim_water(world, target);
            let orbit_key = sim_core::martial_arts::has_orbiting_flying_sword(world, target).unwrap_or("");
            let intents: Vec<Value> = [
                sim_core::martial_arts::WeaponIntentKind::Sword,
                sim_core::martial_arts::WeaponIntentKind::Saber,
                sim_core::martial_arts::WeaponIntentKind::Fist,
                sim_core::martial_arts::WeaponIntentKind::Spear,
                sim_core::martial_arts::WeaponIntentKind::Zither,
            ]
            .into_iter()
            .filter_map(|k| {
                let exp = sim_core::martial_arts::weapon_intent_exp(world, target, k);
                if exp == 0 {
                    return None;
                }
                let tier = sim_core::martial_arts::intent_tier_from_exp(exp);
                Some(json!({
                    "kind": k.label(),
                    "tier": tier,
                    "title": sim_core::martial_arts::intent_tier_title(tier),
                    "roman": sim_core::martial_arts::intent_tier_roman(tier),
                    "exp": exp,
                }))
            })
            .collect();
            json!({
                "stance": stance.label(),
                "stance_key": stance.key(),
                "stance_summary": stance.summary(),
                "still_charges": draw_charges,
                "swift_momentum": momentum,
                "can_vault": can_vault,
                "can_water": can_water,
                "orbit_sword": orbit_key,
                "intents": intents,
            })
        };
        let skills_tab = json!({
            "known": skills_known,
            "filter": if filter_low.is_empty() { "all".to_string() } else { filter_low },
            "xp_rate_pct": xp_rate_pct,
            "inspiration_xp": inspiration_xp,
            "tea_turns": tea_turns,
            "saint_titles": saint_titles,
            "unawakened_skills": profile.unawakened_skills,
            "skills": skills_json,
            "techniques": techniques_json,
            "daos": daos_json,
            "custom_arts": custom_arts_json,
            "martial": martial_json,
        });
        let wealth_tab = json!({
            "known": gear_known,
            "wallet_short": profile.wallet_short,
            "wallet_coins": wallet_coins,
            "carry_weight": profile.carry_load.map_or(0.0, |(w, _)| w),
            "carry_capacity": profile.carry_load.map_or(1.0, |(_, c)| c.max(1.0)),
            "spatial_bonus": spatial_bonus,
            "containers": containers_json,
            "carried": carried_json,
        });
        let jianghu_code_json = if is_player {
            let jc = self.game.sim.jianghu_code();
            let evs: Vec<Value> = jc
                .evidence
                .iter()
                .map(|e| {
                    json!({
                        "id": e.id,
                        "witness_name": e.witness_name,
                        "holder_faction": e.holder_faction,
                        "deed": e.deed,
                        "day": e.day,
                        "destroyed": e.destroyed,
                    })
                })
                .collect();
            let debts: Vec<Value> = jc
                .life_debts
                .iter()
                .map(|d| {
                    json!({
                        "id": d.id,
                        "debtor_name": d.debtor_name,
                        "faction": d.faction,
                        "reason": d.reason,
                        "day_owed": d.day_owed,
                        "repaid": d.repaid,
                    })
                })
                .collect();
            let feuds: Vec<Value> = jc
                .blood_feuds
                .iter()
                .map(|f| {
                    json!({
                        "id": f.id,
                        "avenger_name": f.avenger_name,
                        "slain_kin": f.slain_kin,
                        "faction": f.faction,
                        "days_elapsed": f.days_elapsed,
                        "maturity_days": f.maturity_days,
                        "realm_tier": f.realm_tier,
                        "matured": f.days_elapsed >= f.maturity_days,
                        "emerged": f.emerged,
                        "resolved": f.resolved,
                    })
                })
                .collect();
            json!({
                "face": jc.face,
                "face_label": jc.face_tier_label(),
                "glance_ready": jc.face >= sim_core::jianghu_code::GLANCE_MIN_FACE,
                "public_renown": jc.public_renown,
                "secret_karma": jc.secret_karma,
                "is_weijunzi": jc.is_weijunzi_hypocrite(),
                "unmasked_hypocrite": jc.unmasked_hypocrite,
                "hypocrite_scandals": jc.hypocrite_scandals,
                "can_expose": jc.is_weijunzi_hypocrite() || jc.active_evidence_count() > 0,
                "glances_settled": jc.glances_settled,
                "debts_repaid": jc.debts_repaid,
                "feuds_resolved": jc.feuds_resolved,
                "in_overworld": self.game.sim.in_overworld_map(),
                "evidence": evs,
                "life_debts": debts,
                "blood_feuds": feuds,
            })
        } else {
            Value::Null
        };
        let bonds_tab = json!({
            "known_relations": is_player || (known & KNOW_RELATIONS) != 0,
            "attitude_toward_player": attitude_json,
            "player_feels": player_feels_json,
            "clan_summary": clan_line,
            "disciples_max": sim_core::oaths::MAX_PERSONAL_DISCIPLES,
            "disciples": disciples_json,
            "obsession": obsession_json,
            "factions": factions_json,
            "relations": relations_json,
            "jianghu_code": jianghu_code_json,
        });

        let mut root = serde_json::Map::new();
        root.insert("active".to_string(), json!(true));
        root.insert("is_player".to_string(), json!(is_player));
        root.insert("target_sid".to_string(), json!(target_sid));
        root.insert("active_tab".to_string(), json!(self.ui.profile_tab.min(5)));
        root.insert("can_probe".to_string(), json!(can_probe));
        root.insert("near_vanity_mirror".to_string(), json!(near_vanity_mirror));
        root.insert("identity_state".to_string(), json!(id_state.id_str()));
        root.insert("identity_label".to_string(), json!(id_state.label()));
        root.insert("intel_known".to_string(), json!(count_known_sectors(known)));
        root.insert("intel_total".to_string(), json!(TOTAL_KNOWLEDGE_SECTORS));
        root.insert("display_name".to_string(), json!(display_name_str));
        root.insert("official_title".to_string(), json!(official_title_text));
        root.insert("epithet".to_string(), json!(epithet));
        root.insert("titles_ledger".to_string(), titles_ledger);
        root.insert("realm_badge".to_string(), json!(realm_badge));
        root.insert("species_line".to_string(), json!(profile.species));
        root.insert("age_sex_lifespan".to_string(), json!(age_sex_lifespan));
        root.insert("allegiance".to_string(), json!(profile.faction.replace('_', " ")));
        root.insert("clan_line".to_string(), json!(clan_line));
        root.insert("aura_stance".to_string(), json!(aura_stance));
        root.insert("companion".to_string(), json!(profile.companion));
        root.insert("hp_cur".to_string(), json!(hp_cur));
        root.insert("hp_max".to_string(), json!(hp_max));
        root.insert("hp_text".to_string(), json!(hp_text));
        root.insert("qi_cur".to_string(), json!(qi_cur));
        root.insert("qi_max".to_string(), json!(qi_max.max(1)));
        root.insert("qi_text".to_string(), json!(qi_text));
        root.insert("prog_cur".to_string(), json!(prog_cur));
        root.insert("prog_max".to_string(), json!(prog_max));
        root.insert("prog_text".to_string(), json!(prog_text));
        root.insert("sanity_val".to_string(), json!(sanity_val));
        root.insert("sanity_label".to_string(), json!(sanity_label));
        root.insert("hygiene_val".to_string(), json!(hygiene_val));
        root.insert("hygiene_label".to_string(), json!(hygiene_label));
        root.insert("atk_text".to_string(), json!(atk_text));
        root.insert("armor".to_string(), json!(if (known & KNOW_REALM_HP) != 0 { profile.armor } else { -1 }));
        root.insert("speed".to_string(), json!(if (known & KNOW_REALM_HP) != 0 { profile.speed.unwrap_or(100) } else { -1 }));
        root.insert("pouch_text".to_string(), json!(if gear_known { profile.wallet_short.clone() } else { "???".to_string() }));
        root.insert("load_text".to_string(), json!(load_text));
        root.insert("badges".to_string(), json!(profile.badges));
        root.insert("overview".to_string(), overview);
        root.insert("body".to_string(), body_tab);
        root.insert("paths".to_string(), paths_tab);
        root.insert("skills_tab".to_string(), skills_tab);
        root.insert("wealth".to_string(), wealth_tab);
        root.insert("bonds".to_string(), bonds_tab);
        Value::Object(root).to_string()
    }

    /// Execute an action inside `CharacterProfileUI` (`open_self`, `open_entity`, `close`,
    /// `set_tab`, `probe`, `equip_slot`, `unequip_slot`, `cycle_aura`, `unmask_horrify`).
    pub fn character_profile_studio_action(&mut self, act: &str, arg_idx: i32, item_sid: u64) -> String {
        match act {
            "open_self" => {
                if let Some(p) = self.game.sim.player() {
                    self.ui.mode = InputMode::Profile(p);
                    self.ui.profile_tab = (arg_idx.clamp(0, 5)) as usize;
                    self.ui.revision = self.ui.revision.saturating_add(1);
                    json!({ "ok": true, "message": "" }).to_string()
                } else {
                    json!({ "ok": false, "message": "No active protagonist." }).to_string()
                }
            }
            "open_entity" => {
                let target = self
                    .game
                    .sim
                    .world()
                    .iter_entities()
                    .find_map(|er| er.get::<StableId>().is_some_and(|s| s.0 == item_sid).then_some(er.id()));
                if let Some(e) = target {
                    self.ui.mode = InputMode::Profile(e);
                    self.ui.profile_tab = (arg_idx.clamp(0, 5)) as usize;
                    self.ui.revision = self.ui.revision.saturating_add(1);
                    json!({ "ok": true, "message": "" }).to_string()
                } else {
                    json!({ "ok": false, "message": "Entity not found." }).to_string()
                }
            }
            "close" => {
                if matches!(self.ui.mode, InputMode::Profile(_)) {
                    self.ui.mode = InputMode::Normal;
                    self.ui.revision = self.ui.revision.saturating_add(1);
                }
                json!({ "ok": true, "message": "" }).to_string()
            }
            "set_tab" => {
                self.ui.profile_tab = (arg_idx.clamp(0, 5)) as usize;
                self.ui.revision = self.ui.revision.saturating_add(1);
                json!({ "ok": true, "message": "" }).to_string()
            }
            "probe" => {
                let Some(target) = self.active_profile_target() else {
                    return json!({ "ok": false, "message": "No active profile target." }).to_string();
                };
                if self.game.sim.player() == Some(target) {
                    return json!({ "ok": false, "message": "You already know your own meridian aura." }).to_string();
                }
                self.game.act(Action::Probe(target));
                self.ui.revision = self.ui.revision.saturating_add(1);
                let msg = self
                    .game
                    .sim
                    .log()
                    .entries()
                    .last()
                    .map_or_else(|| "Divine Sense sweeps the target.".to_string(), |e| e.text.clone());
                json!({ "ok": true, "message": msg }).to_string()
            }
            "equip_slot" => match self.game.sim.equip_into_body_slot(arg_idx.max(0) as usize, item_sid) {
                Ok(msg) => {
                    self.game.revision += 1;
                    self.ui.revision = self.ui.revision.saturating_add(1);
                    json!({ "ok": true, "message": msg }).to_string()
                }
                Err(err) => json!({ "ok": false, "message": err }).to_string(),
            },
            "unequip_slot" => match self.game.sim.unequip_body_slot(arg_idx.max(0) as usize) {
                Ok(msg) => {
                    self.game.revision += 1;
                    self.ui.revision = self.ui.revision.saturating_add(1);
                    json!({ "ok": true, "message": msg }).to_string()
                }
                Err(err) => json!({ "ok": false, "message": err }).to_string(),
            },
            "cycle_aura" => {
                if let Some(p) = self.game.sim.player() {
                    let next = sim_core::weiya::aura_stance_of(self.game.sim.world(), p).cycle_next();
                    sim_core::weiya::set_aura_stance(self.game.sim.world_mut(), p, next);
                    self.game.revision += 1;
                    self.ui.revision = self.ui.revision.saturating_add(1);
                    json!({ "ok": true, "message": format!("Aura Stance: {}", next.label()) }).to_string()
                } else {
                    json!({ "ok": false, "message": "No active protagonist." }).to_string()
                }
            }
            "unmask_horrify" => match self.game.sim.unmask_horrify() {
                Ok(msg) => {
                    self.game.revision += 1;
                    self.ui.revision = self.ui.revision.saturating_add(1);
                    json!({ "ok": true, "message": msg }).to_string()
                }
                Err(err) => json!({ "ok": false, "message": err }).to_string(),
            },
            "select_official_title" => {
                let target_id = if arg_idx < 0 {
                    None
                } else {
                    self.game.sim.player().and_then(|p| {
                        self.game
                            .sim
                            .world()
                            .get::<sim_core::titles_epithets::EarnedTitles>(p)
                            .and_then(|et| et.official_titles.get(arg_idx as usize).map(|t| t.id.clone()))
                    })
                };
                match self
                    .game
                    .sim
                    .title_epithet_action(sim_core::titles_epithets::TitleEpithetAction::SelectOfficial(target_id))
                {
                    Ok(msg) => {
                        self.game.revision += 1;
                        self.ui.revision = self.ui.revision.saturating_add(1);
                        json!({ "ok": true, "message": msg }).to_string()
                    }
                    Err(err) => json!({ "ok": false, "message": err }).to_string(),
                }
            }
            "select_epithet" => {
                let mask_on = self.game.sim.tianji().mask_active;
                let target_id = if arg_idx < 0 {
                    None
                } else {
                    self.game.sim.player().and_then(|p| {
                        self.game
                            .sim
                            .world()
                            .get::<sim_core::titles_epithets::EarnedTitles>(p)
                            .and_then(|et| {
                                let list = if mask_on { &et.masked_epithets } else { &et.true_epithets };
                                list.get(arg_idx as usize).map(|e| e.id.clone())
                            })
                    })
                };
                match self
                    .game
                    .sim
                    .title_epithet_action(sim_core::titles_epithets::TitleEpithetAction::SelectEpithet {
                        masked: mask_on,
                        id: target_id,
                    }) {
                    Ok(msg) => {
                        self.game.revision += 1;
                        self.ui.revision = self.ui.revision.saturating_add(1);
                        json!({ "ok": true, "message": msg }).to_string()
                    }
                    Err(err) => json!({ "ok": false, "message": err }).to_string(),
                }
            }
            "spin_new_legend" => {
                let mask_on = self.game.sim.tianji().mask_active;
                match self
                    .game
                    .sim
                    .title_epithet_action(sim_core::titles_epithets::TitleEpithetAction::SpinNewLegend {
                        masked: mask_on,
                    }) {
                    Ok(msg) => {
                        self.game.revision += 1;
                        self.ui.revision = self.ui.revision.saturating_add(1);
                        json!({ "ok": true, "message": msg }).to_string()
                    }
                    Err(err) => json!({ "ok": false, "message": err }).to_string(),
                }
            }
            "call_life_debt" => match self.game.sim.call_in_life_debt(item_sid, true) {
                Ok(msg) => {
                    self.game.revision += 1;
                    self.ui.revision = self.ui.revision.saturating_add(1);
                    json!({ "ok": true, "message": msg }).to_string()
                }
                Err(err) => json!({ "ok": false, "message": err }).to_string(),
            },
            "silence_evidence" => match self.game.sim.silence_witness_evidence(item_sid, true) {
                Ok(msg) => {
                    self.game.revision += 1;
                    self.ui.revision = self.ui.revision.saturating_add(1);
                    json!({ "ok": true, "message": msg }).to_string()
                }
                Err(err) => json!({ "ok": false, "message": err }).to_string(),
            },
            "expose_hypocrite" => match self.game.sim.expose_hypocrite_scandal(true) {
                Ok(msg) => {
                    self.game.revision += 1;
                    self.ui.revision = self.ui.revision.saturating_add(1);
                    json!({ "ok": true, "message": msg }).to_string()
                }
                Err(err) => json!({ "ok": false, "message": err }).to_string(),
            },
            "summon_blood_feud" => match self.game.sim.spawn_blood_feud_avenger(item_sid, true) {
                Ok(msg) => {
                    self.game.revision += 1;
                    self.ui.revision = self.ui.revision.saturating_add(1);
                    json!({ "ok": true, "message": msg }).to_string()
                }
                Err(err) => json!({ "ok": false, "message": err }).to_string(),
            },
            "stabilize_mishap" => match self.game.sim.mutation_action(sim_core::cultivation::MutationAction::StabilizeMishap, "") {
                Ok(msg) => {
                    self.game.revision += 1;
                    self.ui.revision = self.ui.revision.saturating_add(1);
                    json!({ "ok": true, "message": msg }).to_string()
                }
                Err(err) => json!({ "ok": false, "message": err }).to_string(),
            },
            "purge_deviation" => {
                let mid = self.game.sim.player().and_then(|p| {
                    self.game
                        .sim
                        .world()
                        .get::<Mutations>(p)
                        .and_then(|m| m.0.get(arg_idx.max(0) as usize).cloned())
                });
                let Some(mid) = mid else {
                    return json!({ "ok": false, "message": "Deviation entry not found." }).to_string();
                };
                match self.game.sim.mutation_action(sim_core::cultivation::MutationAction::PurgeDeviation, &mid) {
                    Ok(msg) => {
                        self.game.revision += 1;
                        self.ui.revision = self.ui.revision.saturating_add(1);
                        json!({ "ok": true, "message": msg }).to_string()
                    }
                    Err(err) => json!({ "ok": false, "message": err }).to_string(),
                }
            }
            "refine_mutation" => {
                let mid = self.game.sim.player().and_then(|p| {
                    self.game
                        .sim
                        .world()
                        .get::<Mutations>(p)
                        .and_then(|m| m.0.get(arg_idx.max(0) as usize).cloned())
                });
                let Some(mid) = mid else {
                    return json!({ "ok": false, "message": "Mutation entry not found." }).to_string();
                };
                match self.game.sim.mutation_action(sim_core::cultivation::MutationAction::RefineMutation, &mid) {
                    Ok(msg) => {
                        self.game.revision += 1;
                        self.ui.revision = self.ui.revision.saturating_add(1);
                        json!({ "ok": true, "message": msg }).to_string()
                    }
                    Err(err) => json!({ "ok": false, "message": err }).to_string(),
                }
            }
            _ => json!({ "ok": false, "message": format!("Unknown profile action: {act}") }).to_string(),
        }
    }
}
