//! V3.7 Rumor-Driven Jianghu Leaderboards (*Tianji Scrolls*), Dynamic Epithets,
//! Thousand-Faces Dual-Identity Masks, Shadow Contracts, NPC Crusade Coalitions & Grand Tournaments.

use crate::components::{
    CreatureKind, Cultivation, Dead, DirectPlayerControl, DisplayName, Home, HostileAi, Inventory,
    ItemKind, NeutralAi, Wallet,
};
use crate::grid::GridPos;
use crate::sim::Simulation;
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use crate::world_sim::WorldState;
use bevy_ecs::prelude::{Component, Entity, Resource, World};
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
    ReadCarriedJadeBooklet,
    /// `0` picks deterministically from `FRESH_ALIAS_POOL`; `1..=8` selects a specific alias slot.
    EraseCompromisedAlias(u8),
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
    #[serde(default)]
    pub forged_rank_heat: bool,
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
            forged_rank_heat: false,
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
    disguise_tier_for(world, actor) != DisguiseTier::None
}

/// Three earned disguise tiers (Silk Veil -> Porcelain Fox Mask -> Thousand Faces Mask).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DisguiseTier {
    None,
    Veil,
    FoxMask,
    ThousandFaces,
}

impl DisguiseTier {
    pub const fn as_key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Veil => "veil",
            Self::FoxMask => "fox_mask",
            Self::ThousandFaces => "thousand_faces",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::None => "No Disguise Owned",
            Self::Veil => "Tier 1: Silk Veil",
            Self::FoxMask => "Tier 2: Porcelain Fox Mask",
            Self::ThousandFaces => "Tier 3: Thousand Faces Mask",
        }
    }
}

pub fn disguise_tier_for(world: &World, actor: bevy_ecs::prelude::Entity) -> DisguiseTier {
    let mut best = DisguiseTier::None;
    let check_item = |it: bevy_ecs::prelude::Entity, cur: &mut DisguiseTier| {
        if world.get::<crate::components::ItemInstance>(it).is_some_and(|i| i.cracked) {
            return;
        }
        let Some(k) = world.get::<ItemKind>(it) else { return };
        let t = match k.0.as_str() {
            "thousand_faces_mask" => DisguiseTier::ThousandFaces,
            "porcelain_fox_mask" => DisguiseTier::FoxMask,
            "silk_face_veil" | "veil_cloak_talisman" => DisguiseTier::Veil,
            _ => DisguiseTier::None,
        };
        if t > *cur {
            *cur = t;
        }
    };
    if let Some(inv) = world.get::<Inventory>(actor) {
        for &it in &inv.items {
            check_item(it, &mut best);
        }
    }
    if let Some(body) = world.get::<crate::components::Body>(actor) {
        for it in body.equipped() {
            check_item(it, &mut best);
        }
    }
    if best == DisguiseTier::None
        && world
            .get::<crate::species::NonHumanState>(actor)
            .is_some_and(|st| st.species != crate::species::PlayableSpecies::Human && st.disguise_turns > 0)
    {
        best = DisguiseTier::Veil;
    }
    best
}

/// Crack a Tier 2 Porcelain Fox Mask when the wearer takes a heavy hit (`>= 25%` Max HP).
pub fn on_wearer_heavy_hit(world: &mut World, victim: bevy_ecs::prelude::Entity, dmg: i32, max_hp: i32) {
    if world.get::<DirectPlayerControl>(victim).is_none() || max_hp <= 0 || dmg * 4 < max_hp {
        return;
    }
    if !world.get_resource::<TianjiState>().is_some_and(|t| t.mask_active) {
        return;
    }
    if disguise_tier_for(world, victim) == DisguiseTier::FoxMask {
        let mut mask_ent = world.get::<Inventory>(victim).and_then(|inv| {
            inv.items.iter().copied().find(|&it| {
                world.get::<ItemKind>(it).is_some_and(|k| k.0 == "porcelain_fox_mask")
                    && !world.get::<crate::components::ItemInstance>(it).is_some_and(|i| i.cracked)
            })
        });
        if mask_ent.is_none() {
            mask_ent = world.get::<crate::components::Body>(victim).and_then(|body| {
                body.equipped().find(|&it| {
                    world.get::<ItemKind>(it).is_some_and(|k| k.0 == "porcelain_fox_mask")
                        && !world.get::<crate::components::ItemInstance>(it).is_some_and(|i| i.cracked)
                })
            });
        }
        if let Some(me) = mask_ent
            && let Some(mut inst) = world.get_mut::<crate::components::ItemInstance>(me)
        {
            inst.cracked = true;
        }
        world.resource_mut::<TianjiState>().mask_active = false;
        push_log(world, "Your Porcelain Fox Mask cracks under pressure, exposing your true face!");
    }
}

/// Decrypt 6 hidden Tianji Roll entries when unrolling a physical `tianji_jade_scroll` (`E4`).
pub fn decrypt_with_jade_booklet(world: &mut World) -> usize {
    uncover_batch(world, 6)
}

const FRESH_ALIAS_POOL: [&str; 8] = [
    "Bamboo-Rain Phantom",
    "Grey-Cloak Scholar",
    "Pale-Lantern Fox",
    "Silent-Reed Blade",
    "Frost-Ink Guest",
    "Broken-Bell Shadow",
    "Night-Ferry Monk",
    "Red-Tassel Stranger",
];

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
                let tier = disguise_tier_for(self.world(), player);
                if turning_on && !has_mask_access(self.world(), player) {
                    return Err("You do not own a disguise yet. Weave a Silk Veil, acquire a Porcelain Fox Mask at the Ghost Market, or craft the Thousand Faces Mask.".to_string());
                }
                let mut tj = self.world_mut().resource_mut::<TianjiState>();
                tj.mask_active = turning_on;
                if turning_on {
                    format!(
                        "Fitted {} and shifted to alias {} (Masked Bounty {}c; True Bounty {}c).",
                        tier.label(), tj.masked_alias, tj.masked_bounty, tj.unmasked_bounty
                    )
                } else {
                    format!(
                        "Removed disguise and returned openly as {player_name} (True Bounty {}c).",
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
                format!("Planted false relic rumor pinning [{target_name}] (-20c), rival NPC factions mobilize against them!")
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
                let mask_on = self.tianji().mask_active;
                on_witnessed_feat(self.world_mut(), 22, false);
                crate::titles_epithets::clear_sticky_epithet_locks(self.world_mut(), mask_on);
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
                let mask_on = self.tianji().mask_active;
                on_witnessed_feat(self.world_mut(), 35, false);
                crate::titles_epithets::clear_sticky_epithet_locks(self.world_mut(), mask_on);
                crate::titles_epithets::award_player_epithet(
                    self.world_mut(),
                    "first_pride_under_heaven",
                );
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
            TianjiAction::ReadCarriedJadeBooklet => {
                let booklet_ent = self
                    .world()
                    .get::<Inventory>(player)
                    .and_then(|inv| {
                        inv.items.iter().copied().find(|&it| {
                            self.world()
                                .get::<ItemKind>(it)
                                .is_some_and(|k| k.0 == "tianji_jade_scroll")
                        })
                    })
                    .ok_or("No Tianji Jade Booklet carried in your pack.")?;
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                    inv.items.retain(|&x| x != booklet_ent);
                }
                if self.world().get_entity(booklet_ent).is_ok() {
                    self.world_mut().despawn(booklet_ent);
                }
                let rev = decrypt_with_jade_booklet(self.world_mut());
                let left = self.tianji().hidden_count();
                format!("Unrolled physical Tianji Jade Booklet: decrypted {rev} hidden roll entries ({left} mysteries remain).")
            }
            TianjiAction::EraseCompromisedAlias(alias_idx) => {
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(player)
                    .is_some_and(|mut w| {
                        if w.total_copper_value() >= 60 {
                            w.pay_copper_value(60)
                        } else if w.low_stones >= 2 {
                            w.low_stones -= 2;
                            true
                        } else {
                            false
                        }
                    });
                if !paid {
                    return Err("Shadow Broker alias erasure requires 60c or 2 Low Spirit Stones.".to_string());
                }
                let old_alias = self.tianji().masked_alias.clone();
                let seed = self.seed() ^ (day as u64).wrapping_mul(0x9E37_79B9) ^ (old_alias.len() as u64);
                let fresh = if alias_idx > 0 {
                    FRESH_ALIAS_POOL[((alias_idx - 1) as usize) % FRESH_ALIAS_POOL.len()].to_string()
                } else {
                    FRESH_ALIAS_POOL[(crate::rng::splitmix64(seed) as usize) % FRESH_ALIAS_POOL.len()].to_string()
                };
                {
                    let mut tj = self.world_mut().resource_mut::<TianjiState>();
                    tj.masked_alias = fresh.clone();
                    tj.masked_bounty = 0;
                    tj.masked_epithet = "Unmarked Shadow".to_string();
                }
                // Clear masked heat across settlement ledgers & unlock masked sticky nicknames.
                if let Some(mut cj) = self.world_mut().get_resource_mut::<crate::crime_justice::CrimeJusticeState>() {
                    for ledger in cj.ledgers.values_mut() {
                        ledger.masked_heat_copper = 0;
                    }
                }
                crate::titles_epithets::clear_sticky_epithet_locks(self.world_mut(), true);
                format!("Shadow Broker burned compromised alias [{old_alias}], wanted heat wiped to 0c! Fresh alias: [{fresh}].")
            }
        };

        if record {
            self.push_replay(crate::save::ReplayCommand::TianjiAction(act));
        }
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_TIANJI_MASK_OR_RUMOR);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// 3-state `96×96` portrait for a Tianji Roll entry (`KnownFace`, `MaskedFigure`, or `UnknownSilhouette`).
    pub fn tianji_entry_portrait_rgba(&self, board: RankingBoard, rank: u8) -> Vec<u8> {
        let Some(style) = self.content().portrait_style.as_ref() else {
            return Vec::new();
        };
        let entry = self
            .tianji()
            .entries
            .iter()
            .find(|e| e.board == board && e.rank == rank);
        let Some(entry) = entry else {
            return Vec::new();
        };
        if entry.is_player {
            let (true_img, masked_img) = self.player_dual_identity_portraits();
            let chosen = if self.tianji().mask_active { masked_img } else { true_img };
            return chosen.map(|img| img.to_rgba(&style.palette)).unwrap_or_default();
        }
        let hash = entry.name.bytes().fold(0u64, |acc, b| acc.wrapping_mul(131).wrapping_add(b as u64));
        let mut rng = crate::rng::SimRng::derive(
            self.seed() ^ hash ^ ((board as u64) << 12) ^ (rank as u64),
            crate::rng::streams::PERSONA,
        );
        let sex = if rng.chance(50) { crate::components::Sex::Male } else { crate::components::Sex::Female };
        let age = if board == RankingBoard::HeavenRoll { 55 } else { 24 };
        let Some(mut portrait) = crate::portrait::generate(self.content(), crate::components::Persona { sex, age }, &mut rng) else {
            return Vec::new();
        };
        if board == RankingBoard::ScarletBountyRoll && entry.revealed {
            let m_id = if self.content().portrait_parts.contains_key("mask_iron_demon") {
                "mask_iron_demon"
            } else {
                "mask_silk_veil"
            };
            if let Some(pos) = portrait.parts.iter().position(|pid| {
                self.content().portrait_parts.get(pid).is_some_and(|d| d.slot == crate::content::PortraitSlot::FaceMask)
            }) {
                portrait.parts[pos] = m_id.to_string();
            } else {
                portrait.parts.push(m_id.to_string());
            }
        }
        let Some(base) = crate::portrait::compose(self.content(), &portrait, Some(crate::components::Persona { sex, age }), &[]) else {
            return Vec::new();
        };
        let final_img = if !entry.revealed {
            crate::portrait::to_unknown_silhouette(self.content(), &base)
        } else {
            base
        };
        final_img.to_rgba(&style.palette)
    }

    /// Dual `96×96` portrait images for the protagonist's True Face & Masked Alias desk.
    pub fn player_dual_identity_portraits(&self) -> (Option<crate::portrait::PortraitImage>, Option<crate::portrait::PortraitImage>) {
        let Some(player) = self.world().iter_entities().find_map(|er| {
            er.contains::<DirectPlayerControl>().then_some(er.id())
        }) else {
            return (None, None);
        };
        let Some(portrait) = self.world().get::<crate::components::Portrait>(player).cloned() else {
            return (None, None);
        };
        let persona = self.world().get::<crate::components::Persona>(player).copied();
        let muts = self
            .world()
            .get::<crate::components::Mutations>(player)
            .map(|m| m.0.clone())
            .unwrap_or_default();
        let true_img = crate::portrait::compose(self.content(), &portrait, persona, &muts);
        let mut masked_portrait = portrait;
        let m_id = if self.content().portrait_parts.contains_key("mask_porcelain_fox") {
            "mask_porcelain_fox"
        } else if self.content().portrait_parts.contains_key("mask_iron_demon") {
            "mask_iron_demon"
        } else {
            "mask_silk_veil"
        };
        if let Some(pos) = masked_portrait.parts.iter().position(|pid| {
            self.content().portrait_parts.get(pid).is_some_and(|d| d.slot == crate::content::PortraitSlot::FaceMask)
        }) {
            masked_portrait.parts[pos] = m_id.to_string();
        } else {
            masked_portrait.parts.push(m_id.to_string());
        }
        let masked_img = crate::portrait::compose(self.content(), &masked_portrait, persona, &muts);
        (true_img, masked_img)
    }

    /// Bribe Tianji scribes (50c) to forge yourself onto #1 Prodigy Roll (-18% face discounts, heat risk).
    pub fn forge_tianji_prodigy_rank(&mut self) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let paid = self
            .world_mut()
            .get_mut::<Wallet>(player)
            .is_some_and(|mut w| w.pay_copper_value(50));
        if !paid {
            return Err("Need 50c to bribe Tianji scribes to forge your Prodigy Scroll ranking.".to_string());
        }
        let pname = self
            .world()
            .get::<DisplayName>(player)
            .map_or_else(|| "Wanderer".to_string(), |n| n.0.clone());
        let realm_name = self
            .world()
            .get::<Cultivation>(player)
            .and_then(|c| self.content().realms.get(&c.realm))
            .map_or_else(|| "Qi Condensation".to_string(), |r| r.name.clone());
        let mut tj = self.world_mut().resource_mut::<TianjiState>();
        let alias = tj.active_identity(&pname);
        tj.merchant_face_discount_pct = 18;
        tj.street_fame += 15;
        tj.forged_rank_heat = true;
        tj.entries.retain(|e| !(e.is_player && e.board == RankingBoard::ProdigyRoll));
        for e in tj.entries.iter_mut().filter(|e| e.board == RankingBoard::ProdigyRoll) {
            e.rank = e.rank.saturating_add(1);
        }
        tj.entries.push(RankEntry {
            rank: 1,
            board: RankingBoard::ProdigyRoll,
            name: alias.clone(),
            title_or_relic: "Self-Appointed #1 Prodigy".to_string(),
            faction: "jianghu".to_string(),
            realm_or_grade: realm_name,
            power_score: 999,
            revealed: true,
            is_player: true,
            eliminated: false,
        });
        tj.entries.sort_by_key(|e| (e.board, e.rank));
        let msg = format!("Bribed Tianji scribes (50c)! [{alias}] now gleams as forged #1 Prodigy (-18% face discounts, +15 fame)!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Wear the Thousand-Faces Mask to impersonate a Nemesis: skim their stipend or spark a civil war.
    pub fn impersonate_nemesis_with_mask(&mut self, nemesis_id: u64, spark_civil_war: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let has_mask = self.world().resource::<TianjiState>().mask_active
            || self.world().get::<Inventory>(player).is_some_and(|inv| {
                inv.items.iter().any(|&e| {
                    self.world()
                        .get::<ItemKind>(e)
                        .is_some_and(|k| k.0 == "thousand_faces_mask")
                })
            });
        if !has_mask {
            return Err("Activate or carry a Thousand-Faces Mask to impersonate a Nemesis.".to_string());
        }
        let target_info = {
            let nb = self.world().resource::<crate::nemesis::NemesisBoard>();
            let rec = if nemesis_id == 0 {
                nb.records.iter().find(|r| r.is_active())
            } else {
                nb.records.iter().find(|r| r.id == nemesis_id && r.is_active())
            };
            let Some(r) = rec else {
                return Err("No active Nemesis available to impersonate.".to_string());
            };
            (r.id, r.name.clone(), r.rank, r.faction.clone(), r.blood_brother)
        };
        let (aid, aname, arank, afac, bb_opt) = target_info;
        if !spark_civil_war {
            let stipend = 65 + arank as u64 * 20;
            if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                w.receive_copper_value(stipend);
            }
            if let Some(rec) = self.world_mut().resource_mut::<crate::nemesis::NemesisBoard>().get_mut(aid) {
                rec.grudge = (rec.grudge + 15).min(100);
                rec.knows_player = true;
            }
            let msg = format!("Wearing {aname}'s face, you stroll into their treasury and skim +{stipend}c stipend!");
            push_log(self.world_mut(), msg.clone());
            Ok(msg)
        } else {
            let victim_opt = {
                let nb = self.world().resource::<crate::nemesis::NemesisBoard>();
                bb_opt
                    .and_then(|bid| nb.records.iter().find(|r| r.id == bid && r.is_active()).map(|r| (r.id, r.name.clone())))
                    .or_else(|| {
                        nb.records
                            .iter()
                            .find(|r| r.id != aid && r.is_active() && r.faction == afac)
                            .map(|r| (r.id, r.name.clone()))
                    })
                    .or_else(|| {
                        nb.records
                            .iter()
                            .find(|r| r.id != aid && r.is_active())
                            .map(|r| (r.id, r.name.clone()))
                    })
            };
            let Some((vid, vname)) = victim_opt else {
                return Err("Need a second active Nemesis to spark a civil war.".to_string());
            };
            {
                let mut nb = self.world_mut().resource_mut::<crate::nemesis::NemesisBoard>();
                if let Some(a) = nb.get_mut(aid) {
                    a.blood_brother = None;
                    a.grudge = (a.grudge + 25).min(100);
                }
                if let Some(v) = nb.get_mut(vid) {
                    v.blood_brother = None;
                    v.grudge = (v.grudge + 25).min(100);
                    v.level = v.level.saturating_sub(1).max(1);
                }
            }
            let day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32 + 1;
            let msg = format!("Disguised as {aname}, you insulted {vname} in public, sparking a Nemesis civil war!");
            self.world_mut()
                .resource_mut::<WorldState>()
                .push_chronicle(day, "Impostor War", msg.clone());
            push_log(self.world_mut(), msg.clone());
            Ok(msg)
        }
    }
}

/// Marker ensuring a bandit only reacts to your intimidating Tianji fame once.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoweredBandit;

/// Every 5 ticks when `bandits_cower` is active, nearby weaker hostile bandits either surrender tribute or mock your epithet.
pub fn tick_bandit_cower(world: &mut World) {
    let tick = world.get_resource::<GameTime>().map_or(0, |t| t.ticks);
    if tick == 0 || !tick.is_multiple_of(5) {
        return;
    }
    let cower_on = world
        .get_resource::<TianjiState>()
        .is_some_and(|tj| tj.bandits_cower);
    if !cower_on {
        return;
    }
    let Some((player, ppos, p_ord)) = world.iter_entities().find_map(|er| {
        if !er.contains::<DirectPlayerControl>() || er.contains::<Dead>() {
            return None;
        }
        let pos = er.get::<GridPos>().copied()?;
        let ord = er
            .get::<Cultivation>()
            .and_then(|c| world.resource::<crate::content::ContentRegistry>().realms.get(&c.realm))
            .map_or(0, |r| r.order);
        Some((er.id(), pos, ord))
    }) else {
        return;
    };
    let epi_op = crate::titles_epithets::active_epithet_modifiers(world, player).opinion_delta;
    let reg = world.resource::<crate::content::ContentRegistry>();
    let targets: Vec<(Entity, GridPos, String)> = world
        .iter_entities()
        .filter_map(|er| {
            let ok = er.id() != player
                && er.contains::<HostileAi>()
                && er.get::<Dead>().is_none()
                && er.get::<CoweredBandit>().is_none()
                && er.get::<CreatureKind>().is_some_and(|ck| {
                    let k = ck.0.as_str();
                    k.contains("bandit") || k.contains("jackal")
                })
                && er
                    .get::<Cultivation>()
                    .and_then(|c| reg.realms.get(&c.realm))
                    .map_or(0, |r| r.order)
                    <= p_ord;
            if !ok {
                return None;
            }
            let gp = *er.get::<GridPos>()?;
            if gp.chebyshev(ppos) > 6 {
                return None;
            }
            Some((
                er.id(),
                gp,
                er.get::<DisplayName>().map_or_else(|| "bandit".to_string(), |n| n.0.clone()),
            ))
        })
        .collect();
    for (be, bpos, bname) in targets {
        if epi_op >= 0 {
            world
                .entity_mut(be)
                .remove::<HostileAi>()
                .insert((NeutralAi, Home(bpos), CoweredBandit));
            if let Some(mut w) = world.get_mut::<Wallet>(player) {
                w.copper += 15;
            }
            push_log(
                world,
                format!("Recognizing your Tianji fame, {bname} drops 15 copper cash and scrambles aside!"),
            );
        } else {
            world.entity_mut(be).insert(CoweredBandit);
            push_log(
                world,
                format!("{bname} scoffs at your notorious epithet and raises their blade anyway!"),
            );
        }
    }
}
