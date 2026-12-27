use crate::{XianluSim, color, dict_roles, tile_code};
use crate::view_models::{
    CompendiumEntryVm, DaoCompendiumVm, EndScreenVm, GaugeVm, HudVm, InventoryRowVm, InventoryVm,
    JitDaoTipVm, MenuRowVm, MenuVm, ModalVm, ProfileVm, TextSlotVm, TutorialChapterVm, TutorialUiVm,
};
use godot::prelude::*;
use sim_core::{GridPos, Tile};

impl XianluSim {
    pub(crate) fn map_size_impl(&self) -> Vector2i {
        self.fe
            .as_ref()
            .map_or(Vector2i::ZERO, |fe| Vector2i::new(fe.game.sim.tile_map().width(), fe.game.sim.tile_map().height()))
    }

    pub(crate) fn tiles_impl(&self) -> PackedByteArray {
        let Some(fe) = self.fe.as_ref() else { return PackedByteArray::new() };
        let sim = &fe.game.sim;
        let map = sim.tile_map();
        let in_ow = sim.in_overworld_map();
        let ow_grid = in_ow.then(|| &sim.world_state().grid);
        let mut out = Vec::with_capacity((map.width() * map.height()) as usize);
        for y in 0..map.height() {
            for x in 0..map.width() {
                let pos = GridPos::new(x, y);
                out.push(if !sim.is_explored(pos) {
                    tile_code::UNEXPLORED
                } else if let Some(grid) = ow_grid {
                    use sim_core::worldgen::{ClimateProvince, OverworldTerrain};
                    let t = grid.get(x, y);
                    let prov = grid.province_at(x, y);
                    match (prov, t) {
                        (ClimateProvince::WesternSaltDesert, OverworldTerrain::Plains) => 28,
                        (ClimateProvince::NorthernFrozenPeaks, OverworldTerrain::Plains) => 29,
                        (ClimateProvince::SunderedHeavenfallBadlands, OverworldTerrain::Plains) => 30,
                        (ClimateProvince::SouthernMiasmaRainforest, OverworldTerrain::Plains | OverworldTerrain::SpiritMarsh) => 31,
                        (ClimateProvince::EasternDragonSea, OverworldTerrain::Plains) => 32,
                        _ => t.tile_code(),
                    }
                } else {
                    match map.get(pos) {
                        Tile::Wall => tile_code::WALL,
                        Tile::StairsDown => tile_code::STAIRS_DOWN,
                        Tile::StairsUp => tile_code::STAIRS_UP,
                        Tile::Window => tile_code::WINDOW,
                        Tile::PavedRoad => tile_code::PAVED_ROAD,
                        Tile::WoodFloor => tile_code::WOOD_FLOOR,
                        Tile::JadeFloor => tile_code::JADE_FLOOR,
                        Tile::Bridge => tile_code::BRIDGE,
                        Tile::CanalWater => tile_code::CANAL_WATER,
                        Tile::SwiftRiver => tile_code::SWIFT_RIVER,
                        Tile::HotSpring => tile_code::HOT_SPRING,
                        Tile::BambooGrove => tile_code::BAMBOO_GROVE,
                        Tile::TallGrass => tile_code::TALL_GRASS,
                        Tile::SpiritPaddy => tile_code::SPIRIT_PADDY,
                        Tile::LotusPond => tile_code::LOTUS_POND,
                        Tile::CliffEdge => tile_code::CLIFF_EDGE,
                        Tile::DirtTrail => tile_code::DIRT_TRAIL,
                        Tile::TimberFence => tile_code::TIMBER_FENCE,
                        Tile::StoneSteps => tile_code::STONE_STEPS,
                        Tile::Floor => tile_code::FLOOR,
                    }
                });
            }
        }
        PackedByteArray::from(out.as_slice())
    }

    pub(crate) fn visibility_impl(&self) -> PackedByteArray {
        let Some(fe) = self.fe.as_ref() else { return PackedByteArray::new() };
        let sim = &fe.game.sim;
        let map = sim.tile_map();
        let mut out = Vec::with_capacity((map.width() * map.height()) as usize);
        for y in 0..map.height() {
            for x in 0..map.width() {
                out.push(u8::from(sim.is_visible(GridPos::new(x, y))));
            }
        }
        PackedByteArray::from(out.as_slice())
    }

    pub(crate) fn entities_impl(&mut self) -> Array<Dictionary> {
        let mut out = Array::new();
        let Some(fe) = self.fe.as_mut() else { return out };
        for v in fe.game.sim.entity_views() {
            if !v.visible && !v.is_player {
                continue;
            }
            let mut d = Dictionary::new();
            d.set("id", v.id.0 as i64);
            d.set("x", v.pos.x);
            d.set("y", v.pos.y);
            d.set("glyph", GString::from(v.glyph.to_string()));
            d.set("sprite", GString::from(v.sprite.clone().or(v.kind.clone()).unwrap_or_default()));
            d.set("tags", GString::from(v.sprite_tags.join(",")));
            d.set("palette_index", v.palette_index as i64);
            d.set("is_player", v.is_player);
            d.set("is_creature", v.is_creature);
            d.set("hostile", v.hostile);
            d.set("dead", v.dead);
            d.set("hp", v.health.map_or(-1, |(hp, _)| hp));
            d.set("max_hp", v.health.map_or(-1, |(_, max)| max));
            d.set("role_badge", GString::from(v.role_badge.as_deref().unwrap_or("")));
            d.set("role_title", GString::from(v.role_title.as_deref().unwrap_or("")));
            d.set("footprint", v.footprint_w.max(v.footprint_h).max(1) as i64);
            d.set("intent_badge", GString::from(v.intent_badge.as_deref().unwrap_or("")));
            d.set("elite_quirk", GString::from(v.elite_quirk.as_deref().unwrap_or("")));
            out.push(&d);
        }
        out
    }

    pub(crate) fn overlays_impl(&self) -> Array<Dictionary> {
        let mut out = Array::new();
        let Some(fe) = self.fe.as_ref() else { return out };
        for o in fe.overlay_views() {
            let mut d = Dictionary::new();
            d.set("x", o.pos.x);
            d.set("y", o.pos.y);
            d.set("glyph", GString::from(o.glyph.to_string()));
            d.set("palette_index", o.palette_index as i64);
            d.set("sprite", GString::from(o.sprite.as_deref().unwrap_or("")));
            d.set("banner", GString::from(o.banner.as_deref().unwrap_or("")));
            out.push(&d);
        }
        out
    }

    pub(crate) fn formation_zones_impl(&self) -> Array<Dictionary> {
        let mut out = Array::new();
        let Some(fe) = self.fe.as_ref() else { return out };
        for z in fe.game.sim.formation_zone_views() {
            let mut d = Dictionary::new();
            d.set("x", z.x);
            d.set("y", z.y);
            d.set("radius", z.radius);
            d.set("kind", GString::from(z.kind.as_str()));
            d.set("def_id", GString::from(z.def_id.as_str()));
            d.set("name", GString::from(z.name.as_str()));
            d.set("palette_index", z.palette_index as i64);
            d.set("charges", z.charges as i64);
            d.set("spirit_stones", z.spirit_stones as i64);
            d.set("siphon_qi", z.siphon_qi);
            d.set("hostile", z.hostile);
            d.set("badge", GString::from(z.badge.as_str()));
            let mut links: Array<Vector2i> = Array::new();
            for (lx, ly) in z.links {
                links.push(Vector2i::new(lx, ly));
            }
            d.set("links", links);
            out.push(&d);
        }
        out
    }

    /// Encode a sprite (and optional comma-separated modifier tags) into an index RGBA image
    /// for `palette.gdshader`. Returns empty Dictionary if the sprite doesn't exist.
    pub(crate) fn sprite_index_image_impl(&self, key: GString, tags_csv: GString) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_ref() else { return d };
        let k = key.to_string();
        if k.is_empty() {
            return d;
        }
        let tags: Vec<String> = tags_csv.to_string().split(',').filter(|s| !s.is_empty()).map(str::to_string).collect();
        if let Some((w, h, rgba)) = fe.sprites.index_rgba(&k, &tags) {
            d.set("width", w as i64);
            d.set("height", h as i64);
            d.set("rgba", PackedByteArray::from(rgba.as_slice()));
        }
        d
    }

    pub(crate) fn palette_impl(&self) -> PackedColorArray {
        let Some(fe) = self.fe.as_ref() else { return PackedColorArray::new() };
        let colors: Vec<Color> = fe.game.palette_colors().iter().map(|c| color(*c)).collect();
        PackedColorArray::from(colors.as_slice())
    }

    pub(crate) fn roles_impl(&self) -> Dictionary {
        let Some(fe) = self.fe.as_ref() else { return Dictionary::new() };
        dict_roles(fe.game.palette_roles())
    }

    pub(crate) fn biome_id_impl(&self) -> GString {
        if let Some(fe) = self.fe.as_ref() {
            if fe.game.sim.in_overworld_map() {
                GString::from("__overworld__")
            } else {
                GString::from(fe.game.sim.biome().id.as_str())
            }
        } else {
            GString::from("")
        }
    }

    pub(crate) fn player_pos_impl(&mut self) -> Vector2i {
        self.fe
            .as_mut()
            .and_then(|fe| fe.game.sim.player_pos())
            .map_or(Vector2i::ZERO, |p| Vector2i::new(p.x, p.y))
    }

    pub(crate) fn hud_impl(&mut self) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_mut() else { return d };
        let snap = fe.hud_snapshot();
        d.set("status", GString::from(snap.status.as_str()));
        d.set("status_danger", snap.status_danger);
        d.set("help", GString::from(snap.help.as_str()));
        d.set("info", GString::from(snap.info.as_str()));
        let logs: Vec<GString> = snap.log_lines.iter().map(|s| GString::from(s.as_str())).collect();
        d.set("log_lines", PackedStringArray::from(logs.as_slice()));
        if let Some(p) = fe.game.sim.player() {
            let w = fe.game.sim.world();
            let st = sim_core::martial_arts::active_stance(w, p);
            d.set("martial_stance", GString::from(st.key()));
            d.set("still_charges", sim_core::martial_arts::still_draw_charges(w, p) as i64);
            d.set("swift_momentum", sim_core::martial_arts::swift_momentum_turns(w, p) as i64);
            d.set("orbit_sword", GString::from(sim_core::martial_arts::has_orbiting_flying_sword(w, p).unwrap_or("")));
            d.set("qinggong_vault", sim_core::martial_arts::can_cloud_vault(w, p));
            d.set("qinggong_water", sim_core::swimming::can_skim_water(w, p));
            let top = sim_core::martial_arts::highest_weapon_intent(w, p).map_or_else(String::new, |(k, t, _)| {
                if t > 0 {
                    format!("{} {}", k.label(), sim_core::martial_arts::intent_tier_roman(t))
                } else {
                    String::new()
                }
            });
            d.set("top_intent", GString::from(top.as_str()));
        }
        d
    }

    pub(crate) fn cursor_impl(&self) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_ref() else { return d };
        if let Some((x, y, slot)) = fe.cursor_snapshot() {
            d.set("x", x);
            d.set("y", y);
            d.set("slot", slot as i64);
        }
        d
    }

    pub(crate) fn targeting_overlay_impl(&mut self) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_mut() else { return d };
        if let Some(ov) = fe.targeting_overlay_snapshot() {
            d.set("active", true);
            d.set("range", ov.range as i64);
            d.set("origin_x", ov.origin.0);
            d.set("origin_y", ov.origin.1);
            d.set("effect", GString::from(ov.effect));
            d.set("label", GString::from(ov.label.as_str()));
            let mut cells_i32 = Vec::with_capacity(ov.cells.len() * 2);
            for (cx, cy) in ov.cells {
                cells_i32.push(cx);
                cells_i32.push(cy);
            }
            let mut line_i32 = Vec::with_capacity(ov.line.len() * 2);
            for (lx, ly) in ov.line {
                line_i32.push(lx);
                line_i32.push(ly);
            }
            d.set("cells", PackedInt32Array::from(cells_i32.as_slice()));
            d.set("line", PackedInt32Array::from(line_i32.as_slice()));
        } else {
            d.set("active", false);
        }
        d
    }

    pub(crate) fn menu_impl(&self) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_ref() else { return d };
        if let Some(m) = fe.menu_snapshot() {
            d.set("kind", GString::from(m.kind.as_str()));
            d.set("title", GString::from(m.title.as_str()));
            d.set("x", m.x);
            d.set("y", m.y);
            d.set("width", m.width);
            d.set("row_height", m.row_height);
            d.set("padding", m.padding);
            let mut rows = Array::new();
            for (label, hovered) in m.rows {
                let mut r = Dictionary::new();
                r.set("label", GString::from(label.as_str()));
                r.set("hovered", hovered);
                rows.push(&r);
            }
            d.set("rows", rows);
            if let Some(f) = m.footer {
                d.set("footer", GString::from(f.as_str()));
            }
        }
        d
    }

    pub(crate) fn inventory_panel_impl(&mut self, vw: f32, vh: f32) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_mut() else { return d };
        if let Some(inv) = fe.inventory_snapshot((vw, vh)) {
            d.set("x", inv.x);
            d.set("y", inv.y);
            d.set("width", inv.width);
            d.set("row_height", inv.row_height);
            d.set("padding", inv.padding);
            let mut rows = Array::new();
            for (label, slot) in inv.rows {
                let mut r = Dictionary::new();
                r.set("label", GString::from(label.as_str()));
                r.set("slot", slot as i64);
                rows.push(&r);
            }
            d.set("rows", rows);
        }
        d
    }

    pub(crate) fn profile_panel_impl(&mut self) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_mut() else { return d };
        if let Some(p) = fe.profile_snapshot() {
            d.set("title", GString::from(p.title.as_str()));
            d.set("portrait_size", p.portrait_size as i64);
            d.set("portrait_rgba", PackedByteArray::from(p.portrait_rgba.as_slice()));
            d.set("active_tab", p.active_tab as i64);
            d.set("can_probe", p.can_probe);
            let tab_strs: Vec<GString> = p.tabs.iter().map(|s| GString::from(s.as_str())).collect();
            d.set("tabs", PackedStringArray::from(tab_strs.as_slice()));
            let mut gauges = Array::new();
            for g in p.gauges {
                let mut gd = Dictionary::new();
                gd.set("label", GString::from(g.label.as_str()));
                gd.set("value_text", GString::from(g.value_text.as_str()));
                gd.set("ratio", g.ratio as f64);
                gd.set("slot", g.slot as i64);
                gauges.push(&gd);
            }
            d.set("gauges", gauges);
            d.set("footer", GString::from(p.footer.as_str()));
            let mut lines = Array::new();
            for (text, slot) in p.lines {
                let mut r = Dictionary::new();
                r.set("text", GString::from(text.as_str()));
                r.set("slot", slot as i64);
                lines.push(&r);
            }
            d.set("lines", lines);
        }
        d
    }

    pub(crate) fn end_screen_impl(&mut self) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_mut() else { return d };
        if let Some(e) = fe.end_screen_snapshot() {
            d.set("title", GString::from(e.title.as_str()));
            d.set("title_slot", e.title_slot as i64);
            d.set("footer", GString::from(e.footer.as_str()));
            let lines: Vec<GString> = e.lines.iter().map(|s| GString::from(s.as_str())).collect();
            d.set("lines", PackedStringArray::from(lines.as_slice()));
        }
        d
    }

    pub(crate) fn modal_panel_impl(&mut self) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_mut() else { return d };
        if let Some(m) = fe.modal_snapshot() {
            d.set("title", GString::from(m.title.as_str()));
            d.set("footer", GString::from(m.footer.as_str()));
            let mut lines = Array::new();
            for (text, slot) in m.lines {
                let mut r = Dictionary::new();
                r.set("text", GString::from(text.as_str()));
                r.set("slot", slot as i64);
                lines.push(&r);
            }
            d.set("lines", lines);
        }
        d
    }

    pub(crate) fn hud_json_impl(&mut self) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from("{}");
        };
        let s = fe.hud_snapshot();
        let player_hud = fe.game.sim.player_hud_summary();
        let time = fe.game.sim.time();
        let day_text = format!("Day {} · {} (T{})", time.day(), time.time_of_day().label(), time.ticks);
        let location_text = format!(
            "{} ({}) · F{}/{}",
            fe.game.sim.zone_name(),
            fe.game.sim.biome().name,
            fe.game.sim.current_floor() + 1,
            fe.game.sim.floor_count()
        );
        let (mut name, mut realm_stage, mut wallet_text, mut beauty_text, mut sanity_label, mut hygiene_label) =
            (String::new(), String::new(), String::from("0c"), String::new(), String::from("Lucid"), String::from("Clean"));
        let (mut hp, mut hp_max, mut qi, mut qi_max, mut progress, mut progress_max) = (0, 0, 0, 0, 0u32, 1u32);
        let (mut sanity, mut hygiene) = (90u8, 85u8);
        let mut hotbar = Vec::new();
        if let Some((player_ent, player_name, player_hp)) = player_hud {
            name = player_name;
            let (chp, mhp) = player_hp.unwrap_or((0, 0));
            hp = chp;
            hp_max = mhp;
            if let Some(c) = fe.game.sim.cultivation(player_ent) {
                realm_stage = c.stage_label;
                qi = c.qi;
                qi_max = c.max_qi;
                progress = c.progress;
                progress_max = c.progress_required.max(1);
                for t in c.techniques.into_iter().take(8) {
                    hotbar.push(format!("{} [{}]", t.slot + 1, t.name));
                }
            }
            if let Some(w) = fe.game.sim.wallet(player_ent) {
                wallet_text = w.short_label();
            }
            if let Some(ps) = fe.game.sim.world().get::<sim_core::persona_stats::PersonaStats>(player_ent).copied() {
                let veiled = sim_core::persona_stats::is_face_veiled(fe.game.sim.world(), player_ent);
                let imm = sim_core::persona_stats::is_immortal_tier(fe.game.sim.world(), player_ent);
                beauty_text = sim_core::persona_stats::beauty_label(&ps, veiled, imm);
                sanity = ps.sanity;
                sanity_label = sim_core::persona_stats::sanity_label(ps.sanity).to_string();
                hygiene = ps.hygiene;
                hygiene_label = sim_core::persona_stats::hygiene_label(ps.hygiene).to_string();
            }
        }
        let touch_ctx = fe.touch_context();
        let (martial_stance, still_charges, swift_momentum, orbit_sword, qinggong_vault, qinggong_water, top_intent) =
            if let Some(p) = fe.game.sim.player() {
                let w = fe.game.sim.world();
                let st = sim_core::martial_arts::active_stance(w, p);
                let top = sim_core::martial_arts::highest_weapon_intent(w, p).map_or_else(String::new, |(k, t, _)| {
                    if t > 0 {
                        format!("{} {}", k.label(), sim_core::martial_arts::intent_tier_roman(t))
                    } else {
                        String::new()
                    }
                });
                (
                    st.key().to_string(),
                    sim_core::martial_arts::still_draw_charges(w, p),
                    sim_core::martial_arts::swift_momentum_turns(w, p),
                    sim_core::martial_arts::has_orbiting_flying_sword(w, p).unwrap_or("").to_string(),
                    sim_core::martial_arts::can_cloud_vault(w, p),
                    sim_core::swimming::can_skim_water(w, p),
                    top,
                )
            } else {
                ("still".to_string(), 0, 0, String::new(), false, false, String::new())
            };
        let vm = HudVm {
            status: s.status,
            status_danger: s.status_danger,
            help: s.help,
            info: s.info,
            log_lines: s.log_lines,
            name,
            realm_stage,
            hp,
            hp_max,
            qi,
            qi_max,
            progress,
            progress_max,
            wallet_text,
            location_text,
            day_text,
            beauty_text,
            sanity,
            sanity_label,
            hygiene,
            hygiene_label,
            hotbar,
            adjacent_npc_name: touch_ctx.adjacent_npc_name,
            adjacent_object_name: touch_ctx.adjacent_object_name,
            ground_item_count: touch_ctx.ground_item_count,
            stairs_label: touch_ctx.stairs_label,
            can_cancel: touch_ctx.can_cancel,
            has_pending_tap: touch_ctx.pending_tap.is_some(),
            pending_tap_x: touch_ctx.pending_tap.map_or(0, |p| p.x),
            pending_tap_y: touch_ctx.pending_tap.map_or(0, |p| p.y),
            look_mode: fe.ui.mode == frontend::ui::InputMode::Look,
            targeting_mode: matches!(fe.ui.mode, frontend::ui::InputMode::Targeting(_)),
            studio_unlocks: fe.game.sim.hud_studio_unlocks(),
            martial_stance,
            still_charges,
            swift_momentum,
            orbit_sword,
            qinggong_vault,
            qinggong_water,
            top_intent,
            teahouse_drink_label: fe.game.sim.teahouse().active_drink_label(),
            teahouse_drink_turns: fe.game.sim.teahouse().drink_turns_left,
            teahouse_hooks_count: fe.game.sim.teahouse().hooks.len(),
        };
        GString::from(serde_json::to_string(&vm).unwrap_or_else(|_| "{}".to_string()).as_str())
    }

    pub(crate) fn menu_json_impl(&self) -> GString {
        let vm = match self.fe.as_ref().and_then(|fe| fe.menu_snapshot()) {
            Some(m) => MenuVm {
                active: true,
                kind: m.kind,
                title: m.title,
                x: m.x,
                y: m.y,
                width: m.width,
                row_height: m.row_height,
                padding: m.padding,
                footer: m.footer,
                rows: m.rows.into_iter().map(|(label, hovered)| MenuRowVm { label, hovered }).collect(),
                all_rows: m.all_rows.into_iter().map(|(label, hovered)| MenuRowVm { label, hovered }).collect(),
            },
            None => MenuVm {
                active: false,
                kind: String::new(),
                title: String::new(),
                x: 0.0,
                y: 0.0,
                width: 0.0,
                row_height: 0.0,
                padding: 0.0,
                footer: None,
                rows: Vec::new(),
                all_rows: Vec::new(),
            },
        };
        GString::from(serde_json::to_string(&vm).unwrap_or_else(|_| "{}".to_string()).as_str())
    }

    pub(crate) fn inventory_panel_json_impl(&mut self, vw: f32, vh: f32) -> GString {
        let vm = match self.fe.as_mut().and_then(|fe| fe.inventory_snapshot((vw, vh))) {
            Some(inv) => InventoryVm {
                active: true,
                x: inv.x,
                y: inv.y,
                width: inv.width,
                row_height: inv.row_height,
                padding: inv.padding,
                rows: inv.rows.into_iter().map(|(label, slot)| InventoryRowVm { label, slot }).collect(),
            },
            None => InventoryVm {
                active: false,
                x: 0.0,
                y: 0.0,
                width: 0.0,
                row_height: 0.0,
                padding: 0.0,
                rows: Vec::new(),
            },
        };
        GString::from(serde_json::to_string(&vm).unwrap_or_else(|_| "{}".to_string()).as_str())
    }

    pub(crate) fn set_window_position_impl(&mut self, kind: GString, x: f32, y: f32, vw: f32, vh: f32) {
        if let Some(fe) = self.fe.as_mut() {
            fe.set_window_position(&kind.to_string(), x, y, vw, vh);
        }
    }

    pub(crate) fn profile_portrait_rgba_impl(&mut self) -> PackedByteArray {
        self.fe
            .as_mut()
            .and_then(|fe| fe.profile_snapshot())
            .map_or_else(PackedByteArray::new, |p| PackedByteArray::from(p.portrait_rgba.as_slice()))
    }

    pub(crate) fn profile_panel_json_impl(&mut self) -> GString {
        let vm = match self.fe.as_mut().and_then(|fe| fe.profile_snapshot()) {
            Some(p) => ProfileVm {
                active: true,
                title: p.title,
                portrait_size: p.portrait_size,
                active_tab: p.active_tab,
                can_probe: p.can_probe,
                tabs: p.tabs,
                gauges: p
                    .gauges
                    .into_iter()
                    .map(|g| GaugeVm {
                        label: g.label,
                        value_text: g.value_text,
                        ratio: g.ratio,
                        slot: g.slot,
                    })
                    .collect(),
                footer: p.footer,
                lines: p.lines.into_iter().map(|(text, slot)| TextSlotVm { text, slot }).collect(),
            },
            None => ProfileVm {
                active: false,
                title: String::new(),
                portrait_size: 0,
                active_tab: 0,
                can_probe: false,
                tabs: Vec::new(),
                gauges: Vec::new(),
                footer: String::new(),
                lines: Vec::new(),
            },
        };
        GString::from(serde_json::to_string(&vm).unwrap_or_else(|_| "{}".to_string()).as_str())
    }

    pub(crate) fn end_screen_json_impl(&mut self) -> GString {
        let vm = match self.fe.as_mut().and_then(|fe| fe.end_screen_snapshot()) {
            Some(e) => EndScreenVm {
                active: true,
                title: e.title,
                title_slot: e.title_slot,
                footer: e.footer,
                lines: e.lines,
            },
            None => EndScreenVm {
                active: false,
                title: String::new(),
                title_slot: 0,
                footer: String::new(),
                lines: Vec::new(),
            },
        };
        GString::from(serde_json::to_string(&vm).unwrap_or_else(|_| "{}".to_string()).as_str())
    }

    pub(crate) fn modal_panel_json_impl(&mut self) -> GString {
        let vm = match self.fe.as_mut().and_then(|fe| fe.modal_snapshot()) {
            Some(m) => ModalVm {
                active: true,
                title: m.title,
                footer: m.footer,
                lines: m.lines.into_iter().map(|(text, slot)| TextSlotVm { text, slot }).collect(),
            },
            None => ModalVm {
                active: false,
                title: String::new(),
                footer: String::new(),
                lines: Vec::new(),
            },
        };
        GString::from(serde_json::to_string(&vm).unwrap_or_else(|_| "{}".to_string()).as_str())
    }

    pub(crate) fn tutorial_chapters_json_impl(&self) -> GString {
        let mobile = self.fe.as_ref().is_some_and(|fe| fe.ui.touch_mode);
        self.tutorial_chapters_json_for(mobile)
    }

    pub(crate) fn tutorial_chapters_json_for_impl(&self, mobile: bool) -> GString {
        let list: Vec<TutorialChapterVm> = sim_core::tutorial::tutorial_chapters_for(mobile)
            .into_iter()
            .map(|c| TutorialChapterVm {
                chapter: c.chapter,
                track: c.track,
                track_order: c.track_order,
                title: c.title.to_string(),
                difficulty: c.difficulty.to_string(),
                summary: c.summary.to_string(),
                live_example: c.live_example.to_string(),
                can_continue_sandbox: c.can_continue_sandbox,
                steps: c.steps.iter().map(|s| (*s).to_string()).collect(),
            })
            .collect();
        GString::from(serde_json::to_string(&list).unwrap_or_else(|_| "[]".to_string()).as_str())
    }

    pub(crate) fn tutorial_ui_json_impl(&mut self) -> GString {
        let vm = match self.fe.as_mut() {
            Some(fe) => {
                let s = fe.game.sim.tutorial_ui_snapshot_for(fe.ui.touch_mode);
                let (has_target_tile, target_x, target_y) = s
                    .target_tile
                    .map_or((false, 0, 0), |(x, y)| (true, x, y));
                let jit_tip = if (!s.active || s.completed) && !s.academy_mode {
                    fe.game.sim.evaluate_jit_tip().map(|t| JitDaoTipVm {
                        id: t.id.to_string(),
                        title: t.title.to_string(),
                        body: t.body.to_string(),
                        compendium_cat: t.compendium_cat,
                        compendium_query: t.compendium_query.to_string(),
                    })
                } else {
                    None
                };
                let (guide_window, guide_tab, guide_control, guide_callout) = match s.window_guide {
                    Some(g) => (g.window_id, g.tab_id, g.control_id, g.callout_text),
                    None => (String::new(), String::new(), String::new(), String::new()),
                };
                TutorialUiVm {
                    active: s.active,
                    academy_mode: s.academy_mode,
                    chapter: s.chapter,
                    chapter_title: s.chapter_title,
                    completed: s.completed,
                    can_continue_sandbox: s.can_continue_sandbox,
                    safe_practice: s.safe_practice,
                    step_index: s.step_index,
                    step_total: s.step_total,
                    step_title: s.step_title,
                    objective: s.objective,
                    worked_example: s.worked_example,
                    has_target_tile,
                    target_x,
                    target_y,
                    target_tile_label: s.target_tile_label,
                    target_hud_action: s.target_hud_action,
                    guide_window,
                    guide_tab,
                    guide_control,
                    guide_callout,
                    jit_tip,
                }
            }
            None => TutorialUiVm {
                active: false,
                academy_mode: false,
                chapter: 1,
                chapter_title: String::new(),
                completed: false,
                can_continue_sandbox: false,
                safe_practice: false,
                step_index: 0,
                step_total: 0,
                step_title: String::new(),
                objective: String::new(),
                worked_example: String::new(),
                has_target_tile: false,
                target_x: 0,
                target_y: 0,
                target_tile_label: String::new(),
                target_hud_action: String::new(),
                guide_window: String::new(),
                guide_tab: String::new(),
                guide_control: String::new(),
                guide_callout: String::new(),
                jit_tip: None,
            },
        };
        GString::from(serde_json::to_string(&vm).unwrap_or_else(|_| "{}".to_string()).as_str())
    }

    pub(crate) fn set_tutorial_safe_practice_impl(&mut self, enabled: bool) {
        if let Some(fe) = self.fe.as_mut() {
            fe.game.sim.set_tutorial_safe_practice(enabled);
            fe.game.revision += 1;
            fe.ui.revision += 1;
        }
    }

    pub(crate) fn continue_tutorial_in_sandbox_impl(&mut self) {
        if let Some(fe) = self.fe.as_mut() {
            fe.game.sim.continue_tutorial_in_sandbox();
            fe.game.revision += 1;
            fe.ui.revision += 1;
        }
    }

    pub(crate) fn skip_tutorial_step_impl(&mut self) -> bool {
        let Some(fe) = self.fe.as_mut() else { return false };
        let ok = fe.game.sim.skip_tutorial_step();
        if ok {
            fe.game.revision += 1;
            fe.ui.revision += 1;
        }
        ok
    }

    pub(crate) fn replay_tutorial_chapter_impl(&mut self) {
        if let Some(fe) = self.fe.as_mut() {
            fe.game.sim.replay_tutorial_chapter();
            fe.game.revision += 1;
            fe.ui.revision += 1;
        }
    }

    pub(crate) fn dismiss_jit_tip_impl(&mut self, tip_id: GString) {
        if let Some(fe) = self.fe.as_mut() {
            fe.game.sim.dismiss_jit_tip(&tip_id.to_string());
            fe.game.revision += 1;
            fe.ui.revision += 1;
        }
    }

    pub(crate) fn sync_dismissed_jit_tips_impl(&mut self, ids: PackedStringArray) {
        if let Some(fe) = self.fe.as_mut() {
            let list: Vec<String> = ids.as_slice().iter().map(|s| s.to_string()).collect();
            fe.game.sim.sync_dismissed_jit_tips(&list);
            fe.ui.revision += 1;
        }
    }

    pub(crate) fn dao_compendium_json_impl(&self, category: i32, query: GString) -> GString {
        let q = query.to_string();
        let ql = q.trim().to_ascii_lowercase();
        let mut entries: Vec<CompendiumEntryVm> = if category == 7 {
            Vec::new()
        } else {
            sim_core::tutorial::query_dao_compendium(category, &q)
                .into_iter()
                .map(|e| CompendiumEntryVm {
                    category: e.category,
                    title: e.title.to_string(),
                    hotkeys: e.hotkeys.to_string(),
                    summary: e.summary.to_string(),
                    worked_example: e.worked_example.to_string(),
                })
                .collect()
        };
        if category == 7 || (category <= 0 && !ql.is_empty()) {
            let discovered_myths = self.fe.as_ref().and_then(|fe| {
                fe.game
                    .sim
                    .world()
                    .get_resource::<sim_core::lore_codex::LoreCodexState>()
            });
            for m in &sim_core::lore_codex::HANDCRAFTED_MYTHS {
                if !ql.is_empty()
                    && !m.title.to_ascii_lowercase().contains(&ql)
                    && !m.summary.to_ascii_lowercase().contains(&ql)
                    && !m.era.to_ascii_lowercase().contains(&ql)
                {
                    continue;
                }
                let tag = if discovered_myths.is_some_and(|lc| lc.discovered_myth_ids.contains(m.id)) {
                    "Discovered in-world"
                } else {
                    "Foundational Myth"
                };
                entries.push(CompendiumEntryVm {
                    category: 7,
                    title: m.title.to_string(),
                    hotkeys: format!("{} · {tag}", m.era),
                    summary: m.summary.to_string(),
                    worked_example: "Read ancient steles, shattered sect plaques & temple murals to uncover seed-specific chronicles.".to_string(),
                });
            }
            if let Some(lc) = discovered_myths {
                for ins in lc.discovered_inscriptions.iter().rev() {
                    if !ql.is_empty()
                        && !ins.title.to_ascii_lowercase().contains(&ql)
                        && !ins.text.to_ascii_lowercase().contains(&ql)
                    {
                        continue;
                    }
                    entries.push(CompendiumEntryVm {
                        category: 7,
                        title: ins.title.clone(),
                        hotkeys: format!("{} · {} · Day {}", ins.era, ins.spin.label(), ins.day + 1),
                        summary: ins.text.clone(),
                        worked_example: format!("Recorded at [{}, {}] from this world's history.", ins.x, ins.y),
                    });
                }
            }
        }
        let mobile = self.fe.as_ref().is_some_and(|fe| fe.ui.touch_mode);
        let control_groups = if category <= 0 || category == 8 {
            frontend::ui::controls_catalog_json(mobile, &q)
        } else {
            serde_json::Value::Array(Vec::new())
        };
        if category == 8 {
            entries.clear();
        }
        let controls = if category <= 0 {
            let ql = q.trim().to_ascii_lowercase();
            let mut combined = Vec::new();
            if mobile {
                for line in [
                    "Touch HUD & Mobile Controls:",
                    "  8-Way D-Pad    Walk step-by-step (center dot waits a turn)",
                    "  Quick Pills    Talk / NPC Menu / Use / Get / Stairs / Here / Back",
                    "  Tap Adjacent   Talk to villagers, strike enemies, harvest/use props",
                    "  Tap Distant    Preview tile (tap again to confirm walk)",
                    "  Tap-and-Hold   Right-click context menu (or 2-finger quick tap)",
                    "  1-Finger Drag  Pan camera or scroll open menu; 2-Finger Pinch: Zoom",
                    "  Drag Bars      Grab top grip bar on Crafting/Inv/Modals to move windows",
                    "",
                ] {
                    combined.push((line.to_string(), 29u8));
                }
            }
            let modal = frontend::ui::build_controls_modal(29, 30, 10);
            combined.extend(modal.lines);
            combined
                .into_iter()
                .filter(|(text, _)| ql.is_empty() || text.to_ascii_lowercase().contains(&ql))
                .map(|(text, slot)| TextSlotVm { text, slot })
                .collect()
        } else {
            Vec::new()
        };
        let vm = DaoCompendiumVm { category, query: q, entries, controls, control_groups };
        GString::from(serde_json::to_string(&vm).unwrap_or_else(|_| "{}".to_string()).as_str())
    }

    pub(crate) fn world_atlas_render_impl(
        &mut self,
        overlay_mode: i32,
        spotlight_faction: GString,
        show_roads: bool,
        show_fog: bool,
    ) -> Dictionary {
        use sim_core::worldgen::{ClimateProvince, OverworldTerrain};
        use sim_core::world_sim::SiteKind;
        use std::collections::{BTreeMap, BTreeSet};
        let mut d = Dictionary::new();
        if let Some(fe) = self.fe.as_mut()
            && fe.game.sim.tutorial_state().active
            && fe.game.sim.tutorial_ui_milestone("world_atlas")
        {
            fe.ui.revision = fe.ui.revision.saturating_add(1);
        }
        let Some(fe) = self.fe.as_ref() else { return d };
        let sim = &fe.game.sim;
        let ws = sim.world_state();
        let (w, h) = (ws.grid.width(), ws.grid.height());
        if w <= 0 || h <= 0 {
            return d;
        }
        let (px, py) = ws.player_overworld_pos();
        let cur_prov = ws.grid.province_at(px, py);
        let cur_ter = ws.grid.get(px, py);
        let has_skiff = sim.player_has_skiff();
        let has_mount = sim.player_has_mount();
        let spot_fac = spotlight_faction.to_string();
        let player_fac = sim
            .sect_politics()
            .enrolled_faction
            .clone()
            .or_else(|| {
                let st = sim.world().get_resource::<sim_core::sect::SectState>()?;
                st.founded.then(|| st.faction.clone())
            })
            .unwrap_or_default();

        let fac_color = sim_core::regional_factions::faction_heraldic_rgb;
        let intel = sim.atlas_intel();
        let world_seed = sim.world().resource::<sim_core::rng::WorldSeed>().0;

        // Great Powers (+ player/custom sects) show rough borders from Turn 1.
        // Regional Minor Factions & bandit dens reveal via rumors, signposts, Sense, or exploration.
        let is_site_explored = |x: i32, y: i32| -> bool {
            ws.overworld_explored
                .get(y as usize)
                .and_then(|r| r.as_bytes().get(x as usize))
                .is_some_and(|&b| b == b'1' || b == b'#')
        };
        let quest_coords: BTreeSet<(i32, i32)> = sim
            .quest_log()
            .quests
            .iter()
            .filter_map(|q| q.target_coords)
            .collect();
        let is_well_known_site = |s: &sim_core::world_sim::OverworldSite| -> bool {
            sim_core::atlas_intel::is_faction_site_known_on_atlas(
                s,
                ws,
                intel,
                &quest_coords,
                &player_fac,
            )
        };

        let cur_world_id = sim.immortal_state().current_world.as_str();
        let sim_rev = fe.game.revision;
        let cache_hit = overlay_mode == 1
            && self.territory_cache.as_ref().is_some_and(|c| {
                c.sim_rev == sim_rev
                    && c.world_id == cur_world_id
                    && c.world_seed == world_seed
                    && c.grid_dims == (w, h)
            });

        if overlay_mode == 1 && !cache_hit {
            let mut fac_ids: Vec<String> = Vec::new();
            let mut fac_index: BTreeMap<&str, usize> = BTreeMap::new();
            let mut fac_hq: BTreeMap<String, (i32, i32, String, usize)> = BTreeMap::new();
            let mut terr_sources: Vec<sim_core::regional_factions::TerritorySource> = Vec::new();
            let mut war_pairs: BTreeSet<(usize, usize)> = BTreeSet::new();
            for s in &ws.sites {
                if s.faction.is_empty() || !is_well_known_site(s) {
                    continue;
                }
                let fidx = if let Some(&i) = fac_index.get(s.faction.as_str()) {
                    i
                } else {
                    let i = fac_ids.len();
                    fac_ids.push(s.faction.clone());
                    fac_index.insert(s.faction.as_str(), i);
                    i
                };
                let eff_pwr = sim.effective_faction_power(&s.faction);
                let is_minor = sim_core::regional_factions::is_regional_minor_faction(&s.faction);
                let budget = sim_core::regional_factions::site_influence_budget(s, eff_pwr, is_minor);
                terr_sources.push(sim_core::regional_factions::TerritorySource {
                    x: s.x,
                    y: s.y,
                    footprint: s.footprint.clone(),
                    budget,
                    fac_idx: fidx,
                });
                let entry = fac_hq.entry(s.faction.clone()).or_insert((s.x, s.y, s.name.clone(), 0));
                entry.3 += 1;
                if matches!(s.kind, SiteKind::ImperialCapital | SiteKind::Sect) {
                    entry.0 = s.x;
                    entry.1 = s.y;
                    entry.2 = s.name.clone();
                }
            }
            for (fid, fdata) in &ws.factions {
                if let Some(&ai) = fac_index.get(fid.as_str()) {
                    for opp in &fdata.wars {
                        if let Some(&bi) = fac_index.get(opp.as_str()) {
                            war_pairs.insert((ai.min(bi), ai.max(bi)));
                        }
                    }
                }
            }
            for p in &sim.diplomacy().pacts {
                if matches!(p.kind, sim_core::faction_wars::TreatyKind::War | sim_core::faction_wars::TreatyKind::Hostile)
                    && let (Some(&ai), Some(&bi)) = (fac_index.get(p.faction_a.as_str()), fac_index.get(p.faction_b.as_str()))
                {
                    war_pairs.insert((ai.min(bi), ai.max(bi)));
                }
            }
            let owner_grid = sim_core::regional_factions::compute_natural_territory_grid(&ws.grid, &terr_sources, world_seed);
            self.territory_cache = Some(crate::TerritoryGridCache {
                sim_rev,
                world_id: cur_world_id.to_string(),
                world_seed,
                grid_dims: (w, h),
                fac_ids,
                fac_hq,
                war_pairs,
                owner_grid,
            });
        }
        let tc = if overlay_mode == 1 {
            self.territory_cache.as_ref()
        } else {
            None
        };

        let secret_realms: Vec<(i32, i32)> = if overlay_mode == 2 {
            ws.sites
                .iter()
                .filter(|s| s.kind == SiteKind::SecretRealm)
                .map(|s| (s.x, s.y))
                .collect()
        } else {
            Vec::new()
        };

        let vein_grid: Vec<i32> = if overlay_mode == 2 {
            let mut vg = vec![0i32; (w * h) as usize];
            for &(dx, dy, _) in &ws.dongfu_parcels {
                let tier = sim_core::dongfu::dongfu_vein_tier_at(ws, dx, dy) as i32;
                let mult = 1 + tier;
                let rad = (9 + tier * 2).min(17);
                for yy in (dy - rad).max(0)..=(dy + rad).min(h - 1) {
                    for xx in (dx - rad).max(0)..=(dx + rad).min(w - 1) {
                        let md = (xx - dx).abs().max((yy - dy).abs());
                        vg[(yy * w + xx) as usize] += (rad + 1 - md) * (5 + mult);
                    }
                }
            }
            for &(sx, sy) in &secret_realms {
                for yy in (sy - 11).max(0)..=(sy + 11).min(h - 1) {
                    for xx in (sx - 11).max(0)..=(sx + 11).min(w - 1) {
                        let md = (xx - sx).abs().max((yy - sy).abs());
                        vg[(yy * w + xx) as usize] += (12 - md) * 4;
                    }
                }
            }
            vg
        } else {
            Vec::new()
        };

        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let t = ws.grid.get(x, y);
                let prov = ws.grid.province_at(x, y);
                let col: [u8; 3] = match overlay_mode {
                    1 => {
                        let pcol = prov.atlas_rgba();
                        let terr_tint: [u8; 3] = match t {
                            OverworldTerrain::River => [46u8, 114, 168],
                            OverworldTerrain::DeepWater => [22u8, 56, 94],
                            OverworldTerrain::Road if show_roads => [198u8, 168, 108],
                            OverworldTerrain::HighPeaks | OverworldTerrain::SnowPeaks => [156, 166, 178],
                            OverworldTerrain::BambooForest => [48, 86, 62],
                            OverworldTerrain::SpiritMarsh => [42, 70, 62],
                            _ => [(pcol[0] as u16 / 2 + 24) as u8, (pcol[1] as u16 / 2 + 26) as u8, (pcol[2] as u16 / 2 + 24) as u8],
                        };
                        let owner = tc.and_then(|c| c.owner_grid[(y * w + x) as usize]);
                        let mut c = if let (Some(c), Some(fidx)) = (tc, owner) {
                            let fid = &c.fac_ids[fidx];
                            let base = fac_color(fid);
                            let mut is_border = false;
                            let mut is_war_front = false;
                            for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                                if nx >= 0 && ny >= 0 && nx < w && ny < h {
                                    let nb = c.owner_grid[(ny * w + nx) as usize];
                                    if nb != Some(fidx) {
                                        is_border = true;
                                        if let Some(nf) = nb
                                            && c.war_pairs.contains(&(fidx.min(nf), fidx.max(nf)))
                                        {
                                            is_war_front = true;
                                        }
                                    }
                                }
                            }
                            let dim = if !spot_fac.is_empty() && *fid != spot_fac { 42u16 } else { 100u16 };
                            if is_war_front {
                                if (x + y) % 2 == 0 { [255, 72, 64] } else { [255, 216, 76] }
                            } else if is_border {
                                if t == OverworldTerrain::Road && show_roads {
                                    let bh_r = base[0].saturating_add(75) as u16;
                                    let bh_g = base[1].saturating_add(75) as u16;
                                    let bh_b = base[2].saturating_add(75) as u16;
                                    [
                                        (((216u16 * 58 + bh_r * 42) / 100) * dim / 100) as u8,
                                        (((186u16 * 58 + bh_g * 42) / 100) * dim / 100) as u8,
                                        (((120u16 * 58 + bh_b * 42) / 100) * dim / 100) as u8,
                                    ]
                                } else {
                                    [
                                        ((base[0].saturating_add(75) as u16) * dim / 100) as u8,
                                        ((base[1].saturating_add(75) as u16) * dim / 100) as u8,
                                        ((base[2].saturating_add(75) as u16) * dim / 100) as u8,
                                    ]
                                }
                            } else {
                                let w_fac = if (t == OverworldTerrain::Road && show_roads)
                                    || matches!(t, OverworldTerrain::River | OverworldTerrain::DeepWater)
                                {
                                    26u16
                                } else {
                                    48u16
                                };
                                let w_ter = 100 - w_fac;
                                let r = (base[0] as u16 * w_fac + terr_tint[0] as u16 * w_ter) / 100;
                                let g = (base[1] as u16 * w_fac + terr_tint[1] as u16 * w_ter) / 100;
                                let b = (base[2] as u16 * w_fac + terr_tint[2] as u16 * w_ter) / 100;
                                [(r * dim / 100) as u8, (g * dim / 100) as u8, (b * dim / 100) as u8]
                            }
                        } else {
                            terr_tint
                        };
                        if show_fog && owner.is_none() && !is_site_explored(x, y) {
                            c = [(c[0] as u16 * 56 / 100) as u8, (c[1] as u16 * 56 / 100) as u8, (c[2] as u16 * 60 / 100) as u8];
                        }
                        c
                    }
                    2 => {
                        // Spirit-vein density heat map.
                        let mut vein = match prov {
                            ClimateProvince::CentralJadePlains | ClimateProvince::SunderedHeavenfallBadlands => 35i32,
                            ClimateProvince::NorthernFrozenPeaks | ClimateProvince::EasternDragonSea => 25,
                            _ => 18,
                        };
                        if t == OverworldTerrain::SpiritValley {
                            vein += 65;
                        } else if t == OverworldTerrain::Road {
                            vein += 12;
                        } else if t == OverworldTerrain::DeepWater {
                            vein = 12;
                        }
                        vein += vein_grid[(y * w + x) as usize];
                        let heat = vein.clamp(0, 100) as f32 / 100.0;
                        [
                            (22.0 + heat * 96.0) as u8,
                            (34.0 + heat * 192.0) as u8,
                            (48.0 + heat * 176.0) as u8,
                        ]
                    }
                    3 => {
                        // Landmarks, Teleport Arrays & Exploration fog.
                        let explored_row = ws.overworld_explored.get(y as usize);
                        let seen = explored_row
                            .and_then(|r| r.as_bytes().get(x as usize))
                            .is_some_and(|&b| b == b'1' || b == b'#');
                        let pcol = prov.atlas_rgba();
                        let base = match t {
                            OverworldTerrain::DeepWater => [26u8, 66, 108],
                            OverworldTerrain::River => [46, 104, 152],
                            OverworldTerrain::Road => [186, 156, 98],
                            OverworldTerrain::HighPeaks | OverworldTerrain::SnowPeaks => [182, 192, 204],
                            OverworldTerrain::SpiritValley => [78, 212, 184],
                            _ => [pcol[0], pcol[1], pcol[2]],
                        };
                        if seen {
                            base
                        } else {
                            [base[0] / 3, base[1] / 3, base[2] / 3]
                        }
                    }
                    _ => {
                        // Terrain & 6 Macro-Provinces.
                        let pcol = prov.atlas_rgba();
                        let mut c = match t {
                            OverworldTerrain::DeepWater => [24u8, 68, 114],
                            OverworldTerrain::River => [52, 124, 178],
                            OverworldTerrain::Road if show_roads => [198, 168, 108],
                            OverworldTerrain::Road => [pcol[0], pcol[1], pcol[2]],
                            OverworldTerrain::SpiritValley => [78, 218, 192],
                            OverworldTerrain::SnowPeaks => [226, 236, 246],
                            OverworldTerrain::HighPeaks => [146, 152, 162],
                            OverworldTerrain::Hills => [
                                ((pcol[0] as u16 + 116) / 2) as u8,
                                ((pcol[1] as u16 + 112) / 2) as u8,
                                ((pcol[2] as u16 + 96) / 2) as u8,
                            ],
                            OverworldTerrain::BambooForest => [
                                (pcol[0] as f32 * 0.65) as u8,
                                ((pcol[1] as u16 + 128) / 2) as u8,
                                (pcol[2] as f32 * 0.72) as u8,
                            ],
                            OverworldTerrain::SpiritMarsh => [
                                (pcol[0] as f32 * 0.72) as u8,
                                ((pcol[1] as u16 + 98) / 2) as u8,
                                ((pcol[2] as u16 + 124) / 2) as u8,
                            ],
                            OverworldTerrain::Plains => [pcol[0], pcol[1], pcol[2]],
                        };
                        if show_fog && !is_site_explored(x, y) {
                            c = [(c[0] as u16 * 70 / 100) as u8, (c[1] as u16 * 70 / 100) as u8, (c[2] as u16 * 74 / 100) as u8];
                        }
                        c
                    }
                };
                let idx = ((y * w + x) * 4) as usize;
                rgba[idx] = col[0];
                rgba[idx + 1] = col[1];
                rgba[idx + 2] = col[2];
                rgba[idx + 3] = 255;
            }
        }
        for &(dx, dy, _) in &ws.dongfu_parcels {
            if (0..w).contains(&dx) && (0..h).contains(&dy) {
                let idx = ((dy * w + dx) * 4) as usize;
                rgba[idx] = 242;
                rgba[idx + 1] = 206;
                rgba[idx + 2] = 92;
                rgba[idx + 3] = 255;
            }
        }

        let mut paint_marker = |mx: i32, my: i32, rad: i32, col: [u8; 3]| {
            for dy in -rad..=rad {
                for dx in -rad..=rad {
                    let (nx, ny) = (mx + dx, my + dy);
                    if (0..w).contains(&nx) && (0..h).contains(&ny) {
                        let k = ((ny * w + nx) * 4) as usize;
                        rgba[k] = col[0];
                        rgba[k + 1] = col[1];
                        rgba[k + 2] = col[2];
                        rgba[k + 3] = 255;
                    }
                }
            }
        };

        let mut sites_arr = Array::new();
        let mut factions_arr = Array::new();
        if overlay_mode == 1 {
            // Stamp visible HQ emblems for well-known powers + discovered strongholds.
            for s in &ws.sites {
                if !is_well_known_site(s) {
                    continue;
                }
                match s.kind {
                    SiteKind::ImperialCapital => {
                        paint_marker(s.x, s.y, 0, [255, 220, 74]);
                    }
                    SiteKind::Sect => {
                        paint_marker(s.x, s.y, 0, fac_color(&s.faction));
                    }
                    SiteKind::BanditFortress if s.discovered => {
                        paint_marker(s.x, s.y, 0, [255, 68, 72]);
                    }
                    _ => {}
                }
            }
            let dip = sim.diplomacy();
            if let Some(tc) = tc {
            for fid in &tc.fac_ids {
                let fc = fac_color(fid);
                let fdata = ws.factions.get(fid);
                let fname = fdata
                    .map(|f| f.name.clone())
                    .unwrap_or_else(|| fid.replace('_', " "));
                let fpower = sim.effective_faction_power(fid);
                let ftier = sim_core::regional_factions::faction_tier_label(fid);
                let (hx, hy, hname, scnt) = tc.fac_hq.get(fid).cloned().unwrap_or((0, 0, String::new(), 0));
                let status = if !player_fac.is_empty() && *fid == player_fac {
                    "YOUR SECT"
                } else if dip.pacts.iter().any(|p| {
                    ((p.faction_a == *fid && p.faction_b == player_fac)
                        || (p.faction_b == *fid && p.faction_a == player_fac))
                        && matches!(p.kind, sim_core::faction_wars::TreatyKind::War)
                }) || fdata.is_some_and(|f| f.wars.contains(&player_fac)) {
                    "WAR"
                } else if dip.pacts.iter().any(|p| {
                    ((p.faction_a == *fid && p.faction_b == player_fac)
                        || (p.faction_b == *fid && p.faction_a == player_fac))
                        && matches!(p.kind, sim_core::faction_wars::TreatyKind::Hostile)
                }) {
                    "HOSTILE"
                } else if dip.pacts.iter().any(|p| {
                    ((p.faction_a == *fid && p.faction_b == player_fac)
                        || (p.faction_b == *fid && p.faction_a == player_fac))
                        && matches!(
                            p.kind,
                            sim_core::faction_wars::TreatyKind::Alliance
                                | sim_core::faction_wars::TreatyKind::MarriageTreaty
                        )
                }) {
                    "ALLY"
                } else {
                    "NEUTRAL"
                };
                let mut fd = Dictionary::new();
                fd.set("id", GString::from(fid.as_str()));
                fd.set("name", GString::from(fname.as_str()));
                fd.set("r", fc[0] as i64);
                fd.set("g", fc[1] as i64);
                fd.set("b", fc[2] as i64);
                fd.set("power", fpower as i64);
                fd.set("tier", GString::from(ftier));
                fd.set("site_count", scnt as i64);
                fd.set("hq_x", hx as i64);
                fd.set("hq_y", hy as i64);
                fd.set("hq_name", GString::from(hname.as_str()));
                fd.set("status", GString::from(status));
                factions_arr.push(&fd);
            }
            }
        }
        for s in &ws.sites {
            let show_site = if overlay_mode == 1 {
                is_well_known_site(s)
            } else {
                s.discovered
                    || s.id == ws.current_site
                    || s.snapshot.is_some()
                    || intel.pinpointed_keys.contains(&format!("site:{}", s.id))
                    || intel.known_factions.contains(&s.faction)
                    || (s.kind != SiteKind::BanditFortress
                        && sim_core::regional_factions::is_regional_minor_faction(&s.faction)
                        && intel.charted_provinces.contains(ws.grid.province_at(s.x, s.y).id()))
            };
            if !show_site && overlay_mode != 2 {
                continue;
            }
            if show_site {
                let is_array = s.procedural_tag.as_deref() == Some("provincial_teleport_array");
                let scol = if is_array {
                    [255, 224, 96]
                } else {
                    match s.kind {
                        SiteKind::Village => [236, 226, 178],
                        SiteKind::MarketTown => [246, 198, 92],
                        SiteKind::ImperialCapital => [255, 215, 64],
                        SiteKind::Sect => [116, 204, 248],
                        SiteKind::BanditFortress => [228, 86, 86],
                        SiteKind::SecretRealm => [198, 132, 248],
                        SiteKind::Wilds => [146, 222, 146],
                    }
                };
                paint_marker(s.x, s.y, 0, scol);
                for &(fx, fy) in &s.footprint {
                    paint_marker(fx, fy, 0, scol);
                }
                let mut sd = Dictionary::new();
                sd.set("id", s.id as i64);
                let span_tag = if s.tile_span() > 1 { format!(" [{}T]", s.tile_span()) } else { String::new() };
                let danger_tag = if s.kind == SiteKind::SecretRealm || s.danger >= 5 {
                    format!(" [{}★]", s.danger.clamp(1, 9))
                } else {
                    String::new()
                };
                sd.set("name", GString::from(format!("{}{span_tag}{danger_tag}", s.name).as_str()));
                sd.set("kind", GString::from(s.kind.label()));
                sd.set("tag", GString::from(s.procedural_tag.as_deref().unwrap_or("")));
                sd.set("x", s.x as i64);
                sd.set("y", s.y as i64);
                sd.set("faction", GString::from(s.faction.as_str()));
                sd.set("cleared", s.cleared);
                sd.set("danger", s.danger as i64);
                sd.set("tile_span", s.tile_span() as i64);
                sd.set("province", GString::from(ws.grid.province_at(s.x, s.y).name()));
                sites_arr.push(&sd);
            }
        }
        if let Some(pin) = sim.poi_directory_state().charted_atlas_route {
            // Paint crisp cyan-gold beacon crosshair for the pinned Chart Route waypoint.
            for d_off in -3i32..=3 {
                paint_marker(pin.x + d_off, pin.y, 0, [88, 246, 255]);
                paint_marker(pin.x, pin.y + d_off, 0, [88, 246, 255]);
            }
            paint_marker(pin.x, pin.y, 1, [255, 224, 96]);
        }
        paint_marker(px, py, 0, [255, 64, 64]);
        let pidx = ((py.clamp(0, h - 1) * w + px.clamp(0, w - 1)) * 4) as usize;
        rgba[pidx] = 255;
        rgba[pidx + 1] = 255;
        rgba[pidx + 2] = 255;

        d.set("width", w as i64);
        d.set("height", h as i64);
        d.set("rgba", PackedByteArray::from(rgba.as_slice()));
        d.set("player_x", px as i64);
        d.set("player_y", py as i64);
        d.set("province", GString::from(cur_prov.name()));
        d.set("terrain", GString::from(cur_ter.label()));
        d.set("has_skiff", has_skiff);
        d.set("has_mount", has_mount);
        d.set("sword_flight", ws.sword_flight);
        d.set("in_overworld", sim.in_overworld_map());
        d.set("sites", sites_arr);
        d.set("factions", factions_arr);
        d
    }

    pub(crate) fn atlas_tile_info_impl(&self, tx: i32, ty: i32) -> GString {
        let Some(fe) = self.fe.as_ref() else { return GString::new() };
        let sim = &fe.game.sim;
        let ws = sim.world_state();
        let (w, h) = (ws.grid.width(), ws.grid.height());
        if tx < 0 || ty < 0 || tx >= w || ty >= h {
            return GString::new();
        }
        let prov = ws.grid.province_at(tx, ty);
        let ter = ws.grid.get(tx, ty);
        let player_fac = sim
            .sect_politics()
            .enrolled_faction
            .clone()
            .or_else(|| {
                let st = sim.world().get_resource::<sim_core::sect::SectState>()?;
                st.founded.then(|| st.faction.clone())
            })
            .unwrap_or_default();
        let quests = &sim.quest_log().quests;
        let terr_note = ws
            .sites
            .iter()
            .filter(|s| {
                let is_pol = !s.faction.is_empty() && !matches!(s.faction.as_str(), "beasts" | "undead" | "jianghu");
                let explored = ws
                    .overworld_explored
                    .get(s.y as usize)
                    .and_then(|r| r.as_bytes().get(s.x as usize))
                    .is_some_and(|&b| b == b'1' || b == b'#');
                is_pol
                    && (matches!(
                        s.kind,
                        sim_core::world_sim::SiteKind::ImperialCapital
                            | sim_core::world_sim::SiteKind::Sect
                            | sim_core::world_sim::SiteKind::MarketTown
                    ) || s.id == ws.current_site
                        || (!player_fac.is_empty() && s.faction == player_fac)
                        || s.snapshot.is_some()
                        || explored
                        || quests.iter().any(|q| q.target_coords == Some((s.x, s.y))))
            })
            .filter_map(|s| {
                let rad: i32 = match s.kind {
                    sim_core::world_sim::SiteKind::ImperialCapital => 30,
                    sim_core::world_sim::SiteKind::Sect if s.tile_span() > 1 => 25,
                    sim_core::world_sim::SiteKind::Sect => 21,
                    sim_core::world_sim::SiteKind::MarketTown => 16,
                    _ => 12,
                };
                let d2 = (s.x - tx) * (s.x - tx) + (s.y - ty) * (s.y - ty);
                (d2 <= rad * rad).then_some((d2, s))
            })
            .min_by_key(|(d2, _)| *d2)
            .map_or(String::new(), |(_, s)| {
                let fdata = ws.factions.get(&s.faction);
                let fname = fdata.map_or_else(|| s.faction.replace('_', " "), |f| f.name.clone());
                let pwr = fdata.map_or(0, |f| f.power);
                let war = if fdata.is_some_and(|f| f.wars.contains(&player_fac)) {
                    " · AT WAR"
                } else {
                    ""
                };
                format!(" · Territory: {fname} [Pwr {pwr}{war}]")
            });
        let site_note = ws
            .sites
            .iter()
            .filter(|s| s.discovered && (s.occupies(tx, ty) || (s.x - tx).abs().max((s.y - ty).abs()) <= 2))
            .min_by_key(|s| (s.x - tx).abs() + (s.y - ty).abs())
            .map_or(String::new(), |s| {
                let span = if s.tile_span() > 1 { format!(" · {}-Tile", s.tile_span()) } else { String::new() };
                format!(" · {} [{} · {}★{span}]", s.name, s.kind.label(), s.danger.clamp(1, 9))
            });
        let s = format!("[{tx},{ty}] {} · {}{terr_note}{site_note}", prov.name(), ter.label());
        GString::from(s.as_str())
    }

    pub(crate) fn atlas_travel_to_impl(&mut self, tx: i32, ty: i32) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from("No active game.");
        };
        if !fe.game.sim.in_overworld_map()
            && let Err(e) = fe.game.sim.enter_overworld()
        {
            return GString::from(e.as_str());
        }
        let (w, h) = fe.game.sim.world_state().ow_dims();
        let goal = GridPos::new(tx.clamp(1, (w - 2).max(1)), ty.clamp(1, (h - 2).max(1)));
        fe.ui.mode = frontend::ui::InputMode::Normal;
        fe.ui.menu = None;
        fe.game.act(sim_core::Action::TravelTo(goal));
        fe.sync_generation();
        fe.maybe_autosave_on_travel();
        fe.ui.revision += 1;
        let msg = format!("Travelling toward [{},{}], press any key or click to pause.", goal.x, goal.y);
        GString::from(msg.as_str())
    }

    pub(crate) fn atlas_teleport_array_impl(&mut self, site_id: i64) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from("No active game.");
        };
        match fe.game.sim.travel_provincial_array(site_id as u16) {
            Ok(msg) => {
                fe.game.outcome = fe.game.sim.advance_until_input();
                fe.ui.mode = frontend::ui::InputMode::Normal;
                fe.game.generation += 1;
                fe.game.revision += 1;
                fe.ui.revision += 1;
                GString::from(msg.as_str())
            }
            Err(e) => GString::from(e.as_str()),
        }
    }

    pub(crate) fn item_quickbar_json_impl(&mut self) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from("[]");
        };
        GString::from(fe.item_quickbar_json().as_str())
    }

    pub(crate) fn inventory_studio_json_impl(&mut self, tab: GString, sort: GString) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from("{}");
        };
        GString::from(fe.inventory_studio_json(&tab.to_string(), &sort.to_string()).as_str())
    }

    pub(crate) fn inventory_studio_action_impl(&mut self, act: GString, sid: i64, arg: GString) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from("{\"ok\":false,\"message\":\"No active game.\"}");
        };
        let out = fe.inventory_studio_action(&act.to_string(), sid.max(0) as u64, &arg.to_string());
        GString::from(out.as_str())
    }

    pub(crate) fn crafting_studio_json_impl(&mut self) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from("{}");
        };
        GString::from(fe.crafting_studio_json().as_str())
    }

    pub(crate) fn crafting_studio_action_impl(
        &mut self,
        act: GString,
        target: GString,
        batch: i32,
        material_id: GString,
    ) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from("{\"ok\":false,\"message\":\"No active game.\"}");
        };
        let out = fe.crafting_studio_action(
            &act.to_string(),
            &target.to_string(),
            batch,
            &material_id.to_string(),
        );
        GString::from(out.as_str())
    }

    pub(crate) fn cultivation_studio_json_impl(&mut self) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from("{}");
        };
        GString::from(fe.cultivation_studio_json().as_str())
    }

    pub(crate) fn cultivation_studio_action_impl(
        &mut self,
        act: GString,
        arg_str: GString,
        arg_i: i32,
    ) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from("{\"ok\":false,\"message\":\"No active game.\"}");
        };
        let out = fe.cultivation_studio_action(&act.to_string(), &arg_str.to_string(), arg_i);
        GString::from(out.as_str())
    }

    pub(crate) fn drain_ui_notifications_json_impl(&mut self) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from("{}");
        };
        GString::from(fe.drain_ui_notifications_json().as_str())
    }

    pub(crate) fn entity_portrait_rgba_impl(&mut self, sid: i64) -> PackedByteArray {
        let Some(fe) = self.fe.as_mut() else {
            return PackedByteArray::new();
        };
        let bytes = fe.entity_portrait_rgba(sid.max(0) as u64);
        PackedByteArray::from(bytes.as_slice())
    }

    pub(crate) fn trade_studio_json_impl(&mut self, vendor_sid: i64) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from("{}");
        };
        GString::from(fe.trade_studio_json(vendor_sid.max(0) as u64).as_str())
    }

    pub(crate) fn trade_studio_action_impl(&mut self, vendor_sid: i64, act: GString, payload_json: GString) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from("{\"ok\":false,\"message\":\"No active game.\"}");
        };
        GString::from(
            fe.trade_studio_action(vendor_sid.max(0) as u64, &act.to_string(), &payload_json.to_string())
                .as_str(),
        )
    }

    pub(crate) fn dialogue_studio_json_impl(&mut self, npc_sid: i64) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from("{}");
        };
        GString::from(fe.dialogue_studio_json(npc_sid.max(0) as u64).as_str())
    }

    pub(crate) fn dialogue_studio_action_impl(&mut self, npc_sid: i64, act: GString, arg: GString) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from("{\"ok\":false,\"message\":\"No active game.\"}");
        };
        GString::from(
            fe.dialogue_studio_action(npc_sid.max(0) as u64, &act.to_string(), &arg.to_string())
                .as_str(),
        )
    }

    pub(crate) fn hub_studio_json_impl(&mut self, hub_id: GString, tab_id: GString) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from("{}");
        };
        GString::from(fe.hub_studio_json(&hub_id.to_string(), &tab_id.to_string()).as_str())
    }

    pub(crate) fn hub_studio_action_impl(&mut self, hub_id: GString, tab_id: GString, cmd: GString) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from("{\"ok\":false,\"message\":\"No active game.\"}");
        };
        GString::from(
            fe.hub_studio_action(&hub_id.to_string(), &tab_id.to_string(), &cmd.to_string())
                .as_str(),
        )
    }
}
