use super::*;
use crate::game::Game;
use sim_core::content::TechniqueEffect;
use sim_core::Action;

pub fn execute(game: &mut Game, ui: &mut UiState, command: MenuCommand) {
    match command {
        MenuCommand::Act(action) => {
            game.act(action);
            if !matches!(action, Action::Wait) {
                ui.info.clear();
            }
            if ui.mode == InputMode::Look {
                ui.mode = InputMode::Normal;
            }
        }
        MenuCommand::Inspect(tile) => ui.info = game.sim.describe_tile(tile),
        MenuCommand::InspectItem(item) => ui.info = game.sim.describe_item(item),
        MenuCommand::OpenTileMenu(tile) => {
            ui.menu = Some(ContextMenu::sub(ui, Some(tile), build_tile_menu(game, tile)));
        }
        MenuCommand::OpenTileSubmenu(tile, sub) => {
            ui.menu = Some(ContextMenu::sub(ui, Some(tile), build_tile_submenu(game, tile, sub)));
        }
        MenuCommand::OpenItemMenu(item) => {
            ui.menu = Some(ContextMenu::sub(ui, None, build_item_menu(game, item)));
        }
        MenuCommand::OpenItemSubmenu(item) => {
            ui.menu = Some(ContextMenu::sub(ui, None, build_item_submenu(game, item)));
        }
        MenuCommand::WalkOverland(dx, dy) => match game.sim.walk_overland(dx, dy) {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::BeginThrow(item) => {
            let Some(start) = game.sim.player_pos() else { return };
            ui.mode = InputMode::Targeting(TargetPurpose::Throw(item));
            ui.look_cursor = next_target(game, start).unwrap_or(start);
            let name = game.sim.item_view(item).map_or("item".to_string(), |v| v.display_name);
            ui.info = vec![format!("Throw the {name} where?")];
        }
        MenuCommand::BeginTechnique(slot) => {
            let Some(player) = game.sim.controlled_creature() else { return };
            let Some(start) = game.sim.player_pos() else { return };
            let Some(technique) = game.sim.cultivation(player).and_then(|c| c.techniques.into_iter().find(|t| t.slot == slot))
            else {
                ui.info = vec![format!("You know no technique in slot {}.", slot + 1)];
                return;
            };
            match technique.effect {
                TechniqueEffect::Heal => execute(game, ui, MenuCommand::Act(Action::UseTechnique(slot, start))),
                effect => {
                    ui.mode = InputMode::Targeting(TargetPurpose::Technique(slot));
                    ui.look_cursor = match effect {
                        TechniqueEffect::Leap => start,
                        _ => next_target(game, start).unwrap_or(start),
                    };
                    ui.info = vec![format!("{} (range {}, {} qi): choose a target.", technique.name, technique.range, technique.qi_cost)];
                }
            }
        }
        MenuCommand::BeginEvolveTechnique(slot) => {
            let Some(player) = game.sim.controlled_creature() else { return };
            let Some(tech) = game.sim.cultivation(player).and_then(|c| c.techniques.into_iter().find(|t| t.slot == slot))
            else {
                ui.info = vec!["No technique found in that slot.".to_string()];
                return;
            };
            let mut items: Vec<MenuItem> = tech
                .available_evolutions
                .into_iter()
                .map(|(idx, name, desc)| {
                    MenuItem::new(
                        format!("{name}, {desc}"),
                        MenuCommand::Act(Action::ChooseTechniqueEvolution(slot, idx)),
                    )
                })
                .collect();
            items.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::new(None, None, items));
        }
        MenuCommand::Save => {
            ui.info = vec![game.save().unwrap_or_else(|e| format!("Save failed: {e}"))];
        }
        MenuCommand::SetMartialStance(stance) => {
            if let Ok(msg) = game.sim.set_player_martial_stance(stance) {
                game.revision += 1;
                ui.info = vec![msg];
            }
        }
        MenuCommand::CycleMartialStance => {
            if let Ok(next) = game.sim.cycle_player_martial_stance() {
                game.revision += 1;
                ui.info = vec![format!("Stance: {} ({})", next.label(), next.summary())];
            }
        }
        MenuCommand::Load => match game.load() {
            Ok(msg) => ui.reset_with_info(vec![msg]),
            Err(e) => ui.info = vec![format!("Load failed: {e}")],
        },
        MenuCommand::NewWorld => {
            let seed = game.seed.wrapping_add(1);
            match game.restart(seed) {
                Ok(()) => ui.reset_with_info(Vec::new()),
                Err(e) => ui.info = vec![format!("Could not generate world: {e}")],
            }
        }
        MenuCommand::OpenCollectSettings => {
            ui.menu = Some(
                ContextMenu::new(None, None, collect_settings_menu(game))
                    .with_slot_and_title(WindowSlot::ActionMenu, "Auto-Collect Rules"),
            );
            ui.info = vec!["Auto-explore (o) picks up items that pass these rules.".to_string()];
        }
        MenuCommand::ToggleCollect(category) => {
            let mut rules = game.sim.auto_collect_rules().clone();
            if let Some(i) = rules.categories.iter().position(|c| *c == category) {
                rules.categories.remove(i);
            } else {
                rules.categories.push(category);
            }
            game.sim.set_auto_collect_rules(rules);
            ui.menu = Some(
                ContextMenu::new(None, None, collect_settings_menu(game))
                    .with_slot_and_title(WindowSlot::ActionMenu, "Auto-Collect Rules"),
            );
        }
        MenuCommand::CycleCollectRatio => {
            let mut rules = game.sim.auto_collect_rules().clone();
            const STEPS: [f32; 5] = [0.0, 1.0, 2.0, 5.0, 10.0];
            let next = STEPS.iter().position(|s| *s > rules.min_value_per_weight).unwrap_or(0);
            rules.min_value_per_weight = STEPS[next];
            game.sim.set_auto_collect_rules(rules);
            ui.menu = Some(
                ContextMenu::new(None, None, collect_settings_menu(game))
                    .with_slot_and_title(WindowSlot::ActionMenu, "Auto-Collect Rules"),
            );
        }
        MenuCommand::OpenInventory => {
            ui.mode = InputMode::Inventory;
            ui.inventory_page = 0;
        }
        MenuCommand::OpenCultivation => {
            let items = build_cultivation_menu(game);
            ui.menu = Some(
                ContextMenu::new(None, None, items)
                    .with_slot_and_title(WindowSlot::ActionMenu, "Cultivation & Arts"),
            );
        }
        MenuCommand::OpenSystem => {
            ui.menu = Some(
                ContextMenu::new(None, None, system_menu(game))
                    .with_slot_and_title(WindowSlot::ActionMenu, "System"),
            );
        }
        MenuCommand::OpenProfile(who) => {
            if Some(who) != game.sim.player() && game.sim.tutorial_state().active {
                game.sim.tutorial_ui_milestone("inspect_npc");
            }
            ui.mode = InputMode::Profile(who);
            ui.menu = None;
        }
        MenuCommand::BeginGive(target) => {
            let mut entries: Vec<MenuItem> = Vec::new();
            if let Some(player) = game.sim.controlled_creature()
                && let Some(inv) = game.sim.inventory(player)
            {
                for item in &inv.carried {
                    entries.push(MenuItem::new(format!("Give the {}", item.display_name), MenuCommand::Act(Action::Give(item.entity, target))));
                }
            }
            if entries.is_empty() {
                ui.info = vec!["You carry nothing to give (equipped items must be taken off first).".to_string()];
                return;
            }
            if let Some(tile) = ui.last_menu_anchor.and_then(|(t, _)| t) {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(tile)));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::BeginBond(target) => {
            use sim_core::social::Bond;
            let mut entries = vec![
                MenuItem::new("Become friends", MenuCommand::Act(Action::ProposeBond(target, Bond::Friend))),
                MenuItem::new("Swear sibling oath", MenuCommand::Act(Action::ProposeBond(target, Bond::SwornSibling))),
                MenuItem::new("Ask them to be your master", MenuCommand::Act(Action::ProposeBond(target, Bond::Master))),
                MenuItem::new("Take them as your disciple", MenuCommand::Act(Action::ProposeBond(target, Bond::Disciple))),
            ];
            if let Some(tile) = ui.last_menu_anchor.and_then(|(t, _)| t) {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(tile)));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::BeginRomance(target) => {
            let mut entries = vec![
                MenuItem::new("Court warmly", MenuCommand::Act(Action::Court(target))),
                MenuItem::new("Confess affection", MenuCommand::Act(Action::Confess(target))),
                MenuItem::new("Propose marriage", MenuCommand::Act(Action::Marry(target))),
                MenuItem::new("Welcome a child", MenuCommand::Act(Action::HaveChild(target))),
            ];
            if let Some(player) = game.sim.controlled_creature()
                && game.sim.known_obsession(player, target).is_some_and(|obs| obs >= 40)
            {
                entries.push(MenuItem::new(
                    "Embrace obsessive devotion (Ride-or-Die)",
                    MenuCommand::Act(Action::EmbraceDevotion(target)),
                ));
                entries.push(MenuItem::new(
                    "Confront & rebuke obsession",
                    MenuCommand::Act(Action::RebukeObsession(target)),
                ));
            }
            if let Some(tile) = ui.last_menu_anchor.and_then(|(t, _)| t) {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(tile)));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::BeginOath(target) => {
            use sim_core::oaths::{OathClause, OathKind};
            let mut entries = vec![
                MenuItem::new(
                    format!("Swear {}, {}", OathKind::NonAggression.label(), OathKind::NonAggression.clause_summary()),
                    MenuCommand::Act(Action::SwearOath(target, OathKind::NonAggression)),
                ),
                MenuItem::new(
                    format!("Swear {}, {}", OathKind::SpareOnSurrender.label(), OathKind::SpareOnSurrender.clause_summary()),
                    MenuCommand::Act(Action::SwearOath(target, OathKind::SpareOnSurrender)),
                ),
                MenuItem::new(
                    format!("Swear {}, {}", OathKind::BloodTradePact.label(), OathKind::BloodTradePact.clause_summary()),
                    MenuCommand::Act(Action::SwearOath(target, OathKind::BloodTradePact)),
                ),
                MenuItem::new(
                    format!("Swear {}, {}", OathKind::FidelityVow.label(), OathKind::FidelityVow.clause_summary()),
                    MenuCommand::Act(Action::SwearOath(target, OathKind::FidelityVow)),
                ),
            ];
            if let Some(player) = game.sim.controlled_creature() {
                let wit = game
                    .sim
                    .world()
                    .get::<sim_core::persona_stats::PersonaStats>(player)
                    .map_or(50, |p| p.wit);
                let st = sim_core::skills::skill_level(
                    game.sim.world(),
                    player,
                    sim_core::skills::SkillId::SilverTongue,
                );
                if wit >= 55 || st >= 5 {
                    entries.push(MenuItem::new(
                        "Non-Aggression [While Wearing Footwear]",
                        MenuCommand::SwearOathClause(target, OathKind::NonAggression, OathClause::WhileWearingFootwear),
                    ));
                    entries.push(MenuItem::new(
                        "Non-Aggression [While Unmasked]",
                        MenuCommand::SwearOathClause(target, OathKind::NonAggression, OathClause::WhileUnmasked),
                    ));
                    entries.push(MenuItem::new(
                        "Non-Aggression [Under Open Sky]",
                        MenuCommand::SwearOathClause(target, OathKind::NonAggression, OathClause::UnderOpenSky),
                    ));
                    entries.push(MenuItem::new(
                        "Blood-Sealed Trade Pact [While Unmasked]",
                        MenuCommand::SwearOathClause(target, OathKind::BloodTradePact, OathClause::WhileUnmasked),
                    ));
                }
            }
            if let Some(tile) = ui.last_menu_anchor.and_then(|(t, _)| t) {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(tile)));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::SwearOathClause(target, kind, clause) => {
            if let Some(sid) = game.sim.world().get::<sim_core::components::StableId>(target).map(|s| s.0) {
                match game.sim.swear_oath_clause(sid, kind, clause) {
                    Ok(msg) => ui.info = vec![msg],
                    Err(err) => ui.info = vec![err],
                }
                game.revision += 1;
                ui.revision = ui.revision.saturating_add(1);
            }
            ui.menu = None;
        }
        MenuCommand::OpenFamilyTree => {
            ui.mode = InputMode::Modal(PanelKind::FamilyTree);
            ui.menu = None;
        }
        MenuCommand::CycleRomancePref => {
            if let Some(msg) = game.sim.cycle_romance_pref() {
                ui.info = vec![msg];
            }
            ui.menu = Some(ContextMenu::new(None, None, system_menu(game)));
        }
        MenuCommand::BeginSuccession => {
            let view = game.sim.family_tree_view();
            let mut entries: Vec<MenuItem> = view
                .members
                .into_iter()
                .filter(|m| m.can_succeed)
                .map(|m| {
                    let age = m.age.map_or(String::new(), |a| format!(", {a} yrs"));
                    MenuItem::new(
                        format!("Continue as {} ({}{age}, {})", m.name, m.bond, m.stage),
                        MenuCommand::SucceedAs(m.id),
                    )
                })
                .collect();
            if entries.is_empty() {
                ui.info = vec!["You have no living heir or sworn kin to inherit your path.".to_string()];
                return;
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(
                ContextMenu::new(None, None, entries)
                    .with_slot_and_title(WindowSlot::Crafting, "Succession & Heirs"),
            );
        }
        MenuCommand::SucceedAs(heir_id) => match game.sim.succeed_as(heir_id) {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![format!("Succession failed: {e}")],
        },
        MenuCommand::OpenCrafting => {
            let mut recipes = game.sim.craft_recipes();
            recipes.sort_by_key(|r| (!r.ready, r.discipline.clone(), r.name.clone()));
            let mut entries: Vec<MenuItem> = recipes
                .into_iter()
                .map(|r| match r.blocked_reason {
                    None => MenuItem::new(
                        short_label(&format!("[{}] {} ({})", r.discipline, r.name, r.summary), 54),
                        MenuCommand::Act(Action::Craft(r.index)),
                    ),
                    Some(why) => MenuItem::new(
                        short_label(&format!("[{}] {}, {why}", r.discipline, r.name), 54),
                        MenuCommand::Close,
                    ),
                })
                .collect();
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(
                ContextMenu::new(None, None, entries)
                    .with_slot_and_title(WindowSlot::Crafting, "Crafting & Refinement"),
            );
        }
        MenuCommand::BeginInscribe(item) => {
            let mut entries: Vec<MenuItem> = game
                .sim
                .enchantments_view()
                .into_iter()
                .map(|e| {
                    let cmd = if e.ready { MenuCommand::Act(Action::InscribeItem(item, e.index)) } else { MenuCommand::Close };
                    let tag = if e.ready { "" } else { " (missing catalyst)" };
                    MenuItem::new(format!("{}, {}{tag}", e.name, e.summary), cmd)
                })
                .collect();
            entries.push(MenuItem::new("← Back", MenuCommand::OpenItemSubmenu(item)));
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::BeginSocket(item) => {
            let mut entries: Vec<MenuItem> = Vec::new();
            if let Some(player) = game.sim.controlled_creature() {
                if let Some(inv) = game.sim.inventory(player) {
                    let world = game.sim.world();
                    let reg = game.sim.content();
                    for carried in &inv.carried {
                        let socketable = world
                            .get::<sim_core::components::ItemKind>(carried.entity)
                            .and_then(|k| reg.items.get(&k.0))
                            .is_some_and(|d| d.socket_bonus_damage > 0 || d.socket_bonus_armor > 0);
                        if socketable {
                            entries.push(MenuItem::new(
                                format!("Socket {}", carried.display_name),
                                MenuCommand::Act(Action::SocketItem(item, carried.entity)),
                            ));
                        }
                    }
                }
                if let Some(w) = game.sim.wallet(player) {
                    for ck in [
                        sim_core::components::CurrencyKind::SpiritStone,
                        sim_core::components::CurrencyKind::MidSpiritStone,
                        sim_core::components::CurrencyKind::HighSpiritStone,
                        sim_core::components::CurrencyKind::ImmortalSpiritJade,
                    ] {
                        let cnt = w.count(ck);
                        if cnt > 0 {
                            entries.push(MenuItem::new(
                                format!("Draw 1 {} from pouch ({cnt})", ck.label()),
                                MenuCommand::WithdrawCurrency(ck),
                            ));
                        }
                    }
                }
            }
            if entries.is_empty() {
                ui.info = vec!["Carry a spirit stone or beast core to socket.".to_string()];
                return;
            }
            entries.push(MenuItem::new("← Back", MenuCommand::OpenItemSubmenu(item)));
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::OpenOverworld => {
            let in_ow = game.sim.in_overworld_map();
            let cur_floor = game.sim.current_floor();
            let ws = game.sim.world_state();
            let cur = ws.player_overworld_pos();
            let in_wilds = ws.overworld_pos.is_some();
            let mut entries = Vec::new();
            if in_ow {
                entries.push(MenuItem::new("Enter local area here (>)", MenuCommand::EnterLocalTile));
                entries.push(MenuItem::new("Toggle Sword-Flight", MenuCommand::ToggleSwordFlight));
            } else if cur_floor == 0 && !ws.grid.is_empty() {
                entries.push(MenuItem::new(
                    format!("Step onto {}x{} Overworld Map", ws.grid.width(), ws.grid.height()),
                    MenuCommand::EnterOverworld,
                ));
            }
            entries.push(MenuItem::new("Open Continental World Atlas (Shift+M)", MenuCommand::OpenWorldAtlas));
            for s in ws.sites.iter().filter(|s| s.discovered && s.procedural_tag.as_deref() == Some("provincial_teleport_array")) {
                entries.push(MenuItem::new(
                    short_label(&format!("Teleport Array -> {} [{},{}]", s.name, s.x, s.y), 54),
                    MenuCommand::TravelProvincialArray(s.id),
                ));
            }
            for s in ws.sites.iter().filter(|s| s.discovered) {
                let dist = ((cur.0 - s.x).abs().max((cur.1 - s.y).abs()) / 3).max(1);
                let here = if !in_ow && !in_wilds && s.id == ws.current_site { " [Here]" } else { "" };
                let ev = s.active_event.as_deref().map_or(String::new(), |e| format!(" <{e}>"));
                let clr = if s.cleared { " *" } else { "" };
                if in_ow && (s.x, s.y) != cur && entries.len() < 8 {
                    let mlbl = short_label(&format!("March -> {} [{},{}]", s.name, s.x, s.y), 54);
                    entries.push(MenuItem::new(mlbl, MenuCommand::MarchOverworld(s.id)));
                }
                let label = short_label(
                    &format!("{} [{},{}]{here}{clr}{ev} ({dist}d)", s.name, s.x, s.y),
                    54,
                );
                let cmd = if !in_ow && !in_wilds && s.id == ws.current_site {
                    MenuCommand::Close
                } else {
                    MenuCommand::TravelSite(s.id)
                };
                entries.push(MenuItem::new(label, cmd));
            }
            entries.push(MenuItem::new("View Jianghu Chronicles & Map (F7)", MenuCommand::OpenChronicles));
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(
                ContextMenu::new(None, None, entries)
                    .with_slot_and_title(WindowSlot::Crafting, "Travel & World"),
            );
        }
        MenuCommand::OpenWorldAtlas => {
            if game.sim.tutorial_state().active {
                game.sim.tutorial_ui_milestone("world_atlas");
            }
            ui.mode = InputMode::Modal(PanelKind::WorldAtlas);
            ui.menu = None;
        }
        MenuCommand::TravelProvincialArray(site_id) => match game.sim.travel_provincial_array(site_id) {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::TravelSite(site_id) => match game.sim.travel_to_site(site_id) {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenChronicles => {
            ui.mode = InputMode::Modal(PanelKind::Chronicles);
            ui.menu = None;
        }
        MenuCommand::OpenNemesisBoard => {
            ui.mode = InputMode::Modal(PanelKind::NemesisBoard);
            ui.menu = None;
        }
        MenuCommand::NemesisVerdict(target, verdict) => match game.sim.nemesis_verdict(target, verdict) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenSectMenu => {
            if game.sim.tutorial_state().active {
                game.sim.tutorial_ui_milestone("social_panel");
            }
            let ov = game.sim.sect_overview();
            let pol = game.sim.sect_politics().clone();
            let mut entries = Vec::new();
            entries.push(MenuItem::new(
                short_label(&format!("Sect Politics & Career [{}] ▸", pol.rank.label()), 54),
                MenuCommand::OpenSectPolitics,
            ));
            entries.push(MenuItem::new("Sect Hall, Peaks & Politics overview (F6 Modal)", MenuCommand::OpenSectOverview));
            entries.push(MenuItem::new("Quest Log & Commissions ▸", MenuCommand::OpenQuestLog));
            entries.push(MenuItem::new("Jade Imperial Palace & Throne ▸", MenuCommand::OpenImperialCourt));
            entries.push(MenuItem::new("Ti Xiu Body, Soul & Xinmo Paths ▸", MenuCommand::OpenAscensionPaths));
            entries.push(MenuItem::new("Tianji Scrolls, Bounties & Masks ▸", MenuCommand::OpenTianjiScrolls));
            entries.push(MenuItem::new("Faction Wars, Treaties & Sieges ▸", MenuCommand::OpenFactionDiplomacy));
            entries.push(MenuItem::new("Natal Fabao, Alchemy & Gu Jars ▸", MenuCommand::OpenAlchemyNatal));
            entries.push(MenuItem::new("Dianxue, Chemistry, Medicine & Bloodline ▸", MenuCommand::OpenPhysicianArts));
            if !ov.state.founded {
                entries.push(MenuItem::new("Found Sect here (Foundation+, 100c, +15 Rep/Deed)", MenuCommand::FoundSect));
            } else {
                let toggle_lbl = if ov.in_cursor_mode {
                    "Switch to Patriarch Embodiment (DirectControl)"
                } else {
                    "Switch to Sect Commander Cursor (Colony Mode)"
                };
                entries.push(MenuItem::new(toggle_lbl, MenuCommand::ToggleSectControl));
                entries.push(MenuItem::new("Sect Merit Exchange ▸", MenuCommand::OpenSectMerit));
                entries.push(MenuItem::new(
                    format!("Recruit Outer Disciple (10 spirit stones, have {})", ov.state.spirit_stones),
                    MenuCommand::RecruitDisciple,
                ));
                for d in &ov.disciples {
                    entries.push(MenuItem::new(
                        format!("Cycle job: {} [{}] ({} -> {})", d.name, d.rank, d.job.label(), d.job.next().label()),
                        MenuCommand::CycleDiscipleJob(d.id),
                    ));
                }
                entries.push(MenuItem::new("Provoke / defend Sect War raid wave", MenuCommand::TriggerSectWar));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(
                ContextMenu::new(None, None, entries)
                    .with_slot_and_title(WindowSlot::Sect, "Sect Command & Colony"),
            );
        }
        MenuCommand::OpenSectPolitics => {
            use sim_core::sect_politics::{CouncilMotion, SectDoctrine, SectPoliticsAction};
            let pol = game.sim.sect_politics().clone();
            let mut entries = Vec::new();
            if pol.enrolled_faction.is_none() {
                if let Some(ref at) = pol.active_trial {
                    entries.push(MenuItem::new(
                        format!("{}, {}", at.sect_name, at.stage_instruction()),
                        MenuCommand::Close,
                    ));
                    let in_combat = matches!(
                        (at.tradition, at.stage),
                        (sim_core::sect_trials::SectTrialTradition::Orthodox, 2)
                            | (sim_core::sect_trials::SectTrialTradition::Demonic, 0)
                            | (sim_core::sect_trials::SectTrialTradition::Monastic, 1)
                            | (sim_core::sect_trials::SectTrialTradition::Beggars, 2)
                    );
                    if in_combat && !at.bout_awaiting_retry {
                        entries.push(MenuItem::new("Yield Active Trial Bout", MenuCommand::YieldSectTrialBout));
                    }
                    entries.push(MenuItem::new(
                        "Abandon Current Entrance Trial",
                        MenuCommand::AbandonSectTrial,
                    ));
                } else {
                    let examiners: Vec<(String, GridPos)> = game
                        .sim
                        .world()
                        .iter_entities()
                        .filter_map(|e| {
                            let sid = e.get::<sim_core::components::StableId>()?.0;
                            if !pol.examiner_factions.contains_key(&sid) || e.contains::<sim_core::components::Dead>() {
                                return None;
                            }
                            let nm = e.get::<sim_core::components::DisplayName>()?.0.clone();
                            let gp = *e.get::<GridPos>()?;
                            Some((nm, gp))
                        })
                        .collect();
                    if examiners.is_empty() {
                        entries.push(MenuItem::new(
                            "Speak in person with a Sect Gate Proctor or Town Recruiter to begin an Entrance Trial",
                            MenuCommand::Close,
                        ));
                    } else {
                        for (nm, gp) in examiners {
                            entries.push(MenuItem::new(
                                format!("Talk to {nm} [{},{}] to start your Entrance Trial", gp.x, gp.y),
                                MenuCommand::Close,
                            ));
                        }
                    }
                }
            } else {
                if pol.precepts_active {
                    entries.push(MenuItem::new(
                        "Shatter Precepts -> Walk Mad Asura Monk Path!",
                        MenuCommand::SectPoliticsAct(SectPoliticsAction::EmbraceMadMonkAsura),
                    ));
                }
                if pol.beggar_knots > 0 {
                    entries.push(MenuItem::new(
                        "Eavesdrop on Crowd Secrets (Gaibang)",
                        MenuCommand::EavesdropCrowd,
                    ));
                    entries.push(MenuItem::new("Beg for Street Alms", MenuCommand::BegForAlms));
                }
                entries.push(MenuItem::new("Take 7-Year Recruitment Trial (+20 Merit)", MenuCommand::SectPoliticsAct(SectPoliticsAction::TakeRecruitmentTrial)));
                entries.push(MenuItem::new("Claim Next Rank Promotion", MenuCommand::SectPoliticsAct(SectPoliticsAction::PromoteRank)));
                entries.push(MenuItem::new(
                    format!("Study Scripture Pavilion Floor {}", pol.rank.pavilion_clearance()),
                    MenuCommand::SectPoliticsAct(SectPoliticsAction::StudyScriptureFloor(pol.rank.pavilion_clearance())),
                ));
                entries.push(MenuItem::new(format!("Contest {} Vein Budget", pol.peak.label()), MenuCommand::ContestPeakBudget(pol.peak)));
                entries.push(MenuItem::new("Council Vote: Confirm Heir Succession (5 stones)", MenuCommand::CouncilVote(CouncilMotion::ConfirmHeirSuccession, 5)));
                entries.push(MenuItem::new("Council Vote: Adopt Expansionist Doctrine", MenuCommand::CouncilVote(CouncilMotion::ShiftDoctrine(SectDoctrine::ExpansionistHegemon), 0)));
                entries.push(MenuItem::new("Law-Enforcement: Frame Rival Elder", MenuCommand::SectPoliticsAct(SectPoliticsAction::FrameRivalElder(0))));
                if pol.bully_name.is_some() {
                    entries.push(MenuItem::new("Defy Senior Bully (+12 Merit)", MenuCommand::SectPoliticsAct(SectPoliticsAction::DefyBully)));
                }
                entries.push(MenuItem::new("Broker Political Marriage Alliance", MenuCommand::SectPoliticsAct(SectPoliticsAction::PoliticalMarriage)));
                entries.push(MenuItem::new("Launch Patriarch Succession Coup", MenuCommand::SectPoliticsAct(SectPoliticsAction::LaunchSuccessionCoup)));
                entries.push(MenuItem::new("Defect & Found Breakaway Sect", MenuCommand::SectPoliticsAct(SectPoliticsAction::DefectBreakaway)));
            }
            entries.push(MenuItem::new("← Back", MenuCommand::OpenSectMenu));
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::EnrollSect(fac) => match game.sim.attempt_sect_entrance_trial(
            fac,
            sim_core::sect_politics::SectPeak::SwordPeak,
            false,
        ) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::SectEntranceTrial(fac, sweeper) => match game.sim.attempt_sect_entrance_trial(
            fac,
            sim_core::sect_politics::SectPeak::SwordPeak,
            sweeper,
        ) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::SectEntranceTrialStyled(fac, style) => match game.sim.attempt_sect_entrance_trial_styled(
            fac,
            sim_core::sect_politics::SectPeak::SwordPeak,
            style,
        ) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::AbandonSectTrial => match sim_core::sect_trials::abandon_trial(&mut game.sim) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::YieldSectTrialBout => match sim_core::sect_trials::yield_trial_bout(&mut game.sim, true) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::SectTrialRivalFate(rival_sid, ruthless) => {
            match sim_core::sect_trials::handle_downed_rival_fate(&mut game.sim, rival_sid, ruthless, true) {
                Ok(msg) => {
                    game.revision += 1;
                    ui.reset_with_info(vec![msg]);
                }
                Err(e) => ui.info = vec![e],
            }
        }
        MenuCommand::PlayGuqin => match game.sim.play_guqin_melody() {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::PickpocketNpc(npc) => match game.sim.pickpocket_npc(npc) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenPocketCasing(nsid) => {
            game.sim
                .world_mut()
                .resource_mut::<sim_core::crime_justice::CrimeJusticeState>()
                .pending_ui_request = Some(format!("pocket:{nsid}"));
            game.revision += 1;
            ui.reset_with_info(vec!["Casing pockets...".to_string()]);
        }
        MenuCommand::TakeSteleRubbing(tsid) => match game.sim.take_stele_rubbing(tsid) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ServeBrigSentence => match game.sim.serve_brig_sentence() {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::UsePrisonMasterKey => match game.sim.use_prison_master_key() {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::BegForAlms => match game.sim.beg_for_alms() {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::EavesdropCrowd => match game.sim.eavesdrop_crowd_secrets() {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::PickUpAllAt(pos) => {
            let items = game.sim.items_at(pos);
            let mut picked = 0usize;
            for item in items {
                game.sim.submit(Action::PickUp(item.entity));
                game.sim.advance_until_input();
                picked += 1;
                if game.sim.player_pos() != Some(pos) {
                    break;
                }
            }
            game.revision += 1;
            let msg = if picked > 0 {
                format!("Picked up {picked} item(s).")
            } else {
                "Nothing left to pick up.".to_string()
            };
            game.sim
                .world_mut()
                .resource_mut::<sim_core::scene_popups::ScenePopupQueue>()
                .push_toast(msg.clone(), "info");
            ui.reset_with_info(vec![msg]);
        }
        MenuCommand::PickUpOneKeepOpen(pos, ent) => {
            game.sim.submit(Action::PickUp(ent));
            game.sim.advance_until_input();
            game.revision += 1;
            let remain = game.sim.items_at(pos);
            if !remain.is_empty() && game.sim.player_pos() == Some(pos) {
                let mut entries = Vec::new();
                if remain.len() > 1 {
                    entries.push(MenuItem::new(
                        format!("★ Pick Up All ({} items)", remain.len()),
                        MenuCommand::PickUpAllAt(pos),
                    ));
                }
                for it in remain {
                    entries.push(MenuItem::new(
                        format!("Pick up the {}", it.display_name),
                        MenuCommand::PickUpOneKeepOpen(pos, it.entity),
                    ));
                }
                entries.push(MenuItem::new("Cancel", MenuCommand::Close));
                ui.menu = Some(
                    ContextMenu::new(Some(pos), None, entries)
                        .with_slot_and_title(WindowSlot::ContextPopup, "Ground Loot"),
                );
            } else {
                ui.reset_with_info(vec!["Loot cleared.".to_string()]);
            }
        }
        MenuCommand::FishAt(pos) => match game.sim.fish_at_water(pos) {
            Ok(msg) => {
                game.revision += 1;
                game.sim
                    .world_mut()
                    .resource_mut::<sim_core::scene_popups::ScenePopupQueue>()
                    .push_toast(msg.clone(), "info");
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => {
                game.sim
                    .world_mut()
                    .resource_mut::<sim_core::scene_popups::ScenePopupQueue>()
                    .push_toast(e.clone(), "warn");
                ui.info = vec![e];
            }
        },
        MenuCommand::SectPoliticsAct(act) => match game.sim.sect_politics_act(act) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ContestPeakBudget(peak) => match game.sim.contest_peak_budget(peak) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::CouncilVote(motion, bribe) => match game.sim.council_vote(motion, bribe) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenQuestLog => {
            if game.sim.tutorial_state().active {
                game.sim.tutorial_ui_milestone("social_panel");
            }
            ui.mode = InputMode::Modal(PanelKind::QuestLog);
            ui.menu = None;
        }
        MenuCommand::OpenImperialCourt => {
            ui.mode = InputMode::Modal(PanelKind::ImperialCourt);
            ui.menu = None;
        }
        MenuCommand::ImperialAct(act) => match game.sim.imperial_action(act) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenAscensionPaths => {
            ui.mode = InputMode::Modal(PanelKind::AscensionPaths);
            ui.menu = None;
        }
        MenuCommand::AscensionPathAct(act) => match game.sim.ascension_path_action(act) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenTianjiScrolls => {
            ui.mode = InputMode::Modal(PanelKind::TianjiScrolls);
            ui.menu = None;
        }
        MenuCommand::TianjiAct(act) => match game.sim.tianji_action(act) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenFactionDiplomacy => {
            ui.mode = InputMode::Modal(PanelKind::FactionDiplomacy);
            ui.menu = None;
        }
        MenuCommand::WarDiplomacyAct(act) => match game.sim.war_diplomacy_action(act) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenAlchemyNatal => {
            ui.mode = InputMode::Modal(PanelKind::AlchemyNatal);
            ui.menu = None;
        }
        MenuCommand::NatalAlchemyAct(act) => match game.sim.natal_alchemy_action(act) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenPhysicianArts => {
            ui.mode = InputMode::Modal(PanelKind::PhysicianArts);
            ui.menu = None;
        }
        MenuCommand::MartialMedicineAct(act) => match game.sim.martial_medicine_action(act) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenEcologyDivination => {
            ui.mode = InputMode::Modal(PanelKind::EcologyDivination);
            ui.menu = None;
        }
        MenuCommand::EcologyPhenomenaAct(act) => match game.sim.ecology_action(act) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenCelestialDiyu => {
            ui.mode = InputMode::Modal(PanelKind::CelestialDiyu);
            ui.menu = None;
        }
        MenuCommand::CelestialDiyuAct(act) => match game.sim.celestial_diyu_action(act) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::AcceptQuest(qid) => match game.sim.accept_quest(qid) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ClaimQuestReward(qid) => match game.sim.claim_quest_reward(qid) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenSectOverview => {
            if game.sim.tutorial_state().active {
                game.sim.tutorial_ui_milestone("social_panel");
            }
            ui.mode = InputMode::Modal(PanelKind::SectOverview);
            ui.menu = None;
        }
        MenuCommand::FoundSect => match game.sim.found_sect_midrun(None) {
            Ok(msg) => {
                ui.info = vec![msg];
                game.revision += 1;
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ToggleSectControl => match game.sim.toggle_sect_control() {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::RecruitDisciple => match game.sim.recruit_outer_disciple() {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::TriggerSectWar => match game.sim.trigger_sect_war() {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenDesignate(pos) => {
            let mut entries: Vec<MenuItem> = sim_core::sect::FacilityKind::ALL
                .iter()
                .map(|&k| MenuItem::new(format!("Designate {} ({}, 3 stones)", k.label(), k.glyph()), MenuCommand::Designate(pos, Some(k))))
                .collect();
            entries.push(MenuItem::new("Clear facility designation", MenuCommand::Designate(pos, None)));
            if ui.last_menu_anchor.and_then(|(t, _)| t).is_some() {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(pos)));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, Some(pos), entries));
        }
        MenuCommand::Designate(pos, kind) => match game.sim.designate_facility(pos, kind) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::CycleDiscipleJob(id) => {
            let next_job = game
                .sim
                .sect_overview()
                .disciples
                .into_iter()
                .find(|d| d.id == id)
                .map(|d| d.job.next());
            if let Some(job) = next_job {
                match game.sim.assign_disciple_job(id, job) {
                    Ok(msg) => {
                        game.revision += 1;
                        ui.info = vec![msg];
                    }
                    Err(e) => ui.info = vec![e],
                }
            }
        }
        MenuCommand::OpenHeavenlyCourtMenu => {
            let ov = game.sim.immortal_overview();
            let mut entries = Vec::new();
            if !ov.ascended {
                entries.push(MenuItem::new("Challenge Ascension Tribulation", MenuCommand::AscendImmortal));
            } else {
                entries.push(MenuItem::new("Heavenly Court & Worlds Chronicle", MenuCommand::OpenHeavenlyCourtPanel));
                entries.push(MenuItem::new(
                    short_label(&format!("Sit Celestial Exam (Merit: {})", ov.merit), 54),
                    MenuCommand::TakeCelestialExam,
                ));
                entries.push(MenuItem::new("Travel Across 5 Realms & Planes ▸", MenuCommand::OpenCourtWorldsMenu));
                entries.push(MenuItem::new("Court Offices, Factions & Edicts ▸", MenuCommand::OpenCourtOfficesMenu));
                entries.push(MenuItem::new("Corrupt Bureaucracy & Altar ▸", MenuCommand::OpenCourtCorruptionMenu));
                let audit_lbl = if ov.pending_audit {
                    "! Imperial Censorate Audit Defense ▸"
                } else {
                    "Imperial Censorate & Audits ▸"
                };
                entries.push(MenuItem::new(audit_lbl, MenuCommand::OpenCourtAuditMenu));
            }
            if !ov.ascended {
                entries.push(MenuItem::new("Heavenly Court & Worlds Chronicle", MenuCommand::OpenHeavenlyCourtPanel));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(
                ContextMenu::new(None, None, entries)
                    .with_slot_and_title(WindowSlot::Crafting, "Heavenly Court"),
            );
        }
        MenuCommand::OpenCourtWorldsMenu => {
            let ov = game.sim.immortal_overview();
            let mut entries = Vec::new();
            for (i, (_, name, ratio, qi)) in ov.available_worlds.iter().enumerate() {
                entries.push(MenuItem::new(
                    short_label(&format!("Travel: {name} ({ratio}x, {qi}% qi)"), 54),
                    MenuCommand::TravelWorld(i as u16),
                ));
            }
            entries.push(MenuItem::new("← Back", MenuCommand::OpenHeavenlyCourtMenu));
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::OpenCourtOfficesMenu => {
            let ov = game.sim.immortal_overview();
            let mut entries = Vec::new();
            for (i, (_, name, _ministry, rank, merit_req, held)) in ov.offices.iter().enumerate() {
                let tag = if *held { " [Held]" } else { "" };
                entries.push(MenuItem::new(
                    short_label(&format!("Office R{rank}: {name} ({merit_req}m){tag}"), 54),
                    MenuCommand::ClaimOffice(i as u16),
                ));
            }
            entries.push(MenuItem::new("Pledge: Heavenly Court Ministries", MenuCommand::PledgeCourtFaction(0)));
            entries.push(MenuItem::new("Pledge: Imperial Censorate Clique", MenuCommand::PledgeCourtFaction(1)));
            entries.push(MenuItem::new("Pledge: Shattered Heaven Rebels", MenuCommand::PledgeCourtFaction(2)));
            entries.push(MenuItem::new("Edict: Decree of Immortal Rain", MenuCommand::IssueEdict(0)));
            entries.push(MenuItem::new("Edict: Astral Crusade Decree", MenuCommand::IssueEdict(1)));
            entries.push(MenuItem::new("Edict: Imperial Amnesty Seal", MenuCommand::IssueEdict(2)));
            entries.push(MenuItem::new("← Back", MenuCommand::OpenHeavenlyCourtMenu));
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::OpenCourtCorruptionMenu => {
            use sim_core::immortal::CourtCorruptionAction as C;
            let ov = game.sim.immortal_overview();
            let mut entries = vec![
                MenuItem::new("Bless Mortal Kin Tribulations (+Ward)", MenuCommand::CourtCorruptionAct(C::BlessKinTribulation)),
            ];
            if let Some((nid, nname, nrank)) = ov.mortal_nemeses.first() {
                entries.push(MenuItem::new(
                    short_label(&format!("Orbital-Smite {nname} (R{nrank})"), 54),
                    MenuCommand::CourtCorruptionAct(C::OrbitalSmiteNemesis(*nid)),
                ));
            } else {
                entries.push(MenuItem::new("Orbital-Smite Top Mortal Nemesis", MenuCommand::CourtCorruptionAct(C::OrbitalSmiteNemesis(0))));
            }
            entries.push(MenuItem::new("Whitewash Own Jade Karmic Ledger", MenuCommand::CourtCorruptionAct(C::WhitewashOwnKarma)));
            entries.push(MenuItem::new("Frame Black Wind Bandits (+1 Jade)", MenuCommand::CourtCorruptionAct(C::PlantFabricatedBounty(0))));
            entries.push(MenuItem::new("Frame Azure Cloud Sect (+1 Jade)", MenuCommand::CourtCorruptionAct(C::PlantFabricatedBounty(1))));
            entries.push(MenuItem::new("Smuggle Jade Down Ancestral Altar", MenuCommand::CourtCorruptionAct(C::SmuggleAltarJade)));
            entries.push(MenuItem::new("Smuggle Scripture Down Altar (10m)", MenuCommand::CourtCorruptionAct(C::SmuggleAltarScripture)));
            entries.push(MenuItem::new("← Back", MenuCommand::OpenHeavenlyCourtMenu));
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::OpenCourtAuditMenu => {
            use sim_core::immortal::CourtCorruptionAction as C;
            let ov = game.sim.immortal_overview();
            let mut entries = vec![
                MenuItem::new(
                    short_label(
                        &format!(
                            "Status: Evidence {}% | Heat {}%{}",
                            ov.corruption_evidence,
                            ov.purge_heat,
                            if ov.pending_audit { " [AUDIT!]" } else { "" }
                        ),
                        54,
                    ),
                    MenuCommand::Close,
                ),
                MenuItem::new("Bribe Censorate Auditor (-Evidence)", MenuCommand::CourtCorruptionAct(C::BribeCensorAuditor)),
                MenuItem::new("Burn Archive Jade Ledgers (6 Qi)", MenuCommand::CourtCorruptionAct(C::BurnJadeLedgers)),
                MenuItem::new("Frame Rival Court Official (+Merit)", MenuCommand::CourtCorruptionAct(C::FrameRivalOfficial)),
                MenuItem::new("Defy Warrant & Fight Inquisitors!", MenuCommand::CourtCorruptionAct(C::DefyAuditSquad)),
                MenuItem::new("Extort Corrupt Lords (Censor R6+)", MenuCommand::CourtCorruptionAct(C::ExtortCorruptLords)),
                MenuItem::new("← Back", MenuCommand::OpenHeavenlyCourtMenu),
                MenuItem::new("Cancel", MenuCommand::Close),
            ];
            let _ = &mut entries;
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::CourtCorruptionAct(act) => match game.sim.court_corruption_action(act) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenHeavenlyCourtPanel => {
            ui.mode = InputMode::Modal(PanelKind::HeavenlyCourt);
            ui.menu = None;
        }
        MenuCommand::AscendImmortal => match game.sim.ascend_to_immortal_realm() {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::TravelWorld(idx) => {
            let worlds = game.sim.immortal_overview().available_worlds;
            if let Some((wid, ..)) = worlds.get(idx as usize) {
                match game.sim.travel_world(wid) {
                    Ok(msg) => {
                        game.outcome = game.sim.advance_until_input();
                        game.generation += 1;
                        game.revision += 1;
                        ui.reset_with_info(vec![msg]);
                    }
                    Err(e) => ui.info = vec![e],
                }
            }
        }
        MenuCommand::TakeCelestialExam => match game.sim.take_celestial_exam() {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ClaimOffice(idx) => {
            let offices = game.sim.immortal_overview().offices;
            if let Some((oid, ..)) = offices.get(idx as usize) {
                match game.sim.claim_court_office(oid) {
                    Ok(msg) => {
                        game.revision += 1;
                        ui.info = vec![msg];
                    }
                    Err(e) => ui.info = vec![e],
                }
            }
        }
        MenuCommand::PledgeCourtFaction(which) => {
            let fid = match which {
                0 => "orthodox_court",
                1 => "censorate_clique",
                _ => "void_rebel_host",
            };
            match game.sim.pledge_court_faction(fid) {
                Ok(msg) => {
                    game.revision += 1;
                    ui.info = vec![msg];
                }
                Err(e) => ui.info = vec![e],
            }
        }
        MenuCommand::IssueEdict(kind) => match game.sim.issue_heavenly_edict(kind) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenDialogue(target) => {
            game.act(Action::Talk(target));
            if ui.mode == InputMode::Look {
                ui.mode = InputMode::Normal;
            }
            if game.sim.world().get::<sim_core::components::Dead>(target).is_none()
                && game.sim.world().get::<sim_core::components::HostileAi>(target).is_none()
                && game.sim.world().get::<sim_core::components::Persona>(target).is_some()
            {
                ui.pending_dialogue_sid = game
                    .sim
                    .world()
                    .get::<sim_core::components::StableId>(target)
                    .map(|s| s.0);
                ui.menu = None;
            }
        }
        MenuCommand::Close => {}
        _ => {
            super::execute_jianghu::execute_jianghu(game, ui, command);
            return;
        }
    }
    finalize_open_menu(game, ui);
    ui.revision += 1;
}
