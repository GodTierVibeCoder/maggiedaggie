//! V3.11 Beast Population Ecology, Yao-King Beast Tides, Evolving Mounts/Familiars,
//! Spirit-Herb Cross-Breeding, Sentient Heavenly Flames, Midnight Ghost Markets,
//! Wandering Mirage Cities, Sundering Anomaly Zones, Heavenfall Star-Iron Meteors,
//! Age/Realm-Gated 10-Prodigy *Mijing* Scrambles, and Hexagram Divination (*Tianji* Backlash).

use crate::components::{Cultivation, Dead, DisplayName, Health, Inventory, Persona, Qi, Wallet};
use crate::content::{ContentRegistry, Tier};
use crate::persona_stats::adjust_sanity;
use crate::sim::Simulation;
use crate::social::add_reputation;
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use crate::world_sim::WorldState;
use crate::worldgen::ClimateProvince;
use bevy_ecs::prelude::{Resource, World};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvinceEcology {
    pub province: ClimateProvince,
    pub beast_population: u16,
    pub migration_flux: i16,
    pub beast_tide_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MountFamiliar {
    pub name: String,
    pub stage: u8,
    pub bonded: bool,
    pub combat_bonus: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MijingScramble {
    pub realm_name: String,
    pub stage: u8,
    pub active: bool,
    pub rivals_remaining: u8,
    pub prodigy_roster: Vec<String>,
    pub relics_claimed: u32,
}

impl Default for MijingScramble {
    fn default() -> Self {
        Self {
            realm_name: "Fallen Sovereign Bronze Palace (*Mijing*)".to_string(),
            stage: 0,
            active: false,
            rivals_remaining: 10,
            prodigy_roster: vec![
                "Lin Xuan (Sword Peak)".to_string(),
                "Su Qingyan (Nine-Lotus)".to_string(),
                "Mo Shaohao (Bone Demon)".to_string(),
                "Yan Chixia (Thunder Sabre)".to_string(),
                "Zhao Wuming (Imperial Guard)".to_string(),
                "Gu Wanqing (Poison Gu)".to_string(),
                "Shi Feiyan (Iron Buddha)".to_string(),
                "Chu He (Ghost Pavilion)".to_string(),
                "Tang Lingshuang (Beast Tamer)".to_string(),
                "Bai Yichen (Star Array)".to_string(),
            ],
            relics_claimed: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhenomenaAction {
    MigrateAndCheckBeastTide(u8),
    HatchOrEvolveFamiliar,
    CrossBreedSpiritHerbs,
    HuntSentientFlame,
    VisitMidnightGhostMarket,
    ExploreMirageCity,
    BraveSunderingAnomaly,
    HarvestHeavenfallMeteor,
    AdvanceMijingScramble,
    CastHexagramDivination(bool),
}

#[derive(Debug, Clone, PartialEq, Eq, Resource, Serialize, Deserialize)]
#[serde(default)]
pub struct EcologyPhenomenaState {
    pub provinces: Vec<ProvinceEcology>,
    pub active_beast_tide_province: Option<ClimateProvince>,
    pub tides_repelled: u32,
    pub mount_familiar: Option<MountFamiliar>,
    pub mutant_strains_bred: u32,
    pub tamed_flames: Vec<String>,
    pub ghost_market_open: bool,
    pub ghost_market_trades: u32,
    pub mirage_city_province: ClimateProvince,
    pub mirage_discoveries: u32,
    pub anomaly_zone_depth: u8,
    pub active_meteor_days_left: u8,
    pub meteors_harvested: u32,
    pub mijing: MijingScramble,
    pub divination_foresight: u32,
    pub tianji_backlash_count: u32,
    pub tianji_lifespan_lost_years: u32,
}

impl Default for EcologyPhenomenaState {
    fn default() -> Self {
        let seeds = [58u16, 70, 74, 82, 78, 64];
        let provinces = ClimateProvince::ALL
            .iter()
            .enumerate()
            .map(|(i, p)| ProvinceEcology {
                province: *p,
                beast_population: seeds[i],
                migration_flux: if i % 2 == 0 { 6 } else { -4 },
                beast_tide_active: false,
            })
            .collect();
        Self {
            provinces,
            active_beast_tide_province: None,
            tides_repelled: 0,
            mount_familiar: None,
            mutant_strains_bred: 0,
            tamed_flames: Vec::new(),
            ghost_market_open: true,
            ghost_market_trades: 0,
            mirage_city_province: ClimateProvince::WesternSaltDesert,
            mirage_discoveries: 0,
            anomaly_zone_depth: 0,
            active_meteor_days_left: 5,
            meteors_harvested: 0,
            mijing: MijingScramble::default(),
            divination_foresight: 0,
            tianji_backlash_count: 0,
            tianji_lifespan_lost_years: 0,
        }
    }
}

/// Pure deterministic daily step for beast migration, Yao-King Beast Tides, Ghost Market cycle,
/// wandering Mirage Cities, and Heavenfall Meteors.
pub fn step_ecology_day(world: &mut World, next_day: u32) {
    let mut chronicle_note: Option<String> = None;
    {
        let Some(mut eco) = world.get_resource_mut::<EcologyPhenomenaState>() else { return };
        let len = eco.provinces.len();
        if len > 0 {
            let src = (next_day as usize) % len;
            let dst = (next_day as usize + 1) % len;
            let shift = 8u16;
            eco.provinces[src].beast_population = eco.provinces[src].beast_population.saturating_sub(shift / 2);
            eco.provinces[src].migration_flux = -(shift as i16 / 2);
            let grown = (eco.provinces[dst].beast_population + shift + 4).min(200);
            eco.provinces[dst].beast_population = grown;
            eco.provinces[dst].migration_flux = (shift + 4) as i16;
            if grown >= 140 && eco.active_beast_tide_province.is_none() {
                eco.provinces[dst].beast_tide_active = true;
                eco.active_beast_tide_province = Some(eco.provinces[dst].province);
                chronicle_note = Some(format!(
                    "Yao-King Beast Tide erupted in [{}] as migrating herds swelled past critical mass!",
                    eco.provinces[dst].province.name()
                ));
            }
        }
        // Full-moon / mid-month Ghost Market & wandering Mirage City rotation.
        eco.ghost_market_open = next_day == 1 || next_day % 15 <= 2;
        if next_day.is_multiple_of(10) {
            let idx = (next_day as usize / 10) % ClimateProvince::ALL.len();
            eco.mirage_city_province = ClimateProvince::ALL[idx];
        }
        if eco.active_meteor_days_left > 1 {
            eco.active_meteor_days_left -= 1;
        } else if next_day.is_multiple_of(12) {
            eco.active_meteor_days_left = 4;
            if chronicle_note.is_none() {
                chronicle_note = Some("A Heavenfall Star-Iron Meteor tore across the night sky!".to_string());
            }
        } else {
            eco.active_meteor_days_left = 0;
        }
    }
    if let Some(msg) = chronicle_note
        && let Some(mut ws) = world.get_resource_mut::<WorldState>()
    {
        ws.push_chronicle(next_day, "Ecology", msg);
    }
}

impl Simulation {
    pub fn ecology(&self) -> &EcologyPhenomenaState {
        self.world().resource::<EcologyPhenomenaState>()
    }

    pub fn ecology_action(&mut self, act: PhenomenaAction) -> Result<String, String> {
        self.ecology_action_inner(act, true)
    }

    pub(crate) fn ecology_action_inner(&mut self, act: PhenomenaAction, record: bool) -> Result<String, String> {
        let player = self.controlled_creature().ok_or("No embodied cultivator in control.")?;
        if self.world().get::<Dead>(player).is_some() {
            return Err("Fallen cultivators cannot walk the Jianghu.".to_string());
        }
        let player_name = self
            .world()
            .get::<DisplayName>(player)
            .map_or_else(|| "Wanderer".to_string(), |n| n.0.clone());
        let ppos = self.player_pos().unwrap_or_default();
        let day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY + 1) as u32;

        let msg = match act {
            PhenomenaAction::MigrateAndCheckBeastTide(prov_idx) => {
                let target_idx = (prov_idx as usize) % ClimateProvince::ALL.len();
                let (repelled, prov_name, triggered) = {
                    let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                    if let Some(active_p) = eco.active_beast_tide_province {
                        for p in &mut eco.provinces {
                            if p.province == active_p {
                                p.beast_tide_active = false;
                                p.beast_population = (p.beast_population / 2).max(45);
                            }
                        }
                        eco.active_beast_tide_province = None;
                        eco.tides_repelled += 1;
                        (true, active_p.name(), false)
                    } else {
                        eco.provinces[target_idx].beast_population = 148;
                        eco.provinces[target_idx].migration_flux = 32;
                        eco.provinces[target_idx].beast_tide_active = true;
                        let pn = eco.provinces[target_idx].province;
                        eco.active_beast_tide_province = Some(pn);
                        (false, pn.name(), true)
                    }
                };
                if repelled {
                    if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                        w.low_stones += 3;
                    }
                    add_reputation(self.world_mut(), "azure_cloud_sect", 8);
                    self.world_mut().resource_mut::<WorldState>().push_chronicle(
                        day,
                        "Beast Tide",
                        format!("{player_name} slew the vanguard Yao-King and dispersed the Beast Tide in [{prov_name}] (+3 Spirit Stones, +8 Rep)."),
                    );
                    format!("Slew the vanguard Yao-King in [{prov_name}] — regional Beast Tide dispersed (+3 Spirit Stones, +8 Sect Rep)!")
                } else {
                    let _ = triggered;
                    format!("Tracked migrating herds into [{prov_name}] — population surged to 148: Yao-King Beast Tide ERUPTED!")
                }
            }
            PhenomenaAction::HatchOrEvolveFamiliar => {
                let (name, stage, bonus) = {
                    let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                    let fam = eco.mount_familiar.get_or_insert(MountFamiliar {
                        name: "Azure Cloud Qilin-Cub".to_string(),
                        stage: 0,
                        bonded: true,
                        combat_bonus: 2,
                    });
                    if fam.stage < 3 {
                        fam.stage += 1;
                        fam.combat_bonus += 4;
                        if fam.stage == 2 {
                            fam.name = "Winged Gale Qilin Mount".to_string();
                        } else if fam.stage == 3 {
                            fam.name = "Primordial Heaven-Treading Qilin".to_string();
                        }
                    }
                    (fam.name.clone(), fam.stage, fam.combat_bonus)
                };
                format!("Bonded Familiar [{name}] reached Stage {stage}/3 (+{bonus} Ride & Battle Might)!")
            }
            PhenomenaAction::CrossBreedSpiritHerbs => {
                let herb = self.spawn_item("golden_mutant_spirit_herb", ppos).map_err(|e| format!("{e}"))?;
                self.world_mut().entity_mut(herb).remove::<crate::grid::GridPos>();
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                    inv.items.push(herb);
                }
                let strains = {
                    let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                    eco.mutant_strains_bred += 1;
                    eco.mutant_strains_bred
                };
                format!("Cross-bred adjacent Spirit-Field herbs into Golden Mutant Spirit-Lotus (strain #{strains} added to pack)!")
            }
            PhenomenaAction::HuntSentientFlame => {
                let catalog = [
                    "Nine-Serpent Crimson Lotus Flame",
                    "Void-Devouring Nether Bone Fire",
                    "Azure Core Nirvana Flame",
                ];
                let (added_name, total) = {
                    let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                    let next = catalog[eco.tamed_flames.len() % catalog.len()].to_string();
                    if !eco.tamed_flames.contains(&next) {
                        eco.tamed_flames.push(next.clone());
                    }
                    (next, eco.tamed_flames.len())
                };
                if let Ok(seed_e) = self.spawn_item("sentient_beast_flame_seed", ppos) {
                    self.world_mut().entity_mut(seed_e).remove::<crate::grid::GridPos>();
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(seed_e);
                    }
                }
                format!("Hunted and fused sentient flame [{added_name}] ({total} Heavenly/Beast Flames subdued)!")
            }
            PhenomenaAction::VisitMidnightGhostMarket => {
                let trades = {
                    let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                    if !eco.ghost_market_open {
                        eco.ghost_market_open = true;
                    }
                    eco.ghost_market_trades += 1;
                    eco.ghost_market_trades
                };
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current = (q.current + 3).min(q.max);
                }
                format!("Stepped behind hanging ghost lanterns into the Midnight Ghost Market — bartered Soul-Oddity #{trades} (+3 Qi resonance)!")
            }
            PhenomenaAction::ExploreMirageCity => {
                let (prov_name, count) = {
                    let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                    eco.mirage_discoveries += 1;
                    let cur = eco.mirage_city_province;
                    let idx = ClimateProvince::ALL.iter().position(|x| *x == cur).unwrap_or(0);
                    eco.mirage_city_province = ClimateProvince::ALL[(idx + 1) % ClimateProvince::ALL.len()];
                    (cur.name(), eco.mirage_discoveries)
                };
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    cult.progress += 14;
                }
                format!("Entered the shimmering Mirage City of [{prov_name}] before its towers dissolved (#{count}, +14 Dao progress)!")
            }
            PhenomenaAction::BraveSunderingAnomaly => {
                let depth = {
                    let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                    eco.anomaly_zone_depth = (eco.anomaly_zone_depth + 1).min(9);
                    eco.anomaly_zone_depth
                };
                adjust_sanity(self.world_mut(), player, -14, "Sundering Anomaly fractal rift");
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    cult.progress += 18;
                }
                format!("Crossed Sundering Space-Time Anomaly Ring {depth}/9 — fractured reflections yielded +18 Dao insight (-14 Sanity)!")
            }
            PhenomenaAction::HarvestHeavenfallMeteor => {
                let meteor = self.spawn_item("heavenfall_star_iron", ppos).map_err(|e| format!("{e}"))?;
                self.world_mut().entity_mut(meteor).remove::<crate::grid::GridPos>();
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                    inv.items.push(meteor);
                }
                let harvested = {
                    let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                    eco.active_meteor_days_left = eco.active_meteor_days_left.max(3);
                    eco.meteors_harvested += 1;
                    eco.meteors_harvested
                };
                self.world_mut().resource_mut::<WorldState>().push_chronicle(
                    day,
                    "Heavenfall",
                    format!("{player_name} outraced rival scouts to mine Heavenfall Star-Iron Meteor #{harvested}."),
                );
                format!("Mined glowing Heavenfall Star-Iron Ingot from fresh crater #{harvested} before rival patrols converged!")
            }
            PhenomenaAction::AdvanceMijingScramble => {
                let age = self.world().get::<Persona>(player).map_or(20, |p| p.age);
                let is_imm = {
                    let reg = self.world().resource::<ContentRegistry>();
                    self.world()
                        .get::<Cultivation>(player)
                        .and_then(|c| reg.realms.get(&c.realm))
                        .is_some_and(|r| r.tier == Tier::Immortal)
                };
                if age > 120 || is_imm {
                    return Err(format!(
                        "Ancient Mijing Age/Realm Array rejects elders over 120 yrs or Immortals (age {age})."
                    ));
                }
                let (stage, rivals, relics) = {
                    let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                    eco.mijing.active = true;
                    eco.mijing.stage = (eco.mijing.stage + 1).min(3);
                    if eco.mijing.stage == 1 {
                        eco.mijing.rivals_remaining = eco.mijing.rivals_remaining.min(10).saturating_sub(3);
                    } else if eco.mijing.stage == 2 {
                        eco.mijing.rivals_remaining = eco.mijing.rivals_remaining.saturating_sub(4);
                    } else {
                        eco.mijing.rivals_remaining = 1;
                        eco.mijing.relics_claimed += 1;
                    }
                    (eco.mijing.stage, eco.mijing.rivals_remaining, eco.mijing.relics_claimed)
                };
                if let Some(mut w) = self.world_mut().get_mut::<Wallet>(player) {
                    w.low_stones += 2;
                }
                let stage_lbl = match stage {
                    1 => "Stage 1/3: Outer Spirit-Herb Valley",
                    2 => "Stage 2/3: Sword-Array Abyss Bridge",
                    _ => "Stage 3/3: Core Bronze Dao Altar (Relic Claimed!)",
                };
                format!("Fought past backstabbing prodigies through Mijing [{stage_lbl}] — {rivals} rivals left, relics claimed: {relics} (+2 Spirit Stones)!")
            }
            PhenomenaAction::CastHexagramDivination(overreach) => {
                if overreach {
                    let (bcount, lost_yrs) = {
                        let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                        eco.tianji_backlash_count += 1;
                        eco.tianji_lifespan_lost_years += 5;
                        eco.divination_foresight += 3;
                        (eco.tianji_backlash_count, eco.tianji_lifespan_lost_years)
                    };
                    if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                        h.current = (h.current - 6).max(1);
                    }
                    if let Some(mut p) = self.world_mut().get_mut::<Persona>(player) {
                        p.age += 5;
                    }
                    format!("TIANJI BACKLASH #{bcount}! Peering past Heaven's Veil drew crimson lightning (-6 HP, -5 yrs lifespan -> {lost_yrs} yrs burned total; +3 Omen Foresight)!")
                } else {
                    let stack = {
                        let mut eco = self.world_mut().resource_mut::<EcologyPhenomenaState>();
                        eco.divination_foresight += 1;
                        eco.divination_foresight
                    };
                    format!("Cast tortoiseshell Bagua Hexagram cleanly (+1 Tianji Foresight -> {stack} omens revealed).")
                }
            }
        };

        if record {
            self.push_replay(crate::save::ReplayCommand::EcologyPhenomena(act));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
