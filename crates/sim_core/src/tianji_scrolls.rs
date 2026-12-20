//! V3.7 Rumor-Driven Jianghu Leaderboards (*Tianji Scrolls*), Dynamic Epithets,
//! Thousand-Faces Dual-Identity Masks, Shadow Contracts, NPC Crusade Coalitions & Grand Tournaments.

use crate::components::{Cultivation, DirectPlayerControl, DisplayName, Inventory, ItemKind, Wallet};
use crate::sim::Simulation;
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use crate::world_sim::WorldState;
use bevy_ecs::prelude::{Resource, World};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RankingBoard {
    HeavenRoll,
    ProdigyRoll,
    ScarletBountyRoll,
    DivineRelicsRoll,
}

impl RankingBoard {
    pub const ALL: [Self; 4] = [
        Self::HeavenRoll,
        Self::ProdigyRoll,
        Self::ScarletBountyRoll,
        Self::DivineRelicsRoll,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::HeavenRoll => "Peerless Masters Heaven Roll",
            Self::ProdigyRoll => "Heavenly Pride Prodigy Roll (Tianjiao Bang)",
            Self::ScarletBountyRoll => "Scarlet Most-Wanted Bounty Roll",
            Self::DivineRelicsRoll => "Divine Relics & Heavenly Flames Roll",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RankEntry {
    pub rank: u8,
    pub board: RankingBoard,
    pub name: String,
    pub title_or_relic: String,
    pub faction: String,
    pub realm_or_grade: String,
    pub power_score: i32,
    pub revealed: bool,
    pub is_player: bool,
    pub eliminated: bool,
}

impl RankEntry {
    pub fn display_name(&self) -> &str {
        if self.revealed { &self.name } else { "???" }
    }

    pub fn display_title(&self) -> &str {
        if self.revealed { &self.title_or_relic } else { "??? (Unverified Rumor)" }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TianjiAction {
    BuyTianjiBooklet,
    InspectNoticeBoard,
    ToggleThousandFacesMask,
    ClaimFeatEpithet,
    PlantFalseRumor(u8),
    HireShadowPavilion(u8),
    LaunchCrusadeCoalition,
    ChallengeRankedTianjiao(u8),
    EnterContinentalGrandTournament,
}

#[derive(Debug, Clone, PartialEq, Eq, Resource, Serialize, Deserialize)]
#[serde(default)]
pub struct TianjiState {
    pub entries: Vec<RankEntry>,
    pub player_epithet: Option<String>,
    pub street_fame: i32,
    pub bandits_cower: bool,
    pub merchant_face_discount_pct: i32,
    pub mask_active: bool,
    pub masked_alias: String,
    pub masked_epithet: String,
    pub unmasked_bounty: u32,
    pub masked_bounty: u32,
    pub tournament_champion: Option<String>,
    pub tournaments_won: u16,
    pub active_rumors_planted: u16,
}

impl Default for TianjiState {
    fn default() -> Self {
        let entries = vec![
            // 1. Heaven Roll (Peerless Masters)
            RankEntry {
                rank: 1,
                board: RankingBoard::HeavenRoll,
                name: "Patriarch Xuanming".to_string(),
                title_or_relic: "Nine-Suns Heavenly Sovereign".to_string(),
                faction: "azure_cloud_sect".to_string(),
                realm_or_grade: "Nascent Soul".to_string(),
                power_score: 980,
                revealed: true,
                is_player: false,
                eliminated: false,
            },
            RankEntry {
                rank: 2,
                board: RankingBoard::HeavenRoll,
                name: "Grandmother Yaohe".to_string(),
                title_or_relic: "Immortal Cauldrons Matriarch".to_string(),
                faction: "emerald_market".to_string(),
                realm_or_grade: "Nascent Soul".to_string(),
                power_score: 910,
                revealed: false,
                is_player: false,
                eliminated: false,
            },
            RankEntry {
                rank: 3,
                board: RankingBoard::HeavenRoll,
                name: "Sword Demon Xie Gu".to_string(),
                title_or_relic: "Crimson Cleaver of Ten Thousand Li".to_string(),
                faction: "black_wind_bandits".to_string(),
                realm_or_grade: "Golden Core".to_string(),
                power_score: 840,
                revealed: false,
                is_player: false,
                eliminated: false,
            },
            // 2. Prodigy Roll (Tianjiao Bang)
            RankEntry {
                rank: 1,
                board: RankingBoard::ProdigyRoll,
                name: "Lin Qingyan".to_string(),
                title_or_relic: "Frost-Lotus First Pride".to_string(),
                faction: "azure_cloud_sect".to_string(),
                realm_or_grade: "Golden Core".to_string(),
                power_score: 720,
                revealed: true,
                is_player: false,
                eliminated: false,
            },
            RankEntry {
                rank: 2,
                board: RankingBoard::ProdigyRoll,
                name: "Murong Zhan".to_string(),
                title_or_relic: "Iron-Halberd Prince".to_string(),
                faction: "mortal_imperial_court".to_string(),
                realm_or_grade: "Foundation Establishment".to_string(),
                power_score: 640,
                revealed: false,
                is_player: false,
                eliminated: false,
            },
            RankEntry {
                rank: 3,
                board: RankingBoard::ProdigyRoll,
                name: "Ye Wuying".to_string(),
                title_or_relic: "Shadow-Needle Young Ghost".to_string(),
                faction: "black_wind_bandits".to_string(),
                realm_or_grade: "Foundation Establishment".to_string(),
                power_score: 590,
                revealed: false,
                is_player: false,
                eliminated: false,
            },
            // 3. Scarlet Most-Wanted Bounty Roll
            RankEntry {
                rank: 1,
                board: RankingBoard::ScarletBountyRoll,
                name: "Blood-Abbot Ku".to_string(),
                title_or_relic: "Ten-City Flesh Harvester".to_string(),
                faction: "black_wind_bandits".to_string(),
                realm_or_grade: "Golden Core".to_string(),
                power_score: 780,
                revealed: false,
                is_player: false,
                eliminated: false,
            },
            RankEntry {
                rank: 2,
                board: RankingBoard::ScarletBountyRoll,
                name: "Madam Red-Thread".to_string(),
                title_or_relic: "Thousand-Coffin Puppeteer".to_string(),
                faction: "undead".to_string(),
                realm_or_grade: "Foundation Establishment".to_string(),
                power_score: 620,
                revealed: false,
                is_player: false,
                eliminated: false,
            },
            // 4. Divine Relics & Heavenly Flames Roll
            RankEntry {
                rank: 1,
                board: RankingBoard::DivineRelicsRoll,
                name: "Nine-Nether Cyan Lotus Flame".to_string(),
                title_or_relic: "Held inside Sundered Star-Ruin Vault".to_string(),
                faction: "beasts".to_string(),
                realm_or_grade: "Immortal Grade".to_string(),
                power_score: 990,
                revealed: false,
                is_player: false,
                eliminated: false,
            },
            RankEntry {
                rank: 2,
                board: RankingBoard::DivineRelicsRoll,
                name: "Azure Sky-Cleaving Ancient Sword".to_string(),
                title_or_relic: "Born at Patriarch Xuanming's Summit".to_string(),
                faction: "azure_cloud_sect".to_string(),
                realm_or_grade: "Earth Grade".to_string(),
                power_score: 860,
                revealed: false,
                is_player: false,
                eliminated: false,
            },
        ];

        Self {
            entries,
            player_epithet: None,
            street_fame: 0,
            bandits_cower: false,
            merchant_face_discount_pct: 0,
            mask_active: false,
            masked_alias: "Night-Crow Guest".to_string(),
            masked_epithet: "No-Face Wraith".to_string(),
            unmasked_bounty: 0,
            masked_bounty: 0,
            tournament_champion: None,
            tournaments_won: 0,
            active_rumors_planted: 0,
        }
    }
}

impl TianjiState {
    pub fn active_identity(&self, true_name: &str) -> String {
        if self.mask_active {
            self.masked_alias.clone()
        } else {
            true_name.to_string()
        }
    }

    pub fn active_bounty(&self) -> u32 {
        if self.mask_active { self.masked_bounty } else { self.unmasked_bounty }
    }

    pub fn hidden_count(&self) -> usize {
        self.entries.iter().filter(|e| !e.revealed).count()
    }

    pub fn board_entries(&self, board: RankingBoard) -> Vec<&RankEntry> {
        let mut list: Vec<&RankEntry> = self.entries.iter().filter(|e| e.board == board).collect();
        list.sort_by_key(|e| (!e.is_player && e.eliminated, -e.power_score));
        list
    }
}

/// Uncover up to `count` hidden `???` entries deterministically across boards.
pub fn uncover_batch(world: &mut World, count: usize) -> usize {
    let Some(mut tj) = world.get_resource_mut::<TianjiState>() else { return 0 };
    let mut uncovered = 0usize;
    for e in &mut tj.entries {
        if uncovered >= count {
            break;
        }
        if !e.revealed {
            e.revealed = true;
            uncovered += 1;
        }
    }
    uncovered
}

/// Witnessed feats grant Street Fame, dynamic Epithets, bandit deterrence, and merchant face discounts.
pub fn on_witnessed_feat(world: &mut World, fame_gain: i32, demonic_notoriety: bool) {
    let (player_name, realm_name, karma) = {
        let Some(p) = world.iter_entities().find(|e| e.contains::<DirectPlayerControl>()) else {
            return;
        };
        let pn = p.get::<DisplayName>().map_or_else(|| "Wanderer".to_string(), |n| n.0.clone());
        let rn = p.get::<Cultivation>().map_or_else(|| "mortal".to_string(), |c| c.realm.clone());
        let km = p.get::<Cultivation>().map_or(0, |c| c.karma);
        (pn, rn, km)
    };
    let Some(mut tj) = world.get_resource_mut::<TianjiState>() else { return };
    tj.street_fame += fame_gain.max(1);
    if demonic_notoriety || karma <= -25 {
        if tj.mask_active {
            tj.masked_bounty += 60;
        } else {
            tj.unmasked_bounty += 60;
        }
    }
    if tj.street_fame >= 15 && tj.player_epithet.is_none() {
        tj.player_epithet = Some(if karma <= -20 {
            "Crimson-Sleeved Shadow Blade".to_string()
        } else {
            "Jade-Sword Rising Star".to_string()
        });
    } else if tj.street_fame >= 45 {
        tj.player_epithet = Some(if karma <= -30 {
            "Abyssal Calamity Fiend".to_string()
        } else {
            "Heaven-Cleaving Young Sovereign".to_string()
        });
    }
    if tj.street_fame >= 25 {
        tj.bandits_cower = true;
        tj.merchant_face_discount_pct = (tj.street_fame / 10).min(18);
    }

    let alias = tj.active_identity(&player_name);
    let score = 450 + tj.street_fame * 5;
    let epithet = tj.player_epithet.clone().unwrap_or_else(|| "Rising Blade".to_string());
    let board = if tj.active_bounty() >= 60 {
        RankingBoard::ScarletBountyRoll
    } else {
        RankingBoard::ProdigyRoll
    };
    if let Some(existing) = tj.entries.iter_mut().find(|e| e.is_player && e.board == board && e.name == alias) {
        existing.power_score = existing.power_score.max(score);
        existing.title_or_relic = epithet;
    } else {
        let next_rank = (tj.entries.iter().filter(|e| e.board == board).count() + 1) as u8;
        tj.entries.push(RankEntry {
            rank: next_rank,
            board,
            name: alias,
            title_or_relic: epithet,
            faction: "jianghu".to_string(),
            realm_or_grade: realm_name,
            power_score: score,
            revealed: true,
            is_player: true,
            eliminated: false,
        });
    }
}

/// Deterministic daily Tianji world-rumor & Crusade progression (zero RNG consumption).
pub fn on_day_tick(world: &mut World, day: u32) {
    let mut note: Option<String> = None;
    {
        let Some(mut tj) = world.get_resource_mut::<TianjiState>() else { return };
        if day > 0 && day.is_multiple_of(30) {
            note = Some(format!(
                "Season's Tianji Pavilion Booklet published ({} mysteries remain on the 4 rolls).",
                tj.hidden_count()
            ));
        } else if day > 0 && day.is_multiple_of(12) {
            // Autonomous off-screen Prodigy clash.
            if let Some(p1) = tj.entries.iter_mut().find(|e| e.board == RankingBoard::ProdigyRoll && !e.is_player && !e.eliminated) {
                p1.power_score += 8;
                note = Some(format!(
                    "Tianjiao Bang update: {} defeated a challenger and climbed to {} power!",
                    p1.display_name(),
                    p1.power_score
                ));
            }
        }
    }
    if let Some(msg) = note
        && let Some(mut ws) = world.get_resource_mut::<WorldState>()
    {
        ws.push_chronicle(day, "Tianji", msg);
    }
}

fn has_mask_access(world: &World, actor: bevy_ecs::prelude::Entity) -> bool {
    if let Some(inv) = world.get::<Inventory>(actor) {
        let has_item = inv.items.iter().any(|it| {
            world
                .get::<ItemKind>(*it)
                .is_some_and(|k| matches!(k.0.as_str(), "thousand_faces_mask" | "porcelain_fox_mask"))
        });
        if has_item {
            return true;
        }
    }
    crate::species::is_socially_disguised(world, actor)
}

impl Simulation {
    pub fn tianji(&self) -> &TianjiState {
        self.world().resource::<TianjiState>()
    }

    pub fn tianji_action(&mut self, act: TianjiAction) -> Result<String, String> {
        self.tianji_action_inner(act, true)
    }

    pub(crate) fn tianji_action_inner(&mut self, act: TianjiAction, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32 + 1;
        let player_name = self
            .world()
            .get::<DisplayName>(player)
            .map_or_else(|| "Wanderer".to_string(), |n| n.0.clone());

        let msg = match act {
            TianjiAction::BuyTianjiBooklet => {
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.pay_copper_value(12));
                if !paid {
                    return Err("Need 12 copper to purchase this season's Tianji Pavilion Booklet.".to_string());
                }
                let rev = uncover_batch(self.world_mut(), 4);
                let left = self.tianji().hidden_count();
                format!("Purchased gilded Tianji Booklet (-12c): uncovered {rev} hidden entries ({left} mysteries remain).")
            }
            TianjiAction::InspectNoticeBoard => {
                let rev = uncover_batch(self.world_mut(), 2);
                let bounty = self.tianji().active_bounty();
                format!("Inspected Scarlet Bounty notice boards: revealed {rev} entries (active bounty {bounty}c).")
            }
            TianjiAction::ToggleThousandFacesMask => {
                let turning_on = !self.tianji().mask_active;
                if turning_on && !has_mask_access(self.world(), player) {
                    // Allow wearing innate spiritual veil if equipped/owned; otherwise require mask.
                    let has_mask_in_world = self
                        .world()
                        .get::<crate::components::Body>(player)
                        .is_some_and(|b| {
                            b.equipped().any(|it| {
                                self.world()
                                    .get::<ItemKind>(it)
                                    .is_some_and(|k| matches!(k.0.as_str(), "thousand_faces_mask" | "porcelain_fox_mask"))
                            })
                        });
                    if !has_mask_in_world {
                        return Err("Acquire a Thousand-Faces Mask (or Porcelain Fox Mask) first to split your Jianghu identity!".to_string());
                    }
                }
                let mut tj = self.world_mut().resource_mut::<TianjiState>();
                tj.mask_active = turning_on;
                if turning_on {
                    format!(
                        "Fitted your Thousand-Faces Mask -> operating cleanly as [{} · \"{}\"] (Masked Bounty {}c; True Bounty {}c stays clean).",
                        tj.masked_alias, tj.masked_epithet, tj.masked_bounty, tj.unmasked_bounty
                    )
                } else {
                    format!(
                        "Removed Thousand-Faces Mask -> walking openly as [{player_name}] (True Bounty {}c).",
                        tj.unmasked_bounty
                    )
                }
            }
            TianjiAction::ClaimFeatEpithet => {
                on_witnessed_feat(self.world_mut(), 18, false);
                let ep = self
                    .world()
                    .resource::<TianjiState>()
                    .player_epithet
                    .clone()
                    .unwrap_or_else(|| "Rising Wanderer".to_string());
                let fame = self.tianji().street_fame;
                let disc = self.tianji().merchant_face_discount_pct;
                format!("Street reputation spreads! Epithet [{ep}] proclaimed (Fame {fame}, {disc}% merchant face discount).")
            }
            TianjiAction::PlantFalseRumor(target_idx) => {
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.pay_copper_value(20));
                if !paid {
                    return Err("Need 20c to bribe Tianji brokers to spread a false relic rumor.".to_string());
                }
                let target_name = {
                    let mut tj = self.world_mut().resource_mut::<TianjiState>();
                    let idx = (target_idx as usize) % tj.entries.len().max(1);
                    tj.entries[idx].revealed = true;
                    tj.entries[idx].power_score = (tj.entries[idx].power_score - 35).max(100);
                    tj.active_rumors_planted += 1;
                    tj.entries[idx].name.clone()
                };
                let chronicle = format!(
                    "Tianji rumor sparks an autonomous NPC Nemesis Crusade against [{target_name}] over a rumored Divine Flame!"
                );
                self.world_mut()
                    .resource_mut::<WorldState>()
                    .push_chronicle(day, "Rumors", chronicle.clone());
                format!("Planted false relic rumor pinning [{target_name}] (-20c) — rival NPC factions mobilize against them!")
            }
            TianjiAction::HireShadowPavilion(target_idx) => {
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| w.pay_copper_value(35));
                if !paid {
                    return Err("Shadow Pavilion assassin contract requires 35 copper.".to_string());
                }
                let (tname, killed) = {
                    let mut tj = self.world_mut().resource_mut::<TianjiState>();
                    let idx = (target_idx as usize) % tj.entries.len().max(1);
                    if tj.entries[idx].is_player {
                        return Err("Shadow Pavilion refuses suicide contracts against your own active persona.".to_string());
                    }
                    tj.entries[idx].revealed = true;
                    tj.entries[idx].power_score = (tj.entries[idx].power_score - 120).max(0);
                    if tj.entries[idx].power_score <= 500 {
                        tj.entries[idx].eliminated = true;
                    }
                    (tj.entries[idx].name.clone(), tj.entries[idx].eliminated)
                };
                let note = if killed {
                    format!("Shadow Pavilion silenced [{tname}] in an unmarked alley!")
                } else {
                    format!("Shadow Pavilion ambushed and gravely wounded [{tname}] (-120 ranking power)!")
                };
                self.world_mut()
                    .resource_mut::<WorldState>()
                    .push_chronicle(day, "Assassination", note.clone());
                note
            }
            TianjiAction::LaunchCrusadeCoalition => {
                let victim = {
                    let mut tj = self.world_mut().resource_mut::<TianjiState>();
                    let target_idx = tj
                        .entries
                        .iter()
                        .position(|e| e.board == RankingBoard::ScarletBountyRoll && !e.is_player && !e.eliminated)
                        .unwrap_or(0);
                    tj.entries[target_idx].revealed = true;
                    tj.entries[target_idx].eliminated = true;
                    tj.entries[target_idx].power_score = 0;
                    tj.street_fame += 15;
                    tj.entries[target_idx].name.clone()
                };
                let note = format!(
                    "Multi-Sect Righteous Crusade Coalition besieged Scarlet Bounty fiend [{victim}]!"
                );
                self.world_mut()
                    .resource_mut::<WorldState>()
                    .push_chronicle(day, "Coalition", note.clone());
                format!("{note} (+15 Street Fame)")
            }
            TianjiAction::ChallengeRankedTianjiao(idx) => {
                let tname = {
                    let mut tj = self.world_mut().resource_mut::<TianjiState>();
                    let list: Vec<usize> = tj
                        .entries
                        .iter()
                        .enumerate()
                        .filter(|(_, e)| e.board == RankingBoard::ProdigyRoll && !e.is_player && !e.eliminated)
                        .map(|(i, _)| i)
                        .collect();
                    let Some(&slot) = list.get((idx as usize) % list.len().max(1)) else {
                        return Err("No active Tianjiao rivals left to challenge!".to_string());
                    };
                    tj.entries[slot].revealed = true;
                    tj.entries[slot].power_score = (tj.entries[slot].power_score - 60).max(200);
                    tj.entries[slot].name.clone()
                };
                on_witnessed_feat(self.world_mut(), 22, false);
                format!("Best-of-three Tianjiao spar against ranked prodigy [{tname}] won (+22 Street Fame)!")
            }
            TianjiAction::EnterContinentalGrandTournament => {
                let realm_ord = self
                    .world()
                    .get::<Cultivation>(player)
                    .and_then(|c| self.content().realms.get(&c.realm))
                    .map_or(0, |r| r.order);
                let fame_bonus = self.tianji().street_fame / 5;
                if realm_ord == 0 && fame_bonus < 3 {
                    return Err("Reach Qi Condensation+ (or build 15+ Street Fame) to qualify for the Continental Heavenly Pride Grand Tournament!".to_string());
                }
                let champion_alias = self.tianji().active_identity(&player_name);
                on_witnessed_feat(self.world_mut(), 35, false);
                {
                    let mut tj = self.world_mut().resource_mut::<TianjiState>();
                    tj.player_epithet = Some("First Pride Under Heaven".to_string());
                    tj.tournament_champion = Some(champion_alias.clone());
                    tj.tournaments_won += 1;
                    for e in &mut tj.entries {
                        if e.is_player && e.board == RankingBoard::ProdigyRoll {
                            e.power_score = 995;
                            e.rank = 1;
                            e.title_or_relic = "First Pride Under Heaven".to_string();
                        }
                    }
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.low_stones += 5;
                    w.copper += 80;
                }
                let note = format!(
                    "{champion_alias} swept the Continental Heavenly Pride Grand Tournament and claimed #1 Tianjiao!"
                );
                self.world_mut()
                    .resource_mut::<WorldState>()
                    .push_chronicle(day, "Grand Tournament", note.clone());
                format!("{note} (+5 Spirit Stones, +80c, Epithet [First Pride Under Heaven])!")
            }
        };

        if record {
            self.push_replay(crate::save::ReplayCommand::TianjiAction(act));
        }
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_TIANJI_MASK_OR_RUMOR);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
