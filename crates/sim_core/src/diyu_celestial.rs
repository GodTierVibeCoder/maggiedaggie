//! V3.12 Full 4-Plane Immortal Overworlds, Living Celestial Ministries & Ancient Clans/Demon Kingdoms,
//! Lower-World Faith/Incense Fiefdoms, Physical Ascension Pool Spawns, Millennial Peach Banquet & Vault Heist Rebellion,
//! Usurping the Celestial Emperor, Configurable 1:12-1:60 Time Dilation, and Ghost Underworld (Diyu) Reincarnation.

use crate::components::{Cultivation, Dead, DisplayName, Faction, Health, Inventory, Persona, Qi, StableId, Techniques};
use crate::family::ClanState;
use crate::grid::GridPos;
use crate::immortal::ImmortalState;
use crate::nemesis::{NemesisBoard, NemesisRecord, NemesisStatus};
use crate::sim::Simulation;
use crate::social::{Memory, SocialGraph};
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use crate::world_sim::{ChronicleEntry, WorldState};
use bevy_ecs::prelude::{Entity, Resource, World};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImmortalPlaneLaw {
    JadeCloudLowerHeaven,
    SunderedTitanGravityWastes,
    EternalNightNetherHeaven,
    ThirtyThirdEmpyreanCourt,
}

impl ImmortalPlaneLaw {
    pub const ALL: [Self; 4] = [
        Self::JadeCloudLowerHeaven,
        Self::SunderedTitanGravityWastes,
        Self::EternalNightNetherHeaven,
        Self::ThirtyThirdEmpyreanCourt,
    ];

    pub fn from_world_id(world_id: &str) -> Self {
        match world_id {
            "star_iron_battlefield" => Self::SunderedTitanGravityWastes,
            "eternal_night_nether_heaven" => Self::EternalNightNetherHeaven,
            "empyrean_court_capital" => Self::ThirtyThirdEmpyreanCourt,
            _ => Self::JadeCloudLowerHeaven,
        }
    }

    pub const fn world_id(self) -> &'static str {
        match self {
            Self::JadeCloudLowerHeaven => "jade_cloud_heaven",
            Self::SunderedTitanGravityWastes => "star_iron_battlefield",
            Self::EternalNightNetherHeaven => "eternal_night_nether_heaven",
            Self::ThirtyThirdEmpyreanCourt => "empyrean_court_capital",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::JadeCloudLowerHeaven => "Jade Cloud Lower Heaven & Astral Frontier",
            Self::SunderedTitanGravityWastes => "Sundered Titan-Gravity Wastes",
            Self::EternalNightNetherHeaven => "Eternal-Night Nether Heaven & Demon Sovereignty",
            Self::ThirtyThirdEmpyreanCourt => "Thirty-Third Empyrean Jade Court",
        }
    }

    pub const fn physics_rule(self) -> &'static str {
        match self {
            Self::JadeCloudLowerHeaven => "Astral Wind Uplift (+15% Flight Reach)",
            Self::SunderedTitanGravityWastes => "10x Crushing Titan-Gravity (+30% Body/Qi Tempering)",
            Self::EternalNightNetherHeaven => "Perpetual Eclipse Yin (+Yin & Ghost Resonance)",
            Self::ThirtyThirdEmpyreanCourt => "Empyrean Imperial Decree Law (+Primal Qi Density)",
        }
    }

    pub const fn apex_beast(self) -> &'static str {
        match self {
            Self::JadeCloudLowerHeaven => "Nine-Plume Astral Roc",
            Self::SunderedTitanGravityWastes => "Star-Iron Void Behemoth",
            Self::EternalNightNetherHeaven => "Abyssal Nether Qilin",
            Self::ThirtyThirdEmpyreanCourt => "Primordial Jade-Horn Dragon",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PolityKind {
    CelestialMinistry,
    AncientImmortalClan,
    DemonKingdom,
}

impl PolityKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::CelestialMinistry => "Celestial Ministry",
            Self::AncientImmortalClan => "Ancient Immortal Clan",
            Self::DemonKingdom => "Demon Kingdom",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImmortalPolity {
    pub name: String,
    pub kind: PolityKind,
    pub plane_id: String,
    pub leader_name: String,
    pub standing: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CelestialDiyuAction {
    SurveyPlaneOverworldAndPhysics(u8),
    EngageCelestialPolity(u8, bool),
    EstablishLowerWorldFaithFiefdom,
    MaterializeAtAscensionPool,
    AttendMillennialPeachBanquet,
    StagePeachAndPillVaultHeist,
    UsurpCelestialEmperor,
    SetCrossWorldTimeDilation(u8),
    DescendYellowSpringsSoulRescue,
    ReincarnateWithSealedMemories,
    AwakenPastLifeTechnique(u8),
}

/// `(required_memory_pct, technique_id, display_title)` unlocked as reincarnation memory awakens.
pub const PAST_LIFE_TECHNIQUES: &[(u8, &str, &str)] = &[
    (25, "sword_qi", "Sword-Qi Remembrance"),
    (50, "cloud_step", "Cloud-Step Muscle Memory"),
    (75, "thunder_palm", "Thunder-Palm Flashback"),
    (100, "eight_extremities_collapse", "Sovereign Mountain Collapse"),
];

/// Return `(req_pct, tech_id, resolved_title, unlocked, can_unlock)` for all 4 past-life techniques.
pub fn past_life_technique_status(
    world: &World,
    actor: Entity,
) -> Vec<(u8, &'static str, String, bool, bool)> {
    let cd = world.resource::<CelestialDiyuState>();
    let reg = world.resource::<crate::content::ContentRegistry>();
    let _ = actor;
    PAST_LIFE_TECHNIQUES
        .iter()
        .map(|&(req_pct, tech_id, fallback)| {
            let name = reg
                .techniques
                .get(tech_id)
                .map_or_else(|| fallback.to_string(), |t| format!("{} ({})", fallback, t.name));
            let unlocked = cd.unlocked_past_life_techniques.iter().any(|t| t == tech_id);
            let can_unlock = !unlocked && cd.awakened_memory_pct >= req_pct;
            (req_pct, tech_id, name, unlocked, can_unlock)
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Resource, Serialize, Deserialize)]
#[serde(default)]
pub struct CelestialDiyuState {
    pub polities: Vec<ImmortalPolity>,
    pub surveyed_planes: Vec<ImmortalPlaneLaw>,
    pub faith_fiefdoms: u32,
    pub incense_power: i32,
    pub ascension_pool_spawns: u32,
    pub peach_banquets_attended: u32,
    pub vault_heists_staged: u32,
    pub is_celestial_emperor: bool,
    pub time_dilation_override_active: bool,
    pub configured_time_dilation: u8,
    pub in_diyu_yellow_springs: bool,
    pub souls_rescued_book_of_life: u32,
    pub reincarnation_cycle: u32,
    pub sealed_past_life_memories: bool,
    pub awakened_memory_pct: u8,
    #[serde(default)]
    pub flashback_stunned_sids: std::collections::BTreeSet<u64>,
    #[serde(default)]
    pub unlocked_past_life_techniques: Vec<String>,
}

impl Default for CelestialDiyuState {
    fn default() -> Self {
        Self {
            polities: vec![
                ImmortalPolity {
                    name: "Ministry of Starry Decrees & Thunder".to_string(),
                    kind: PolityKind::CelestialMinistry,
                    plane_id: "empyrean_court_capital".to_string(),
                    leader_name: "Grand Marshal Wen Zhong".to_string(),
                    standing: 10,
                },
                ImmortalPolity {
                    name: "Taiyi Primordial Sword Clan".to_string(),
                    kind: PolityKind::AncientImmortalClan,
                    plane_id: "jade_cloud_heaven".to_string(),
                    leader_name: "Matriarch Gu Yao".to_string(),
                    standing: 5,
                },
                ImmortalPolity {
                    name: "Ten-Thousand-Yao Eclipse Kingdom".to_string(),
                    kind: PolityKind::DemonKingdom,
                    plane_id: "eternal_night_nether_heaven".to_string(),
                    leader_name: "Nether Demon Sovereign Xuanming".to_string(),
                    standing: -15,
                },
            ],
            surveyed_planes: vec![ImmortalPlaneLaw::JadeCloudLowerHeaven],
            faith_fiefdoms: 0,
            incense_power: 0,
            ascension_pool_spawns: 0,
            peach_banquets_attended: 0,
            vault_heists_staged: 0,
            is_celestial_emperor: false,
            time_dilation_override_active: false,
            configured_time_dilation: 12,
            in_diyu_yellow_springs: false,
            souls_rescued_book_of_life: 0,
            reincarnation_cycle: 0,
            sealed_past_life_memories: false,
            awakened_memory_pct: 0,
            flashback_stunned_sids: std::collections::BTreeSet::new(),
            unlocked_past_life_techniques: Vec::new(),
        }
    }
}

/// Deterministic daily tick for Lower-World Faith/Incense Fiefdoms and Past-Life Memory awakening.
pub fn step_celestial_diyu_day(world: &mut World, next_day: u32) {
    let fief_bonus = {
        let Some(mut cd) = world.get_resource_mut::<CelestialDiyuState>() else { return };
        if cd.faith_fiefdoms > 0 {
            let gain = (cd.faith_fiefdoms as i32) * 3;
            cd.incense_power += gain;
            gain
        } else {
            0
        }
    };
    let _ = fief_bonus;
    crate::heaven_court_depth::tick_faith_shrines_and_rejection_day(world, next_day);
}

impl Simulation {
    pub fn celestial_diyu(&self) -> &CelestialDiyuState {
        self.world().resource::<CelestialDiyuState>()
    }

    pub fn celestial_diyu_action(&mut self, act: CelestialDiyuAction) -> Result<String, String> {
        self.celestial_diyu_action_inner(act, true)
    }

    pub(crate) fn celestial_diyu_action_inner(&mut self, act: CelestialDiyuAction, record: bool) -> Result<String, String> {
        let player = self.controlled_creature().ok_or("No embodied entity in control.")?;
        if self.world().get::<Dead>(player).is_some() {
            return Err("Departed souls must act through reincarnation.".to_string());
        }
        let player_id = self.world().get::<StableId>(player).copied().unwrap_or(StableId(1));
        let player_name = self
            .world()
            .get::<DisplayName>(player)
            .map_or_else(|| "Ascended Sovereign".to_string(), |n| n.0.clone());
        let ppos = self.player_pos().unwrap_or_default();
        let day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY + 1) as u32;
        let ticks = self.world().resource::<GameTime>().ticks;

        let msg = match act {
            CelestialDiyuAction::SurveyPlaneOverworldAndPhysics(plane_idx) => {
                let law = ImmortalPlaneLaw::ALL[(plane_idx as usize) % ImmortalPlaneLaw::ALL.len()];
                {
                    let mut cd = self.world_mut().resource_mut::<CelestialDiyuState>();
                    if !cd.surveyed_planes.contains(&law) {
                        cd.surveyed_planes.push(law);
                    }
                }
                if self.immortal_state().ascended && self.immortal_state().current_world != law.world_id() {
                    let _ = self.switch_plane(law.world_id());
                }
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    cult.progress += 12;
                }
                format!(
                    "Attuned to [{}], Law: [{}] | Apex Beast: [{}] (+12 Dao insight)!",
                    law.label(),
                    law.physics_rule(),
                    law.apex_beast()
                )
            }
            CelestialDiyuAction::EngageCelestialPolity(idx, provoke) => {
                let (polity_name, kind_lbl, leader, standing, pid_num) = {
                    let mut cd = self.world_mut().resource_mut::<CelestialDiyuState>();
                    let len = cd.polities.len();
                    let p = &mut cd.polities[(idx as usize) % len];
                    p.standing = (p.standing + if provoke { -25 } else { 15 }).clamp(-100, 100);
                    (
                        p.name.clone(),
                        p.kind.label(),
                        p.leader_name.clone(),
                        p.standing,
                        4_000_000u64 + (idx as u64),
                    )
                };
                self.world_mut().resource_mut::<SocialGraph>().remember(
                    StableId(pid_num),
                    player_id,
                    Memory {
                        tick: ticks,
                        reason: if provoke {
                            format!("Defied {polity_name} in the Immortal Realm")
                        } else {
                            format!("Honored decree of {polity_name}")
                        },
                        opinion: if provoke { -35 } else { 25 },
                        fades: false,
                    },
                );
                if provoke {
                    let mut nb = self.world_mut().resource_mut::<NemesisBoard>();
                    nb.enabled = true;
                    if !nb.records.iter().any(|r| r.name == leader) {
                        let nid = nb.next_id.max(1);
                        nb.next_id = nid + 1;
                        nb.records.push(NemesisRecord {
                            id: nid,
                            name: leader.clone(),
                            epithet: kind_lbl.to_string(),
                            creature: "censorate_inquisitor".to_string(),
                            faction: "orthodox_court".to_string(),
                            rank: 3,
                            level: 6,
                            grudge: 65,
                            personality: Vec::new(),
                            persona: None,
                            portrait: None,
                            traits: Vec::new(),
                            revealed: 0,
                            scars: Vec::new(),
                            history: vec![ChronicleEntry {
                                day,
                                category: "Heaven".to_string(),
                                text: format!("Swore blood-feud against {player_name} over {polity_name}."),
                            }],
                            status: NemesisStatus::Active,
                            trophies: Vec::new(),
                            knows_player: true,
                            times_beat_player: 0,
                            times_fled: 0,
                            cheated_death: 0,
                            encounters: 1,
                            adapted_element: None,
                            blood_brother: None,
                        });
                    }
                    format!("Provoked {kind_lbl} [{polity_name}] (Standing {standing}), {leader} inscribed onto the Nemesis Hierarchy!")
                } else {
                    self.world_mut().resource_mut::<ImmortalState>().merit += 10;
                    format!("Parleyed smoothly with {kind_lbl} [{polity_name}] led by {leader} (Standing {standing}, +10 Merit)!")
                }
            }
            CelestialDiyuAction::EstablishLowerWorldFaithFiefdom => {
                let (fiefs, incense) = {
                    let mut cd = self.world_mut().resource_mut::<CelestialDiyuState>();
                    cd.faith_fiefdoms += 1;
                    cd.incense_power += 15;
                    (cd.faith_fiefdoms, cd.incense_power)
                };
                format!("Consecrated Lower-World Incense Shrine #{fiefs}, mortals offer prayers (+15 Faith/Incense -> {incense} total)!")
            }
            CelestialDiyuAction::MaterializeAtAscensionPool => {
                let kin_entry = self.world().resource::<ImmortalState>().ascended_kin.first().cloned();
                let (spawn_name, is_hostile, ckind) = if let Some(k) = kin_entry {
                    (format!("{} ({})", k.name, k.relation), false, "sect_disciple")
                } else {
                    ("Ascended River-Pass Rival".to_string(), true, "censorate_inquisitor")
                };
                let spot = self
                    .tile_map()
                    .iter()
                    .filter(|(p, t)| t.is_walkable() && *p != ppos && p.chebyshev(ppos) <= 4)
                    .map(|(p, _)| p)
                    .next()
                    .unwrap_or(ppos);
                let spawned_e = self.spawn_creature(ckind, spot, false).map_err(|e| format!("{e}"))?;
                if let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(spawned_e) {
                    dn.0 = spawn_name.clone();
                }
                if !is_hostile && let Some(mut fac) = self.world_mut().get_mut::<Faction>(spawned_e) {
                    fac.0 = "jianghu".to_string();
                }
                let total_spawns = {
                    let mut cd = self.world_mut().resource_mut::<CelestialDiyuState>();
                    cd.ascension_pool_spawns += 1;
                    cd.ascension_pool_spawns
                };
                format!("Golden light erupted from the Ascension Pool, [{spawn_name}] materialized physically nearby (Spawn #{total_spawns})!")
            }
            CelestialDiyuAction::AttendMillennialPeachBanquet => {
                let banquets = {
                    let mut cd = self.world_mut().resource_mut::<CelestialDiyuState>();
                    cd.peach_banquets_attended += 1;
                    for p in &mut cd.polities {
                        p.standing = (p.standing + 10).min(100);
                    }
                    cd.peach_banquets_attended
                };
                self.world_mut().resource_mut::<ImmortalState>().merit += 25;
                if let Some(mut hp) = self.world_mut().get_mut::<Health>(player) {
                    hp.current = hp.max;
                }
                if let Some(mut qi) = self.world_mut().get_mut::<Qi>(player) {
                    qi.current = qi.max;
                }
                format!("Feasted upon Six-Millennium Immortal Peaches at the Yaochi Banquet (#{banquets}: +25 Merit, HP/Qi restored, Clans placated)!")
            }
            CelestialDiyuAction::StagePeachAndPillVaultHeist => {
                let pill = self.spawn_item("heaven_opening_pill", ppos).map_err(|e| format!("{e}"))?;
                self.world_mut().entity_mut(pill).remove::<GridPos>();
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                    inv.items.push(pill);
                }
                let heists = {
                    let mut cd = self.world_mut().resource_mut::<CelestialDiyuState>();
                    cd.vault_heists_staged += 1;
                    cd.vault_heists_staged
                };
                {
                    let mut imm = self.world_mut().resource_mut::<ImmortalState>();
                    imm.purge_heat = 100;
                    imm.court_faction = Some("void_rebel_host".to_string());
                    imm.celestial_war_active = true;
                    imm.active_edict = Some("Imperial Arrest Edict: Great Sage Vault Thief".to_string());
                }
                self.world_mut().resource_mut::<WorldState>().push_legend(format!(
                    "Day {day}: {player_name} stormed Laozi's Pill Furnace & the Peach Orchard in open Heavenly Rebellion!"
                ));
                format!("GREAT SAGE REBELLION #{heists}! Looted Nine-Turn Heavenly Elixirs, shattered Peach Banquets & ignited Heavenly War (Heat 100%)!")
            }
            CelestialDiyuAction::UsurpCelestialEmperor => {
                let cd = self.world().resource::<CelestialDiyuState>();
                let merit = self.immortal_state().merit;
                if cd.incense_power < 15 && cd.vault_heists_staged == 0 && merit < 50 {
                    return Err("Gather 15+ Faith/Incense Power, 50+ Merit, or defy Heaven via a Peach Vault Heist before storming the Empyrean Throne!".to_string());
                }
                {
                    let mut cd_mut = self.world_mut().resource_mut::<CelestialDiyuState>();
                    cd_mut.is_celestial_emperor = true;
                }
                {
                    let mut imm = self.world_mut().resource_mut::<ImmortalState>();
                    imm.office = Some("empyrean_grand_regent".to_string());
                    imm.active_edict = Some(format!("Imperial Mandate of Celestial Emperor {player_name}"));
                    imm.purge_heat = 0;
                    imm.merit += 100;
                }
                self.world_mut().resource_mut::<WorldState>().push_legend(format!(
                    "Day {day}: {player_name} usurped the Jade Sovereign and ascended the Thirty-Third Empyrean Throne!"
                ));
                format!("THE THIRTY-THREE HEAVENS KNEEL! {player_name} usurped the Celestial Emperor and seized the Empyrean Mandate (+100 Merit)!")
            }
            CelestialDiyuAction::SetCrossWorldTimeDilation(ratio) => {
                let clamped = ratio.clamp(12, 60);
                {
                    let mut cd = self.world_mut().resource_mut::<CelestialDiyuState>();
                    cd.time_dilation_override_active = true;
                    cd.configured_time_dilation = clamped;
                }
                format!("Tuned Astral Chronology Seal to 1:{clamped} cross-world time dilation (mortal years race {clamped}x faster below)!")
            }
            CelestialDiyuAction::DescendYellowSpringsSoulRescue => {
                let rescued_name = {
                    let mut clan = self.world_mut().resource_mut::<ClanState>();
                    if let Some(anc) = clan.ancestors.pop() {
                        anc.name
                    } else {
                        "Restless Clan Ancestor Spirit".to_string()
                    }
                };
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    cult.karma -= 10;
                }
                let rescues = {
                    let mut cd = self.world_mut().resource_mut::<CelestialDiyuState>();
                    cd.in_diyu_yellow_springs = true;
                    cd.souls_rescued_book_of_life += 1;
                    cd.souls_rescued_book_of_life
                };
                format!("Braved Diyu's Yellow Springs and struck [{rescued_name}] from the Book of Life & Death (Rescue #{rescues}, -10 Karma)!")
            }
            CelestialDiyuAction::ReincarnateWithSealedMemories => {
                let lowest = self.content().lowest_realm().map_or_else(|| "qi_condensation".to_string(), |r| r.id.clone());
                if let Some(mut p) = self.world_mut().get_mut::<Persona>(player) {
                    p.age = 16;
                }
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    cult.realm = lowest;
                    cult.stage = 0;
                    cult.progress = 20;
                }
                let (cycle, pct) = {
                    let mut cd = self.world_mut().resource_mut::<CelestialDiyuState>();
                    cd.reincarnation_cycle += 1;
                    cd.sealed_past_life_memories = true;
                    cd.awakened_memory_pct = (cd.awakened_memory_pct + 25).min(100);
                    cd.in_diyu_yellow_springs = false;
                    (cd.reincarnation_cycle, cd.awakened_memory_pct)
                };
                crate::cultivation::recompute_stats(self.world_mut(), player);
                format!("Stepped into Six-Paths Reincarnation Cycle #{cycle} in the same persistent world, reborn at age 16 with Sealed Past-Life Memories ({pct}% awakened)!")
            }
            CelestialDiyuAction::AwakenPastLifeTechnique(idx) => {
                let &(req_pct, tech_id, title) = PAST_LIFE_TECHNIQUES
                    .get(idx as usize)
                    .ok_or("Unknown past-life technique slot.")?;
                let (cur_pct, already) = {
                    let cd = self.world().resource::<CelestialDiyuState>();
                    (
                        cd.awakened_memory_pct,
                        cd.unlocked_past_life_techniques.iter().any(|t| t == tech_id),
                    )
                };
                if already {
                    return Err(format!("{title} is already awakened in this vessel."));
                }
                if cur_pct < req_pct {
                    return Err(format!(
                        "Need {req_pct}% awakened memory to unlock {title} (currently {cur_pct}%)."
                    ));
                }
                self.world_mut()
                    .resource_mut::<CelestialDiyuState>()
                    .unlocked_past_life_techniques
                    .push(tech_id.to_string());
                if let Some(mut techs) = self.world_mut().get_mut::<Techniques>(player) {
                    if !techs.0.iter().any(|t| t == tech_id) {
                        techs.0.push(tech_id.to_string());
                    }
                } else {
                    self.world_mut()
                        .entity_mut(player)
                        .insert(Techniques(vec![tech_id.to_string()]));
                }
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    cult.progress += 15;
                }
                format!(
                    "Past-life insight flashes through your meridians! Awakened [{title}] ({tech_id}, +15 cultivation progress)!"
                )
            }
        };

        if record {
            self.push_replay(crate::save::ReplayCommand::CelestialDiyu(act));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
