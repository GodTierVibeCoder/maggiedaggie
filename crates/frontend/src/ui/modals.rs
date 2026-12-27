use super::*;
use crate::game::Game;

pub fn build_modal(game: &mut Game, kind: PanelKind) -> ModalSnapshot {
    build_modal_with_tab(game, kind, 0)
}

pub fn build_modal_with_tab(game: &mut Game, kind: PanelKind, chronicles_tab: usize) -> ModalSnapshot {
    let roles = game.palette_roles();
    let text = roles.ui_text.0;
    let dim = roles.ui_text_dim.0;
    let highlight = roles.ui_highlight.0;
    let danger = roles.ui_danger.0;

    match kind {
        PanelKind::FamilyTree => {
            let tree = game.sim.family_tree_view();
            let title = format!("{} (Generation {})", tree.clan_name, tree.generation);
            let mut lines = vec![(format!("Clan reputation: {:+}", tree.clan_reputation), highlight)];
            lines.push((String::new(), text));
            lines.push(("Family & Sworn Kin:".to_string(), highlight));
            if tree.members.is_empty() {
                lines.push(("  No spouse, children, or sworn kin yet.".to_string(), dim));
            } else {
                for m in &tree.members {
                    let age = m.age.map_or(String::new(), |a| format!(", {a} yrs"));
                    let state = if !m.alive {
                        "deceased"
                    } else if m.can_succeed {
                        "heir"
                    } else {
                        "living"
                    };
                    let slot = if m.alive { text } else { danger };
                    lines.push((format!("  {} [{}]{age} - {} ({state})", m.name, m.bond, m.stage), slot));
                }
            }
            lines.push((String::new(), text));
            lines.push(("Heirlooms:".to_string(), highlight));
            if tree.heirlooms.is_empty() {
                lines.push(("  (None marked, toggle via inventory item menu.)".to_string(), dim));
            } else {
                for h in &tree.heirlooms {
                    lines.push((format!("  * {h}"), highlight));
                }
            }
            if !tree.ancestors.is_empty() {
                lines.push((String::new(), text));
                lines.push(("Ancestral Hall:".to_string(), highlight));
                for a in &tree.ancestors {
                    lines.push((format!("  {}, {}, age {} ({})", a.name, a.realm, a.age, a.cause), dim));
                }
            }
            ModalSnapshot { title, lines, footer: HELP_MODAL.to_string() }
        }
        PanelKind::Chronicles => {
            let jurisdiction = game.sim.current_jurisdiction_label();
            let ws = game.sim.world_state();
            let discovered_count = ws.sites.iter().filter(|s| s.discovered).count();
            let total_sites = ws.sites.len();
            let tab = chronicles_tab % 5;
            let tab_names = [
                "[1] Live Jianghu & Eras",
                "[2] Historical Figures",
                "[3] Wars & Scars",
                "[4] Fallen Sects",
                "[5] Relics & Manuals",
            ];
            let tabs_bar: String = tab_names
                .iter()
                .enumerate()
                .map(|(i, n)| if i == tab { format!(">>{n}<<") } else { (*n).to_string() })
                .collect::<Vec<_>>()
                .join("  ");
            let title = format!(
                "Legends Encyclopedia & Jianghu, Year {} / Day {} (1-5 / Tab / Esc)",
                ws.history.current_year,
                ws.last_simulated_day + 1
            );
            let mut lines = vec![(tabs_bar, highlight), (String::new(), text)];

            if tab == 0 {
                lines.push((
                    format!(
                        "Regional Minimap (25x13 around @)   Sites: {discovered_count}/{total_sites}   Active Era: {}",
                        ws.history.active_era_name()
                    ),
                    highlight,
                ));
                lines.push((format!("Parcel: {jurisdiction}   Dongfu Estates: {}", ws.dongfu_parcels.len()), dim));
                for row in ws.overworld_viewport_ascii(12, 6) {
                    lines.push((format!("  {row}"), text));
                }
                if !ws.rumors.is_empty() {
                    lines.push((String::new(), text));
                    lines.push(("Teahouse Rumor Mill:".to_string(), highlight));
                    for r in ws.rumors.iter().rev().take(4) {
                        lines.push((format!("  * [Day {}] {}", r.day, r.rendered), text));
                    }
                }
                lines.push((String::new(), text));
                lines.push(("Regional Powers & Wars:".to_string(), highlight));
                for f in ws.factions.values() {
                    let wars = if f.wars.is_empty() {
                        String::new()
                    } else {
                        format!(" [WAR: {}]", f.wars.iter().cloned().collect::<Vec<_>>().join(", "))
                    };
                    let slot = if f.wars.is_empty() { text } else { danger };
                    lines.push((format!("  {}, Power {}, Wealth {}{wars}", f.name, f.power, f.wealth), slot));
                }
                lines.push((String::new(), text));
                for (l, hi) in ws.history.encyclopedia_lines(0) {
                    lines.push((l, if hi { highlight } else { dim }));
                }
                lines.push((String::new(), text));
                lines.push(("Recent Jianghu Chronicles:".to_string(), highlight));
                for c in ws.chronicles.iter().rev().take(10) {
                    lines.push((format!("  [Day {} · {}] {}", c.day, c.category, c.text), dim));
                }
            } else {
                for (l, hi) in ws.history.encyclopedia_lines(tab) {
                    lines.push((l, if hi { highlight } else { text }));
                }
            }
            ModalSnapshot {
                title,
                lines,
                footer: "Keys: 1-5 or Tab/[/] switch Legends categories   |   Esc or F7 to close".to_string(),
            }
        }
        PanelKind::NemesisBoard => {
            let board = game.sim.nemesis_board().clone();
            let reg = game.sim.content().clone();
            let title = "Hierarchy Board, Nemeses of the Jianghu (F8 / Esc to close)".to_string();
            let hunting = board.records.iter().filter(|r| r.is_active() && r.knows_player && r.grudge >= 20).count();
            let mut lines = vec![
                (
                    format!("Rivals hunting you: {hunting}    Trophies held against you: {}", board.records.iter().map(|r| r.trophies.len()).sum::<usize>()),
                    if hunting > 0 { danger } else { highlight },
                ),
                ("Probe a nemesis (Divine Sense) to learn every strength & weakness. Beat one below 1/4 health, then".to_string(), dim),
                ("stand beside them and right-click: Combat ▸ Subjugate / Humiliate / Show mercy.".to_string(), dim),
            ];
            if board.records.is_empty() {
                lines.push((String::new(), text));
                lines.push(("No one in the Jianghu has marked you yet. Survive long enough and they will.".to_string(), dim));
            }
            let mut last_faction = String::new();
            for r in board.ranked() {
                if r.faction != last_faction {
                    last_faction = r.faction.clone();
                    let fname = reg.factions.get(&r.faction).map_or_else(|| r.faction.replace('_', " "), |f| f.name.clone());
                    lines.push((String::new(), text));
                    lines.push((format!("== {fname} =="), highlight));
                }
                let bar_len = (r.grudge.clamp(0, 100) / 10) as usize;
                let grudge = format!("{}{}", "#".repeat(bar_len), ".".repeat(10 - bar_len));
                let slot = match r.status {
                    sim_core::nemesis::NemesisStatus::Active if r.knows_player && r.grudge >= 20 => danger,
                    sim_core::nemesis::NemesisStatus::Active => text,
                    sim_core::nemesis::NemesisStatus::Turned | sim_core::nemesis::NemesisStatus::Reconciled => highlight,
                    _ => dim,
                };
                lines.push((format!("  {}, Lv {}  Grudge [{grudge}]  ({})", r.title(), r.level, r.status_label()), slot));
                let mut strengths: Vec<String> = Vec::new();
                let mut weaknesses: Vec<String> = Vec::new();
                for t in r.known_traits() {
                    let entry = format!("{} ({})", t.label(), t.description());
                    if t.is_strength() {
                        strengths.push(entry);
                    } else {
                        weaknesses.push(entry);
                    }
                }
                let hidden = r.hidden_traits();
                let unknown = if hidden > 0 { format!("  + {hidden} unknown") } else { String::new() };
                let fmt = |v: &[String]| if v.is_empty() { "?".to_string() } else { v.join(", ") };
                lines.push((format!("      Strengths: {}  |  Weaknesses: {}{unknown}", fmt(&strengths), fmt(&weaknesses)), dim));
                if r.revealed > 0
                    && let Some(adapted) = &r.adapted_element
                {
                    lines.push((format!("      Adapted: resists {adapted} arts (-50% damage)"), danger));
                }
                if let Some(bro_id) = r.blood_brother
                    && let Some(bro) = board.get(bro_id)
                {
                    lines.push((format!("      Blood Brother: {}", bro.name), highlight));
                }
                if !r.scars.is_empty() {
                    lines.push((format!("      Scars: {}", r.scars.join("; ")), dim));
                }
                for t in &r.trophies {
                    lines.push((format!("      Carries YOUR {}", t.name.clone().unwrap_or_else(|| "treasure".to_string())), danger));
                }
                if let Some(h) = r.history.last() {
                    lines.push((format!("      [Day {}] {}", h.day, h.text), dim));
                }
            }
            ModalSnapshot { title, lines, footer: HELP_MODAL.to_string() }
        }
        PanelKind::SectOverview => {
            let ov = game.sim.sect_overview();
            let pol = game.sim.sect_politics().clone();
            let title = if ov.state.founded {
                format!("{}, Sect Hall & Politics (F6 / Esc to close)", ov.state.name)
            } else if pol.enrolled_faction.is_some() {
                format!("{}, Sect Membership & Peak Politics (F6 / Esc)", pol.enrolled_name)
            } else {
                format!("Sect Hall ({}), press F6", pol.enrolled_name)
            };
            let mut lines = vec![
                (
                    format!(
                        "Membership Rank: {} ({} Merit)   Peak: {}   Pavilion Clearance: Floor {}/5",
                        pol.rank.label(),
                        pol.merit,
                        pol.peak.label(),
                        pol.rank.pavilion_clearance()
                    ),
                    highlight,
                ),
                (
                    format!(
                        "Doctrine: {}   Patriarch: {}{}",
                        pol.doctrine.label(),
                        pol.patriarch_name,
                        if pol.patriarch_weakened { " [WEAKENED]" } else { "" }
                    ),
                    if pol.patriarch_weakened { danger } else { text },
                ),
                (
                    format!(
                        "Colony Mode: {}   Prestige: {}   War: {}",
                        if ov.in_cursor_mode { "Commander Cursor" } else { "Embodied Patriarch" },
                        ov.state.prestige,
                        if ov.state.war_active { "UNDER SIEGE" } else { "Peace" }
                    ),
                    if ov.state.war_active { danger } else { highlight },
                ),
                (
                    format!(
                        "Stockpiles: Stones {} | Herbs {} | Pills {} | Ore {} | Talismans {} | Array {}%",
                        ov.state.spirit_stones,
                        ov.state.herb_stock,
                        ov.state.pill_stock,
                        ov.state.ore_stock,
                        ov.state.talisman_stock,
                        ov.state.array_integrity
                    ),
                    text,
                ),
                (String::new(), text),
                ("Six Peaks & Halls (Spirit-Vein Budget / Influence / Favor):".to_string(), highlight),
            ];
            for ps in &pol.peaks {
                lines.push((
                    format!(
                        "  {} ({}), Vein {}%  |  Influence {}  |  Your Favor {:+}",
                        ps.peak.label(),
                        ps.master_name,
                        ps.spirit_vein_share,
                        ps.influence,
                        ps.player_favor
                    ),
                    if ps.peak == pol.peak { highlight } else { text },
                ));
            }
            lines.push((String::new(), text));
            lines.push(("Facilities Designated:".to_string(), highlight));
            if ov.facility_counts.is_empty() {
                lines.push(("  (None yet, right-click a tile or press Enter in Look mode.)".to_string(), dim));
            } else {
                for (fname, cnt) in &ov.facility_counts {
                    lines.push((format!("  {fname}: {cnt}"), text));
                }
            }
            lines.push((String::new(), text));
            lines.push(("Sect Disciples & Elders:".to_string(), highlight));
            for d in &ov.disciples {
                let slot = if d.loyalty < 30 { danger } else { text };
                lines.push((
                    format!(
                        "  {} [{}], Job: {}, Loyalty {}, Realm {}, HP {}/{}",
                        d.name,
                        d.rank,
                        d.job.label(),
                        d.loyalty,
                        d.realm,
                        d.hp.0,
                        d.hp.1
                    ),
                    slot,
                ));
            }
            ModalSnapshot { title, lines, footer: HELP_MODAL.to_string() }
        }
        PanelKind::HeavenlyCourt => {
            let ov = game.sim.immortal_overview();
            let title = format!("Heavenly Court & Planes, {} (] / Esc to close)", ov.current_world_name);
            let mut lines = vec![
                (
                    format!(
                        "Ascended: {} | Plane Time Ratio: {}x Mortal | Qi Density: {}% | Mortal Years Elapsed: {}",
                        if ov.ascended { "Yes" } else { "Not Yet" },
                        ov.time_ratio,
                        ov.qi_density_percent,
                        ov.mortal_years_elapsed
                    ),
                    highlight,
                ),
                (
                    format!(
                        "Office: {} | Merit: {} | Faction: {} | Purge Heat: {}%{}",
                        ov.office_label,
                        ov.merit,
                        ov.faction_label,
                        ov.purge_heat,
                        if ov.celestial_war_active { " [CELESTIAL WAR]" } else { "" }
                    ),
                    if ov.purge_heat >= 60 || ov.celestial_war_active { danger } else { text },
                ),
                (
                    format!(
                        "Corruption Evidence: {}% | Censorate Audit: {} | Altar Drops: {} | Rigged Wards: {}",
                        ov.corruption_evidence,
                        if ov.pending_audit { "SUMMONS OPEN!" } else { "Clear" },
                        ov.smuggled_altar_blessings,
                        ov.tribulation_blessings
                    ),
                    if ov.pending_audit || ov.corruption_evidence >= 50 { danger } else { dim },
                ),
            ];
            if let Some(p) = &ov.patron {
                lines.push((format!("  Patron: {p}"), highlight));
            }
            if let Some(ed) = &ov.active_edict {
                lines.push((format!("  Active Edict: {ed}"), dim));
            }
            lines.push((String::new(), text));
            lines.push(("Cosmological Worlds:".to_string(), highlight));
            for (_, name, ratio, qi) in &ov.available_worlds {
                lines.push((format!("  {name}, Time {ratio}x, Qi Density {qi}%"), text));
            }
            lines.push((String::new(), text));
            lines.push(("Court Ministries & Offices:".to_string(), highlight));
            for (_, name, ministry, rank, merit_req, held) in &ov.offices {
                let mark = if *held { " [YOUR POST]" } else { "" };
                lines.push((format!("  Rank {rank}: {name} ({ministry}, {merit_req} merit){mark}"), if *held { highlight } else { dim }));
            }
            lines.push((String::new(), text));
            lines.push(("Ascended Mortal Descendants & Kin:".to_string(), highlight));
            if ov.ascended_kin.is_empty() {
                lines.push(("  (None ascended from the Mortal Jianghu since your departure yet.)".to_string(), dim));
            } else {
                for k in ov.ascended_kin.iter().rev().take(8) {
                    lines.push((format!("  {} ({}, former {})", k.name, k.relation, k.origin_faction), text));
                }
            }
            ModalSnapshot { title, lines, footer: HELP_MODAL.to_string() }
        }
        PanelKind::ModReport => {
            let r = &game.mod_report;
            let title = format!(
                "Mod Load & Validation Report ({} loaded, {} error(s)) ([ / Esc to close)",
                r.loaded_mods.len(),
                r.errors.len()
            );
            let mut lines = vec![("Loaded Mods (in dependency order):".to_string(), highlight)];
            for m in &r.loaded_mods {
                let deps = if m.dependencies.is_empty() {
                    String::new()
                } else {
                    format!(" [requires: {}]", m.dependencies.join(", "))
                };
                let desc = if m.description.is_empty() { String::new() } else { format!(", {}", m.description) };
                lines.push((format!("  {} v{} ({}){deps}{desc}", m.name, m.version, m.id), text));
            }
            if !r.quarantined_mods.is_empty() {
                lines.push((String::new(), text));
                lines.push((format!("Quarantined Mods: {}", r.quarantined_mods.join(", ")), danger));
            }
            lines.push((String::new(), text));
            lines.push(("Validation Errors:".to_string(), if r.errors.is_empty() { highlight } else { danger }));
            if r.errors.is_empty() {
                lines.push(("  All mod files passed validation with 0 errors.".to_string(), text));
            } else {
                for e in &r.errors {
                    lines.push((format!("  {e}"), danger));
                }
            }
            if !r.overrides.is_empty() {
                lines.push((String::new(), text));
                lines.push(("Definition Overrides:".to_string(), highlight));
                for o in r.overrides.iter().take(12) {
                    lines.push((format!("  {o}"), dim));
                }
            }
            ModalSnapshot { title, lines, footer: HELP_MODAL.to_string() }
        }
        PanelKind::Controls => build_controls_modal(highlight, text, dim),
        PanelKind::WorldAtlas => {
            let ws = game.sim.world_state();
            let (ow, oh) = (ws.grid.width(), ws.grid.height());
            let pos = ws.player_overworld_pos();
            let prov = ws.grid.province_at(pos.0, pos.1);
            let terrain = ws.grid.get(pos.0, pos.1);
            let has_skiff = game.sim.player_has_skiff();
            let has_mount = game.sim.player_has_mount();
            let title = format!("Continental World Atlas, {}x{} (Shift+M / Esc to close)", ow, oh);
            let mut lines = vec![
                (format!("Position: [{},{}]   Province: {}   Terrain: {}", pos.0, pos.1, prov.name(), terrain.label()), highlight),
                (format!(
                    "Travel Aids: Skiff={}   Mount={}   Sword-Flight={}",
                    if has_skiff { "Yes" } else { "No" },
                    if has_mount { "Yes (-45% delay)" } else { "No" },
                    if ws.sword_flight { "Active" } else { "Off" }
                ), text),
                (String::new(), text),
                ("Regional Overview around @:".to_string(), highlight),
            ];
            for row in ws.overworld_viewport_ascii(24, 9) {
                lines.push((format!("  {row}"), text));
            }
            lines.push((String::new(), text));
            lines.push(("Discovered Provincial Teleport Arrays:".to_string(), highlight));
            let arrays: Vec<_> = ws.sites.iter().filter(|s| s.discovered && s.procedural_tag.as_deref() == Some("provincial_teleport_array")).collect();
            if arrays.is_empty() {
                lines.push(("  (Explore all 6 macro-provinces to attune ancient teleport arrays.)".to_string(), dim));
            } else {
                for s in arrays {
                    lines.push((format!("  * {} [{},{}] ({})", s.name, s.x, s.y, ws.grid.province_at(s.x, s.y).name()), text));
                }
            }
            ModalSnapshot { title, lines, footer: HELP_MODAL.to_string() }
        }
        PanelKind::QuestLog => {
            let qlog = game.sim.quest_log();
            let pol = game.sim.sect_politics();
            let title = format!("Jianghu Quest Log & Reputation Tiers, {} (Shift+J / Esc)", pol.enrolled_name);
            let mut lines = Vec::new();
            let saga_lines = sim_core::main_saga::saga_summary_lines(game.sim.world());
            for (si, sl) in saga_lines.into_iter().enumerate() {
                lines.push((sl, if si == 0 { highlight } else { text }));
            }
            if !lines.is_empty() {
                lines.push((String::new(), text));
            }
            lines.push(("Reputation Privilege Tiers across Jianghu Factions:".to_string(), highlight));
            for f in game.sim.world_state().factions.values() {
                let sc = game.sim.world().resource::<sim_core::social::Reputation>().get(&f.id);
                let tier = sim_core::quests::ReputationTier::from_score(sc);
                let slot = if sc <= -15 { danger } else if sc >= 20 { highlight } else { text };
                lines.push((format!("  {}, Standing {:+} [{}]", f.name, sc, tier.label()), slot));
            }
            lines.push((String::new(), text));
            lines.push(("Four-Stream Commissions & Vows:".to_string(), highlight));
            for (idx, q) in qlog.quests.iter().enumerate() {
                let st_lbl = match q.status {
                    sim_core::quests::QuestStatus::Available => "Available",
                    sim_core::quests::QuestStatus::Active => "Active",
                    sim_core::quests::QuestStatus::Completed => "READY TO CLAIM",
                    sim_core::quests::QuestStatus::Claimed => "Completed",
                };
                let slot = if q.status == sim_core::quests::QuestStatus::Completed { highlight } else { text };
                let hotkey = if idx < 9 { format!("[{}] ", idx + 1) } else { String::new() };
                lines.push((
                    format!(
                        "  {hotkey}[{}] {} ({}/{}), {} [Reward: {}c + {}S + {} Merit +{} Rep]",
                        q.stream.label(),
                        q.title,
                        q.progress,
                        q.target_count,
                        st_lbl,
                        q.reward_copper,
                        q.reward_stones,
                        q.reward_merit,
                        q.reward_rep
                    ),
                    slot,
                ));
                lines.push((format!("      {}", q.description), dim));
            }
            ModalSnapshot { title, lines, footer: HELP_MODAL.to_string() }
        }
        PanelKind::ImperialCourt => {
            let emp = game.sim.mortal_empire();
            let crown_lbl = if emp.player_is_emperor { "PLAYER EMPIRE" } else { "Imperial Regency" };
            let title = format!("Jade Imperial Capital, {} [{crown_lbl}] (Shift+I / Esc)", emp.dynasty_name);
            let dq_slot = if emp.dragon_qi >= 65 { highlight } else if emp.dragon_qi >= 35 { text } else { danger };
            let mut lines = vec![
                (format!("Reigning Sovereign : {}   |   Dragon-Qi (Longqi): {}%", emp.emperor_name, emp.dragon_qi), dq_slot),
                (format!("Civil Career Track : {}   |   Merit: {}", emp.civil_rank.label(), emp.imperial_merit), text),
                (
                    format!(
                        "Military Track     : {}   |   War-Formation: {}",
                        emp.military_rank.label(),
                        if emp.war_formation_active { "ENGAGED" } else { "Standby" }
                    ),
                    text,
                ),
                (
                    format!(
                        "State Preceptor    : {}   |   Throne Status: {}",
                        if emp.is_state_preceptor { "Yes (Guoshi, Longqi Exempt)" } else { "No" },
                        if emp.player_is_emperor { "Dragon Throne Held" } else { "Vassal / Challenger" }
                    ),
                    highlight,
                ),
                (
                    format!(
                        "Court Factions     : Eunuchs {}%  |  Consort Clans {}%  |  Rebellion Unrest {}%",
                        emp.eunuch_influence, emp.consort_influence, emp.rebellion_unrest
                    ),
                    if emp.rebellion_unrest >= 50 { danger } else { dim },
                ),
                (String::new(), text),
                ("Rival Imperial Princes Vying for Succession:".to_string(), highlight),
            ];
            for p in &emp.princes {
                let tag = if p.backed_by_player { " [BACKED]" } else { "" };
                lines.push((
                    format!("  * {} ({}), Influence {}%{}", p.name, p.clique, p.influence, tag),
                    if p.backed_by_player { highlight } else { text },
                ));
            }
            lines.push((String::new(), text));
            lines.push(("Palace Actions:".to_string(), highlight));
            lines.push(("  [1] Sit Imperial Civil Exam (Promote Scholarly -> Chancellor)".to_string(), text));
            lines.push(("  [2] Drill / Enlist Military (Border Soldier -> Enfeoffed Duke)".to_string(), text));
            lines.push(("  [3] Engage/Furl Army War-Formation   [4] Dragon-Guard Police Rogues".to_string(), text));
            lines.push(("  [5] Back Crown Prince Coalition      [6] Curb Eunuchs & Consort Clans".to_string(), text));
            lines.push(("  [7] Claim State Preceptor (Guoshi)   [8] Crush Warlord Rebellions".to_string(), text));
            lines.push(("  [9] Usurp the Mortal Dragon Throne & Found Dynasty".to_string(), highlight));
            if let Some(latest) = emp.edicts_log.last() {
                lines.push((String::new(), text));
                lines.push((format!("Latest Edict: {latest}"), dim));
            }
            ModalSnapshot { title, lines, footer: HELP_MODAL.to_string() }
        }
        PanelKind::AscensionPaths => {
            let ap = game.sim.ascension_paths();
            let sp = game.sim.player_species();
            let req = ap.tixiu.realm.required_crucible();
            let title = format!("Rootless Ti Xiu, Pure Soul Sovereign & Xinmo Mind-Sea [{}] (Shift+B / Esc)", sp.label());
            let lines = vec![
                ("1. Rootless Body-Tempering Ascension (Ti Xiu, works with 0 Spirit Root):".to_string(), highlight),
                (
                    format!(
                        "  Body Realm: {}   |   Crucible Progress: {}/{}",
                        ap.tixiu.realm.label(),
                        ap.tixiu.crucible_progress,
                        req
                    ),
                    text,
                ),
                (
                    format!(
                        "  Blood-Vitality: {}/{}   |   500 kg Black-Iron Shackles: {}   |   Burst Turns: {}",
                        ap.tixiu.blood_vitality,
                        ap.tixiu.max_blood_vitality,
                        if ap.tixiu.shackles_worn { "WORN (-20 spd, +3/hit)" } else { "Unlatched" },
                        ap.tixiu.unlatched_burst_turns
                    ),
                    text,
                ),
                (String::new(), text),
                ("2. Pure Soul / Divine-Sense Sovereign:".to_string(), highlight),
                (
                    format!(
                        "  Soul Tier: {}/6   |   Soul-Force: {}/{}   |   Telekinetic Blades: {}",
                        ap.soul.soul_tier, ap.soul.soul_force, ap.soul.max_soul_force, ap.soul.telekinetic_blades
                    ),
                    text,
                ),
                (
                    format!(
                        "  Astral Night-Projection: {}t   |   Illusion Domain: {}t",
                        ap.soul.astral_projection_turns, ap.soul.illusion_domain_turns
                    ),
                    dim,
                ),
                (String::new(), text),
                ("3. Playable Heart Demon (Xinmo) & Mind-Sea Arena:".to_string(), highlight),
                (
                    format!(
                        "  Host: {} ({})   |   Obsession {}%   |   Erosion {}%",
                        ap.xinmo.host_name, ap.xinmo.host_realm, ap.xinmo.host_obsession, ap.xinmo.erosion
                    ),
                    if ap.xinmo.in_mind_sea { danger } else { text },
                ),
                (
                    format!(
                        "  Vessel Seized: {}   |   Social Masquerade: {}%   |   Demon-Seeds: {}/5",
                        if ap.xinmo.seized_body { "YES" } else { "Inside Mind-Sea" },
                        ap.xinmo.masquerade,
                        ap.xinmo.demon_seeds
                    ),
                    text,
                ),
                (String::new(), text),
                ("Path Actions:".to_string(), highlight),
                ("  [1] Beast-Meat Feast (+Blood-Vitality)   [2] Boiling Yao-Blood Bath (+36 Crucible)".to_string(), text),
                ("  [3] Toggle 500 kg Black-Iron Shackles    [4] Lava Crucible Bone-Tempering".to_string(), text),
                ("  [5] Body-Tempering Breakthrough (1..9)   [6] Punch Ascension Sky-Thunder (Saint+)".to_string(), highlight),
                ("  [7] Refine Pure Soul + Telekinetic Array [8] Whisper Host Flaw / Enter Mind-Sea Arena".to_string(), text),
                ("  [9] Conquer or Exit Mind-Sea Arena & Purge / Seize Vessel".to_string(), highlight),
            ];
            ModalSnapshot { title, lines, footer: HELP_MODAL.to_string() }
        }
        PanelKind::TianjiScrolls => {
            use sim_core::tianji_scrolls::RankingBoard;
            let tj = game.sim.tianji();
            let epithet = tj.player_epithet.as_deref().unwrap_or("Unheralded Wanderer");
            let mask_str = if tj.mask_active {
                format!("MASKED ({} · \"{}\")", tj.masked_alias, tj.masked_epithet)
            } else {
                "Open Identity".to_string()
            };
            let title = format!("Tianji Pavilion Continental Scrolls, \"{epithet}\" (Shift+L / Esc)");
            let mut lines = vec![
                (
                    format!(
                        "Active Persona: {mask_str}   |   Bounty: {}c (True: {}c / Masked: {}c)",
                        tj.active_bounty(),
                        tj.unmasked_bounty,
                        tj.masked_bounty
                    ),
                    if tj.active_bounty() > 0 { danger } else { highlight },
                ),
                (
                    format!(
                        "Street Fame: {}   |   Bandits Cower: {}   |   Face Discount: {}%   |   Tournaments Won: {}",
                        tj.street_fame,
                        if tj.bandits_cower { "Yes" } else { "No" },
                        tj.merchant_face_discount_pct,
                        tj.tournaments_won
                    ),
                    text,
                ),
            ];
            for board in RankingBoard::ALL {
                lines.push((String::new(), text));
                lines.push((format!("{}:", board.label()), highlight));
                for e in tj.board_entries(board) {
                    let stat_tag = if e.eliminated { " [FALLEN]" } else { "" };
                    let ptag = if e.is_player { " <YOU>" } else { "" };
                    lines.push((
                        format!(
                            "  #{} {}, {} ({}, {} · Power {}){stat_tag}{ptag}",
                            e.rank,
                            e.display_name(),
                            e.display_title(),
                            e.realm_or_grade,
                            e.faction,
                            e.power_score
                        ),
                        if e.is_player { highlight } else if e.revealed { text } else { dim },
                    ));
                }
            }
            lines.push((String::new(), text));
            lines.push(("Scroll Actions:".to_string(), highlight));
            lines.push(("  [1] Buy Tianji Booklet (12c -> Reveal 4 ???)   [2] Inspect Notice Boards".to_string(), text));
            lines.push(("  [3] Toggle Thousand-Faces Dual Mask           [4] Proclaim Witnessed Epithet".to_string(), text));
            lines.push(("  [5] Plant False Relic Rumor (20c -> Coalition)  [6] Shadow Pavilion Contract (35c)".to_string(), text));
            lines.push(("  [7] Launch Righteous Crusade Coalition          [8] Challenge Ranked Tianjiao".to_string(), text));
            lines.push(("  [9] Enter Continental Heavenly Pride Grand Tournament".to_string(), highlight));
            ModalSnapshot { title, lines, footer: HELP_MODAL.to_string() }
        }
        PanelKind::FactionDiplomacy => {
            let dip = game.sim.diplomacy();
            let array_pwr = sim_core::faction_wars::player_defense_array_power(game.sim.world());
            let title = "Jianghu Faction Wars, Diplomacy, Caravans & Mountain-Gate Sieges (Shift+W / Esc)".to_string();
            let mut lines = vec![
                (
                    format!(
                        "Campaign Tally: Captured {}   |   Rebuilt {}   |   Sieges Won {}   |   Array Defense Power: {}",
                        dip.sites_captured, dip.sites_rebuilt, dip.sieges_won, array_pwr
                    ),
                    highlight,
                ),
                (String::new(), text),
                ("Active Treaties & Territorial Wars:".to_string(), highlight),
            ];
            for p in &dip.pacts {
                let slot = match p.kind {
                    sim_core::faction_wars::TreatyKind::War | sim_core::faction_wars::TreatyKind::Hostile => danger,
                    sim_core::faction_wars::TreatyKind::Alliance | sim_core::faction_wars::TreatyKind::MarriageTreaty => highlight,
                    _ => text,
                };
                lines.push((
                    format!(
                        "  {} <-> {} : {} (Tribute {}S/yr, Exp Day {})",
                        p.faction_a, p.faction_b, p.kind.label(), p.tribute_stones, p.expiry_day
                    ),
                    slot,
                ));
            }
            lines.push((String::new(), text));
            lines.push(("Overland Supply Caravans:".to_string(), highlight));
            for c in &dip.caravans {
                let st = if c.intercepted {
                    "RAIDED"
                } else if c.arrived {
                    "ARRIVED"
                } else if c.escorted {
                    "ESCORTED"
                } else {
                    "EN ROUTE"
                };
                lines.push((
                    format!(
                        "  #{} {} [{} · {}d left] ({}c + {}S)",
                        c.id, c.route_label, st, c.days_left, c.cargo_copper, c.cargo_stones
                    ),
                    if c.intercepted { dim } else { text },
                ));
            }
            if let Some(s) = &dip.active_siege {
                lines.push((String::new(), text));
                lines.push((
                    format!(
                        "ACTIVE MOUNTAIN-GATE SIEGE: {} ({} Wave {}/{} · Enemy Str {} vs Arrays {})",
                        s.site_name,
                        if s.defending { "Defending" } else { "Assaulting" },
                        s.wave,
                        s.max_waves,
                        s.enemy_strength,
                        s.defense_arrays_power
                    ),
                    danger,
                ));
            }
            lines.push((String::new(), text));
            lines.push(("War & Diplomacy Actions:".to_string(), highlight));
            lines.push(("  [1] Sign Formal Alliance (Azure Cloud)   [2] Sign Non-Aggression Pact".to_string(), text));
            lines.push(("  [3] Broker Marriage Treaty Alliance      [4] Collect Territory Tax & Tribute".to_string(), text));
            lines.push(("  [5] Declare War & Post Bounty            [6] Escort / Dispatch Supply Caravan".to_string(), text));
            lines.push(("  [7] Intercept Rival Supply Caravan       [8] Capture Frontier Site / Rebuild".to_string(), text));
            lines.push(("  [9] Launch or Advance Mountain-Gate Siege Wave (with Arrays!)".to_string(), highlight));
            ModalSnapshot { title, lines, footer: HELP_MODAL.to_string() }
        }
        PanelKind::AlchemyNatal => {
            let player_e = game.sim.player().unwrap_or(sim_core::Entity::PLACEHOLDER);
            let (fdmg, farm) = sim_core::natal_alchemy::natal_fabao_combat_bonus(game.sim.world(), player_e);
            let na = game.sim.natal_alchemy();
            let title = "Emergent Alchemy, Natal Treasure (Benming Fabao), Puppets & Gu Jars (Shift+N / Esc)".to_string();
            let mut lines = vec![
                (
                    format!(
                        "Natal Fabao: {} (Tier {}/9, Nourish {})   |   Spirit: {} (Loyalty {}%)",
                        na.natal.bound_name, na.natal.evolution_tier, na.natal.dantian_nourishment, na.natal.spirit_name, na.natal.spirit_loyalty
                    ),
                    if na.natal.shattered || na.natal.rogue_masterless { danger } else { highlight },
                ),
                (
                    format!(
                        "Combat Aura: +{fdmg} Dmg / +{farm} Armor   |   Phantom Avatar: {}   |   Gu King Rank: {}/5",
                        if na.natal.phantom_avatar_active { "MANIFESTED" } else { "Dormant" },
                        na.gu_rank
                    ),
                    text,
                ),
                (
                    format!(
                        "Buried Aged Wines: {}   |   Banquets Hosted: {}   |   Calligraphy Harmony: +{}%   |   Explosions: {}",
                        na.buried_wines, na.banquets_hosted, na.calligraphy_harmony_pct, na.cauldron_explosions
                    ),
                    dim,
                ),
                (String::new(), text),
                ("Memory-Keeping Corpse Puppets:".to_string(), highlight),
            ];
            if na.puppets.is_empty() {
                lines.push(("  (None refined yet, bind slain Nemeses' lifetime techniques & memories!)".to_string(), dim));
            } else {
                for p in &na.puppets {
                    lines.push((format!("  * {} [Art: {}], \"{}\"", p.original_name, p.retained_technique, p.haunting_memory), text));
                }
            }
            lines.push((String::new(), text));
            lines.push(("Workshop Actions:".to_string(), highlight));
            lines.push(("  [1] Emergent Cauldron (Fierce Fire)   [2] Cauldron Overdrive (Explosion Risk!)".to_string(), text));
            lines.push(("  [3] Quench Gear in Yao Blood          [4] Forge / Nurture Natal Benming Fabao".to_string(), highlight));
            lines.push(("  [5] Project / Tame Artifact Spirit    [6] Refine Memory-Keeping Corpse Puppet".to_string(), text));
            lines.push(("  [7] Cultivate Hundred-Venom Gu Jar    [8] Yao Hotpot + Aged Spirit-Wine & Banquet".to_string(), text));
            lines.push(("  [9] Play Clear-Mind Frost-Jade Guqin & Feng Shui Calligraphy".to_string(), highlight));
            ModalSnapshot { title, lines, footer: HELP_MODAL.to_string() }
        }
        PanelKind::PhysicianArts => {
            let mm = game.sim.martial_medicine();
            let title = "Five-Phase Chemistry, Dianxue Acupoints, Medicine & Bloodline Arts (Shift+P / Esc)".to_string();
            let mut lines = vec![
                (
                    format!(
                        "Bloodline Purity: {}%   |   Atavism: {}   |   Dual-Physique: {}   |   Combo Chain: {}/3",
                        mm.bloodline_purity_pct,
                        if mm.atavism_awakened { "AWAKENED" } else { "Dormant" },
                        if mm.dual_physique_bred { "Sealed" } else { "Single" },
                        mm.combo_chain
                    ),
                    highlight,
                ),
                (
                    format!(
                        "Physician Cures: {}   |   Covert Flaws: {}   |   Spirit-Ice Hibernated: {} yrs",
                        mm.diagnoses_cured, mm.covert_flaws_planted, mm.entombed_years_total
                    ),
                    text,
                ),
                (String::new(), text),
                ("Sealed Acupoints & 30-Day Antidote-Leash Servants:".to_string(), highlight),
            ];
            if mm.sealed_acupoints.is_empty() && mm.leashed_servants.is_empty() {
                lines.push(("  (No acupoints sealed or Three-Corpse Brain Pill leashes administered yet.)".to_string(), dim));
            } else {
                for ap in &mm.sealed_acupoints {
                    lines.push((format!("  * Acupoint Sealed: {}", ap.label()), text));
                }
                for s in &mm.leashed_servants {
                    lines.push((format!("  * Leashed Servant: {} ({} days until antidote expiry)", s.victim_name, s.days_remaining), danger));
                }
            }
            lines.push((String::new(), text));
            lines.push(("Combat, Chemistry & Medical Arts:".to_string(), highlight));
            lines.push(("  [1] Arc Conductive Lightning Over Water   [2] Steam Fog / Spirit-Ice & Wine Blast".to_string(), text));
            lines.push(("  [3] Shatter Cavern Pillar / Midnight Raise  [4] Wuxia Dianxue Acupoint Strike".to_string(), text));
            lines.push(("  [5] Delayed Internal Rupture Trigger        [6] Administer 30-Day Three-Corpse Leash".to_string(), text));
            lines.push(("  [7] Physician Silver-Needle Cure (+Rep)     [8] Multi-Hit Combo / Bloodline Secret Art".to_string(), highlight));
            lines.push(("  [9] Temper Bloodline Purity & Ancient Spirit-Ice Self-Entombment".to_string(), highlight));
            ModalSnapshot { title, lines, footer: HELP_MODAL.to_string() }
        }
        PanelKind::EcologyDivination => {
            let eco = game.sim.ecology();
            let title = "Beast Ecology, Yao-King Tides, Mounts, Heavenly Flames, Mijing & Hexagram Divination (Shift+E / Esc)".to_string();
            let fam_lbl = eco
                .mount_familiar
                .as_ref()
                .map_or_else(|| "None Bonded".to_string(), |f| format!("{} (Stage {}/3, +{})", f.name, f.stage, f.combat_bonus));
            let tide_lbl = eco
                .active_beast_tide_province
                .map_or_else(|| "Calm (None)".to_string(), |p| format!("ERUPTING in {}", p.name()));
            let mut lines = vec![
                (
                    format!(
                        "Active Beast Tide: {}   |   Tides Repelled: {}   |   Mount/Familiar: {}",
                        tide_lbl, eco.tides_repelled, fam_lbl
                    ),
                    highlight,
                ),
                (
                    format!(
                        "Mutant Herb Strains: {}   |   Tamed Flames ({}): {}",
                        eco.mutant_strains_bred,
                        eco.tamed_flames.len(),
                        if eco.tamed_flames.is_empty() { "None".to_string() } else { eco.tamed_flames.join(", ") }
                    ),
                    text,
                ),
                (
                    format!(
                        "Ghost Market: {} ({} trades)   |   Mirage City: {} ({} entered)",
                        if eco.ghost_market_open { "OPEN (Full Moon)" } else { "Veiled" },
                        eco.ghost_market_trades,
                        eco.mirage_city_province.name(),
                        eco.mirage_discoveries
                    ),
                    text,
                ),
                (
                    format!(
                        "Anomaly Ring: {}/9   |   Star-Iron Meteor: {}d ({} mined)   |   Foresight: {} (Tianji Backlashes: {})",
                        eco.anomaly_zone_depth,
                        eco.active_meteor_days_left,
                        eco.meteors_harvested,
                        eco.divination_foresight,
                        eco.tianji_backlash_count
                    ),
                    danger,
                ),
                (
                    format!(
                        "Mijing Scramble: {} [Stage {}/3, {} rivals left, {} relics claimed]",
                        eco.mijing.realm_name, eco.mijing.stage, eco.mijing.rivals_remaining, eco.mijing.relics_claimed
                    ),
                    highlight,
                ),
                (String::new(), text),
                ("6-Province Beast Ecology:".to_string(), highlight),
            ];
            for p in &eco.provinces {
                lines.push((
                    format!(
                        "  * {}: pop {}/200 (flux {:+}){}",
                        p.province.name(),
                        p.beast_population,
                        p.migration_flux,
                        if p.beast_tide_active { " [YAO-KING TIDE!]" } else { "" }
                    ),
                    if p.beast_tide_active { danger } else { text },
                ));
            }
            lines.push((String::new(), text));
            lines.push(("Ecology, Phenomena & Divination Actions:".to_string(), highlight));
            lines.push(("  [1] Trigger / Repel Yao-King Beast Tide   [2] Hatch / Evolve Spirit-Beast Mount".to_string(), text));
            lines.push(("  [3] Cross-Breed Mutant Spirit Herbs       [4] Hunt Sentient Heavenly/Beast Flame".to_string(), text));
            lines.push(("  [5] Enter Midnight Ghost Market           [6] Explore Mirage City / Sundering Anomaly".to_string(), text));
            lines.push(("  [7] Mine Heavenfall Star-Iron Meteor      [8] Enter 10-Prodigy Mijing Scramble (Age<=120)".to_string(), highlight));
            lines.push(("  [9] Cast Hexagram Divination (Safe / Tianji Overreach)".to_string(), highlight));
            ModalSnapshot { title, lines, footer: HELP_MODAL.to_string() }
        }
        PanelKind::CelestialDiyu => {
            let cd = game.sim.celestial_diyu();
            let imm = game.sim.immortal_state();
            let law = sim_core::diyu_celestial::ImmortalPlaneLaw::from_world_id(&imm.current_world);
            let title = "4-Plane Immortal Overworlds, Celestial Polities, Peach Rebellion & Diyu Underworld (Shift+U / Esc)".to_string();
            let mut lines = vec![
                (
                    format!(
                        "Active Plane: {}   |   Physics: {}   |   Emperor: {}",
                        law.label(),
                        law.physics_rule(),
                        if cd.is_celestial_emperor { "YOU (Empyrean Mandate)" } else { "Jade Sovereign" }
                    ),
                    highlight,
                ),
                (
                    format!(
                        "Cross-World Dilation: 1:{} ({})   |   Faith Fiefdoms: {}   |   Incense Power: {}",
                        cd.configured_time_dilation,
                        if cd.time_dilation_override_active { "Custom Tuned" } else { "Default" },
                        cd.faith_fiefdoms,
                        cd.incense_power
                    ),
                    text,
                ),
                (
                    format!(
                        "Peach Banquets: {}   |   Vault Heists: {}   |   Ascension Pool Spawns: {}   |   Audit Heat: {}%",
                        cd.peach_banquets_attended, cd.vault_heists_staged, cd.ascension_pool_spawns, imm.purge_heat
                    ),
                    if cd.vault_heists_staged > 0 { danger } else { text },
                ),
                (
                    format!(
                        "Diyu Book of Life & Death Rescues: {}   |   Reincarnation Cycle: #{}   |   Sealed Memories: {}%",
                        cd.souls_rescued_book_of_life, cd.reincarnation_cycle, cd.awakened_memory_pct
                    ),
                    highlight,
                ),
                (String::new(), text),
                ("4 Immortal Planes & Living Celestial Polities:".to_string(), highlight),
            ];
            for pl in &cd.polities {
                lines.push((
                    format!("  * [{}] {}, {} (Standing {:+})", pl.kind.label(), pl.name, pl.leader_name, pl.standing),
                    text,
                ));
            }
            lines.push((String::new(), text));
            lines.push(("Celestial, Faith & Underworld Actions:".to_string(), highlight));
            lines.push(("  [1] Survey Immortal Plane Overworld & Physics   [2] Parley / Provoke Celestial Polity".to_string(), text));
            lines.push(("  [3] Establish Lower-World Faith/Incense Fiefdom [4] Materialize Kin/Rival at Ascension Pool".to_string(), text));
            lines.push(("  [5] Attend Millennial Peach Banquet             [6] Stage Great Sage Peach & Pill Vault Heist".to_string(), text));
            lines.push(("  [7] Usurp Celestial Emperor Throne              [8] Tune 1:12-1:60 Cross-World Time Dilation".to_string(), highlight));
            lines.push(("  [9] Descend Diyu Yellow Springs: Rescue Soul from Book of Life & Death / Reincarnate".to_string(), highlight));
            ModalSnapshot { title, lines, footer: HELP_MODAL.to_string() }
        }
    }
}

/// Complete categorized keyboard, mouse & gameplay controls guide (shared by Title & in-game UI).
pub fn build_controls_modal(highlight: u8, text: u8, dim: u8) -> ModalSnapshot {
    let lines = vec![
        ("1. Movement, Mouse & Exploration".to_string(), highlight),
        ("  WASD+QEZC / Arrows / Numpad (optional Vi hjklyubn in Settings) : Step or bump-attack hostiles (bumps never harm peaceful folk)".to_string(), text),
        ("  Left-click tile / Auto-explore (o)         : Pathfind to clicked tile or auto-explore floor".to_string(), text),
        ("  Right-click tile or person                 : Open subcategorized Actions Menu (`▸` expands, `← Back` returns)".to_string(), text),
        ("  . or Space / > or <                        : Wait 1 turn / Descend or Ascend stairs".to_string(), text),
        ("  x (Enter for menu, t to travel)            : Look / Inspect mode anywhere in view or memory".to_string(), text),
        ("  p                                          : Configure Auto-Collect loot rules".to_string(), text),
        (String::new(), text),
        ("2. Inventory, Relics & Craftsmanship".to_string(), highlight),
        ("  g or , / i                                 : Pick up item here / Open Inventory panel".to_string(), text),
        ("  a-z (or click row in Inventory)            : Wield, wear, consume, throw, drop, or inspect item".to_string(), text),
        ("  Item Menu (grades & relics)                : Refine (+1..+9), Inscribe, Socket core/stone, Blood-Bind, Commune, Heirloom".to_string(), text),
        ("  PgUp / PgDn (or [ / ])                     : Turn Inventory pages".to_string(), text),
        (String::new(), text),
        ("3. Cultivation, Techniques & Crafting".to_string(), highlight),
        ("  m                                          : Meditate (restore HP/Qi & gather insight; beware qi bottlenecks)".to_string(), text),
        ("  v                                          : Cultivation menu (breakthroughs, 1y/5y Seclusion, 3 Paths, wounds)".to_string(), text),
        ("  1-9 then Tab / Left-click or Enter         : Aim & unleash Technique (Tab cycles hostile targets; Esc/Right-click cancels)".to_string(), text),
        ("  r                                          : Crafting & Alchemy (pills, forging, arrays, herbs, puppets, beast taming)".to_string(), text),
        (String::new(), text),
        ("4. Character, Romance & Clan Lineage".to_string(), highlight),
        ("  Backspace                                  : POI & NPC Finder (search & auto-walk to spotted elders, shops, boards & stairs)".to_string(), text),
        ("  f                                          : Character Profile (96x96 portrait, titles/epithets, gear swap, roots, meridians, wounds)".to_string(), text),
        ("  Right-click adjacent NPC / Look -> Enter   : Chat, Trade, Gift, Spar, Train, Recruit, Bonds, Court, Marry".to_string(), text),
        ("  t                                          : Clan & Lineage (Oaths, Disciples, Spirit Tablets, Heirs & Heirlooms)".to_string(), text),
        (String::new(), text),
        ("5. Jianghu Overworld, Sect Colony & Immortal Realm".to_string(), highlight),
        ("  Tab / F7                                   : Overworld Travel between sites / Jianghu Chronicles, Factions & Legends".to_string(), text),
        ("  Walk into N/S/E/W map border               : Hike tile-by-tile onto neighboring overland wilderness & towns".to_string(), text),
        ("  F8                                         : Nemesis Hierarchy Board (Captives & Cells, Grudges, Scars, Blood-Brothers)".to_string(), text),
        ("  Right-click Corpse / Captive / Broker      : Organ Alchemy & Puppets / Prison Breaks & Cages / Auctions".to_string(), text),
        ("  F4 / Shift+C                               : Party & Companions Studio (doctrines, auto-pill, gear & breakthroughs)".to_string(), text),
        ("  F6 / F9                                    : Sect Hall & Grand Tournament / Dongfu Architect & Spirit Vein Estate".to_string(), text),
        ("  j (or Shift+J)                             : Open Quest Journal & Commissions (Esc or j closes)".to_string(), text),
        ("  Shift+I / Shift+M                          : Jade Imperial Palace (Longqi & Throne) / World Atlas".to_string(), text),
        ("  Shift+B                                    : Ti Xiu Body-Tempering, Pure Soul Sovereign & Xinmo Mind-Sea".to_string(), text),
        ("  Shift+L                                    : Tianji Leaderboards, Dual Masks & Jianghu Almanac (Duels, 3-Yr Pacts)".to_string(), text),
        ("  Shift+W                                    : Faction Diplomacy, Treaties, Caravans & Mountain-Gate Sieges".to_string(), text),
        ("  Shift+N                                    : Emergent Alchemy, Natal Benming Fabao, Puppets & Gu Jars".to_string(), text),
        ("  Shift+P                                    : Dianxue, Chemistry, Forbidden Organ Alchemy, Chimera Roots & Thralls".to_string(), text),
        ("  Shift+E                                    : Beast Ecology, Tides, Mounts, Flames, Mijing & Hexagram Divination".to_string(), text),
        ("  U / ] (Shift+U for Court tab)              : Pixel-Map Immortal Planes, Empyrean Court & Ten-Hall Diyu Studio (16 Clans, Raids, Shrines)".to_string(), text),
        (String::new(), text),
        ("6. Camera, System & Modding".to_string(), highlight),
        ("  Mouse Wheel or - / +                       : Zoom camera out / in".to_string(), text),
        ("  [                                          : Mod Manager & Validation Diagnostics (Import, Paste, Reload & Quarantine)".to_string(), text),
        ("  F2 / F3 / F5                               : Quicksave / Quickload / New World".to_string(), text),
        ("  ? or F1 / Esc                              : Toggle Controls Studio / Open System Menu".to_string(), text),
        (String::new(), text),
        ("Survival Tip: Carry healing pills & meridian balm, fill Qi before bottlenecks, and retreat upstairs if outnumbered.".to_string(), dim),
    ];
    ModalSnapshot {
        title: "Xianlu Controls & Cultivation Reference (F1 / ? / Esc to close)".to_string(),
        lines,
        footer: "Use mouse wheel to scroll long lists   |   Esc or ? / F1 to close".to_string(),
    }
}

/// Structured, searchable controls catalog for the dedicated visual Controls tab in Godot.
pub fn controls_catalog_json(touch_mode: bool, query: &str) -> serde_json::Value {
    let mut groups: Vec<(&'static str, Vec<(&'static str, &'static str)>)> = Vec::new();
    if touch_mode {
        groups.push((
            "Touch HUD & Mobile Controls",
            vec![
                ("8-Way D-Pad", "Walk step-by-step (center dot waits a turn)."),
                ("Quick Pills", "Talk, NPC Menu, Use, Get, Stairs, Here, Back."),
                ("Tap Adjacent", "Talk to villagers, strike enemies, harvest or use props."),
                ("Tap Distant", "Preview destination tile (tap again to confirm walk)."),
                ("Tap-and-Hold", "Open right-click context menu (or 2-finger quick tap)."),
                ("1-Finger Drag / 2-Finger Pinch", "Pan camera or scroll menus / zoom camera."),
                ("Top Grip Bars", "Drag floating studio and modal windows across the screen."),
            ],
        ));
    }
    groups.extend([
        (
            "1. Movement, Mouse & Exploration",
            vec![
                ("WASD+QEZC / Arrows / Numpad", "Step or bump-attack hostiles (optional Vi keys hjklyubn in Settings)."),
                ("Left-Click / o", "Pathfind to clicked tile or toggle Auto-Explore."),
                ("Right-Click", "Open subcategorized context menu (Back returns up a level)."),
                (". / Space / > / <", "Wait 1 turn / Descend or Ascend stairs."),
                ("x (Enter: menu, t: travel)", "Look & Inspect mode anywhere in view or memory."),
                ("p", "Configure Auto-Collect loot rules."),
            ],
        ),
        (
            "2. Inventory, Relics & Craftsmanship",
            vec![
                ("g / , / i", "Pick up item underfoot / Open Inventory panel."),
                ("a-z / Click Row", "Wield, wear, consume, throw, drop, or inspect carried items."),
                ("Item Relic Actions", "Refine (+1..+9), Inscribe, Socket core/stone, Blood-Bind, Commune, Heirloom."),
                ("PgUp / PgDn", "Turn Inventory pages."),
            ],
        ),
        (
            "3. Cultivation, Techniques & Crafting",
            vec![
                ("m", "Meditate to restore HP/Qi and gather insight (watch bottlenecks)."),
                ("v", "Cultivation menu (breakthroughs, seclusion, 3 Paths, wounds)."),
                ("1-9 then Tab / Click / Enter", "Aim & unleash Technique (Tab cycles hostiles; Esc cancels)."),
                ("r", "Crafting & Alchemy (pills, forging, arrays, herbs, puppets, beasts)."),
                ("Shift+B", "Ti Xiu Body-Tempering, Pure Soul Sovereign & Xinmo Mind-Sea."),
            ],
        ),
        (
            "4. Character, Romance & Clan Lineage",
            vec![
                ("Backspace", "POI & NPC Finder (search and auto-walk to spotted elders, shops, stairs)."),
                ("f", "Character Profile (96x96 portrait, titles, roots, meridians, wounds, mishap purge)."),
                ("Right-Click NPC", "Chat, Trade, Gift, Spar, Train, Recruit, Bonds, Court, Marry."),
                ("t", "Clan & Lineage (Oaths, Personal Disciples, Spirit Tablets, Heirs & Heirlooms)."),
            ],
        ),
        (
            "5. Jianghu, Sect, Estate & Immortal Studios",
            vec![
                ("Tab / M / Shift+M", "Overworld Travel & 3-Tier Fog-of-Intel Continental World Atlas."),
                ("F4 / Shift+C", "Party & Companions Studio (doctrines, auto-pill, gear, breakthroughs)."),
                ("F6 / F9", "Sect Hall & Tournament / Dongfu Architect & Spirit Vein Estate Dashboard."),
                ("F7 / j", "Jianghu Chronicles & Legends / Quest Journal & Commissions."),
                ("F8", "Nemesis Hierarchy Board (Captives & Stronghold Cells, Grudges, Blood-Brothers)."),
                ("Shift+N", "Emergent Alchemy, Natal Benming Fabao, Puppets & Gu Jars."),
                ("Shift+P", "Physician, Dianxue, Forbidden Organ Alchemy, Chimera Roots & Corpse Thralls."),
                ("Shift+L", "Tianji Leaderboards, Dual Masks & Jianghu Almanac (Honor Duels, 3-Yr Pacts)."),
                ("Shift+W / Shift+I / Shift+E", "Diplomacy & Sieges / Jade Imperial Palace / Beast Ecology & Divination."),
                ("U / ] (Shift+U: Court)", "Pixel-Map Immortal Planes, Empyrean Court & Ten-Hall Diyu Studio."),
            ],
        ),
        (
            "6. Camera, System & Modding",
            vec![
                ("Mouse Wheel / - / +", "Zoom camera out or in."),
                ("[", "Mod Manager & Validation Diagnostics (Import, Paste, Reload & Quarantine)."),
                ("F2 / F3 / F5", "Quicksave / Quickload / New World."),
                ("? / F1 / Esc", "Toggle Controls Studio / Open System Menu or close window."),
            ],
        ),
    ]);

    let ql = query.trim().to_ascii_lowercase();
    let mut out = Vec::new();
    for (title, entries) in groups {
        let title_match = !ql.is_empty() && title.to_ascii_lowercase().contains(&ql);
        let filtered: Vec<serde_json::Value> = entries
            .into_iter()
            .filter(|(k, d)| {
                ql.is_empty()
                    || title_match
                    || k.to_ascii_lowercase().contains(&ql)
                    || d.to_ascii_lowercase().contains(&ql)
            })
            .map(|(k, d)| serde_json::json!({ "keys": k, "desc": d }))
            .collect();
        if !filtered.is_empty() {
            out.push(serde_json::json!({ "title": title, "entries": filtered }));
        }
    }
    serde_json::Value::Array(out)
}


