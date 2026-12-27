//! Asymmetric `[[scenario]]` startup resolution, Destiny Point-Buy validation,
//! starting companions/Nemeses, and species protagonist selection.

use crate::components::*;
use crate::content::{ContentRegistry, ScenarioDef, TraitDef};
use crate::grid::Direction;
use crate::nemesis::{NemesisBoard, NemesisMark};
use crate::sim::CharacterSpec;
use crate::social::Reputation;
use crate::species::{NonHumanState, PlayableSpecies};
use crate::tutorial::TutorialState;
use crate::world_sim::WorldState;

pub fn sorted_scenarios(reg: &ContentRegistry) -> Vec<&ScenarioDef> {
    let mut list: Vec<&ScenarioDef> = reg.scenarios.values().collect();
    list.sort_by_key(|s| (s.difficulty_order, s.id.as_str()));
    list
}

fn trait_cost(t: &TraitDef) -> i32 {
    if matches!(t.id.as_str(), "cruel" | "proud" | "timid" | "reserved") || t.anger_threshold < 0 {
        return -1;
    }
    let utility = t.chat_bonus + t.recruit_bonus / 5;
    if utility >= 2 {
        1
    } else if utility <= -1 {
        -1
    } else {
        0
    }
}

fn physique_destiny_cost(pid: &str) -> i32 {
    match pid {
        "primordial_chaos_flesh" => 7,
        "fallen_immortal_blood" => 6,
        "fox_spirit_blood" | "dragon_scale_marrow" => 5,
        "nine_yin_meridians" | "thunder_marrow" | "sword_born_bones" | "star_pupil_gaze" | "void_constitution" => 4,
        "iron_bone_body" | "medicinal_spring_vessel" | "sun_crow_heart" => 2,
        _ => 3,
    }
}

/// Evaluate `(spent, budget, breakdown)` for a [`CharacterSpec`] against strict `5`-pt base Destiny rules.
pub fn compute_destiny_points(reg: &ContentRegistry, spec: &CharacterSpec) -> (i32, i32, Vec<(String, i32)>) {
    let scenario = spec.scenario.as_deref().and_then(|id| reg.scenarios.get(id));
    let budget = scenario.map_or(crate::destiny::BASE_DESTINY_BUDGET, |s| s.destiny_points);
    let default_sp = scenario.map_or(PlayableSpecies::Human, |s| PlayableSpecies::from_id(&s.species));
    let chosen_sp = spec.species.unwrap_or(default_sp);

    let mut breakdown = Vec::new();
    let mut spent = 0i32;

    if chosen_sp != default_sp && chosen_sp != PlayableSpecies::Human && spec.scenario.as_deref() != Some("lone_wanderer") {
        let sp_cost = match chosen_sp {
            PlayableSpecies::SwordSpirit | PlayableSpecies::BronzeAutomaton => 2,
            _ => 1,
        };
        spent += sp_cost;
        breakdown.push((format!("Species ({})", chosen_sp.label()), sp_cost));
    }

    if let Some(root_id) = &spec.spirit_root
        && !root_id.is_empty()
        && root_id != "random"
        && let Some(r) = reg.spirit_roots.get(root_id)
    {
        let cost = if r.progress_percent == 0 {
            -4
        } else if r.progress_percent <= 75 {
            -2
        } else if r.progress_percent <= 90 {
            -1
        } else if r.progress_percent <= 105 {
            0
        } else if r.progress_percent <= 135 {
            3
        } else if r.progress_percent <= 150 {
            5
        } else {
            7
        };
        if cost != 0 {
            spent += cost;
            breakdown.push((format!("Root ({})", r.name), cost));
        }
    }

    match spec.physique.as_deref() {
        None | Some("random") => {
            spent += 1;
            breakdown.push(("Fate Physique Roll".to_string(), 1));
        }
        Some("") | Some("none") => {}
        Some(pid) => {
            let label = reg.physiques.get(pid).map_or(pid, |p| p.name.as_str());
            let pc = physique_destiny_cost(pid);
            spent += pc;
            breakdown.push((format!("Physique ({label})"), pc));
        }
    }

    for tid in spec.traits.iter().take(2) {
        if let Some(t) = reg.traits.get(tid) {
            let c = trait_cost(t);
            if c != 0 {
                spent += c;
                breakdown.push((format!("Trait ({})", t.name), c));
            }
        }
    }

    let mut seen_df: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    for bid in &spec.boons {
        if let Some(def) = crate::destiny::find_boon(bid)
            && !seen_df.contains(def.id)
            && !seen_df.iter().any(|x| crate::destiny::traits_conflict(x, def.id))
        {
            seen_df.insert(def.id);
            spent += def.cost;
            breakdown.push((format!("Boon ({})", def.name), def.cost));
        }
    }
    for fid in &spec.flaws {
        if let Some(def) = crate::destiny::find_flaw(fid)
            && !seen_df.contains(def.id)
            && !seen_df.iter().any(|x| crate::destiny::traits_conflict(x, def.id))
        {
            seen_df.insert(def.id);
            spent += def.cost;
            breakdown.push((format!("Flaw ({})", def.name), def.cost));
        }
    }

    for m in spec.custom_family.iter().take(6) {
        let fcost = if m.relation == crate::sim::CustomFamilyRelation::Rival
            && m.tier == crate::sim::FamilyMemberTier::Mortal
        {
            -1
        } else {
            m.tier.destiny_cost()
        };
        if fcost != 0 {
            spent += fcost;
            let nm = if m.name.trim().is_empty() { m.relation.label() } else { m.name.trim() };
            breakdown.push((format!("Kin ({nm})"), fcost));
        }
    }

    (spent, budget, breakdown)
}

pub fn physique_cost(pid: &str) -> i32 {
    physique_destiny_cost(pid)
}

pub fn resolve_species_and_template(reg: &ContentRegistry, spec: Option<&CharacterSpec>) -> (PlayableSpecies, &'static str) {
    let Some(s) = spec else {
        return (PlayableSpecies::Human, "wanderer");
    };
    let scenario = s.scenario.as_deref().and_then(|id| reg.scenarios.get(id));
    let mut sp = s
        .species
        .unwrap_or_else(|| scenario.map_or(PlayableSpecies::Human, |sc| PlayableSpecies::from_id(&sc.species)));
    if !s.unbound_sandbox
        && let Some(sc) = scenario
        && sc.locked_species
    {
        sp = PlayableSpecies::from_id(&sc.species);
    }
    let cid = sp.creature_id();
    if reg.creatures.contains_key(cid) {
        (sp, cid)
    } else {
        (sp, "wanderer")
    }
}

/// Apply `[[scenario]]` starting site relocation, gear, karma, companions, Nemeses & Tutorial state.
pub fn apply_scenario_setup(sim: &mut crate::sim::Simulation, spec: Option<&CharacterSpec>) {
    apply_scenario_setup_with_mode(sim, spec, false);
}

pub fn apply_scenario_setup_with_mode(
    sim: &mut crate::sim::Simulation,
    spec: Option<&CharacterSpec>,
    preserve_world_clock: bool,
) {
    let Some(spec) = spec else { return };
    let (species, _) = resolve_species_and_template(sim.content(), Some(spec));

    // Attach NonHumanState before character customisation so portrait/stats use species rules cleanly.
    if species != PlayableSpecies::Human
        && let Some(player) = sim.player()
        && sim.world().get::<NonHumanState>(player).is_none()
    {
        sim.world_mut().entity_mut(player).insert(NonHumanState::new(species));
    }

    let scenario = spec.scenario.as_deref().and_then(|id| sim.content().scenarios.get(id)).cloned();

    // Activate tutorial if requested or scenario default.
    let enable_tutorial = spec.tutorial.unwrap_or_else(|| scenario.as_ref().is_some_and(|s| s.tutorial_default));
    if enable_tutorial {
        sim.world_mut().resource_mut::<TutorialState>().active = true;
    }

    let Some(sc) = scenario else { return };

    // Relocate to target Overworld site biome if scenario specifies one (`!= ""`).
    if !sc.start_site_biome.is_empty() {
        let target_site_id = {
            let ws = sim.world_state();
            ws.sites
                .iter()
                .find(|s| s.biome_id == sc.start_site_biome && s.id != 0)
                .or_else(|| ws.sites.iter().find(|s| s.biome_id == sc.start_site_biome))
                .map(|s| s.id)
        };
        if let Some(sid) = target_site_id
            && sid != sim.world_state().current_site
        {
            let _ = sim.travel_to_site_with(sid, false, false);
            if !preserve_world_clock {
                // Reset world time to Day 1 Dawn so scenario starts feel like Turn 0 origins.
                sim.world_mut().resource_mut::<crate::systems::GameTime>().ticks = 0;
                sim.world_mut().resource_mut::<WorldState>().last_simulated_day = 0;
            }
        }
    }

    let Some(player) = sim.player() else { return };

    // Starting realm/method/techniques/karma.
    if let Some(realm_id) = &sc.realm
        && sim.content().realms.contains_key(realm_id)
        && let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player)
    {
        c.realm = realm_id.clone();
    }
    if let Some(method_id) = &sc.method
        && sim.content().methods.contains_key(method_id)
        && let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player)
    {
        c.method = Some(method_id.clone());
    }
    if let Some(root_id) = &sc.spirit_root
        && spec.spirit_root.is_none()
        && sim.content().spirit_roots.contains_key(root_id)
    {
        sim.world_mut().entity_mut(player).insert(SpiritRoot(root_id.clone()));
    }
    if sc.karma != 0
        && let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player)
    {
        c.karma += sc.karma;
    }
    for tid in &sc.techniques {
        if sim.content().techniques.contains_key(tid) {
            match sim.world_mut().get_mut::<Techniques>(player) {
                Some(mut t) if !t.0.contains(tid) => t.0.push(tid.clone()),
                None => {
                    sim.world_mut().entity_mut(player).insert(Techniques(vec![tid.clone()]));
                }
                _ => {}
            }
        }
    }

    // Grant copper, spirit stones, and faction reputation shifts.
    if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
        if sc.copper > 0 {
            w.receive_copper_value(sc.copper);
        }
        if sc.spirit_stones > 0 {
            w.add(CurrencyKind::SpiritStone, sc.spirit_stones);
        }
    }
    for (fac, rep) in &sc.reputation {
        sim.world_mut().resource_mut::<Reputation>().add(fac, *rep);
    }

    // Equip & grant scenario items.
    for eq_id in &sc.equipment {
        if let Some(kind) = sim.content().items.get(eq_id).and_then(|d| d.equip.clone())
            && let Ok(item) = sim.spawn_item(eq_id, crate::grid::GridPos::default())
        {
            if let Ok(mut iem) = sim.world_mut().get_entity_mut(item) {
                iem.remove::<crate::grid::GridPos>();
            }
            let equipped = sim.world_mut().get_mut::<Body>(player).is_some_and(|mut body| {
                if let Some(part) = body.parts.iter_mut().find(|p| p.kind == kind && !p.internal && p.equipped.is_none()) {
                    part.equipped = Some(item);
                    true
                } else {
                    false
                }
            });
            if !equipped && let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(player) {
                inv.items.push(item);
            }
        }
    }
    for it_id in &sc.items {
        if let Some(ck) = CurrencyKind::from_item_id(it_id) {
            if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
                w.add(ck, 1);
            }
        } else if sim.content().items.contains_key(it_id)
            && let Ok(item) = sim.spawn_item(it_id, crate::grid::GridPos::default())
        {
            if let Ok(mut iem) = sim.world_mut().get_entity_mut(item) {
                iem.remove::<crate::grid::GridPos>();
            }
            if let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(player) {
                inv.items.push(item);
            }
        }
    }

    // Optional starting companion (for Sword Spirit scenario, ready as first Wielder!).
    if let Some(comp_id) = &sc.starting_companion
        && sim.content().creatures.contains_key(comp_id)
        && let Some(ppos) = sim.player_pos()
    {
        let spot = sim
            .nearest_free_cell_except(ppos.step(Direction::E), &[player])
            .unwrap_or(ppos);
        if let Ok(ce) = sim.spawn_creature(comp_id, spot, false) {
            let psid = sim.world().get::<StableId>(player).map_or(0, |s| s.0);
            if let Ok(mut cem) = sim.world_mut().get_entity_mut(ce) {
                cem.remove::<(NeutralAi, Home, HostileAi)>().insert(Companion { leader: psid });
            }
        }
    }

    // Optional Unforgiving hunted Nemesis grudge.
    if sc.nemesis_grudge > 0 {
        let mut nid_opt = None;
        if let Some(rec) = sim.world_mut().resource_mut::<NemesisBoard>().records.first_mut() {
            rec.knows_player = true;
            rec.grudge = rec.grudge.max(sc.nemesis_grudge);
            nid_opt = Some(rec.id);
        }
        if let Some(nid) = nid_opt {
            let already_on_floor = sim.world_mut().query::<&NemesisMark>().iter(sim.world()).any(|m| m.0 == nid);
            if !already_on_floor {
                let spot = sim.player_pos().unwrap_or_default().step(Direction::S);
                let _ = sim.spawn_creature("jackal_bandit", spot, false).map(|e| {
                    sim.world_mut().entity_mut(e).insert(NemesisMark(nid));
                });
            }
        }
    }

    crate::cultivation::recompute_stats(sim.world_mut(), player);
    if let Some(mut h) = sim.world_mut().get_mut::<Health>(player) {
        h.current = h.max;
    }
    if let Some(mut q) = sim.world_mut().get_mut::<Qi>(player) {
        q.current = q.max;
    }

    // Optional Immortal start world (e.g. `newly_ascended_court_envoy`).
    if let Some(target_world) = &sc.start_world
        && target_world != "mortal_jianghu"
        && sim.content().worlds.contains_key(target_world)
    {
        let p_name = sim
            .world()
            .get::<DisplayName>(player)
            .map_or_else(|| "Ascended Envoy".to_string(), |n| n.0.clone());
        let p_id = sim.world().get::<StableId>(player).map_or(0, |s| s.0);
        let p_age = sim.world().get::<Persona>(player).map_or(180, |p| p.age);
        {
            let mut clan = sim.world_mut().resource_mut::<crate::family::ClanState>();
            clan.reputation += 80;
            clan.ancestors.push(crate::family::AncestorEntry {
                id: p_id,
                name: p_name,
                realm: "True Immortal".to_string(),
                age: p_age,
                cause: "Ascended through Nine-Heavens Tribulation".to_string(),
                epithet: String::new(),
            });
        }
        {
            let mut imm = sim.world_mut().resource_mut::<crate::immortal::ImmortalState>();
            imm.ascended = true;
            imm.merit = 45;
            imm.office = sc.court_office.clone();
            imm.court_faction = Some("orthodox_court".to_string());
            imm.patron_name = Some("Grand Marshal Xuanming".to_string());
        }
        let _ = sim.switch_plane(target_world);
    }

    // V3.4 Sect membership & 5 Sect Scenario scenario bindings.
    match sc.id.as_str() {
        "sect_outer_disciple" => {
            let _ = sim.enroll_in_sect_inner("azure_cloud_sect", crate::sect::SectRank::OuterDisciple, crate::sect_politics::SectPeak::SwordPeak, false);
        }
        "bullied_sweeper_secret_ring" => {
            let _ = sim.enroll_in_sect_inner("azure_cloud_sect", crate::sect::SectRank::Sweeper, crate::sect_politics::SectPeak::PillCauldronHall, false);
            let mut pol = sim.world_mut().resource_mut::<crate::sect_politics::SectPoliticsState>();
            pol.bully_name = Some("Outer Senior Zhou Wu".to_string());
        }
        "favored_peak_youngest_disciple" => {
            let _ = sim.enroll_in_sect_inner("azure_cloud_sect", crate::sect::SectRank::CoreDisciple, crate::sect_politics::SectPeak::SwordPeak, false);
            let mut pol = sim.world_mut().resource_mut::<crate::sect_politics::SectPoliticsState>();
            if let Some(sp) = pol.peaks.iter_mut().find(|p| p.peak == crate::sect_politics::SectPeak::SwordPeak) {
                sp.player_favor += 25;
            }
        }
        "demonic_survival_pit_initiate" => {
            let _ = sim.enroll_in_sect_inner("black_wind_bandits", crate::sect::SectRank::Sweeper, crate::sect_politics::SectPeak::ShadowIntelligenceHall, false);
            let mut pol = sim.world_mut().resource_mut::<crate::sect_politics::SectPoliticsState>();
            pol.doctrine = crate::sect_politics::SectDoctrine::RuthlessDemonic;
            pol.merit = 18;
        }
        "undercover_rival_sect_mole" => {
            let _ = sim.enroll_in_sect_inner("azure_cloud_sect", crate::sect::SectRank::OuterDisciple, crate::sect_politics::SectPeak::ShadowIntelligenceHall, false);
            let mut pol = sim.world_mut().resource_mut::<crate::sect_politics::SectPoliticsState>();
            pol.covert_handler_faction = Some("black_wind_bandits".to_string());
            pol.mole_suspicion = 15;
        }
        "last_survivor_ruined_sect" => {
            let fallen_opt = sim.world_state().history.fallen_sects.first().cloned();
            if let Some(fs) = fallen_opt {
                if let Some(s) = sim.world_mut().resource_mut::<WorldState>().sites.get_mut(fs.site_id as usize) {
                    s.discovered = true;
                }
                {
                    let mut pol = sim.world_mut().resource_mut::<crate::sect_politics::SectPoliticsState>();
                    pol.ruined_origin_sect = Some(fs.sect_name.clone());
                    pol.enrolled_name = format!("Remnant of {}", fs.sect_name);
                    pol.merit = 35;
                    pol.politics_log.push(format!(
                        "Vowed vengeance upon {} for razing {} & slaying Patriarch {}.",
                        fs.destroyer_faction, fs.sect_name, fs.patriarch_name
                    ));
                }
                // Bind the inscribed slip in player inventory to the lost manual!
                let art_num = {
                    let mut reg = sim.world_mut().resource_mut::<crate::dao_creation::CustomArtsRegistry>();
                    let n = reg.next_id.max(1);
                    reg.next_id = n + 1;
                    n
                };
                let art_id = format!("custom_art_{art_num}");
                sim.world_mut().resource_mut::<crate::dao_creation::CustomArtsRegistry>().techniques.insert(
                    art_id.clone(),
                    crate::dao_creation::CustomTechniqueDef {
                        id: art_id.clone(),
                        name: fs.lost_manual_name.clone(),
                        description: format!("Ancestral secret scripture saved from the burning ruins of {}.", fs.sect_name),
                        effect: crate::content::TechniqueEffect::Bolt,
                        qi_cost: 5,
                        damage: Some(crate::content::IntRange { min: 9, max: 14 }),
                        heal: 0,
                        range: 5,
                        accuracy_bonus: 10,
                        min_realm: None,
                        element: None,
                        dao: Some(fs.dao.clone()),
                        meridian: Some("ren_vessel".to_string()),
                        grade: "earth".to_string(),
                        perfection: 80,
                        flaws: Vec::new(),
                        creator_name: fs.patriarch_name.clone(),
                        revisions: 0,
                        delivery: crate::dao_creation::ArtDelivery::PiercingLine,
                        payloads: vec![crate::dao_creation::ArtPayload::ArmorWeiyaPierce],
                        vows: Vec::new(),
                        power_scale: 105,
                        vfx_motif: crate::dao_creation::ArtVfxMotif::SwordCrescent,
                        vfx_color: 29,
                        callout: String::new(),
                        budget_used: 0,
                        budget_cap: 0,
                        practice_uses: 0,
                        evolution_milestone: String::new(),
                        secondary_dao: None,
                        fused_from: Vec::new(),
                        fame_kills: 0,
                    },
                );
                let inv_items = sim.world().get::<Inventory>(player).map(|i| i.items.clone()).unwrap_or_default();
                for it in inv_items {
                    if sim.world().get::<ItemKind>(it).is_some_and(|k| k.0 == "inscribed_jade_slip") {
                        if let Some(mut inst) = sim.world_mut().get_mut::<ItemInstance>(it) {
                            inst.inscribed_art = Some(art_id.clone());
                        }
                        if let Some(mut dn) = sim.world_mut().get_mut::<DisplayName>(it) {
                            dn.0 = format!("Lost Manual ({})", fs.lost_manual_name);
                        }
                        break;
                    }
                }
            }
        }
        "golden_bell_novice_monk" => {
            let _ = sim.enroll_in_sect_inner("golden_bell_monastery", crate::sect::SectRank::OuterDisciple, crate::sect_politics::SectPeak::SwordPeak, false);
        }
        "gaibang_street_urchin" => {
            let _ = sim.enroll_in_sect_inner("beggars_sect", crate::sect::SectRank::Sweeper, crate::sect_politics::SectPeak::ShadowIntelligenceHall, false);
        }
        "biaoju_escort_guard" => {
            sim.world_mut().resource_mut::<crate::biaoju_caravan::BiaojuState>().tally_merit = 10;
            grant_origin_skill(sim, player, crate::skills::SkillId::SabreCleaving, 3);
        }
        "town_master_carpenter" => {
            grant_origin_skill(sim, player, crate::skills::SkillId::Logging, 3);
            grant_origin_skill(sim, player, crate::skills::SkillId::Mining, 3);
        }
        "river_canal_boatman" => {
            grant_origin_skill(sim, player, crate::skills::SkillId::Fishing, 3);
        }
        "disgraced_alchemist_apprentice" => {
            grant_origin_skill(sim, player, crate::skills::SkillId::Herbalism, 3);
            grant_origin_skill(sim, player, crate::skills::SkillId::FurnaceTamer, 3);
        }
        "bamboo_mist_gu_tamer" => {
            grant_origin_skill(sim, player, crate::skills::SkillId::PoisonStomach, 3);
            grant_origin_skill(sim, player, crate::skills::SkillId::BeastWhispering, 3);
        }
        "jade_capital_censor_clerk" => {
            grant_origin_skill(sim, player, crate::skills::SkillId::Appraisal, 3);
            grant_origin_skill(sim, player, crate::skills::SkillId::SilverTongue, 3);
        }
        "fallen_noble_house_remnant" => {
            grant_origin_skill(sim, player, crate::skills::SkillId::Swordplay, 3);
        }
        "jade_ruin_treasure_hunter" => {
            grant_origin_skill(sim, player, crate::skills::SkillId::ArrayComprehension, 3);
            grant_origin_skill(sim, player, crate::skills::SkillId::Appraisal, 3);
        }
        "feral_mountain_yao" | "awakened_tomb_jiangshi" | "sundered_ruin_automaton" | "shattered_peak_sword_spirit" | "shrine_lotus_deity" => {
            if let Some(tpl) = crate::non_human_world::enclave_by_species(species) {
                let _ = sim.chart_non_human_enclave_rumor(tpl.id);
                let sid_opt = sim.world_state().sites.iter().find(|s| s.faction == tpl.id).map(|s| s.id);
                if let Some(sid) = sid_opt {
                    let _ = sim.travel_to_site_with(sid, false, false);
                }
            }
            let _ = sim.bind_racial_hotbar_skill();
        }
        "enclave_peace_envoy" => {
            let _ = sim.chart_non_human_enclave_rumor("enclave_yao_court");
            let _ = sim.chart_non_human_enclave_rumor("enclave_banyan_grove");
            sim.world_mut().resource_mut::<Reputation>().add("enclave_yao_court", 15);
            sim.world_mut().resource_mut::<Reputation>().add("enclave_banyan_grove", 15);
            grant_origin_skill(sim, player, crate::skills::SkillId::SilverTongue, 3);
        }
        "rebellious_sword_heir" => {
            grant_origin_skill(sim, player, crate::skills::SkillId::Swordplay, 4);
            if let Some(ppos) = sim.player_pos()
                && let Some(spot) = sim.nearest_free_cell_except(ppos.step(Direction::E), &[player])
                && let Ok(se) = sim.spawn_creature("playable_sword_spirit", spot, false)
            {
                let psid = sim.world().get::<StableId>(player).map_or(0, |s| s.0);
                sim.world_mut().entity_mut(se).insert((
                    DisplayName("Bound Relic Blade-Spirit".to_string()),
                    NonHumanState::new(PlayableSpecies::SwordSpirit),
                    Companion { leader: psid },
                ));
            }
        }
        "fallen_imperial_prince" => {
            grant_origin_skill(sim, player, crate::skills::SkillId::SilverTongue, 3);
            crate::nemesis::mint_social_nemesis(
                sim.world_mut(),
                "Censor Imperialis Yan",
                "imperial_guard",
                "mortal_imperial_court",
                55,
                "hunts the exiled Dragon-Blood Prince",
            );
        }
        "wandering_guqin_physician" => {
            grant_origin_skill(sim, player, crate::skills::SkillId::GuqinMusic, 3);
            grant_origin_skill(sim, player, crate::skills::SkillId::Herbalism, 3);
        }
        "parasitic_heart_demon" => {
            let true_nm = sim
                .world()
                .get::<DisplayName>(player)
                .map_or_else(|| "Nameless Xinmo".to_string(), |d| d.0.clone());
            sim.world_mut()
                .resource_mut::<crate::ascension_paths::AscensionPathsState>()
                .xinmo
                .true_demon_name = true_nm;
            let ppos = sim.player_pos().unwrap_or_default();
            let spot = sim.nearest_free_cell_except(ppos.step(Direction::E), &[player]).unwrap_or(ppos);
            let leisure_spot = sim.nearest_free_cell_except(spot.step(Direction::S).step(Direction::S), &[player]).unwrap_or(spot);
            let bed_spot = sim.nearest_free_cell_except(spot.step(Direction::W).step(Direction::W), &[player]).unwrap_or(spot);
            let hsid = if let Ok(he) = sim.spawn_creature("sect_disciple", spot, false) {
                let hport = crate::portrait::build_custom_portrait(
                    sim.content(),
                    sim.seed() ^ 0x4148,
                    0,
                    Persona { sex: Sex::Male, age: 24 },
                    PlayableSpecies::Human,
                    None,
                );
                let mut cult = sim.world().get::<Cultivation>(he).cloned().unwrap_or(Cultivation {
                    realm: "foundation_establishment".to_string(),
                    stage: 1,
                    progress: 0,
                    method: None,
                    breakthrough_aid: 0,
                    heart_demon: 0,
                    karma: 0,
                    golden_core_grade: None,
                    pill_repeats: Default::default(),
                    last_spar_day: 0,
                    last_train_day: 0,
                });
                cult.realm = "foundation_establishment".to_string();
                cult.stage = 1;
                sim.world_mut().entity_mut(he).insert((
                    DisplayName("Senior Disciple Lin Xuan".to_string()),
                    cult,
                    Faction("azure_cloud_sect".to_string()),
                    Wallet { copper: 45, low_stones: 2, ..Default::default() },
                    NpcSchedule { work_pos: spot, leisure_pos: leisure_spot, bed_pos: bed_spot, night_watch: false },
                ));
                if let Some(hp) = hport {
                    sim.world_mut().entity_mut(he).insert(hp);
                }
                sim.world().get::<StableId>(he).map_or(0, |s| s.0)
            } else {
                0
            };
            if hsid != 0 {
                let _ = sim.anchor_live_host_target(hsid);
            }
            let _ = sim.bind_racial_hotbar_skill();
        }
        _ => {}
    }
    crate::destiny::apply_destiny_boons_and_flaws(sim, player, spec);
}

fn grant_origin_skill(sim: &mut crate::sim::Simulation, actor: bevy_ecs::prelude::Entity, id: crate::skills::SkillId, min_lv: u16) {
    if sim.world().get::<crate::skills::LearnedSkills>(actor).is_none() {
        sim.world_mut().entity_mut(actor).insert(crate::skills::LearnedSkills::default());
    }
    if let Some(mut ls) = sim.world_mut().get_mut::<crate::skills::LearnedSkills>(actor) {
        let entry = ls.core.entry(id).or_default();
        if entry.level < min_lv {
            entry.level = min_lv;
        }
    }
}
