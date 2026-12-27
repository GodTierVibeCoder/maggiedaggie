//! Natal Alchemy / Fabao (`"natal"`) and Physician / Dianxue (`"physician"`) Jianghu Studio tabs.

use super::*;
use crate::input::Frontend;
use serde_json::{Value, json};
use sim_core::components::{
    Body, Cultivation, Dead, DisplayName, Inventory, ItemKind, StableId,
};
use sim_core::grid::GridPos;
use sim_core::items::display_name;
use sim_core::martial_medicine::MartialMedicineAction;
use sim_core::natal_alchemy::{
    NatalAlchemyAction, cauldron_harmony_score, reagent_element_and_potency,
};


impl Frontend {
    pub(super) fn build_natal_json(&mut self, sub_arg: &str, player: sim_core::Entity, player_copper: u64, player_stones: u32) -> String {
        let _ = (player, player_copper, player_stones);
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
        let mut payload = json!({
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
        });
        if let Some(m) = payload.as_object_mut() {
            let cs = self.game.sim.world().get_resource::<sim_core::chaos::ChaosState>();
            let (bound_sid, jealousy, harmony_turns, rebellious, rods_n) = cs.map_or(
                (0u64, 0u8, 0u16, false, 0usize),
                |c| {
                    (
                        c.sword_spirit.bound_weapon_sid.unwrap_or(0),
                        c.sword_spirit.jealousy,
                        c.sword_spirit.harmony_buff_turns,
                        c.sword_spirit.rebellious,
                        c.planted_rods.len(),
                    )
                },
            );
            let bound_name = if bound_sid != 0 {
                self.game
                    .sim
                    .world()
                    .get_resource::<sim_core::social::StableIndex>()
                    .and_then(|idx| idx.get(StableId(bound_sid)))
                    .map(|e| sim_core::items::display_name(self.game.sim.world(), e))
                    .unwrap_or_else(|| "Bound Blade".to_string())
            } else {
                String::new()
            };
            let has_rod = self
                .game
                .sim
                .world()
                .get::<Inventory>(player)
                .is_some_and(|inv| {
                    inv.items.iter().any(|&e| {
                        self.game
                            .sim
                            .world()
                            .get::<ItemKind>(e)
                            .is_some_and(|k| k.0 == "lightning_rod_flag")
                    })
                });
            m.insert(
                "sword_spirit".to_string(),
                json!({
                    "bound_sid": bound_sid,
                    "bound_name": bound_name,
                    "jealousy": jealousy,
                    "harmony_turns": harmony_turns,
                    "rebellious": rebellious,
                    "planted_rods": rods_n,
                    "has_rod_flag": has_rod,
                }),
            );
            let (pills_caught, pills_escaped, chaos_stage, chaos_rumor) = cs.map_or(
                (0u32, 0u32, 0u8, String::new()),
                |c| {
                    (
                        c.pills_caught,
                        c.pills_escaped,
                        c.pill_chaos_stage,
                        c.pill_chaos_rumor.clone(),
                    )
                },
            );
            let ppos = self
                .game
                .sim
                .world()
                .get::<GridPos>(player)
                .copied()
                .unwrap_or(GridPos::new(0, 0));
            let player_qi = self
                .game
                .sim
                .world()
                .get::<sim_core::components::Qi>(player)
                .map_or(0, |q| q.current);
            let mut active_pills: Vec<(i32, u64, Value)> = self
                .game
                .sim
                .world()
                .iter_entities()
                .filter_map(|er| {
                    if er.contains::<Dead>() {
                        return None;
                    }
                    let sp = er.get::<sim_core::components::SentientPill>()?;
                    let sid = er.get::<StableId>()?.0;
                    let gp = er.get::<GridPos>().copied().unwrap_or(ppos);
                    let dist = ppos.chebyshev(gp);
                    let nm = er
                        .get::<DisplayName>()
                        .map_or_else(|| "awakened heaven elixir".to_string(), |n| n.0.clone());
                    Some((
                        dist,
                        sid,
                        json!({
                            "sid": sid,
                            "name": nm,
                            "dist": dist,
                            "adjacent": dist <= 1,
                            "turns_left": sp.turns_left,
                            "can_lure": dist <= 6 && player_qi >= 15,
                        }),
                    ))
                })
                .collect();
            active_pills.sort_by_key(|(d, s, _)| (*d, *s));
            let active_pills_json: Vec<Value> =
                active_pills.into_iter().map(|(_, _, v)| v).collect();
            m.insert(
                "runaway_pills".to_string(),
                json!({
                    "pills_caught": pills_caught,
                    "pills_escaped": pills_escaped,
                    "chaos_stage": chaos_stage,
                    "chaos_label": sim_core::chaos::pill_chaos_label(chaos_stage),
                    "chaos_rumor": chaos_rumor,
                    "active_pills": active_pills_json,
                }),
            );
        }
        payload.to_string()

    }

    pub(super) fn build_physician_json(&mut self, sub_arg: &str, player: sim_core::Entity, player_copper: u64, player_stones: u32) -> String {
        let _ = (sub_arg, player, player_copper, player_stones);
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
        let world = self.game.sim.world();
        let reg = self.game.sim.content();
        let player_sid = world.get::<StableId>(player).map_or(0, |s| s.0);
        let mut organ_talismans = 0u32;
        let mut carried_organs: Vec<Value> = Vec::new();
        if let Some(inv) = world.get::<Inventory>(player) {
            for &ie in &inv.items {
                let Some(k) = world.get::<ItemKind>(ie) else { continue };
                if k.0 == "corpse_refining_talisman" {
                    organ_talismans += 1;
                }
                let Some(def) = reg.items.get(&k.0) else { continue };
                if !def.grafts_organ {
                    continue;
                }
                let isid = world.get::<StableId>(ie).map_or(0, |s| s.0);
                let locked = sim_core::storage_stacking::item_locked(world, ie);
                let spec = world
                    .get::<sim_core::components::ItemInstance>(ie)
                    .and_then(|inst| inst.organ.clone());
                let (kind_key, kind_label, payload_name, grade, donor_name, donor_faction) =
                    if let Some(sp) = spec {
                        let pname = match sp.kind {
                            sim_core::components::OrganKind::SpiritRoot => reg
                                .spirit_roots
                                .get(&sp.payload)
                                .map_or_else(|| sp.payload.clone(), |r| r.name.clone()),
                            sim_core::components::OrganKind::BloodlineEssence => reg
                                .physiques
                                .get(&sp.payload)
                                .map_or_else(|| sp.payload.clone(), |p| p.name.clone()),
                            sim_core::components::OrganKind::GoldenCore => {
                                format!("Grade {} Core", sp.grade)
                            }
                            sim_core::components::OrganKind::NascentSoul => reg
                                .realms
                                .get(&sp.payload)
                                .map_or_else(|| sp.payload.clone(), |r| r.name.clone()),
                        };
                        (
                            sp.kind.key().to_string(),
                            sp.kind.label().to_string(),
                            pname,
                            sp.grade,
                            sp.donor_name,
                            sp.donor_faction,
                        )
                    } else {
                        let fk = match k.0.as_str() {
                            "bloodline_essence" => sim_core::components::OrganKind::BloodlineEssence,
                            "harvested_golden_core" => sim_core::components::OrganKind::GoldenCore,
                            "captive_nascent_soul" => sim_core::components::OrganKind::NascentSoul,
                            _ => sim_core::components::OrganKind::SpiritRoot,
                        };
                        (
                            fk.key().to_string(),
                            fk.label().to_string(),
                            def.name.clone(),
                            3,
                            "Unknown".to_string(),
                            String::new(),
                        )
                    };
                carried_organs.push(json!({
                    "sid": isid,
                    "item_id": def.id,
                    "item_name": display_name(world, ie),
                    "kind": kind_key,
                    "kind_label": kind_label,
                    "payload_name": payload_name,
                    "grade": grade,
                    "donor_name": donor_name,
                    "donor_faction": donor_faction,
                    "locked": locked,
                }));
            }
        }
        let primary_root_id = world
            .get::<sim_core::components::SpiritRoot>(player)
            .map_or_else(|| "no_root".to_string(), |r| r.0.clone());
        let primary_root_name = reg
            .spirit_roots
            .get(&primary_root_id)
            .map_or_else(|| primary_root_id.clone(), |r| r.name.clone());
        let chimera_root_id = world
            .get::<sim_core::components::GraftedOrgans>(player)
            .and_then(|g| g.chimera_root.clone())
            .unwrap_or_default();
        let chimera_root_name = if chimera_root_id.is_empty() {
            String::new()
        } else {
            reg.spirit_roots
                .get(&chimera_root_id)
                .map_or_else(|| chimera_root_id.clone(), |r| r.name.clone())
        };
        let grafted_records: Vec<Value> = world
            .get::<sim_core::components::GraftedOrgans>(player)
            .map(|g| {
                g.records
                    .iter()
                    .map(|sp| {
                        let payload_name = match sp.kind {
                            sim_core::components::OrganKind::SpiritRoot => reg
                                .spirit_roots
                                .get(&sp.payload)
                                .map_or_else(|| sp.payload.clone(), |r| r.name.clone()),
                            sim_core::components::OrganKind::BloodlineEssence => reg
                                .physiques
                                .get(&sp.payload)
                                .map_or_else(|| sp.payload.clone(), |p| p.name.clone()),
                            sim_core::components::OrganKind::GoldenCore => {
                                format!("Grade {} Core", sp.grade)
                            }
                            sim_core::components::OrganKind::NascentSoul => reg
                                .realms
                                .get(&sp.payload)
                                .map_or_else(|| sp.payload.clone(), |r| r.name.clone()),
                        };
                        json!({
                            "kind": sp.kind.key(),
                            "kind_label": sp.kind.label(),
                            "payload": sp.payload,
                            "payload_name": payload_name,
                            "grade": sp.grade,
                            "donor_name": sp.donor_name,
                            "donor_faction": sp.donor_faction,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let veil = sim_core::organs::aura_veil_snapshot(world, player);
        let watchers: Vec<Value> = veil
            .watchers
            .iter()
            .map(|w| {
                json!({
                    "sid": w.sid,
                    "name": w.name,
                    "faction": w.faction,
                    "dist": w.dist,
                    "donor_name": w.donor_name,
                    "obs_sense": w.obs_sense,
                    "pierces_veil": w.pierces_veil,
                    "via_puppet": w.via_puppet,
                    "already_knows": w.already_knows,
                })
            })
            .collect();
        let mut nearby_bodies: Vec<(i32, u64, Value)> = Vec::new();
        let mut corpse_thralls: Vec<(i32, u64, Value)> = Vec::new();
        let day_ticks = sim_core::systems::TICKS_PER_DAY.max(1) as u32;
        for er in world.iter_entities() {
            if er.id() == player {
                continue;
            }
            let (Some(gp), Some(sid)) = (
                er.get::<GridPos>().copied(),
                er.get::<StableId>().map(|s| s.0),
            ) else {
                continue;
            };
            let dist = ppos.chebyshev(gp);
            let is_dead = er.contains::<Dead>();
            if !is_dead
                && let (Some(puppet), Some(comp)) = (
                    er.get::<sim_core::components::CorpsePuppet>(),
                    er.get::<sim_core::components::Companion>(),
                )
                && comp.leader == player_sid
            {
                let tname = er
                    .get::<DisplayName>()
                    .map_or_else(|| "Corpse Thrall".to_string(), |n| n.0.clone());
                let realm = er
                    .get::<Cultivation>()
                    .and_then(|c| reg.realms.get(&c.realm).map(|r| r.name.clone()))
                    .unwrap_or_else(|| "Mortal".to_string());
                let (hp, max_hp) = er
                    .get::<sim_core::components::Health>()
                    .map_or((0, 0), |h| (h.current, h.max));
                corpse_thralls.push((
                    dist,
                    sid,
                    json!({
                        "sid": sid,
                        "name": tname,
                        "donor_name": puppet.donor_name,
                        "donor_faction": puppet.donor_faction,
                        "realm": realm,
                        "hp": hp,
                        "max_hp": max_hp,
                        "dist": dist,
                    }),
                ));
                continue;
            }
            if dist > 6 {
                continue;
            }
            let corpse_opt = er.get::<sim_core::components::Corpse>();
            let is_corpse = is_dead && corpse_opt.is_some();
            let is_captive = !is_dead && er.contains::<sim_core::components::CagedCaptive>();
            if !is_corpse && !is_captive {
                continue;
            }
            let bname = er
                .get::<DisplayName>()
                .map_or_else(|| "Unknown Body".to_string(), |n| n.0.clone());
            let bfac = er
                .get::<sim_core::components::Faction>()
                .map_or_else(String::new, |f| f.0.clone());
            let decay_days = corpse_opt.map_or(0, |c| c.decay_ticks.div_ceil(day_ticks));
            let extractable: Vec<Value> = sim_core::organs::extractable_organs(world, er.id())
                .into_iter()
                .map(|k| {
                    let fatal_live = is_captive
                        && matches!(
                            k,
                            sim_core::components::OrganKind::GoldenCore
                                | sim_core::components::OrganKind::NascentSoul
                        );
                    json!({
                        "key": k.key(),
                        "label": k.label(),
                        "fatal_live": fatal_live,
                    })
                })
                .collect();
            nearby_bodies.push((
                dist,
                sid,
                json!({
                    "sid": sid,
                    "name": bname,
                    "faction": bfac,
                    "dist": dist,
                    "adjacent": dist <= 1,
                    "is_corpse": is_corpse,
                    "is_captive": is_captive,
                    "decay_days": decay_days,
                    "can_raise_thrall": is_corpse && dist <= 1 && organ_talismans > 0,
                    "extractable": extractable,
                }),
            ));
        }
        nearby_bodies.sort_by_key(|(d, s, _)| (*d, *s));
        corpse_thralls.sort_by_key(|(d, s, _)| (*d, *s));
        let nearby_bodies_json: Vec<Value> = nearby_bodies.into_iter().map(|(_, _, v)| v).collect();
        let corpse_thralls_json: Vec<Value> = corpse_thralls.into_iter().map(|(_, _, v)| v).collect();
        let outdoor = sim_core::surfaces::is_outdoor_surface(world);
        let weather_kind = sim_core::world_depth::active_weather_for_player(world);
        let weather_label = if outdoor {
            weather_kind.label()
        } else {
            "Sheltered (Indoors / Underground)"
        };
        let weather_note = if !outdoor {
            "Outdoor rain, blizzards, and sandstorms are blocked indoors or underground."
        } else {
            match weather_kind {
                sim_core::world_depth::WeatherKind::Rainstorm
                | sim_core::world_depth::WeatherKind::Thunderstorm => {
                    "Storm active: Metal/Lightning arcs outdoors; Fire extinguishes 2x faster and spawns Steam Fog."
                }
                sim_core::world_depth::WeatherKind::Blizzard => {
                    "Blizzard active: Water surfaces flash-freeze into slick Spirit-Ice sheets."
                }
                sim_core::world_depth::WeatherKind::Sandstorm => {
                    "Sandstorm active: Water puddles dry faster; Earth and Wood techniques gain grit."
                }
                sim_core::world_depth::WeatherKind::SpiritMist => {
                    "Spirit-Tide Mist active: Dense Qi shrouds the ground and empowers cultivation."
                }
                sim_core::world_depth::WeatherKind::Clear => {
                    "Clear skies: Elemental techniques, wine splashes, and hazards paint tiles naturally."
                }
            }
        };
        let surf_map = world.get_resource::<sim_core::surfaces::SurfaceMap>();
        let standing_surface = surf_map
            .and_then(|sm| sm.get(ppos))
            .map_or_else(|| "Dry Ground".to_string(), |c| c.kind.label().to_string());
        let mut surf_counts: std::collections::BTreeMap<&'static str, usize> =
            std::collections::BTreeMap::new();
        if let Some(sm) = surf_map {
            for cell in sm.0.values() {
                *surf_counts.entry(cell.kind.label()).or_insert(0) += 1;
            }
        }
        let surface_summary = surf_counts
            .into_iter()
            .take(5)
            .map(|(k, v)| format!("{k} x{v}"))
            .collect::<Vec<_>>()
            .join(" · ");
        let surface_alchemist = sim_core::cultivation::has_keystone(
            world,
            player,
            sim_core::cultivation::BuildKeystone::SurfaceAlchemist,
        );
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
            "field_chemistry": {
                "outdoor": outdoor,
                "weather": weather_label,
                "weather_note": weather_note,
                "standing_surface": standing_surface,
                "surface_summary": surface_summary,
                "surface_alchemist": surface_alchemist,
                "combos": [
                    { "name": "Metal / Lightning + Water or Rain", "desc": "Arcs shock across wet tiles, blood puddles, and outdoor storms." },
                    { "name": "Fire + Alcohol or Poison Mist", "desc": "Chain-detonates spills and miasma, blanketing tiles in Steam Fog." },
                    { "name": "Water / Frost + Stunned or Ice", "desc": "Triggers Brittle Shatter bonus; Blizzards freeze puddles into Ice." },
                    { "name": "Fire + Water", "desc": "Flashes into boiling Steam Fog that blocks ranged line-of-sight." },
                ],
            },
            "forbidden_organs": {
                "talismans": organ_talismans,
                "primary_root_id": primary_root_id,
                "primary_root_name": primary_root_name,
                "chimera_root_id": chimera_root_id,
                "chimera_root_name": chimera_root_name,
                "organ_butchery_lv": veil.organ_butchery_lv,
                "breath_stealth_lv": veil.breath_stealth_lv,
                "bearer_sense": veil.bearer_sense,
                "conceal_threshold": veil.conceal_threshold,
                "meridian_risk_pct": veil.meridian_risk_pct,
                "unbound_hybrid_warning": veil.unbound_hybrid_warning,
                "grafted_records": grafted_records,
                "watchers": watchers,
                "carried_organs": carried_organs,
                "nearby_bodies": nearby_bodies_json,
                "corpse_thralls": corpse_thralls_json,
            },
        })
        .to_string()

    }

    pub(super) fn handle_natal_action(&mut self, act: &str, arg1: i64, arg2: &str) -> Result<String, String> {
        match ("natal", act) {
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
            ("natal", "bind_sword_spirit") => self.game.sim.natal_alchemy_action(NatalAlchemyAction::BindSwordSpiritItem(arg1.max(0) as u64)),
            ("natal", "appease_sword_spirit") => self.game.sim.natal_alchemy_action(NatalAlchemyAction::AppeaseSwordSpirit),
            ("natal", "plant_rod") => self.game.sim.natal_alchemy_action(NatalAlchemyAction::PlantLightningRod),
            ("natal", "lure_pill") => self.game.sim.lure_sentient_pill_by_sid(arg1.max(0) as u64),
            ("natal", "snatch_pill") => self.game.sim.snatch_sentient_pill_by_sid(arg1.max(0) as u64),

            _ => Err(format!("Unknown Jianghu studio action: natal/{act}")),
        }
    }

    pub(super) fn handle_physician_action(&mut self, act: &str, arg1: i64, arg2: &str) -> Result<String, String> {
        match ("physician", act) {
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
            ("physician", "harvest_organ") => {
                match sim_core::components::OrganKind::from_key(arg2) {
                    Some(kind) => self.game.sim.harvest_organ_by_sid(arg1.max(0) as u64, kind),
                    None => Err(format!("Unknown organ kind '{}'.", arg2)),
                }
            }
            ("physician", "graft_organ") => self.game.sim.graft_carried_organ_by_sid(arg1.max(0) as u64),
            ("physician", "raise_corpse_thrall") => self.game.sim.refine_corpse_puppet_by_sid(arg1.max(0) as u64),

            _ => Err(format!("Unknown Jianghu studio action: physician/{act}")),
        }
    }
}
