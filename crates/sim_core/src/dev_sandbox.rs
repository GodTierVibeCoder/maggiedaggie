//! Phase 1C (`v0.5.20`): Lightweight Dev & Playtest Sandbox helper (`F12` / Settings button).
//! Zero runtime cost when unused; allows 1-click setup of breakthroughs, Rootless/Dantian states,
//! bazaar stalls, workstations, loot stacks, and dungeon refreshes while playtesting.

use crate::components::*;
use crate::grid::GridPos;
use crate::sim::{ActiveBiome, Simulation};
use crate::systems::push_log;
use crate::world_sim::WorldState;

fn free_nearby_tiles(sim: &Simulation, center: GridPos, count: usize) -> Vec<GridPos> {
    let mut out = Vec::new();
    let map = sim.tile_map();
    for rad in 1i32..=5 {
        for dy in -rad..=rad {
            for dx in -rad..=rad {
                if dx.abs().max(dy.abs()) != rad {
                    continue;
                }
                let p = GridPos::new(center.x + dx, center.y + dy);
                if !map.in_bounds(p) || !map.is_walkable(p) {
                    continue;
                }
                let occupied = sim.world().iter_entities().any(|e| {
                    e.get::<GridPos>() == Some(&p)
                        && (e.contains::<BlocksMovement>()
                            || e.contains::<PlacedFurniture>()
                            || (e.contains::<CreatureKind>() && e.get::<Dead>().is_none()))
                });
                if !occupied {
                    out.push(p);
                    if out.len() >= count {
                        return out;
                    }
                }
            }
        }
    }
    out
}

impl Simulation {
    /// Execute a named Dev / Playtest Sandbox command. Returns a concise user-facing result string.
    pub fn dev_sandbox_action(&mut self, cmd: &str, arg: &str) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let msg = match cmd {
            "fill_bottleneck" => {
                let reg = self.content().clone();
                let need = {
                    let cult = self.world().get::<Cultivation>(player).ok_or("No cultivation component.")?;
                    reg.realms.get(&cult.realm).map_or(80, |r| r.progress_per_stage.max(1))
                };
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current = q.max;
                }
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    if let Some(r) = reg.realms.get(&cult.realm) {
                        cult.stage = r.stages.len().saturating_sub(1) as u8;
                    }
                    cult.progress = need;
                }
                "[DEV] Filled Qi & stage progress to Breakthrough bottleneck.".to_string()
            }
            "force_breakthrough" => {
                let reg = self.content().clone();
                let (old_realm, next_id, next_name) = {
                    let cult = self.world().get::<Cultivation>(player).ok_or("No cultivation component.")?;
                    let cur_ord = reg.realms.get(&cult.realm).map_or(0, |r| r.order);
                    let mut all: Vec<_> = reg.realms.values().collect();
                    all.sort_by_key(|r| r.order);
                    let next = all
                        .into_iter()
                        .find(|r| r.order > cur_ord)
                        .ok_or("Already at the highest realm!")?;
                    (cult.realm.clone(), next.id.clone(), next.name.clone())
                };
                let old_hp = self.world().get::<Health>(player).map_or(24, |h| h.max);
                let old_qi = self.world().get::<Qi>(player).map_or(10, |q| q.max);
                let old_atk = self.world().get::<Combat>(player).map_or(0, |c| c.damage.max);
                let old_arm = crate::items::total_armor(self.world(), player);
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    cult.realm = next_id;
                    cult.stage = 0;
                    cult.progress = 0;
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                let new_hp = self.world().get::<Health>(player).map_or(old_hp, |h| h.max);
                let new_qi = self.world().get::<Qi>(player).map_or(old_qi, |q| q.max);
                let new_atk = self.world().get::<Combat>(player).map_or(old_atk, |c| c.damage.max);
                let new_arm = crate::items::total_armor(self.world(), player);
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = h.max;
                }
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current = q.max;
                }
                self.world_mut()
                    .resource_mut::<crate::scene_popups::ScenePopupQueue>()
                    .push_scene(crate::scene_popups::ScenePopupData {
                        kind: "breakthrough".to_string(),
                        icon: "qi".to_string(),
                        title: format!("Breakthrough: {next_name}"),
                        subtitle: format!("Ascended from {old_realm}"),
                        flavor: "Heaven and earth roar as your shackles burst apart into crystalline light.".to_string(),
                        lines: vec![
                            format!("Max HP: {old_hp} -> {new_hp} (+{})", new_hp - old_hp),
                            format!("Max Qi: {old_qi} -> {new_qi} (+{})", new_qi - old_qi),
                            format!("Attack Power: {old_atk} -> {new_atk} (+{})", new_atk - old_atk),
                            format!("Defense / Armor: {old_arm} -> {new_arm} (+{})", new_arm - old_arm),
                        ],
                        badges: vec!["DEV Sandbox".to_string(), next_name.clone()],
                    });
                format!("[DEV] Advanced realm directly to {next_name}!")
            }
            "demo_ceremony" => {
                let kind = if matches!(arg, "qi" | "body" | "soul" | "sect") {
                    arg
                } else {
                    "qi"
                };
                let (title, sub, flavor, lines, badges) = match kind {
                    "body" => (
                        "Body Forged: 1. Sinew & Skin",
                        "Ti Xiu Tier 1 · Marrow-Fire Survived",
                        "Bone snaps and reforms with thunderous crackle as molten vitality scours away mortal weakness.",
                        vec![
                            "Max HP: 24 -> 40 (+16)".to_string(),
                            "Melee Power: 2 -> 5 (+3)".to_string(),
                            "Defense / Armor: 0 -> 2 (+2)".to_string(),
                            "Marrow-Fire Trial: -9 HP survived".to_string(),
                        ],
                        vec!["Ti Xiu".to_string(), "Body Tier 1".to_string()],
                    ),
                    "soul" => (
                        "Pure Soul Sovereign Tier 1/6",
                        "Divine Sense Ascends",
                        "Your sea of consciousness stills like mirror-jade, expanding outward past flesh and stone.",
                        vec![
                            "Soul-Force: 30 -> 48 (+18)".to_string(),
                            "Orbiting Blades: 1 -> 2 Spirit-Blades".to_string(),
                            "Divine Sense: Tier 1/6".to_string(),
                            "Sanity Stabilized: 71 -> 82 (+11)".to_string(),
                        ],
                        vec!["Pure Soul".to_string(), "Tier 1/6".to_string()],
                    ),
                    "sect" => (
                        "Inducted into Azure Cloud Sect",
                        "Outer Disciple · Sword Peak",
                        "Incense curls beneath the mountain gate bell as your name is brushed into the outer ledger.",
                        vec![
                            "Endured 3 fierce exchanges against the gate proctor (-6 HP, 1 day passed)".to_string(),
                            "Assigned Peak: Sword Peak (sword focus)".to_string(),
                            "Rule I: Obey Law-Enforcement Hall summons and uphold peak standing.".to_string(),
                            "Rule II: Earn Merit through trials, commissions, and Scripture Pavilion study.".to_string(),
                            "Granted: padded robe, blank dao-scripture jade slip".to_string(),
                        ],
                        vec!["Outer Disciple".to_string(), "Sword Peak".to_string()],
                    ),
                    _ => (
                        "Breakthrough: Body Tempering",
                        "Heaven & Earth Qi Resonate",
                        "Old bottlenecks shatter like winter ice as spiritual qi pours through every opened meridian.",
                        vec![
                            "Max HP: 24 -> 32 (+8)".to_string(),
                            "Max Qi: 10 -> 25 (+15)".to_string(),
                            "Attack Power: 2 -> 4 (+2)".to_string(),
                            "Lifespan Ceiling: ~100 years".to_string(),
                        ],
                        vec!["Qi Path".to_string(), "Body Tempering".to_string()],
                    ),
                };
                self.world_mut()
                    .resource_mut::<crate::scene_popups::ScenePopupQueue>()
                    .push_scene(crate::scene_popups::ScenePopupData {
                        kind: if kind == "sect" { "sect_induction" } else { "breakthrough" }.to_string(),
                        icon: kind.to_string(),
                        title: title.to_string(),
                        subtitle: sub.to_string(),
                        flavor: flavor.to_string(),
                        lines,
                        badges,
                    });
                format!("[DEV] Triggered Split-Seal ceremony popup ({kind}).")
            }
            "set_rootless_peak" => {
                if let Some(mut sr) = self.world_mut().get_mut::<SpiritRoot>(player) {
                    sr.0 = "no_root".to_string();
                } else {
                    self.world_mut().entity_mut(player).insert(SpiritRoot("no_root".to_string()));
                }
                if let Some(mut grafts) = self.world_mut().get_mut::<GraftedOrgans>(player) {
                    grafts.chimera_root = None;
                }
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    cult.realm = "body_tempering".to_string();
                    cult.stage = 8;
                    cult.progress = 36;
                }
                {
                    let mut ap = self
                        .world_mut()
                        .resource_mut::<crate::ascension_paths::AscensionPathsState>();
                    ap.tixiu.realm = crate::ascension_paths::BodyTemperingRealm::ShatterVoidBodyGod;
                    ap.tixiu.max_blood_vitality = ap.tixiu.max_blood_vitality.max(260);
                    ap.tixiu.blood_vitality = ap.tixiu.max_blood_vitality;
                    ap.tixiu.crucible_progress = ap.tixiu.crucible_progress.max(
                        crate::ascension_paths::unbound_required_crucible(ap.tixiu.unbound_flesh_tier).max(7_500),
                    );
                }
                for _ in 0..3 {
                    if self.content().items.contains_key("beast_core")
                        && let Some(ie) = crate::items::spawn_standard_item(self.world_mut(), "beast_core")
                        && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
                    {
                        inv.items.push(ie);
                    }
                }
                if self.world().get::<Techniques>(player).is_none() {
                    self.world_mut().entity_mut(player).insert(Techniques(Vec::new()));
                }
                if let Some(mut tech) = self.world_mut().get_mut::<Techniques>(player) {
                    for art in crate::ascension_paths::ZERO_QI_MARTIAL_ARTS {
                        let s = art.to_string();
                        if !tech.0.contains(&s) && tech.0.len() < 8 {
                            tech.0.push(s);
                        }
                    }
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = h.max;
                }
                "[DEV] Set Pure Rootless + Shatter-Void Body God (9th) + 6 Zero-Qi Martial Arts + 3 Beast Cores & 7,500 Crucible!".to_string()
            }
            "force_unbound_breakthrough" => {
                if let Some(mut sr) = self.world_mut().get_mut::<SpiritRoot>(player) {
                    sr.0 = "no_root".to_string();
                } else {
                    self.world_mut().entity_mut(player).insert(SpiritRoot("no_root".to_string()));
                }
                if let Some(mut grafts) = self.world_mut().get_mut::<GraftedOrgans>(player) {
                    grafts.chimera_root = None;
                }
                let need = {
                    let mut ap = self.world_mut().resource_mut::<crate::ascension_paths::AscensionPathsState>();
                    ap.tixiu.realm = crate::ascension_paths::BodyTemperingRealm::ShatterVoidBodyGod;
                    let rq = crate::ascension_paths::unbound_required_crucible(ap.tixiu.unbound_flesh_tier);
                    if rq > 0 {
                        ap.tixiu.crucible_progress = ap.tixiu.crucible_progress.max(rq);
                    }
                    rq
                };
                if need == 0 {
                    return Err("Already at Eternal World-Breaker Titan (Unbound Flesh IV)!".to_string());
                }
                if self.content().items.contains_key("beast_core")
                    && let Some(ie) = crate::items::spawn_standard_item(self.world_mut(), "beast_core")
                    && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
                {
                    inv.items.push(ie);
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = h.max;
                }
                let out = self.ascension_path_action_inner(
                    crate::ascension_paths::AscensionPathAction::ShatterRootlessCeiling,
                    false,
                )?;
                format!("[DEV] {out}")
            }
            "grant_dantian_routes" => {
                if let Some(mut body) = self.world_mut().get_mut::<Body>(player) {
                    for part in &mut body.parts {
                        if part.id.contains("dantian") || part.name.to_lowercase().contains("dantian") {
                            part.condition = PartCondition::Severed;
                        }
                    }
                }
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current = 0;
                }
                {
                    let mut pol = self.world_mut().resource_mut::<crate::sect_politics::SectPoliticsState>();
                    if pol.enrolled_faction.is_none() {
                        pol.enrolled_faction = Some("azure_cloud_sect".to_string());
                        pol.enrolled_name = "Azure Cloud Sect".to_string();
                    }
                    pol.merit = pol.merit.max(100);
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper = w.copper.saturating_add(200);
                }
                for pid in ["nine_turn_nirvana_pill", "crimson_dantian_usurper_pill", "harvested_golden_core"] {
                    if self.content().items.contains_key(pid)
                        && let Some(ie) = crate::items::spawn_standard_item(self.world_mut(), pid)
                        && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
                    {
                        inv.items.push(ie);
                    }
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                "[DEV] Shattered Lower Dantian & granted Ti Xiu Pivot + all 3 Rebuild Routes (100 Merit + 200c + Nirvana Elixir + Usurper Pill + Plundered Core)!".to_string()
            }
            "shatter_dantian" => {
                if let Some(mut body) = self.world_mut().get_mut::<Body>(player) {
                    for part in &mut body.parts {
                        if part.id.contains("dantian") || part.name.to_lowercase().contains("dantian") {
                            part.condition = PartCondition::Severed;
                        }
                    }
                }
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current = 0;
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                "[DEV] Shattered Lower Dantian (Qi drained to 0).".to_string()
            }
            "heal_dantian" => {
                if let Some(mut body) = self.world_mut().get_mut::<Body>(player) {
                    for part in &mut body.parts {
                        if part.id.contains("dantian") || part.name.to_lowercase().contains("dantian") || part.kind == "meridian" {
                            part.condition = PartCondition::Healthy;
                        }
                    }
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current = q.max;
                }
                "[DEV] Restored Lower Dantian and all 14 meridians to 100% Open!".to_string()
            }
            "spawn_workstations" => {
                let stations = [
                    "smithing_anvil",
                    "carpentry_bench",
                    "smelting_furnace",
                    "spirit_loom",
                    "alchemy_tripod",
                    "cooking_hearth",
                    "inscription_desk",
                ];
                let spots = free_nearby_tiles(self, ppos, stations.len());
                let mut placed = 0usize;
                for (st_id, pos) in stations.iter().zip(spots) {
                    if crate::furniture::spawn_furniture(self.world_mut(), st_id, None, pos, None, false, None).is_some() {
                        placed += 1;
                    }
                }
                let mats = ["timber_plank", "cut_stone_block", "metal_ingot", "spirit_iron_ore", "spirit_silk", "lingzhi", "blood_ginseng"];
                let mut granted = 0usize;
                for mid in mats {
                    if self.content().items.contains_key(mid) {
                        for _ in 0..10 {
                            if let Some(ie) = crate::items::spawn_standard_item(self.world_mut(), mid)
                                && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
                            {
                                inv.items.push(ie);
                                granted += 1;
                            }
                        }
                    }
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.low_stones += 15;
                }
                format!("[DEV] Placed {placed}/7 workstations nearby, granted {granted} crafting mats & +15 Spirit Stones.")
            }
            "spawn_bazaar" => {
                let spots = free_nearby_tiles(self, ppos, 6);
                let mut placed = 0usize;
                if let Some(&sp) = spots.first()
                    && crate::furniture::spawn_furniture(self.world_mut(), "market_stall_counter", Some("ironwood"), sp, None, false, None).is_some()
                {
                    placed += 1;
                }
                let npcs = ["merchant", "herbalist", "blacksmith", "shadow_broker", "sect_elder"];
                let mut spawned = 0usize;
                for (nid, &pos) in npcs.iter().zip(spots.iter().skip(1)) {
                    if self.content().creatures.contains_key(*nid) && self.spawn_creature(nid, pos, false).is_ok() {
                        spawned += 1;
                    }
                }
                crate::commerce::restock_settlement_merchants(self.world_mut());
                format!("[DEV] Spawned {placed} Bazaar Stall + {spawned} specialist NPCs nearby (restocked!).")
            }
            "spawn_loot_ring" => {
                let drops = [
                    "cosmos_storage_ring",
                    "herb_satchel",
                    "jade_pill_gourd",
                    "minor_healing_pill",
                    "minor_healing_pill",
                    "qi_gathering_pill",
                    "qi_gathering_pill",
                    "spirit_iron_ore",
                    "spirit_iron_ore",
                    "spirit_carp",
                ];
                let mut dropped = 0usize;
                for id in drops {
                    if self.content().items.contains_key(id) && self.spawn_item(id, ppos).is_ok() {
                        dropped += 1;
                    }
                }
                format!("[DEV] Dropped {dropped} items & Storage Rings onto your tile!")
            }
            "boost_persona_heal" => {
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = h.max;
                }
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current = q.max;
                }
                if let Some(mut ps) = self.world_mut().get_mut::<crate::persona_stats::PersonaStats>(player) {
                    ps.beauty = (ps.beauty + 12).clamp(-100, 100);
                    ps.presence = (ps.presence + 12).min(100);
                    ps.wit = (ps.wit + 12).min(100);
                    ps.constitution = (ps.constitution + 12).min(100);
                    ps.willpower = (ps.willpower + 10).min(100);
                    ps.fortune = (ps.fortune + 10).min(100);
                    ps.sanity = 100;
                    ps.hygiene = 100;
                }
                crate::persona_stats::grow_persona_stat(
                    self.world_mut(),
                    player,
                    crate::persona_stats::PersonaAttr::Fortune,
                    2,
                    "sandbox blessing",
                );
                crate::persona_stats::grow_persona_stat(
                    self.world_mut(),
                    player,
                    crate::persona_stats::PersonaAttr::Willpower,
                    2,
                    "sandbox tempering",
                );
                crate::cultivation::recompute_stats(self.world_mut(), player);
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.receive_copper_value(500);
                }
                "[DEV] Full HP/Qi/Sanity/Hygiene, Persona boosted (+floating popups!) & +500c!".to_string()
            }
            "spawn_weiya_test" => {
                let spots = free_nearby_tiles(self, ppos, 1);
                if let Some(&spot) = spots.first()
                    && let Ok(foe) = self.spawn_creature("sect_elder", spot, false)
                {
                    if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(foe) {
                        c.realm = "nascent_soul".to_string();
                        c.stage = 0;
                    }
                    self.world_mut()
                        .entity_mut(foe)
                        .remove::<NeutralAi>()
                        .insert((HostileAi, AuraStance::Unleashed));
                    crate::cultivation::recompute_stats(self.world_mut(), foe);
                }
                let trumps = [
                    "god_slaying_array_plate",
                    "lifespan_blood_curse_talisman",
                    "heavenfall_star_iron",
                ];
                let mut given = 0usize;
                for id in trumps {
                    if self.content().items.contains_key(id)
                        && let Some(ie) = crate::items::spawn_standard_item(self.world_mut(), id)
                        && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
                    {
                        inv.items.push(ie);
                        given += 1;
                    }
                }
                if self.content().items.contains_key("rusted_jian")
                    && let Some(sw) = crate::items::spawn_standard_item(self.world_mut(), "rusted_jian")
                {
                    if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(sw) {
                        inst.grade = "immortal".to_string();
                    }
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(sw);
                        given += 1;
                    }
                }
                "[DEV] Spawned Unleashed Nascent Soul Elder + granted all 4 Weiya-piercing Trump Cards!".to_string()
                    + &format!(" ({given} items)")
            }
            "demo_skills_100" => {
                if let Some(mut ps) = self.world_mut().get_mut::<crate::persona_stats::PersonaStats>(player) {
                    ps.wit = 95;
                }
                let spots = free_nearby_tiles(self, ppos, 2);
                if let Some(&sp) = spots.first() {
                    let _ = crate::furniture::spawn_furniture(self.world_mut(), "stone_training_lock", None, sp, None, false, None);
                }
                if let Some(&sp) = spots.get(1) {
                    let _ = crate::furniture::spawn_furniture(self.world_mut(), "ancestral_altar", None, sp, None, false, None);
                }
                if self.content().items.contains_key("jade_guqin_zither")
                    && let Some(ie) = crate::items::spawn_standard_item(self.world_mut(), "jade_guqin_zither")
                    && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
                {
                    inv.items.push(ie);
                }
                crate::skills::activate_tea_incense_buff(self.world_mut(), player, 120);
                crate::skills::grant_inspiration(self.world_mut(), player, 2500);
                if let Some(mut ls) = self.world_mut().get_mut::<crate::skills::LearnedSkills>(player) {
                    for (sk, lv) in [
                        (crate::skills::SkillId::Weightlifting, 100u16),
                        (crate::skills::SkillId::ShrineFaith, 75),
                        (crate::skills::SkillId::DreamCultivation, 60),
                        (crate::skills::SkillId::GuqinMusic, 50),
                        (crate::skills::SkillId::Pickpocketing, 35),
                        (crate::skills::SkillId::Farming, 25),
                    ] {
                        ls.core.insert(sk, crate::skills::SkillProgress { level: lv, xp: 0, hinted: true });
                    }
                    ls.saint_milestones.insert(crate::skills::SkillId::Weightlifting);
                }
                let pct = crate::skills::skill_xp_multiplier_pct(self.world(), player, crate::skills::SkillId::Weightlifting);
                self.world_mut().resource_mut::<crate::scene_popups::ScenePopupQueue>().push_floating(
                    ppos,
                    "[Saint: Stone-Lock Weightlifting]".to_string(),
                    "persona",
                );
                format!("[DEV] Set 6 Life Skills (Lv.25..100 Dao Saint!), Guqin + Stone Lock + Altar, 2500 Inspiration & {pct}% XP Rate!")
            }
            "spawn_sect_trials" => {
                {
                    let mut pol = self.world_mut().resource_mut::<crate::sect_politics::SectPoliticsState>();
                    pol.enrolled_faction = None;
                    pol.enrolled_name = "Unaligned".to_string();
                    pol.expelled_from.clear();
                }
                if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                    c.karma = -30;
                    c.heart_demon = c.heart_demon.max(50);
                }
                crate::weiya::set_aura_stance(self.world_mut(), player, AuraStance::Concealed);
                self.world_mut().resource_mut::<crate::tianji_scrolls::TianjiState>().mask_active = true;
                if let Some(mut ls) = self.world_mut().get_mut::<crate::skills::LearnedSkills>(player) {
                    ls.core.insert(crate::skills::SkillId::HeartCalm, crate::skills::SkillProgress { level: 8, xp: 0, hinted: true });
                    ls.core.insert(crate::skills::SkillId::BreathStealth, crate::skills::SkillProgress { level: 8, xp: 0, hinted: true });
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.receive_copper_value(100);
                }
                let spots = free_nearby_tiles(self, ppos, 4);
                let mut spawned = 0usize;
                for ((nid, fac), &pos) in [
                    ("sect_elder", "azure_cloud_sect"),
                    ("bandit_chief", "black_wind_bandits"),
                    ("monastic_abbot", "golden_bell_monastery"),
                    ("vagrant_beggar_elder", "beggars_sect"),
                ]
                .iter()
                .zip(spots.iter())
                {
                    if self.content().creatures.contains_key(*nid)
                        && let Ok(ent) = self.spawn_creature(nid, pos, false)
                    {
                        self.world_mut()
                            .entity_mut(ent)
                            .remove::<HostileAi>()
                            .insert((NeutralAi, Faction((*fac).to_string())));
                        spawned += 1;
                    }
                }
                format!("[DEV] Spawned {spawned}/4 Sect Recruiters (Azure, Black Wind, Golden Bell, Gaibang) + Concealed Aura/Mask (Karma -30)!")
            }
            "generate_mythic_atlas" => {
                let reg = self.content().clone();
                let seed = self.seed();
                let (mut grid, mut sites) = crate::worldgen::generate_world_map_sized(
                    seed,
                    "Carp Hollow",
                    crate::world_sim::SiteKind::Village,
                    "willow_ford",
                    "river_village",
                    Some("weeping_jade_caverns".to_string()),
                    &reg,
                    crate::worldgen::ContinentSize::Mythic,
                );
                for s in &mut sites {
                    s.discovered = true;
                }
                let mut facs = self.world().resource::<WorldState>().factions.clone();
                if let Some(az) = facs.get_mut("azure_cloud_sect") {
                    az.power = az.power.max(175);
                }
                if let Some(gb) = facs.get_mut("golden_bell_monastery") {
                    gb.power = gb.power.max(145);
                }
                crate::worldgen::refresh_site_footprints(&mut grid, &mut sites, Some(&facs), crate::worldgen::ContinentSize::Mythic, Some(&reg));
                let exp = grid.initial_explored(&sites);
                let mut cap_span = 1usize;
                let mut max_star = 1u8;
                for s in &sites {
                    if s.kind == crate::world_sim::SiteKind::ImperialCapital {
                        cap_span = s.tile_span();
                    }
                    max_star = max_star.max(s.danger);
                }
                let site_cnt = sites.len();
                let mut ws = self.world_mut().resource_mut::<WorldState>();
                ws.grid = grid;
                ws.sites = sites;
                ws.factions = facs;
                ws.overworld_explored = exp;
                format!("[DEV] Forged Mythic 420x260 Continent ({site_cnt} sites, {cap_span}-tile Capital, up to {max_star}★ Forbidden Grounds)! Open Shift+M Atlas.")
            }
            "warp_capital_overworld" => {
                if self.world_state().grid.width() < 400 {
                    let _ = self.dev_sandbox_action("generate_mythic_atlas", "");
                }
                let (cx, cy, cap_name) = {
                    let ws = self.world_state();
                    let cap = ws
                        .sites
                        .iter()
                        .find(|s| s.kind == crate::world_sim::SiteKind::ImperialCapital)
                        .ok_or("No Imperial Capital found on Overworld.")?;
                    (cap.x, cap.y, cap.name.clone())
                };
                if !self.in_overworld_map() {
                    let _ = self.enter_overworld_with_step(0, 0, false);
                }
                let (ow_w, ow_h) = self.world_state().ow_dims();
                let (tx, ty) = if arg == "border" {
                    (106.clamp(1, ow_w - 2), 98.clamp(1, ow_h - 2))
                } else {
                    (cx.clamp(1, ow_w - 2), (cy + 2).clamp(1, ow_h - 2))
                };
                {
                    let mut ws = self.world_mut().resource_mut::<WorldState>();
                    ws.overworld_pos = Some((tx, ty));
                    ws.in_overworld_map = true;
                }
                if let Some(player) = self.player()
                    && let Some(mut gp) = self.world_mut().get_mut::<GridPos>(player)
                {
                    *gp = GridPos::new(tx, ty);
                }
                self.refresh_vision();
                // Reveal the target compound or multi-province biome border immediately.
                let map_clone = self.tile_map().clone();
                let mut vis = self.world_mut().resource_mut::<crate::systems::PlayerVision>();
                if arg == "border" {
                    for dy in -10..=10 {
                        for dx in -15..=15 {
                            let p = GridPos::new(tx + dx, ty + dy);
                            if map_clone.in_bounds(p) {
                                vis.explored.insert(p);
                                vis.visible.insert(p);
                            }
                        }
                    }
                } else {
                    for dy in -5..=5 {
                        for dx in -5..=6 {
                            let p = GridPos::new(cx + dx, cy + dy);
                            if map_clone.in_bounds(p) {
                                vis.explored.insert(p);
                                vis.visible.insert(p);
                            }
                        }
                    }
                }
                format!("[DEV] Warped beside 3×3 {cap_name} at [{tx},{ty}] on the 420×260 Overworld (step north to South Gate & press > to enter!).")
            }
            "warp_capital_interior" => {
                self.world_mut().resource_mut::<crate::mortal_empire::MortalEmpireState>().city_gate_cleared = true;
                let cap_id = self
                    .world_state()
                    .sites
                    .iter()
                    .find(|s| s.kind == crate::world_sim::SiteKind::ImperialCapital)
                    .map(|s| s.id)
                    .ok_or("No Imperial Capital found on Overworld.")?;
                let res = self.travel_to_site(cap_id)?;
                format!("[DEV] {res}")
            }
            "warp_capital_gate" => {
                {
                    let mut emp = self.world_mut().resource_mut::<crate::mortal_empire::MortalEmpireState>();
                    emp.city_gate_cleared = false;
                    emp.palace_gate_cleared = false;
                }
                if let Some(p) = self.player()
                    && let Some(mut w) = self.world_mut().get_mut::<Wallet>(p)
                {
                    w.copper = w.copper.max(25);
                }
                let cap_id = self
                    .world_state()
                    .sites
                    .iter()
                    .find(|s| s.kind == crate::world_sim::SiteKind::ImperialCapital)
                    .map(|s| s.id)
                    .ok_or("No Imperial Capital found on Overworld.")?;
                if let Some(s) = self.world_mut().resource_mut::<WorldState>().sites.get_mut(cap_id as usize) {
                    s.snapshot = None;
                }
                let _ = self.travel_to_site(cap_id)?;
                "[DEV] Arrived outside the locked South Vermilion Gate of Jade Imperial Capital (+25c) — right-click Warden/Gate for Toll or Reputation dialogue!".to_string()
            }
            "warp_grand_sect" => {
                if self.world_state().grid.width() < 400 {
                    let _ = self.dev_sandbox_action("generate_mythic_atlas", "");
                }
                let sect_id = {
                    let reg = self.content().clone();
                    let mut ws = self.world_mut().resource_mut::<WorldState>();
                    if let Some(az) = ws.factions.get_mut("azure_cloud_sect") {
                        az.power = az.power.max(180);
                    }
                    let mut grid = ws.grid.clone();
                    let mut sites = ws.sites.clone();
                    let facs = ws.factions.clone();
                    crate::worldgen::refresh_site_footprints(&mut grid, &mut sites, Some(&facs), crate::worldgen::ContinentSize::Mythic, Some(&reg));
                    ws.grid = grid;
                    ws.sites = sites;
                    let s = ws
                        .sites
                        .iter_mut()
                        .find(|s| s.biome_id == "azure_cloud_sect" || (s.kind == crate::world_sim::SiteKind::Sect && s.tile_span() >= 4))
                        .ok_or("No Grand Sect found.")?;
                    s.snapshot = None;
                    s.id
                };
                let res = self.travel_to_site(sect_id)?;
                format!("[DEV] Entered 4-tile 5-Peak Grand Sect (168×108): {res}")
            }
            "demo_skill_range" => {
                let player = self.player().ok_or("No active protagonist.")?;
                if let Some(mut techs) = self.world_mut().get_mut::<Techniques>(player) {
                    techs.0.retain(|k| k != "sword_qi");
                    techs.0.insert(0, "sword_qi".to_string());
                } else {
                    self.world_mut().entity_mut(player).insert(Techniques(vec!["sword_qi".to_string()]));
                }
                if let Some(mut qi) = self.world_mut().get_mut::<Qi>(player) {
                    qi.max = qi.max.max(20);
                    qi.current = qi.max;
                }
                let ppos = self.player_pos().unwrap_or(GridPos::new(5, 5));
                let target_spot = self
                    .nearest_free_cell_except(GridPos::new(ppos.x + 3, ppos.y), &[player])
                    .unwrap_or(GridPos::new(ppos.x + 3, ppos.y));
                if let Ok(foe) = self.spawn_creature("jackal_bandit", target_spot, false) {
                    self.world_mut().entity_mut(foe).remove::<NeutralAi>().insert(HostileAi);
                }
                self.refresh_vision();
                "[DEV] Loaded Sword Qi (Range 5) in slot [1] + hostile target 3 tiles east!".to_string()
            }
            "demo_trade_stall" => {
                let player = self.player().ok_or("No active protagonist.")?;
                let ppos = self.player_pos().unwrap_or(GridPos::new(5, 5));
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper = w.copper.max(350);
                }
                // Give player sellable items + 1 locked heirloom item to demonstrate lock safety.
                for item_id in ["blood_ginseng", "blood_ginseng", "spirit_iron_ore", "spirit_iron_ore", "lingzhi", "meat_bun", "meat_bun"] {
                    if let Some(e) = crate::items::spawn_standard_item(self.world_mut(), item_id)
                        && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player)
                    {
                        inv.items.push(e);
                    }
                }
                if let Some(heir) = crate::items::spawn_standard_item(self.world_mut(), "spirit_iron_jian") {
                    if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(heir) {
                        inst.locked = true;
                    }
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(heir);
                    }
                }
                let counter_pos = self
                    .nearest_free_cell_except(GridPos::new(ppos.x + 1, ppos.y), &[player])
                    .unwrap_or(GridPos::new(ppos.x + 1, ppos.y));
                let _ = crate::furniture::spawn_furniture(
                    self.world_mut(),
                    "market_stall_counter",
                    Some("ironwood"),
                    counter_pos,
                    None,
                    false,
                    None,
                );
                let herb_pos = self
                    .nearest_free_cell_except(GridPos::new(ppos.x + 2, ppos.y), &[player])
                    .filter(|p| *p != counter_pos)
                    .unwrap_or(GridPos::new(ppos.x, ppos.y - 1));
                let broker_pos = self
                    .nearest_free_cell_except(GridPos::new(ppos.x, ppos.y + 1), &[player])
                    .filter(|p| *p != counter_pos && *p != herb_pos)
                    .unwrap_or(GridPos::new(ppos.x - 1, ppos.y));
                if let Ok(herb) = self.spawn_creature("herbalist", herb_pos, false) {
                    self.world_mut().entity_mut(herb).insert(DisplayName("Apothecary Lin".to_string()));
                    if let Some(mut w) = self.world_mut().get_mut::<Wallet>(herb) {
                        w.copper = w.copper.max(400);
                    }
                    for item_id in [
                        "minor_healing_pill",
                        "minor_healing_pill",
                        "qi_gathering_pill",
                        "qi_gathering_pill",
                        "meridian_mending_pill",
                        "blood_ginseng",
                        "spirit_iron_jian",
                        "rustic_breathing_manual",
                    ] {
                        if let Some(it) = crate::items::spawn_standard_item(self.world_mut(), item_id)
                            && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(herb)
                        {
                            inv.items.push(it);
                        }
                    }
                }
                if let Ok(broker) = self.spawn_creature("shadow_broker", broker_pos, false) {
                    self.world_mut().entity_mut(broker).insert(DisplayName("Broker Shen".to_string()));
                    if let Some(mut w) = self.world_mut().get_mut::<Wallet>(broker) {
                        w.copper = w.copper.max(600);
                    }
                    for item_id in ["sealing_cage_flag", "trap_array_flag", "earth_fire_essence", "mid_spirit_stone"] {
                        if let Some(it) = crate::items::spawn_standard_item(self.world_mut(), item_id)
                            && let Some(mut inv) = self.world_mut().get_mut::<Inventory>(broker)
                        {
                            inv.items.push(it);
                        }
                    }
                }
                self.refresh_vision();
                "[DEV] Spawned stocked Apothecary Lin behind a Market Stall Counter + Broker Shen (+350c, 7 sellables, 1 [LOCKED] sword).".to_string()
            }
            "demo_dialogue_npc" => {
                let player = self.player().ok_or("No active protagonist.")?;
                let ppos = self.player_pos().unwrap_or(GridPos::new(5, 5));
                let ep = self
                    .nearest_free_cell_except(GridPos::new(ppos.x, ppos.y - 1), &[player])
                    .unwrap_or(GridPos::new(ppos.x + 1, ppos.y));
                let bp = self
                    .nearest_free_cell_except(GridPos::new(ppos.x + 1, ppos.y), &[player])
                    .filter(|p| *p != ep)
                    .unwrap_or(GridPos::new(ppos.x - 1, ppos.y));
                if let Ok(elder) = self.spawn_creature("sect_elder", ep, false) {
                    self.world_mut().entity_mut(elder).insert(DisplayName("Elder Mu Cang".to_string()));
                    crate::social::remember(self.world_mut(), elder, player, "shared morning tea", 26, false);
                }
                if let Ok(beggar) = self.spawn_creature("villager", bp, false) {
                    self.world_mut().entity_mut(beggar).insert(DisplayName("Elder Nine-Knots (Beggar)".to_string()));
                    crate::social::remember(self.world_mut(), beggar, player, "laughed over sour rice wine", 32, false);
                }
                self.refresh_vision();
                "[DEV] Spawned Elder Mu Cang (+26 Warm) & Elder Nine-Knots Beggar (+32 Warm) adjacent for Dialogue Studio.".to_string()
            }
            "spawn_professions_lineup" => {
                let player = self.player().ok_or("No active protagonist.")?;
                let ppos = self.player_pos().unwrap_or(GridPos::new(10, 10));
                let roster: [(&str, &str, &str); 8] = [
                    ("merchant", "Merchant Shen", "emerald_market"),
                    ("herbalist", "Apothecary Su", "emerald_market"),
                    ("blacksmith", "Master Smith Tie", "emerald_market"),
                    ("shadow_broker", "Shadow Broker", "emerald_market"),
                    ("monastic_abbot", "Golden Bell Abbot", "golden_bell_monastery"),
                    ("vagrant_beggar_elder", "Nine-Knot Elder", "beggars_sect"),
                    ("innkeeper", "Innkeeper Zhou", "willow_ford"),
                    ("physician", "Physician Hua", "willow_ford"),
                ];
                let mut spawned = 0usize;
                for (idx, (cid, name, fac)) in roster.iter().enumerate() {
                    let dx = (idx as i32 % 4) * 2 - 3;
                    let dy = if idx < 4 { -2 } else { 2 };
                    let desired = GridPos::new(ppos.x + dx, ppos.y + dy);
                    let spot = self
                        .nearest_free_cell_except(desired, &[player])
                        .unwrap_or(desired);
                    // Ensure walkable open tile around lineup for clean screenshot spacing.
                    if !self.tile_map().is_walkable(spot) {
                        self.world_mut().resource_mut::<crate::grid::TileMap>().set(spot, crate::grid::Tile::Floor);
                    }
                    if self.content().creatures.contains_key(*cid)
                        && let Ok(ent) = self.spawn_creature(cid, spot, false)
                    {
                        self.world_mut()
                            .entity_mut(ent)
                            .remove::<HostileAi>()
                            .insert((DisplayName((*name).to_string()), ProperName, NeutralAi, Faction((*fac).to_string())));
                        spawned += 1;
                    }
                }
                crate::commerce::restock_settlement_merchants(self.world_mut());
                self.refresh_vision();
                format!("[DEV] Spawned {spawned}/8 distinct profession NPCs around you (apparel + overhead badges).")
            }
            "demo_overworld_landmarks" => {
                if !self.world_state().in_overworld_map {
                    let _ = self.enter_overworld();
                }
                let ppos = self.player_pos().unwrap_or(GridPos::new(40, 25));
                let showcase: [(i32, i32, &str, crate::world_sim::SiteKind, &str, u8); 5] = [
                    (-4, -1, "Jade Bazaar Market", crate::world_sim::SiteKind::MarketTown, "emerald_market", 1),
                    (-2, -1, "Golden Bell Monastery", crate::world_sim::SiteKind::Sect, "golden_bell_monastery", 4),
                    (0, -1, "Nine-Knot Beggar Camp", crate::world_sim::SiteKind::Sect, "beggars_sect", 3),
                    (2, -1, "Azure Mist Secret Realm", crate::world_sim::SiteKind::SecretRealm, "wilds", 4),
                    (4, -1, "Abyssal Void Rift (9★)", crate::world_sim::SiteKind::SecretRealm, "wilds", 9),
                ];
                {
                    let mut ws = self.world_mut().resource_mut::<WorldState>();
                    let mut next_id = ws.sites.iter().map(|s| s.id).max().unwrap_or(0).saturating_add(1);
                    for (dx, dy, sname, kind, fac, danger) in showcase {
                        let tx = (ppos.x + dx).clamp(1, ws.grid.width().max(2) - 2);
                        let ty = (ppos.y + dy).clamp(1, ws.grid.height().max(2) - 2);
                        // Clear existing showcase duplicates on the exact cell.
                        ws.sites.retain(|s| !(s.x == tx && s.y == ty));
                        ws.sites.push(crate::world_sim::OverworldSite {
                            id: next_id,
                            name: sname.to_string(),
                            kind,
                            faction: fac.to_string(),
                            biome_id: "willow_ford".to_string(),
                            realm_biome: None,
                            x: tx,
                            y: ty,
                            danger,
                            prosperity: 60,
                            cleared: false,
                            active_event: None,
                            snapshot: None,
                            discovered: true,
                            procedural_tag: None,
                            gate_rung_cleared: 0,
                            footprint: Vec::new(),
                        });
                        next_id = next_id.saturating_add(1);
                    }
                }
                // Reveal a wide window around player on overworld so all 5 landmarks show crisply.
                let (w, h) = (self.tile_map().width(), self.tile_map().height());
                for dy in -6..=6 {
                    for dx in -8..=8 {
                        let gx = (ppos.x + dx).clamp(0, w - 1);
                        let gy = (ppos.y + dy).clamp(0, h - 1);
                        self.world_mut().resource_mut::<crate::systems::PlayerVision>().explored.insert(GridPos::new(gx, gy));
                    }
                }
                self.refresh_vision();
                "[DEV] Placed 5 showcase overworld landmarks (Bazaar, Monastery, Beggar Camp, Secret Realm, 9★ Forbidden Ground).".to_string()
            }
            "demo_sprite_revamp" => {
                let player = self.player().ok_or("No active protagonist.")?;
                let ppos = self.player_pos().unwrap_or(GridPos::new(10, 10));
                // Carve an open 15x11 cobblestone gallery around the player for crisp screenshot inspection.
                {
                    let mut tm = self.world_mut().resource_mut::<crate::grid::TileMap>();
                    for dy in -5..=5 {
                        for dx in -7..=7 {
                            let gp = GridPos::new(ppos.x + dx, ppos.y + dy);
                            if tm.in_bounds(gp) {
                                tm.set(gp, crate::grid::Tile::Floor);
                            }
                        }
                    }
                }
                // Top row (-3): Revamped Mohist bronze_puppet, player_automaton, player_yao_beast, player_sword_spirit, player_jiangshi, elder_spirit_boar, corpse_king
                let showcase_npcs: [(i32, i32, &str, &str); 7] = [
                    (-6, -3, "bronze_puppet", "Mohist Bronze Puppet"),
                    (-4, -3, "playable_automaton", "Sundered Automaton"),
                    (-2, -3, "playable_spirit_beast", "Nine-Tail Yao Fox"),
                    (0, -3, "playable_sword_spirit", "Sword Spirit"),
                    (2, -3, "playable_jiangshi", "Yin Jiangshi"),
                    (4, -3, "elder_spirit_boar", "Spirit Boar Boss"),
                    (6, -3, "corpse_king", "Corpse King Boss"),
                ];
                for (dx, dy, cid, nm) in showcase_npcs {
                    let sp = GridPos::new(ppos.x + dx, ppos.y + dy);
                    if self.content().creatures.contains_key(cid)
                        && let Ok(ent) = self.spawn_creature(cid, sp, false)
                    {
                        self.world_mut().entity_mut(ent).remove::<HostileAi>().insert((
                            DisplayName(nm.to_string()),
                            ProperName,
                            NeutralAi,
                        ));
                    }
                }
                // Left/Right side (-1 / +1): Workstations & New Harvest/Crop Nodes
                for (dx, dy, fid, mat) in [
                    (-6, 0, "smithing_anvil", "iron"),
                    (-4, 0, "alchemy_tripod", "bronze"),
                    (-2, 0, "carved_bed", "ironwood"),
                    (2, 0, "straw_bed", "pine"),
                ] {
                    let _ = crate::furniture::spawn_furniture(
                        self.world_mut(),
                        fid,
                        Some(mat),
                        GridPos::new(ppos.x + dx, ppos.y + dy),
                        None,
                        false,
                        None,
                    );
                }
                crate::furniture::spawn_harvest_node(self.world_mut(), "timber_tree", "ironwood", "raw_timber_log", 3, GridPos::new(ppos.x + 4, ppos.y));
                crate::furniture::spawn_harvest_node(self.world_mut(), "herb_patch", "lingzhi", "lingzhi", 3, GridPos::new(ppos.x + 6, ppos.y));
                crate::furniture::spawn_harvest_node(self.world_mut(), "fishing_spot", "spirit_carp", "spirit_carp", 3, GridPos::new(ppos.x + 6, ppos.y + 2));
                crate::furniture::spawn_harvest_node(self.world_mut(), "ore_vein", "spirit_iron", "spirit_iron_ore", 3, GridPos::new(ppos.x + 4, ppos.y + 2));
                // Bottom row (+3): Dedicated newly-sprited iconic items!
                let item_row = [
                    "cosmos_storage_ring",
                    "herb_satchel",
                    "jade_pill_gourd",
                    "sword_box",
                    "heavy_iron_halberd",
                    "bodhi_prayer_beads",
                    "spirit_carp",
                    "braised_spirit_carp",
                    "ginseng_beast_broth",
                    "blood_ginseng",
                    "frost_lotus",
                    "god_slaying_array_plate",
                ];
                for (idx, iid) in item_row.iter().enumerate() {
                    let ip = GridPos::new(ppos.x - 6 + idx as i32, ppos.y + 3);
                    if self.content().items.contains_key(*iid) {
                        let _ = self.spawn_item(iid, ip);
                    }
                }
                let _ = crate::crafts::plant_crop(self.world_mut(), player, "lingzhi");
                // Move player slightly north so Spirit Crop Sprout is cleanly visible below feet.
                if let Some(mut gp) = self.world_mut().get_mut::<GridPos>(player) {
                    *gp = GridPos::new(ppos.x, ppos.y - 1);
                }
                self.refresh_vision();
                "[DEV] Spawned Sprite Revamp Gallery (Mohist Bronze Puppet, vessels, 72x72 bosses, nodes, workstations & 12 new items).".to_string()
            }
            "refresh_dungeon" => {
                let cur_biome = self.world().resource::<ActiveBiome>().0.clone();
                if let Some(mut ws) = self.world_mut().get_resource_mut::<WorldState>() {
                    for s in &mut ws.sites {
                        if s.biome_id == cur_biome {
                            s.cleared = false;
                            s.snapshot = None;
                        }
                    }
                }
                format!("[DEV] Reset clear flags for {cur_biome} dungeons so boss/floors can refresh.")
            }
            _ => return Err(format!("Unknown dev command: {cmd}")),
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
