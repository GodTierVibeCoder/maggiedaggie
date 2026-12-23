//! V3.8 Dynamic Faction Territory Wars, Diplomacy Treaties, Overland Supply Caravans
//! & Multi-Wave Sect Mountain-Gate Siege & Defense Battles.

use crate::components::{DirectPlayerControl, PlacedFormation, Wallet};
use crate::grid::GridPos;
use crate::sect::SectState;
use crate::sim::Simulation;
use crate::social::Reputation;
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use crate::world_sim::{SiteKind, WorldState};
use bevy_ecs::prelude::{Resource, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Diplomatic treaty posture between two Jianghu factions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TreatyKind {
    War,
    Hostile,
    Neutral,
    NonAggression,
    Alliance,
    MarriageTreaty,
}

impl TreatyKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::War => "Total War",
            Self::Hostile => "Border Raids",
            Self::Neutral => "Neutral",
            Self::NonAggression => "Non-Aggression Pact",
            Self::Alliance => "Formal Alliance",
            Self::MarriageTreaty => "Marriage Alliance",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiplomacyPact {
    pub faction_a: String,
    pub faction_b: String,
    pub kind: TreatyKind,
    pub tribute_stones: u32,
    pub expiry_day: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupplyCaravan {
    pub id: u16,
    pub faction: String,
    pub route_label: String,
    pub origin_site: u16,
    pub target_site: u16,
    pub cargo_stones: u32,
    pub cargo_copper: u64,
    pub days_left: u8,
    pub escorted: bool,
    pub intercepted: bool,
    pub arrived: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveGateSiege {
    pub site_id: u16,
    pub site_name: String,
    pub defending: bool,
    pub wave: u8,
    pub max_waves: u8,
    pub enemy_strength: i32,
    pub defense_arrays_power: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WarDiplomacyAction {
    SignAlliance(u8),
    SignNonAggression(u8),
    BrokerMarriageTreaty(u8),
    CollectTributeOrTax(u16),
    PostWarBounty(u8),
    DispatchOrEscortCaravan,
    InterceptRivalCaravan,
    CaptureOrRaidSite(u16),
    RebuildAndFortifySite(u16),
    LaunchMountainGateSiege(bool),
    AdvanceSiegeWave,
}

#[derive(Debug, Clone, PartialEq, Eq, Resource, Serialize, Deserialize)]
#[serde(default)]
pub struct FactionDiplomacyState {
    pub pacts: Vec<DiplomacyPact>,
    pub caravans: Vec<SupplyCaravan>,
    pub razed_sites: Vec<u16>,
    pub site_tax_pct: BTreeMap<u16, u8>,
    pub active_siege: Option<ActiveGateSiege>,
    pub sites_captured: u16,
    pub sites_rebuilt: u16,
    pub sieges_won: u16,
    pub next_caravan_id: u16,
    pub war_bounties_posted: u16,
    #[serde(default)]
    pub faction_tribute_day: BTreeMap<String, u32>,
}

impl Default for FactionDiplomacyState {
    fn default() -> Self {
        let pacts = vec![
            DiplomacyPact {
                faction_a: "azure_cloud_sect".to_string(),
                faction_b: "black_wind_bandits".to_string(),
                kind: TreatyKind::War,
                tribute_stones: 0,
                expiry_day: 999,
            },
            DiplomacyPact {
                faction_a: "emerald_market".to_string(),
                faction_b: "willow_ford".to_string(),
                kind: TreatyKind::Alliance,
                tribute_stones: 1,
                expiry_day: 180,
            },
            DiplomacyPact {
                faction_a: "mortal_imperial_court".to_string(),
                faction_b: "black_wind_bandits".to_string(),
                kind: TreatyKind::Hostile,
                tribute_stones: 0,
                expiry_day: 999,
            },
        ];
        let caravans = vec![
            SupplyCaravan {
                id: 1,
                faction: "emerald_market".to_string(),
                route_label: "Emerald Guild Supply Train (Market -> Azure Cloud)".to_string(),
                origin_site: 1,
                target_site: 2,
                cargo_stones: 2,
                cargo_copper: 40,
                days_left: 4,
                escorted: false,
                intercepted: false,
                arrived: false,
            },
            SupplyCaravan {
                id: 2,
                faction: "black_wind_bandits".to_string(),
                route_label: "Black Wind Plunder Convoy".to_string(),
                origin_site: 3,
                target_site: 1,
                cargo_stones: 3,
                cargo_copper: 45,
                days_left: 5,
                escorted: false,
                intercepted: false,
                arrived: false,
            },
        ];
        Self {
            pacts,
            caravans,
            razed_sites: Vec::new(),
            site_tax_pct: BTreeMap::new(),
            active_siege: None,
            sites_captured: 0,
            sites_rebuilt: 0,
            sieges_won: 0,
            next_caravan_id: 3,
            war_bounties_posted: 0,
            faction_tribute_day: BTreeMap::new(),
        }
    }
}

const MAJOR_FACTIONS: [&str; 6] = [
    "azure_cloud_sect",
    "emerald_market",
    "mortal_imperial_court",
    "willow_ford",
    "black_wind_bandits",
    "undead",
];

fn normalize_pair(a: &str, b: &str) -> (String, String) {
    if a <= b {
        (a.to_string(), b.to_string())
    } else {
        (b.to_string(), a.to_string())
    }
}

/// Measure defense array strength contributed by player-built Formations, Sealing Arrays, & Sect Wards.
pub fn player_defense_array_power(world: &World) -> i32 {
    let mut forms = 0i32;
    if let Some(cid) = world.components().component_id::<PlacedFormation>() {
        for arch in world.archetypes().iter().filter(|a| a.contains(cid)) {
            forms += arch.len() as i32;
        }
    }
    let sect_fort = world.get_resource::<SectState>().map_or(0, |s| if s.founded { 12 } else { 0 });
    let tax_fort = world
        .get_resource::<FactionDiplomacyState>()
        .map_or(0, |d| (d.sites_rebuilt as i32) * 5);
    8 + forms * 10 + sect_fort + tax_fort
}

/// Deterministic daily territory border & supply caravan tick (uses zero `SimRng`!).
pub fn step_territory_day(world: &mut World, day: u32) {
    let mut log_note: Option<String> = None;
    {
        let Some(mut dip) = world.get_resource_mut::<FactionDiplomacyState>() else { return };
        for c in &mut dip.caravans {
            if !c.arrived && !c.intercepted {
                if c.days_left <= 1 {
                    c.days_left = 0;
                    c.arrived = true;
                } else {
                    c.days_left -= 1;
                }
            }
        }
    }

    // Periodic off-screen border conflict/taxing across outer sites `k >= 3` every 10 days.
    if day > 0 && day.is_multiple_of(10) {
        let shift = {
            let mut ws = world.resource_mut::<WorldState>();
            if let Some(idx) = ws.sites.iter().position(|s| {
                s.id >= 3
                    && matches!(s.kind, SiteKind::BanditFortress | SiteKind::Village | SiteKind::Wilds)
                    && s.faction == "black_wind_bandits"
            }) {
                let sname = ws.sites[idx].name.clone();
                if day.is_multiple_of(20) {
                    ws.sites[idx].prosperity = (ws.sites[idx].prosperity + 4).min(100);
                    Some((ws.sites[idx].id, sname, true))
                } else {
                    ws.sites[idx].prosperity = (ws.sites[idx].prosperity - 5).max(10);
                    Some((ws.sites[idx].id, sname, false))
                }
            } else {
                None
            }
        };
        if let Some((_sid, sname, recovered)) = shift {
            log_note = Some(if recovered {
                format!("Border frontier around {sname} stabilizes under regional tax patrols.")
            } else {
                format!("Faction border skirmishes ravage supply routes near {sname}.")
            });
        }
    }

    if let Some(msg) = log_note
        && let Some(mut ws) = world.get_resource_mut::<WorldState>()
    {
        ws.push_chronicle(day, "Border War", msg);
    }
}

fn upsert_pact(dip: &mut FactionDiplomacyState, fa: &str, fb: &str, kind: TreatyKind, tribute: u32, expiry_day: u32) {
    let (a, b) = normalize_pair(fa, fb);
    if let Some(existing) = dip.pacts.iter_mut().find(|p| p.faction_a == a && p.faction_b == b) {
        existing.kind = kind;
        existing.tribute_stones = tribute;
        existing.expiry_day = expiry_day;
    } else {
        dip.pacts.push(DiplomacyPact {
            faction_a: a,
            faction_b: b,
            kind,
            tribute_stones: tribute,
            expiry_day,
        });
    }
}

impl Simulation {
    pub fn diplomacy(&self) -> &FactionDiplomacyState {
        self.world().resource::<FactionDiplomacyState>()
    }

    pub fn war_diplomacy_action(&mut self, act: WarDiplomacyAction) -> Result<String, String> {
        self.war_diplomacy_action_inner(act, true)
    }

    pub(crate) fn war_diplomacy_action_inner(&mut self, act: WarDiplomacyAction, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32 + 1;
        let player_faction = {
            let pol_fac = self.world().resource::<crate::sect_politics::SectPoliticsState>().enrolled_faction.clone();
            let sect = self.world().resource::<SectState>();
            if sect.founded && !sect.faction.is_empty() {
                sect.faction.clone()
            } else {
                pol_fac.unwrap_or_else(|| "jianghu".to_string())
            }
        };

        let msg = match act {
            WarDiplomacyAction::SignAlliance(fidx) => {
                let target = MAJOR_FACTIONS[(fidx as usize) % MAJOR_FACTIONS.len()];
                {
                    let mut dip = self.world_mut().resource_mut::<FactionDiplomacyState>();
                    upsert_pact(&mut dip, &player_faction, target, TreatyKind::Alliance, 2, day + 180);
                }
                self.world_mut().resource_mut::<Reputation>().add(target, 12);
                self.world_mut().resource_mut::<WorldState>().push_chronicle(
                    day,
                    "Diplomacy",
                    format!("{player_faction} & {target} sealed a Formal Alliance!"),
                );
                format!("Sealed Formal Alliance between [{player_faction}] and [{target}] (+12 reputation).")
            }
            WarDiplomacyAction::SignNonAggression(fidx) => {
                let target = MAJOR_FACTIONS[(fidx as usize) % MAJOR_FACTIONS.len()];
                {
                    let mut dip = self.world_mut().resource_mut::<FactionDiplomacyState>();
                    upsert_pact(&mut dip, &player_faction, target, TreatyKind::NonAggression, 0, day + 90);
                }
                self.world_mut().resource_mut::<Reputation>().add(target, 6);
                format!("Signed 90-day Non-Aggression Pact with [{target}] (+6 reputation).")
            }
            WarDiplomacyAction::BrokerMarriageTreaty(fidx) => {
                let target = MAJOR_FACTIONS[(fidx as usize) % MAJOR_FACTIONS.len()];
                {
                    let mut dip = self.world_mut().resource_mut::<FactionDiplomacyState>();
                    upsert_pact(&mut dip, &player_faction, target, TreatyKind::MarriageTreaty, 3, day + 360);
                }
                self.world_mut().resource_mut::<Reputation>().add(target, 18);
                self.world_mut().resource_mut::<WorldState>().push_chronicle(
                    day,
                    "Marriage Treaty",
                    format!("{player_faction} bound blood-ties via a Political Marriage Treaty with {target}!"),
                );
                format!("Brokered Political Marriage Treaty with [{target}] (+18 rep, 3 Spirit-Stone annual dowry).")
            }
            WarDiplomacyAction::CollectTributeOrTax(site_id) => {
                let site_name = self
                    .world_state()
                    .sites
                    .get(site_id as usize)
                    .map(|s| s.name.clone())
                    .ok_or("Unknown overworld site.")?;
                {
                    let mut dip = self.world_mut().resource_mut::<FactionDiplomacyState>();
                    let cur = *dip.site_tax_pct.get(&site_id).unwrap_or(&10);
                    dip.site_tax_pct.insert(site_id, (cur + 3).min(25));
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper += 25;
                    w.low_stones += 1;
                }
                format!("Collected territorial tax & tribute from [{site_name}] (+25c, +1 Spirit Stone).")
            }
            WarDiplomacyAction::PostWarBounty(fidx) => {
                let target = MAJOR_FACTIONS[(fidx as usize) % MAJOR_FACTIONS.len()];
                {
                    let mut dip = self.world_mut().resource_mut::<FactionDiplomacyState>();
                    upsert_pact(&mut dip, &player_faction, target, TreatyKind::War, 0, day + 120);
                    dip.war_bounties_posted += 1;
                }
                self.world_mut().resource_mut::<Reputation>().add(target, -15);
                if let Some(f) = self.world_mut().resource_mut::<WorldState>().factions.get_mut(target) {
                    f.power = (f.power - 8).max(5);
                }
                format!("Declared War & posted Continental War Bounty on [{target}] (-8 their power).")
            }
            WarDiplomacyAction::DispatchOrEscortCaravan => {
                let (cid, finished) = {
                    let mut dip = self.world_mut().resource_mut::<FactionDiplomacyState>();
                    if let Some(c) = dip.caravans.iter_mut().find(|c| c.faction == "emerald_market" && !c.arrived && !c.intercepted) {
                        c.escorted = true;
                        c.arrived = true;
                        c.days_left = 0;
                        (c.id, true)
                    } else {
                        let nid = dip.next_caravan_id;
                        dip.next_caravan_id += 1;
                        dip.caravans.push(SupplyCaravan {
                            id: nid,
                            faction: "emerald_market".to_string(),
                            route_label: "Allied Trade Convoy (Market -> Azure Cloud)".to_string(),
                            origin_site: 1,
                            target_site: 2,
                            cargo_stones: 2,
                            cargo_copper: 40,
                            days_left: 4,
                            escorted: true,
                            intercepted: false,
                            arrived: false,
                        });
                        (nid, false)
                    }
                };
                if finished {
                    if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                        w.copper += 40;
                        w.low_stones += 2;
                    }
                    self.world_mut().resource_mut::<Reputation>().add("emerald_market", 8);
                    format!("Escorted Caravan #{cid} safely across bandit roads (+40c, +2 Spirit Stones, +8 Emerald Guild rep)!")
                } else {
                    format!("Dispatched escorted Supply Caravan #{cid} along the Imperial Highway!")
                }
            }
            WarDiplomacyAction::InterceptRivalCaravan => {
                let (cid, stones, cop, fac) = {
                    let mut dip = self.world_mut().resource_mut::<FactionDiplomacyState>();
                    let idx = dip
                        .caravans
                        .iter()
                        .position(|c| c.faction != player_faction && !c.arrived && !c.intercepted)
                        .or_else(|| dip.caravans.iter().position(|c| !c.intercepted));
                    let Some(idx) = idx else {
                        return Err("No active supply caravans to intercept on overland highways right now.".to_string());
                    };
                    let car = &mut dip.caravans[idx];
                    car.intercepted = true;
                    (car.id, car.cargo_stones, car.cargo_copper, car.faction.clone())
                };
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper += cop;
                    w.low_stones += stones;
                }
                self.world_mut().resource_mut::<Reputation>().add(&fac, -10);
                format!("Intercepted [{fac}] Supply Caravan #{cid}! Looted +{cop}c and +{stones} Spirit Stones!")
            }
            WarDiplomacyAction::CaptureOrRaidSite(site_id) => {
                let (sname, old_fac) = {
                    let mut ws = self.world_mut().resource_mut::<WorldState>();
                    let Some(s) = ws.sites.get_mut(site_id as usize) else {
                        return Err("Target overworld site does not exist.".to_string());
                    };
                    let old_fac = s.faction.clone();
                    s.faction = player_faction.clone();
                    s.prosperity = (s.prosperity - 12).max(15);
                    s.active_event = Some("Captured Territory".to_string());
                    (s.name.clone(), old_fac)
                };
                {
                    let mut dip = self.world_mut().resource_mut::<FactionDiplomacyState>();
                    dip.sites_captured += 1;
                }
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper += 35;
                    w.low_stones += 2;
                }
                self.world_mut().resource_mut::<WorldState>().push_chronicle(
                    day,
                    "Territory Capture",
                    format!("{player_faction} stormed and captured {sname} from {old_fac}!"),
                );
                format!("Captured [{sname}] from [{old_fac}] for [{player_faction}] (+35c, +2 Spirit Stones)!")
            }
            WarDiplomacyAction::RebuildAndFortifySite(site_id) => {
                let sname = {
                    let mut ws = self.world_mut().resource_mut::<WorldState>();
                    let Some(s) = ws.sites.get_mut(site_id as usize) else {
                        return Err("Unknown site to rebuild.".to_string());
                    };
                    s.prosperity = (s.prosperity + 20).min(100);
                    s.active_event = None;
                    s.name.clone()
                };
                let rebuilt = {
                    let mut dip = self.world_mut().resource_mut::<FactionDiplomacyState>();
                    dip.razed_sites.retain(|x| *x != site_id);
                    dip.sites_rebuilt += 1;
                    dip.sites_rebuilt
                };
                format!("Rebuilt & fortified [{sname}] (+20 prosperity, rebuilt count {rebuilt}; +5 Mountain-Gate Array power).")
            }
            WarDiplomacyAction::LaunchMountainGateSiege(defend) => {
                if self.diplomacy().active_siege.is_some() {
                    return Err("A Mountain-Gate Siege battle is already underway! Advance the active wave.".to_string());
                }
                let arrays = player_defense_array_power(self.world());
                let cur_site = self.world_state().current_site;
                let (sid, sname) = if defend {
                    let sn = self.world_state().sites.get(cur_site as usize).map_or_else(|| "Sect Gate".to_string(), |s| s.name.clone());
                    (cur_site, sn)
                } else {
                    self.world_state()
                        .sites
                        .iter()
                        .find(|s| s.kind == SiteKind::BanditFortress || s.id >= 3)
                        .map_or((cur_site, "Enemy Mountain Gate".to_string()), |s| (s.id, s.name.clone()))
                };
                // Spawn wave 1 siege raiders adjacent to player if room exists on local floor!
                if let Some(ppos) = self.player_pos() {
                    let spot = GridPos::new(ppos.x + 2, ppos.y);
                    let _ = self.spawn_creature("jackal_bandit", spot, false);
                }
                let siege = ActiveGateSiege {
                    site_id: sid,
                    site_name: sname.clone(),
                    defending: defend,
                    wave: 1,
                    max_waves: 3,
                    enemy_strength: 18,
                    defense_arrays_power: arrays,
                };
                self.world_mut().resource_mut::<FactionDiplomacyState>().active_siege = Some(siege);
                if defend {
                    format!("Mountain-Gate Defense begins at [{sname}]! Guardian & Sealing Arrays hold {arrays} power (Wave 1/3).")
                } else {
                    format!("Mountain-Gate Assault launched upon [{sname}]! Wave 1/3 raiders engage!")
                }
            }
            WarDiplomacyAction::AdvanceSiegeWave => {
                let mut siege = self
                    .world_mut()
                    .resource_mut::<FactionDiplomacyState>()
                    .active_siege
                    .take()
                    .ok_or("No active Mountain-Gate Siege! Launch a Defense or Assault first.")?;
                let arrays = player_defense_array_power(self.world());
                siege.defense_arrays_power = arrays;
                if siege.wave < siege.max_waves {
                    siege.wave += 1;
                    siege.enemy_strength += 8;
                    let wave = siege.wave;
                    let sname = siege.site_name.clone();
                    self.world_mut().resource_mut::<FactionDiplomacyState>().active_siege = Some(siege);
                    format!("Wave {}/3 held beneath your Arrays ({arrays} power) at [{sname}]! Next vanguard advances!", wave - 1)
                } else {
                    let sname = siege.site_name.clone();
                    let sid = siege.site_id;
                    let defending = siege.defending;
                    {
                        let mut dip = self.world_mut().resource_mut::<FactionDiplomacyState>();
                        dip.sieges_won += 1;
                        if !defending {
                            dip.sites_captured += 1;
                        }
                    }
                    if !defending
                        && let Some(site) = self.world_mut().resource_mut::<WorldState>().sites.get_mut(sid as usize)
                    {
                        site.faction = player_faction.clone();
                    }
                    if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                        w.copper += 65;
                        w.low_stones += 3;
                    }
                    self.world_mut().resource_mut::<WorldState>().push_chronicle(
                        day,
                        "Mountain-Gate Siege",
                        format!(
                            "Victorious 3-wave {} at {sname} (Array Power {arrays})!",
                            if defending { "Defense" } else { "Assault" }
                        ),
                    );
                    format!(
                        "Final Wave 3/3 shattered at [{sname}]! Glorious Mountain-Gate victory (+65c, +3 Spirit Stones)!"
                    )
                }
            }
        };

        let _ = DirectPlayerControl;
        if record {
            self.push_replay(crate::save::ReplayCommand::WarDiplomacy(act));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Phase 7: All-Faction War-Table action targeting any major, regional minor, or custom sect slug.
    pub fn faction_war_action_by_slug(&mut self, faction_slug: &str, act: &str) -> Result<String, String> {
        self.faction_war_action_by_slug_inner(faction_slug, act, true)
    }

    pub(crate) fn faction_war_action_by_slug_inner(
        &mut self,
        faction_slug: &str,
        act: &str,
        record: bool,
    ) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32 + 1;
        let player_faction = {
            let pol_fac = self.world().resource::<crate::sect_politics::SectPoliticsState>().enrolled_faction.clone();
            let sect = self.world().resource::<SectState>();
            if sect.founded && !sect.faction.is_empty() {
                sect.faction.clone()
            } else {
                pol_fac.unwrap_or_else(|| "jianghu".to_string())
            }
        };
        let fname = self
            .world_state()
            .factions
            .get(faction_slug)
            .map(|f| f.name.clone())
            .unwrap_or_else(|| faction_slug.replace('_', " "));

        let msg = match act {
            "alliance" => {
                {
                    let mut dip = self.world_mut().resource_mut::<FactionDiplomacyState>();
                    upsert_pact(&mut dip, &player_faction, faction_slug, TreatyKind::Alliance, 2, day + 180);
                }
                self.world_mut().resource_mut::<Reputation>().add(faction_slug, 12);
                self.world_mut().resource_mut::<WorldState>().push_chronicle(
                    day,
                    "Diplomacy",
                    format!("{player_faction} sealed a Formal Alliance with {fname}."),
                );
                format!("Sealed Formal Alliance with [{fname}] (+12 reputation).")
            }
            "nap" => {
                {
                    let mut dip = self.world_mut().resource_mut::<FactionDiplomacyState>();
                    upsert_pact(&mut dip, &player_faction, faction_slug, TreatyKind::NonAggression, 0, day + 90);
                }
                self.world_mut().resource_mut::<Reputation>().add(faction_slug, 6);
                format!("Signed 90-day Non-Aggression Pact with [{fname}] (+6 reputation).")
            }
            "marriage" => {
                {
                    let mut dip = self.world_mut().resource_mut::<FactionDiplomacyState>();
                    upsert_pact(&mut dip, &player_faction, faction_slug, TreatyKind::MarriageTreaty, 3, day + 360);
                }
                self.world_mut().resource_mut::<Reputation>().add(faction_slug, 18);
                format!("Brokered Political Marriage Alliance with [{fname}] (+18 rep, 3 Spirit-Stone annual dowry).")
            }
            "declare_war" => {
                {
                    let mut dip = self.world_mut().resource_mut::<FactionDiplomacyState>();
                    upsert_pact(&mut dip, &player_faction, faction_slug, TreatyKind::War, 0, day + 120);
                    dip.war_bounties_posted += 1;
                }
                self.world_mut().resource_mut::<Reputation>().add(faction_slug, -15);
                if let Some(f) = self.world_mut().resource_mut::<WorldState>().factions.get_mut(faction_slug) {
                    f.power = (f.power - 8).max(5);
                }
                self.world_mut().resource_mut::<WorldState>().push_chronicle(
                    day,
                    "War Declared",
                    format!("{player_faction} declared open war on {fname}!"),
                );
                format!("Declared Total War on [{fname}] (-8 their regional power, -15 rep).")
            }
            "tribute" => {
                let last_day = self.diplomacy().faction_tribute_day.get(faction_slug).copied().unwrap_or(0);
                if last_day > 0 && day < last_day + 30 {
                    return Err(format!("Tribute from {fname} was already collected ({} day(s) cooldown).", (last_day + 30) - day));
                }
                let rep_have = self.world().resource::<Reputation>().get(faction_slug);
                let p_ord = self
                    .world()
                    .get::<crate::components::Cultivation>(player)
                    .and_then(|c| self.content().realms.get(&c.realm))
                    .map_or(0, |r| r.order);
                let has_authority = rep_have >= 25
                    || p_ord >= 3
                    || self.world().resource::<SectState>().founded;
                if !has_authority {
                    return Err(format!("Collecting tribute from {fname} requires Reputation 25+, Golden Core realm, or a founded sect."));
                }
                self.world_mut()
                    .resource_mut::<FactionDiplomacyState>()
                    .faction_tribute_day
                    .insert(faction_slug.to_string(), day);
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.copper += 22;
                    w.low_stones += 1;
                }
                format!("Collected seasonal tribute from {fname} (+22c, +1 Spirit Stone, 30d cooldown).")
            }
            "spotlight_atlas" => {
                let coords = self
                    .world_state()
                    .sites
                    .iter()
                    .find(|s| s.faction == faction_slug)
                    .map(|s| (s.x, s.y, s.name.clone()));
                if let Some((x, y, sname)) = coords {
                    format!("SPOTLIGHT:{x},{y}:{sname}")
                } else {
                    return Err(format!("No charted stronghold yet for [{fname}]."));
                }
            }
            _ => return Err(format!("Unknown faction war action: {act}")),
        };
        if record && act != "spotlight_atlas" {
            self.push_replay(crate::save::ReplayCommand::FactionWarBySlug {
                faction: faction_slug.to_string(),
                act: act.to_string(),
            });
        }
        if act != "spotlight_atlas" {
            push_log(self.world_mut(), msg.clone());
        }
        Ok(msg)
    }
}
