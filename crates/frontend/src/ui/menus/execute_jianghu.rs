use super::*;
use crate::game::Game;
use sim_core::{Action, GridPos};

#[allow(clippy::too_many_lines)]
pub(super) fn execute_jianghu(game: &mut Game, ui: &mut UiState, command: MenuCommand) {
    match command {
        MenuCommand::OpenModReport => {
            ui.mode = InputMode::Modal(PanelKind::ModReport);
            ui.menu = None;
        }
        MenuCommand::OpenControls => {
            ui.mode = InputMode::Modal(PanelKind::Controls);
            ui.menu = None;
        }
        MenuCommand::WithdrawCurrency(kind) => {
            execute(game, ui, MenuCommand::Act(Action::WithdrawCurrency(kind)));
        }
        MenuCommand::OpenPouchMenu => {
            let mut entries = Vec::new();
            if let Some(player) = game.sim.controlled_creature()
                && let Some(w) = game.sim.wallet(player)
            {
                for ck in sim_core::components::CurrencyKind::ALL {
                    let cnt = w.count(ck);
                    if cnt > 0 {
                        entries.push(MenuItem::new(
                            format!("Draw 1 {} (have {cnt})", ck.label()),
                            MenuCommand::WithdrawCurrency(ck),
                        ));
                    }
                }
            }
            if entries.is_empty() {
                ui.info = vec!["Your currency pouch is empty.".to_string()];
                return;
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(
                ContextMenu::new(None, None, entries)
                    .with_slot_and_title(WindowSlot::ActionMenu, "Currency Pouch"),
            );
        }
        MenuCommand::BeginAimedAttack(target) => {
            use sim_core::components::AimTarget;
            let mut entries = vec![
                MenuItem::new("Strike Arm (disarm / cripple) [2 qi]", MenuCommand::Act(Action::AimedAttack(target, AimTarget::Arm))),
                MenuItem::new("Sweep Legs (cripple movement) [2 qi]", MenuCommand::Act(Action::AimedAttack(target, AimTarget::Legs))),
                MenuItem::new("Crack Skull (daze + wall knockback) [2 qi]", MenuCommand::Act(Action::AimedAttack(target, AimTarget::Head))),
                MenuItem::new("Shatter Lower Dantian (ruin qi) [4 qi]", MenuCommand::Act(Action::AimedAttack(target, AimTarget::Dantian))),
            ];
            if let Some(tile) = ui.last_menu_anchor.and_then(|(t, _)| t) {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(tile)));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::BeginTrade(merchant) => {
            let Some(player) = game.sim.controlled_creature() else { return };
            let Some(view) = game.sim.trade_view(player, merchant) else {
                ui.info = vec!["They have nothing to buy or sell right now.".to_string()];
                return;
            };
            ui.pending_trade_open = game
                .sim
                .world()
                .get::<sim_core::components::StableId>(merchant)
                .map(|s| (s.0, "shop".to_string()));
            let mut entries = vec![
                MenuItem::new(
                    format!(
                        "Buy wares from {} ({} stocked | pouch {} = {}c)...",
                        view.merchant_name,
                        view.for_sale.len(),
                        view.buyer_pouch,
                        view.buyer_total_copper
                    ),
                    MenuCommand::BeginBuyFrom(merchant),
                ),
                MenuItem::new(
                    format!(
                        "Sell carried items to {} ({} sellable | their purse {} = {}c)...",
                        view.merchant_name,
                        view.can_sell.len(),
                        view.merchant_pouch,
                        view.merchant_total_copper
                    ),
                    MenuCommand::BeginSellTo(merchant),
                ),
            ];
            if let Some(tile) = ui.last_menu_anchor.and_then(|(t, _)| t) {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(tile)));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::BeginBuyFrom(merchant) => {
            let Some(player) = game.sim.controlled_creature() else { return };
            let Some(view) = game.sim.trade_view(player, merchant) else {
                ui.info = vec!["They have nothing to trade right now.".to_string()];
                return;
            };
            let mut entries: Vec<MenuItem> = view
                .for_sale
                .into_iter()
                .map(|offer| {
                    MenuItem::new(
                        format!("Buy {} ({:.1} wt), {}c", offer.name, offer.weight, offer.price_copper),
                        MenuCommand::Act(Action::BuyItem(merchant, offer.item)),
                    )
                })
                .collect();
            if entries.is_empty() {
                entries.push(MenuItem::new(format!("({} has nothing left for sale)", view.merchant_name), MenuCommand::BeginTrade(merchant)));
            }
            entries.push(MenuItem::new("← Back", MenuCommand::BeginTrade(merchant)));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::BeginSellTo(merchant) => {
            let Some(player) = game.sim.controlled_creature() else { return };
            let Some(view) = game.sim.trade_view(player, merchant) else {
                ui.info = vec!["They have nothing to trade right now.".to_string()];
                return;
            };
            let mut entries: Vec<MenuItem> = view
                .can_sell
                .into_iter()
                .map(|offer| {
                    MenuItem::new(
                        format!("Sell {} ({:.1} wt), +{}c", offer.name, offer.weight, offer.price_copper),
                        MenuCommand::Act(Action::SellItem(merchant, offer.item)),
                    )
                })
                .collect();
            if entries.is_empty() {
                entries.push(MenuItem::new("(No unequipped tradeable items in pack)", MenuCommand::BeginTrade(merchant)));
            }
            entries.push(MenuItem::new("← Back", MenuCommand::BeginTrade(merchant)));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::HarvestOrgan(target, kind) => match game.sim.harvest_organ(target, kind) {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::RefineCorpsePuppet(target) => match game.sim.refine_corpse_puppet(target) {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::PrisonAct(act) => match game.sim.prison_action(act) {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ShackleCaptive(target) => match game.sim.shackle_captive(target) {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::CaptiveAct(target, act) => match game.sim.captive_action(target, act) {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenSectMerit => {
            if let Err(e) = game.sim.can_use_sect_exchange() {
                ui.info = vec![e];
            } else {
                let merit = game.sim.sect_merit();
                ui.info = vec![format!("SECT MERIT EXCHANGE, Current Merit: {merit}")];
                let mut entries = vec![
                    MenuItem::new("Donate 2 spirit stones (+10 merit)", MenuCommand::SectDonateStones(2)),
                    MenuItem::new("Donate contraband/herbs from pack ▸", MenuCommand::OpenSectDonateItem),
                ];
                for (i, offer) in sim_core::commerce::sect_merit_catalog().iter().enumerate() {
                    entries.push(MenuItem::new(
                        format!("{} ({}m)", offer.name, offer.merit_cost),
                        MenuCommand::SectExchange(i as u8),
                    ));
                }
                entries.push(MenuItem::new("Close", MenuCommand::Close));
                ui.menu = Some(ContextMenu::sub(ui, None, entries));
            }
        }
        MenuCommand::SectDonateStones(n) => {
            match game.sim.sect_merit_donate_stones(n) {
                Ok(msg) => {
                    game.revision += 1;
                    ui.info = vec![msg];
                }
                Err(e) => ui.info = vec![e],
            }
            execute(game, ui, MenuCommand::OpenSectMerit);
        }
        MenuCommand::OpenSectDonateItem => {
            let mut entries = Vec::new();
            if let Some(p) = game.sim.controlled_creature()
                && let Some(inv) = game.sim.inventory(p)
            {
                for item in inv.carried.iter().take(9) {
                    entries.push(MenuItem::new(
                        format!("Donate {}", item.display_name),
                        MenuCommand::SectDonateItem(item.entity),
                    ));
                }
            }
            if entries.is_empty() {
                entries.push(MenuItem::new("(No items in pack)", MenuCommand::OpenSectMerit));
            }
            entries.push(MenuItem::new("← Back", MenuCommand::OpenSectMerit));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::SectDonateItem(item) => {
            match game.sim.sect_merit_donate_item(item) {
                Ok(msg) => {
                    game.revision += 1;
                    ui.info = vec![msg];
                }
                Err(e) => ui.info = vec![e],
            }
            execute(game, ui, MenuCommand::OpenSectMerit);
        }
        MenuCommand::SectExchange(idx) => match game.sim.sect_merit_exchange(idx) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => {
                ui.info = vec![e];
                execute(game, ui, MenuCommand::OpenSectMerit);
            }
        },
        MenuCommand::OpenAuction => match game.sim.open_auction() {
            Ok(banner) => {
                game.revision += 1;
                let broker_sid = game.sim.player_pos().and_then(|ppos| {
                    game.sim
                        .world()
                        .iter_entities()
                        .filter_map(|er| {
                            let k = er.get::<sim_core::components::CreatureKind>()?;
                            let pos = er.get::<sim_core::GridPos>()?;
                            let sid = er.get::<sim_core::components::StableId>()?.0;
                            (k.0 == "shadow_broker"
                                && er.get::<sim_core::components::Dead>().is_none()
                                && er.get::<sim_core::components::HostileAi>().is_none())
                            .then_some((pos.chebyshev(ppos), sid))
                        })
                        .min_by_key(|(d, _)| *d)
                        .map(|(_, sid)| sid)
                }).unwrap_or(0);
                ui.pending_trade_open = Some((broker_sid, "auction".to_string()));
                show_auction_menu(game, ui, Some(banner));
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::AuctionRefresh => show_auction_menu(game, ui, None),
        MenuCommand::AuctionBid(jump) => match game.sim.auction_bid(jump) {
            Ok(msg) => {
                game.revision += 1;
                show_auction_menu(game, ui, Some(msg));
            }
            Err(e) => show_auction_menu(game, ui, Some(e)),
        },
        MenuCommand::AuctionIntimidate => match game.sim.auction_intimidate() {
            Ok(msg) => {
                game.revision += 1;
                show_auction_menu(game, ui, Some(msg));
            }
            Err(e) => show_auction_menu(game, ui, Some(e)),
        },
        MenuCommand::AuctionPass => match game.sim.auction_pass() {
            Ok(msg) => {
                game.revision += 1;
                show_auction_menu(game, ui, Some(msg));
            }
            Err(e) => show_auction_menu(game, ui, Some(e)),
        },
        MenuCommand::OpenAuctionConsign => {
            let mut entries = Vec::new();
            if let Some(p) = game.sim.controlled_creature()
                && let Some(inv) = game.sim.inventory(p)
            {
                for item in inv.carried.iter().take(9) {
                    entries.push(MenuItem::new(
                        format!("Consign {}", item.display_name),
                        MenuCommand::AuctionConsign(item.entity),
                    ));
                }
            }
            if entries.is_empty() {
                entries.push(MenuItem::new("(No items in pack)", MenuCommand::AuctionRefresh));
            }
            entries.push(MenuItem::new("← Back", MenuCommand::AuctionRefresh));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::AuctionConsign(item) => match game.sim.auction_consign(item) {
            Ok(msg) => {
                game.revision += 1;
                show_auction_menu(game, ui, Some(msg));
            }
            Err(e) => show_auction_menu(game, ui, Some(e)),
        },
        MenuCommand::AuctionStalk(idx) => match game.sim.auction_stalk_winner(idx) {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => show_auction_menu(game, ui, Some(e)),
        },
        MenuCommand::OpenLearnSkills(npc) => {
            let offers = game.sim.teachable_skills(npc);
            let mut entries: Vec<MenuItem> = offers
                .into_iter()
                .map(|o| {
                    let lbl = format!("{} Lv{} ({})", short_label(&o.name, 26), o.teacher_level, short_label(&o.access_note, 16));
                    MenuItem::new(lbl, MenuCommand::LearnSkillFromNpc(npc, o.skill_ref))
                })
                .collect();
            if entries.is_empty() {
                entries.push(MenuItem::new("(No unfamiliar skills available)", MenuCommand::Close));
            }
            if let Some(tile) = ui.last_menu_anchor.and_then(|(t, _)| t) {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(tile)));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::LearnSkillFromNpc(npc, skill) => match game.sim.learn_skill_from_npc(npc, skill) {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
                execute(game, ui, MenuCommand::OpenLearnSkills(npc));
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenCustomArtMenu => {
            use sim_core::dao_creation::CustomArtKind as K;
            let mut entries = vec![
                MenuItem::new("Found Martial Strike ▸", MenuCommand::OpenCustomArtDaoMenu(K::MartialStrike)),
                MenuItem::new("Found Qi Projection ▸", MenuCommand::OpenCustomArtDaoMenu(K::QiBolt)),
                MenuItem::new("Found Footwork Art ▸", MenuCommand::OpenCustomArtDaoMenu(K::FootworkLeap)),
                MenuItem::new("Found Breathing Recovery ▸", MenuCommand::OpenCustomArtDaoMenu(K::GuardHeal)),
                MenuItem::new("Found Cultivation Scripture ▸", MenuCommand::OpenCustomArtDaoMenu(K::CultivationMethod)),
            ];
            for (idx, art) in game.sim.custom_arts_view().into_iter().enumerate() {
                let sname = short_label(&art.name, 24);
                entries.push(MenuItem::new(
                    format!("Revise {sname} ({}%)", art.perfection),
                    MenuCommand::ReviseCustomArt(idx as u16),
                ));
                entries.push(MenuItem::new(
                    format!("Transcribe {sname} (Jade Slip)"),
                    MenuCommand::TranscribeCustomArt(idx as u16),
                ));
            }
            entries.push(MenuItem::new("← Back", MenuCommand::OpenCultivation));
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(
                ContextMenu::new(None, None, entries)
                    .with_slot_and_title(WindowSlot::ActionMenu, "Custom Dao Art Synthesis"),
            );
        }
        MenuCommand::OpenCustomArtDaoMenu(kind) => {
            let player_daos = game
                .sim
                .controlled_creature()
                .and_then(|p| game.sim.world().get::<sim_core::components::DaoMastery>(p))
                .map(|dm| dm.daos.clone())
                .unwrap_or_default();
            let dao_ids: Vec<String> = game.sim.content().daos.keys().cloned().collect();
            let mut indexed: Vec<(usize, String, u32)> = dao_ids
                .into_iter()
                .enumerate()
                .map(|(i, id)| {
                    let pts = player_daos.get(&id).copied().unwrap_or(0);
                    (i, id, pts)
                })
                .collect();
            indexed.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.1.cmp(&b.1)));
            let mut entries: Vec<MenuItem> = indexed
                .into_iter()
                .map(|(idx, id, pts)| {
                    MenuItem::new(
                        format!("{} ({pts} pts)", short_label(&capitalize(&id), 24)),
                        MenuCommand::CreateCustomArt(kind, idx as u16),
                    )
                })
                .collect();
            entries.push(MenuItem::new("← Back", MenuCommand::OpenCustomArtMenu));
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(
                ContextMenu::new(None, None, entries)
                    .with_slot_and_title(WindowSlot::ActionMenu, "Choose Dao Path"),
            );
        }
        MenuCommand::CreateCustomArt(kind, dao_idx) => {
            let dao_id = game.sim.content().daos.keys().nth(dao_idx as usize).cloned();
            if let Some(dao) = dao_id {
                let spec = sim_core::dao_creation::CustomArtSpec {
                    name: String::new(),
                    kind,
                    dao,
                    element: None,
                    ..Default::default()
                };
                match game.sim.create_custom_art(spec) {
                    Ok(msg) => {
                        game.revision += 1;
                        ui.info = vec![msg];
                        execute(game, ui, MenuCommand::OpenCustomArtMenu);
                    }
                    Err(e) => ui.info = vec![e],
                }
            }
        }
        MenuCommand::ReviseCustomArt(idx) => {
            let art_id = game.sim.custom_arts_view().get(idx as usize).map(|a| a.id.clone());
            if let Some(id) = art_id {
                match game.sim.revise_custom_art(&id) {
                    Ok(msg) => {
                        game.revision += 1;
                        ui.info = vec![msg];
                        execute(game, ui, MenuCommand::OpenCustomArtMenu);
                    }
                    Err(e) => ui.info = vec![e],
                }
            }
        }
        MenuCommand::TranscribeCustomArt(idx) => {
            let art_id = game.sim.custom_arts_view().get(idx as usize).map(|a| a.id.clone());
            if let Some(id) = art_id {
                match game.sim.transcribe_art_manual(&id) {
                    Ok(_) => {
                        game.revision += 1;
                        ui.info = vec!["Inscribed Jade Slip created in your bag.".to_string()];
                    }
                    Err(e) => ui.info = vec![e],
                }
            }
        }
        MenuCommand::SealingArrayAct(array, act) => match game.sim.sealing_array_action(array, act) {
            Ok(msg) => {
                game.revision += 1;
                if game.sim.all_players_dead() {
                    game.outcome = AdvanceOutcome::PlayerDead;
                }
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::FormationAct(array, act) => match game.sim.formation_action(array, act) {
            Ok(msg) => {
                game.revision += 1;
                if game.sim.all_players_dead() {
                    game.outcome = AdvanceOutcome::PlayerDead;
                }
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::CropAct(crop, act) => match game.sim.crop_action(crop, act) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::AncientPrisonerAct(prisoner, act) => match game.sim.ancient_prisoner_action(prisoner, act) {
            Ok(msg) => {
                game.revision += 1;
                if game.sim.all_players_dead() {
                    game.outcome = AdvanceOutcome::PlayerDead;
                }
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenRingSoulMenu(ring) => {
            use sim_core::possession::RingSoulAction as R;
            let ring_opt = game
                .sim
                .world()
                .get::<sim_core::components::ItemInstance>(ring)
                .and_then(|i| i.ring_soul.as_ref());
            let note = ring_opt
                .map(|r| format!("{} [{}] ({}% ero, {}% trust)", short_label(&r.mentor_name, 16), r.dao, r.erosion, r.trust));
            let aid_ready = ring_opt.is_some_and(|r| r.trust >= 60 && !r.breakthrough_aid_used);
            let mut entries = Vec::new();
            if let Some(header) = note {
                entries.push(MenuItem::new(header, MenuCommand::Close));
            }
            entries.push(MenuItem::new("Seek Dao Guidance (+Dao/+Soul)", MenuCommand::RingSoulAct(ring, R::SeekGuidance)));
            entries.push(MenuItem::new("Learn Ring's Secret Art", MenuCommand::RingSoulAct(ring, R::LearnSecretSkill)));
            entries.push(MenuItem::new("Borrow Ring Power (+Qi/+HP)", MenuCommand::RingSoulAct(ring, R::BorrowPower)));
            entries.push(MenuItem::new("Nourish Ring Soul (+Trust, 1S)", MenuCommand::RingSoulAct(ring, R::NourishMentor)));
            entries.push(MenuItem::new("Calm Soul Erosion (-30%, 1S/Incense)", MenuCommand::RingSoulAct(ring, R::CalmErosion)));
            if aid_ready {
                entries.push(MenuItem::new("Ancestor Breakthrough Aid (+12%)", MenuCommand::RingSoulAct(ring, R::MentorBreakthroughAid)));
            }
            entries.push(MenuItem::new("Exorcise Remnant Soul", MenuCommand::RingSoulAct(ring, R::Exorcise)));
            entries.push(MenuItem::new("← Back", MenuCommand::OpenItemMenu(ring)));
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, None, entries));
        }
        MenuCommand::RingSoulAct(ring, act) => match game.sim.ring_soul_action(ring, act) {
            Ok(msg) => {
                game.revision += 1;
                if game.sim.all_players_dead() {
                    game.outcome = AdvanceOutcome::PlayerDead;
                    ui.reset_with_info(vec![msg]);
                } else {
                    let exorcised = game
                        .sim
                        .world()
                        .get::<sim_core::components::ItemInstance>(ring)
                        .and_then(|i| i.ring_soul.as_ref())
                        .is_none_or(|r| r.exorcised);
                    ui.info = vec![msg];
                    if exorcised {
                        ui.menu = None;
                    } else {
                        execute(game, ui, MenuCommand::OpenRingSoulMenu(ring));
                    }
                }
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::PonderStele(stele) => match game.sim.ponder_stele(stele) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::SnatchSentientPill(pill) => match game.sim.snatch_sentient_pill(pill) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::PossessBody(target) => match game.sim.possess_body(target) {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ReturnOriginalBody => match game.sim.return_to_original_body() {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::EnterOverworld => match game.sim.enter_overworld() {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(_) => {
                execute(game, ui, MenuCommand::OpenOverworld);
            }
        },
        MenuCommand::EnterLocalTile => match game.sim.enter_local_tile() {
            Ok(msg) => {
                game.outcome = game.sim.advance_until_input();
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ToggleSwordFlight => match game.sim.toggle_sword_flight() {
            Ok(msg) => {
                game.revision += 1;
                ui.info = vec![msg];
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::MarchOverworld(site_id) => {
            if !game.sim.in_overworld_map() {
                let _ = game.sim.enter_overworld();
            }
            if let Some((x, y, sname)) = game
                .sim
                .world_state()
                .sites
                .iter()
                .find(|s| s.id == site_id)
                .map(|s| (s.x, s.y, s.name.clone()))
            {
                game.generation += 1;
                game.revision += 1;
                game.act(Action::TravelTo(GridPos::new(x, y)));
                ui.reset_with_info(vec![format!("Marching toward {sname} [{x},{y}]...")]);
            } else {
                ui.info = vec!["Unknown site destination.".to_string()];
            }
        }
        MenuCommand::DigWall(pos) => match game.sim.dig_wall(pos) {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ConstructDongfu(pos, kind) => match game.sim.construct_dongfu(pos, kind) {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::InspectFengShui(pos) => {
            let fs = game.sim.feng_shui_at(pos);
            let jur = game.sim.current_jurisdiction_label();
            let mut info = vec![
                format!(
                    "Feng Shui: {} (score {:+}) | Med {:+}% | Alch {:+}",
                    fs.grade.label(),
                    fs.score,
                    fs.meditation_pct,
                    fs.alchemy_bonus
                ),
                format!(
                    "Parcel: {jur} | Enclosed: {} ({} tiles)",
                    if fs.enclosed { "yes" } else { "no" },
                    fs.room_tiles
                ),
            ];
            for n in fs.notes {
                info.push(format!("  - {n}"));
            }
            ui.info = info;
        }
        MenuCommand::BuyLandDeed => match game.sim.buy_land_deed() {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::PayLandTax(target) => match game.sim.pay_land_tax(target) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::StartGateChallenge => match game.sim.start_gate_challenge() {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::EnterTournament => match game.sim.enter_tournament() {
            Ok(msg) => {
                game.generation += 1;
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::VisitTeahouse => match game.sim.visit_teahouse() {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ImpostorAct(target, act) => match game.sim.impostor_action(target, act) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ToggleSpeciesForm => match game.sim.toggle_species_form() {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::SculptVisage => match game.sim.sculpt_bone_visage() {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::CycleAuraStance => {
            if let Some(p) = game.sim.player() {
                let next = sim_core::weiya::aura_stance_of(game.sim.world(), p).cycle_next();
                sim_core::weiya::set_aura_stance(game.sim.world_mut(), p, next);
                game.revision += 1;
            }
        }
        MenuCommand::UnmaskHorrify => match game.sim.unmask_horrify() {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::WashSpiritSpring => match game.sim.wash_in_spirit_spring() {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenDevourMetal => {
            let mut entries: Vec<MenuItem> = game
                .sim
                .metallic_inventory_items()
                .into_iter()
                .take(8)
                .map(|(it, name)| MenuItem::new(short_label(&format!("Devour {name}"), 54), MenuCommand::DevourMetal(it)))
                .collect();
            if entries.is_empty() {
                entries.push(MenuItem::new("(No metallic gear in pack)", MenuCommand::Close));
            }
            let ppos = game.sim.player_pos();
            if let Some(pos) = ppos {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileSubmenu(pos, TileSubcategory::SpeciesMenu(pos))));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, ppos, entries));
        }
        MenuCommand::DevourMetal(item) => match game.sim.devour_metal_item(item) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::BondWielder(target) => match game.sim.bond_wielder(target) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::DetachWielder => match game.sim.detach_wielder() {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::WhisperWielderDao => match game.sim.wielder_whisper_dao() {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::StitchCorpse(target) => match game.sim.stitch_corpse_flesh(target) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::OpenStokeFurnace => {
            let mut entries = vec![MenuItem::new("Burn 1 Spirit Stone from Pouch", MenuCommand::StokeFurnacePouch)];
            for (it, name) in game.sim.fuel_inventory_items().into_iter().take(7) {
                entries.push(MenuItem::new(short_label(&format!("Burn {name}"), 54), MenuCommand::StokeFurnace(it)));
            }
            let ppos = game.sim.player_pos();
            if let Some(pos) = ppos {
                entries.push(MenuItem::new("← Back", MenuCommand::OpenTileSubmenu(pos, TileSubcategory::SpeciesMenu(pos))));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(ContextMenu::sub(ui, ppos, entries));
        }
        MenuCommand::StokeFurnace(item) => match game.sim.stoke_chest_furnace(item) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::StokeFurnacePouch => match game.sim.stoke_chest_furnace_from_pouch() {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::GhostPhase(dir) => match game.sim.species_phase_step(dir) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::FurnitureAct(sid, act) => {
            let loc_before = game.travel_loc_key();
            match game.sim.furniture_action(sid, act) {
                Ok(msg) => {
                    if game.travel_loc_key() != loc_before {
                        game.generation += 1;
                    }
                    game.revision += 1;
                    ui.reset_with_info(vec![msg]);
                    if act == sim_core::furniture::FurnitureAction::InspectStorage {
                        ui.active_storage_chest_sid = Some(sid);
                        ui.pending_storage_open = Some(sid);
                    }
                }
                Err(e) => ui.info = vec![e],
            }
        }
        MenuCommand::StorytellerAct(sid, act) => match game.sim.storyteller_action(sid, act, true) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::DrinkingDuel(sid) => match game.sim.challenge_drinking_duel(sid, true) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::HarvestNode(node) => match game.sim.harvest_node(node) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::SearchTrapdoors => match game.sim.search_nearby_secrets() {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ToggleFengShuiOverlay => {
            if game.sim.tutorial_state().active {
                game.sim.tutorial_ui_milestone("feng_shui_overlay");
            }
            ui.feng_shui_overlay = !ui.feng_shui_overlay;
            game.revision += 1;
            let state = if ui.feng_shui_overlay {
                let rooms = game.sim.inspect_feng_shui_rooms();
                let cur = game.sim.player_pos().map(|p| game.sim.feng_shui_at(p));
                let cur_note = cur.map_or_else(String::new, |r| {
                    format!(" Here: {} [{} {:+}]", r.room_role.label(), r.grade.short_label(), r.score)
                });
                format!("Feng Shui Room Overlay ON ({} enclosed room(s)).{cur_note}", rooms.len())
            } else {
                "Feng Shui Room Overlay OFF.".to_string()
            };
            ui.info = vec![state];
        }
        MenuCommand::OpenArchitectMenu => {
            let Some(ppos) = game.sim.player_pos() else { return };
            let cur_tile = game.sim.tile_map().get(ppos);
            let adj_water = sim_core::Direction::ALL
                .into_iter()
                .map(|d| ppos.step(d))
                .find(|p| game.sim.tile_map().get(*p).is_water());
            let adj_empty = sim_core::Direction::ALL
                .into_iter()
                .map(|d| ppos.step(d))
                .find(|p| game.sim.tile_map().is_walkable(*p) && !game.sim.tile_map().get(*p).is_water());
            let mut entries = vec![
                MenuItem::new("Toggle Feng Shui Overlay (Shift+F)", MenuCommand::ToggleFengShuiOverlay),
                MenuItem::new("Lay Wood Floor here (1x Timber Plank)", MenuCommand::ArchitectFloor(ppos, sim_core::Tile::WoodFloor)),
                MenuItem::new("Lay Flagstone Road here (1x Cut Stone)", MenuCommand::ArchitectFloor(ppos, sim_core::Tile::PavedRoad)),
                MenuItem::new("Lay Jade Chamber Tile here (1x Jade Slab)", MenuCommand::ArchitectFloor(ppos, sim_core::Tile::JadeFloor)),
            ];
            if let Some(wpos) = adj_water {
                entries.push(MenuItem::new("Build Timber Bridge (2x Timber Plank)", MenuCommand::ArchitectFloor(wpos, sim_core::Tile::Bridge)));
            }
            if let Some(epos) = adj_empty {
                entries.push(MenuItem::new("Build Lattice Window East/Adj (1x Plank)", MenuCommand::ArchitectWall(epos, true)));
                entries.push(MenuItem::new("Build Stone/Wood Wall Adj (1x Block/Plank)", MenuCommand::ArchitectWall(epos, false)));
                if let Some(player) = game.sim.player()
                    && let Some(inv) = game.sim.inventory(player)
                {
                    for it in inv.carried {
                        if let Some(inst) = game.sim.world().get::<sim_core::components::ItemInstance>(it.entity)
                            && inst.furniture_def.is_some()
                        {
                            entries.push(MenuItem::new(
                                short_label(&format!("Place {}", it.display_name), 54),
                                MenuCommand::PlaceFurnitureKit(it.entity, epos),
                            ));
                        }
                    }
                }
            }
            let _ = cur_tile;
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(
                ContextMenu::new(Some(ppos), None, entries)
                    .with_slot_and_title(WindowSlot::ActionMenu, "Dongfu Architect"),
            );
        }
        MenuCommand::ArchitectFloor(pos, tile) => match game.sim.lay_architect_floor(pos, tile) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ArchitectWall(pos, is_window) => match game.sim.build_architect_wall(pos, is_window) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::PlaceFurnitureKit(kit, pos) => match game.sim.place_furniture_kit(kit, pos) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::SettleWithGlance(sid) => match game.sim.settle_with_glance(sid, true) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::SpareBindLifeDebt(sid) => match game.sim.spare_and_bind_debt(sid, true) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::SilenceWitnessEvidence(eid) => match game.sim.silence_witness_evidence(eid, true) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::HiddenSweeperAct(sid, humble) => match game.sim.interact_hidden_sweeper(sid, humble, true) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        MenuCommand::ImpartChuanGong(sid) => match game.sim.impart_chuan_gong(sid, true) {
            Ok(msg) => {
                game.revision += 1;
                ui.reset_with_info(vec![msg]);
            }
            Err(e) => ui.info = vec![e],
        },
        _ => {}
    }
    finalize_open_menu(game, ui);
    ui.revision += 1;
}
