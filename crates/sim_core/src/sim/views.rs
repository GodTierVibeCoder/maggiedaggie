use super::*;

/// Read-only view of an entity for renderers and UIs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityView {
    pub entity: Entity,
    pub id: StableId,
    pub pos: GridPos,
    pub name: String,
    pub glyph: char,
    pub palette_index: u8,
    pub sprite: Option<String>,
    /// Content id of the creature/item definition (default sprite key).
    pub kind: Option<String>,
    pub health: Option<(i32, i32)>,
    pub is_player: bool,
    pub is_creature: bool,
    /// Hostile relative to the first player-controlled entity's faction.
    pub hostile: bool,
    pub dead: bool,
    /// Currently visible to the player's side (always true when nobody is player-controlled).
    pub visible: bool,
    /// Optional sprite modifier tags (from active deviations / conditions) for overlay/tint hooks.
    pub sprite_tags: Vec<String>,
    /// Overhead profession/role icon key (e.g. `"merchant"`, `"herbalist"`, `"stall"`, `"recruiter"`).
    pub role_badge: Option<String>,
    /// Short readable role nameplate shown near player, on hover, or when Alt/labels enabled.
    pub role_title: Option<String>,
    /// Multi-tile footprint dimensions (1x1 for normal entities, 2x2 for Yao-King Herald bosses).
    pub footprint_w: u8,
    pub footprint_h: u8,
}

/// Overlay cue on the map: elemental surfaces, tribulation bolts, or Overworld landmarks/banners.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayCellView {
    pub pos: GridPos,
    pub glyph: char,
    pub palette_index: u8,
    pub label: String,
    pub sprite: Option<String>,
    pub banner: Option<String>,
}


impl Simulation {

    /// O(1) protagonist lookup for HUD snapshots (avoids scanning and sorting every entity).
    pub fn player_hud_summary(&mut self) -> Option<(Entity, String, Option<(i32, i32)>)> {
        let entity = self.controlled_creature().or_else(|| self.player())?;
        let name = self.world.get::<DisplayName>(entity).map_or_else(String::new, |d| d.0.clone());
        let health = self.world.get::<Health>(entity).map(|h| (h.current, h.max));
        Some((entity, name, health))
    }
    // -----------------------------------------------------------------------
    // Views
    // -----------------------------------------------------------------------

    /// All positioned entities, items first then creatures, each ordered by stable id.
    pub fn entity_views(&mut self) -> Vec<EntityView> {
        let cursor_e = self.commander_cursor();
        let player_ent = self.player();
        let player_sid = player_ent.and_then(|p| self.world.get::<StableId>(p).copied());
        let player_faction = player_ent.and_then(|p| self.world.get::<Faction>(p).cloned());
        let mut query = self.world.query::<(
            Entity,
            &StableId,
            &GridPos,
            &DisplayName,
            &Appearance,
            Option<&Health>,
            Option<&Faction>,
            (Has<DirectPlayerControl>, Has<CreatureKind>, Has<Dead>, Has<HostileAi>),
            (Option<&CreatureKind>, Option<&ItemKind>),
            (Option<&Mutations>, Option<&InnatePhysiques>, Has<CorpsePuppet>),
            (Option<&Portrait>, Option<&Body>, Option<&crate::persona_stats::PersonaStats>, Option<&Cultivation>),
            (Option<&PlacedFurniture>, Option<&HarvestableNode>, Option<&ItemInstance>, Has<crate::dungeon::RealmGuardian>, Has<crate::nemesis::NemesisMark>, Option<&MultiTileFootprint>),
        )>();
        let reg = self.world.resource::<ContentRegistry>();
        let vision = self.world.resource::<PlayerVision>();
        let social_ref = self.world.resource::<crate::social::SocialGraph>();
        let mut views: Vec<EntityView> = query
            .iter(&self.world)
            .filter(|(.., (pf_opt, _, _, _, _, _))| !pf_opt.is_some_and(|pf| pf.concealed))
            .map(
                |(entity, id, pos, name, look, health, faction, (is_player, is_creature, dead, hostile_ai), (ckind, ikind), (mutations, physiques, is_puppet), (portrait_opt, body_opt, pstats_opt, cult_opt), (pf_opt, hn_opt, inst_opt, is_guardian, is_nemesis, fp_opt))| {
                    let mut sprite_tags: Vec<String> = mutations
                        .map(|m| {
                            m.0.iter()
                                .filter_map(|id| reg.mutations.get(id).and_then(|d| d.sprite_tag.clone()))
                                .collect()
                        })
                        .unwrap_or_default();
                    if let Some(pf) = pf_opt {
                        sprite_tags.extend(crate::furniture::sprite_tags_for_furniture(reg, pf));
                    }
                    if let Some(hn) = hn_opt {
                        sprite_tags.extend(crate::furniture::sprite_tags_for_harvest_node(reg, hn));
                    }
                    if let Some(k) = ikind {
                        sprite_tags.extend(crate::furniture::sprite_tags_for_material_item(reg, inst_opt, &k.0));
                    }
                    if let Some(phys) = physiques {
                        sprite_tags.extend(
                            phys.0.iter().filter_map(|id| reg.physiques.get(id).and_then(|d| d.sprite_tag.clone())),
                        );
                    }
                    if is_puppet {
                        sprite_tags.push("withered_tint".to_string());
                        sprite_tags.push("eye_tint".to_string());
                    }
                    if is_creature && !dead {
                        let ck = ckind.map(|k| k.0.as_str());
                        let is_humanoid = matches!(
                            ck,
                            Some(
                                "wanderer"
                                    | "bandit"
                                    | "jackal_bandit"
                                    | "merchant"
                                    | "village_elder"
                                    | "jade_scholar"
                                    | "pill_peddler"
                                    | "shadow_broker"
                                    | "sect_elder"
                                    | "sect_disciple"
                                    | "palace_guard"
                                    | "corrupt_censor"
                                    | "villager"
                                    | "herbalist"
                                    | "blacksmith"
                                    | "imperial_guard"
                                    | "jianghu_impostor"
                            )
                        ) || is_player;
                        let nonhuman_skin = matches!(
                            ck,
                            Some(
                                "player_jiangshi"
                                    | "moss_jiangshi"
                                    | "player_plant_spirit"
                                    | "player_automaton"
                                    | "bronze_puppet"
                                    | "player_sword_spirit"
                                    | "player_heart_demon"
                                    | "natal_soul_avatar"
                            )
                        );
                        if let Some(p) = portrait_opt {
                            sprite_tags.push(format!("cloth_ramp_{}", p.cloth % 7));
                            if is_humanoid && !nonhuman_skin {
                                sprite_tags.push(format!("skin_ramp_{}", p.skin % 7));
                            }
                        }
                        if is_humanoid
                            && let Some(body) = body_opt
                        {
                                for part in &body.parts {
                                    if part.condition == PartCondition::Severed {
                                        if part.kind == "hand" {
                                            sprite_tags.push("severed_arm".to_string());
                                        }
                                        continue;
                                    }
                                    if let Some(eq) = part.equipped
                                        && let Ok(ik) = self.world.get::<ItemKind>(eq).ok_or(())
                                    {
                                        match ik.0.as_str() {
                                            "silk_face_veil" => sprite_tags.push("mask_veil".to_string()),
                                            "porcelain_fox_mask" | "thousand_faces_mask" => {
                                                sprite_tags.push("mask_fox".to_string());
                                            }
                                            "bamboo_hat" => sprite_tags.push("hat_bamboo".to_string()),
                                            k if k.contains("jian") || k.contains("sword") => {
                                                sprite_tags.push("wep_sword".to_string());
                                            }
                                            k if k.contains("dao") || k.contains("sabre") || k.contains("cleaver") => {
                                                sprite_tags.push("wep_sabre".to_string());
                                            }
                                            k if k.contains("spear") || k.contains("halberd") || k.contains("staff") => {
                                                sprite_tags.push("wep_spear".to_string());
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                            }
                        if let Some(c) = cult_opt {
                            let ord = reg.realms.get(&c.realm).map_or(0, |r| r.order);
                            if ord >= 11 {
                                sprite_tags.push("aura_immortal".to_string());
                            } else if ord >= 4 {
                                sprite_tags.push("aura_golden".to_string());
                            }
                            if c.heart_demon >= 40 {
                                sprite_tags.push("aura_demonic".to_string());
                            }
                        }
                        if pstats_opt.is_some_and(|s| s.sanity <= 35) {
                            sprite_tags.push("aura_mad".to_string());
                        }
                    }
                    let is_personal_foe = player_sid.is_some_and(|psid| {
                        social_ref.get(*id, psid).is_some_and(|r| {
                            r.bonds.contains(&crate::social::Bond::Enemy)
                                || r.bonds.contains(&crate::social::Bond::Nemesis)
                        })
                    });
                    let is_hostile = match (faction, &player_faction) {
                        (Some(f), Some(pf)) => is_creature && !dead && !is_player && hostile_ai && (f != pf || is_personal_foe),
                        _ => is_creature && !dead && !is_player && hostile_ai && is_personal_foe,
                    };
                    let (role_badge, role_title) = if is_creature && !dead && !is_player {
                        let is_examiner = self
                            .world()
                            .resource::<crate::sect_politics::SectPoliticsState>()
                            .examiner_factions
                            .contains_key(&id.0);
                        let is_recruiter_lead = self
                            .world()
                            .resource::<crate::sect_politics::SectPoliticsState>()
                            .recruiter_leads
                            .contains_key(&id.0);
                        if is_guardian || is_nemesis {
                            (Some("nemesis".to_string()), Some(if is_guardian { "Realm Boss".to_string() } else { "Nemesis".to_string() }))
                        } else if is_examiner {
                            (Some("examiner".to_string()), Some("Trial Proctor · Talk to Begin".to_string()))
                        } else if is_recruiter_lead {
                            (Some("recruiter".to_string()), Some("Recruiter · Trial Writ".to_string()))
                        } else {
                            match ckind.map(|k| k.0.as_str()) {
                                Some("merchant" | "roving_caravan") => (Some("merchant".to_string()), Some("Merchant · Stall".to_string())),
                                Some("herbalist") => (Some("herbalist".to_string()), Some("Herbalist · Herbs & Pills".to_string())),
                                Some("blacksmith") => (Some("blacksmith".to_string()), Some("Blacksmith · Forge & Gear".to_string())),
                                Some("shadow_broker") => (Some("broker".to_string()), Some("Broker · Black-Market".to_string())),
                                Some("monastic_abbot" | "monastic_disciple") => (Some("monk".to_string()), Some("Golden Bell Monk · Precepts & Trial".to_string())),
                                Some("vagrant_beggar_elder" | "beggar_disciple") => (Some("beggar".to_string()), Some("Gaibang Beggar · Rumors & Trial".to_string())),
                                Some("innkeeper") => (Some("innkeeper".to_string()), Some("Innkeeper · Wine & Rumors".to_string())),
                                Some("physician") => (Some("physician".to_string()), Some("Physician · Healing & Dianxue".to_string())),
                                Some("village_elder") => (Some("mentor".to_string()), Some("Elder · Mentor & Quests".to_string())),
                                Some("sect_elder") => (Some("recruiter".to_string()), Some("Sect Elder · Trials & Merit".to_string())),
                                Some("bandit_chief") if !is_hostile => (Some("recruiter".to_string()), Some("Stronghold Lord · Trial".to_string())),
                                Some("militia_watchman") => {
                                    let b = crate::crime_justice::active_alert_level(self.world()).badge();
                                    let s = if b.is_empty() { "Watchman · Tier 1".to_string() } else { format!("Watchman · Tier 1 [{b}]") };
                                    (Some("guard".to_string()), Some(s))
                                }
                                Some("iron_badge_constable") => {
                                    let b = crate::crime_justice::active_alert_level(self.world()).badge();
                                    let s = if b.is_empty() { "Constable · Tier 2".to_string() } else { format!("Constable · Tier 2 [{b}]") };
                                    (Some("guard".to_string()), Some(s))
                                }
                                Some("six_doors_catcher") => {
                                    let b = crate::crime_justice::active_alert_level(self.world()).badge();
                                    let s = if b.is_empty() { "Six-Doors · Tier 3".to_string() } else { format!("Six-Doors · Tier 3 [{b}]") };
                                    (Some("guard".to_string()), Some(s))
                                }
                                Some("law_enforcement_elder") => {
                                    let b = crate::crime_justice::active_alert_level(self.world()).badge();
                                    let s = if b.is_empty() { "Law Elder · Tier 4".to_string() } else { format!("Law Elder · Tier 4 [{b}]") };
                                    (Some("guard".to_string()), Some(s))
                                }
                                Some("censorate_inquisitor" | "imperial_guard") if !is_hostile => (Some("imperial".to_string()), Some("Imperial Court".to_string())),
                                _ => (None, None),
                            }
                        }
                    } else if pf_opt.is_some_and(|pf| pf.def_id == "market_stall_counter") {
                        (Some("stall".to_string()), Some(name.0.clone()))
                    } else {
                        (None, None)
                    };
                    EntityView {
                        entity,
                        id: *id,
                        pos: *pos,
                        name: name.0.clone(),
                        glyph: look.glyph,
                        palette_index: look.palette_index,
                        sprite: look.sprite.clone(),
                        kind: ckind.map(|k| k.0.clone()).or_else(|| ikind.map(|k| k.0.clone())),
                        health: health.map(|h| (h.current, h.max)),
                        is_player: is_player || cursor_e == Some(entity),
                        is_creature,
                        hostile: is_hostile,
                        dead,
                        visible: vision.is_visible(*pos),
                        sprite_tags,
                        role_badge,
                        role_title,
                        footprint_w: fp_opt.map_or(1, |f| f.width.max(1)),
                        footprint_h: fp_opt.map_or(1, |f| f.height.max(1)),
                    }
                },
            )
            .collect();
        views.sort_by_key(|v| (if v.dead { 0u8 } else if v.is_creature { 2 } else { 1 }, v.id));
        views
    }

    /// Nearest living non-hostile vendor (`merchant`, `herbalist`, `blacksmith`, `shadow_broker`) within `max_dist`.
    pub fn nearest_vendor_near(&self, pos: GridPos, max_dist: i32) -> Option<(Entity, String)> {
        self.world
            .iter_entities()
            .filter(|e| {
                e.get::<Dead>().is_none()
                    && e.get::<HostileAi>().is_none()
                    && e.get::<CreatureKind>().is_some_and(|k| {
                        matches!(k.0.as_str(), "merchant" | "herbalist" | "blacksmith" | "shadow_broker")
                    })
                    && e.get::<GridPos>().is_some_and(|p| p.chebyshev(pos) <= max_dist)
            })
            .min_by_key(|e| e.get::<GridPos>().map_or(i32::MAX, |p| p.chebyshev(pos)))
            .map(|e| {
                let name = e
                    .get::<DisplayName>()
                    .map_or_else(|| "Vendor".to_string(), |d| d.0.clone());
                (e.id(), name)
            })
    }

    /// Map overlays for visible/explored surfaces and telegraphed Heavenly Tribulation bolts.
    pub fn overlay_views(&self) -> Vec<OverlayCellView> {
        let vision = self.player_vision();
        let mut out = Vec::new();
        for (&pos, cell) in &self.world.resource::<crate::surfaces::SurfaceMap>().0 {
            if vision.is_visible(pos)
                || (vision.is_explored(pos)
                    && matches!(cell.kind, crate::surfaces::SurfaceKind::SpiritSpring | crate::surfaces::SurfaceKind::SpiritVein))
            {
                out.push(OverlayCellView {
                    pos,
                    glyph: cell.kind.glyph(),
                    palette_index: cell.kind.palette_index(),
                    label: cell.kind.label().to_string(),
                    sprite: None,
                    banner: None,
                });
            }
        }
        if let Some(active) = &self.world.resource::<cultivation::TribulationState>().active {
            for &pos in &active.strikes {
                if vision.is_visible(pos) {
                    out.push(OverlayCellView {
                        pos,
                        glyph: '!',
                        palette_index: if active.delay_ticks == 0 { 27 } else { 29 },
                        label: format!("impending tribulation lightning ({}t)", active.delay_ticks + 1),
                        sprite: None,
                        banner: Some(format!("!{}", active.delay_ticks + 1)),
                    });
                }
            }
        }
        if let Some(pt) = self.world.get_resource::<crate::tactical_realms::PendingTelegraphs>() {
            for tg in &pt.entries {
                let pal = if tg.turns_left <= 1 { 27 } else { 29 };
                for &pos in &tg.cells {
                    if vision.is_visible(pos) {
                        out.push(OverlayCellView {
                            pos,
                            glyph: '!',
                            palette_index: pal,
                            label: format!("{} ({}t)", tg.label, tg.turns_left),
                            sprite: None,
                            banner: (pos == tg.center).then(|| format!("!{}", tg.turns_left)),
                        });
                    }
                }
            }
        }
        for (&pos, kind) in &self.world.resource::<crate::sect::SettlementJobBoard>().facilities {
            if vision.is_explored(pos) {
                out.push(OverlayCellView {
                    pos,
                    glyph: kind.glyph(),
                    palette_index: kind.palette_index(),
                    label: kind.label().to_string(),
                    sprite: None,
                    banner: None,
                });
            }
        }
        if self.in_overworld_map() {
            let is_imm = self.immortal_state().current_world != "mortal_jianghu";
            let mut site_coords = std::collections::BTreeSet::new();
            for s in &self.world_state().sites {
                if s.discovered {
                    let cells = std::iter::once((s.x, s.y, true))
                        .chain(s.footprint.iter().map(|&(fx, fy)| (fx, fy, false)));
                    for (tx, ty, is_center) in cells {
                        let pos = GridPos::new(tx, ty);
                        site_coords.insert((tx, ty));
                        if vision.is_explored(pos) {
                            let (sprite_key, dist_lbl) = if is_center {
                                match s.procedural_tag.as_deref() {
                                    Some("herb_valley") => ("ow_herb_valley", ""),
                                    Some("dragon_vein") => ("ow_dragon_vein", ""),
                                    Some("ancient_tomb") => ("ow_ancient_tomb", ""),
                                    Some("qiyu_stele") => ("ow_qiyu_stele", ""),
                                    Some("sealed_ruin") => ("ow_sealed_ruin", ""),
                                    _ => s.district_info(tx, ty, is_imm).unwrap_or(("ow_secret_realm", "")),
                                }
                            } else {
                                s.district_info(tx, ty, is_imm).unwrap_or(("ow_market_town", "Outer Ward"))
                            };
                            let label = if dist_lbl.is_empty() {
                                s.name.clone()
                            } else {
                                format!("{}, {}", s.name, dist_lbl)
                            };
                            let banner = is_center.then(|| {
                                if crate::regional_factions::is_custom_sect_faction(&s.faction) {
                                    format!("{} [Custom · {}T]", s.name, s.tile_span())
                                } else if s.tile_span() > 1 {
                                    format!("{} [{}T]", s.name, s.tile_span())
                                } else if crate::regional_factions::is_regional_minor_faction(&s.faction) {
                                    format!("{} [Minor]", s.name)
                                } else {
                                    s.name.clone()
                                }
                            });
                            out.push(OverlayCellView {
                                pos,
                                glyph: s.kind.symbol(),
                                palette_index: 29,
                                label,
                                sprite: Some(sprite_key.to_string()),
                                banner,
                            });
                        }
                    }
                }
            }
            for &(ox, oy, cnt) in &self.world_state().dongfu_parcels {
                if cnt > 0 && !site_coords.contains(&(ox, oy)) {
                    let pos = GridPos::new(ox, oy);
                    if vision.is_explored(pos) {
                        out.push(OverlayCellView {
                            pos,
                            glyph: 'D',
                            palette_index: 30,
                            label: "Cultivator Dongfu Estate".to_string(),
                            sprite: Some("ow_dongfu_estate".to_string()),
                            banner: Some("Dongfu Abode".to_string()),
                        });
                    }
                }
            }
        } else if self.current_floor() == 0 && self.world_state().overland_active && !self.world_state().sites.is_empty() {
            let (w, h) = (self.tile_map().width(), self.tile_map().height());
            for (x, y, glyph) in [(w / 2, 0, '^'), (w / 2, h - 1, 'v'), (0, h / 2, '<'), (w - 1, h / 2, '>')] {
                let pos = GridPos::new(x, y);
                if vision.is_explored(pos)
                    && let Some((_, _, dir_word, dest)) = self.border_overland_exit(pos)
                {
                    out.push(OverlayCellView {
                        pos,
                        glyph,
                        palette_index: 29,
                        label: format!("overland road {dir_word} to {dest}"),
                        sprite: None,
                        banner: None,
                    });
                }
            }
        }
        out
    }

    /// Concise one-line hover summary for a map tile (O(tile) without cloning the whole world).
    pub fn hover_tile_summary(&mut self, pos: GridPos) -> String {
        if !self.tile_map().in_bounds(pos) || !self.is_explored(pos) {
            return String::new();
        }
        let mut parts: Vec<String> = Vec::new();
        if self.in_overworld_map() {
            let ws = self.world_state();
            if !ws.grid.is_empty() {
                parts.push(ws.grid.get(pos.x, pos.y).label().to_string());
            }
            if let Some(s) = ws.site_at(pos.x, pos.y).filter(|s| s.discovered) {
                let is_imm = self.immortal_state().current_world != "mortal_jianghu";
                let dist = s.district_info(pos.x, pos.y, is_imm).map_or("", |(_, l)| l);
                if dist.is_empty() {
                    parts.push(format!("{} ({}), press > to enter", s.name, s.kind.label()));
                } else {
                    parts.push(format!("{} · {} ({}), press > to enter", s.name, dist, s.kind.label()));
                }
            }
        }
        if self.is_visible(pos) {
            let cursor_e = self.commander_cursor();
            let player_faction = self.player().and_then(|p| self.world.get::<Faction>(p).cloned());
            let mut q = self.world.query::<(
                Entity,
                &StableId,
                &GridPos,
                &DisplayName,
                Option<&Health>,
                Option<&Faction>,
                Has<DirectPlayerControl>,
                Has<CreatureKind>,
                Has<Dead>,
                Has<HostileAi>,
            )>();
            let mut rows: Vec<(bool, StableId, String)> = q
                .iter(&self.world)
                .filter(|(_, _, p, ..)| **p == pos)
                .map(|(e, sid, _, dn, hp, fac, is_p, is_creature, dead, hostile_ai)| {
                    let is_player = is_p || cursor_e == Some(e);
                    let summary = if is_creature {
                        if dead {
                            format!("{} (corpse)", dn.0)
                        } else if let Some(h) = hp {
                            let hostile = match (fac, &player_faction) {
                                (Some(f), Some(pf)) => !is_p && hostile_ai && f != pf,
                                _ => false,
                            };
                            let tag = if is_player {
                                " [You]"
                            } else if self.world.get::<CagedCaptive>(e).is_some() {
                                " [Captive]"
                            } else if self.world.get::<CorpsePuppet>(e).is_some() {
                                " [Corpse Puppet]"
                            } else if hostile {
                                " [Hostile]"
                            } else {
                                ""
                            };
                            let shown = self
                                .world
                                .get::<crate::nemesis::NemesisMark>(e)
                                .and_then(|m| self.world.resource::<crate::nemesis::NemesisBoard>().get(m.0))
                                .map_or_else(|| dn.0.clone(), |r| format!("{} [Nemesis Lv {}]", r.title(), r.level));
                            format!("{shown}{tag} HP {}/{}", h.current, h.max)
                        } else {
                            dn.0.clone()
                        }
                    } else {
                        dn.0.clone()
                    };
                    (is_creature, *sid, summary)
                })
                .collect();
            rows.sort_by_key(|(is_creature, sid, _)| (*is_creature, *sid));
            let mut item_names: Vec<String> = Vec::new();
            for (is_creature, _, summary) in rows {
                if is_creature {
                    parts.push(summary);
                } else {
                    item_names.push(summary);
                }
            }
            if let Some(first) = item_names.first() {
                if item_names.len() == 1 {
                    parts.push(format!("Item: {first}"));
                } else {
                    parts.push(format!("Items: {first} (+{} more)", item_names.len() - 1));
                }
            }
        }
        if let Some(cell) = self.world.resource::<crate::surfaces::SurfaceMap>().get(pos)
            && (self.is_visible(pos)
                || matches!(cell.kind, crate::surfaces::SurfaceKind::SpiritSpring | crate::surfaces::SurfaceKind::SpiritVein))
        {
            parts.push(cell.kind.label().to_string());
        }
        if self.is_visible(pos)
            && self
                .world
                .resource::<cultivation::TribulationState>()
                .active
                .as_ref()
                .is_some_and(|a| a.strikes.contains(&pos))
        {
            parts.push("impending tribulation lightning".to_string());
        }
        if let Some(kind) = self.world.resource::<crate::sect::SettlementJobBoard>().facilities.get(&pos) {
            parts.push(kind.label().to_string());
        }
        match self.tile_map().get(pos) {
            crate::grid::Tile::StairsDown => parts.push("Stairs down (>)".to_string()),
            crate::grid::Tile::StairsUp => parts.push("Stairs up (<)".to_string()),
            _ => {}
        }
        if let Some((_, _, dir_word, dest)) = self.border_overland_exit(pos) {
            parts.push(format!("Overland road {dir_word} -> {dest}"));
        }
        if parts.is_empty() {
            String::new()
        } else {
        format!("Hover ({},{}): {}", pos.x, pos.y, parts.join(" · "))
        }
    }

    /// Ancestral Spirit Tablet located at or adjacent to `pos` (`entity, name, realm, incense_turns`).
    pub fn nearby_spirit_tablet(&mut self, pos: GridPos) -> Option<(Entity, String, String, u32)> {
        let mut q = self.world.query::<(Entity, &GridPos, &SpiritTablet)>();
        q.iter(&self.world)
            .filter(|(_, tpos, _)| tpos.chebyshev(pos) <= 1)
            .min_by_key(|(_, tpos, _)| tpos.chebyshev(pos))
            .map(|(e, _, t)| (e, t.ancestor_name.clone(), t.ancestor_realm.clone(), t.incense_turns))
    }

    pub fn is_personal_disciple_of(&self, master: Entity, other: Entity) -> bool {
        crate::oaths::is_personal_disciple(&self.world, master, other)
    }

    /// Known unresolved obsession level (`Some(obsession)`) when unmasked or `KNOW_INNER_HEART` pierced.
    pub fn known_obsession(&self, viewer: Entity, target: Entity) -> Option<u8> {
        let entry = crate::oaths::obsession_toward(&self.world, target, viewer)?;
        if entry.resolution.is_some() {
            return None;
        }
        let bits = crate::knowledge::effective_knowledge(&self.world, Some(viewer), target);
        (entry.mask_slipped || (bits & crate::knowledge::KNOW_INNER_HEART) != 0).then_some(entry.obsession)
    }

    /// Plain-text description of a cell, for inspect UIs.
    pub fn describe_tile(&mut self, pos: GridPos) -> Vec<String> {
        let map = self.tile_map();
        if !map.in_bounds(pos) {
            return vec!["Nothing but the edge of the world.".to_string()];
        }
        if !self.is_explored(pos) {
            return vec!["You haven't explored there.".to_string()];
        }
        let biome_name = self.biome().name.clone();
        let tile_label = capitalize_first(map.get(pos).label());
        if !self.is_visible(pos) {
            return vec![format!("{tile_label} ({biome_name}), remembered; you can't see it right now.")];
        }
        let mut lines = vec![format!("{tile_label} ({biome_name})")];
        if self.in_overworld_map() {
            let ws = self.world_state();
            if !ws.grid.is_empty() {
                lines.push(format!("Overworld terrain: {}", ws.grid.get(pos.x, pos.y).label()));
            }
            if let Some(s) = ws.site_at(pos.x, pos.y).filter(|s| s.discovered) {
                let is_imm = self.immortal_state().current_world != "mortal_jianghu";
                let dist = s.district_info(pos.x, pos.y, is_imm).map_or("", |(_, l)| l);
                if dist.is_empty() {
                    lines.push(format!("Site: {} ({}), press > to enter", s.name, s.kind.label()));
                } else {
                    lines.push(format!("Site: {} · {} ({}), press > to enter", s.name, dist, s.kind.label()));
                }
            }
        }
        if let Some((_, _, dir_word, dest)) = self.border_overland_exit(pos) {
            lines.push(format!("Overland border {dir_word}: leads to {dest} (walk into border edge to cross)"));
        }
        if let Some(surf) = self.world.resource::<crate::surfaces::SurfaceMap>().get(pos) {
            lines.push(format!("Surface: {}", surf.kind.label()));
        }
        if self
            .world
            .resource::<cultivation::TribulationState>()
            .active
            .as_ref()
            .is_some_and(|a| a.strikes.contains(&pos))
        {
            lines.push("Danger: Heavenly lightning is gathering on this tile!".to_string());
        }
        let here: Vec<EntityView> = self.entity_views().into_iter().filter(|v| v.pos == pos).collect();
        for view in here {
            let content = self.world.resource::<ContentRegistry>();
            let mut line = view.name.clone();
            let entity = view.entity;
            let title_badge = crate::titles_epithets::format_title_epithet_badge(&self.world, entity);
            if !title_badge.is_empty() && !view.dead {
                line.push_str(&format!(" [{title_badge}]"));
            }
            if self.world.get::<ProperName>(entity).is_some()
                && let Some(kind) = self.world.get::<CreatureKind>(entity)
                && let Some(species) = content.creatures.get(&kind.0)
            {
                line.push_str(&format!(", {}", species.name));
            }
            if view.dead {
                line.push_str(" (corpse)");
            } else if let Some((hp, max)) = view.health {
                line.push_str(&format!(" [{hp}/{max} HP]"));
            }
            if view.is_player {
                line.push_str(" (you)");
            } else if self.world.get::<CagedCaptive>(entity).is_some() {
                line.push_str(" (shackled captive)");
            } else if self.world.get::<CorpsePuppet>(entity).is_some() {
                line.push_str(" (corpse puppet)");
            } else if view.hostile {
                line.push_str(" (hostile)");
            } else if let Some(door) = self.world.get::<PrisonDoor>(entity) {
                line.push_str(&format!(" [Locked bars, HP {}]", door.hp));
            }
            let entity = view.entity;
            let description = if let Some(kind) = self.world.get::<CreatureKind>(entity) {
                content.creatures.get(&kind.0).map(|d| d.description.clone())
            } else if let Some(kind) = self.world.get::<ItemKind>(entity) {
                content.items.get(&kind.0).map(|d| format!("{}, {}", d.category.label(), d.description))
            } else {
                None
            };
            if let Some(desc) = description.filter(|d| !d.is_empty()) {
                line.push_str(": ");
                line.push_str(&desc);
            }
            if !view.is_player
                && let Some(inv) = self.inventory(entity)
            {
                let worn: Vec<String> = inv.equipped.iter().filter_map(|s| s.item.as_ref().map(|i| i.name.clone())).collect();
                if !worn.is_empty() {
                    line.push_str(&format!(" Equipped: {}.", worn.join(", ")));
                }
            }
            lines.push(line);
        }
        lines
    }

    /// Fingerprint of the complete simulation state (everything a save captures, including RNG
    /// positions, stored floors and the explored map, but not the replay log), for determinism
    /// checks.
    pub fn state_hash(&mut self) -> u64 {
        let mut save = self.save();
        save.replay = None;
        let mut h = Fnv64::default();
        for b in save.to_json().bytes() {
            h.write_byte(b);
        }
        splitmix64(h.0)
    }
}

pub(super) fn capitalize_first(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Minimal FNV-1a (64-bit) over u64 words.
struct Fnv64(u64);

impl Default for Fnv64 {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Fnv64 {
    fn write_byte(&mut self, b: u8) {
        self.0 ^= b as u64;
        self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
    }
}
