//! Phase 6 (`v0.5.30`): Split-Pane Visual Jianghu Studios (`N`, `P`, `F8`, `L`, `t`).
//!
//! Serves structured JSON views, replay-safe actions, and `96×96` 3-state portrait RGBA bytes for
//! all five former `1–9` modals in Godot 4.8:
//! 1. `"natal"`, *Benming Fabao*, 3-Slot Five-Element Cauldron & Notebook (`E2`), Puppets, *Gu* Jar, Wine & Zither
//! 2. `"physician"`, *Dianxue* Acupoint Body Chart, Silver-Needle Cures, 30-Day Three-Corpse Leashes,
//!    Five-Phase Terrain Chemistry, AoE Combos, Bloodline Purity & Spirit-Ice Crisis Wakeup (`E6`)
//! 3. `"nemeses"`, 5-tier *Shadow of Mordor* Nemesis Pyramid with `96×96` 3-state portraits & Blood-Brothers
//! 4. `"tianji"`, 4-Roll *Tianji* Leaderboards with `96×96` 3-state portraits & True/Masked Identity Desk (`E4`)
//! 5. `"clan"`, 4-Generation Visual Clan & Lineage Tree with `96×96` live/memorial portraits & Heirloom Vault

use crate::input::Frontend;
use crate::ui::{InputMode, PanelKind};
use serde_json::{Value, json};
use sim_core::components::{
    Body, Cultivation, Dead, DisplayName, Inventory, ItemKind, StableId, Wallet,
};
use sim_core::family::ClanState;
use sim_core::grid::GridPos;
use sim_core::items::display_name;
use sim_core::martial_medicine::{AcupointKind, AoeShape, MartialMedicineAction};
use sim_core::natal_alchemy::{
    CauldronFire, NatalAlchemyAction, QuenchMedium, cauldron_harmony_score,
    reagent_element_and_potency,
};
use sim_core::nemesis::{MAX_RANK, NemesisBoard, RANK_LABELS};
use sim_core::surfaces::FivePhaseReaction;
use sim_core::tianji_scrolls::{RankingBoard, TianjiAction};

fn parse_fire(s: &str) -> CauldronFire {
    match s {
        "gentle" => CauldronFire::GentleSimmer,
        "fierce" => CauldronFire::FierceYangFire,
        "overdrive" => CauldronFire::HeavenlyOverdrive,
        _ => CauldronFire::SteadyFlame,
    }
}

fn parse_quench(s: &str) -> QuenchMedium {
    match s {
        "blood" => QuenchMedium::YaoBloodQuench,
        "lightning" => QuenchMedium::TribulationLightningQuench,
        _ => QuenchMedium::SpiritSpringQuench,
    }
}

fn parse_acupoint(s: &str) -> AcupointKind {
    match s {
        "root" | "yongquan" => AcupointKind::RootLegs,
        "disarm" | "quchi" => AcupointKind::NumbWristDisarm,
        "rupture" | "dantian" => AcupointKind::DelayedInternalRupture,
        _ => AcupointKind::MuteMeridian,
    }
}

fn parse_board(s: &str) -> RankingBoard {
    match s {
        "prodigy" => RankingBoard::ProdigyRoll,
        "bounty" => RankingBoard::ScarletBountyRoll,
        "relics" => RankingBoard::DivineRelicsRoll,
        _ => RankingBoard::HeavenRoll,
    }
}

fn parse_reaction(idx: i64) -> FivePhaseReaction {
    match idx {
        1 => FivePhaseReaction::FreezeOrSteam,
        2 => FivePhaseReaction::IgniteAlcoholGourd,
        3 => FivePhaseReaction::ShatterCavePillar,
        4 => FivePhaseReaction::RaiseMidnightJiangshi,
        _ => FivePhaseReaction::LightningOverWater,
    }
}

fn parse_aoe(s: &str) -> AoeShape {
    match s {
        "cone" => AoeShape::Cone,
        "ring" => AoeShape::Ring,
        _ => AoeShape::Line,
    }
}

fn parse_three_slots(s: &str) -> ([u64; 3], CauldronFire) {
    let mut parts = s.split('|');
    let slot_part = parts.next().unwrap_or("");
    let fire_part = parts.next().unwrap_or("steady");
    let mut slots = [0u64; 3];
    for (i, tok) in slot_part.split(',').take(3).enumerate() {
        slots[i] = tok.trim().parse::<u64>().unwrap_or(0);
    }
    (slots, parse_fire(fire_part.trim()))
}

impl Frontend {
    /// True when the simulation is in plain exploration/movement mode (no targeting/look/modal/menu).
    pub fn is_normal_input_mode(&self) -> bool {
        self.ui.mode == InputMode::Normal && self.ui.menu.is_none()
    }

    /// Intercept any legacy Jianghu `1–9` modal opened from context menus so Godot launches
    /// the visual split-pane `JianghuStudiosUI` instead of a text modal.
    pub fn take_intercepted_jianghu_modal_tab(&mut self) -> Option<&'static str> {
        let InputMode::Modal(kind) = self.ui.mode else {
            return None;
        };
        let tab = match kind {
            PanelKind::AlchemyNatal => "natal",
            PanelKind::PhysicianArts => "physician",
            PanelKind::NemesisBoard => "nemeses",
            PanelKind::TianjiScrolls => "tianji",
            PanelKind::FamilyTree => "clan",
            _ => return None,
        };
        self.ui.mode = InputMode::Normal;
        self.ui.revision = self.ui.revision.saturating_add(1);
        Some(tab)
    }

    /// Structured JSON snapshot for all 5 Phase 6 Visual Jianghu Studios.
    pub fn jianghu_studio_json(&mut self, tab: &str, sub_arg: &str) -> String {
        let Some(player) = self.game.sim.player() else {
            return json!({ "ok": false, "message": "No active protagonist." }).to_string();
        };
        let player_copper = self
            .game
            .sim
            .world()
            .get::<Wallet>(player)
            .map_or(0, |w| w.total_copper_value());
        let player_stones = self
            .game
            .sim
            .world()
            .get::<Wallet>(player)
            .map_or(0, |w| w.low_stones);

        match tab {
            "natal" => {
                let na = self.game.sim.natal_alchemy().clone();
                let mut bindable = Vec::new();
                let mut reagents = Vec::new();
                let mut nurture_mats = Vec::new();
                let mut has_gu_jar = false;
                let mut has_guqin = false;
                let mut wine_count = 0u32;
                let mut pill_3c_count = 0u32;
                let mut talisman_count = 0u32;
                {
                    let world = self.game.sim.world();
                    let reg = self.game.sim.content();
                    let mut seen_eq = Vec::new();
                    if let Some(body) = world.get::<Body>(player) {
                        for ie in body.equipped() {
                            seen_eq.push(ie);
                            let sid = world.get::<StableId>(ie).map_or(0, |s| s.0);
                            let kind = world.get::<ItemKind>(ie).map_or("", |k| k.0.as_str());
                            let name = display_name(world, ie);
                            let cracked = world.get::<sim_core::components::ItemInstance>(ie).is_some_and(|i| i.cracked);
                            let is_gear = reg.items.get(kind).is_some_and(|d| d.equip.is_some());
                            if is_gear {
                                bindable.push(json!({ "sid": sid, "name": format!("{name} [E]"), "equipped": true, "cracked": cracked }));
                            }
                        }
                    }
                    if let Some(inv) = world.get::<Inventory>(player) {
                        for &ie in &inv.items {
                            if seen_eq.contains(&ie) {
                                continue;
                            }
                            let sid = world.get::<StableId>(ie).map_or(0, |s| s.0);
                            let kind = world.get::<ItemKind>(ie).map_or("", |k| k.0.as_str());
                            let name = display_name(world, ie);
                            if kind == "hundred_venom_gu_jar" { has_gu_jar = true; }
                            if kind == "jade_guqin_zither" { has_guqin = true; }
                            if kind == "aged_spirit_wine" { wine_count += 1; }
                            if kind == "three_corpse_brain_pill" { pill_3c_count += 1; }
                            if kind == "corpse_refining_talisman" { talisman_count += 1; }
                            let cracked = world.get::<sim_core::components::ItemInstance>(ie).is_some_and(|i| i.cracked);
                            let Some(def) = reg.items.get(kind) else { continue };
                            if def.equip.is_some() {
                                bindable.push(json!({ "sid": sid, "name": name, "equipped": false, "cracked": cracked }));
                            }
                            if matches!(kind, "spirit_iron_ore" | "cut_stone_block" | "polished_jade_slab" | "beast_core" | "heavenfall_star_iron" | "spirit_stone" | "mid_spirit_stone") {
                                nurture_mats.push(json!({ "sid": sid, "kind": kind, "name": name }));
                            }
                            let is_reagent = def.category != sim_core::content::ItemCategory::Weapon
                                && def.category != sim_core::content::ItemCategory::Armor
                                && !kind.contains("mask")
                                && !kind.contains("scroll")
                                && !kind.contains("ring")
                                && kind != "hundred_venom_gu_jar"
                                && kind != "jade_guqin_zither";
                            if is_reagent {
                                let (elem, pot) = reagent_element_and_potency(kind);
                                reagents.push(json!({
                                    "sid": sid,
                                    "kind": kind,
                                    "name": name,
                                    "element": elem,
                                    "potency": pot,
                                }));
                            }
                        }
                    }
                }
                let ppos = self.game.sim.player_pos().unwrap_or_default();
                let near_cauldron = self.game.sim.world().iter_entities().any(|e| {
                    e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 3)
                        && (e.get::<sim_core::components::PlacedStructure>().is_some_and(|ps| ps.kind == sim_core::components::BuildKind::PillFurnace)
                            || e.get::<sim_core::components::PlacedFurniture>().is_some_and(|pf| {
                                pf.def_id.contains("cauldron") || pf.def_id.contains("furnace") || pf.def_id.contains("hearth")
                            }))
                }) || na.natal.bound_name.to_ascii_lowercase().contains("cauldron");
                let (sel_slots, sel_fire) = parse_three_slots(sub_arg);
                let mut active_elems = Vec::new();
                for sid in sel_slots.iter() {
                    if *sid == 0 {
                        continue;
                    }
                    let kind = self
                        .game
                        .sim
                        .world()
                        .iter_entities()
                        .find(|er| er.get::<StableId>().is_some_and(|s| s.0 == *sid))
                        .and_then(|er| er.get::<ItemKind>().map(|k| k.0.clone()))
                        .unwrap_or_default();
                    active_elems.push(reagent_element_and_potency(&kind).0);
                }
                let elem_labels = [
                    active_elems.first().copied().unwrap_or("Empty"),
                    active_elems.get(1).copied().unwrap_or("Empty"),
                    active_elems.get(2).copied().unwrap_or("Empty"),
                ];
                let (harmony, verdict) = if active_elems.len() < 2 {
                    (0, "Load at least 2 carried reagents")
                } else {
                    let h_in = [
                        active_elems[0],
                        active_elems[1],
                        active_elems.get(2).copied().unwrap_or(active_elems[0]),
                    ];
                    let (mut hs, _) = cauldron_harmony_score(h_in, sel_fire);
                    hs += if near_cauldron { 8 } else { -10 };
                    let vd = if hs >= 85 { "Supreme Five Phase Harmony" }
                    else if hs >= 55 { "Balanced Synthesis" }
                    else if hs >= 25 { "Volatile Mixture" }
                    else { "Destructive Clash: Explosion Risk" };
                    (hs, vd)
                };
                let realm_order = self
                    .game
                    .sim
                    .world()
                    .get::<Cultivation>(player)
                    .and_then(|c| self.game.sim.content().realms.get(&c.realm))
                    .map_or(0, |r| r.order);
                let ap_cap = sim_core::gu_worms::aperture_capacity(realm_order);
                let ap_used = na.gu_roster.iter().filter(|g| g.in_aperture).count();
                let gu_list: Vec<Value> = na
                    .gu_roster
                    .iter()
                    .map(|g| {
                        json!({
                            "id": g.id,
                            "species": g.species.label(),
                            "role": g.species.role_note(),
                            "diet": g.species.diet_label(),
                            "rank": g.rank,
                            "hunger_days": g.hunger_days_left,
                            "dormant": g.dormant,
                            "injured": g.injured,
                            "in_aperture": g.in_aperture,
                            "is_vital": g.is_vital,
                            "is_active_moon": g.species == sim_core::gu_worms::GuSpecies::MoonlightGu,
                        })
                    })
                    .collect();
                let cur_day = (self.game.sim.world().resource::<sim_core::systems::GameTime>().ticks / sim_core::systems::TICKS_PER_DAY) as u32 + 1;
                let cellar: Vec<Value> = na
                    .cellar_jars
                    .iter()
                    .enumerate()
                    .map(|(i, j)| {
                        json!({
                            "idx": i,
                            "reagent": j.reagent_name,
                            "aged_days": cur_day.saturating_sub(j.buried_day),
                        })
                    })
                    .collect();
                let nearby_corpses: Vec<Value> = self
                    .game
                    .sim
                    .world()
                    .iter_entities()
                    .filter(|e| {
                        e.get::<Dead>().is_some()
                            && e.get::<sim_core::components::Corpse>().is_some()
                            && e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 1)
                    })
                    .map(|e| json!({
                        "sid": e.get::<StableId>().map_or(0, |s| s.0),
                        "name": e.get::<DisplayName>().map_or_else(|| "Fallen Body".to_string(), |d| d.0.clone()),
                    }))
                    .collect();
                let notebook: Vec<Value> = na
                    .notebook
                    .iter()
                    .enumerate()
                    .map(|(i, f)| {
                        json!({
                            "index": i,
                            "result_name": f.result_name,
                            "slots": f.slot_kinds,
                            "fire": format!("{:?}", f.fire),
                            "harmony": f.harmony_score,
                            "times_brewed": f.times_brewed,
                        })
                    })
                    .collect();
                let puppets: Vec<Value> = na
                    .puppets
                    .iter()
                    .map(|p| {
                        json!({
                            "name": p.original_name,
                            "technique": p.retained_technique,
                            "memory": p.haunting_memory,
                            "power": p.combat_power,
                        })
                    })
                    .collect();
                let avatar_alive = self
                    .game
                    .sim
                    .world()
                    .iter_entities()
                    .any(|er| er.contains::<sim_core::natal_alchemy::ArtifactSpiritAvatar>());
                json!({
                    "ok": true,
                    "tab": "natal",
                    "fabao": {
                        "name": na.natal.bound_name,
                        "tier": na.natal.evolution_tier,
                        "nourishment": na.natal.dantian_nourishment,
                        "spirit_name": na.natal.spirit_name,
                        "spirit_loyalty": na.natal.spirit_loyalty,
                        "avatar_active": na.natal.phantom_avatar_active || avatar_alive,
                        "shattered": na.natal.shattered,
                        "rogue": na.natal.rogue_masterless,
                        "bindable_items": bindable,
                    },
                    "cauldron": {
                        "last_brew": na.last_cauldron_brew.unwrap_or_default(),
                        "explosions": na.cauldron_explosions,
                        "three_slot_brews": na.three_slot_brews,
                        "reagents": reagents,
                        "near_cauldron": near_cauldron,
                        "harmony_score": harmony,
                        "harmony_verdict": verdict,
                        "harmony_elements": elem_labels,
                        "notebook": notebook,
                    },
                    "nurture_mats": nurture_mats,
                    "has_gu_jar": has_gu_jar,
                    "has_guqin": has_guqin,
                    "wine_count": wine_count,
                    "pill_3c_count": pill_3c_count,
                    "talisman_count": talisman_count,
                    "nearby_corpses": nearby_corpses,
                    "aperture_used": ap_used,
                    "aperture_cap": ap_cap,
                    "gu_roster": gu_list,
                    "cellar_jars": cellar,
                    "puppets": puppets,
                    "gu_rank": na.gu_rank,
                    "buried_wines": na.buried_wines,
                    "banquets_hosted": na.banquets_hosted,
                    "zither_aura": na.sonic_zither_aura,
                    "calligraphy_harmony": na.calligraphy_harmony_pct,
                })
                .to_string()
            }
            "physician" => {
                let mm = self.game.sim.martial_medicine().clone();
                let ppos = self.game.sim.player_pos().unwrap_or(GridPos::new(0, 0));
                let mut needle_rolls = 0u32;
                let mut flying_needles = 0u32;
                let mut brain_pills = 0u32;
                let mut bloodline_essences = 0u32;
                if let Some(inv) = self.game.sim.world().get::<Inventory>(player) {
                    for &ie in &inv.items {
                        if let Some(k) = self.game.sim.world().get::<ItemKind>(ie) {
                            match k.0.as_str() {
                                "silver_needle_roll" => needle_rolls += 1,
                                "flying_needle" => flying_needles += 1,
                                "three_corpse_brain_pill" => brain_pills += 1,
                                "bloodline_essence" => bloodline_essences += 1,
                                _ => {}
                            }
                        }
                    }
                }
                let mut nearby_targets = Vec::new();
                for er in self.game.sim.world().iter_entities() {
                    if er.id() == player
                        || er.get::<Dead>().is_some()
                        || er.get::<sim_core::components::Health>().is_none()
                        || er.get::<sim_core::components::PlacedFurniture>().is_some()
                    {
                        continue;
                    }
                    let (Some(gp), Some(sid), Some(dn)) = (
                        er.get::<GridPos>().copied(),
                        er.get::<StableId>().map(|s| s.0),
                        er.get::<DisplayName>().map(|d| d.0.clone()),
                    ) else {
                        continue;
                    };
                    let dist = ppos.chebyshev(gp);
                    if dist > 6 {
                        continue;
                    }
                    let title_tag = sim_core::titles_epithets::format_title_epithet_badge(self.game.sim.world(), er.id());
                    let hostile = er.contains::<sim_core::components::HostileAi>();
                    let hp = er.get::<sim_core::components::Health>().map_or((0, 0), |h| (h.current, h.max));
                    let debuff = mm.target_states.get(&sid).map(|st| {
                        let mut parts = Vec::new();
                        if st.mute_turns > 0 { parts.push(format!("Mute {}t", st.mute_turns)); }
                        if st.root_turns > 0 { parts.push(format!("Root {}t", st.root_turns)); }
                        if st.weaken_turns > 0 { parts.push(format!("Weak {}t", st.weaken_turns)); }
                        if st.rupture_turns > 0 { parts.push(format!("Rupture {}t", st.rupture_turns)); }
                        if st.latent_flaw { parts.push("Flaw".to_string()); }
                        parts.join(", ")
                    }).unwrap_or_default();
                    nearby_targets.push(json!({
                        "sid": sid,
                        "name": dn,
                        "title_tag": title_tag,
                        "dist": dist,
                        "hostile": hostile,
                        "hp": hp.0,
                        "max_hp": hp.1,
                        "debuff": debuff,
                    }));
                }
                nearby_targets.sort_by_key(|v| v["dist"].as_i64().unwrap_or(99));
                let leashes: Vec<Value> = mm
                    .leashed_servants
                    .iter()
                    .enumerate()
                    .map(|(i, l)| {
                        json!({
                            "index": i,
                            "name": l.victim_name,
                            "days_remaining": l.days_remaining,
                            "obedient": l.obedient,
                        })
                    })
                    .collect();
                let sealed: Vec<String> = mm.sealed_acupoints.iter().map(|a| format!("{a:?}")).collect();
                json!({
                    "ok": true,
                    "tab": "physician",
                    "sealed_acupoints": sealed,
                    "delayed_pending": mm.delayed_rupture_pending,
                    "delayed_detonations": mm.delayed_rupture_detonations,
                    "diagnoses_cured": mm.diagnoses_cured,
                    "flaws_planted": mm.covert_flaws_planted,
                    "combo_chain": mm.combo_chain,
                    "bloodline_purity": mm.bloodline_purity_pct,
                    "atavism_awakened": mm.atavism_awakened,
                    "dual_physique": mm.dual_physique_bred,
                    "entombed_years_total": mm.entombed_years_total,
                    "last_hibernation_report": mm.last_hibernation_report.unwrap_or_default(),
                    "crisis_wakeup_alert": mm.crisis_wakeup_alert.unwrap_or_default(),
                    "needle_rolls": needle_rolls,
                    "flying_needles": flying_needles,
                    "brain_pills": brain_pills,
                    "bloodline_essences": bloodline_essences,
                    "nearby_targets": nearby_targets,
                    "leashes": leashes,
                    "chemistry_cards": [
                        { "idx": 0, "name": "Lightning over Water", "desc": "Chain-shock arcs across flooded tiles" },
                        { "idx": 1, "name": "Freeze / Steam Cloud", "desc": "Frost-bind or blinding scalding vapor" },
                        { "idx": 2, "name": "Ignite Wine Gourd", "desc": "Blazing oil detonation & scorch patch" },
                        { "idx": 3, "name": "Shatter Cave Pillar", "desc": "Crushing debris slam across area" },
                        { "idx": 4, "name": "Midnight Jiangshi", "desc": "Raise yin-corpse from blood-soaked soil" },
                    ],
                })
                .to_string()
            }
            "nemeses" => {
                let board = self.game.sim.world().resource::<NemesisBoard>();
                let mut tiers = Vec::new();
                for rk in (0..=MAX_RANK).rev() {
                    let cards: Vec<Value> = board
                        .records
                        .iter()
                        .filter(|r| r.rank == rk)
                        .map(|r| {
                            let bb_name = r
                                .blood_brother
                                .and_then(|bid| board.get(bid).map(|b| b.name.clone()))
                                .unwrap_or_default();
                            let id_state = if !r.knows_player && r.encounters == 0 {
                                "silhouette"
                            } else if (r.creature.contains("masked") || r.creature.contains("cutthroat") || r.creature.contains("assassin")) && r.revealed < 2 {
                                "masked"
                            } else {
                                "known"
                            };
                            let traits_known: Vec<String> = r.known_traits().map(|t| format!("{}: {}", t.label(), t.description())).collect();
                            let history: Vec<String> = r.history.iter().rev().take(6).map(|h| format!("Day {} [{}]: {}", h.day, h.category, h.text)).collect();
                            let trophy_name = r.trophies.first().and_then(|t| t.name.clone()).unwrap_or_default();
                            json!({
                                "id": r.id,
                                "name": if id_state == "silhouette" { "???".to_string() } else { r.name.clone() },
                                "epithet": if id_state == "silhouette" { "Unseen Rival".to_string() } else { r.epithet.clone() },
                                "rank": r.rank,
                                "rank_label": r.rank_label(),
                                "level": r.level,
                                "faction": r.faction.replace('_', " "),
                                "grudge": r.grudge,
                                "status": r.status_label(),
                                "alive": r.is_active(),
                                "knows_player": r.knows_player,
                                "identity_state": id_state,
                                "blood_brother_id": r.blood_brother.unwrap_or(0),
                                "blood_brother_name": bb_name,
                                "adapted_element": r.adapted_element.clone().unwrap_or_default(),
                                "stolen_trophy": trophy_name,
                                "scars": r.scars,
                                "traits_known": traits_known,
                                "traits_hidden": r.hidden_traits(),
                                "wins": r.times_beat_player,
                                "escapes": r.times_fled,
                                "history": history,
                            })
                        })
                        .collect();
                    tiers.push(json!({
                        "rank": rk,
                        "label": RANK_LABELS[rk as usize],
                        "cards": cards,
                    }));
                }
                json!({
                    "ok": true,
                    "tab": "nemeses",
                    "enabled": board.enabled,
                    "player_copper": player_copper,
                    "tiers": tiers,
                })
                .to_string()
            }
            "tianji" => {
                let active_board = parse_board(sub_arg);
                let tj = self.game.sim.tianji().clone();
                let player_name = self
                    .game
                    .sim
                    .world()
                    .get::<DisplayName>(player)
                    .map_or_else(|| "Wanderer".to_string(), |n| n.0.clone());
                let (true_off, true_epi, true_sticky, mask_epi, mask_sticky) = {
                    let et = self
                        .game
                        .sim
                        .world()
                        .get::<sim_core::titles_epithets::EarnedTitles>(player)
                        .cloned()
                        .unwrap_or_default();
                    let t_e = et.active_epithet_entry(false);
                    let m_e = et.active_epithet_entry(true);
                    (
                        et.active_official_label().unwrap_or("Wandering Cultivator").to_string(),
                        t_e.map(|e| e.label.clone()).or(tj.player_epithet.clone()).unwrap_or_else(|| "Unmarked".to_string()),
                        t_e.is_some_and(|e| e.sticky),
                        m_e.map(|e| e.label.clone()).unwrap_or_else(|| tj.masked_epithet.clone()),
                        m_e.is_some_and(|e| e.sticky),
                    )
                };
                let booklet_count = self
                    .game
                    .sim
                    .world()
                    .get::<Inventory>(player)
                    .map_or(0usize, |inv| {
                        inv.items
                            .iter()
                            .filter(|&&it| {
                                self.game
                                    .sim
                                    .world()
                                    .get::<ItemKind>(it)
                                    .is_some_and(|k| k.0 == "tianji_jade_scroll")
                            })
                            .count()
                    });
                let d_tier = sim_core::tianji_scrolls::disguise_tier_for(self.game.sim.world(), player);
                let has_mask_item = d_tier != sim_core::tianji_scrolls::DisguiseTier::None;
                let entries: Vec<Value> = tj
                    .entries
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| e.board == active_board)
                    .map(|(global_idx, e)| {
                        let id_state = if e.is_player || e.revealed {
                            if active_board == RankingBoard::ScarletBountyRoll && !e.is_player {
                                "masked"
                            } else {
                                "known"
                            }
                        } else {
                            "silhouette"
                        };
                        json!({
                            "global_idx": global_idx,
                            "rank": e.rank,
                            "name": e.display_name(),
                            "epithet": e.display_title(),
                            "faction": if e.revealed { e.faction.replace('_', " ") } else { "???".to_string() },
                            "realm": if e.revealed { e.realm_or_grade.clone() } else { "???".to_string() },
                            "power": if e.revealed { e.power_score } else { 0 },
                            "revealed": e.revealed,
                            "is_player": e.is_player,
                            "eliminated": e.eliminated,
                            "identity_state": id_state,
                        })
                    })
                    .collect();
                json!({
                    "ok": true,
                    "tab": "tianji",
                    "board": match active_board {
                        RankingBoard::HeavenRoll => "heaven",
                        RankingBoard::ProdigyRoll => "prodigy",
                        RankingBoard::ScarletBountyRoll => "bounty",
                        RankingBoard::DivineRelicsRoll => "relics",
                    },
                    "board_label": active_board.label(),
                    "hidden_count": tj.hidden_count(),
                    "entries": entries,
                    "dual_identity": {
                        "true_name": player_name,
                        "true_title": true_off,
                        "true_epithet": true_epi,
                        "true_sticky": true_sticky,
                        "true_bounty": tj.unmasked_bounty,
                        "street_fame": tj.street_fame,
                        "discount_pct": tj.merchant_face_discount_pct,
                        "mask_active": tj.mask_active,
                        "has_mask_item": has_mask_item,
                        "disguise_tier": d_tier.as_key(),
                        "disguise_label": d_tier.label(),
                        "masked_alias": tj.masked_alias,
                        "masked_epithet": mask_epi,
                        "masked_sticky": mask_sticky,
                        "masked_bounty": tj.masked_bounty,
                        "booklet_count": booklet_count,
                        "tournament_champion": tj.tournament_champion.unwrap_or_default(),
                        "player_copper": player_copper,
                        "player_stones": player_stones,
                        "spin_cost": sim_core::titles_epithets::spin_legend_cost_copper(self.game.sim.world()),
                    },
                })
                .to_string()
            }
            "clan" => {
                let tree = self.game.sim.family_tree_view();
                let pid = self.game.sim.world().get::<StableId>(player).map_or(0, |s| s.0);
                let pname = self
                    .game
                    .sim
                    .world()
                    .get::<DisplayName>(player)
                    .map_or_else(|| "Protagonist".to_string(), |n| n.0.clone());
                let (p_off, p_epi) = sim_core::titles_epithets::display_title_and_epithet(self.game.sim.world(), player);
                let p_realm = self
                    .game
                    .sim
                    .world()
                    .get::<Cultivation>(player)
                    .and_then(|c| self.game.sim.content().realms.get(&c.realm).map(|r| r.stage_label(c.stage)))
                    .unwrap_or_else(|| "Mortal".to_string());
                let mut elders = Vec::new();
                let mut peers = Vec::new();
                let mut children = Vec::new();
                for m in &tree.members {
                    let epi = self
                        .game
                        .sim
                        .entity_by_id(StableId(m.id))
                        .map(|e| sim_core::titles_epithets::format_title_epithet_badge(self.game.sim.world(), e))
                        .unwrap_or_default();
                    let card = json!({
                        "id": m.id,
                        "name": m.name,
                        "bond": m.bond,
                        "age": m.age.unwrap_or(0),
                        "stage": m.stage,
                        "alive": m.alive,
                        "can_succeed": m.can_succeed,
                        "epithet": epi,
                    });
                    match m.bond.as_str() {
                        "parent" | "Parent" | "master" | "Master" => elders.push(card),
                        "child" | "Child" | "disciple" | "Disciple" => children.push(card),
                        _ => peers.push(card),
                    }
                }
                let ancestors: Vec<Value> = tree
                    .ancestors
                    .iter()
                    .map(|a| {
                        json!({
                            "id": a.id,
                            "name": a.name,
                            "realm": a.realm,
                            "age": a.age,
                            "cause": a.cause,
                            "epithet": a.epithet,
                        })
                    })
                    .collect();
                let clan_set = self.game.sim.world().resource::<ClanState>().heirlooms.clone();
                let mut consecratable = Vec::new();
                if let Some(inv) = self.game.sim.world().get::<Inventory>(player) {
                    for &ie in &inv.items {
                        let sid = self.game.sim.world().get::<StableId>(ie).map_or(0, |s| s.0);
                        let nm = display_name(self.game.sim.world(), ie);
                        consecratable.push(json!({
                            "sid": sid,
                            "name": nm,
                            "is_heirloom": clan_set.contains(&sid),
                        }));
                    }
                }
                let romance_pref = self.game.sim.romance_pref_label().to_string();
                let lb = self.game.sim.living_bonds();
                let pending_events: Vec<Value> = lb
                    .pending_events
                    .iter()
                    .map(|e| {
                        json!({
                            "id": e.id,
                            "day": e.day,
                            "actor_name": e.actor_name,
                            "title": e.title,
                            "summary": e.summary,
                            "choices": e.choices,
                        })
                    })
                    .collect();
                let duel_pacts: Vec<Value> = lb
                    .duel_pacts
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        json!({
                            "idx": i,
                            "rival_name": p.rival_name,
                            "faction_name": p.faction_name,
                            "due_day": p.due_day,
                            "resolved": p.resolved,
                            "won": p.won,
                        })
                    })
                    .collect();
                let roaming_heirs: Vec<Value> = lb
                    .roaming_heirs
                    .iter()
                    .map(|h| {
                        json!({
                            "npc_id": h.npc_id,
                            "name": h.name,
                            "realm_idx": h.realm_idx,
                            "age": h.age,
                            "tianji_ranked": h.tianji_ranked,
                            "current_region": h.current_region,
                        })
                    })
                    .collect();
                let jade_letters: Vec<Value> = lb
                    .jade_letters
                    .iter()
                    .rev()
                    .take(8)
                    .map(|l| {
                        json!({
                            "id": l.id,
                            "day": l.day,
                            "sender_name": l.sender_name,
                            "title": l.title,
                            "body": l.body,
                            "gift_copper": l.gift_copper,
                            "claimed": l.claimed,
                            "is_distress": l.is_distress,
                        })
                    })
                    .collect();
                json!({
                    "ok": true,
                    "tab": "clan",
                    "clan_name": tree.clan_name,
                    "generation": tree.generation,
                    "reputation": tree.clan_reputation,
                    "romance_pref": romance_pref,
                    "player_card": {
                        "id": pid,
                        "name": pname,
                        "realm": p_realm,
                        "title": p_off.unwrap_or_default(),
                        "epithet": p_epi.unwrap_or_default(),
                    },
                    "ancestors": ancestors,
                    "elders": elders,
                    "peers": peers,
                    "children": children,
                    "heirlooms": tree.heirlooms,
                    "consecratable": consecratable,
                    "pending_events": pending_events,
                    "duel_pacts": duel_pacts,
                    "roaming_heirs": roaming_heirs,
                    "jade_letters": jade_letters,
                })
                .to_string()
            }
            _ => json!({ "ok": false, "message": format!("Unknown Jianghu studio tab: {tab}") }).to_string(),
        }
    }

    /// Execute an action inside any of the 5 Phase 6 Visual Jianghu Studios.
    pub fn jianghu_studio_action(&mut self, tab: &str, act: &str, arg1: i64, arg2: &str) -> String {
        let res: Result<String, String> = match (tab, act) {
            ("natal", "nurture_fabao") => {
                let first_mat = if arg1 > 0 {
                    arg1 as u64
                } else if let Some(p_ent) = self.game.sim.player() {
                    let world = self.game.sim.world();
                    world.get::<Inventory>(p_ent).and_then(|inv| {
                        inv.items.iter().copied().find(|&e| {
                            world.get::<ItemKind>(e).is_some_and(|k| {
                                matches!(k.0.as_str(), "spirit_iron_ore" | "cut_stone_block" | "polished_jade_slab" | "beast_core" | "heavenfall_star_iron" | "spirit_stone" | "mid_spirit_stone")
                            })
                        }).and_then(|e| world.get::<StableId>(e).map(|s| s.0))
                    }).unwrap_or(0)
                } else {
                    0
                };
                self.game.sim.natal_alchemy_action(NatalAlchemyAction::NurtureFabaoWithMaterial(first_mat))
            }
            ("natal", "repair_relic") => self.game.sim.natal_alchemy_action(NatalAlchemyAction::RepairCrackedRelic(arg1.max(0) as u64)),
            ("natal", "bind_item") => self.game.sim.natal_alchemy_action(NatalAlchemyAction::BindSpecificItem(arg1.max(0) as u64)),
            ("natal", "toggle_avatar") => self.game.sim.natal_alchemy_action(NatalAlchemyAction::ProjectArtifactSpiritAvatar),
            ("natal", "quench_item") => self.game.sim.natal_alchemy_action(NatalAlchemyAction::QuenchSpecificItem {
                item_sid: arg1.max(0) as u64,
                medium: parse_quench(arg2),
            }),
            ("natal", "brew_three_slot") => {
                let (slots, fire) = parse_three_slots(arg2);
                self.game.sim.natal_alchemy_action(NatalAlchemyAction::BrewThreeSlotCauldron { slots, fire })
            }
            ("natal", "rebrew_notebook") => self.game.sim.natal_alchemy_action(NatalAlchemyAction::RebrewNotebookFormula(arg1.max(0) as usize)),
            ("natal", "refine_puppet") => self.game.sim.natal_alchemy_action(NatalAlchemyAction::StudioRefineCorpsePuppet(arg1.max(0) as u64)),
            ("natal", "feed_gu") => self.game.sim.gu_action(sim_core::gu_worms::GuAction::ManualFeedGu(arg1.max(0) as u32)),
            ("natal", "gu_refine") => {
                let mut parts = arg2.split(',');
                let r1 = parts.next().and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(0);
                let r2 = parts.next().and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(0);
                self.game.sim.gu_action(sim_core::gu_worms::GuAction::RefineNewGu { r1_sid: r1, r2_sid: r2 })
            }
            ("natal", "gu_fuse") => {
                let mut parts = arg2.split(',');
                let a = parts.next().and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0);
                let b = parts.next().and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0);
                self.game.sim.gu_action(sim_core::gu_worms::GuAction::FuseGuRank { gu_id_a: a, gu_id_b: b, catalyst_sid: arg1.max(0) as u64 })
            }
            ("natal", "gu_host") => self.game.sim.gu_action(sim_core::gu_worms::GuAction::ToggleApertureHost(arg1.max(0) as u32)),
            ("natal", "gu_vital") => self.game.sim.gu_action(sim_core::gu_worms::GuAction::BindVitalGu(arg1.max(0) as u32)),
            ("natal", "gu_cast") => self.game.sim.gu_action(sim_core::gu_worms::GuAction::CastActiveGu { gu_id: arg1.max(0) as u32, target_sid: 0 }),
            ("natal", "cook_wine") => self.game.sim.natal_alchemy_action(NatalAlchemyAction::BuryWineJar(arg1.max(0) as u64)),
            ("natal", "unearth_wine") => self.game.sim.natal_alchemy_action(NatalAlchemyAction::UnearthWineJar(arg1.max(0) as usize)),
            ("natal", "banquet_ally") => self.game.sim.natal_alchemy_action(NatalAlchemyAction::StudioHostBanquet(false)),
            ("natal", "banquet_poison") => self.game.sim.natal_alchemy_action(NatalAlchemyAction::StudioHostBanquet(true)),
            ("natal", "zither_calm") => self.game.sim.natal_alchemy_action(NatalAlchemyAction::StudioPlayGuqin(false)),
            ("natal", "zither_martial") => self.game.sim.natal_alchemy_action(NatalAlchemyAction::StudioPlayGuqin(true)),
            ("physician", "acupoint") => self.game.sim.martial_medicine_action(MartialMedicineAction::StrikeAcupointTarget {
                target_sid: arg1.max(0) as u64,
                kind: parse_acupoint(arg2),
            }),
            ("physician", "silver_needle") => self.game.sim.martial_medicine_action(MartialMedicineAction::SilverNeedleTarget {
                target_sid: arg1.max(0) as u64,
            }),
            ("physician", "gold_flaw") => self.game.sim.martial_medicine_action(MartialMedicineAction::PlantCovertNeedleFlaw {
                target_sid: arg1.max(0) as u64,
            }),
            ("physician", "implant_leash") => self.game.sim.martial_medicine_action(MartialMedicineAction::ImplantThreeCorpseTarget {
                target_sid: arg1.max(0) as u64,
            }),
            ("physician", "renew_leash") => self.game.sim.martial_medicine_action(MartialMedicineAction::GrantThreeCorpseAntidote(arg1.max(0) as usize)),
            ("physician", "chemistry") => self.game.sim.martial_medicine_action(MartialMedicineAction::TriggerTileChemistry(parse_reaction(arg1))),
            ("physician", "combo") => self.game.sim.martial_medicine_action(MartialMedicineAction::ExecuteComboStrike(parse_aoe(arg2))),
            ("physician", "bloodline_art") => self.game.sim.martial_medicine_action(MartialMedicineAction::CastBloodlineSecretArt),
            ("physician", "bloodline_temper") => self.game.sim.martial_medicine_action(MartialMedicineAction::StudioTemperBloodline(arg1.max(0) as u64)),
            ("physician", "spirit_ice") => self.game.sim.martial_medicine_action(MartialMedicineAction::EntombInSpiritIce(arg1.clamp(1, 200) as u32)),
            ("nemeses", "pin_atlas") => self.game.sim.pin_nemesis_on_atlas(arg1.max(0) as u64),
            ("nemeses", "shadow_contract") => self.game.sim.contract_nemesis_shadow_pavilion(arg1.max(0) as u64),
            ("tianji", "buy_booklet") => self.game.sim.tianji_action(TianjiAction::BuyTianjiBooklet),
            ("tianji", "read_booklet") => self.game.sim.tianji_action(TianjiAction::ReadCarriedJadeBooklet),
            ("tianji", "inspect_board") => self.game.sim.tianji_action(TianjiAction::InspectNoticeBoard),
            ("tianji", "toggle_mask") => self.game.sim.tianji_action(TianjiAction::ToggleThousandFacesMask),
            ("tianji", "erase_alias") => self.game.sim.tianji_action(TianjiAction::EraseCompromisedAlias(arg1.clamp(0, 8) as u8)),
            ("tianji", "spin_legend") => self.game.sim.title_epithet_action(
                sim_core::titles_epithets::TitleEpithetAction::SpinNewLegend {
                    masked: self.game.sim.tianji().mask_active,
                },
            ),
            ("tianji", "plant_rumor") => self.game.sim.tianji_action(TianjiAction::PlantFalseRumor(arg1.max(0) as u8)),
            ("tianji", "shadow_hit") => self.game.sim.tianji_action(TianjiAction::HireShadowPavilion(arg1.max(0) as u8)),
            ("tianji", "crusade") => self.game.sim.tianji_action(TianjiAction::LaunchCrusadeCoalition),
            ("tianji", "challenge") => self.game.sim.tianji_action(TianjiAction::ChallengeRankedTianjiao(arg1.max(0) as u8)),
            ("tianji", "tournament") => self.game.sim.tianji_action(TianjiAction::EnterContinentalGrandTournament),
            ("clan", "cycle_romance") => self
                .game
                .sim
                .cycle_romance_pref()
                .ok_or_else(|| "Unable to cycle romance preference.".to_string()),
            ("clan", "toggle_heirloom") => {
                let target_opt = self
                    .game
                    .sim
                    .world()
                    .iter_entities()
                    .find(|er| er.get::<StableId>().is_some_and(|s| s.0 == arg1.max(0) as u64))
                    .map(|er| er.id());
                match target_opt {
                    Some(target_e) => {
                        self.game.act(sim_core::Action::ToggleHeirloom(target_e));
                        Ok("Updated Clan Heirloom vault.".to_string())
                    }
                    None => Err("Item not found.".to_string()),
                }
            }
            ("clan", "succeed_as") => self.game.sim.succeed_as(arg1.max(0) as u64),
            ("clan", "bond_event") => {
                let choice = arg2.parse::<u8>().unwrap_or(0);
                self.game.sim.resolve_living_bond_event(arg1.max(0) as u64, choice)
            }
            ("clan", "heir_path") => {
                let path = match arg2 {
                    "party" => sim_core::living_bonds::HeirPath::KeepInParty,
                    "sect" => sim_core::living_bonds::HeirPath::AssignToSect,
                    _ => sim_core::living_bonds::HeirPath::SendToRoamJianghu,
                };
                self.game.sim.assign_adult_heir_path(arg1.max(0) as u64, path)
            }
            ("clan", "claim_letter") => self.game.sim.claim_jade_letter(arg1.max(0) as u64),
            ("clan", "duel_pact") => self.game.sim.resolve_three_year_duel_pact(arg1.max(0) as usize),
            _ => Err(format!("Unknown Jianghu studio action: {tab}/{act}")),
        };
        match res {
            Ok(msg) => {
                self.game.revision += 1;
                self.ui.revision = self.ui.revision.saturating_add(1);
                json!({ "ok": true, "message": msg }).to_string()
            }
            Err(err) => json!({ "ok": false, "message": err }).to_string(),
        }
    }

    /// Return `96×96` RGBA portrait bytes for Nemesis, Tianji, Dual-Identity, or Clan cards.
    pub fn jianghu_portrait_rgba(&mut self, kind: &str, id: i64) -> Vec<u8> {
        let Some(style) = self.game.sim.content().portrait_style.as_ref() else {
            return Vec::new();
        };
        let pal = style.palette.clone();
        match kind {
            "nemesis" => self
                .game
                .sim
                .nemesis_portrait_viewed(id.max(0) as u64)
                .map(|(_, bytes)| bytes)
                .unwrap_or_default(),
            "tianji_heaven" => self.game.sim.tianji_entry_portrait_rgba(RankingBoard::HeavenRoll, id.clamp(1, 255) as u8),
            "tianji_prodigy" => self.game.sim.tianji_entry_portrait_rgba(RankingBoard::ProdigyRoll, id.clamp(1, 255) as u8),
            "tianji_bounty" => self.game.sim.tianji_entry_portrait_rgba(RankingBoard::ScarletBountyRoll, id.clamp(1, 255) as u8),
            "player_true" => self
                .game
                .sim
                .player_dual_identity_portraits()
                .0
                .map(|img| img.to_rgba(&pal))
                .unwrap_or_default(),
            "player_masked" => self
                .game
                .sim
                .player_dual_identity_portraits()
                .1
                .map(|img| img.to_rgba(&pal))
                .unwrap_or_default(),
            "clan_member" => self.game.sim.clan_member_portrait_rgba(id.max(0) as u64, false),
            "clan_ancestor" => self.game.sim.clan_member_portrait_rgba(id.max(0) as u64, true),
            _ => Vec::new(),
        }
    }
}
