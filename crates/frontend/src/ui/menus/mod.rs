mod execute;
mod execute_jianghu;
pub use execute::execute;

use super::*;
use crate::game::Game;
use sim_core::{Action, AdvanceOutcome, Entity, GridPos};

pub fn build_menu_snapshot(menu: &ContextMenu) -> MenuSnapshot {
    let visible = menu.visible();
    let mut rows = Vec::with_capacity(visible.len());
    for i in visible.clone() {
        let item = &menu.items[i];
        let num = (i - menu.scroll + 1) % 10;
        rows.push((format!("{num}. {}", item.label), menu.hovered == Some(i)));
    }
    let mut all_rows = Vec::with_capacity(menu.items.len());
    for (i, item) in menu.items.iter().enumerate() {
        let prefix = if i < 9 {
            format!("{}. ", i + 1)
        } else if i == 9 {
            "0. ".to_string()
        } else {
            format!("{}. ", i + 1)
        };
        all_rows.push((format!("{prefix}{}", item.label), menu.hovered == Some(i)));
    }
    let footer = (menu.items.len() > menu.max_rows).then(|| {
        format!("{}-{} of {}  (scroll for more)", visible.start + 1, visible.end, menu.items.len())
    });
    MenuSnapshot {
        kind: menu.slot.key().to_string(),
        title: menu.title.clone(),
        x: menu.origin.0,
        y: menu.origin.1,
        width: menu.width,
        row_height: menu.row_height,
        padding: MENU_PADDING,
        rows,
        all_rows,
        footer,
    }
}

pub fn finalize_open_menu(game: &Game, ui: &mut UiState) {
    let tut = game.sim.tutorial_state();
    let tut_active = tut.active && !tut.completed;
    ui.tutorial_banner_active = tut_active;
    let override_pos = ui.menu.as_ref().and_then(|m| match m.slot {
        WindowSlot::Crafting => ui.crafting_menu_origin,
        WindowSlot::ActionMenu => ui.floating_menu_origin,
        WindowSlot::ContextPopup => ui.popup_menu_origin,
        WindowSlot::Sect => ui.floating_menu_origin,
    });
    if let Some(menu) = ui.menu.as_mut() {
        menu.apply_layout_with(ui.last_window, ui.touch_mode, tut_active, override_pos);
    }
}

pub(super) fn short_label(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}..", s.chars().take(max.saturating_sub(2)).collect::<String>())
    }
}

pub(super) fn nearby_sealing_array(game: &Game, player_pos: GridPos, tile: GridPos) -> Option<Entity> {
    let world = game.sim.world();
    let reg = game.sim.content();
    for er in world.iter_entities() {
        if let (Some(pos), Some(pf)) = (er.get::<GridPos>(), er.get::<sim_core::components::PlacedFormation>())
            && let Some(def) = reg.formations.get(&pf.def_id)
            && def.kind == sim_core::content::FormationKind::SealingArray
            && player_pos.chebyshev(*pos) <= def.radius + 1
            && (*pos == tile || (tile == player_pos && tile.chebyshev(*pos) <= def.radius))
        {
            return Some(er.id());
        }
    }
    None
}

pub(super) fn nearby_formation(game: &Game, player_pos: GridPos, tile: GridPos) -> Option<(Entity, String, bool)> {
    let world = game.sim.world();
    let reg = game.sim.content();
    for er in world.iter_entities() {
        if let (Some(pos), Some(pf)) = (er.get::<GridPos>(), er.get::<sim_core::components::PlacedFormation>())
            && let Some(def) = reg.formations.get(&pf.def_id)
            && def.kind != sim_core::content::FormationKind::SealingArray
            && player_pos.chebyshev(*pos) <= def.radius + 2
            && (*pos == tile || (tile == player_pos && tile.chebyshev(*pos) <= def.radius))
        {
            let lbl = if pf.hostile_array {
                format!("Array Eye: {} ▸", short_label(&def.name, 22))
            } else {
                format!("Array: {} ▸", short_label(&def.name, 26))
            };
            return Some((er.id(), lbl, pf.hostile_array));
        }
    }
    None
}

pub(super) fn nearby_stele_at(game: &Game, player_pos: GridPos, tile: GridPos) -> Option<Entity> {
    if player_pos.chebyshev(tile) > 1 {
        return None;
    }
    game.sim.world().iter_entities().find_map(|er| {
        (er.get::<GridPos>() == Some(&tile)
            && er.get::<sim_core::components::ItemKind>().is_some_and(|k| k.0 == "sword_scar_stele"))
        .then_some(er.id())
    })
}

pub(super) fn furniture_at(game: &Game, tile: GridPos) -> Option<(u64, String, sim_core::components::PlacedFurniture)> {
    game.sim.world().iter_entities().find_map(|er| {
        let pos = er.get::<GridPos>()?;
        let pf = er.get::<sim_core::components::PlacedFurniture>()?;
        if *pos != tile || pf.concealed {
            return None;
        }
        let sid = er.get::<sim_core::components::StableId>()?.0;
        let name = er
            .get::<sim_core::components::DisplayName>()
            .map_or_else(|| pf.def_id.clone(), |d| d.0.clone());
        Some((sid, name, pf.clone()))
    })
}

pub(super) fn harvest_node_at(game: &Game, tile: GridPos) -> Option<(Entity, String, sim_core::components::HarvestableNode)> {
    game.sim.world().iter_entities().find_map(|er| {
        let pos = er.get::<GridPos>()?;
        let hn = er.get::<sim_core::components::HarvestableNode>()?;
        if *pos != tile || hn.remaining == 0 {
            return None;
        }
        let name = er
            .get::<sim_core::components::DisplayName>()
            .map_or_else(|| hn.node_kind.clone(), |d| d.0.clone());
        Some((er.id(), name, hn.clone()))
    })
}

pub(super) fn can_possess_body(game: &Game, player: Entity, target: Entity, player_pos: GridPos, tile: GridPos) -> bool {
    if target == player || player_pos.chebyshev(tile) > 3 {
        return false;
    }
    let world = game.sim.world();
    let reg = game.sim.content();
    let nascent_ord = reg.realms.get("nascent_soul").map_or(5, |r| r.order);
    let player_ord = world
        .get::<sim_core::components::Cultivation>(player)
        .and_then(|c| reg.realms.get(&c.realm))
        .map_or(0, |r| r.order);
    if player_ord < nascent_ord || world.get::<sim_core::dungeon::RealmGuardian>(target).is_some() {
        return false;
    }
    world.get::<sim_core::components::CorpsePuppet>(target).is_some()
        || world.get::<sim_core::components::Health>(target).is_some_and(|h| h.current * 100 <= h.max * 40)
}

/// Context-sensitive root actions for a tile, organized into clean expandable subcategories.
pub fn build_tile_menu(game: &mut Game, tile: GridPos) -> Vec<MenuItem> {
    let views = game.sim.entity_views();
    let player = views.iter().find(|v| v.is_player && !v.dead);
    let mut items = Vec::new();

    if let Some(player) = player {
        if game.sim.in_overworld_map() {
            if tile == player.pos {
                let label = match game.sim.world_state().site_at(tile.x, tile.y).filter(|s| s.discovered) {
                    Some(s) => format!("Enter {} (>)", s.name),
                    None => "Enter local area here (>)".to_string(),
                };
                items.push(MenuItem::new(label, MenuCommand::EnterLocalTile));
            }
            items.push(MenuItem::new("Toggle Sword-Flight", MenuCommand::ToggleSwordFlight));
            if tile != player.pos && game.sim.tile_map().is_walkable(tile) && game.sim.is_explored(tile) {
                items.push(MenuItem::new("March here", MenuCommand::Act(Action::TravelTo(tile))));
            }
            items.push(MenuItem::new("Overworld Sites & Fast-Travel ▸", MenuCommand::OpenOverworld));
            items.push(MenuItem::new("Inspect", MenuCommand::Inspect(tile)));
            items.push(MenuItem::new("Cancel", MenuCommand::Close));
            return items;
        }
        // Capital Gatekeeper Toll / Reputation / Bribe dialogue options when standing near locked gates.
        if sim_core::mortal_empire::is_imperial_site(game.sim.world()) && player.pos.chebyshev(tile) <= 2 {
            let emp = game.sim.mortal_empire();
            let outer_locked = !emp.city_gate_cleared && !emp.is_court_protected();
            let palace_locked = !emp.palace_gate_cleared && !emp.is_court_protected();
            let at_outer = game.sim.world().iter_entities().any(|e| {
                e.get::<GridPos>() == Some(&tile)
                    && e.get::<sim_core::components::DisplayName>().is_some_and(|dn| {
                        dn.0 == "Vermilion Gate Warden" || dn.0 == "Vermilion Imperial City Gate"
                    })
            });
            let at_palace = game.sim.world().iter_entities().any(|e| {
                e.get::<GridPos>() == Some(&tile)
                    && e.get::<sim_core::components::DisplayName>().is_some_and(|dn| {
                        dn.0 == "Forbidden Palace Warden" || dn.0 == "Forbidden Palace Dragon Gate"
                    })
            });
            if outer_locked && at_outer {
                use sim_core::mortal_empire::{CapitalGateChoice as C, ImperialAction as I};
                items.push(MenuItem::new("Pay Entry Toll (15c), Open City Gate", MenuCommand::ImperialAct(I::ClearCapitalGate { inner_palace: false, choice: C::PayToll })));
                items.push(MenuItem::new("Show Reputation / Sect Seal (Free)", MenuCommand::ImperialAct(I::ClearCapitalGate { inner_palace: false, choice: C::ShowReputation })));
                items.push(MenuItem::new("Slip Discreet Bribe (40c)", MenuCommand::ImperialAct(I::ClearCapitalGate { inner_palace: false, choice: C::BribeWarden })));
            } else if palace_locked && at_palace {
                use sim_core::mortal_empire::{CapitalGateChoice as C, ImperialAction as I};
                items.push(MenuItem::new("Present Court Rank / +35 Rep / +60 Fame", MenuCommand::ImperialAct(I::ClearCapitalGate { inner_palace: true, choice: C::ShowReputation })));
                items.push(MenuItem::new("Offer Audience Tribute (60c)", MenuCommand::ImperialAct(I::ClearCapitalGate { inner_palace: true, choice: C::PayToll })));
                items.push(MenuItem::new("Bribe Palace Captain (120c)", MenuCommand::ImperialAct(I::ClearCapitalGate { inner_palace: true, choice: C::BribeWarden })));
            }
        }
        if player.pos.chebyshev(tile) <= 1
            && let Some((fsid, _fname, fpf)) = furniture_at(game, tile)
        {
            use sim_core::furniture::FurnitureAction as FA;
            match fpf.def_id.as_str() {
                "jasper_heart_mirror" => items.push(MenuItem::new("Touch Jasper Heart-Mirror Stele", MenuCommand::FurnitureAct(fsid, FA::TouchHeartMirror))),
                "elemental_spirit_pillar" => items.push(MenuItem::new("Channel Five-Phase Resonance Pillar", MenuCommand::FurnitureAct(fsid, FA::ChannelSpiritPillar))),
                "lotus_ablution_basin" => items.push(MenuItem::new("Cleanse at Lotus Basin & Ring Bell", MenuCommand::FurnitureAct(fsid, FA::CleanseAndRingBell))),
                "ordination_incense_brazier" => items.push(MenuItem::new("Kneel at Nine-Incense Brazier", MenuCommand::FurnitureAct(fsid, FA::KneelIncenseBrazier))),
                "courtyard_step_debris" => items.push(MenuItem::new("Sweep Gate-Step Leaves & Dust", MenuCommand::FurnitureAct(fsid, FA::SweepStepDebris))),
                "town_directory_signpost" => items.push(MenuItem::new("Read Town Directory (Reveal Shops & People)", MenuCommand::FurnitureAct(fsid, FA::ReadDirectorySignpost))),
                "book_of_life_and_death_pedestal" => items.push(MenuItem::new("Strike Your Name from Book of Life & Death (Revive!)", MenuCommand::FurnitureAct(fsid, FA::StrikeBookOfLifeAndDeath))),
                "meng_po_cauldron" => {
                    items.push(MenuItem::new("Bottle Meng Po Soup (Forgetfulness)", MenuCommand::FurnitureAct(fsid, FA::BottleMengPoSoup)));
                    items.push(MenuItem::new("Spilled-Sleeve Reincarnation", MenuCommand::FurnitureAct(fsid, FA::SpilledSleeveReincarnate)));
                }
                "six_paths_wheel" => {
                    items.push(MenuItem::new("Step Into Six-Paths Wheel (Reincarnate)", MenuCommand::FurnitureAct(fsid, FA::SixPathsReincarnate)));
                }
                "golden_celestial_gate" => {
                    items.push(MenuItem::new("Step Through Golden Celestial Gate", MenuCommand::FurnitureAct(fsid, FA::StepThroughCelestialGate)));
                    items.push(MenuItem::new("Defy Gate (Earth-Bound Sovereign)", MenuCommand::FurnitureAct(fsid, FA::DefyCelestialGate)));
                }
                "ascension_dao_stele" => {
                    items.push(MenuItem::new("Comprehend Ascension Dao Stele", MenuCommand::FurnitureAct(fsid, FA::ComprehendAscensionStele)));
                    items.push(MenuItem::new("Carve Cheeky Dao-Graffiti on Ascension Stele", MenuCommand::FurnitureAct(fsid, FA::VandalizeAscensionStele)));
                }
                "ancient_era_stele" | "shattered_sect_plaque" | "temple_mural" => {
                    items.push(MenuItem::new("Read Inscription (Lore & Insight)", MenuCommand::FurnitureAct(fsid, FA::ReadLoreInscription)));
                }
                "palace_longqi_lantern" => {
                    items.push(MenuItem::new("Dim / Relight Longqi Suppression Lantern", MenuCommand::FurnitureAct(fsid, FA::TogglePalaceLongqiLantern)));
                }
                "imperial_edict_archive" => {
                    items.push(MenuItem::new("Inspect Six-Ministries Edict Archive", MenuCommand::FurnitureAct(fsid, FA::InspectPalaceArchive)));
                }
                "nine_earth_gravity_stele" | "dongfu_gravity_crucible" => items.push(MenuItem::new("Temper at Gravity Stele", MenuCommand::FurnitureAct(fsid, FA::TemperAtGravityStele))),
                "yaochi_peach_tree" => items.push(MenuItem::new("Pluck Nine-Millennium Peach", MenuCommand::FurnitureAct(fsid, FA::LootYaochiPeachTree))),
                "bagua_pill_furnace" => {
                    items.push(MenuItem::new("Loot Bagua Pill Furnace", MenuCommand::FurnitureAct(fsid, FA::LootBaguaPillFurnace)));
                    if !game.sim.ecology().tamed_flames.is_empty() {
                        items.push(MenuItem::new("Cook with Heavenly Flame (Bun or 5c)", MenuCommand::FurnitureAct(fsid, FA::CookWithHeavenlyFlame)));
                    }
                }
                "immortal_ascension_pool" => items.push(MenuItem::new("Inspect Ascension Pool", MenuCommand::FurnitureAct(fsid, FA::InspectAscensionPool))),
                "fengshen_investiture_stele" => items.push(MenuItem::new("Inspect Fengshen Stele", MenuCommand::FurnitureAct(fsid, FA::OpenFengshenStele))),
                "clan_bloodline_trial_altar" => items.push(MenuItem::new("Start / Complete Clan Bloodline Trial", MenuCommand::FurnitureAct(fsid, FA::OpenClanTrialAltar))),
                "censorate_field_ledger" => items.push(MenuItem::new("Unseal Censorate Field Ledger", MenuCommand::FurnitureAct(fsid, FA::InspectFieldLedger))),
                "ascension_relay_altar" => items.push(MenuItem::new("Pull Mortal Disciples Upward (Relay)", MenuCommand::FurnitureAct(fsid, FA::TriggerAscensionRelay))),
                "vault_array_node" => {
                    items.push(MenuItem::new("Decode Array Seal Node", MenuCommand::FurnitureAct(fsid, FA::DecodeArrayNode)));
                    items.push(MenuItem::new("Smash Array Node (Risky!)", MenuCommand::FurnitureAct(fsid, FA::SmashArrayNode)));
                }
                "lamp_oil_jar" => {
                    items.push(MenuItem::new("Shatter Oil Vat (3x3 Flammable)", MenuCommand::FurnitureAct(fsid, FA::TriggerSetPiece)));
                }
                "hanging_temple_bell" => {
                    items.push(MenuItem::new("Strike Temple Bell (Stun Wave)", MenuCommand::FurnitureAct(fsid, FA::TriggerSetPiece)));
                }
                "cracked_stone_pillar" => {
                    items.push(MenuItem::new("Topple Cracked Pillar (Rubble)", MenuCommand::FurnitureAct(fsid, FA::TriggerSetPiece)));
                }
                "ancient_inheritance_altar" => {
                    items.push(MenuItem::new("Accept Forbidden Blood Inheritance", MenuCommand::FurnitureAct(fsid, FA::InheritanceAcceptForbidden)));
                    items.push(MenuItem::new("Pay Respects & Copy Dao Rubbing", MenuCommand::FurnitureAct(fsid, FA::InheritanceCopyRubbing)));
                    items.push(MenuItem::new("Plunder Grave Relic (Wakes Guardian)", MenuCommand::FurnitureAct(fsid, FA::InheritancePlunderRelic)));
                }
                "town_bulletin_board" | "heavenly_bulletin_board" | "sect_task_stele" | "biaoju_escort_desk" => {
                    items.push(MenuItem::new("Inspect Contracts & Board (J)", MenuCommand::FurnitureAct(fsid, FA::InspectBulletinBoard)));
                }
                "teahouse_rumor_table" => {
                    items.push(MenuItem::new("Sit & Sip: Longjing Tea (3c, +25% XP & Eavesdrop)", MenuCommand::FurnitureAct(fsid, FA::SipLongjingTea)));
                    items.push(MenuItem::new("Sit & Sip: Bamboo Leaf Green (5c, +Qi/Calm & Eavesdrop)", MenuCommand::FurnitureAct(fsid, FA::SipBambooWine)));
                    items.push(MenuItem::new("Sit & Sip: Scorching Sorghum (8c, +3 ATK & Eavesdrop)", MenuCommand::FurnitureAct(fsid, FA::SipSorghumLiquor)));
                    items.push(MenuItem::new("Challenge Patron to Drinking Duel (5c)", MenuCommand::FurnitureAct(fsid, FA::TavernDrinkingDuel)));
                    items.push(MenuItem::new("Inspect Contracts & Board (J)", MenuCommand::FurnitureAct(fsid, FA::InspectBulletinBoard)));
                    items.push(MenuItem::new("Buy 7-Day Jianghu Tabloid (2c)", MenuCommand::FurnitureAct(fsid, FA::BuyTeahouseTabloid)));
                    items.push(MenuItem::new("Teahouse Weather Bookie", MenuCommand::FurnitureAct(fsid, FA::ConsultWeatherBookie)));
                    items.push(MenuItem::new("Gu-Pit Ring: Wager (30c)", MenuCommand::FurnitureAct(fsid, FA::EnterGuPitMatch)));
                    items.push(MenuItem::new("Gu-Pit Ring: Liquor Spike (30c)", MenuCommand::FurnitureAct(fsid, FA::EnterGuPitMatchSpiked)));
                }
                "tea_table" => {
                    items.push(MenuItem::new("Sit & Sip: Longjing Tea (3c, +25% XP & Eavesdrop)", MenuCommand::FurnitureAct(fsid, FA::SipLongjingTea)));
                    items.push(MenuItem::new("Sit & Sip: Bamboo Leaf Green (5c, +Qi/Calm & Eavesdrop)", MenuCommand::FurnitureAct(fsid, FA::SipBambooWine)));
                    items.push(MenuItem::new("Sit & Sip: Scorching Sorghum (8c, +3 ATK & Eavesdrop)", MenuCommand::FurnitureAct(fsid, FA::SipSorghumLiquor)));
                    items.push(MenuItem::new("Challenge Patron to Drinking Duel (5c)", MenuCommand::FurnitureAct(fsid, FA::TavernDrinkingDuel)));
                    items.push(MenuItem::new("Kick / Hurl Table into Brawl!", MenuCommand::FurnitureAct(fsid, FA::HurlFurniture)));
                    items.push(MenuItem::new("Gu-Pit Ring: Wager (30c)", MenuCommand::FurnitureAct(fsid, FA::EnterGuPitMatch)));
                    items.push(MenuItem::new("Gu-Pit Ring: Liquor Spike (30c)", MenuCommand::FurnitureAct(fsid, FA::EnterGuPitMatchSpiked)));
                }
                "storyteller_drum_stand" => {
                    items.push(MenuItem::new("Listen to Storyteller's Chapter (Shuoshu)", MenuCommand::FurnitureAct(fsid, FA::StorytellerListen)));
                    items.push(MenuItem::new("Tip Silver: Praise Your Deeds (+Fame, 15c)", MenuCommand::FurnitureAct(fsid, FA::StorytellerPraise)));
                    items.push(MenuItem::new("Tip Silver: Smear a Rival (15c)", MenuCommand::FurnitureAct(fsid, FA::StorytellerSmear)));
                    items.push(MenuItem::new("Ask About Local Legends (10c)", MenuCommand::FurnitureAct(fsid, FA::StorytellerLegend)));
                }
                "tavern_stool" | "clay_wine_jar" | "street_lantern" | "wine_cellar_rack" => {
                    items.push(MenuItem::new("Kick / Hurl into Brawl! (Dragon Inn)", MenuCommand::FurnitureAct(fsid, FA::HurlFurniture)));
                }
                "cooking_hearth" | "iron_brazier" | "roadside_campfire" | "alchemy_tripod" => {
                    if fpf.def_id == "roadside_campfire" {
                        items.push(MenuItem::new("Warm & Rest by Campfire", MenuCommand::FurnitureAct(fsid, FA::RestAtCampfire)));
                    }
                    if !game.sim.ecology().tamed_flames.is_empty() {
                        items.push(MenuItem::new("Cook with Heavenly Flame (Bun or 5c)", MenuCommand::FurnitureAct(fsid, FA::CookWithHeavenlyFlame)));
                    }
                }
                "auction_velvet_curtain" => {
                    items.push(MenuItem::new("Step Inside Grand Auction Hall", MenuCommand::FurnitureAct(fsid, FA::EnterAuctionHall)));
                }
                "auction_gavel_podium" | "auction_lot_pedestal" => {
                    items.push(MenuItem::new("Attend Bidding at Jade-Gavel Podium", MenuCommand::FurnitureAct(fsid, FA::OpenAuctionPodium)));
                }
                "auction_exit_curtain" => {
                    items.push(MenuItem::new("Step Back Outside Auction Hall", MenuCommand::FurnitureAct(fsid, FA::ExitAuctionHall)));
                }
                "wulin_summons_stele" => {
                    items.push(MenuItem::new("Ascend Cloud-Terrace Peak (Wulin Dahui)", MenuCommand::FurnitureAct(fsid, FA::EnterWulinPeak)));
                }
                "wulin_banquet_table" => {
                    items.push(MenuItem::new("Banquet: Spot Poison Plot", MenuCommand::FurnitureAct(fsid, FA::WulinBanquetSpotPoison)));
                    items.push(MenuItem::new("Banquet: Toast Assembled Elders", MenuCommand::FurnitureAct(fsid, FA::WulinBanquetToast)));
                    items.push(MenuItem::new("Banquet: Expose Weijunzi Guest", MenuCommand::FurnitureAct(fsid, FA::WulinBanquetExpose)));
                }
                "wulin_debate_stele" => {
                    items.push(MenuItem::new("Enter Dao Debate (Lun Dao)", MenuCommand::FurnitureAct(fsid, FA::WulinDaoDebate)));
                    items.push(MenuItem::new("Fight Cloud-Terrace Peak Duel", MenuCommand::FurnitureAct(fsid, FA::WulinCloudDuel)));
                    items.push(MenuItem::new("Claim: Eastern Sword Sovereign", MenuCommand::FurnitureAct(fsid, FA::WulinClaimFiveGreats(0))));
                    items.push(MenuItem::new("Claim: Northern Beggar Saint", MenuCommand::FurnitureAct(fsid, FA::WulinClaimFiveGreats(3))));
                }
                "wulin_exit_arch" => {
                    items.push(MenuItem::new("Descend Cloud-Terrace Peak", MenuCommand::FurnitureAct(fsid, FA::ExitWulinPeak)));
                }
                "weiqi_stone_board" => {
                    items.push(MenuItem::new("Play Weiqi (Go) Match (Clear Bottleneck)", MenuCommand::FurnitureAct(fsid, FA::PlayWeiqiMatch)));
                }
                "guqin_zither_stand" => {
                    items.push(MenuItem::new("Moonlit Guqin Duet (Calm Xinmo)", MenuCommand::FurnitureAct(fsid, FA::PlayMoonlitGuqinDuet)));
                }
                "cliff_poem_stele" => {
                    items.push(MenuItem::new("Carve Cliff Sword-Poem (Tishi)", MenuCommand::FurnitureAct(fsid, FA::CarveCliffPoem)));
                    items.push(MenuItem::new("Admire Carved Sword-Poem", MenuCommand::FurnitureAct(fsid, FA::AdmireCliffPoem)));
                }
                "sky_lantern_stand" => {
                    items.push(MenuItem::new("Release Kongming Sky Lantern (Yuanxiao)", MenuCommand::FurnitureAct(fsid, FA::ReleaseSkyLantern)));
                    items.push(MenuItem::new("Toast Harvest Moon (Zhongqiu)", MenuCommand::FurnitureAct(fsid, FA::MidAutumnMoonToast)));
                }
                "ghost_market_stall" => {
                    items.push(MenuItem::new("Ghost Barter: Nether-Moon Pill (-5 yrs)", MenuCommand::FurnitureAct(fsid, FA::GhostMarketTrade(0))));
                    items.push(MenuItem::new("Ghost Barter: Mist Talisman (-15 Karma)", MenuCommand::FurnitureAct(fsid, FA::GhostMarketTrade(1))));
                    items.push(MenuItem::new("Ghost Barter: Stolen Scroll (-12 Face)", MenuCommand::FurnitureAct(fsid, FA::GhostMarketTrade(2))));
                }
                "inheritance_cave_gate" => {
                    items.push(MenuItem::new("Seal Inheritance Cave (Leave Legacy)", MenuCommand::FurnitureAct(fsid, FA::CarveInheritanceCave)));
                    items.push(MenuItem::new("Unseal Inheritance Cave (Claim Relic)", MenuCommand::FurnitureAct(fsid, FA::ClaimInheritanceCave)));
                }
                "ancestral_altar" | "wayside_shrine" => {
                    items.push(MenuItem::new("Qingming Offering (Incense & Karma)", MenuCommand::FurnitureAct(fsid, FA::QingmingTombOffering)));
                }
                "spirit_herb_bed" => {
                    items.push(MenuItem::new("Plant Spirit Seed in Herb Bed", MenuCommand::FurnitureAct(fsid, FA::PlantHerbBed)));
                    items.push(MenuItem::new("Water & Tend / Harvest Herb Bed", MenuCommand::FurnitureAct(fsid, FA::TendHerbBed)));
                    items.push(MenuItem::new("Infuse Herb Bed (1 Spirit Stone)", MenuCommand::FurnitureAct(fsid, FA::InfuseHerbBed)));
                }
                "spirit_koi_pond" => {
                    items.push(MenuItem::new("Feed Vermilion Koi (+Sanity, -Xinmo)", MenuCommand::FurnitureAct(fsid, FA::FeedKoiPond)));
                }
                "relic_display_rack" => {
                    items.push(MenuItem::new("Display Relic on Rack (+Prestige)", MenuCommand::FurnitureAct(fsid, FA::DisplayRelic)));
                }
                "sparring_dummy" => {
                    items.push(MenuItem::new("Spar at Wooden Dummy", MenuCommand::FurnitureAct(fsid, FA::TrainAtDummy)));
                }
                _ => {}
            }
        }
        let creature = views.iter().find(|v| v.pos == tile && v.is_creature && !v.dead && !v.is_player && v.visible);
        let corpse = views
            .iter()
            .find(|v| v.pos == tile && v.is_creature && v.dead && !v.is_player && v.visible && game.sim.world().get::<sim_core::components::Corpse>(v.entity).is_some());
        let has_prison_door = game
            .sim
            .world()
            .iter_entities()
            .any(|e| e.contains::<sim_core::components::PrisonDoor>() && e.get::<GridPos>() == Some(&tile));
        let adj = player.pos.chebyshev(tile) == 1;
        if let Some(c) = creature {
            let downed_match = game
                .sim
                .sect_politics()
                .active_trial
                .as_ref()
                .and_then(|t| t.downed_rival_sid)
                == Some(c.id.0);
            if downed_match {
                items.push(MenuItem::new("Spare Downed Pit Rival", MenuCommand::SectTrialRivalFate(c.id.0, false)));
                items.push(MenuItem::new(
                    "Ruthlessly Finish / Humiliate Rival (-Karma, +Merit)",
                    MenuCommand::SectTrialRivalFate(c.id.0, true),
                ));
            } else if c.hostile && sim_core::sect_trials::is_active_trial_combatant(game.sim.world(), c.entity) {
                items.push(MenuItem::new("Yield Trial Bout", MenuCommand::YieldSectTrialBout));
            }
            let is_captive = game.sim.world().get::<sim_core::components::CagedCaptive>(c.entity).is_some();
            if adj && game.sim.world().get::<sim_core::components::SentientPill>(c.entity).is_some() {
                items.push(MenuItem::new("Snatch Sentient Elixir!", MenuCommand::SnatchSentientPill(c.entity)));
            }
            if player.pos.chebyshev(tile) <= 3 && game.sim.world().get::<sim_core::components::AncientPrisoner>(c.entity).is_some() {
                items.push(MenuItem::new(
                    "Ancient Sealed Being ▸",
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::AncientPrisoner(c.entity)),
                ));
            }
            if game.sim.world().get::<sim_core::components::OriginalVessel>(c.entity).is_some() {
                items.push(MenuItem::new("Return to Original Body", MenuCommand::ReturnOriginalBody));
            } else if can_possess_body(game, player.entity, c.entity, player.pos, tile) {
                items.push(MenuItem::new("Possess Vessel (Duoshe)", MenuCommand::PossessBody(c.entity)));
            }
            if !c.hostile {
                if is_captive && adj {
                    items.push(MenuItem::new("Captive Actions ▸", MenuCommand::OpenTileSubmenu(tile, TileSubcategory::CaptiveMenu(c.entity))));
                    items.push(MenuItem::new(
                        "Status & Aura ▸",
                        MenuCommand::OpenTileSubmenu(tile, TileSubcategory::NpcStatus(c.entity)),
                    ));
                } else if adj {
                    let is_elder = c.kind.as_deref() == Some("sect_elder");
                    let is_broker = c.kind.as_deref() == Some("shadow_broker");
                    let is_warden = game.sim.world().get::<sim_core::components::PrisonWarden>(c.entity).is_some();
                    let is_tax_collector = game
                        .sim
                        .world()
                        .get::<sim_core::components::LandTaxCollector>(c.entity)
                        .is_some_and(|t| !t.paid);
                    let is_impostor = game
                        .sim
                        .world()
                        .get::<sim_core::components::ImpostorState>(c.entity)
                        .is_some_and(|im| !im.settled);
                    if is_warden && sim_core::captivity::is_sealed(game.sim.world(), player.entity) {
                        use sim_core::components::PrisonAction as P;
                        items.push(MenuItem::new("Bribe jailer (40% ransom)", MenuCommand::PrisonAct(P::BribeWarden)));
                        items.push(MenuItem::new("Pay full ransom to jailer", MenuCommand::PrisonAct(P::PayRansom)));
                    } else if is_tax_collector {
                        items.push(MenuItem::new("Pay Land Tax (60c)", MenuCommand::PayLandTax(c.entity)));
                        items.push(MenuItem::new(format!("Talk to {}", c.name), MenuCommand::OpenDialogue(c.entity)));
                    } else {
                        items.push(MenuItem::new(format!("Talk to {}", c.name), MenuCommand::OpenDialogue(c.entity)));
                        if game.sim.can_trade_with(player.entity, c.entity) {
                            items.push(MenuItem::new(format!("Trade with {} ▸", c.name), MenuCommand::BeginTrade(c.entity)));
                        }
                    }
                    if is_elder {
                        items.push(MenuItem::new("Sect Merit Exchange ▸", MenuCommand::OpenSectMerit));
                    }
                    if is_broker {
                        items.push(MenuItem::new("Black-Market Auction ▸", MenuCommand::OpenAuction));
                    }
                    if c.kind.as_deref() == Some("storyteller") {
                        use sim_core::teahouse::StorytellerAction as SA;
                        items.push(MenuItem::new("Listen to Storyteller's Chapter (Shuoshu)", MenuCommand::StorytellerAct(c.id.0, SA::Listen)));
                        items.push(MenuItem::new("Tip Silver: Praise Your Deeds (+Fame, 15c)", MenuCommand::StorytellerAct(c.id.0, SA::TipPraiseSelf)));
                        items.push(MenuItem::new("Tip Silver: Smear a Rival (15c)", MenuCommand::StorytellerAct(c.id.0, SA::TipSmearRival)));
                        items.push(MenuItem::new("Ask About Local Legends (10c)", MenuCommand::StorytellerAct(c.id.0, SA::AskLegend)));
                    }
                    if c.kind.as_deref() == Some("hidden_sweeper_monk") {
                        items.push(MenuItem::new("Offer Humble Respect & Tea", MenuCommand::HiddenSweeperAct(c.id.0, true)));
                        items.push(MenuItem::new("Brush Past Impatiently", MenuCommand::HiddenSweeperAct(c.id.0, false)));
                    }
                    if game.sim.world().get::<sim_core::components::Companion>(c.entity).is_some() {
                        items.push(MenuItem::new("Impart Decades of Qi (Chuan Gong)", MenuCommand::ImpartChuanGong(c.id.0)));
                    }
                    if player.pos.chebyshev(tile) <= 3 {
                        let near_inn = game.sim.world().iter_entities().any(|er| {
                            er.get::<GridPos>().is_some_and(|p| p.chebyshev(player.pos) <= 6)
                                && er.get::<sim_core::components::PlacedFurniture>().is_some_and(|pf| {
                                    matches!(pf.def_id.as_str(), "teahouse_rumor_table" | "tea_table" | "storyteller_drum_stand")
                                })
                        });
                        if near_inn {
                            items.push(MenuItem::new("Challenge to Drinking Duel (5c)", MenuCommand::DrinkingDuel(c.id.0)));
                        }
                    }
                    if let Some(ev) = game.sim.jianghu_code().evidence.iter().find(|e| !e.destroyed) {
                        items.push(MenuItem::new(
                            "Silence / Bribe Witness (25c)",
                            MenuCommand::SilenceWitnessEvidence(ev.id),
                        ));
                    }
                    items.push(MenuItem::new(
                        "Interact & Train ▸",
                        MenuCommand::OpenTileSubmenu(tile, TileSubcategory::NpcInteract(c.entity)),
                    ));
                    items.push(MenuItem::new(
                        "Bonds, Romance & Oaths ▸",
                        MenuCommand::OpenTileSubmenu(tile, TileSubcategory::NpcBonds(c.entity)),
                    ));
                    if is_impostor {
                        items.push(MenuItem::new(
                            "Confront Impostor ▸",
                            MenuCommand::OpenTileSubmenu(tile, TileSubcategory::ImpostorMenu(c.entity)),
                        ));
                    } else {
                        items.push(MenuItem::new(
                            "Combat & Provoke ▸",
                            MenuCommand::OpenTileSubmenu(tile, TileSubcategory::NpcCombat(c.entity)),
                        ));
                    }
                } else {
                    if let Some(ai) = game.sim.world().get::<sim_core::sect::ColonistAi>(c.entity) {
                        items.push(MenuItem::new(
                            format!("Cycle disciple job ({} -> {})", ai.job.label(), ai.job.next().label()),
                            MenuCommand::CycleDiscipleJob(c.id.0),
                        ));
                    }
                    let techs = usable_tile_techniques(game, player.entity, tile, Some(c.name.as_str()));
                    if techs.len() == 1 {
                        items.push(techs.into_iter().next().unwrap());
                    } else if techs.len() > 1 {
                        items.push(MenuItem::new(
                            format!("Techniques ({}) ▸", techs.len()),
                            MenuCommand::OpenTileSubmenu(tile, TileSubcategory::TileTechniques(tile)),
                        ));
                    }
                }
            } else {
                let is_boss = game.sim.world().get::<sim_core::dungeon::RealmGuardian>(c.entity).is_some();
                let is_nem = game.sim.world().get::<sim_core::nemesis::NemesisMark>(c.entity).is_some();
                if player.pos.chebyshev(tile) <= sim_core::jianghu_code::GLANCE_MAX_DIST
                    && game.sim.jianghu_code().face >= sim_core::jianghu_code::GLANCE_MIN_FACE
                    && !is_boss
                    && !is_nem
                {
                    items.push(MenuItem::new(
                        "Settle with a Single Glance (High Face)",
                        MenuCommand::SettleWithGlance(c.id.0),
                    ));
                }
                if player.pos.chebyshev(tile) <= 2
                    && !is_boss
                    && c.health.is_some_and(|(cur, max)| cur * 100 <= max * sim_core::jianghu_code::SPARE_MAX_HP_PCT)
                {
                    items.push(MenuItem::new(
                        "Spare & Bind Life Debt (En)",
                        MenuCommand::SpareBindLifeDebt(c.id.0),
                    ));
                }
                if adj {
                    items.push(MenuItem::new(format!("Attack {}", c.name), MenuCommand::Act(Action::Attack(c.entity))));
                    items.push(MenuItem::new("Aimed strike ▸", MenuCommand::BeginAimedAttack(c.entity)));
                    let weak = c.health.is_some_and(|(cur, max)| cur * 4 <= max);
                    let trapped_by_player = game
                        .sim
                        .world()
                        .get::<sim_core::components::StableId>(player.entity)
                        .is_some_and(|pid| sim_core::sealing::is_entity_trapped_by(game.sim.world(), c.entity, pid.0));
                    if weak || game.sim.nemesis_verdict_available(c.entity) || trapped_by_player || can_possess_body(game, player.entity, c.entity, player.pos, tile) {
                        items.push(MenuItem::new(
                            "Subdue & Verdict ▸",
                            MenuCommand::OpenTileSubmenu(tile, TileSubcategory::SubdueHostile(c.entity)),
                        ));
                    }
                }
                let techs = usable_tile_techniques(game, player.entity, tile, Some(c.name.as_str()));
                if techs.len() == 1 {
                    items.push(techs.into_iter().next().unwrap());
                } else if techs.len() > 1 {
                    items.push(MenuItem::new(
                        format!("Techniques ({}) ▸", techs.len()),
                        MenuCommand::OpenTileSubmenu(tile, TileSubcategory::TileTechniques(tile)),
                    ));
                }
                if adj {
                    items.push(MenuItem::new("Parley & Oaths ▸", MenuCommand::BeginOath(c.entity)));
                }
            }
            if !(is_captive && adj) {
                items.push(MenuItem::new(
                    "Status & Aura ▸",
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::NpcStatus(c.entity)),
                ));
            }
        } else if tile == player.pos {
            if sim_core::captivity::is_sealed(game.sim.world(), player.entity) {
                items.push(MenuItem::new("Meditate (erode meridian seal)", MenuCommand::Act(Action::Meditate)));
            }
            match game.sim.tile_map().get(tile) {
                sim_core::Tile::StairsDown => items.push(MenuItem::new("Descend the stairs", MenuCommand::Act(Action::Descend))),
                sim_core::Tile::StairsUp => items.push(MenuItem::new("Climb the stairs", MenuCommand::Act(Action::Ascend))),
                _ => {}
            }
            if game.sim.world_state().basement_return.is_some() {
                items.push(MenuItem::new(
                    "Climb out of Secret Cellar",
                    MenuCommand::FurnitureAct(0, sim_core::furniture::FurnitureAction::ExitBasement),
                ));
            }
            if game.sim.in_auction_hall() {
                items.push(MenuItem::new(
                    "Step Back Outside Auction Hall",
                    MenuCommand::FurnitureAct(0, sim_core::furniture::FurnitureAction::ExitAuctionHall),
                ));
            }
            if game.sim.in_jade_palace() {
                items.push(MenuItem::new(
                    "Step Out Jade Imperial Palace Gate",
                    MenuCommand::FurnitureAct(0, sim_core::furniture::FurnitureAction::ExitJadePalace),
                ));
            }
            if game.sim.in_wulin_peak() {
                items.push(MenuItem::new(
                    "Descend Cloud-Terrace Peak",
                    MenuCommand::FurnitureAct(0, sim_core::furniture::FurnitureAction::ExitWulinPeak),
                ));
            }
            if let Some((sid, name, pf)) = furniture_at(game, tile) {
                if matches!(pf.def_id.as_str(), "market_stall_counter" | "shop_signboard")
                    && let Some((vendor_e, vname)) = game.sim.nearest_vendor_near(tile, 6)
                {
                    items.push(MenuItem::new(
                        format!("Browse Stall Stock (Trade with {vname}) ▸"),
                        MenuCommand::BeginTrade(vendor_e),
                    ));
                }
                items.push(MenuItem::new(
                    format!("{name} ▸"),
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::FurnitureMenu(tile, sid)),
                ));
                if let Some(fe) = game.sim.entity_by_id(sim_core::components::StableId(sid))
                    && game
                        .sim
                        .content()
                        .furniture
                        .get(&pf.def_id)
                        .is_some_and(|d| d.blocks_movement)
                    && sim_core::furniture::is_destructible_furniture(game.sim.world(), fe)
                {
                    items.push(MenuItem::new(
                        format!("Smash {name} (Destroy)"),
                        MenuCommand::FurnitureAct(sid, sim_core::furniture::FurnitureAction::SmashProp),
                    ));
                }
            }
            if let Some((tab_e, anc_name, anc_realm, turns)) = game.sim.nearby_spirit_tablet(tile) {
                items.push(MenuItem::new(
                    format!("Offer incense at {anc_name}'s Tablet ({anc_realm}, {turns}t)"),
                    MenuCommand::Act(Action::OfferIncense(tab_e)),
                ));
            }
            if let Some(stele_e) = nearby_stele_at(game, player.pos, tile) {
                items.push(MenuItem::new("Ponder Sword-Scar Stele", MenuCommand::PonderStele(stele_e)));
            }
            if adj && let Some((sid, name, pf)) = furniture_at(game, tile) {
                if matches!(pf.def_id.as_str(), "market_stall_counter" | "shop_signboard")
                    && let Some((vendor_e, vname)) = game.sim.nearest_vendor_near(tile, 6)
                {
                    items.push(MenuItem::new(
                        format!("Browse Stall Stock (Trade with {vname}) ▸"),
                        MenuCommand::BeginTrade(vendor_e),
                    ));
                }
                items.push(MenuItem::new(
                    format!("{name} ▸"),
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::FurnitureMenu(tile, sid)),
                ));
                if let Some(fe) = game.sim.entity_by_id(sim_core::components::StableId(sid))
                    && game
                        .sim
                        .content()
                        .furniture
                        .get(&pf.def_id)
                        .is_some_and(|d| d.blocks_movement)
                    && sim_core::furniture::is_destructible_furniture(game.sim.world(), fe)
                {
                    items.push(MenuItem::new(
                        format!("Smash {name} (Destroy)"),
                        MenuCommand::FurnitureAct(sid, sim_core::furniture::FurnitureAction::SmashProp),
                    ));
                }
            }
            if adj && let Some((node_e, name, hn)) = harvest_node_at(game, tile) {
                items.push(MenuItem::new(
                    format!("Harvest {name} ({} left)", hn.remaining),
                    MenuCommand::HarvestNode(node_e),
                ));
            }
            if let Some(arr_e) = nearby_sealing_array(game, player.pos, tile) {
                items.push(MenuItem::new(
                    "Sealing Array Pillars ▸",
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::SealingArray(arr_e)),
                ));
            } else if let Some((arr_e, lbl, _)) = nearby_formation(game, player.pos, tile) {
                items.push(MenuItem::new(
                    lbl,
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::Formation(arr_e)),
                ));
            }
            if let Some((crop_e, cname, ready)) = game.sim.crop_at(tile) {
                if ready {
                    items.push(MenuItem::new(format!("Harvest {cname}"), MenuCommand::Act(Action::HarvestCrop(crop_e))));
                }
                items.push(MenuItem::new(
                    format!("Crop: {cname} ▸"),
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::Crop(crop_e)),
                ));
            }
            let ground = game.sim.items_at(tile);
            if ground.len() == 1 {
                items.push(MenuItem::new(
                    format!("Pick up the {}", ground[0].display_name),
                    MenuCommand::Act(Action::PickUp(ground[0].entity)),
                ));
            } else if ground.len() > 1 {
                items.push(MenuItem::new(
                    format!("Pick up items ({}) ▸", ground.len()),
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::GroundItems(tile)),
                ));
            }
            items.push(MenuItem::new(
                "Actions & Meditation ▸",
                MenuCommand::OpenTileSubmenu(tile, TileSubcategory::SelfActions(tile)),
            ));
            if game.sim.has_original_vessel() {
                items.push(MenuItem::new("Return to Original Body", MenuCommand::ReturnOriginalBody));
            }
            if game.sim.player_species() != sim_core::species::PlayableSpecies::Human {
                items.push(MenuItem::new(
                    "Species Arts ▸",
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::SpeciesMenu(tile)),
                ));
            }
            items.push(MenuItem::new("Character profile... (f)", MenuCommand::OpenProfile(player.entity)));
            items.push(MenuItem::new(
                "Menus & Panels ▸",
                MenuCommand::OpenTileSubmenu(tile, TileSubcategory::SelfPanels(tile)),
            ));
            items.push(MenuItem::new(
                "Dongfu Build & Feng Shui ▸",
                MenuCommand::OpenTileSubmenu(tile, TileSubcategory::DongfuMenu(tile)),
            ));
            if game.sim.sect_founded() && game.sim.tile_map().is_walkable(tile) {
                items.push(MenuItem::new("Sect facility ▸", MenuCommand::OpenDesignate(tile)));
            }
            items.push(MenuItem::new("Inspect", MenuCommand::Inspect(tile)));
        } else {
            if adj && has_prison_door {
                use sim_core::components::PrisonAction as P;
                items.push(MenuItem::new("Serve Brig Sentence (legal time-skip)", MenuCommand::ServeBrigSentence));
                items.push(MenuItem::new("Unlock Cell w/ Yamen Master Key", MenuCommand::UsePrisonMasterKey));
                items.push(MenuItem::new("Pick cell lock (stealth)", MenuCommand::PrisonAct(P::PickLock)));
                items.push(MenuItem::new("Smash cell bars (loud)", MenuCommand::PrisonAct(P::SmashDoor)));
            }
            if player.pos.chebyshev(tile) <= 1
                && let Some(dead_ent) = corpse
            {
                items.push(MenuItem::new(
                    "Corpse & Organ Arts ▸",
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::CorpseArts(dead_ent.entity)),
                ));
            }
            if let Some((dx, dy, dir_word, dest)) = game.sim.border_overland_exit(tile) {
                if player.pos.chebyshev(tile) == 1 {
                    items.push(MenuItem::new(
                        format!("Cross overland {dir_word} -> {dest}"),
                        MenuCommand::WalkOverland(dx, dy),
                    ));
                } else {
                    let (w, h) = (game.sim.tile_map().width(), game.sim.tile_map().height());
                    let goal = GridPos::new(tile.x.clamp(1, (w - 2).max(1)), tile.y.clamp(1, (h - 2).max(1)));
                    if game.sim.tile_map().is_walkable(goal) && game.sim.is_explored(goal) {
                        items.push(MenuItem::new(
                            format!("Walk to {dir_word} border (toward {dest})"),
                            MenuCommand::Act(Action::TravelTo(goal)),
                        ));
                    }
                }
            }
            if player.pos.chebyshev(tile) <= 1
                && let Some((tab_e, anc_name, anc_realm, turns)) = game.sim.nearby_spirit_tablet(tile)
            {
                items.push(MenuItem::new(
                    format!("Offer incense at {anc_name}'s Tablet ({anc_realm}, {turns}t)"),
                    MenuCommand::Act(Action::OfferIncense(tab_e)),
                ));
            }
            if player.pos.chebyshev(tile) <= 1
                && let Some((crop_e, cname, ready)) = game.sim.crop_at(tile)
            {
                if ready {
                    items.push(MenuItem::new(format!("Harvest {cname}"), MenuCommand::Act(Action::HarvestCrop(crop_e))));
                }
                items.push(MenuItem::new(
                    format!("Crop: {cname} ▸"),
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::Crop(crop_e)),
                ));
            }
            if let Some(stele_e) = nearby_stele_at(game, player.pos, tile) {
                items.push(MenuItem::new("Ponder Sword-Scar Stele", MenuCommand::PonderStele(stele_e)));
            }
            if adj && let Some((sid, name, pf)) = furniture_at(game, tile) {
                if matches!(pf.def_id.as_str(), "market_stall_counter" | "shop_signboard")
                    && let Some((vendor_e, vname)) = game.sim.nearest_vendor_near(tile, 6)
                {
                    items.push(MenuItem::new(
                        format!("Browse Stall Stock (Trade with {vname}) ▸"),
                        MenuCommand::BeginTrade(vendor_e),
                    ));
                }
                items.push(MenuItem::new(
                    format!("{name} ▸"),
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::FurnitureMenu(tile, sid)),
                ));
                if let Some(fe) = game.sim.entity_by_id(sim_core::components::StableId(sid))
                    && game
                        .sim
                        .content()
                        .furniture
                        .get(&pf.def_id)
                        .is_some_and(|d| d.blocks_movement)
                    && sim_core::furniture::is_destructible_furniture(game.sim.world(), fe)
                {
                    items.push(MenuItem::new(
                        format!("Smash {name} (Destroy)"),
                        MenuCommand::FurnitureAct(sid, sim_core::furniture::FurnitureAction::SmashProp),
                    ));
                }
            }
            if adj && let Some((node_e, name, hn)) = harvest_node_at(game, tile) {
                items.push(MenuItem::new(
                    format!("Harvest {name} ({} left)", hn.remaining),
                    MenuCommand::HarvestNode(node_e),
                ));
            }
            if let Some(arr_e) = nearby_sealing_array(game, player.pos, tile) {
                items.push(MenuItem::new(
                    "Sealing Array Pillars ▸",
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::SealingArray(arr_e)),
                ));
            } else if let Some((arr_e, lbl, _)) = nearby_formation(game, player.pos, tile) {
                items.push(MenuItem::new(
                    lbl,
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::Formation(arr_e)),
                ));
            }
            if game.sim.tile_map().is_walkable(tile) && game.sim.is_explored(tile) {
                let label = if player.pos.chebyshev(tile) == 1 { "Step here" } else { "Walk here" };
                items.push(MenuItem::new(label, MenuCommand::Act(Action::TravelTo(tile))));
            } else if adj
                && game.sim.player_species() == sim_core::species::PlayableSpecies::YinGhost
                && game.sim.tile_map().get(tile) == sim_core::Tile::Wall
                && let Some(dir) = sim_core::Direction::ALL.into_iter().find(|d| player.pos.step(*d) == tile)
            {
                items.push(MenuItem::new("Yin Phase Through Barrier (2 Qi)", MenuCommand::GhostPhase(dir)));
            }
            let techs = usable_tile_techniques(game, player.entity, tile, None);
            if techs.len() == 1 {
                items.push(techs.into_iter().next().unwrap());
            } else if techs.len() > 1 {
                items.push(MenuItem::new(
                    format!("Techniques ({}) ▸", techs.len()),
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::TileTechniques(tile)),
                ));
            }
            if player.pos.chebyshev(tile) <= 1
                && matches!(
                    game.sim.tile_map().get(tile),
                    sim_core::Tile::CanalWater | sim_core::Tile::SwiftRiver | sim_core::Tile::HotSpring
                )
            {
                items.push(MenuItem::new("Cast Fishing Line", MenuCommand::FishAt(tile)));
            }
            if player.pos.chebyshev(tile) <= 1 {
                items.push(MenuItem::new(
                    "Dongfu Build & Dig ▸",
                    MenuCommand::OpenTileSubmenu(tile, TileSubcategory::DongfuMenu(tile)),
                ));
            }
            if game.sim.sect_founded() && game.sim.tile_map().is_walkable(tile) && game.sim.is_explored(tile) {
                items.push(MenuItem::new("Sect facility ▸", MenuCommand::OpenDesignate(tile)));
            }
            items.push(MenuItem::new("Inspect", MenuCommand::Inspect(tile)));
        }
    } else {
        items.push(MenuItem::new("Inspect", MenuCommand::Inspect(tile)));
    }
    items.push(MenuItem::new("Cancel", MenuCommand::Close));
    items
}

pub(super) fn usable_tile_techniques(game: &mut Game, player: Entity, tile: GridPos, target_name: Option<&str>) -> Vec<MenuItem> {
    let mut out = Vec::new();
    if let Some(view) = game.sim.cultivation(player) {
        for t in &view.techniques {
            if game.sim.technique_usable(player, t.slot, tile).is_ok() {
                let label = match target_name {
                    Some(name) => format!("{} the {name} ({} qi)", t.name, t.qi_cost),
                    None => format!("{} ({} qi)", t.name, t.qi_cost),
                };
                out.push(MenuItem::new(label, MenuCommand::Act(Action::UseTechnique(t.slot, tile))));
            }
        }
    }
    out
}

pub fn build_tile_submenu(game: &mut Game, tile: GridPos, sub: TileSubcategory) -> Vec<MenuItem> {
    let views = game.sim.entity_views();
    let player = views.iter().find(|v| v.is_player && !v.dead).map(|v| v.entity);
    let creature_name = |ent: Entity| -> String {
        views.iter().find(|v| v.entity == ent).map_or_else(|| "them".to_string(), |v| v.name.clone())
    };
    let mut items = Vec::new();

    match sub {
        TileSubcategory::NpcInteract(npc) => {
            let name = creature_name(npc);
            items.push(MenuItem::new(format!("Ask {name} about the realm"), MenuCommand::Act(Action::AskAbout(npc))));
            items.push(MenuItem::new(format!("Give {name} something ▸"), MenuCommand::BeginGive(npc)));
            items.push(MenuItem::new(format!("Spar with {name}"), MenuCommand::Act(Action::Spar(npc))));
            items.push(MenuItem::new(format!("Train with {name}"), MenuCommand::Act(Action::Train(npc))));
            items.push(MenuItem::new("Learn Skills & Secret Arts ▸", MenuCommand::OpenLearnSkills(npc)));
            if let Some(nsid) = game.sim.world().get::<sim_core::components::StableId>(npc).map(|s| s.0) {
                items.push(MenuItem::new("Case Pockets & Pickpocket ▸", MenuCommand::OpenPocketCasing(nsid)));
            } else {
                items.push(MenuItem::new("Pickpocket sleeve (stealth)", MenuCommand::PickpocketNpc(npc)));
            }
            if game.sim.player_species() == sim_core::species::PlayableSpecies::SwordSpirit {
                items.push(MenuItem::new("Forge Wielder Symbiosis", MenuCommand::BondWielder(npc)));
            }
            if player.is_some_and(|p| game.sim.is_personal_disciple_of(p, npc)) {
                items.push(MenuItem::new(format!("Impart Dao to {name} (5 qi)"), MenuCommand::Act(Action::ImpartDao(npc))));
            }
            let is_companion = game.sim.profile(npc).is_some_and(|p| p.companion);
            if is_companion {
                items.push(MenuItem::new(format!("Part ways with {name}"), MenuCommand::Act(Action::Dismiss(npc))));
            } else {
                items.push(MenuItem::new(format!("Invite {name} to travel with you"), MenuCommand::Act(Action::Recruit(npc))));
            }
        }
        TileSubcategory::NpcBonds(npc) => {
            let name = creature_name(npc);
            items.push(MenuItem::new(format!("Propose bond with {name} ▸"), MenuCommand::BeginBond(npc)));
            items.push(MenuItem::new(format!("Romance & family with {name} ▸"), MenuCommand::BeginRomance(npc)));
            items.push(MenuItem::new("Heart-Demon Oaths & parley ▸", MenuCommand::BeginOath(npc)));
            if let Some(ai) = game.sim.world().get::<sim_core::sect::ColonistAi>(npc)
                && let Some(sid) = game.sim.world().get::<sim_core::components::StableId>(npc)
            {
                items.push(MenuItem::new(
                    format!("Cycle disciple job ({} -> {})", ai.job.label(), ai.job.next().label()),
                    MenuCommand::CycleDiscipleJob(sid.0),
                ));
            }
        }
        TileSubcategory::NpcCombat(npc) => {
            let name = creature_name(npc);
            items.push(MenuItem::new(format!("Attack {name} (peaceful)"), MenuCommand::Act(Action::Attack(npc))));
            items.push(MenuItem::new(format!("Aimed strike on {name} ▸"), MenuCommand::BeginAimedAttack(npc)));
            if let Some(p) = player {
                items.extend(usable_tile_techniques(game, p, tile, Some(name.as_str())));
            }
            items.push(MenuItem::new(format!("Threaten {name}"), MenuCommand::Act(Action::Threaten(npc))));
            items.push(MenuItem::new(format!("Insult {name}"), MenuCommand::Act(Action::Insult(npc))));
            if game.sim.nemesis_verdict_available(npc) {
                use sim_core::nemesis::NemesisVerdict as V;
                items.push(MenuItem::new(format!("Subjugate {name} (soul-brand, -karma)"), MenuCommand::NemesisVerdict(npc, V::Subjugate)));
                items.push(MenuItem::new(format!("Humiliate & cast out {name}"), MenuCommand::NemesisVerdict(npc, V::Humiliate)));
                items.push(MenuItem::new(format!("Show mercy to {name} (+karma)"), MenuCommand::NemesisVerdict(npc, V::Mercy)));
            }
        }
        TileSubcategory::NpcStatus(npc) => {
            let name = creature_name(npc);
            items.push(MenuItem::new(format!("Status window of {name}"), MenuCommand::OpenProfile(npc)));
            items.push(MenuItem::new(format!("Probe aura of {name} (Divine Sense)"), MenuCommand::Act(Action::Probe(npc))));
            items.push(MenuItem::new("Inspect tile", MenuCommand::Inspect(tile)));
        }
        TileSubcategory::TileTechniques(target_tile) => {
            let tname = views
                .iter()
                .find(|v| v.pos == target_tile && v.is_creature && !v.dead && !v.is_player && v.visible)
                .map(|v| v.name.clone());
            if let Some(p) = player {
                items.extend(usable_tile_techniques(game, p, target_tile, tname.as_deref()));
            }
        }
        TileSubcategory::GroundItems(pos) => {
            let ground = game.sim.items_at(pos);
            if ground.len() > 1 {
                items.push(MenuItem::new(
                    format!("★ Pick Up All ({} items)", ground.len()),
                    MenuCommand::PickUpAllAt(pos),
                ));
            }
            for item in ground {
                items.push(MenuItem::new(
                    format!("Pick up the {}", item.display_name),
                    MenuCommand::PickUpOneKeepOpen(pos, item.entity),
                ));
            }
        }
        TileSubcategory::SelfActions(pos) => {
            if game.sim.has_original_vessel() {
                items.push(MenuItem::new("Return to Original Body", MenuCommand::ReturnOriginalBody));
            }
            items.push(MenuItem::new("Meditate", MenuCommand::Act(Action::Meditate)));
            if let Some(p) = player
                && let Some(view) = game.sim.cultivation(p)
                && let Some(chance) = view.breakthrough_chance
            {
                items.push(MenuItem::new(
                    format!("Attempt breakthrough ({chance}%)"),
                    MenuCommand::Act(Action::Breakthrough),
                ));
            }
            if game.sim.on_teleport_beacon(pos) {
                items.push(MenuItem::new("Step through Space-Folding Beacon", MenuCommand::Act(Action::UseTeleportArray)));
            }
            let site_kind = {
                let ws = game.sim.world_state();
                if ws.overworld_pos.is_none() {
                    ws.sites.get(ws.current_site as usize).map(|s| s.kind)
                } else {
                    None
                }
            };
            match site_kind {
                Some(sim_core::world_sim::SiteKind::Sect) => {
                    let next_rung = (game.sim.gate_rung_cleared() + 1).min(4);
                    items.push(MenuItem::new(
                        format!("Mountain-Gate Duel (Rung {next_rung}/4)"),
                        MenuCommand::StartGateChallenge,
                    ));
                    items.push(MenuItem::new("Enter 8-Fighter Tournament", MenuCommand::EnterTournament));
                }
                Some(sim_core::world_sim::SiteKind::MarketTown) => {
                    items.push(MenuItem::new("Enter 8-Fighter Tournament", MenuCommand::EnterTournament));
                    items.push(MenuItem::new("Visit Teahouse (5c, Rumors)", MenuCommand::VisitTeahouse));
                }
                Some(sim_core::world_sim::SiteKind::Village) => {
                    items.push(MenuItem::new("Visit Teahouse (5c, Rumors)", MenuCommand::VisitTeahouse));
                }
                _ => {}
            }
            items.push(MenuItem::new("Explore (auto)", MenuCommand::Act(Action::Explore)));
            items.push(MenuItem::new("Wait a turn", MenuCommand::Act(Action::Wait)));
            items.push(MenuItem::new("Search nearby for secret trapdoors", MenuCommand::SearchTrapdoors));
            items.push(MenuItem::new("Wash at Spirit Spring / Water", MenuCommand::WashSpiritSpring));
            if let Some(p) = player {
                let has_guqin = game.sim.world().get::<sim_core::components::Inventory>(p).is_some_and(|inv| {
                    inv.items.iter().any(|&e| game.sim.world().get::<sim_core::components::ItemKind>(e).is_some_and(|k| k.0 == "jade_guqin_zither"))
                });
                let near_tea = game.sim.world().iter_entities().any(|er| {
                    er.get::<GridPos>().is_some_and(|gp| gp.chebyshev(pos) <= 2)
                        && er.get::<sim_core::components::PlacedFurniture>().is_some_and(|pf| pf.def_id == "tea_table")
                });
                if has_guqin || near_tea {
                    items.push(MenuItem::new("Play Seven-String Guqin", MenuCommand::PlayGuqin));
                }
                items.push(MenuItem::new("Beg for Street Alms", MenuCommand::BegForAlms));
                let in_beggars = game.sim.sect_politics().enrolled_faction.as_deref() == Some("beggars_sect");
                let stealth_lv = sim_core::skills::skill_level(game.sim.world(), p, sim_core::skills::SkillId::BreathStealth);
                if in_beggars || stealth_lv >= 3 {
                    items.push(MenuItem::new("Eavesdrop on Crowd Secrets (Gaibang)", MenuCommand::EavesdropCrowd));
                }
            }
            if let Some(p) = player {
                if sim_core::persona_stats::is_foundation_or_higher(game.sim.world(), p) {
                    items.push(MenuItem::new("Sculpt Bone Visage (4 Qi)", MenuCommand::SculptVisage));
                }
                if let Some(ps) = game.sim.world().get::<sim_core::persona_stats::PersonaStats>(p)
                    && (ps.beauty <= -60 || ps.sculpt_botches > 0)
                {
                    items.push(MenuItem::new("Unmask & Horrify Foes", MenuCommand::UnmaskHorrify));
                }
                let stance = sim_core::weiya::aura_stance_of(game.sim.world(), p);
                items.push(MenuItem::new(
                    format!("Aura Stance: {} (Cycle)", stance.label()),
                    MenuCommand::CycleAuraStance,
                ));
            }
            if let Some(p) = player {
                items.extend(usable_tile_techniques(game, p, pos, None));
            }
        }
        TileSubcategory::SelfPanels(_) => {
            items.push(MenuItem::new("Inventory... (i)", MenuCommand::OpenInventory));
            items.push(MenuItem::new("Cultivation... (v)", MenuCommand::OpenCultivation));
            items.push(MenuItem::new("Craft & refine... (r)", MenuCommand::OpenCrafting));
            items.push(MenuItem::new("Clan & family tree... (t)", MenuCommand::OpenFamilyTree));
            items.push(MenuItem::new("Jianghu overworld... (Tab)", MenuCommand::OpenOverworld));
            items.push(MenuItem::new("Jianghu chronicles & map... (F7)", MenuCommand::OpenChronicles));
            items.push(MenuItem::new("Nemesis hierarchy board... (F8)", MenuCommand::OpenNemesisBoard));
            items.push(MenuItem::new("Sect command & colony... (F6)", MenuCommand::OpenSectMenu));
            items.push(MenuItem::new("Heavenly Court & planes... (])", MenuCommand::OpenHeavenlyCourtMenu));
            if game.sim.in_auction_hub() {
                items.push(MenuItem::new("Black-Market Auction... ", MenuCommand::OpenAuction));
            }
            items.push(MenuItem::new("Auto-collect rules... (p)", MenuCommand::OpenCollectSettings));
            items.push(MenuItem::new("System... (Esc)", MenuCommand::OpenSystem));
        }
        TileSubcategory::CorpseArts(target) => {
            let kinds = sim_core::organs::extractable_organs(game.sim.world(), target);
            for k in kinds {
                items.push(MenuItem::new(format!("Extract {}", k.label()), MenuCommand::HarvestOrgan(target, k)));
            }
            items.push(MenuItem::new("Refine Corpse Puppet (talisman)", MenuCommand::RefineCorpsePuppet(target)));
            if game.sim.player_species() == sim_core::species::PlayableSpecies::YinGhost {
                items.push(MenuItem::new("Stitch Corpse Flesh (+HP)", MenuCommand::StitchCorpse(target)));
            }
            if items.is_empty() {
                items.push(MenuItem::new("(No extractable organs remain)", MenuCommand::Close));
            }
        }
        TileSubcategory::CaptiveMenu(target) => {
            use sim_core::components::CaptiveAction as C;
            items.push(MenuItem::new("Ransom prisoner to faction", MenuCommand::CaptiveAct(target, C::Ransom)));
            items.push(MenuItem::new("Interrogate for faction intel", MenuCommand::CaptiveAct(target, C::Interrogate)));
            items.push(MenuItem::new("Indoctrinate into follower", MenuCommand::CaptiveAct(target, C::Indoctrinate)));
            items.push(MenuItem::new("Release captive in mercy", MenuCommand::CaptiveAct(target, C::ReleaseMercy)));
            items.push(MenuItem::new("Extort Skills & Secret Arts ▸", MenuCommand::OpenLearnSkills(target)));
            for k in sim_core::organs::extractable_organs(game.sim.world(), target) {
                items.push(MenuItem::new(format!("Extract {} alive (-karma)", k.label()), MenuCommand::HarvestOrgan(target, k)));
            }
        }
        TileSubcategory::SubdueHostile(target) => {
            let name = creature_name(target);
            items.push(MenuItem::new(format!("Shackle {name} in chains"), MenuCommand::ShackleCaptive(target)));
            if let Some(p) = player
                && let Some(pid) = game.sim.world().get::<sim_core::components::StableId>(p)
                && sim_core::sealing::is_entity_trapped_by(game.sim.world(), target, pid.0)
            {
                items.push(MenuItem::new("Extort Skills (Sealed) ▸", MenuCommand::OpenLearnSkills(target)));
            }
            if game.sim.nemesis_verdict_available(target) {
                use sim_core::nemesis::NemesisVerdict as V;
                items.push(MenuItem::new(format!("Subjugate {name} (-karma)"), MenuCommand::NemesisVerdict(target, V::Subjugate)));
                items.push(MenuItem::new(format!("Humiliate & cast out {name}"), MenuCommand::NemesisVerdict(target, V::Humiliate)));
                items.push(MenuItem::new(format!("Show mercy to {name} (+karma)"), MenuCommand::NemesisVerdict(target, V::Mercy)));
            }
        }
        TileSubcategory::SealingArray(arr_e) => {
            use sim_core::sealing::SealingArrayAction as S;
            items.push(MenuItem::new("Inspect Array & Resonance", MenuCommand::FormationAct(arr_e, sim_core::crafts::FormationAction::Inspect)));
            items.push(MenuItem::new("Feed 3 Spirit Stones", MenuCommand::SealingArrayAct(arr_e, S::FeedStones(3))));
            items.push(MenuItem::new("Toggle Captive Qi Siphon (-Karma)", MenuCommand::SealingArrayAct(arr_e, S::ToggleSiphon)));
            items.push(MenuItem::new("Dismantle Sealing Array", MenuCommand::SealingArrayAct(arr_e, S::Dismantle)));
        }
        TileSubcategory::Formation(arr_e) => {
            use sim_core::crafts::FormationAction as F;
            items.push(MenuItem::new("Inspect Array & Resonance", MenuCommand::FormationAct(arr_e, F::Inspect)));
            if let Some(pf) = game.sim.world().get::<sim_core::components::PlacedFormation>(arr_e) {
                let kind = game.sim.content().formations.get(&pf.def_id).map(|d| d.kind);
                if pf.hostile_array {
                    items.push(MenuItem::new("Crack Array Eye (Array Skill)", MenuCommand::FormationAct(arr_e, F::CrackArrayEye)));
                } else {
                    if kind == Some(sim_core::content::FormationKind::TeleportBeacon) {
                        items.push(MenuItem::new("Activate Space-Folding Beacon", MenuCommand::FormationAct(arr_e, F::ActivateBeacon)));
                    }
                    if matches!(
                        kind,
                        Some(
                            sim_core::content::FormationKind::IllusionVeil
                                | sim_core::content::FormationKind::LightningRod
                                | sim_core::content::FormationKind::SealingCage
                                | sim_core::content::FormationKind::LightningTrap
                        )
                    ) {
                        items.push(MenuItem::new("Recharge (1 Spirit Stone)", MenuCommand::FormationAct(arr_e, F::Recharge(1))));
                    }
                    if !pf.ancient_seal {
                        items.push(MenuItem::new("Pack Up / Dismantle Array", MenuCommand::FormationAct(arr_e, F::Dismantle)));
                    }
                }
            }
        }
        TileSubcategory::Crop(crop_e) => {
            use sim_core::crafts::CropAction as C;
            if let Some(sc) = game.sim.world().get::<sim_core::components::SpiritCrop>(crop_e) {
                let ready = sc.growth >= sim_core::crafts::MATURE_CROP_GROWTH;
                if ready {
                    items.push(MenuItem::new("Harvest Spirit Herb", MenuCommand::Act(Action::HarvestCrop(crop_e))));
                } else {
                    if !sc.watered {
                        items.push(MenuItem::new("Water Roots (+2 growth, +mutant odds)", MenuCommand::CropAct(crop_e, C::Water)));
                    }
                    if !sc.spirit_infused {
                        items.push(MenuItem::new("Infuse Spirit Stone (1S, +4 growth, +yield)", MenuCommand::CropAct(crop_e, C::InfuseSpiritStone)));
                    }
                }
            }
            items.push(MenuItem::new("Inspect Soil & Aura", MenuCommand::CropAct(crop_e, C::Inspect)));
        }
        TileSubcategory::AncientPrisoner(prisoner) => {
            use sim_core::sealing::AncientPrisonerAction as A;
            items.push(MenuItem::new("Bargain for Lost Art (2S)", MenuCommand::AncientPrisonerAct(prisoner, A::BargainSkill)));
            items.push(MenuItem::new("Reinforce Seal (2S, +Karma)", MenuCommand::AncientPrisonerAct(prisoner, A::ReinforceSeal)));
            items.push(MenuItem::new("Break Nine-Chain Seal!", MenuCommand::AncientPrisonerAct(prisoner, A::BreakSeal)));
        }
        TileSubcategory::DongfuMenu(pos) => {
            use sim_core::components::BuildKind;
            items.push(MenuItem::new("Inspect Room Feng Shui & Land", MenuCommand::InspectFengShui(pos)));
            items.push(MenuItem::new("Toggle Feng Shui Overlay (Shift+F)", MenuCommand::ToggleFengShuiOverlay));
            items.push(MenuItem::new("Architect Mode: Floors/Windows ▸", MenuCommand::OpenArchitectMenu));
            let ppos = player.and_then(|p| views.iter().find(|v| v.entity == p).map(|v| v.pos));
            let walkable = game.sim.tile_map().get(pos).is_walkable();
            if !walkable && ppos.is_some_and(|pp| pp != pos) {
                items.push(MenuItem::new("Excavate Rock Wall", MenuCommand::DigWall(pos)));
            } else {
                for k in BuildKind::ALL {
                    if k.is_wall() && ppos == Some(pos) {
                        continue;
                    }
                    let (_, mat_short) = k.required_materials();
                    let lbl = short_label(&format!("Build {} ({}c, {})", k.label(), k.cost_copper(), mat_short), 54);
                    items.push(MenuItem::new(lbl, MenuCommand::ConstructDongfu(pos, k)));
                }
            }
            items.push(MenuItem::new("Buy Land Deed (120c)", MenuCommand::BuyLandDeed));
        }
        TileSubcategory::FurnitureMenu(_pos, sid) => {
            use sim_core::content::FurnitureCategory as FC;
            use sim_core::furniture::FurnitureAction as FA;
            if let Some((_, _name, pf)) = game.sim.world().iter_entities().find_map(|er| {
                let s = er.get::<sim_core::components::StableId>()?;
                if s.0 != sid {
                    return None;
                }
                let pf = er.get::<sim_core::components::PlacedFurniture>()?.clone();
                let dn = er.get::<sim_core::components::DisplayName>().map_or_else(|| pf.def_id.clone(), |d| d.0.clone());
                Some((s.0, dn, pf))
            }) {
                let cat = game.sim.content().furniture.get(&pf.def_id).map(|d| d.category);
                match cat {
                    Some(FC::Door) => {
                        if pf.locked {
                            items.push(MenuItem::new("Unlock w/ Yamen Master Key", MenuCommand::FurnitureAct(sid, FA::UnlockWithKey)));
                        }
                        let lbl = if pf.closed { "Open door" } else { "Close door" };
                        items.push(MenuItem::new(lbl, MenuCommand::FurnitureAct(sid, FA::ToggleDoor)));
                    }
                    Some(FC::Storage) => {
                        if pf.def_id == "relic_display_rack" {
                            items.push(MenuItem::new("Display Relic on Rack (+Prestige)", MenuCommand::FurnitureAct(sid, FA::DisplayRelic)));
                        }
                        items.push(MenuItem::new("Open Storage (Browse / Deposit)", MenuCommand::FurnitureAct(sid, FA::InspectStorage)));
                        items.push(MenuItem::new("Quick-Loot All", MenuCommand::FurnitureAct(sid, FA::OpenChest)));
                        if pf.trap.is_some() && pf.trap_armed {
                            items.push(MenuItem::new("Disarm chest trap", MenuCommand::FurnitureAct(sid, FA::DisarmTrap)));
                        } else if pf.trap.is_none() {
                            items.push(MenuItem::new("Rig needle trap", MenuCommand::FurnitureAct(sid, FA::RigTrap)));
                        }
                    }
                    Some(FC::Bed) => {
                        items.push(MenuItem::new("Rest / sleep in bed", MenuCommand::FurnitureAct(sid, FA::RestBed)));
                    }
                    Some(FC::Bath) => {
                        items.push(MenuItem::new("Soak in bathhouse tub", MenuCommand::FurnitureAct(sid, FA::SoakBath)));
                    }
                    Some(FC::Trapdoor) => {
                        items.push(MenuItem::new("Descend through Secret Trapdoor", MenuCommand::FurnitureAct(sid, FA::EnterTrapdoor)));
                    }
                    Some(FC::Workstation) => {
                        if pf.def_id == "spirit_herb_bed" {
                            items.push(MenuItem::new("Plant Spirit Seed in Herb Bed", MenuCommand::FurnitureAct(sid, FA::PlantHerbBed)));
                            items.push(MenuItem::new("Water & Tend / Harvest Herb Bed", MenuCommand::FurnitureAct(sid, FA::TendHerbBed)));
                            items.push(MenuItem::new("Infuse Herb Bed (1 Spirit Stone)", MenuCommand::FurnitureAct(sid, FA::InfuseHerbBed)));
                        } else {
                            items.push(MenuItem::new("Open Crafting & Refining (r)", MenuCommand::OpenCrafting));
                            if matches!(
                                pf.def_id.as_str(),
                                "cooking_hearth" | "alchemy_tripod"
                            ) && !game.sim.ecology().tamed_flames.is_empty()
                            {
                                items.push(MenuItem::new("Cook with Heavenly Flame (Bun or 5c)", MenuCommand::FurnitureAct(sid, FA::CookWithHeavenlyFlame)));
                            }
                        }
                    }
                    _ => {
                        if pf.def_id == "stone_training_lock" {
                            items.push(MenuItem::new(
                                "Hoist Stone Training Lock (+Weightlifting)",
                                MenuCommand::FurnitureAct(sid, FA::TrainStoneLock),
                            ));
                        } else if pf.def_id == "ancestral_altar" {
                            items.push(MenuItem::new(
                                "Offer Incense & Pray (+Shrine Faith)",
                                MenuCommand::FurnitureAct(sid, FA::PrayAtAltar),
                            ));
                            items.push(MenuItem::new(
                                "Invoke Rainstorm Ritual (15 Qi + 1 Stone)",
                                MenuCommand::FurnitureAct(sid, FA::InvokeRainstormRitual),
                            ));
                            items.push(MenuItem::new(
                                "Take Ancient Stele Ink-Rubbing (5c)",
                                MenuCommand::TakeSteleRubbing(sid),
                            ));
                        } else if pf.def_id == "jasper_heart_mirror" {
                            items.push(MenuItem::new("Touch Jasper Heart-Mirror Stele", MenuCommand::FurnitureAct(sid, FA::TouchHeartMirror)));
                            items.push(MenuItem::new("Take Ancient Stele Ink-Rubbing (5c)", MenuCommand::TakeSteleRubbing(sid)));
                        } else if pf.def_id == "elemental_spirit_pillar" {
                            items.push(MenuItem::new("Channel Five-Phase Resonance Pillar", MenuCommand::FurnitureAct(sid, FA::ChannelSpiritPillar)));
                        } else if pf.def_id == "lotus_ablution_basin" {
                            items.push(MenuItem::new("Cleanse at Lotus Basin & Ring Bell", MenuCommand::FurnitureAct(sid, FA::CleanseAndRingBell)));
                        } else if pf.def_id == "ordination_incense_brazier" {
                            items.push(MenuItem::new("Kneel at Nine-Incense Brazier", MenuCommand::FurnitureAct(sid, FA::KneelIncenseBrazier)));
                        } else if pf.def_id == "courtyard_step_debris" {
                            items.push(MenuItem::new("Sweep Gate-Step Leaves & Dust", MenuCommand::FurnitureAct(sid, FA::SweepStepDebris)));
                        } else if pf.def_id == "town_directory_signpost" {
                            items.push(MenuItem::new("Read Town Directory (Reveal Shops & People)", MenuCommand::FurnitureAct(sid, FA::ReadDirectorySignpost)));
                        } else if pf.def_id == "book_of_life_and_death_pedestal" {
                            items.push(MenuItem::new("Strike Your Name from Book of Life & Death (Revive!)", MenuCommand::FurnitureAct(sid, FA::StrikeBookOfLifeAndDeath)));
                        } else if pf.def_id == "meng_po_cauldron" {
                            items.push(MenuItem::new("Bottle Meng Po Soup (Forgetfulness)", MenuCommand::FurnitureAct(sid, FA::BottleMengPoSoup)));
                            items.push(MenuItem::new("Spilled-Sleeve Reincarnation", MenuCommand::FurnitureAct(sid, FA::SpilledSleeveReincarnate)));
                        } else if pf.def_id == "six_paths_wheel" {
                            items.push(MenuItem::new("Step Into Six-Paths Wheel (Reincarnate)", MenuCommand::FurnitureAct(sid, FA::SixPathsReincarnate)));
                        } else if pf.def_id == "golden_celestial_gate" {
                            items.push(MenuItem::new("Step Through Golden Celestial Gate", MenuCommand::FurnitureAct(sid, FA::StepThroughCelestialGate)));
                            items.push(MenuItem::new("Defy Gate (Earth-Bound Sovereign)", MenuCommand::FurnitureAct(sid, FA::DefyCelestialGate)));
                        } else if pf.def_id == "ascension_dao_stele" {
                            items.push(MenuItem::new("Comprehend Ascension Dao Stele", MenuCommand::FurnitureAct(sid, FA::ComprehendAscensionStele)));
                            items.push(MenuItem::new("Carve Cheeky Dao-Graffiti on Ascension Stele", MenuCommand::FurnitureAct(sid, FA::VandalizeAscensionStele)));
                        } else if matches!(pf.def_id.as_str(), "ancient_era_stele" | "shattered_sect_plaque" | "temple_mural") {
                            items.push(MenuItem::new("Read Inscription (Lore & Insight)", MenuCommand::FurnitureAct(sid, FA::ReadLoreInscription)));
                        } else if pf.def_id == "palace_longqi_lantern" {
                            items.push(MenuItem::new("Dim / Relight Longqi Suppression Lantern", MenuCommand::FurnitureAct(sid, FA::TogglePalaceLongqiLantern)));
                        } else if pf.def_id == "imperial_edict_archive" {
                            items.push(MenuItem::new("Inspect Six-Ministries Edict Archive", MenuCommand::FurnitureAct(sid, FA::InspectPalaceArchive)));
                        } else if pf.def_id == "nine_earth_gravity_stele" || pf.def_id == "dongfu_gravity_crucible" {
                            items.push(MenuItem::new("Temper at Gravity Stele", MenuCommand::FurnitureAct(sid, FA::TemperAtGravityStele)));
                        } else if pf.def_id == "yaochi_peach_tree" {
                            items.push(MenuItem::new("Pluck Nine-Millennium Peach", MenuCommand::FurnitureAct(sid, FA::LootYaochiPeachTree)));
                        } else if pf.def_id == "bagua_pill_furnace" {
                            items.push(MenuItem::new("Loot Bagua Pill Furnace", MenuCommand::FurnitureAct(sid, FA::LootBaguaPillFurnace)));
                            if !game.sim.ecology().tamed_flames.is_empty() {
                                items.push(MenuItem::new("Cook with Heavenly Flame (Bun or 5c)", MenuCommand::FurnitureAct(sid, FA::CookWithHeavenlyFlame)));
                            }
                        } else if matches!(pf.def_id.as_str(), "iron_brazier" | "roadside_campfire") {
                            if pf.def_id == "roadside_campfire" {
                                items.push(MenuItem::new("Warm & Rest by Campfire", MenuCommand::FurnitureAct(sid, FA::RestAtCampfire)));
                            }
                            if !game.sim.ecology().tamed_flames.is_empty() {
                                items.push(MenuItem::new("Cook with Heavenly Flame (Bun or 5c)", MenuCommand::FurnitureAct(sid, FA::CookWithHeavenlyFlame)));
                            }
                        } else if pf.def_id == "spirit_koi_pond" {
                            items.push(MenuItem::new("Feed Vermilion Koi (+Sanity, -Xinmo)", MenuCommand::FurnitureAct(sid, FA::FeedKoiPond)));
                        } else if pf.def_id == "sparring_dummy" {
                            items.push(MenuItem::new("Spar at Wooden Dummy", MenuCommand::FurnitureAct(sid, FA::TrainAtDummy)));
                        } else if pf.def_id == "tea_table" {
                            items.push(MenuItem::new("Sit & Sip: Longjing Tea (3c, +25% XP & Eavesdrop)", MenuCommand::FurnitureAct(sid, FA::SipLongjingTea)));
                            items.push(MenuItem::new("Sit & Sip: Bamboo Leaf Green (5c, +Qi/Calm & Eavesdrop)", MenuCommand::FurnitureAct(sid, FA::SipBambooWine)));
                            items.push(MenuItem::new("Sit & Sip: Scorching Sorghum (8c, +3 ATK & Eavesdrop)", MenuCommand::FurnitureAct(sid, FA::SipSorghumLiquor)));
                            items.push(MenuItem::new("Challenge Patron to Drinking Duel (5c)", MenuCommand::FurnitureAct(sid, FA::TavernDrinkingDuel)));
                            items.push(MenuItem::new("Kick / Hurl Table into Brawl!", MenuCommand::FurnitureAct(sid, FA::HurlFurniture)));
                            items.push(MenuItem::new("Gu-Pit Ring: Wager (30c)", MenuCommand::FurnitureAct(sid, FA::EnterGuPitMatch)));
                            items.push(MenuItem::new("Gu-Pit Ring: Liquor Spike (30c)", MenuCommand::FurnitureAct(sid, FA::EnterGuPitMatchSpiked)));
                        } else if pf.def_id == "storyteller_drum_stand" {
                            items.push(MenuItem::new("Listen to Storyteller's Chapter (Shuoshu)", MenuCommand::FurnitureAct(sid, FA::StorytellerListen)));
                            items.push(MenuItem::new("Tip Silver: Praise Your Deeds (+Fame, 15c)", MenuCommand::FurnitureAct(sid, FA::StorytellerPraise)));
                            items.push(MenuItem::new("Tip Silver: Smear a Rival (15c)", MenuCommand::FurnitureAct(sid, FA::StorytellerSmear)));
                            items.push(MenuItem::new("Ask About Local Legends (10c)", MenuCommand::FurnitureAct(sid, FA::StorytellerLegend)));
                        } else if matches!(pf.def_id.as_str(), "tavern_stool" | "clay_wine_jar" | "street_lantern" | "wine_cellar_rack") {
                            items.push(MenuItem::new("Kick / Hurl into Brawl! (Dragon Inn)", MenuCommand::FurnitureAct(sid, FA::HurlFurniture)));
                        } else if pf.def_id == "immortal_ascension_pool" {
                            items.push(MenuItem::new("Inspect Ascension Pool", MenuCommand::FurnitureAct(sid, FA::InspectAscensionPool)));
                        } else if pf.def_id == "fengshen_investiture_stele" {
                            items.push(MenuItem::new("Inspect Fengshen Stele", MenuCommand::FurnitureAct(sid, FA::OpenFengshenStele)));
                        } else if pf.def_id == "clan_bloodline_trial_altar" {
                            items.push(MenuItem::new("Start / Complete Clan Bloodline Trial", MenuCommand::FurnitureAct(sid, FA::OpenClanTrialAltar)));
                        } else if pf.def_id == "censorate_field_ledger" {
                            items.push(MenuItem::new("Unseal Censorate Field Ledger", MenuCommand::FurnitureAct(sid, FA::InspectFieldLedger)));
                        } else if pf.def_id == "ascension_relay_altar" {
                            items.push(MenuItem::new("Pull Mortal Disciples Upward (Relay)", MenuCommand::FurnitureAct(sid, FA::TriggerAscensionRelay)));
                        } else if sim_core::crime_justice::is_alarm_gong_def(&pf.def_id) {
                            items.push(MenuItem::new("Muffle Alarm Gong (Stealth Sabotage)", MenuCommand::FurnitureAct(sid, FA::MuffleAlarmGong)));
                            items.push(MenuItem::new("Strike Gong (Decoy Distraction)", MenuCommand::FurnitureAct(sid, FA::RingAlarmGong)));
                        } else if pf.def_id == "lamp_oil_jar" {
                            items.push(MenuItem::new("Shatter Oil Vat (3x3 Flammable)", MenuCommand::FurnitureAct(sid, FA::TriggerSetPiece)));
                        } else if pf.def_id == "hanging_temple_bell" {
                            items.push(MenuItem::new("Strike Temple Bell (Stun Wave)", MenuCommand::FurnitureAct(sid, FA::TriggerSetPiece)));
                        } else if pf.def_id == "cracked_stone_pillar" {
                            items.push(MenuItem::new("Topple Cracked Pillar (Rubble)", MenuCommand::FurnitureAct(sid, FA::TriggerSetPiece)));
                        } else if matches!(pf.def_id.as_str(), "town_bulletin_board" | "heavenly_bulletin_board" | "sect_task_stele" | "teahouse_rumor_table" | "biaoju_escort_desk") {
                            items.push(MenuItem::new("Inspect Contracts & Board (J)", MenuCommand::FurnitureAct(sid, FA::InspectBulletinBoard)));
                            if pf.def_id == "teahouse_rumor_table" {
                                items.push(MenuItem::new("Sit & Sip: Longjing Tea (3c, +25% XP & Eavesdrop)", MenuCommand::FurnitureAct(sid, FA::SipLongjingTea)));
                                items.push(MenuItem::new("Sit & Sip: Bamboo Leaf Green (5c, +Qi/Calm & Eavesdrop)", MenuCommand::FurnitureAct(sid, FA::SipBambooWine)));
                                items.push(MenuItem::new("Sit & Sip: Scorching Sorghum (8c, +3 ATK & Eavesdrop)", MenuCommand::FurnitureAct(sid, FA::SipSorghumLiquor)));
                                items.push(MenuItem::new("Challenge Patron to Drinking Duel (5c)", MenuCommand::FurnitureAct(sid, FA::TavernDrinkingDuel)));
                                items.push(MenuItem::new("Buy 7-Day Jianghu Tabloid (2c)", MenuCommand::FurnitureAct(sid, FA::BuyTeahouseTabloid)));
                                items.push(MenuItem::new("Teahouse Weather Bookie", MenuCommand::FurnitureAct(sid, FA::ConsultWeatherBookie)));
                                items.push(MenuItem::new("Gu-Pit Ring: Wager (30c)", MenuCommand::FurnitureAct(sid, FA::EnterGuPitMatch)));
                                items.push(MenuItem::new("Gu-Pit Ring: Liquor Spike (30c)", MenuCommand::FurnitureAct(sid, FA::EnterGuPitMatchSpiked)));
                            }
                            if pf.def_id == "sect_task_stele" {
                                items.push(MenuItem::new("Take Ancient Stele Ink-Rubbing (5c)", MenuCommand::TakeSteleRubbing(sid)));
                            }
                        } else if pf.def_id == "auction_velvet_curtain" {
                            items.push(MenuItem::new("Step Inside Grand Auction Hall", MenuCommand::FurnitureAct(sid, FA::EnterAuctionHall)));
                        } else if matches!(pf.def_id.as_str(), "auction_gavel_podium" | "auction_lot_pedestal") {
                            items.push(MenuItem::new("Attend Bidding at Jade-Gavel Podium", MenuCommand::FurnitureAct(sid, FA::OpenAuctionPodium)));
                        } else if pf.def_id == "auction_exit_curtain" {
                            items.push(MenuItem::new("Step Back Outside Auction Hall", MenuCommand::FurnitureAct(sid, FA::ExitAuctionHall)));
                        }
                    }
                }
                if !pf.def_id.starts_with("auction_")
                    && !pf.def_id.starts_with("palace_")
                    && pf.def_id != "imperial_edict_archive"
                {
                    if let Some(fe) = game.sim.entity_by_id(sim_core::components::StableId(sid))
                        && sim_core::furniture::is_destructible_furniture(game.sim.world(), fe)
                    {
                        items.push(MenuItem::new("Smash & Destroy Obstacle", MenuCommand::FurnitureAct(sid, FA::SmashProp)));
                    }
                    if pf.owner_faction.is_some() {
                        items.push(MenuItem::new("Claim with Furniture Ticket", MenuCommand::FurnitureAct(sid, FA::ClaimWithTicket)));
                        items.push(MenuItem::new("Steal / Smash Furniture (-Karma)", MenuCommand::FurnitureAct(sid, FA::StealOrSmash)));
                    } else {
                        items.push(MenuItem::new("Reclaim / Smash Furniture", MenuCommand::FurnitureAct(sid, FA::StealOrSmash)));
                    }
                }
            }
        }
        TileSubcategory::ImpostorMenu(target) => {
            use sim_core::duels::ImpostorAction as I;
            items.push(MenuItem::new("Expose & Slap Impostor (+Face)", MenuCommand::ImpostorAct(target, I::ExposeAndSlap)));
            items.push(MenuItem::new("Extort Franchise Royalties (+80c)", MenuCommand::ImpostorAct(target, I::ExtortRoyalties)));
            items.push(MenuItem::new("Recruit as Shadow Decoy", MenuCommand::ImpostorAct(target, I::RecruitDecoy)));
        }
        TileSubcategory::SpeciesMenu(_) => {
            use sim_core::species::PlayableSpecies as PS;
            match game.sim.player_species() {
                PS::SpiritBeast => {
                    items.push(MenuItem::new("Toggle Huaxing Human Form", MenuCommand::ToggleSpeciesForm));
                }
                PS::SwordSpirit => {
                    items.push(MenuItem::new("Devour Metallic Gear ▸", MenuCommand::OpenDevourMetal));
                    if game.sim.non_human_state().and_then(|s| s.bonded_wielder).is_some() {
                        items.push(MenuItem::new("Whisper Sword-Dao to Wielder", MenuCommand::WhisperWielderDao));
                        items.push(MenuItem::new("Detach from Bonded Wielder", MenuCommand::DetachWielder));
                    }
                    if game.sim.in_overworld_map() {
                        items.push(MenuItem::new("Toggle Natural Sword-Flight", MenuCommand::ToggleSwordFlight));
                    }
                }
                PS::YinGhost => {
                    if let Some(ppos) = player.and_then(|p| views.iter().find(|v| v.entity == p).map(|v| v.pos))
                        && let Some(dir) = sim_core::Direction::ALL
                            .into_iter()
                            .find(|d| game.sim.tile_map().get(ppos.step(*d)) == sim_core::Tile::Wall)
                    {
                        items.push(MenuItem::new("Phase Through Adjacent Barrier (2 Qi)", MenuCommand::GhostPhase(dir)));
                    }
                    if items.is_empty() {
                        items.push(MenuItem::new("Right-click adjacent wall or corpse", MenuCommand::Close));
                    }
                }
                PS::PlantSpirit => {
                    items.push(MenuItem::new("Toggle Rooted Photosynthesis", MenuCommand::ToggleSpeciesForm));
                }
                PS::BronzeAutomaton => {
                    items.push(MenuItem::new("Stoke Chest Furnace ▸", MenuCommand::OpenStokeFurnace));
                }
                PS::HeartDemon => {
                    use sim_core::ascension_paths::AscensionPathAction as A;
                    items.push(MenuItem::new("Whisper Host Obsession (+Erosion)", MenuCommand::AscensionPathAct(A::WhisperHostFlaw)));
                    items.push(MenuItem::new("Enter / Conquer Mind-Sea Arena", MenuCommand::AscensionPathAct(A::EnterMindSea)));
                    items.push(MenuItem::new("Maintain Social Masquerade (+22%)", MenuCommand::AscensionPathAct(A::MaintainMasquerade)));
                    items.push(MenuItem::new("Plant Dormant Demon-Seed", MenuCommand::AscensionPathAct(A::PlantDemonSeed)));
                }
                PS::Human => {
                    items.push(MenuItem::new("(No non-human species arts)", MenuCommand::Close));
                }
            }
        }
    }

    items.push(MenuItem::new("← Back", MenuCommand::OpenTileMenu(tile)));
    items.push(MenuItem::new("Cancel", MenuCommand::Close));
    items
}

/// Actions for an item in the player's inventory or equipment (root options + Treasure Arts subcategory).
pub fn build_item_menu(game: &mut Game, item: Entity) -> Vec<MenuItem> {
    let mut items = Vec::new();
    if let Some(player) = game.sim.controlled_creature()
        && let Some(inv) = game.sim.inventory(player)
    {
        let equipped = inv.equipped.iter().any(|s| s.item.as_ref().is_some_and(|i| i.entity == item));
        let is_weapon = game.sim.item_view(item).is_some_and(|v| v.damage.is_some());
        if equipped {
            let label = if is_weapon { "Put away" } else { "Take off" };
            items.push(MenuItem::new(label, MenuCommand::Act(Action::Unequip(item))));
        } else if game.sim.can_equip(player, item) {
            let label = if is_weapon { "Wield" } else { "Wear" };
            items.push(MenuItem::new(label, MenuCommand::Act(Action::Equip(item))));
        }
        if let Some(verb) = game.sim.item_view(item).and_then(|v| v.use_verb) {
            items.push(MenuItem::new(capitalize(&verb), MenuCommand::Act(Action::Use(item))));
        }
        items.push(MenuItem::new("Throw", MenuCommand::BeginThrow(item)));
        items.push(MenuItem::new("Forge & Treasure Arts ▸", MenuCommand::OpenItemSubmenu(item)));
        if game
            .sim
            .world()
            .get::<sim_core::components::ItemInstance>(item)
            .and_then(|i| i.ring_soul.as_ref())
            .is_some_and(|r| !r.exorcised)
        {
            items.push(MenuItem::new("Commune with Ring Soul ▸", MenuCommand::OpenRingSoulMenu(item)));
        }
        items.push(MenuItem::new("Drop", MenuCommand::Act(Action::Drop(item))));
    }
    items.push(MenuItem::new("Inspect", MenuCommand::InspectItem(item)));
    items.push(MenuItem::new("Cancel", MenuCommand::Close));
    items
}

pub fn build_item_submenu(game: &mut Game, item: Entity) -> Vec<MenuItem> {
    let mut items = Vec::new();
    if let Some(iv) = game.sim.item_view(item)
        && iv.grade.is_some()
        && iv.equip.is_some()
    {
        items.push(MenuItem::new("Refine (+1)", MenuCommand::Act(Action::RefineItem(item))));
        items.push(MenuItem::new("Inscribe enchantment ▸", MenuCommand::BeginInscribe(item)));
        items.push(MenuItem::new("Socket beast core / spirit stone ▸", MenuCommand::BeginSocket(item)));
        items.push(MenuItem::new("Blood-bind treasure (-4 HP)", MenuCommand::Act(Action::BloodBind(item))));
        if iv.display_name.contains("[Spirit]") {
            items.push(MenuItem::new("Commune with artifact spirit", MenuCommand::Act(Action::CommuneSpirit(item))));
        }
    }
    items.push(MenuItem::new("Toggle heirloom mark", MenuCommand::Act(Action::ToggleHeirloom(item))));
    items.push(MenuItem::new("← Back", MenuCommand::OpenItemMenu(item)));
    items.push(MenuItem::new("Cancel", MenuCommand::Close));
    items
}

pub fn collect_settings_menu(game: &Game) -> Vec<MenuItem> {
    let rules = game.sim.auto_collect_rules();
    let mut items: Vec<MenuItem> = sim_core::content::ItemCategory::ALL
        .iter()
        .map(|c| {
            let mark = if rules.categories.contains(c) { "[x]" } else { "[ ]" };
            MenuItem::new(format!("{mark} {}", c.label()), MenuCommand::ToggleCollect(*c))
        })
        .collect();
    items.push(MenuItem::new(
        format!("Min value per weight: {:.0} (cycle)", rules.min_value_per_weight),
        MenuCommand::CycleCollectRatio,
    ));
    items
}

pub fn system_menu(game: &mut Game) -> Vec<MenuItem> {
    let mode = if game.permadeath { "permadeath" } else { "checkpoint" };
    let dead = game.outcome == AdvanceOutcome::PlayerDead;
    let mut items = Vec::new();
    if dead && !game.permadeath {
        let has_heirs = game.sim.family_tree_view().members.iter().any(|m| m.can_succeed);
        if has_heirs {
            items.push(MenuItem::new("Continue lineage as heir...", MenuCommand::BeginSuccession));
        }
    }
    if !dead {
        items.push(MenuItem::new("Save game (F2)", MenuCommand::Save));
        items.push(MenuItem::new("Draw currency from pouch...", MenuCommand::OpenPouchMenu));
    }
    if !(dead && game.permadeath) {
        items.push(MenuItem::new("Load game (F3)", MenuCommand::Load));
    }
    items.push(MenuItem::new("Controls & mechanics guide (F1 / ?)", MenuCommand::OpenControls));
    items.push(MenuItem::new("New world (F5)", MenuCommand::NewWorld));
    if !dead {
        items.push(MenuItem::new("Sect command & colony (F6)", MenuCommand::OpenSectMenu));
        items.push(MenuItem::new("Heavenly Court & planes (])", MenuCommand::OpenHeavenlyCourtMenu));
        items.push(MenuItem::new("Jianghu overworld (Tab)", MenuCommand::OpenOverworld));
        items.push(MenuItem::new("Jianghu chronicles & map (F7)", MenuCommand::OpenChronicles));
        items.push(MenuItem::new("Nemesis hierarchy board (F8)", MenuCommand::OpenNemesisBoard));
        items.push(MenuItem::new("Clan & family tree (t)", MenuCommand::OpenFamilyTree));
        items.push(MenuItem::new("Auto-collect settings (p)", MenuCommand::OpenCollectSettings));
        items.push(MenuItem::new("Mod load & validation report ([)", MenuCommand::OpenModReport));
        items.push(MenuItem::new(
            format!("Romance preference: {} (cycle)", game.sim.romance_pref_label()),
            MenuCommand::CycleRomancePref,
        ));
    }
    items.push(MenuItem::new(format!("Death mode: {mode}"), MenuCommand::Close));
    items.push(MenuItem::new("Cancel", MenuCommand::Close));
    items
}

pub fn build_cultivation_menu(game: &mut Game) -> Vec<MenuItem> {
    let mut items = vec![
        MenuItem::new("Meditate", MenuCommand::Act(Action::Meditate)),
        MenuItem::new("Create / Revise Custom Art ▸", MenuCommand::OpenCustomArtMenu),
        MenuItem::new("Enter seclusion (1 year)", MenuCommand::Act(Action::Seclude(1))),
        MenuItem::new("Enter seclusion (3 years)", MenuCommand::Act(Action::Seclude(3))),
        MenuItem::new("Enter seclusion (5 years)", MenuCommand::Act(Action::Seclude(5))),
        MenuItem::new("Enter seclusion (10 years)", MenuCommand::Act(Action::Seclude(10))),
    ];
    if let Some(player) = game.sim.controlled_creature()
        && let Some(view) = game.sim.cultivation(player)
    {
        items.push(MenuItem::new(
            format!("Body: {} | Soul: {} | Heart demon: {} | Karma: {:+}", view.body_stage_label, view.soul_stage_label, view.heart_demon, view.karma),
            MenuCommand::Close,
        ));
        if let Some(gc) = &view.golden_core_label {
            items.push(MenuItem::new(format!("Golden Core: {gc}"), MenuCommand::Close));
        }
        if let Some(pt) = &view.pending_tribulation {
            items.push(MenuItem::new(format!("Tribulation Descending -> {pt}"), MenuCommand::Close));
        }
        if !view.wounds.is_empty() {
            items.push(MenuItem::new(format!("Wounds: {}", view.wounds.join(", ")), MenuCommand::Close));
        }
        match (view.breakthrough_chance, &view.breakthrough_blocked) {
            (Some(chance), _) => items.push(MenuItem::new(
                format!("Attempt breakthrough to {} ({chance}%)", view.next_realm.clone().unwrap_or_default()),
                MenuCommand::Act(Action::Breakthrough),
            )),
            (None, Some(reason)) => items.push(MenuItem::new(format!("Breakthrough: {reason}"), MenuCommand::Close)),
            _ => {}
        }
        for t in view.techniques.iter() {
            let tag = if let Some(evo) = &t.chosen_evolution {
                format!(" [{evo}]")
            } else if t.mastery_label == "Dao" {
                " [Dao]".to_string()
            } else {
                format!(" [{} {}/{}]", t.mastery_label, t.exp, t.next_exp)
            };
            let label = match &t.blocked {
                None => format!("{}{tag} ({} qi)", t.name, t.qi_cost),
                Some(reason) => format!("{}{tag} - {reason}", t.name),
            };
            let command = if t.blocked.is_none() { MenuCommand::BeginTechnique(t.slot) } else { MenuCommand::Close };
            items.push(MenuItem::new(label, command));
            if !t.available_evolutions.is_empty() {
                items.push(MenuItem::new(
                    format!("* Evolve {} (Dao Metamorphosis)...", t.name),
                    MenuCommand::BeginEvolveTechnique(t.slot),
                ));
            }
        }
    }
    items.push(MenuItem::new("Cancel", MenuCommand::Close));
    items
}


pub fn show_auction_menu(game: &mut Game, ui: &mut UiState, banner_note: Option<String>) {
    let Some(av) = game.sim.auction_view() else {
        ui.info = vec!["No active black-market auction right now.".to_string()];
        return;
    };
    ui.mode = InputMode::Normal;
    let mut info = vec![format!(
        "BLACK-MARKET AUCTION, Lot {}/{} (R{}) | Pouch: {}c",
        av.active_lot.min(av.total_lots),
        av.total_lots,
        av.round,
        av.player_copper
    )];
    info.push(format!(
        "Lot: {} ({}){}  [High Bid: {}c, {}]",
        av.lot_title,
        av.category_note,
        if av.contraband { " [Contraband]" } else { "" },
        av.high_bid,
        av.high_bidder_label
    ));
    if let Some(note) = banner_note {
        info.push(note);
    } else {
        info.push(av.status_line.clone());
    }
    ui.info = info;
    let mut entries = Vec::new();
    if !av.finished {
        entries.push(MenuItem::new(
            format!("[Lot {}/{} R{}] Bid {}c ({})", av.active_lot, av.total_lots, av.round, av.high_bid, av.high_bidder_label),
            MenuCommand::AuctionRefresh,
        ));
        entries.push(MenuItem::new(format!("Raise bid -> {}c", av.min_raise), MenuCommand::AuctionBid(false)));
        entries.push(MenuItem::new(format!("Jump bid -> {}c (shock)", av.jump_bid), MenuCommand::AuctionBid(true)));
        entries.push(MenuItem::new("Intimidate bidders (-karma)", MenuCommand::AuctionIntimidate));
        entries.push(MenuItem::new("Pass / settle current lot", MenuCommand::AuctionPass));
    } else {
        entries.push(MenuItem::new("(Today's auction lots concluded)", MenuCommand::AuctionRefresh));
    }
    entries.push(MenuItem::new("Consign organ / contraband ▸", MenuCommand::OpenAuctionConsign));
    for (idx, w) in av.won_by_npcs.iter().enumerate() {
        if !w.stalked {
            entries.push(MenuItem::new(
                format!("Stalk winner: {}", w.winner_name),
                MenuCommand::AuctionStalk(idx as u8),
            ));
        }
    }
    entries.push(MenuItem::new("Leave Auction Hall", MenuCommand::Close));
    ui.menu = Some(
        ContextMenu::new(None, None, entries)
            .with_slot_and_title(WindowSlot::ActionMenu, "Black-Market Auction"),
    );
    finalize_open_menu(game, ui);
}

/// Next visible hostile after `from`, ordered by distance from player.
pub fn next_target(game: &mut Game, from: GridPos) -> Option<GridPos> {
    let views = game.sim.entity_views();
    let player = views.iter().find(|v| v.is_player)?.pos;
    let mut targets: Vec<GridPos> = views.iter().filter(|v| v.hostile && v.visible && !v.dead).map(|v| v.pos).collect();
    targets.sort_by_key(|p| (player.chebyshev(*p), p.y, p.x));
    let current = targets.iter().position(|p| *p == from);
    match current {
        Some(i) => targets.get((i + 1) % targets.len()).copied(),
        None => targets.first().copied(),
    }
}

pub fn pick_up_here(game: &mut Game, ui: &mut UiState) {
    let Some(pos) = game.sim.player_pos() else { return };
    let items = game.sim.items_at(pos);
    match items.len() {
        0 => {
            ui.info = vec!["There is nothing here to pick up.".to_string()];
            ui.revision += 1;
        }
        1 => execute(game, ui, MenuCommand::Act(Action::PickUp(items[0].entity))),
        _ => {
            let mut entries = Vec::with_capacity(items.len() + 2);
            entries.push(MenuItem::new(
                format!("★ Pick Up All ({} items)", items.len()),
                MenuCommand::PickUpAllAt(pos),
            ));
            for i in &items {
                entries.push(MenuItem::new(
                    format!("Pick up the {}", i.display_name),
                    MenuCommand::PickUpOneKeepOpen(pos, i.entity),
                ));
            }
            entries.push(MenuItem::new("Cancel", MenuCommand::Close));
            ui.menu = Some(
                ContextMenu::new(Some(pos), None, entries)
                    .with_slot_and_title(WindowSlot::ContextPopup, "Pick Up"),
            );
            finalize_open_menu(game, ui);
            ui.revision += 1;
        }
    }
}


