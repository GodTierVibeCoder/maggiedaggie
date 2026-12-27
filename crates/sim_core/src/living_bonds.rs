//! Phase 12 (`v0.5.30`): Living Family, Companions & Lineage Drama.
//! - Proactive camp/town/clan events (dual cultivation, sparring, breakthrough pleas, sworn-sibling favors,
//!   noble marriage alliances, and broken-engagement 3-Year Duel Pacts).
//! - Adult heir 3-path choice (`KeepInParty`, `AssignToSect`, `SendToRoamJianghu`).
//! - Roaming heirs age/advance as live `BackgroundNpc` agents, send claimable `JadeSlipLetter` updates,
//!   and climb onto the Tianji Prodigy Scroll (`RankingBoard::ProdigyRoll`).

use crate::companions::CompanionOrder;
use crate::components::*;
use crate::family::ClanState;
use crate::grid::{Direction, GridPos};
use crate::save::ReplayCommand;
use crate::sect::{ColonistAi, SectJob, SectRank};
use crate::sim::Simulation;
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use crate::tianji_scrolls::{RankEntry, RankingBoard, TianjiState};
use crate::world_sim::{BackgroundNpc, WorldState};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LivingBondEventKind {
    DualCultivationInvite,
    SparringInvite,
    BreakthroughPlea,
    SwornSiblingFavor,
    MarriageAllianceProposal,
    BrokenEngagementDrama,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LivingBondEvent {
    pub id: u64,
    pub day: u32,
    pub kind: LivingBondEventKind,
    pub actor_name: String,
    pub title: String,
    pub summary: String,
    pub choices: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreeYearDuelPact {
    pub rival_name: String,
    pub faction_id: String,
    pub faction_name: String,
    pub due_day: u32,
    pub resolved: bool,
    pub won: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoamingHeirRecord {
    pub npc_id: u64,
    pub name: String,
    pub realm_idx: usize,
    pub age: u32,
    pub departed_day: u32,
    pub tianji_ranked: bool,
    pub ascended_to_heaven: bool,
    pub current_region: String,
    #[serde(default)]
    pub portrait_seed: u64,
    #[serde(default)]
    pub skills: Vec<(String, u16)>,
    #[serde(default)]
    pub equipped_def_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JadeSlipLetter {
    pub id: u64,
    pub day: u32,
    pub sender_name: String,
    pub title: String,
    pub body: String,
    pub gift_copper: u64,
    pub claimed: bool,
    pub is_distress: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeirPath {
    KeepInParty,
    AssignToSect,
    SendToRoamJianghu,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuelMatchBet {
    pub wager: u64,
    pub bet_on_self: bool,
    pub masked: bool,
}

#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LivingBondsState {
    pub next_id: u64,
    pub last_checked_day: u32,
    pub last_heir_tick_day: u32,
    pub pending_events: Vec<LivingBondEvent>,
    pub duel_pacts: Vec<ThreeYearDuelPact>,
    pub roaming_heirs: Vec<RoamingHeirRecord>,
    pub jade_letters: Vec<JadeSlipLetter>,
    #[serde(default)]
    pub active_duel_bet: Option<DuelMatchBet>,
}

const REGIONS: &[&str] = &[
    "Central Jade Plains",
    "Misty Bamboo Sea",
    "Eastern Dragon Sea",
    "Northern Frozen Peaks",
    "Western Salt Desert",
    "Southern Miasma Rainforest",
];

fn make_event(id: u64, day: u32, kind: LivingBondEventKind, actor_name: String) -> LivingBondEvent {
    match kind {
        LivingBondEventKind::DualCultivationInvite => LivingBondEvent {
            id,
            day,
            kind,
            title: "Lantern-Lit Dual Cultivation".to_string(),
            summary: format!("{actor_name} invites you to share qi circulation and compare Dao insights tonight."),
            choices: vec![
                "Accept & Circulate Qi (+Qi, +Progress, +Bond)".to_string(),
                "Offer Quiet Tea Instead (+Willpower)".to_string(),
            ],
            actor_name,
        },
        LivingBondEventKind::SparringInvite => LivingBondEvent {
            id,
            day,
            kind,
            title: "Courtyard Sparring Invitation".to_string(),
            summary: format!("{actor_name} rests a hand on their scabbard and asks for a friendly three-move exchange."),
            choices: vec![
                "Spar Seriously (+Progress, +Swordplay XP)".to_string(),
                "Exchange Theory Only (+Calm, +Bond)".to_string(),
            ],
            actor_name,
        },
        LivingBondEventKind::BreakthroughPlea => LivingBondEvent {
            id,
            day,
            kind,
            title: "Bottleneck Breakthrough Plea".to_string(),
            summary: format!("{actor_name} trembles at a realm bottleneck and asks for 25 copper worth of calming incense or your guard watch."),
            choices: vec![
                "Sponsor Herbs (25c, +Clan Rep, +Bond)".to_string(),
                "Stand Watch Personally (+Willpower, +Bond)".to_string(),
                "Tell Them to Endure Alone".to_string(),
            ],
            actor_name,
        },
        LivingBondEventKind::SwornSiblingFavor => LivingBondEvent {
            id,
            day,
            kind,
            title: "Sworn-Sibling Favor".to_string(),
            summary: format!("{actor_name} sends a hushed request: settle an old tavern debt or lend your name to deter a bully."),
            choices: vec![
                "Back Them Openly (+Karma, +Clan Rep)".to_string(),
                "Send 20c Quietly (+Wealth Balance)".to_string(),
                "Refuse Involvement".to_string(),
            ],
            actor_name,
        },
        LivingBondEventKind::MarriageAllianceProposal => LivingBondEvent {
            id,
            day,
            kind,
            title: "Noble Marriage-Alliance Matchmaker".to_string(),
            summary: format!("A red-sashed matchmaker arrives from {actor_name}'s house bearing a jade dowry (+80c) and alliance treaty."),
            choices: vec![
                "Accept Alliance (+80c Dowry, +Clan Rep)".to_string(),
                "Politely Decline (+Willpower)".to_string(),
            ],
            actor_name,
        },
        LivingBondEventKind::BrokenEngagementDrama => LivingBondEvent {
            id,
            day,
            kind,
            title: "Public Broken-Engagement Humiliation".to_string(),
            summary: format!("{actor_name} arrives with sect retainers to annul an old betrothal before the crowd, tossing down 30c in silver."),
            choices: vec![
                "Accept Silver Quietly (+30c, -Rep)".to_string(),
                "Invoke a Three-Year Duel Pact! (360d)".to_string(),
                "Challenge Right Now (Spawns Rival!)".to_string(),
            ],
            actor_name,
        },
    }
}

/// Daily deterministic driver for proactive camp/town/clan events and roaming adult heirs.
pub fn tick_living_bonds(world: &mut World) {
    let cur_day = (world.resource::<GameTime>().ticks / TICKS_PER_DAY) as u32;
    let (last_day, last_heir_day, pending_len) = {
        let lb = world.resource::<LivingBondsState>();
        (lb.last_checked_day, lb.last_heir_tick_day, lb.pending_events.len())
    };
    if cur_day <= last_day {
        return;
    }
    world.resource_mut::<LivingBondsState>().last_checked_day = cur_day;

    // 1. Every 4 in-game days, generate 1 proactive living-bond event (capped at 3 queued).
    if cur_day >= 4 && cur_day.is_multiple_of(4) && pending_len < 3 {
        let comp_name = world
            .query_filtered::<&DisplayName, (With<Companion>, Without<crate::components::MercenaryTag>, Without<Dead>)>()
            .iter(world)
            .next()
            .map(|d| d.0.clone());
        let (kind, actor) = match (cur_day / 4) % 6 {
            0 => (
                LivingBondEventKind::DualCultivationInvite,
                comp_name.unwrap_or_else(|| "Dao Companion Lin".to_string()),
            ),
            1 => (
                LivingBondEventKind::SparringInvite,
                comp_name.unwrap_or_else(|| "Senior Sister Yue".to_string()),
            ),
            2 => (
                LivingBondEventKind::BreakthroughPlea,
                comp_name.unwrap_or_else(|| "Junior Brother Gu".to_string()),
            ),
            3 => (
                LivingBondEventKind::SwornSiblingFavor,
                comp_name.unwrap_or_else(|| "Sworn Brother Chen".to_string()),
            ),
            4 => (
                LivingBondEventKind::MarriageAllianceProposal,
                "Cloud-Crane Aristocratic House".to_string(),
            ),
            _ => (
                LivingBondEventKind::BrokenEngagementDrama,
                "Azure Cloud Proud Scion".to_string(),
            ),
        };
        let nid = {
            let mut lb = world.resource_mut::<LivingBondsState>();
            lb.next_id = lb.next_id.wrapping_add(1);
            let id = lb.next_id;
            lb.pending_events.push(make_event(id, cur_day, kind, actor));
            id
        };
        let _ = nid;
        push_log(world, "A personal family or companion matter awaits in your Clan Studio (t).");
    }

    // 2. Every 30 days (aligned with world_sim.rs 30d/yr clock), advance roaming adult heirs.
    if cur_day >= last_heir_day.saturating_add(30) {
        world.resource_mut::<LivingBondsState>().last_heir_tick_day = cur_day;
        let updates: Vec<(u64, String, usize, bool, String)> = {
            let mut lb = world.resource_mut::<LivingBondsState>();
            let mut ups = Vec::new();
            let mut new_letters = Vec::new();
            let mut next_id = lb.next_id;
            for h in &mut lb.roaming_heirs {
                h.age += 1;
                if (h.age % 2) == 0 && h.realm_idx < 10 {
                    h.realm_idx += 1;
                }
                let r_idx = (h.npc_id as usize + (cur_day as usize / 30)) % REGIONS.len();
                h.current_region = REGIONS[r_idx].to_string();
                let should_rank = h.realm_idx >= 3 && !h.tianji_ranked;
                if should_rank {
                    h.tianji_ranked = true;
                }
                let is_distress = (cur_day + h.npc_id as u32).is_multiple_of(35);
                let gift = if is_distress { 0 } else { 20 + (h.realm_idx as u64) * 12 };
                next_id = next_id.wrapping_add(1);
                let lid = next_id;
                let (title, body) = if is_distress {
                    (
                        format!("Urgent Slip from {}", h.name),
                        format!("Cornered by rival disciples in {}! Pray for my safe return.", h.current_region),
                    )
                } else {
                    (
                        format!("Jade-Slip Letter from {}", h.name),
                        format!("Tempering cleanly in {} (Age {}, Tier {}). Enclosed {gift}c from a cleared bandit den.", h.current_region, h.age, h.realm_idx),
                    )
                };
                new_letters.push(JadeSlipLetter {
                    id: lid,
                    day: cur_day,
                    sender_name: h.name.clone(),
                    title,
                    body,
                    gift_copper: gift,
                    claimed: gift == 0,
                    is_distress,
                });
                ups.push((h.npc_id, h.name.clone(), h.realm_idx, should_rank, h.current_region.clone()));
            }
            lb.next_id = next_id;
            lb.jade_letters.extend(new_letters);
            if lb.jade_letters.len() > 16 {
                let drop_n = lb.jade_letters.len() - 16;
                lb.jade_letters.drain(0..drop_n);
            }
            ups
        };

        for (nid, hname, realm_idx, should_rank, _reg) in updates {
            if let Some(npc) = world
                .resource_mut::<WorldState>()
                .npcs
                .iter_mut()
                .find(|n| n.id == nid)
            {
                npc.age += 1;
                npc.realm_idx = realm_idx;
            }
            if should_rank {
                let clan_name = world.resource::<ClanState>().name.clone();
                let fac = if clan_name.is_empty() { "Wandering Heir".to_string() } else { clan_name };
                let mut tj = world.resource_mut::<TianjiState>();
                if !tj.entries.iter().any(|e| e.board == RankingBoard::ProdigyRoll && e.name == hname) {
                    let rank = (tj.entries.iter().filter(|e| e.board == RankingBoard::ProdigyRoll).count() + 1).min(10) as u8;
                    tj.entries.push(RankEntry {
                        rank,
                        board: RankingBoard::ProdigyRoll,
                        name: hname.clone(),
                        title_or_relic: "Rising Clan Prodigy".to_string(),
                        faction: fac,
                        realm_or_grade: format!("Tier {realm_idx}"),
                        power_score: 65 + (realm_idx as i32) * 14,
                        revealed: true,
                        is_player: false,
                        eliminated: false,
                    });
                    push_log(world, format!("Your roaming heir {hname} ascends onto the Tianji Prodigy Scroll!"));
                }
            }
        }
    }
}

impl Simulation {
    pub fn living_bonds(&self) -> &LivingBondsState {
        self.world().resource::<LivingBondsState>()
    }

    pub fn push_living_bond_event(&mut self, kind: LivingBondEventKind, actor_name: impl Into<String>) -> u64 {
        let cur_day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32;
        let mut lb = self.world_mut().resource_mut::<LivingBondsState>();
        lb.next_id = lb.next_id.wrapping_add(1);
        let id = lb.next_id;
        lb.pending_events.push(make_event(id, cur_day, kind, actor_name.into()));
        id
    }

    pub fn resolve_living_bond_event(&mut self, event_id: u64, choice: u8) -> Result<String, String> {
        self.resolve_living_bond_event_inner(event_id, choice, true)
    }

    pub(crate) fn resolve_living_bond_event_inner(&mut self, event_id: u64, choice: u8, record: bool) -> Result<String, String> {
        let idx = self
            .living_bonds()
            .pending_events
            .iter()
            .position(|e| e.id == event_id)
            .ok_or("Event no longer pending.")?;
        let ev = self.world_mut().resource_mut::<LivingBondsState>().pending_events.remove(idx);
        let player = self.player().ok_or("No active protagonist.")?;
        let cur_day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32;

        let msg = match (ev.kind, choice) {
            (LivingBondEventKind::DualCultivationInvite, 0) => {
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current = q.max;
                }
                crate::cultivation::add_progress(self.world_mut(), player, 24);
                self.world_mut().resource_mut::<ClanState>().reputation += 4;
                format!("Qi harmonizes through the night with {} (Full Qi, +24 Dao progress, +4 Clan Rep).", ev.actor_name)
            }
            (LivingBondEventKind::DualCultivationInvite, _) => {
                if let Some(mut ps) = self.world_mut().get_mut::<crate::persona_stats::PersonaStats>(player) {
                    ps.willpower = (ps.willpower + 2).min(100);
                }
                format!("You share calm midnight tea with {} (+2 Willpower).", ev.actor_name)
            }
            (LivingBondEventKind::SparringInvite, 0) => {
                crate::cultivation::add_progress(self.world_mut(), player, 18);
                let _ = crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::Swordplay, 16);
                format!("You trade crisp stances with {} (+18 Dao progress, +Swordplay XP).", ev.actor_name)
            }
            (LivingBondEventKind::SparringInvite, _) => {
                let _ = crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::HeartCalm, 10);
                format!("You discuss martial theory peacefully with {} (+Heart Calm XP).", ev.actor_name)
            }
            (LivingBondEventKind::BreakthroughPlea, 0) => {
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper = w.copper.saturating_sub(25);
                }
                self.world_mut().resource_mut::<ClanState>().reputation += 6;
                format!("You sponsor calming herbs for {} (-25c, +6 Clan Rep).", ev.actor_name)
            }
            (LivingBondEventKind::BreakthroughPlea, 1) => {
                if let Some(mut ps) = self.world_mut().get_mut::<crate::persona_stats::PersonaStats>(player) {
                    ps.willpower = (ps.willpower + 2).min(100);
                }
                format!("You stand quiet vigil through {}'s bottleneck (+2 Willpower).", ev.actor_name)
            }
            (LivingBondEventKind::BreakthroughPlea, _) => {
                format!("You leave {} to face the bottleneck alone.", ev.actor_name)
            }
            (LivingBondEventKind::SwornSiblingFavor, 0) => {
                if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                    c.karma = (c.karma + 6).clamp(-100, 100);
                }
                self.world_mut().resource_mut::<ClanState>().reputation += 5;
                format!("You back {} openly before the tavern crowd (+6 Karma, +5 Clan Rep).", ev.actor_name)
            }
            (LivingBondEventKind::SwornSiblingFavor, 1) => {
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper = w.copper.saturating_sub(20);
                }
                format!("You quietly settle {}'s debt (-20c).", ev.actor_name)
            }
            (LivingBondEventKind::SwornSiblingFavor, _) => {
                format!("You decline {}'s request this season.", ev.actor_name)
            }
            (LivingBondEventKind::MarriageAllianceProposal, 0) => {
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper = w.copper.saturating_add(80);
                }
                self.world_mut().resource_mut::<ClanState>().reputation += 14;
                format!("Alliance sealed with {} (+80c dowry, +14 Clan Rep)!", ev.actor_name)
            }
            (LivingBondEventKind::MarriageAllianceProposal, _) => {
                if let Some(mut ps) = self.world_mut().get_mut::<crate::persona_stats::PersonaStats>(player) {
                    ps.willpower = (ps.willpower + 2).min(100);
                }
                "You politely decline the matchmaker (+2 Willpower).".to_string()
            }
            (LivingBondEventKind::BrokenEngagementDrama, 0) => {
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper = w.copper.saturating_add(30);
                }
                self.world_mut().resource_mut::<ClanState>().reputation -= 8;
                "You silently pocket the annulment silver (+30c, -8 Clan Rep).".to_string()
            }
            (LivingBondEventKind::BrokenEngagementDrama, 1) => {
                let due_day = cur_day + 360;
                self.world_mut().resource_mut::<LivingBondsState>().duel_pacts.push(ThreeYearDuelPact {
                    rival_name: ev.actor_name.clone(),
                    faction_id: "azure_cloud_sect".to_string(),
                    faction_name: "Azure Cloud Sect".to_string(),
                    due_day,
                    resolved: false,
                    won: false,
                });
                self.world_mut().resource_mut::<ClanState>().reputation += 10;
                crate::nemesis::mint_social_nemesis(
                    self.world_mut(),
                    &ev.actor_name,
                    "sect_disciple",
                    "azure_cloud_sect",
                    55,
                    "humiliated in broken-engagement 3-year duel pact",
                );
                format!("You write in blood: \"Three Years Hence, We Meet at the Peak!\" Duel pact set with {} for Day {due_day} (+10 Clan Rep).", ev.actor_name)
            }
            (LivingBondEventKind::BrokenEngagementDrama, _) => {
                let ppos = self.player_pos().unwrap_or(GridPos::new(5, 5));
                let spot = Direction::ALL
                    .iter()
                    .map(|d| ppos.step(*d))
                    .find(|p| self.tile_map().is_walkable(*p))
                    .unwrap_or(ppos);
                let kind = if self.content().creatures.contains_key("sect_disciple") {
                    "sect_disciple"
                } else {
                    "jackal_bandit"
                };
                if let Ok(r) = self.spawn_creature(kind, spot, false) {
                    self.world_mut()
                        .entity_mut(r)
                        .remove::<NeutralAi>()
                        .insert((HostileAi, DisplayName(ev.actor_name.clone())));
                }
                crate::nemesis::mint_social_nemesis(
                    self.world_mut(),
                    &ev.actor_name,
                    kind,
                    "azure_cloud_sect",
                    60,
                    "clashed after broken engagement insult",
                );
                format!("{} draws steel in outrage! Defend your honor!", ev.actor_name)
            }
        };

        if record {
            self.push_replay(ReplayCommand::LivingBondResolve { event_id, choice });
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn assign_adult_heir_path(&mut self, heir_sid: u64, path: HeirPath) -> Result<String, String> {
        self.assign_adult_heir_path_inner(heir_sid, path, true)
    }

    pub(crate) fn assign_adult_heir_path_inner(&mut self, heir_sid: u64, path: HeirPath, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let leader_sid = self.world().get::<StableId>(player).map(|s| s.0).unwrap_or(0);
        let heir_e = self
            .world()
            .iter_entities()
            .find(|er| er.get::<StableId>().is_some_and(|s| s.0 == heir_sid))
            .map(|er| er.id())
            .ok_or("Heir not found on the current map.")?;
        let age = self.world().get::<Persona>(heir_e).map_or(0, |p| p.age);
        if age < 16 {
            return Err(format!("Heir is only age {age}; wait until age 16 to choose their path."));
        }
        let hname = self
            .world()
            .get::<DisplayName>(heir_e)
            .map_or_else(|| "Clan Heir".to_string(), |d| d.0.clone());
        let cur_day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32;

        let msg = match path {
            HeirPath::KeepInParty => {
                self.world_mut().entity_mut(heir_e).insert((
                    Companion { leader: leader_sid },
                    CompanionOrder::default(),
                ));
                format!("{hname} stays by your side in your active party.")
            }
            HeirPath::AssignToSect => {
                self.world_mut().entity_mut(heir_e).remove::<Companion>().insert(ColonistAi {
                    job: SectJob::Cultivate,
                    rank: SectRank::InnerDisciple,
                    loyalty: 95,
                });
                format!("{hname} enters your Sect roster as a loyal Inner Disciple.")
            }
            HeirPath::SendToRoamJianghu => {
                let realm_idx = self
                    .world()
                    .get::<Cultivation>(heir_e)
                    .and_then(|c| self.content().realms.get(&c.realm))
                    .map_or(1, |r| r.order as usize);
                let npc_id = {
                    let mut ws = self.world_mut().resource_mut::<WorldState>();
                    let nid = ws.next_npc_id;
                    let site_id = ws.current_site;
                    ws.next_npc_id += 1;
                    ws.npcs.push(BackgroundNpc {
                        id: nid,
                        name: hname.clone(),
                        faction: "player_sect".to_string(),
                        site_id,
                        realm_idx,
                        age,
                        lifespan: 120,
                        spouse: None,
                        children: Vec::new(),
                        rival: None,
                        alive: true,
                        titles: vec!["Roaming Heir".to_string()],
                    });
                    nid
                };
                let portrait_seed = self.world().get::<StableId>(heir_e).map_or(npc_id, |s| s.0);
                let heir_skills: Vec<(String, u16)> = self
                    .world()
                    .get::<crate::skills::LearnedSkills>(heir_e)
                    .map(|ls| {
                        ls.core
                            .iter()
                            .filter(|(_, p)| p.level > 0)
                            .map(|(k, p)| (k.name().to_string(), p.level))
                            .take(6)
                            .collect()
                    })
                    .unwrap_or_default();
                let equipped_def_ids: Vec<String> = self
                    .world()
                    .get::<Body>(heir_e)
                    .map(|b| {
                        b.equipped()
                            .filter_map(|ie| self.world().get::<ItemKind>(ie).map(|k| k.0.clone()))
                            .take(6)
                            .collect()
                    })
                    .unwrap_or_default();
                if let Ok(ent) = self.world_mut().get_entity_mut(heir_e) {
                    ent.despawn();
                }
                let mut lb = self.world_mut().resource_mut::<LivingBondsState>();
                lb.roaming_heirs.push(RoamingHeirRecord {
                    npc_id,
                    name: hname.clone(),
                    realm_idx,
                    age,
                    departed_day: cur_day,
                    tianji_ranked: false,
                    ascended_to_heaven: false,
                    current_region: REGIONS[0].to_string(),
                    portrait_seed,
                    skills: heir_skills,
                    equipped_def_ids,
                });
                lb.next_id = lb.next_id.wrapping_add(1);
                let lid = lb.next_id;
                lb.jade_letters.push(JadeSlipLetter {
                    id: lid,
                    day: cur_day,
                    sender_name: hname.clone(),
                    title: format!("Farewell Slip from {hname}"),
                    body: "I set out to temper my sword across the nine provinces. Expect jade-slip letters along the road!".to_string(),
                    gift_copper: 25,
                    claimed: false,
                    is_distress: false,
                });
                format!("{hname} departs to roam the Jianghu as a living wanderer!")
            }
        };

        if record {
            self.push_replay(ReplayCommand::AssignHeirPath { heir_sid, path });
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn claim_jade_letter(&mut self, letter_id: u64) -> Result<String, String> {
        self.claim_jade_letter_inner(letter_id, true)
    }

    pub(crate) fn claim_jade_letter_inner(&mut self, letter_id: u64, record: bool) -> Result<String, String> {
        let gift = {
            let mut lb = self.world_mut().resource_mut::<LivingBondsState>();
            let l = lb
                .jade_letters
                .iter_mut()
                .find(|l| l.id == letter_id)
                .ok_or("Letter not found.")?;
            if l.claimed {
                return Err("Gift already claimed.".to_string());
            }
            l.claimed = true;
            l.gift_copper
        };
        if let Some(p) = self.player()
            && let Some(mut w) = self.world_mut().get_mut::<Wallet>(p)
        {
            w.copper = w.copper.saturating_add(gift);
        }
        if record {
            self.push_replay(ReplayCommand::ClaimJadeLetter(letter_id));
        }
        let msg = format!("Claimed +{gift}c sent inside the jade-slip letter!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn resolve_three_year_duel_pact(&mut self, pact_idx: usize) -> Result<String, String> {
        self.resolve_three_year_duel_pact_inner(pact_idx, true)
    }

    pub(crate) fn resolve_three_year_duel_pact_inner(&mut self, pact_idx: usize, record: bool) -> Result<String, String> {
        let rname = {
            let mut lb = self.world_mut().resource_mut::<LivingBondsState>();
            let p = lb.duel_pacts.get_mut(pact_idx).ok_or("Duel pact not found.")?;
            if p.resolved {
                return Err("Duel pact already fulfilled.".to_string());
            }
            p.resolved = true;
            p.won = true;
            p.rival_name.clone()
        };
        self.world_mut().resource_mut::<ClanState>().reputation += 25;
        self.world_mut().resource_mut::<TianjiState>().street_fame += 20;
        if record {
            self.push_replay(ReplayCommand::ResolveDuelPact(pact_idx));
        }
        let msg = format!("You defeat {rname} before ten thousand witnesses, redeeming your Three-Year Duel Pact (+25 Clan Rep, +20 Street Fame)!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Place a Teahouse bet (`10..=500c`) on your upcoming live Three-Year Duel (masked dives pay 4:1!).
    pub fn place_teahouse_duel_bet(&mut self, bet_on_self: bool, wager: u64) -> Result<String, String> {
        self.place_teahouse_duel_bet_inner(bet_on_self, wager, true)
    }

    pub(crate) fn place_teahouse_duel_bet_inner(&mut self, bet_on_self: bool, wager: u64, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        if !(10..=500).contains(&wager) {
            return Err("Teahouse duel wagers must be between 10c and 500c.".to_string());
        }
        let paid = self
            .world_mut()
            .get_mut::<Wallet>(player)
            .is_some_and(|mut w| w.pay_copper_value(wager));
        if !paid {
            return Err(format!("Need {wager}c to place that teahouse duel wager."));
        }
        let masked = self
            .world()
            .get_resource::<TianjiState>()
            .is_some_and(|t| t.mask_active);
        self.world_mut()
            .resource_mut::<LivingBondsState>()
            .active_duel_bet = Some(DuelMatchBet {
            wager,
            bet_on_self,
            masked,
        });
        if record {
            self.push_replay(ReplayCommand::PlaceDuelBet { bet_on_self, wager });
        }
        let msg = if bet_on_self {
            format!("Wagered {wager}c on your own victory (2:1 payout).")
        } else if masked {
            format!("Slipped a masked {wager}c wager AGAINST yourself at the teahouse (4:1 payout if you take a dive)!")
        } else {
            format!("Wagered {wager}c against yourself (2:1 payout, risky reputation hit).")
        };
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_DUEL_OR_PILL_LURE);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Spawn a live 1v1 Honor Duelist rival on the map for a scheduled Three-Year Duel Pact.
    pub fn start_live_three_year_duel(&mut self, pact_idx: usize) -> Result<String, String> {
        self.start_live_three_year_duel_inner(pact_idx, true)
    }

    pub(crate) fn start_live_three_year_duel_inner(&mut self, pact_idx: usize, record: bool) -> Result<String, String> {
        let _player = self.player().ok_or("No active protagonist.")?;
        if self.world_state().active_duel.is_some() {
            return Err("Finish your current honor bout first.".to_string());
        }
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let (rname, fac_id) = {
            let lb = self.world().resource::<LivingBondsState>();
            let p = lb.duel_pacts.get(pact_idx).ok_or("Duel pact not found.")?;
            if p.resolved {
                return Err("Duel pact already fulfilled.".to_string());
            }
            (p.rival_name.clone(), p.faction_id.clone())
        };
        let spot = Direction::ALL
            .into_iter()
            .map(|d| ppos.step(d))
            .find(|pos| self.tile_map().in_bounds(*pos) && self.tile_map().is_walkable(*pos))
            .unwrap_or(ppos);
        let ckind = if self.content().creatures.contains_key("sect_disciple") {
            "sect_disciple"
        } else {
            "jackal_bandit"
        };
        let opp = self.spawn_creature(ckind, spot, false).map_err(|e| format!("{e}"))?;
        let osid = self.world().get::<StableId>(opp).map_or(0, |s| s.0);
        self.world_mut()
            .entity_mut(opp)
            .remove::<NeutralAi>()
            .insert((
                HostileAi,
                DisplayName(rname.clone()),
                ProperName,
                HonorDuelist {
                    sect_faction: fac_id.clone(),
                    rung: 1,
                    tournament_round: None,
                },
            ));
        self.world_mut().resource_mut::<WorldState>().active_duel = Some(crate::duels::ActiveHonorDuel {
            opponent_id: osid,
            sect_faction: fac_id,
            rung: 1,
            tournament_round: None,
            foul_committed: false,
            duel_pact_idx: Some(pact_idx),
        });
        self.refresh_vision();
        if record {
            self.push_replay(ReplayCommand::StartLiveDuelPact(pact_idx));
        }
        let msg = format!("The crowd parts! {rname} draws steel before you for your live Three-Year Duel!");
        push_log(self.world_mut(), msg.clone());
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_DUEL_OR_PILL_LURE);
        Ok(msg)
    }
}
