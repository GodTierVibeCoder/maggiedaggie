//! Split-pane Cultivation & 14-Meridian Studio JSON, actions, and UI notification draining.

use crate::input::Frontend;
use crate::ui::menus::{execute, finalize_open_menu};
use crate::ui::MenuCommand;
use serde_json::{Value, json};
use sim_core::ascension_paths::{AscensionPathAction, CrucibleHazard, soul_tier_required_exp};
use sim_core::components::{Body, Cultivation, Health, Inventory, ItemKind, PartCondition, StableId};
use sim_core::content::ItemCategory;
use sim_core::crafts::count_inventory_item;
use sim_core::scene_popups::ScenePopupQueue;
use sim_core::Action;
use super::*;

impl Frontend {
    /// Rich JSON payload for the split-pane Cultivation & 14-Meridian Studio (`godot/xianlu/cultivation_studio_ui.gd`).
    pub fn cultivation_studio_json(&mut self) -> String {
        let Some(player) = self.game.sim.controlled_creature() else {
            return json!({ "ok": false }).to_string();
        };
        let cv = self.game.sim.cultivation(player);
        let prof = self.game.sim.profile(player);
        let qi_cap_pct = sim_core::meridians::qi_capacity_percent(self.game.sim.world(), player);
        let mut meridians = Vec::new();
        if let Some(body) = self.game.sim.world().get::<Body>(player) {
            for (idx, p) in body.parts.iter().filter(|p| p.internal).enumerate() {
                let (nx, ny) = meridian_chart_coords(idx, &p.name, &p.kind);
                let cond = match p.condition {
                    PartCondition::Healthy => "healthy",
                    PartCondition::Blocked => "blocked",
                    PartCondition::Damaged => "damaged",
                    PartCondition::Severed => "severed",
                };
                meridians.push(json!({
                    "id": p.id,
                    "name": p.name,
                    "kind": p.kind,
                    "condition": cond,
                    "x": nx,
                    "y": ny,
                }));
            }
        }
        // Tribulation readiness heuristic.
        let (hp_cur, hp_max) = self
            .game
            .sim
            .world()
            .get::<Health>(player)
            .map_or((1, 1), |h| (h.current, h.max.max(1)));
        let armor = self.game.sim.inventory(player).map_or(0, |i| i.armor);
        let pills = count_inventory_item(self.game.sim.world(), player, "foundation_pill")
            + count_inventory_item(self.game.sim.world(), player, "qi_gathering_pill");
        let trib_ready = ((hp_cur * 55 / hp_max) + (qi_cap_pct as i32 * 30 / 100) + armor.min(10) + (pills as i32 * 5).min(15)).clamp(5, 100);

        // Carried method manuals / scriptures.
        let mut manuals = Vec::new();
        if let Some(inv) = self.game.sim.inventory(player) {
            for it in &inv.carried {
                if it.category == ItemCategory::Manual {
                    manuals.push(json!({
                        "sid": it.id.0,
                        "name": it.display_name,
                        "def_id": item_def_id(self, it.entity),
                    }));
                }
            }
        }

        // Ti Xiu & Pure Soul status + unlocked catalyst counts.
        let now_tick = self.game.sim.world().resource::<sim_core::systems::GameTime>().ticks;
        let ap = self.game.sim.ascension_paths();
        let temper_cd = ap.tixiu.last_temper_tick.saturating_add(80).saturating_sub(now_tick);
        let refine_cd = ap.soul.last_refine_tick.saturating_add(120).saturating_sub(now_tick);
        let sanity = self
            .game
            .sim
            .world()
            .get::<sim_core::persona_stats::PersonaStats>(player)
            .map_or(100, |p| p.sanity);
        let is_xinmo = self.game.sim.player_species() == sim_core::species::PlayableSpecies::HeartDemon;
        let body_req = if ap.tixiu.realm == sim_core::ascension_paths::BodyTemperingRealm::ShatterVoidBodyGod {
            sim_core::ascension_paths::unbound_required_crucible(ap.tixiu.unbound_flesh_tier)
        } else {
            ap.tixiu.realm.required_crucible()
        };
        let body_can_bt = ap.tixiu.realm.tier() < 9 && ap.tixiu.crucible_progress >= body_req;
        let is_rootless = sim_core::ascension_paths::is_pure_rootless(self.game.sim.world(), player);
        let unbound_tier = ap.tixiu.unbound_flesh_tier;
        let unbound_req = sim_core::ascension_paths::unbound_required_crucible(unbound_tier);
        let can_shatter_ceiling = ap.tixiu.realm == sim_core::ascension_paths::BodyTemperingRealm::ShatterVoidBodyGod
            && is_rootless
            && unbound_tier < sim_core::ascension_paths::UNBOUND_MAX_TIER
            && ap.tixiu.crucible_progress >= unbound_req;
        let anti_qi_pct = sim_core::ascension_paths::unbound_anti_qi_reduction_pct(self.game.sim.world(), player);
        let dantian_shattered = sim_core::meridians::is_dantian_shattered(self.game.sim.world(), player);
        let can_patron_miracle = {
            let silver = self.game.sim.world().get::<sim_core::components::Wallet>(player).map_or(0, |w| w.total_copper_value());
            let pol = self.game.sim.world().resource::<sim_core::sect_politics::SectPoliticsState>();
            let founded = self.game.sim.world().resource::<sim_core::sect::SectState>().founded;
            let emp = self.game.sim.world().resource::<sim_core::mortal_empire::MortalEmpireState>();
            let sect_ok = (founded || pol.enrolled_faction.is_some()) && (pol.merit >= 80 || pol.rank >= sim_core::sect::SectRank::CoreDisciple);
            let emp_ok = emp.imperial_merit >= 60 || emp.is_state_preceptor || emp.player_is_emperor;
            dantian_shattered && silver >= 150 && (sect_ok || emp_ok)
        };
        let patron_status = {
            let silver = self.game.sim.world().get::<sim_core::components::Wallet>(player).map_or(0, |w| w.total_copper_value());
            let pol = self.game.sim.world().resource::<sim_core::sect_politics::SectPoliticsState>();
            let emp = self.game.sim.world().resource::<sim_core::mortal_empire::MortalEmpireState>();
            format!("Need 150c ({silver}/150) + Sect Merit {}/80 or Imperial {}/60", pol.merit, emp.imperial_merit)
        };
        let find_unlocked_sid = |ids: &[&str]| -> u64 {
            let w = self.game.sim.world();
            let Some(inv) = w.get::<Inventory>(player) else { return 0 };
            for &it in &inv.items {
                if sim_core::storage_stacking::item_locked(w, it) {
                    continue;
                }
                if let Some(k) = w.get::<ItemKind>(it)
                    && ids.contains(&k.0.as_str())
                {
                    return w.get::<StableId>(it).map_or(0, |s| s.0);
                }
            }
            0
        };
        let nirvana_pill_sid = find_unlocked_sid(&["nine_turn_nirvana_pill"]);
        let usurper_sid = find_unlocked_sid(&["crimson_dantian_usurper_pill", "harvested_golden_core"]);
        let body_can_punch = ap.tixiu.realm.tier() >= 8;
        let beast_food = ["beast_core", "ginseng_beast_broth", "braised_spirit_carp", "blood_tempering_pill", "spirit_carp", "lingzhi", "meat_bun"]
            .iter()
            .map(|id| count_inventory_item(self.game.sim.world(), player, id))
            .sum::<u32>();
        let bath_cats = ["yao_blood_tub_essence", "blood_tempering_pill", "beast_core"]
            .iter()
            .map(|id| count_inventory_item(self.game.sim.world(), player, id))
            .sum::<u32>();
        let soul_cats = ["soul_cleansing_incense", "spirit_stone"]
            .iter()
            .map(|id| count_inventory_item(self.game.sim.world(), player, id))
            .sum::<u32>();
        let soul_req = soul_tier_required_exp(ap.soul.soul_tier);
        let soul_can_bt = ap.soul.soul_tier < 6 && ap.soul.soul_exp >= soul_req;

        let techniques: Vec<Value> = cv
            .as_ref()
            .map(|c| {
                c.techniques
                    .iter()
                    .map(|t| {
                        json!({
                            "slot": t.slot,
                            "name": t.name,
                            "qi_cost": t.qi_cost,
                            "mastery": t.mastery_label,
                            "exp": t.exp,
                            "next_exp": t.next_exp,
                            "description": t.description,
                            "zero_qi": t.qi_cost == 0,
                            "unbound_enhanced": t.qi_cost == 0 && unbound_tier >= 1,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        let ppos = self.game.sim.player_pos().unwrap_or_default();
        let has_severed_limb = self
            .game
            .sim
            .world()
            .get::<sim_core::components::Body>(player)
            .is_some_and(|b| {
                b.parts
                    .iter()
                    .any(|p| !p.internal && p.condition == sim_core::components::PartCondition::Severed)
            });
        let (wild_lava, wild_frost, wild_grav) = {
            let w_mut = self.game.sim.world_mut();
            (
                sim_core::crucible_soul_depth::nearby_crucible_source(
                    w_mut,
                    ppos,
                    sim_core::ascension_paths::CrucibleHazard::LavaCrucible,
                )
                .map(|(_, _, lbl)| lbl.to_string())
                .unwrap_or_default(),
                sim_core::crucible_soul_depth::nearby_crucible_source(
                    w_mut,
                    ppos,
                    sim_core::ascension_paths::CrucibleHazard::GlacierAbyss,
                )
                .map(|(_, _, lbl)| lbl.to_string())
                .unwrap_or_default(),
                sim_core::crucible_soul_depth::nearby_crucible_source(
                    w_mut,
                    ppos,
                    sim_core::ascension_paths::CrucibleHazard::TitanGravity,
                )
                .map(|(_, _, lbl)| lbl.to_string())
                .unwrap_or_default(),
            )
        };
        let carried_weapons: Vec<Value> = self
            .game
            .sim
            .inventory(player)
            .map(|inv| {
                inv.carried
                    .iter()
                    .filter(|it| it.category == ItemCategory::Weapon)
                    .map(|it| {
                        json!({
                            "sid": it.id.0,
                            "name": it.display_name,
                            "bound": self.game.sim.ascension_paths().soul.bound_blade_sids.contains(&it.id.0),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let ts = self.game.sim.world().resource::<sim_core::cultivation::TribulationState>();
        let imm = self.game.sim.world().resource::<sim_core::immortal::ImmortalState>();
        let ap = self.game.sim.ascension_paths();
        let trib_phase8_json = json!({
            "active": ts.active.is_some(),
            "waves_left": ts.active.as_ref().map_or(0, |a| a.waves_left),
            "waves_done": ts.active.as_ref().map_or(0, |a| a.waves_done),
            "ascension_storm": ts.ascension_storm,
            "fist_shatter_stance": ts.fist_shatter_stance,
            "bolts_punched": ts.bolts_punched,
            "bolts_severed": ts.bolts_severed,
            "celestial_gate_open": imm.celestial_gate_open,
            "earth_bound_sovereign": imm.earth_bound_sovereign,
            "steles_count": imm.ascension_steles.len(),
            "can_summon_ascension": cv.as_ref().is_some_and(|c| c.realm == "tribulation_transcendence")
                || ap.tixiu.realm == sim_core::ascension_paths::BodyTemperingRealm::ShatterVoidBodyGod
                || ap.soul.soul_tier >= 6,
        });
        let totem_key = match ap.tixiu.dharma_totem {
            sim_core::ascension_paths::YaoDharmaTotem::None => "none",
            sim_core::ascension_paths::YaoDharmaTotem::DragonElephant => "dragon_elephant",
            sim_core::ascension_paths::YaoDharmaTotem::VajraApe => "vajra_ape",
            sim_core::ascension_paths::YaoDharmaTotem::WhiteTiger => "white_tiger",
            sim_core::ascension_paths::YaoDharmaTotem::BasaltTortoise => "basalt_tortoise",
        };
        let tixiu_json = json!({
            "realm": ap.tixiu.realm.label(),
            "tier": ap.tixiu.realm.tier(),
            "crucible": ap.tixiu.crucible_progress,
            "required": body_req,
            "vitality": ap.tixiu.blood_vitality,
            "max_vitality": ap.tixiu.max_blood_vitality,
            "shackles": ap.tixiu.shackles_worn,
            "burst_turns": ap.tixiu.unlatched_burst_turns,
            "can_breakthrough": body_can_bt,
            "can_punch_thunder": body_can_punch,
            "temper_cd": if ap.tixiu.last_temper_tick > 0 { temper_cd } else { 0 },
            "food_count": beast_food,
            "bath_count": bath_cats,
            "unbound_tier": unbound_tier,
            "unbound_label": sim_core::ascension_paths::unbound_tier_label(unbound_tier),
            "unbound_next_label": sim_core::ascension_paths::unbound_tier_label((unbound_tier + 1).min(4)),
            "unbound_required": unbound_req,
            "can_shatter_ceiling": can_shatter_ceiling,
            "anti_qi_pct": anti_qi_pct,
            "hybrid_scar": ap.tixiu.hybrid_graft_scar,
            "shattered_vow": ap.tixiu.shattered_dantian_vow,
            "region_tiers": ap.tixiu.region_tiers,
            "region_exp": ap.tixiu.region_exp,
            "over_temper_streak": ap.tixiu.over_temper_streak,
            "overdrive_turns": ap.tixiu.overdrive_turns,
            "exhaustion_turns": ap.tixiu.exhaustion_turns,
            "dharma_totem": totem_key,
            "dharma_totem_label": ap.tixiu.dharma_totem.label(),
            "has_severed_limb": has_severed_limb,
            "nearby_lava": wild_lava,
            "nearby_frost": wild_frost,
            "nearby_gravity": wild_grav,
        });
        let dantian_fork_json = json!({
            "shattered": dantian_shattered,
            "vow_active": ap.tixiu.shattered_dantian_vow,
            "can_patron_miracle": can_patron_miracle,
            "patron_status": patron_status,
            "nirvana_pill_sid": nirvana_pill_sid,
            "usurper_sid": usurper_sid,
        });
        let soul_json = json!({
            "tier": ap.soul.soul_tier,
            "exp": ap.soul.soul_exp,
            "required": soul_req,
            "force": ap.soul.soul_force,
            "max_force": ap.soul.max_soul_force,
            "blades": ap.soul.telekinetic_blades,
            "astral_turns": ap.soul.astral_projection_turns,
            "illusion_turns": ap.soul.illusion_domain_turns,
            "can_breakthrough": soul_can_bt,
            "refine_cd": if ap.soul.last_refine_tick > 0 { refine_cd } else { 0 },
            "catalyst_count": soul_cats,
            "severings": ap.soul.severings,
            "active_severing_trial": ap.soul.active_severing_trial,
            "severing_choice": match ap.soul.active_severing_choice {
                Some(sim_core::ascension_paths::SoulSeveringChoice::RuthlessWangQing) => "wang_qing",
                Some(sim_core::ascension_paths::SoulSeveringChoice::PassionateYouQing) => "you_qing",
                None => "",
            },
            "fenshen_alive": ap.soul.fenshen_sid.is_some(),
            "fenshen_guard_mode": ap.soul.fenshen_guard_mode,
            "bound_blade_sids": ap.soul.bound_blade_sids,
            "carried_weapons": carried_weapons,
            "yin_soul_turns": ap.soul.yin_soul_turns,
            "decoy_count": ap.soul.decoy_sids.len(),
        });
        let xinmo_json = json!({
            "host_name": ap.xinmo.host_name,
            "host_realm": ap.xinmo.host_realm,
            "obsession": ap.xinmo.host_obsession,
            "erosion": ap.xinmo.erosion,
            "seized_body": ap.xinmo.seized_body,
            "riding_host": ap.xinmo.riding_host,
            "masquerade": ap.xinmo.masquerade,
            "demon_seeds": ap.xinmo.demon_seeds,
            "seeded_hosts": ap.xinmo.seeded_hosts.len(),
            "vessels_claimed": ap.xinmo.vessels_claimed,
            "in_mind_sea": ap.xinmo.in_mind_sea,
        });
        let aura_stance_json = self
            .game
            .sim
            .player()
            .map(|p| {
                let s = sim_core::weiya::aura_stance_of(self.game.sim.world(), p);
                json!({
                    "key": s.key(),
                    "label": s.label(),
                    "description": s.description(),
                })
            })
            .unwrap_or_else(|| json!({ "key": "unleashed", "label": "Unleashed", "description": "" }));

        let custom_arts_forge_json = {
            use sim_core::dao_creation::{
                CustomArtKind, CustomArtsRegistry, domain_comprehension_score, grade_for_score,
                predicted_flaw_count,
            };
            let (can_forge_martial, can_forge_method) = self.game.sim.custom_art_realm_gates();
            let qi_cur = cv.as_ref().map_or(0, |c| c.qi);
            let blank_slips = count_inventory_item(self.game.sim.world(), player, "blank_jade_slip");
            let active_method_id = self
                .game
                .sim
                .world()
                .get::<Cultivation>(player)
                .and_then(|c| c.method.clone())
                .unwrap_or_default();
            let player_daos = self
                .game
                .sim
                .world()
                .get::<sim_core::components::DaoMastery>(player)
                .map(|dm| dm.daos.clone())
                .unwrap_or_default();
            let mut dao_entries: Vec<(u32, String, Value)> = self
                .game
                .sim
                .content()
                .daos
                .iter()
                .map(|(id, def)| {
                    let pts = player_daos.get(id).copied().unwrap_or(0);
                    let base_score = domain_comprehension_score(
                        self.game.sim.world(),
                        player,
                        id,
                        CustomArtKind::MartialStrike,
                    );
                    let (base_grade, base_perfection) = grade_for_score(base_score);
                    let base_flaws = predicted_flaw_count(base_score);
                    let leap_score = domain_comprehension_score(
                        self.game.sim.world(),
                        player,
                        id,
                        CustomArtKind::FootworkLeap,
                    );
                    let (leap_grade, leap_perfection) = grade_for_score(leap_score);
                    let leap_flaws = predicted_flaw_count(leap_score);
                    let short_label = capitalize_word(id);
                    let default_element = def.element.map_or("", |e| e.label());
                    (
                        pts,
                        id.clone(),
                        json!({
                            "id": id,
                            "name": def.name,
                            "short_label": short_label,
                            "points": pts,
                            "default_element": default_element,
                            "base_score": base_score,
                            "base_grade": base_grade,
                            "base_perfection": base_perfection,
                            "base_flaws": base_flaws,
                            "leap_score": leap_score,
                            "leap_grade": leap_grade,
                            "leap_perfection": leap_perfection,
                            "leap_flaws": leap_flaws,
                        }),
                    )
                })
                .collect();
            dao_entries.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
            let daos_json: Vec<Value> = dao_entries.into_iter().map(|(_, _, v)| v).collect();

            let art_kinds_json = json!([
                {
                    "id": "martial_strike",
                    "label": "Martial Strike",
                    "requires_core": false,
                    "summary": "Close-range strike infused with Dao intent.",
                },
                {
                    "id": "qi_bolt",
                    "label": "Qi Projection",
                    "requires_core": false,
                    "summary": "Ranged qi projectile scaling with comprehension.",
                },
                {
                    "id": "footwork_leap",
                    "label": "Footwork Art",
                    "requires_core": false,
                    "summary": "Movement leap art scaling with lightness & Dao.",
                },
                {
                    "id": "guard_heal",
                    "label": "Breathing Recovery",
                    "requires_core": false,
                    "summary": "Self-restoration circulation technique.",
                },
                {
                    "id": "cultivation_method",
                    "label": "Cultivation Scripture",
                    "requires_core": true,
                    "summary": "Original breathing scripture for idle cultivation.",
                },
            ]);
            let elements_json = json!([
                { "id": "auto", "label": "Auto (Dao)" },
                { "id": "wood", "label": "Wood" },
                { "id": "fire", "label": "Fire" },
                { "id": "earth", "label": "Earth" },
                { "id": "metal", "label": "Metal" },
                { "id": "water", "label": "Water" },
            ]);
            let mut founded: Vec<Value> = Vec::new();
            let (founded_count, founded_cap, cooldown_days_left, heart_demon) = {
                let reg_opt = self.game.sim.world().get_resource::<CustomArtsRegistry>();
                let cnt = reg_opt.map_or(0, |r| r.techniques.len() + r.methods.len());
                let cur_day = self.game.sim.world().resource::<sim_core::systems::GameTime>().day() as u32;
                let next_day = reg_opt.map_or(0, |r| r.next_forge_day);
                let r_ord = self
                    .game
                    .sim
                    .world()
                    .get::<Cultivation>(player)
                    .and_then(|c| self.game.sim.content().realms.get(&c.realm))
                    .map_or(0, |r| r.order);
                let hd = self.game.sim.world().get::<Cultivation>(player).map_or(0, |c| c.heart_demon);
                (
                    cnt,
                    sim_core::dao_creation::max_custom_arts_for_realm(r_ord),
                    next_day.saturating_sub(cur_day),
                    hd,
                )
            };
            let (sect_founded, engraved_art_ids) = self
                .game
                .sim
                .world()
                .get_resource::<sim_core::sect::SectState>()
                .map_or((false, Vec::new()), |s| (s.founded, s.engraved_art_ids.clone()));
            let teachable_allies: Vec<Value> = self
                .game
                .sim
                .world()
                .iter_entities()
                .filter(|er| {
                    er.id() != player
                        && er.get::<sim_core::components::Dead>().is_none()
                        && (er.get::<sim_core::components::Companion>().is_some()
                            || er.get::<sim_core::sect::ColonistAi>().is_some())
                })
                .filter_map(|er| {
                    let sid = er.get::<sim_core::components::StableId>()?.0;
                    let name = er
                        .get::<sim_core::components::DisplayName>()
                        .map_or_else(|| "Ally".to_string(), |n| n.0.clone());
                    let role = if er.get::<sim_core::components::Companion>().is_some() {
                        "Companion"
                    } else {
                        "Disciple"
                    };
                    Some(json!({ "sid": sid, "name": name, "role": role }))
                })
                .collect();
            if let Some(reg) = self.game.sim.world().get_resource::<CustomArtsRegistry>() {
                for t in reg.techniques.values() {
                    let flaws: Vec<String> = t.flaws.iter().map(|f| f.label().to_string()).collect();
                    let p_lbls: Vec<&str> = t.payloads.iter().map(|p| p.label()).collect();
                    let p_ids: Vec<&str> = t.payloads.iter().map(|p| p.id()).collect();
                    let v_lbls: Vec<&str> = t.vows.iter().map(|v| v.label()).collect();
                    let syn = sim_core::dao_creation::detect_synergy_for_technique(t);
                    let is_engraved = engraved_art_ids.iter().any(|id| id == &t.id);
                    let dao_key = t.dao.as_deref().unwrap_or("sword");
                    let d_score = domain_comprehension_score(
                        self.game.sim.world(),
                        player,
                        dao_key,
                        CustomArtKind::MartialStrike,
                    );
                    let r_cost = sim_core::dao_creation::revision_qi_cost(t.revisions);
                    let p_need = sim_core::dao_creation::revision_practice_needed(t.revisions);
                    let ins_need = sim_core::dao_creation::revision_insight_bypass(t.revisions);
                    let max_rev = sim_core::dao_creation::MAX_ART_REVISIONS;
                    let (can_rev, rev_reason) = if t.revisions >= max_rev {
                        (false, format!("Perfected ({max_rev}/{max_rev})"))
                    } else if t.practice_uses < p_need && d_score < ins_need {
                        (false, format!("Practice ({}/{p_need})", t.practice_uses))
                    } else if qi_cur < r_cost {
                        (false, format!("Need {r_cost} Qi"))
                    } else {
                        (true, String::new())
                    };
                    founded.push(json!({
                        "id": t.id,
                        "name": t.name,
                        "is_method": false,
                        "is_active_method": false,
                        "kind_label": t.delivery.label(),
                        "delivery": t.delivery.id(),
                        "payloads": p_lbls,
                        "payload_ids": p_ids,
                        "vows": v_lbls,
                        "vfx_motif": t.vfx_motif.id(),
                        "vfx_color": t.resolved_vfx_color(),
                        "callout": t.callout,
                        "grade": t.grade,
                        "perfection": t.perfection,
                        "revisions": t.revisions,
                        "max_revisions": max_rev,
                        "practice_uses": t.practice_uses,
                        "practice_needed": p_need,
                        "revise_cost": r_cost,
                        "can_revise": can_rev,
                        "revise_block_reason": rev_reason,
                        "flaws": flaws,
                        "synergy_label": syn.map(|s| s.label()),
                        "synergy_summary": syn.map(|s| s.summary()),
                        "evolution_milestone": t.evolution_milestone,
                        "fused_from": t.fused_from,
                        "fame_kills": t.fame_kills,
                        "is_engraved": is_engraved,
                        "damage_text": t.damage.map_or_else(
                            || format!("+{} HP", t.heal),
                            |d| format!("{}-{}", d.min, d.max),
                        ),
                        "range": t.range,
                        "qi_cost": t.to_technique_def().qi_cost,
                        "summary": format!(
                            "{} | {} | Cost {} Qi | B {}/{} | Rev {}/{max_rev} | Uses {}",
                            capitalize_word(t.dao.as_deref().unwrap_or("qi")),
                            t.vfx_motif.label(),
                            t.to_technique_def().qi_cost,
                            t.budget_used,
                            t.budget_cap,
                            t.revisions,
                            t.practice_uses
                        ),
                    }));
                }
                for m in reg.methods.values() {
                    let flaws: Vec<String> = m.flaws.iter().map(|f| f.label().to_string()).collect();
                    let is_act = active_method_id == m.id;
                    let is_engraved = engraved_art_ids.iter().any(|id| id == &m.id);
                    let rev = if m.reverse_circulated { " [Reverse]" } else { "" };
                    let r_cost = sim_core::dao_creation::revision_qi_cost(m.revisions);
                    let max_rev = sim_core::dao_creation::MAX_ART_REVISIONS;
                    let (can_rev, rev_reason) = if m.revisions >= max_rev {
                        (false, format!("Perfected ({max_rev}/{max_rev})"))
                    } else if qi_cur < r_cost {
                        (false, format!("Need {r_cost} Qi"))
                    } else {
                        (true, String::new())
                    };
                    founded.push(json!({
                        "id": m.id,
                        "name": m.name,
                        "is_method": true,
                        "is_active_method": is_act,
                        "kind_label": "Scripture",
                        "meridian_focus": m.meridian_focus,
                        "dao_law": m.dao_law.label(),
                        "reverse_circulated": m.reverse_circulated,
                        "vfx_motif": m.vfx_motif.id(),
                        "grade": m.grade,
                        "perfection": m.perfection,
                        "revisions": m.revisions,
                        "max_revisions": max_rev,
                        "practice_uses": 0,
                        "practice_needed": 0,
                        "revise_cost": r_cost,
                        "can_revise": can_rev,
                        "revise_block_reason": rev_reason,
                        "flaws": flaws,
                        "synergy_label": Value::Null,
                        "synergy_summary": Value::Null,
                        "evolution_milestone": m.evolution_milestone,
                        "fused_from": Vec::<String>::new(),
                        "fame_kills": 0,
                        "is_engraved": is_engraved,
                        "payload_ids": Vec::<String>::new(),
                        "speed_pct": m.progress_percent,
                        "qi_bonus": m.qi_bonus,
                        "breakthrough_bonus": m.breakthrough_bonus,
                        "max_realm": m.max_realm,
                        "callout": m.callout,
                        "summary": format!(
                            "{} | {}% speed | {}{rev} | +{} Qi | Rev {}/{max_rev}",
                            m.element.label(),
                            m.progress_percent,
                            m.dao_law.label(),
                            m.qi_bonus,
                            m.revisions
                        ),
                    }));
                }
            }
            use sim_core::dao_creation::{ArtDelivery, ArtPayload, ArtVfxMotif, ArtVow, ScriptureLaw};
            let deliveries_json: Vec<Value> = ArtDelivery::ALL
                .iter()
                .map(|d| json!({
                    "id": d.id(),
                    "label": d.label(),
                    "summary": d.summary(),
                    "cost": d.budget_cost(),
                    "range": d.default_range(),
                }))
                .collect();
            let payloads_json: Vec<Value> = ArtPayload::ALL
                .iter()
                .map(|p| json!({
                    "id": p.id(),
                    "label": p.label(),
                    "cost": p.budget_cost(),
                    "summary": p.summary(),
                    "self_pulse_summary": p.self_pulse_summary(),
                }))
                .collect();
            let vows_json: Vec<Value> = ArtVow::ALL
                .iter()
                .map(|v| json!({
                    "id": v.id(),
                    "label": v.label(),
                    "bonus": v.budget_bonus(),
                    "summary": v.summary(),
                    "conflicts": v.conflicting_ids(),
                }))
                .collect();
            let dao_laws_json: Vec<Value> = ScriptureLaw::ALL
                .iter()
                .map(|l| json!({ "id": l.id(), "label": l.label(), "summary": l.summary(), "cost": l.budget_cost() }))
                .collect();
            let vfx_motifs_json: Vec<Value> = ArtVfxMotif::ALL
                .iter()
                .map(|m| json!({ "id": m.id(), "label": m.label() }))
                .collect();
            let meridians_json: Vec<Value> = ["ren_vessel", "du_vessel", "heart", "lung", "kidney", "liver"]
                .iter()
                .map(|id| {
                    let lbl = match *id {
                        "ren_vessel" => "Ren Vessel",
                        "du_vessel" => "Du Vessel",
                        "heart" => "Heart",
                        "lung" => "Lung",
                        "kidney" => "Kidney",
                        "liver" => "Liver",
                        _ => *id,
                    };
                    json!({
                        "id": id,
                        "label": lbl,
                        "summary": sim_core::dao_creation::scripture_meridian_summary(id),
                    })
                })
                .collect();
            let presets_json: Vec<Value> = sim_core::dao_creation::forge_presets()
                .into_iter()
                .map(|p| serde_json::to_value(p).unwrap_or(Value::Null))
                .collect();
            let vfx_colors_json = json!([
                { "slot": 0, "label": "Auto", "hex": "#8bdbe8" },
                { "slot": 30, "label": "Cyan", "hex": "#45d9e8" },
                { "slot": 29, "label": "Gold", "hex": "#f2c85b" },
                { "slot": 26, "label": "Crimson", "hex": "#e84a48" },
                { "slot": 22, "label": "Jade", "hex": "#4ed99a" },
                { "slot": 31, "label": "White", "hex": "#f2f4f0" },
                { "slot": 14, "label": "Silver", "hex": "#a8b4c4" },
                { "slot": 28, "label": "Amber", "hex": "#e89442" },
            ]);
            let realm_order = self
                .game
                .sim
                .world()
                .get::<Cultivation>(player)
                .and_then(|c| self.game.sim.content().realms.get(&c.realm))
                .map_or(0, |r| r.order);
            json!({
                "can_forge_martial": can_forge_martial,
                "can_forge_method": can_forge_method,
                "realm_order": realm_order,
                "qi_cur": qi_cur,
                "heart_demon": heart_demon,
                "founded_count": founded_count,
                "founded_cap": founded_cap,
                "cooldown_days_left": cooldown_days_left,
                "max_overflow": sim_core::dao_creation::MAX_BUDGET_OVERFLOW,
                "max_revisions": sim_core::dao_creation::MAX_ART_REVISIONS,
                "forge_cost": 16,
                "revise_cost": 12,
                "blank_slips": blank_slips,
                "active_method_id": active_method_id,
                "art_kinds": art_kinds_json,
                "elements": elements_json,
                "daos": daos_json,
                "deliveries": deliveries_json,
                "payloads": payloads_json,
                "vows": vows_json,
                "dao_laws": dao_laws_json,
                "meridians": meridians_json,
                "vfx_motifs": vfx_motifs_json,
                "vfx_colors": vfx_colors_json,
                "presets": presets_json,
                "sect_founded": sect_founded,
                "engraved_art_ids": engraved_art_ids,
                "teachable_allies": teachable_allies,
                "founded": founded,
            })
        };

        let (next_realm_dao_req, total_dao) = {
            let p_opt = self.game.sim.player();
            let req = p_opt
                .and_then(|p| self.game.sim.world().get::<sim_core::components::Cultivation>(p))
                .and_then(|c| self.game.sim.content().next_realm(&c.realm))
                .map(|n| if n.order >= 5 { (n.order - 4) * 25 } else { 0 })
                .unwrap_or(0);
            let tot = p_opt
                .and_then(|p| self.game.sim.world().get::<sim_core::components::DaoMastery>(p))
                .map(|d| d.daos.values().sum::<u32>())
                .unwrap_or(0);
            (req, tot)
        };
        let (crucible_json, manuals_ritual_json) = {
            if let Some(p) = self.game.sim.player() {
                let w = self.game.sim.world();
                let cr = sim_core::cultivation::crucible::evaluate_crucible(w, p);
                let rs = self.game.sim.cultivation_rituals();
                let cj = json!({
                    "base_aptitude": cr.base_aptitude,
                    "feng_shui_bonus": cr.feng_shui_bonus,
                    "vein_bonus": cr.vein_bonus,
                    "weather_season_bonus": cr.weather_season_bonus,
                    "meridian_bonus": cr.meridian_bonus,
                    "serenity_bonus": cr.serenity_bonus,
                    "gamble_bonus": cr.gamble_bonus,
                    "environment_score": cr.environment_score,
                    "total_score": cr.total_score,
                    "projected_grade": cr.projected_grade,
                    "projected_label": cr.projected_label,
                    "lightning_gamble_armed": rs.lightning_gamble_armed,
                    "can_retemper": cr.can_retemper,
                    "retemper_item_name": cr.retemper_item_name,
                    "biguan_sessions": rs.biguan_sessions,
                    "biguan_total_days": rs.biguan_total_days,
                    "biguan_epiphanies": rs.biguan_epiphanies,
                    "pending_gate_challenges": rs.pending_gate_challenges,
                });
                let ms = self.game.sim.manual_fragments();
                let sets_j: Vec<serde_json::Value> = sim_core::manuals::MANUAL_SETS
                    .iter()
                    .map(|spec| {
                        let parts = sim_core::manuals::effective_fragments_for(w, p, spec);
                        let count = parts.iter().filter(|&&b| b).count();
                        let completed = ms.completed_sets.iter().any(|id| id == spec.id);
                        json!({
                            "id": spec.id,
                            "name": spec.name,
                            "parts": parts,
                            "count": count,
                            "completed": completed,
                            "can_assemble": !completed && count == 3,
                            "can_deduce": !completed && (count == 1 || count == 2),
                            "deduce_chance": sim_core::manuals::deduction_chance_for(w, p, count),
                            "reward_summary": spec.reward_summary,
                        })
                    })
                    .collect();
                let mj = json!({
                    "mode": ms.mode.key(),
                    "mode_label": ms.mode.label(),
                    "mode_summary": ms.mode.summary(),
                    "deduction_successes": ms.deduction_successes,
                    "deduction_deviations": ms.deduction_deviations,
                    "sets": sets_j,
                });
                (cj, mj)
            } else {
                (json!({}), json!({}))
            }
        };
        let ring_souls_json: Vec<Value> = {
            let world = self.game.sim.world();
            let win_pct = sim_core::possession::ring_takeover_win_chance(world, player);
            let sreg = world.get_resource::<sim_core::skills::SkillRegistry>();
            let mut rows = sim_core::possession::find_all_ring_souls(world, player);
            rows.sort_by_key(|(_, eq, rs)| (rs.exorcised, !*eq));
            rows.into_iter()
                .map(|(re, equipped, rs)| {
                    let rsid = world.get::<StableId>(re).map_or(0, |s| s.0);
                    let skill_name = sreg
                        .and_then(|sr| sr.get(rs.secret_skill_id))
                        .map_or_else(|| "Lost Ring Art".to_string(), |d| d.name.clone());
                    let nature_lbl = if !rs.revealed_nature {
                        "Veiled Nature"
                    } else if rs.malicious {
                        "Predatory"
                    } else {
                        "Benevolent"
                    };
                    json!({
                        "sid": rsid,
                        "equipped": equipped,
                        "mentor_name": rs.mentor_name,
                        "dao": rs.dao,
                        "secret_skill_name": skill_name,
                        "taught_secret": rs.taught_secret,
                        "erosion": rs.erosion,
                        "trust": rs.trust,
                        "revealed_nature": rs.revealed_nature,
                        "malicious": rs.malicious,
                        "nature_label": nature_lbl,
                        "exorcised": rs.exorcised,
                        "historical_note": rs.historical_note.unwrap_or_default(),
                        "breakthrough_aid_used": rs.breakthrough_aid_used,
                        "can_breakthrough_aid": !rs.exorcised && rs.trust >= 60 && !rs.breakthrough_aid_used,
                        "takeover_win_pct": win_pct,
                    })
                })
                .collect()
        };
        json!({
            "ok": true,
            "stage_label": cv.as_ref().map_or("Mortal".to_string(), |c| c.stage_label.clone()),
            "realm": cv.as_ref().map_or("mortal".to_string(), |c| c.realm.clone()),
            "qi": cv.as_ref().map_or(0, |c| c.qi),
            "max_qi": cv.as_ref().map_or(0, |c| c.max_qi),
            "progress": cv.as_ref().map_or(0, |c| c.progress),
            "progress_required": cv.as_ref().map_or(1, |c| c.progress_required.max(1)),
            "method": cv.as_ref().and_then(|c| c.method.clone()).unwrap_or_else(|| "None".to_string()),
            "element": cv.as_ref().and_then(|c| c.element.clone()).unwrap_or_default(),
            "breakthrough_chance": cv.as_ref().and_then(|c| c.breakthrough_chance).unwrap_or(0),
            "breakthrough_blocked": cv.as_ref().and_then(|c| c.breakthrough_blocked.clone()).unwrap_or_default(),
            "can_breakthrough": cv.as_ref().is_some_and(|c| c.breakthrough_chance.is_some()),
            "next_realm_dao_req": next_realm_dao_req,
            "total_dao": total_dao,
            "heart_demon": cv.as_ref().map_or(0, |c| c.heart_demon),
            "karma": cv.as_ref().map_or(0, |c| c.karma),
            "sanity": sanity,
            "is_xinmo": is_xinmo,
            "spirit_root": prof.as_ref().and_then(|p| p.spirit_root.as_ref().map(|(n, pct)| format!("{n} ({pct}%)"))).unwrap_or_else(|| "Unknown".to_string()),
            "golden_core": prof.as_ref().and_then(|p| p.golden_core.clone()).unwrap_or_default(),
            "physiques": prof.as_ref().map(|p| p.physiques.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()).unwrap_or_default(),
            "qi_capacity_pct": qi_cap_pct,
            "tribulation_readiness": trib_ready,
            "meridians": meridians,
            "manuals": manuals,
            "techniques": techniques,
            "tixiu": tixiu_json,
            "is_rootless": is_rootless,
            "dantian_shattered": dantian_shattered,
            "dantian_fork": dantian_fork_json,
            "soul": soul_json,
            "ring_souls": ring_souls_json,
            "xinmo": xinmo_json,
            "tribulation": trib_phase8_json,
            "hp": hp_cur,
            "max_hp": hp_max,
            "aura_stance": aura_stance_json,
            "custom_arts_forge": custom_arts_forge_json,
            "crucible": crucible_json,
            "manuals_ritual": manuals_ritual_json,
        })
        .to_string()
    }

    /// Execute an action from the Cultivation & 14-Meridian Studio.
    pub fn cultivation_studio_action(&mut self, act: &str, arg_str: &str, arg_i: i32) -> String {
        // Read-only Dao Forge preview & name-roll actions MUST NOT bump `self.ui.revision`.
        if act == "preview_custom_art" {
            let res = (|| -> Result<Value, String> {
                let player = self.game.sim.player().ok_or("No active protagonist.")?;
                let spec: sim_core::dao_creation::CustomArtSpec = serde_json::from_str(arg_str)
                    .map_err(|e| format!("Invalid custom art spec: {e}"))?;
                let forecast = sim_core::dao_creation::evaluate_custom_art_budget(
                    self.game.sim.world(),
                    player,
                    &spec,
                );
                serde_json::to_value(forecast).map_err(|e| format!("{e}"))
            })();
            return match res {
                Ok(forecast) => json!({ "ok": true, "forecast": forecast }).to_string(),
                Err(err) => json!({ "ok": false, "message": err }).to_string(),
            };
        }
        if act == "roll_custom_art_name" {
            let res = (|| -> Result<(String, String), String> {
                let spec: sim_core::dao_creation::CustomArtSpec = serde_json::from_str(arg_str)
                    .map_err(|e| format!("Invalid custom art spec: {e}"))?;
                Ok(sim_core::dao_creation::generate_xianxia_art_name(
                    &spec,
                    arg_i.max(0) as u32,
                ))
            })();
            return match res {
                Ok((name, callout)) => {
                    json!({ "ok": true, "name": name, "callout": callout }).to_string()
                }
                Err(err) => json!({ "ok": false, "message": err }).to_string(),
            };
        }
        let res: Result<String, String> = (|| {
            match act {
                "meditate_chunk" => {
                    let turns = arg_i.clamp(1, 2500) as u32;
                    let msg = self.game.sim.meditate_chunk(turns)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "cultivate_body_chunk" => {
                    let turns = arg_i.clamp(1, 2500) as u32;
                    let msg = self.game.sim.cultivate_body_chunk(turns)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "cultivate_soul_chunk" => {
                    let turns = arg_i.clamp(1, 2500) as u32;
                    let msg = self.game.sim.cultivate_soul_chunk(turns)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "breakthrough" => {
                    self.game.sim.submit(Action::Breakthrough);
                    self.game.outcome = self.game.sim.advance_until_input();
                    self.game.revision += 1;
                    Ok("Attempted realm breakthrough!".to_string())
                }
                "use_manual" => {
                    let sid: u64 = arg_str.parse().map_err(|_| "Invalid manual id.")?;
                    let e = find_entity_by_sid(self, sid).ok_or("Manual not found.")?;
                    let dname = self
                        .game
                        .sim
                        .item_view(e)
                        .map_or_else(|| "scripture".to_string(), |v| v.display_name);
                    self.game.sim.submit(Action::Use(e));
                    self.game.outcome = self.game.sim.advance_until_input();
                    self.game.revision += 1;
                    Ok(format!("Studied {dname}."))
                }
                "ascension_act" => {
                    let mapped = match arg_str {
                        "FeastBeastMeat" => AscensionPathAction::FeastBeastMeat,
                        "BoilingYaoBloodBath" => AscensionPathAction::BoilingYaoBloodBath,
                        "ToggleWeightedShackles" => AscensionPathAction::ToggleWeightedShackles,
                        "LavaCrucible" => AscensionPathAction::TemperInHazard(CrucibleHazard::LavaCrucible),
                        "GlacierAbyss" => AscensionPathAction::TemperInHazard(CrucibleHazard::GlacierAbyss),
                        "TitanGravity" => AscensionPathAction::TemperInHazard(CrucibleHazard::TitanGravity),
                        "BreakthroughBodyRealm" => AscensionPathAction::BreakthroughBodyRealm,
                        "ShatterRootlessCeiling" => AscensionPathAction::ShatterRootlessCeiling,
                        "EmbraceShatteredDantianTiXiu" => AscensionPathAction::EmbraceShatteredDantianTiXiu,
                        "PatronMiracleDantianRestore" => AscensionPathAction::PatronMiracleDantianRestore,
                        "PunchAscensionThunder" => AscensionPathAction::PunchAscensionThunder,
                        "RefineSoulSense" => AscensionPathAction::RefineSoulSense,
                        "BreakthroughSoulTier" => AscensionPathAction::BreakthroughSoulTier,
                        "AstralNightProjection" => AscensionPathAction::AstralNightProjection,
                        "CastIllusionDomain" => AscensionPathAction::CastIllusionDomain,
                        "FormTelekineticBladeArray" => AscensionPathAction::FormTelekineticBladeArray,
                        "WhisperHostFlaw" => AscensionPathAction::WhisperHostFlaw,
                        "EnterMindSea" => AscensionPathAction::EnterMindSea,
                        "ConquerOrExitMindSea" => AscensionPathAction::ConquerOrExitMindSea,
                        "MaintainMasquerade" => AscensionPathAction::MaintainMasquerade,
                        "PlantDemonSeed" => AscensionPathAction::PlantDemonSeed,
                        "BodyHopDemonSeed" => AscensionPathAction::BodyHopDemonSeed,
                        "ContinueAsHeartDemon" => AscensionPathAction::ContinueAsHeartDemon,
                        _ => return Err(format!("Unknown ascension action '{arg_str}'.")),
                    };
                    let msg = self.game.sim.ascension_path_action(mapped)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "open_custom_arts" => {
                    execute(&mut self.game, &mut self.ui, MenuCommand::OpenCustomArtMenu);
                    finalize_open_menu(&self.game, &mut self.ui);
                    Ok(String::new())
                }
                "create_custom_art" => {
                    use sim_core::content::Element;
                    use sim_core::dao_creation::{CustomArtKind, CustomArtSpec};
                    let trimmed = arg_str.trim_start();
                    let spec = if trimmed.starts_with('{') {
                        let parsed: CustomArtSpec = serde_json::from_str(trimmed)
                            .map_err(|e| format!("Invalid custom art spec: {e}"))?;
                        if !self.game.sim.content().daos.contains_key(&parsed.dao) {
                            return Err(format!("Unknown Dao path '{}'.", parsed.dao));
                        }
                        parsed
                    } else {
                        let mut parts = arg_str.splitn(4, '|');
                        let kind_s = parts.next().unwrap_or("");
                        let dao_s = parts.next().unwrap_or("");
                        let elem_s = parts.next().unwrap_or("");
                        let name_s = parts.next().unwrap_or("");
                        let kind = match kind_s {
                            "martial_strike" => CustomArtKind::MartialStrike,
                            "qi_bolt" => CustomArtKind::QiBolt,
                            "footwork_leap" => CustomArtKind::FootworkLeap,
                            "guard_heal" => CustomArtKind::GuardHeal,
                            "cultivation_method" => CustomArtKind::CultivationMethod,
                            _ => return Err(format!("Unknown art form '{kind_s}'.")),
                        };
                        if !self.game.sim.content().daos.contains_key(dao_s) {
                            return Err(format!("Unknown Dao path '{dao_s}'."));
                        }
                        let element = match elem_s {
                            "" | "auto" => None,
                            "wood" => Some(Element::Wood),
                            "fire" => Some(Element::Fire),
                            "earth" => Some(Element::Earth),
                            "metal" => Some(Element::Metal),
                            "water" => Some(Element::Water),
                            _ => return Err(format!("Unknown element '{elem_s}'.")),
                        };
                        CustomArtSpec {
                            name: name_s.trim().to_string(),
                            kind,
                            dao: dao_s.to_string(),
                            element,
                            ..Default::default()
                        }
                    };
                    let msg = self.game.sim.create_custom_art(spec)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "revise_custom_art" => {
                    let msg = self.game.sim.revise_custom_art(arg_str)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "transcribe_custom_art" => {
                    self.game.sim.transcribe_art_manual(arg_str)?;
                    self.game.revision += 1;
                    Ok("Inscribed Jade Slip created in your bag.".to_string())
                }
                "adopt_custom_method" => {
                    let msg = self.game.sim.adopt_custom_method(arg_str)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "forget_custom_art" => {
                    let msg = self.game.sim.forget_custom_art(arg_str)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "rename_custom_art" => {
                    let trimmed = arg_str.trim_start();
                    let (id, name, callout): (String, String, Option<String>) = if trimmed.starts_with('{') {
                        let v: Value = serde_json::from_str(trimmed)
                            .map_err(|e| format!("Invalid rename payload: {e}"))?;
                        (
                            v.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
                            v.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
                            v.get("callout").and_then(Value::as_str).map(ToString::to_string),
                        )
                    } else {
                        let mut parts = arg_str.splitn(3, '|');
                        (
                            parts.next().unwrap_or("").to_string(),
                            parts.next().unwrap_or("").to_string(),
                            parts.next().map(ToString::to_string),
                        )
                    };
                    let msg = self.game.sim.rename_custom_art(&id, &name, callout.as_deref())?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "swap_custom_art_payload" => {
                    use sim_core::dao_creation::ArtPayload;
                    let v: Value = serde_json::from_str(arg_str)
                        .map_err(|e| format!("Invalid swap payload: {e}"))?;
                    let id = v.get("id").and_then(Value::as_str).unwrap_or("");
                    let old_p: ArtPayload = serde_json::from_value(
                        v.get("old_payload").cloned().unwrap_or(Value::Null),
                    )
                    .map_err(|e| format!("Invalid old_payload: {e}"))?;
                    let new_p: ArtPayload = serde_json::from_value(
                        v.get("new_payload").cloned().unwrap_or(Value::Null),
                    )
                    .map_err(|e| format!("Invalid new_payload: {e}"))?;
                    let msg = self.game.sim.swap_custom_art_payload(id, old_p, new_p)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "fuse_custom_arts" => {
                    let v: Value = serde_json::from_str(arg_str)
                        .map_err(|e| format!("Invalid fuse payload: {e}"))?;
                    let a = v.get("art_a").and_then(Value::as_str).unwrap_or("");
                    let b = v.get("art_b").and_then(Value::as_str).unwrap_or("");
                    let name = v.get("name").and_then(Value::as_str);
                    let msg = self.game.sim.fuse_custom_arts(a, b, name)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "engrave_sect_stele" => {
                    let msg = self.game.sim.engrave_sect_stele(arg_str)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "teach_custom_art" => {
                    let trimmed = arg_str.trim_start();
                    let (art_id, target_sid): (String, u64) = if trimmed.starts_with('{') {
                        let v: Value = serde_json::from_str(trimmed)
                            .map_err(|e| format!("Invalid teach payload: {e}"))?;
                        (
                            v.get("art_id").and_then(Value::as_str).unwrap_or("").to_string(),
                            v.get("target_sid").and_then(Value::as_u64).unwrap_or(0),
                        )
                    } else {
                        (arg_str.to_string(), arg_i.max(0) as u64)
                    };
                    let msg = self.game.sim.teach_custom_art_to_ally(&art_id, target_sid)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "use_dantian_item" => {
                    let sid: u64 = arg_str.parse().map_err(|_| "Invalid item id.")?;
                    if sid == 0 {
                        return Err("You do not carry that reconstruction elixir or stolen core yet.".to_string());
                    }
                    let e = find_entity_by_sid(self, sid).ok_or("Item not found in inventory.")?;
                    let dname = self
                        .game
                        .sim
                        .item_view(e)
                        .map_or_else(|| "elixir".to_string(), |v| v.display_name);
                    self.game.sim.submit(Action::Use(e));
                    self.game.outcome = self.game.sim.advance_until_input();
                    self.game.revision += 1;
                    Ok(format!("Used {dname} to reconstruct your shattered lower dantian!"))
                }
                "phase8_act" => {
                    use sim_core::crucible_soul_depth::Phase8CultivationAction as P8;
                    let mapped = match arg_str {
                        "LavaCrucible" => P8::StudioTemperPhysicalCrucible(CrucibleHazard::LavaCrucible),
                        "GlacierAbyss" => P8::StudioTemperPhysicalCrucible(CrucibleHazard::GlacierAbyss),
                        "TitanGravity" => P8::StudioTemperPhysicalCrucible(CrucibleHazard::TitanGravity),
                        "ToggleBloodFurnaceOverdrive" => P8::ToggleBloodFurnaceOverdrive,
                        "TotemNone" => P8::ImprintYaoTotem(sim_core::ascension_paths::YaoDharmaTotem::None),
                        "TotemDragonElephant" => P8::ImprintYaoTotem(sim_core::ascension_paths::YaoDharmaTotem::DragonElephant),
                        "TotemVajraApe" => P8::ImprintYaoTotem(sim_core::ascension_paths::YaoDharmaTotem::VajraApe),
                        "TotemWhiteTiger" => P8::ImprintYaoTotem(sim_core::ascension_paths::YaoDharmaTotem::WhiteTiger),
                        "TotemBasaltTortoise" => P8::ImprintYaoTotem(sim_core::ascension_paths::YaoDharmaTotem::BasaltTortoise),
                        "RegrowSeveredLimb" => P8::RegrowSeveredLimb,
                        "BeginSevering" => P8::BeginSoulSeveringTrial(arg_i.clamp(1, 3) as u8),
                        "ResolveSevering1" => P8::ResolveSoulSeveringTrial { stage: 1, choice: None },
                        "ResolveSevering2Wang" => P8::ResolveSoulSeveringTrial {
                            stage: 2,
                            choice: Some(sim_core::ascension_paths::SoulSeveringChoice::RuthlessWangQing),
                        },
                        "ResolveSevering2You" => P8::ResolveSoulSeveringTrial {
                            stage: 2,
                            choice: Some(sim_core::ascension_paths::SoulSeveringChoice::PassionateYouQing),
                        },
                        "ResolveSevering3" => P8::ResolveSoulSeveringTrial { stage: 3, choice: None },
                        "ToggleFenshenOrder" => P8::ToggleFenshenOrder,
                        "BindSpiritBlade" => P8::BindSpiritBlade(arg_i.max(0) as u64),
                        "UnbindSpiritBlade" => P8::UnbindSpiritBlade(arg_i.max(0) as u64),
                        "ToggleOutOfBodyYinSoul" => P8::ToggleOutOfBodyYinSoul,
                        "SpawnMirrorLotusDecoys" => P8::SpawnMirrorLotusDecoys,
                        "SummonNineHeavensAscension" => P8::SummonNineHeavensAscension,
                        "ToggleFistShatterThunderStance" => P8::ToggleFistShatterThunderStance,
                        "StepThroughCelestialGate" => P8::StepThroughCelestialGate,
                        "DefyCelestialGateEarthBound" => P8::DefyCelestialGateEarthBound,
                        _ => return Err(format!("Unknown phase8 action '{arg_str}'.")),
                    };
                    let msg = self.game.sim.phase8_action(mapped)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "set_aura_stance" => {
                    let player = self.game.sim.player().ok_or("No active protagonist.")?;
                    let stance = sim_core::components::AuraStance::from_key(arg_str)
                        .ok_or_else(|| format!("Unknown aura stance '{arg_str}'."))?;
                    sim_core::weiya::set_aura_stance(self.game.sim.world_mut(), player, stance);
                    self.game.revision += 1;
                    Ok(format!("Aura Stance: {}, {}", stance.label(), stance.description()))
                }
                "toggle_lightning_gamble" => {
                    let msg = self.game.sim.toggle_lightning_gamble(true)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "retemper_core" => {
                    let msg = self.game.sim.retemper_golden_core(true)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "biguan_seclude" => {
                    let msg = self.game.sim.biguan_seclude(arg_i.max(30) as u32, true)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "toggle_cultivation_mode" => {
                    let msg = self.game.sim.toggle_cultivation_mode(true)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "ring_soul_act" => {
                    use sim_core::possession::RingSoulAction as R;
                    let mut parts = arg_str.splitn(2, '|');
                    let act_name = parts.next().unwrap_or("");
                    let sid_opt = parts.next().and_then(|s| s.parse::<u64>().ok()).filter(|&n| n > 0)
                        .or_else(|| (arg_i > 0).then_some(arg_i as u64));
                    let mapped = match act_name {
                        "SeekGuidance" => R::SeekGuidance,
                        "LearnSecretSkill" => R::LearnSecretSkill,
                        "BorrowPower" => R::BorrowPower,
                        "CalmErosion" => R::CalmErosion,
                        "NourishMentor" => R::NourishMentor,
                        "MentorBreakthroughAid" => R::MentorBreakthroughAid,
                        "Exorcise" => R::Exorcise,
                        _ => return Err(format!("Unknown ring soul action '{act_name}'.")),
                    };
                    let player = self.game.sim.player().ok_or("No active protagonist.")?;
                    let ring_e = if let Some(sid) = sid_opt {
                        self.game
                            .sim
                            .entity_by_id(StableId(sid))
                            .ok_or("Soul-housing ring not found.")?
                    } else {
                        sim_core::possession::find_all_ring_souls(self.game.sim.world(), player)
                            .into_iter()
                            .find(|(_, _, rs)| !rs.exorcised)
                            .map(|(e, _, _)| e)
                            .ok_or("No active soul-housing ring carried.")?
                    };
                    let msg = self.game.sim.ring_soul_action(ring_e, mapped)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "assemble_manual" => {
                    let msg = self.game.sim.assemble_manual_set(arg_str, true)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                "deduce_manual" => {
                    let msg = self.game.sim.deduce_incomplete_manual(arg_str, true)?;
                    self.game.revision += 1;
                    Ok(msg)
                }
                _ => Err(format!("Unknown cultivation action '{act}'.")),
            }
        })();
        self.ui.revision = self.ui.revision.saturating_add(1);
        match res {
            Ok(msg) => json!({ "ok": true, "message": msg }).to_string(),
            Err(err) => json!({ "ok": false, "message": err }).to_string(),
        }
    }

    /// Drain queued Breakthrough/Sect Induction scene popups, toast notices, floating map labels,
    /// and Phase 5 Trade/Dialogue Studio open requests.
    pub fn drain_ui_notifications_json(&mut self) -> String {
        let (scene, toasts, floating, vfx) = {
            let mut q = self
                .game
                .sim
                .world_mut()
                .resource_mut::<ScenePopupQueue>();
            let (s, t, f) = q.drain_all();
            let v = q.drain_vfx();
            (s, t, f, v)
        };
        let mut open_trade = self
            .ui
            .pending_trade_open
            .take()
            .map(|(sid, tab)| json!({ "sid": sid, "tab": tab }));
        let mut open_dialogue_sid = self.ui.pending_dialogue_sid.take();
        let open_storage_sid = self.ui.pending_storage_open.take();
        let mut open_poi_finder = false;
        let mut open_bulletin_board: Option<String> = None;
        let mut open_vanity_mirror = false;
        if let Some(trig) = self.game.sim.drain_arrival_ui_trigger() {
            match trig {
                sim_core::poi_directory::ArrivalUiTrigger::OpenDialogue(sid) => {
                    open_dialogue_sid = Some(sid);
                }
                sim_core::poi_directory::ArrivalUiTrigger::OpenTrade(sid) => {
                    open_trade = Some(json!({ "sid": sid, "tab": "shop" }));
                }
                sim_core::poi_directory::ArrivalUiTrigger::OpenPoiFinder => {
                    open_poi_finder = true;
                }
                sim_core::poi_directory::ArrivalUiTrigger::OpenBulletinBoard(kind) => {
                    open_bulletin_board = Some(kind);
                }
                sim_core::poi_directory::ArrivalUiTrigger::OpenVanityMirror => {
                    open_vanity_mirror = true;
                }
                sim_core::poi_directory::ArrivalUiTrigger::OpenAuction(sid) => {
                    open_trade = Some(json!({ "sid": sid, "tab": "auction" }));
                }
            }
        }
        let world_event = self
            .game
            .sim
            .wacky_mini()
            .pending_event
            .as_ref()
            .map(|ev| {
                json!({
                    "id": ev.id,
                    "badge": ev.badge,
                    "title": ev.title,
                    "body": ev.body,
                    "rarity": ev.rarity,
                    "actor_tag": ev.actor_tag,
                    "chain_progress": ev.chain_progress,
                    "choices": ev.choices.iter().map(|c| {
                        json!({
                            "label": c.label,
                            "hint": c.hint,
                            "accent": c.accent,
                            "gate_tag": c.gate_tag,
                            "disabled": c.disabled,
                        })
                    }).collect::<Vec<_>>(),
                })
            });
        json!({
            "scene": scene,
            "toasts": toasts,
            "floating": floating,
            "vfx": vfx,
            "open_trade": open_trade,
            "open_dialogue_sid": open_dialogue_sid,
            "open_storage_sid": open_storage_sid,
            "open_poi_finder": open_poi_finder,
            "open_bulletin_board": open_bulletin_board,
            "open_vanity_mirror": open_vanity_mirror,
            "world_event": world_event,
        })
        .to_string()
    }
}
